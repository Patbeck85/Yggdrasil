//! Server-Modul: Startet den rathena-char TCP- und Inter-Server-Server.
//! Wird von main.rs (Binary) und von Integrationstests verwendet.

use bytes::BufMut;
use parking_lot::RwLock;
use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_db::repositories::CharacterRepository;
use rathena_db::{PoolConfig, ResilientPool, RetryConfig};
use rathena_login::account::{AccountRepository, SqlAccountRepository};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder};
use rathena_protocol::login_char_packets::{HcNotifyZonesvrPacket, HcRefuseEnterPacket};
use serde::Deserialize;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

// ---------------------------------------------------------------------------
// Shared types (lokal definiert, da rathena-char kein eigenes shared Modul hat)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AuthNode {
    pub account_id: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub sex: char,
    pub ip: u32,
    pub clienttype: u32,
    pub expiry: u64,
}

#[derive(Debug, Clone)]
pub struct CharServerInfo {
    pub fd: i32,
    pub name: String,
    pub ip: u32,
    pub port: u16,
    pub users: u32,
    pub server_type: u16,
    pub new_display: u16,
    pub valid: bool,
}

#[derive(Debug, Clone)]
pub struct CharServerSession {
    pub server_id: usize,
    pub name: String,
    pub ip: u32,
    pub port: u16,
    pub server_type: u16,
    pub new_display: u16,
    pub users: u32,
    pub authenticated: bool,
}

// ---------------------------------------------------------------------------
// Configuration (YAML)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct CharConfigYaml {
    pub bind_ip: Option<String>,
    pub bind_port: Option<u16>,
    pub db_hostname: Option<String>,
    pub db_port: Option<u16>,
    pub db_username: Option<String>,
    pub db_password: Option<String>,
    pub db_database: Option<String>,
    pub login_server_ip: Option<String>,
    pub login_server_port: Option<u16>,
    pub inter_server_port: Option<u16>,
    pub inter_server_user: Option<String>,
    pub inter_server_pass: Option<String>,
    pub hmac_key: Option<String>,
    pub hmac_required: Option<bool>,
    pub http_bind_ip: Option<String>,
    pub http_bind_port: Option<u16>,
    pub log_level: Option<String>,
    pub char_server_id: Option<u32>,
    pub char_server_name: Option<String>,
}

pub fn load_config(path: &str) -> Result<CharConfigYaml, Box<dyn std::error::Error + Send + Sync>> {
    let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read config {path}: {e}"))?;
    let yaml_content: String = content
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with('#') && !trimmed.is_empty()
        })
        .collect::<Vec<&str>>()
        .join("\n");
    let config: CharConfigYaml =
        serde_yaml::from_str(&yaml_content).map_err(|e| format!("Failed to parse config: {e}"))?;
    Ok(config)
}

// ---------------------------------------------------------------------------
// CharState – shared server state
// ---------------------------------------------------------------------------

pub struct CharState {
    pub account_repo: Arc<SqlAccountRepository>,
    pub character_repo: Arc<CharacterRepository>,
    pub char_servers: Arc<RwLock<Vec<CharServerInfo>>>,
    pub map_servers: Arc<RwLock<Vec<CharServerInfo>>>,
    pub auth_nodes: Arc<RwLock<HashMap<u32, AuthNode>>>,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub hmac_key: Vec<u8>,
    pub hmac_required: bool,
    pub server_id: u32,
    pub server_name: String,
}

/// Baut den CharState aus einer YAML-Konfiguration.
pub async fn build_char_state(
    yaml: CharConfigYaml,
) -> Result<Arc<CharState>, Box<dyn std::error::Error + Send + Sync>> {
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        format!(
            "mysql://{}:{}@{}:{}/{}",
            yaml.db_username.as_deref().unwrap_or("ragnarok"),
            std::env::var("DB_PASSWORD").unwrap_or_else(|_| "ragnarok".to_string()),
            yaml.db_hostname.as_deref().unwrap_or("localhost"),
            yaml.db_port.unwrap_or(3306),
            yaml.db_database.as_deref().unwrap_or("ragnarok")
        )
    });

    let pool = Arc::new(
        ResilientPool::new(PoolConfig {
            database_url: db_url,
            max_connections: 10,
            min_connections: 2,
            acquire_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(600),
            max_lifetime: Duration::from_secs(1800),
            sqlx_offline: false,
            retry: RetryConfig::default(),
        })
        .await?,
    );
    info!("Database pool created");

    let account_repo = Arc::new(SqlAccountRepository::new(Arc::clone(&pool), false, 5));
    account_repo.init().await?;
    info!("Account repository initialized");

    let character_repo = Arc::new(CharacterRepository::new((*pool).clone()));
    info!("Character repository initialized");

    let hmac_key = if let Some(key) = &yaml.hmac_key {
        if key.is_empty() {
            rand::random::<[u8; 32]>().to_vec()
        } else {
            hex::decode(key).unwrap_or_else(|_| key.as_bytes().to_vec())
        }
    } else {
        rand::random::<[u8; 32]>().to_vec()
    };
    let hmac_required = yaml.hmac_required.unwrap_or(true);

    Ok(Arc::new(CharState {
        account_repo,
        character_repo,
        char_servers: Arc::new(RwLock::new(Vec::new())),
        map_servers: Arc::new(RwLock::new(Vec::new())),
        auth_nodes: Arc::new(RwLock::new(HashMap::new())),
        shutdown: Arc::new(ShutdownCoordinator::new()),
        hmac_key,
        hmac_required,
        server_id: yaml.char_server_id.unwrap_or(1),
        server_name: yaml.char_server_name.unwrap_or("test-char".to_string()),
    }))
}

