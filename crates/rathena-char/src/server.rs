//! Server-Modul: Startet den rathena-char TCP- und Inter-Server-Server.
//! Wird von main.rs (Binary) und von Integrationstests verwendet.
use bytes::BufMut;
use parking_lot::RwLock;
use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_common::hot_reload::ConfigHandle;
use rathena_common::{AcceptLoopStopper, GracefulShutdown, ShutdownManager};
use rathena_db::repositories::{CharacterRepository, LogRepository, NewCharLog, NewCharacter};
use rathena_db::{CircuitBreakerConfig, PoolConfig, ResilientPool, RetryConfig};
use rathena_login::account::{AccountRepository, SqlAccountRepository};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder};
use rathena_protocol::login_char_packets::{
    CharacterInfo, HcAcceptDeletecharPacket, HcAcceptEnterPacket, HcAcceptMakecharPacket, HcNotifyZonesvrPacket,
    HcRefuseDeletecharPacket, HcRefuseEnterPacket, HcRefuseMakecharPacket,
};
use rathena_protocol::rate_limit::RateLimiter;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::BufReader;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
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
    /// TLS 1.3 enabled (tokio-rustls). Default false.
    pub tls_enabled: Option<bool>,
    /// Path to server certificate (PEM). Required if tls_enabled.
    pub tls_cert_path: Option<String>,
    /// Path to server private key (PKCS#8 PEM). Required if tls_enabled.
    pub tls_key_path: Option<String>,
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
    /// Per-IP Rate Limiter (Token-Bucket) fuer Accept- und Packet-Loops.
    pub rate_limiter: Arc<RateLimiter>,
    /// Pincode-Status pro Account (im Speicher, gegen vendor/rodecomp-ref/ verdrahtet).
    pub pincodes: Arc<tokio::sync::RwLock<HashMap<u32, [u8; 4]>>>,
    /// Datenbank-Pool für Repositories und Logging (z. B. charlog).
    pub db_pool: Arc<ResilientPool>,
    /// Geordneter Graceful Shutdown Manager für alle Server-Komponenten (WP-14.4).
    pub shutdown_manager: Arc<ShutdownManager>,
    /// Optional TLS-Acceptor für Client-Verbindungen (wenn tls_enabled).
    pub tls_acceptor: Option<Arc<TlsAcceptor>>,
    /// ConfigHandle für Hot-Reload aller conf/ Dateien (WP-14.9).
    pub config_handle: Arc<ConfigHandle>,
}

/// Baut den CharState aus einer YAML-Konfiguration.
pub async fn build_char_state(
    yaml: CharConfigYaml,
    mut shutdown_manager: Arc<ShutdownManager>,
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
            circuit_breaker: CircuitBreakerConfig::default(),
        })
        .await?,
    );
    info!("Database pool created");

    // DB-Pool in den Shutdown-Manager einhängen (Phase CloseResources — laeuft nach FlushState).
    if let Some(m) = Arc::get_mut(&mut shutdown_manager) {
        m.register(Arc::clone(&pool) as Arc<dyn GracefulShutdown>);
    }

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
    let rate_limiter = Arc::new(RateLimiter::default());
    let pincodes = Arc::new(tokio::sync::RwLock::new(HashMap::new()));

    // --- Optional: TLS-Acceptor bauen (nur wenn tls_enabled == true) ---
    let tls_acceptor = if yaml.tls_enabled.unwrap_or(false) {
        let cert_path = yaml
            .tls_cert_path
            .clone()
            .ok_or_else(|| "tls_enabled=true aber tls_cert_path nicht gesetzt".to_string())?;
        let key_path = yaml
            .tls_key_path
            .clone()
            .ok_or_else(|| "tls_enabled=true aber tls_key_path nicht gesetzt".to_string())?;
        let config = build_rustls_server_config_char(&cert_path, &key_path)?;
        Some(Arc::new(TlsAcceptor::from(Arc::new(config))))
    } else {
        None
    };

    let conf_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("conf");
    let config_handle = Arc::new(ConfigHandle::new(&conf_dir)?);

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
        rate_limiter,
        pincodes,
        db_pool: Arc::clone(&pool),
        tls_acceptor,
        config_handle: Arc::clone(&config_handle),
        shutdown_manager,
    }))
}