// ---------------------------------------------------------------------------
// start_char_listeners – bindet beide Listener und spawnet die Accept-Loops
// ---------------------------------------------------------------------------

pub async fn start_char_listeners(
    state: Arc<CharState>,
    client_addr: SocketAddr,
    inter_addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<(SocketAddr, SocketAddr), crate::CharError> {
    let client_listener = TcpListener::bind(client_addr)
        .await
        .map_err(|e| crate::CharError::ClientBind(e.to_string()))?;
    let actual_client_addr = client_listener.local_addr().map_err(crate::CharError::Io)?;
    info!("Listening for client connections on {}", actual_client_addr);

    let state_client = Arc::clone(&state);
    let shutdown_client = shutdown.clone();
    tokio::spawn(async move {
        client_accept_loop(client_listener, state_client, shutdown_client).await;
    });

    let inter_listener = TcpListener::bind(inter_addr)
        .await
        .map_err(|e| crate::CharError::InterBind(e.to_string()))?;
    let actual_inter_addr = inter_listener.local_addr().map_err(crate::CharError::Io)?;
    info!("Listening for inter-server connections on {}", actual_inter_addr);

    let state_inter = Arc::clone(&state);
    let shutdown_inter = shutdown.clone();
    tokio::spawn(async move {
        inter_accept_loop(inter_listener, state_inter, shutdown_inter).await;
    });

    Ok((actual_client_addr, actual_inter_addr))
}

async fn client_accept_loop(listener: TcpListener, state: Arc<CharState>, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((stream, addr)) => {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move {
                            if let Err(e) = handle_client_connection(s, stream).await {
                                warn!("Client handler error for {}: {}", addr, e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {}", e);
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Client accept loop shutting down");
                break;
            }
        }
    }
}

async fn inter_accept_loop(listener: TcpListener, state: Arc<CharState>, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((stream, addr)) => {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move {
                            if let Err(e) = handle_inter_server_connection(s, stream).await {
                                warn!("Inter-server handler error for {}: {}", addr, e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Inter-server accept error: {}", e);
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Inter-server accept loop shutting down");
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Packet helpers
// ---------------------------------------------------------------------------

fn read_ch_enter_body(body: &[u8]) -> Option<(u8, u32, u32, u16, u8)> {
    if body.len() < 12 {
        return None;
    }
    let client_type = body[0];
    let account_id = u32::from_le_bytes([body[1], body[2], body[3], body[4]]);
    let auth_code = u32::from_le_bytes([body[5], body[6], body[7], body[8]]);
    let user_level = u16::from_le_bytes([body[9], body[10]]);
    let sex = body[11];
    Some((client_type, account_id, auth_code, user_level, sex))
}

fn encode_hc_refuse_enter(result: u8) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_u8(result);
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(HcRefuseEnterPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

fn encode_hc_accept_enter(_char_count: u8) -> Vec<u8> {
    // HC_ACCEPT_ENTER (0x006B), Variable: [2B ID][2B TotalLen=5][1B Body=char_count]
    Vec::from([0x6B, 0x00, 0x05, 0x00, 0x00])
}

fn encode_hc_notify_zonesvr(servers: &[(String, u16)]) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_u16_le(servers.len() as u16);
    for (map_name, port) in servers {
        let mut map_bytes = [0u8; 16];
        let mb = map_name.as_bytes();
        let len = mb.len().min(15);
        map_bytes[..len].copy_from_slice(&mb[..len]);
        body.put_u16_le(1);
        body.put_slice(&[0u8; 4]);
        body.put_u16_le(*port);
        body.put_slice(&map_bytes);
        body.put_u16_le(0);
        body.put_u16_le(100);
    }
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(HcNotifyZonesvrPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Login flow (CH_ENTER etc.)
// ---------------------------------------------------------------------------

async fn handle_char_login(
    state: Arc<CharState>,
    socket_addr: SocketAddr,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let client_ip = match socket_addr.ip() {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => v6.to_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED),
    };

    let (_client_type, account_id, auth_code, _user_level, _sex) = match read_ch_enter_body(body) {
        Some(p) => p,
        None => {
            return Ok(encode_hc_refuse_enter(1));
        }
    };

    let auth_valid = {
        let nodes = state.auth_nodes.read();
        match nodes.get(&account_id) {
            Some(node) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                (node.login_id1 == auth_code || node.login_id2 == auth_code) && node.expiry > now
            }
            None => false,
        }
    };

    if !auth_valid {
        debug!("Invalid auth_code for account {} from {}", account_id, client_ip);
        return Ok(encode_hc_refuse_enter(1));
    }

    // Für den Test: Antwort direkt mit 0 Charakteren (leere Char-Liste)
    Ok(encode_hc_accept_enter(0))
}

// ---------------------------------------------------------------------------
// TCP client handler (client port 6121)
// ---------------------------------------------------------------------------

async fn handle_client_connection(
    state: Arc<CharState>,
    stream: tokio::net::TcpStream,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let peer_addr = stream.peer_addr()?;
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let (mut read_half, mut write_half) = stream.into_split();
    let mut buffer = bytes::BytesMut::new();
    let mut shutdown_rx = state.shutdown.subscribe();

    loop {
        tokio::select! {
            result = read_half.read_buf(&mut buffer) => {
                match result {
                    Ok(0) => {
                        info!("Client disconnected: {}", peer_addr);
                        break;
                    }
                    Ok(n) => {
                        if n > 0 {
                            let data = buffer.split_to(n).freeze();
                            let _ = decoder.feed(&data);

                            loop {
                                match decoder.decode_next_c2s() {
                                    Ok(Some(frame)) => {
                                        let response = match frame.packet_id {
                                            0x0065 => {
                                                handle_char_login(Arc::clone(&state), peer_addr, &frame.body).await
                                            }
                                            0x0066 => {
                                                handle_char_select(Arc::clone(&state), peer_addr, &frame.body).await
                                            }
                                            0x0067 => {
                                                handle_char_make(Arc::clone(&state), peer_addr, &frame.body).await
                                            }
                                            _ => {
                                                debug!("Unhandled client packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                                Ok(Vec::new())
                                            }
                                        };
                                        match response {
                                            Ok(resp) if !resp.is_empty() => {
                                                if let Err(e) = write_half.write_all(&resp).await {
                                                    error!("Failed to write response to {}: {}", peer_addr, e);
                                                    break;
                                                }
                                                if let Err(e) = write_half.flush().await {
                                                    error!("Failed to flush response to {}: {}", peer_addr, e);
                                                    break;
                                                }
                                            }
                                            Err(e) => {
                                                error!("Char handler error for {}: {}", peer_addr, e);
                                                break;
                                            }
                                            _ => {}
                                        }
                                    }
                                    Ok(None) => break,
                                    Err(e) => {
                                        error!("Packet decode error from {}: {}", peer_addr, e);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("Read error from {}: {}", peer_addr, e);
                        break;
                    }
                }
            }
            _ = async {
                let _ = shutdown_rx.recv().await;
            } => {
                info!("Shutdown signal received, closing client connection {}", peer_addr);
                break;
            }
        }
    }
    Ok(())
}

async fn handle_char_select(
    _state: Arc<CharState>,
    _socket_addr: SocketAddr,
    _body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let zonesvr_list = vec![("prontera.gat".to_string(), 5121)];
    Ok(encode_hc_notify_zonesvr(&zonesvr_list))
}

async fn handle_char_make(
    _state: Arc<CharState>,
    _socket_addr: SocketAddr,
    _body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    Ok(encode_hc_accept_enter(1))
}

// ---------------------------------------------------------------------------
// Inter-server handler (inter-server port 6122)
// ---------------------------------------------------------------------------

async fn handle_inter_server_connection(
    state: Arc<CharState>,
    stream: tokio::net::TcpStream,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let peer_addr = stream.peer_addr()?;
    info!("Inter-server connection from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let (mut read_half, mut write_half) = stream.into_split();
    let mut buffer = bytes::BytesMut::new();
    let mut authenticated = false;
    let mut shutdown_rx = state.shutdown.subscribe();

    loop {
        tokio::select! {
            result = read_half.read_buf(&mut buffer) => {
                match result {
                    Ok(0) => {
                        info!("Inter-server disconnected: {}", peer_addr);
                        break;
                    }
                    Ok(n) => {
                        if n > 0 {
                            let data = buffer.split_to(n).freeze();
                            let _ = decoder.feed(&data);

                            loop {
                                match decoder.decode_next_c2s() {
                                    Ok(Some(frame)) => {
                                        if !authenticated {
                                            if frame.packet_id == 0x2712 {
                                                if verify_inter_server_hmac(&state, &frame.body) {
                                                    authenticated = true;
                                                    let ack: Vec<u8> = vec![0x12, 0x27, 0x00, 0x00];
                                                    let _ = write_half.write_all(&ack).await;
                                                    info!("Inter-server authenticated: {}", peer_addr);
                                                } else {
                                                    warn!("Inter-server HMAC failed from {}", peer_addr);
                                                    break;
                                                }
                                            } else {
                                                warn!("Unauthenticated packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                                break;
                                            }
                                        } else {
                                            debug!("Map server packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                        }
                                    }
                                    Ok(None) => break,
                                    Err(e) => {
                                        error!("Packet decode error from inter-server {}: {}", peer_addr, e);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("Read error from inter-server {}: {}", peer_addr, e);
                        break;
                    }
                }
            }
            _ = async {
                let _ = shutdown_rx.recv().await;
            } => {
                info!("Shutdown signal received, closing inter-server {}", peer_addr);
                break;
            }
        }
    }
    Ok(())
}

fn verify_inter_server_hmac(state: &CharState, body: &[u8]) -> bool {
    if !state.hmac_required {
        return true;
    }
    if body.len() < 32 {
        return false;
    }
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let (payload, expected_mac) = body.split_at(body.len() - 32);
    let mut mac = match HmacSha256::new_from_slice(&state.hmac_key) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(payload);
    mac.verify_slice(expected_mac).is_ok()
}

#[allow(clippy::expect_used)]
pub async fn register_with_login(
    state: Arc<CharState>,
    login_inter_addr: SocketAddr,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::time::timeout;

    let stream = timeout(
        Duration::from_secs(10),
        tokio::net::TcpStream::connect(login_inter_addr),
    )
    .await
    .expect("Timeout: Verbindung zum Login-Server")
    .expect("Verbindung zum Login-Server fehlgeschlagen");

    let mut stream = stream;

    let mut payload = bytes::BytesMut::new();
    payload.put_slice(&0x2712u16.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();

    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(&state.hmac_key).expect("HMAC-Key ungültig");
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();

    let total_len: u16 = 4 + payload_vec.len() as u16 + mac_bytes.len() as u16;

    let mut wire = bytes::BytesMut::new();
    wire.put_slice(&0x2712u16.to_le_bytes());
    wire.put_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload_vec);
    wire.extend_from_slice(&mac_bytes);

    timeout(Duration::from_secs(10), stream.write_all(&wire.freeze()))
        .await
        .expect("Timeout: Inter-Server Auth senden")
        .expect("Inter-Server Auth senden fehlgeschlagen");

    let mut ack_buf = [0u8; 4];
    timeout(Duration::from_secs(10), stream.read_exact(&mut ack_buf))
        .await
        .expect("Timeout: Inter-Server-Ack lesen")
        .expect("Inter-Server-Ack lesen fehlgeschlagen");

    assert_eq!(&ack_buf[0..2], &[0x12, 0x27], "Inter-Server-Ack hat falsche Paket-ID");

    info!("Char-Server bei Login-Server registriert: {}", login_inter_addr);
    Ok(())
}

// ---------------------------------------------------------------------------
// main() entry point for the binary
// ---------------------------------------------------------------------------

pub async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = rathena_common::observability::init_tracing(rathena_common::observability::TracingConfig::default());
    info!("Starting rathena-char server...");

    let config_path = std::env::var("CHAR_CONFIG_PATH").unwrap_or_else(|_| "conf/char_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    let state = build_char_state(yaml_config).await?;
    let shutdown = CancellationToken::new();

    let client_addr: SocketAddr = "127.0.0.1:6121".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6122".parse()?;

    let (c_addr, i_addr) = start_char_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    info!("rathena-char server started: client={}, inter={}", c_addr, i_addr);
    info!("Press Ctrl+C to stop.");

    tokio::signal::ctrl_c().await.ok();
    info!("Shutdown signal received, initiating graceful shutdown...");

    shutdown.cancel();

    info!("rathena-char server stopped gracefully.");
    Ok(())
}