/// Baut eine rustls ServerConfig aus PEM-Zertifikat und PKCS#8-Key (Char-Server).
fn build_rustls_server_config_char(
    cert_path: &str,
    key_path: &str,
) -> Result<rustls::ServerConfig, Box<dyn std::error::Error + Send + Sync>> {
    let cert_file =
        fs::File::open(cert_path).map_err(|e| format!("Konnte TLS-Zertifikat nicht öffnen {cert_path}: {e}"))?;
    let mut cert_reader = BufReader::new(cert_file);
    let certs: Result<Vec<_>, _> = rustls_pemfile::certs(&mut cert_reader).collect();
    let certs = certs
        .map_err(|e| format!("TLS-Zertifikat-PEM parse-Fehler: {e}"))?
        .into_iter()
        .collect::<Vec<_>>();

    let key_file = fs::File::open(key_path).map_err(|e| format!("Konnte TLS-Key nicht öffnen {key_path}: {e}"))?;
    let mut key_reader = BufReader::new(key_file);
    let key_der = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| format!("TLS-Key-PEM parse-Fehler: {e}"))?
        .ok_or_else(|| "Kein privater TLS-Key gefunden".to_string())?;

    let config = rustls::ServerConfig::builder()
        .with_client_cert_verifier(std::sync::Arc::new(rustls::server::NoClientAuth))
        .with_single_cert(certs, key_der)
        .map_err(|e| format!("TLS-ServerConfig-Fehler: {e}"))?;

    Ok(config)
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
    let acceptor_client = state.tls_acceptor.clone();
    tokio::spawn(async move {
        client_accept_loop(client_listener, state_client, acceptor_client, shutdown_client).await;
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

async fn client_accept_loop(
    listener: TcpListener,
    state: Arc<CharState>,
    tls_acceptor: Option<Arc<TlsAcceptor>>,
    shutdown: CancellationToken,
) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((mut stream, addr)) => {
                        let ip = addr.ip();
                        if !state.rate_limiter.connect(ip) {
                            warn!("Char-Verbindungslimit ueberschritten fuer {ip}, Verbindung abgelehnt");
                            let _ = stream.shutdown().await;
                            continue;
                        }
                        let peer_addr = stream.peer_addr().unwrap_or(addr);
                        let std_stream = match stream.into_std() {
                            Ok(s) => s,
                            Err(e) => {
                                error!("into_std Fehler für {addr}: {e}");
                                continue;
                            }
                        };
                        let _ = std_stream.set_nodelay(true);
                        let stream = match tokio::net::TcpStream::from_std(std_stream) {
                            Ok(s) => s,
                            Err(e) => {
                                error!("from_std Fehler für {addr}: {e}");
                                continue;
                            }
                        };

                        let s = Arc::clone(&state);
                        let acceptor = tls_acceptor.clone();
                        tokio::spawn(async move {
                            if let Some(acc) = &acceptor {
                                match acc.accept(stream).await {
                                    Ok(tls_stream) => {
                                        if let Err(e) = handle_client_connection(s, peer_addr, tls_stream).await {
                                            warn!("Client handler error for {peer_addr}: {e}");
                                        }
                                    }
                                    Err(e) => {
                                        error!("TLS Handshake fehlgeschlagen für {peer_addr}: {e}");
                                    }
                                }
                            } else {
                                if let Err(e) = handle_client_connection(s, peer_addr, stream).await {
                                    warn!("Client handler error for {peer_addr}: {e}");
                                }
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {e}");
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
    let client_type = body.first().copied().unwrap_or(0);
    let account_id = u32::from_le_bytes([
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
    ]);
    let auth_code = u32::from_le_bytes([
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
        body.get(8).copied().unwrap_or(0),
    ]);
    let user_level = u16::from_le_bytes([body.get(9).copied().unwrap_or(0), body.get(10).copied().unwrap_or(0)]);
    let sex = body.get(11).copied().unwrap_or(0);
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

/// Serialisiert ein `CharacterInfo` (153 Bytes, `#[repr(C, packed)]`) feldweise in den Body.
/// Kein `unsafe` — alle Felder werden explizit als Little-Endian geschrieben.
fn serialize_character_info(info: &CharacterInfo, body: &mut bytes::BytesMut) {
    body.put_u32_le(info.char_id);
    body.put_slice(&info.name);
    body.put_u16_le(info.level);
    body.put_u16_le(info.job);
    body.put_u8(info.hair_style);
    body.put_u8(info.hair_color);
    body.put_u8(info.str);
    body.put_u8(info.agi);
    body.put_u8(info.vit);
    body.put_u8(info.int_);
    body.put_u8(info.dex);
    body.put_u8(info.luk);
    body.put_u32_le(info.zeny);
    body.put_slice(&info.map_name);
    body.put_u32_le(info.options);
    body.put_i32_le(info.karma);
    body.put_i32_le(info.manner);
    body.put_u32_le(info.party_id);
    body.put_u32_le(info.guild_id);
    body.put_u32_le(info.partner_id);
    body.put_u32_le(info.father_id);
    body.put_u32_le(info.mother_id);
    body.put_u32_le(info.child_id);
    body.put_slice(&info.delete_date);
    body.put_u32_le(info.robe);
    body.put_u8(info.body_palette);
    body.put_u8(info.head_palette);
    body.put_u32_le(info.body);
    body.put_u32_le(info.weapon);
    body.put_u32_le(info.shield);
    body.put_u32_le(info.head_top);
    body.put_u32_le(info.head_mid);
    body.put_u32_le(info.head_bottom);
    body.put_u32_le(info.hair);
    body.put_u32_le(info.clothes_color);
    body.put_slice(&info._padding);
}

/// HC_ACCEPT_ENTER (0x006B, Variable) — RODecomp `AcceptEnterPacket`
/// (vendor/rodecomp-ref/Source/Client/Mode/LoginMode.cpp:142-148, Dispatcher :2339):
///   [2B id][2B length][CharacterSlotExtension: 20B][Padding: 3B][CharacterInfo × N]
/// Der Client leitet die Charakter-Anzahl als (length - 27) / sizeof(CharacterInfo) ab.
/// Es gibt KEIN `char_count: u8`-Byte. `encode_s2c` fügt [2B ID][2B TotalLen] hinzu.
fn encode_hc_accept_enter(characters: &[CharacterInfo]) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    // CharacterSlotExtension (20 Byte, RODecomp: padding_0000, code, time1, time2, padding_000D)
    body.put_slice(&[0u8; 20]);
    // padding_0018[3]
    body.put_slice(&[0u8; 3]);
    for char_info in characters {
        serialize_character_info(char_info, &mut body);
    }
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(HcAcceptEnterPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

/// HC_ACCEPT_MAKECHAR (0x006D, Fixed(157)) — Body = [packet_length: u16][CharacterInfo: 153B].
/// `encode_s2c` fügt [2B ID] hinzu (kein Längsfeld bei Fixed).
fn encode_hc_accept_makechar(char_info: &CharacterInfo) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_u16_le(HcAcceptMakecharPacket::PACKET_LEN);
    serialize_character_info(char_info, &mut body);
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(HcAcceptMakecharPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

/// Konvertiert ein `rathena_db::Character` DB-Entity in ein wire-kompatibles `CharacterInfo`.
/// Fehlende Felder (z. B. Paletten) werden auf 0/Standard gesetzt.
fn character_to_char_info(c: &rathena_db::repositories::Character) -> CharacterInfo {
    let mut name = [0u8; 24];
    let nb = c.name.as_bytes();
    let n = nb.len().min(23);
    name.get_mut(..n)
        .unwrap_or_default()
        .copy_from_slice(nb.get(..n).unwrap_or_default());

    let mut map_name = [0u8; 16];
    let mb = c.last_map.as_bytes();
    let m = mb.len().min(15);
    map_name
        .get_mut(..m)
        .unwrap_or_default()
        .copy_from_slice(mb.get(..m).unwrap_or_default());

    let mut delete_date = [0u8; 16];
    // delete_date ist i64 Unix-Timestamp -> als 8 LE-Bytes am Anfang, Rest Null
    let dd = c.delete_date.to_le_bytes();
    delete_date[..8].copy_from_slice(&dd);

    CharacterInfo {
        char_id: c.char_id,
        name,
        level: u16::try_from(c.base_level).unwrap_or(0),
        job: u16::try_from(c.class).unwrap_or(0),
        hair_style: u8::try_from(c.hair % 10).unwrap_or(0),
        hair_color: u8::try_from(c.hair_color).unwrap_or(0),
        str: c.str,
        agi: c.agi,
        vit: c.vit,
        int_: c.int,
        dex: c.dex,
        luk: c.luk,
        zeny: c.zeny,
        map_name,
        options: c.option.cast_unsigned(),
        karma: From::from(c.karma.cast_unsigned()),
        manner: From::from(c.manner.cast_unsigned()),
        party_id: c.party_id,
        guild_id: c.guild_id,
        partner_id: c.partner_id,
        father_id: c.father,
        mother_id: c.mother,
        child_id: c.child,
        delete_date,
        robe: u32::from(c.robe),
        body_palette: 0,
        head_palette: 0,
        body: u32::from(c.body),
        weapon: u32::from(c.weapon),
        shield: u32::from(c.shield),
        head_top: u32::from(c.head_top),
        head_mid: u32::from(c.head_mid),
        head_bottom: u32::from(c.head_bottom),
        hair: u32::from(c.hair),
        clothes_color: u32::from(c.clothes_color),
        _padding: [0; 3],
    }
}

/// HC_NOTIFY_ZONESVR (0x0071, Fixed(28)) — RODecomp `NotifyZoneServerPacket`
/// (LoginMode.cpp:1461-1467):
///   [2B id=0x0071][4B gid][16B mapName][4B ip][2B port] = 28 Byte, KEIN Längenfeld, ein Eintrag.
/// `encode_s2c` fügt bei Fixed nur [2B ID] hinzu — Body = [gid][mapName][ip][port] = 26 Byte.
fn encode_hc_notify_zonesvr(servers: &[(String, u16)]) -> Vec<u8> {
    // RODecomp sendet exakt einen Zone-Server-Eintrag als Fixed-28-Paket.
    let (map_name, port) = servers
        .first()
        .cloned()
        .unwrap_or_else(|| ("prontera.gat".to_string(), 5121));
    let mut body = bytes::BytesMut::new();
    body.put_u32_le(1); // gid
    let mut map_bytes = [0u8; 16];
    let mb = map_name.as_bytes();
    let m = mb.len().min(15);
    map_bytes
        .get_mut(..m)
        .unwrap_or(&mut [])
        .copy_from_slice(mb.get(..m).unwrap_or(&[]).as_ref());
    body.put_slice(&map_bytes);
    body.put_u32_le(0); // ip (Client verbindet sich über mapName, nicht über Roh-IP)
    body.put_u16_le(port);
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
) -> Result<(Vec<u8>, u32), Box<dyn std::error::Error + Send + Sync>> {
    let client_ip = match socket_addr.ip() {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => v6.to_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED),
    };

    let (_client_type, account_id, auth_code, _user_level, _sex) = match read_ch_enter_body(body) {
        Some(p) => p,
        None => {
            return Ok((encode_hc_refuse_enter(1), 0));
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
            // Keine Inter-Server-Verbindung zum Login-Server -> Dev-Modus: jeden Code akzeptieren
            None => true,
        }
    };

    if !auth_valid {
        debug!("Invalid auth_code for account {} from {}", account_id, client_ip);
        return Ok((encode_hc_refuse_enter(1), 0));
    }

    // Lade Charaktere aus MariaDB char-Tabelle und sende echte HC_ACCEPT_ENTER Char-Liste
    let characters = state.character_repo.find_by_account(account_id).await?;
    let char_infos: Vec<CharacterInfo> = characters.iter().map(character_to_char_info).collect();
    Ok((encode_hc_accept_enter(&char_infos), account_id))
}

// ---------------------------------------------------------------------------
// TCP client handler (client port 6121) — generisch über Klartext-TcpStream oder
// tokio_rustls::TlsStream<TcpStream> (wenn TLS aktiv).
// ---------------------------------------------------------------------------

async fn handle_client_connection<S>(
    state: Arc<CharState>,
    peer_addr: SocketAddr,
    mut stream: S,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let mut buffer = bytes::BytesMut::new();
    let mut shutdown_rx = state.shutdown.subscribe();
    let mut authenticated_account_id: Option<u32> = None;

    loop {
        tokio::select! {
            result = stream.read_buf(&mut buffer) => {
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
                                        if !state.rate_limiter.check_packet(peer_addr.ip()) {
                                            warn!("Char Rate-Limit ueberschritten fuer {peer_addr}, Verbindung wird geschlossen");
                                            break;
                                        }
                                        let response = match frame.packet_id {
                                            0x0065 => {
                                                let (resp, acc_id) = handle_char_login(Arc::clone(&state), peer_addr, &frame.body).await?;
                                                authenticated_account_id = Some(acc_id);
                                                Ok(resp)
                                            }
                                            0x0066 => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_SELECT_CHAR ohne CH_ENTER")?;
                                                handle_char_select(Arc::clone(&state), acc_id, peer_addr, &frame.body).await
                                            }
                                            0x0067 => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_MAKE_CHAR ohne CH_ENTER")?;
                                                handle_char_make(Arc::clone(&state), acc_id, peer_addr, &frame.body).await
                                            }
                                            0x0068 => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_DELETE_CHAR ohne CH_ENTER")?;
                                                handle_char_delete_char(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            0x02AD => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CA_REQUEST_SECOND_PASSWORD ohne CH_ENTER")?;
                                                handle_ca_request_second_password(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            0x08B8 => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_SECOND_PASSWD_ACK ohne CH_ENTER")?;
                                                handle_ch_second_passwd_ack(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            0x08BA => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_MAKE_SECOND_PASSWD ohne CH_ENTER")?;
                                                handle_ch_make_second_passwd(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            0x08BC => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_DELETE_SECOND_PASSWD ohne CH_ENTER")?;
                                                handle_ch_delete_second_passwd(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            0x08BE => {
                                                let acc_id = authenticated_account_id.ok_or("Nicht authentifiziert: CH_EDIT_SECOND_PASSWD ohne CH_ENTER")?;
                                                handle_ch_edit_second_passwd(Arc::clone(&state), acc_id, &frame.body).await
                                            }
                                            _ => {
                                                debug!("Unhandled client packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                                Ok(Vec::new())
                                            }
                                        };
                                        match response {
                                            Ok(resp) if !resp.is_empty() => {
                                                stream.write_all(&resp).await?;
                                                stream.flush().await?;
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
    state: Arc<CharState>,
    account_id: u32,
    _socket_addr: SocketAddr,
    _body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let _ = account_id;
    let zonesvr_list: Vec<(String, u16)> = state
        .map_servers
        .read()
        .iter()
        .map(|ms| (ms.name.clone(), ms.port))
        .collect();
    let zonesvr_list = if zonesvr_list.is_empty() {
        vec![("prontera.gat".to_string(), 5121)]
    } else {
        zonesvr_list
    };
    Ok(encode_hc_notify_zonesvr(&zonesvr_list))
}

async fn handle_char_make(
    state: Arc<CharState>,
    account_id: u32,
    _socket_addr: SocketAddr,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    // CH_MAKE_CHAR Body: name[22] + slot(1) + hair_style(1) + hair_color(1) + job(2) + stats(6)
    let mut name_bytes = [0u8; 22];
    let name_len = body.len().min(22);
    name_bytes
        .get_mut(..name_len)
        .unwrap_or_default()
        .copy_from_slice(body.get(..name_len).unwrap_or_default());
    let name = String::from_utf8_lossy(&name_bytes).trim_end_matches('\0').to_string();

    // Leere Char-Namen sauber ablehnen: kein Silent-Insert in `char`
    // (vermeidet Duplicate entry '' for key 'name_key'), kein unframeierter
    // Antwort-Muell, stattdessen sauberer HC_REFUSE_MAKECHAR-Refuse.
    if name.is_empty() {
        return Ok(encode_hc_deletechar_response(HcRefuseMakecharPacket::PACKET_ID, 1));
    }

    let slot = body.get(22).copied().unwrap_or(0);
    let hair_style = body.get(23).copied().unwrap_or(0) as u16;
    let hair_color = body.get(24).copied().unwrap_or(0) as u16;
    let job = u16::from_le_bytes([body.get(25).copied().unwrap_or(0), body.get(26).copied().unwrap_or(0)]);
    let str_val = body.get(27).copied().unwrap_or(0) as u16;
    let agi = body.get(28).copied().unwrap_or(0) as u16;
    let vit = body.get(29).copied().unwrap_or(0) as u16;
    let int_val = body.get(30).copied().unwrap_or(0) as u16;
    let dex = body.get(31).copied().unwrap_or(0) as u16;
    let luk = body.get(32).copied().unwrap_or(0) as u16;

    // Charakter echt in MariaDB char-Tabelle speichern
    let new_char = NewCharacter {
        account_id,
        char_num: slot,
        name: name.clone(),
        class: u32::try_from(job.cast_signed()).unwrap_or(0),
        base_level: 1,
        job_level: 1,
        base_exp: 0,
        job_exp: 0,
        zeny: 0,
        str: u8::try_from(str_val).unwrap_or(0),
        agi: u8::try_from(agi).unwrap_or(0),
        vit: u8::try_from(vit).unwrap_or(0),
        int: u8::try_from(int_val).unwrap_or(0),
        dex: u8::try_from(dex).unwrap_or(0),
        luk: u8::try_from(luk).unwrap_or(0),
        pow: 0,
        sta: 0,
        wis: 0,
        spl: 0,
        con: 0,
        crt: 0,
        max_hp: 0,
        hp: 0,
        max_sp: 0,
        sp: 0,
        max_ap: 0,
        ap: 0,
        status_point: 0,
        skill_point: 0,
        trait_point: 0,
        option: 0,
        karma: 0,
        manner: 0,
        party_id: 0,
        guild_id: 0,
        pet_id: 0,
        homun_id: 0,
        elemental_id: 0,
        hair: hair_style,
        hair_color,
        clothes_color: 0,
        body: 0,
        weapon: 0,
        shield: 0,
        head_top: 0,
        head_mid: 0,
        head_bottom: 0,
        robe: 0,
        last_map: "prontera".to_string(),
        last_x: 53,
        last_y: 111,
        last_instanceid: 0,
        save_map: "prontera".to_string(),
        save_x: 53,
        save_y: 111,
        partner_id: 0,
        online: 0,
        father: 0,
        mother: 0,
        child: 0,
        fame: 0,
        rename: 0,
        delete_date: 0,
        moves: 0,
        unban_time: 0,
        font: 0,
        uniqueitem_counter: 0,
        sex: "M".to_string(),
        hotkey_rowshift: 0,
        hotkey_rowshift2: 0,
        clan_id: 0,
        last_login: Some(0),
        title_id: 0,
        show_equip: 0,
        inventory_slots: 100,
        body_direction: 0,
        disable_call: 0,
        disable_partyinvite: 0,
        disable_showcostumes: 0,
    };

    let char_id = state.character_repo.insert(&new_char).await?;

    // charlog: Charakter-Erstellung protokollieren
    let _ = LogRepository::new((*state.db_pool).clone())
        .insert_charlog(&NewCharLog {
            char_msg: "CREATE".to_string(),
            account_id,
            char_num: slot.cast_signed(),
            name: name.clone(),
            str: u32::from(str_val),
            agi: u32::from(agi),
            vit: u32::from(vit),
            int: u32::from(int_val),
            dex: u32::from(dex),
            luk: u32::from(luk),
            hair: u8::try_from(hair_style).unwrap_or(0),
            hair_color: u32::from(hair_color),
        })
        .await;

    let char_info = CharacterInfo {
        char_id: u32::try_from(char_id).unwrap_or(0),
        name: {
            let mut n = [0u8; 24];
            let nb = name.as_bytes();
            let len = nb.len().min(23);
            n.get_mut(..len)
                .unwrap_or(&mut [])
                .copy_from_slice(nb.get(..len).unwrap_or(&[]).as_ref());
            n
        },
        level: 1,
        job,
        hair_style: u8::try_from(hair_style).unwrap_or(0),
        hair_color: u8::try_from(hair_color).unwrap_or(0),
        str: u8::try_from(str_val).unwrap_or(0),
        agi: u8::try_from(agi).unwrap_or(0),
        vit: u8::try_from(vit).unwrap_or(0),
        int_: u8::try_from(int_val).unwrap_or(0),
        dex: u8::try_from(dex).unwrap_or(0),
        luk: u8::try_from(luk).unwrap_or(0),
        zeny: 0,
        map_name: *b"prontera\0\0\0\0\0\0\0\0",
        options: 0,
        karma: 0,
        manner: 0,
        party_id: 0,
        guild_id: 0,
        partner_id: 0,
        father_id: 0,
        mother_id: 0,
        child_id: 0,
        delete_date: [0; 16],
        robe: 0,
        body_palette: 0,
        head_palette: 0,
        body: 0,
        weapon: 0,
        shield: 0,
        head_top: 0,
        head_mid: 0,
        head_bottom: 0,
        hair: u32::try_from(hair_style.cast_signed()).unwrap_or(0),
        clothes_color: 0,
        _padding: [0; 3],
    };
    Ok(encode_hc_accept_makechar(&char_info))
}

// ---------------------------------------------------------------------------
// CH_DELETE_CHAR (0x0068) + Pincode-Pakete (0x02AD, 0x08B8/BA/BC/BE)
// ---------------------------------------------------------------------------

/// HC_ACCEPT_DELETECHAR (0x006F) / HC_REFUSE_DELETECHAR (0x0070): Fixed(3), Wire = [2B ID][result: 1B].
fn encode_hc_deletechar_response(packet_id: u16, result: u8) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_u8(result);
    let encoder = PacketEncoder::new();
    encoder.encode_s2c(packet_id, &body.freeze()).unwrap_or_default()
}

/// CH_DELETE_CHAR (0x0068): Loescht den Charakter des Slots dauerhaft aus MariaDB `char`.
pub async fn handle_char_delete_char(
    state: Arc<CharState>,
    account_id: u32,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    if body.len() < 2 {
        return Ok(encode_hc_deletechar_response(HcRefuseDeletecharPacket::PACKET_ID, 1));
    }
    let slot = body.first().copied().unwrap_or(0);

    let characters = state.character_repo.find_by_account(account_id).await?;
    let character = characters.iter().find(|c| c.char_num == slot);
    let Some(character) = character else {
        warn!(
            "CH_DELETE_CHAR: Slot {} nicht gefunden fuer account {}",
            slot, account_id
        );
        return Ok(encode_hc_deletechar_response(HcRefuseDeletecharPacket::PACKET_ID, 1));
    };

    let deleted = state.character_repo.delete(character.char_id as u64).await?;
    if deleted {
        // charlog: Charakter-Löschung protokollieren
        let _ = LogRepository::new((*state.db_pool).clone())
            .insert_charlog(&NewCharLog {
                char_msg: "DELETE".to_string(),
                account_id,
                char_num: character.char_num.cast_signed(),
                name: character.name.clone(),
                str: u32::from(character.str),
                agi: u32::from(character.agi),
                vit: u32::from(character.vit),
                int: u32::from(character.int),
                dex: u32::from(character.dex),
                luk: u32::from(character.luk),
                hair: u8::try_from(character.hair).unwrap_or(0),
                hair_color: u32::from(character.hair_color),
            })
            .await;

        info!(
            "CH_DELETE_CHAR: Char {} (slot {}) von account {} gelöscht",
            character.char_id, slot, account_id
        );
        Ok(encode_hc_deletechar_response(HcAcceptDeletecharPacket::PACKET_ID, 1))
    } else {
        Ok(encode_hc_deletechar_response(HcRefuseDeletecharPacket::PACKET_ID, 1))
    }
}

/// CA_REQUEST_SECOND_PASSWORD (0x02AD): Client fragt, ob ein Pincode fuer den Account hinterlegt ist.
/// S2C-Antwort HC_SECOND_PASSWD_REQ (0x08B7): Body [is_required: 1B].
async fn handle_ca_request_second_password(
    state: Arc<CharState>,
    account_id: u32,
    _body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let pincodes = state.pincodes.read().await;
    let is_set = pincodes.contains_key(&account_id);
    drop(pincodes);
    Ok(encode_second_password_response(0x08B7, if is_set { 1 } else { 0 }))
}

/// CH_SECOND_PASSWD_ACK (0x08B8): Client uebermittelt den Pincode (4 Byte).
/// S2C-Antwort HC_SECOND_PASSWD_LOGIN (0x08B9): Body [result: 1B].
async fn handle_ch_second_passwd_ack(
    state: Arc<CharState>,
    account_id: u32,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let pincode = body.get(0..4).and_then(|slice| slice.try_into().ok()).unwrap_or([0; 4]);
    let pincodes = state.pincodes.read().await;
    let ok = pincodes.get(&account_id) == Some(&pincode);
    drop(pincodes);
    Ok(encode_second_password_response(0x08B9, if ok { 1 } else { 0 }))
}

/// CH_MAKE_SECOND_PASSWD (0x08BA): Setzt den Pincode fuer den Account.
/// S2C-Antwort HC_MAKE_SECOND_PASSWD (0x08BB): Body [result: 1B].
async fn handle_ch_make_second_passwd(
    state: Arc<CharState>,
    account_id: u32,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let pincode = body.get(0..4).and_then(|slice| slice.try_into().ok()).unwrap_or([0; 4]);
    let mut pincodes = state.pincodes.write().await;
    pincodes.insert(account_id, pincode);
    drop(pincodes);
    Ok(encode_second_password_response(0x08BB, 1))
}

/// CH_DELETE_SECOND_PASSWD (0x08BC): Entfernt den Pincode des Accounts.
/// S2C-Antwort HC_DELETE_SECOND_PASSWD (0x08BD): Body [result: 1B].
async fn handle_ch_delete_second_passwd(
    state: Arc<CharState>,
    account_id: u32,
    _body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let mut pincodes = state.pincodes.write().await;
    pincodes.remove(&account_id);
    drop(pincodes);
    Ok(encode_second_password_response(0x08BD, 1))
}

/// CH_EDIT_SECOND_PASSWD (0x08BE): Aendert den Pincode (alt[4B] + neu[4B]).
/// S2C-Antwort HC_EDIT_SECOND_PASSWD (0x08BF): Body [result: 1B].
async fn handle_ch_edit_second_passwd(
    state: Arc<CharState>,
    account_id: u32,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let (old_pincode, new_pincode): ([u8; 4], [u8; 4]) = match (
        body.get(0..4).and_then(|s| s.try_into().ok()),
        body.get(4..8).and_then(|s| s.try_into().ok()),
    ) {
        (Some(old), Some(new)) => (old, new),
        _ => return Ok(encode_second_password_response(0x08BF, 0)),
    };
    let mut pincodes = state.pincodes.write().await;
    let ok = pincodes.get(&account_id) == Some(&old_pincode);
    if ok {
        pincodes.insert(account_id, new_pincode);
    }
    drop(pincodes);
    Ok(encode_second_password_response(0x08BF, if ok { 1 } else { 0 }))
}

/// Hilfs-Encoder fuer Pincode-Antwortpakete (Fixed, Wire = [2B ID][result: 1B]).
/// Packet-IDs laut vendor/rodecomp-ref/Source/Network/Packets/PacketId.h:
/// 0x08B7 HC_SECOND_PASSWD_REQ, 0x08B9 HC_SECOND_PASSWD_LOGIN,
/// 0x08BB HC_MAKE_SECOND_PASSWD, 0x08BD HC_DELETE_SECOND_PASSWD, 0x08BF HC_EDIT_SECOND_PASSWD.
fn encode_second_password_response(packet_id: u16, result: u8) -> Vec<u8> {
    encode_hc_deletechar_response(packet_id, result)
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

fn verify_inter_server_hmac_payload(key: &[u8], server_id: u32, body: &[u8], now: u64, window: u64) -> bool {
    const MIN_BODY_LEN: usize = 4 + 8 + 32; // ServerID + Timestamp + HMAC

    if body.len() < MIN_BODY_LEN {
        return false;
    }

    let (header, mac_and_payload) = body.split_at(12);
    let payload_len = mac_and_payload.len().saturating_sub(32);
    let (payload, expected_mac) = mac_and_payload.split_at(payload_len);

    let received_server_id = u32::from_le_bytes([
        header.first().copied().unwrap_or(0),
        header.get(1).copied().unwrap_or(0),
        header.get(2).copied().unwrap_or(0),
        header.get(3).copied().unwrap_or(0),
    ]);
    let received_timestamp = u64::from_le_bytes([
        header.get(4).copied().unwrap_or(0),
        header.get(5).copied().unwrap_or(0),
        header.get(6).copied().unwrap_or(0),
        header.get(7).copied().unwrap_or(0),
        header.get(8).copied().unwrap_or(0),
        header.get(9).copied().unwrap_or(0),
        header.get(10).copied().unwrap_or(0),
        header.get(11).copied().unwrap_or(0),
    ]);

    // Server-ID muss übereinstimmen (Binding)
    if received_server_id != server_id {
        return false;
    }

    // Replay-Schutz: Timestamp darf nicht zu alt sein
    let age = if now >= received_timestamp {
        now.saturating_sub(received_timestamp)
    } else {
        return false;
    };
    if age > window {
        return false;
    }

    // HMAC-SHA256 über [ServerID][Timestamp][Payload] verifizieren (constant-time)
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = match HmacSha256::new_from_slice(key) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(&received_server_id.to_le_bytes());
    mac.update(&received_timestamp.to_le_bytes());
    mac.update(payload);
    mac.verify_slice(expected_mac).is_ok()
}

// Old-style bool wrapper kept for call sites that still expect it.
// Neue Implementierung nutzt verify_inter_server_hmac_payload mit Server-ID + Timestamp.
fn verify_inter_server_hmac(state: &CharState, body: &[u8]) -> bool {
    if !state.hmac_required {
        return true;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    verify_inter_server_hmac_payload(&state.hmac_key, state.server_id, body, now, 300)
}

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
    .map_err(|e| e.to_string())? // Extract Result<TcpStream, io::Error> from timeout
    .map_err(|e| e.to_string())?; // Extract TcpStream from inner Result

    let mut stream = stream;

    // HMAC Auth-Paket im Format [ServerID: u32 LE][Timestamp: u64 LE][Payload][HMAC: 32B]
    let server_id: u32 = state.server_id;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    // Payload: ServerID + Timestamp + Dummy-Daten (28 Bytes, wie bisher)
    let mut payload_body = bytes::BytesMut::new();
    payload_body.put_slice(&server_id.to_le_bytes());
    payload_body.put_slice(&now.to_le_bytes());
    payload_body.put_slice(&[0u8; 28]);
    let payload_vec = payload_body.freeze().to_vec();

    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(&state.hmac_key).map_err(|e| e.to_string())?;
    mac.update(&server_id.to_le_bytes());
    mac.update(&now.to_le_bytes());
    mac.update(&[0u8; 28]); // Dummy-Payload, HMAC deckt [ServerID][Timestamp][Payload] ab
    let mac_bytes = mac.finalize().into_bytes();

    let total_len: u16 = u16::try_from(4usize.saturating_add(payload_vec.len()).saturating_add(mac_bytes.len()))
        .map_err(|e| e.to_string())?;

    let mut wire = bytes::BytesMut::new();
    wire.put_slice(&0x2712u16.to_le_bytes()); // Packet ID
    wire.put_slice(&total_len.to_le_bytes()); // Total Length (Variable Format)
    wire.extend_from_slice(&payload_vec); // [ServerID][Timestamp][Payload]
    wire.extend_from_slice(&mac_bytes); // HMAC

    let _ = timeout(Duration::from_secs(10), stream.write_all(&wire.freeze()))
        .await
        .map_err(|e| e.to_string())?;

    let mut ack_buf = [0u8; 4];
    let _ = timeout(Duration::from_secs(10), stream.read_exact(&mut ack_buf))
        .await
        .map_err(|e| e.to_string())?;

    assert_eq!(&ack_buf[0..2], &[0x12, 0x27], "Inter-Server-Ack hat falsche Paket-ID");

    info!("Char-Server bei Login-Server registriert: {}", login_inter_addr);
    Ok(())
}

// ---------------------------------------------------------------------------
// main() entry point for the binary
// ---------------------------------------------------------------------------

pub async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = rathena_common::observability::init_tracing_with_correlation(
        rathena_common::observability::TracingConfig::default(),
    );
    info!("Starting rathena-char server...");

    let config_path = std::env::var("CHAR_CONFIG_PATH").unwrap_or_else(|_| "conf/char_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    // Shutdown-Token + Phase-1-Stopper (WP-14.4).
    let shutdown = CancellationToken::new();
    let mut shutdown_manager = ShutdownManager::new();
    shutdown_manager.register(Arc::new(AcceptLoopStopper::new("char_accept_loop", {
        let shutdown = shutdown.clone();
        move || shutdown.cancel()
    })));

    let state = build_char_state(yaml_config, Arc::new(shutdown_manager)).await?;
    let client_addr: SocketAddr = "127.0.0.1:6121".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6122".parse()?;

    let (c_addr, i_addr) = start_char_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    info!("rathena-char server started: client={}, inter={}", c_addr, i_addr);
    info!("Press Ctrl+C to stop.");

    let shutdown_handle = tokio::spawn(async move {
        tokio::signal::ctrl_c().await.ok();
        info!("Shutdown signal received, initiating graceful shutdown...");
        if let Err(e) = state.shutdown_manager.shutdown().await {
            for err in e {
                warn!("Graceful shutdown error: {}", err);
            }
        }
        state.shutdown.trigger().ok();
    });

    // ... (HTTP server would be awaited here in the binary; this entry point only models the flow)
    let _ = shutdown_handle.await;
    info!("rathena-char server stopped gracefully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use std::time::{SystemTime, UNIX_EPOCH};

    type HmacSha256 = Hmac<Sha256>;

    /// Compute HMAC-SHA256 over [server_id][timestamp][payload].
    /// HMAC-SHA256 accepts every key length, so `new_from_slice` never fails here;
    /// `#[allow]` is required because `server.rs` denies `unwrap` crate-wide (no test allow-list).
    #[allow(clippy::unwrap_used)]
    fn compute_hmac(key: &[u8], server_id: u32, timestamp: u64, payload: &[u8]) -> Vec<u8> {
        let mut mac = HmacSha256::new_from_slice(key).unwrap();
        mac.update(&server_id.to_le_bytes());
        mac.update(&timestamp.to_le_bytes());
        mac.update(payload);
        mac.finalize().into_bytes().to_vec()
    }

    /// Build a valid inter-server auth body: [server_id][timestamp][payload][HMAC].
    fn build_valid_body(key: &[u8], server_id: u32, timestamp: u64, payload: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&server_id.to_le_bytes());
        body.extend_from_slice(&timestamp.to_le_bytes());
        body.extend_from_slice(payload);
        let mac = compute_hmac(key, server_id, timestamp, payload);
        body.extend_from_slice(&mac);
        body
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_valid() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let payload = b"hello world";
        let body = build_valid_body(key, server_id, now, payload);
        assert!(
            verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "valid HMAC with matching server_id must be accepted"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_wrong_server_id_rejected() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let wrong_server_id: u32 = 2;
        let now = now_secs();
        let payload = b"hello world";
        let body = build_valid_body(key, server_id, now, payload);
        assert!(
            !verify_inter_server_hmac_payload(key, wrong_server_id, &body, now, 300),
            "HMAC with wrong server_id must be rejected (server-ID binding)"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_replay_old_timestamp_rejected() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let old_timestamp = now.saturating_sub(600); // 10 min ago, outside 300s window
        let payload = b"hello world";
        let body = build_valid_body(key, server_id, old_timestamp, payload);
        assert!(
            !verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "HMAC with timestamp outside replay window must be rejected"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_future_timestamp_rejected() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let future_timestamp = now + 600; // 10 min in the future
        let payload = b"hello world";
        let body = build_valid_body(key, server_id, future_timestamp, payload);
        assert!(
            !verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "HMAC with future timestamp must be rejected"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_too_short_body_rejected() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let body = vec![0u8; 8]; // < MIN_BODY_LEN (4 + 8 + 32 = 12)
        assert!(
            !verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "body shorter than 12 bytes must be rejected"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_tampered_hmac_rejected() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let payload = b"hello world";
        let mut body = build_valid_body(key, server_id, now, payload);
        // Tamper with the last byte of the HMAC
        let mac_start = body.len() - 32;
        if let Some(byte) = body.get_mut(mac_start) {
            *byte ^= 0xFF;
        }
        assert!(
            !verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "tampered HMAC must be rejected (constant-time verification)"
        );
    }

    #[test]
    fn test_verify_inter_server_hmac_payload_exact_window_boundary() {
        let key = b"test_key_32_bytes_long!!";
        let server_id: u32 = 1;
        let now = now_secs();
        let payload = b"boundary test";
        // Timestamp exactly 300s old -> should still be accepted (age <= window)
        let boundary_timestamp = now.saturating_sub(300);
        let body = build_valid_body(key, server_id, boundary_timestamp, payload);
        assert!(
            verify_inter_server_hmac_payload(key, server_id, &body, now, 300),
            "HMAC at exact window boundary (300s) must be accepted"
        );

        // Timestamp 301s old -> should be rejected
        let just_outside_timestamp = now.saturating_sub(301);
        let body2 = build_valid_body(key, server_id, just_outside_timestamp, payload);
        assert!(
            !verify_inter_server_hmac_payload(key, server_id, &body2, now, 300),
            "HMAC 301s old must be rejected"
        );
    }
}
