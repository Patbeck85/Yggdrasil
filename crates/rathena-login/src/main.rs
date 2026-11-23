//! rAthena Login Server - Main Entry Point
//! Implements REM-4.1: Login server with MariaDB auth, rate limiting,
//! inter-server communication, and health endpoints.
//!
//! Uses rathena_login library crate - does NOT re-declare modules.

use axum::{
    extract::State,
    response::Json,
    routing::get,
    Router,
};
use bytes::BufMut;
use rathena_common::crypto::auth_hash::{md5_hex, verify_md5_hex};
use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_common::observability::{init_tracing, MetricsExporter, NoopMetricsExporter, TracingConfig};
use rathena_db::{PoolConfig, ResilientPool};
use rathena_login::{
    account::{AccountRepository, SqlAccountRepository},
    ipban::IpBanService,
    loginclif::LoginClifHandler,
    loginchrif::LoginCharHandler,
    loginlog::LoginLogService,
    shared::{AuthNode, CharServerSession, SharedLoginState},
    LoginServerConfig,
};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder};
use rathena_protocol::login_char_packets::{
    AcAcceptLoginPacket, AcRefuseLoginPacket, CaLoginPacket,
};
use serde::Deserialize;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::signal;
use tracing::{error, info, warn};

// ---------------------------------------------------------------------------
// Configuration (YAML)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct LoginConfigYaml {
    bind_ip: Option<String>,
    bind_port: Option<u16>,
    db_hostname: Option<String>,
    db_port: Option<u16>,
    db_username: Option<String>,
    db_password: Option<String>,
    db_database: Option<String>,
    char_server_port: Option<u16>,
    char_server_ip: Option<String>,
    inter_server_user: Option<String>,
    inter_server_pass: Option<String>,
    hmac_key: Option<String>,
    hmac_required: Option<bool>,
    http_bind_ip: Option<String>,
    http_bind_port: Option<u16>,
    log_level: Option<String>,
    vip_enabled: Option<bool>,
    ip_ban_enabled: Option<bool>,
    ip_ban_duration: Option<u32>,
    auth_timeout: Option<u64>,
    server_name: Option<String>,
    server_id: Option<u32>,
}

impl Default for LoginConfigYaml {
    fn default() -> Self {
        Self {
            bind_ip: Some("0.0.0.0".to_string()),
            bind_port: Some(6900),
            db_hostname: Some("localhost".to_string()),
            db_port: Some(3306),
            db_username: Some("ragnarok".to_string()),
            db_password: Some("ragnarok".to_string()),
            db_database: Some("ragnarok".to_string()),
            char_server_port: Some(6901),
            char_server_ip: Some("127.0.0.1".to_string()),
            inter_server_user: Some("server".to_string()),
            inter_server_pass: Some("server_pass".to_string()),
            hmac_key: Some("".to_string()),
            hmac_required: Some(true),
            http_bind_ip: Some("0.0.0.0".to_string()),
            http_bind_port: Some(6902),
            log_level: Some("info".to_string()),
            vip_enabled: Some(false),
            ip_ban_enabled: Some(true),
            ip_ban_duration: Some(3600),
            auth_timeout: Some(30),
            server_name: Some("rathena-login".to_string()),
            server_id: Some(1),
        }
    }
}

fn load_config(path: &str) -> Result<LoginConfigYaml, Box<dyn std::error::Error + Send + Sync>> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read config {path}: {e}"))?;
    let yaml_content: String = content
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with('#') && !trimmed.is_empty()
        })
        .collect::<Vec<&str>>()
        .join("\n");
    let config: LoginConfigYaml = serde_yaml::from_str(&yaml_content)
        .map_err(|e| format!("Failed to parse config: {e}"))?;
    Ok(config)
}

fn build_login_config(yaml: &LoginConfigYaml) -> LoginServerConfig {
    let db_url = format!(
        "mysql://{}:{}@{}:{}/{}",
        yaml.db_username.as_deref().unwrap_or("ragnarok"),
        yaml.db_password.as_deref().unwrap_or("ragnarok"),
        yaml.db_hostname.as_deref().unwrap_or("localhost"),
        yaml.db_port.unwrap_or(3306),
        yaml.db_database.as_deref().unwrap_or("ragnarok")
    );

    LoginServerConfig {
        bind_ip: yaml.bind_ip.clone().unwrap_or_default(),
        port: yaml.bind_port.unwrap_or(6900),
        pool_config: PoolConfig {
            database_url: db_url,
            max_connections: 10,
            min_connections: 2,
            acquire_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(600),
            max_lifetime: Duration::from_secs(1800),
            sqlx_offline: false,
            retry: rathena_db::RetryConfig::default(),
        },
        vip_enabled: yaml.vip_enabled.unwrap_or(false),
        vip_group: 5,
        vip_sys: Default::default(),
        ipban_config: Default::default(),
        loginlog_config: Default::default(),
        new_account_flag: true,
        acc_name_min_length: 6,
        password_min_length: 6,
        use_md5_passwords: false,
        group_id_to_connect: -1,
        min_group_id_to_connect: -1,
        chars_per_account: 9,
        dynamic_pass_failure_ban: false,
        log_login: true,
        date_format: "%Y-%m-%d %H:%M:%S".to_string(),
        ipban_enabled: yaml.ip_ban_enabled.unwrap_or(true),
        subnet: Default::default(),
        auth_timeout: yaml.auth_timeout.unwrap_or(30),
        sro_enabled: false,
        sro_keys: [0, 0, 0],
        max_char_servers: 32,
    }
}

// ---------------------------------------------------------------------------
// App state (uses library types)
// ---------------------------------------------------------------------------

struct AppState {
    config: LoginServerConfig,
    account_repo: Arc<SqlAccountRepository>,
    ipban_service: Arc<IpBanService>,
    loginlog_service: Arc<LoginLogService>,
    shared_state: Arc<SharedLoginState>,
    #[allow(dead_code)]
    loginclif_handler: LoginClifHandler,
    #[allow(dead_code)]
    loginchrif_handler: LoginCharHandler,
    shutdown: Arc<ShutdownCoordinator>,
    hmac_key: Vec<u8>,
    hmac_required: bool,
    metrics_exporter: NoopMetricsExporter,
}

impl AppState {
    fn ipban_enabled(&self) -> bool {
        self.config.ipban_enabled
    }
}

// ---------------------------------------------------------------------------
// Packet helpers
// ---------------------------------------------------------------------------

fn read_ca_login_packet(body: &[u8]) -> Option<(String, String)> {
    if body.len() < 51 {
        return None;
    }
    let _version = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    let _client_type = body[4];
    let account_name = String::from_utf8_lossy(&body[5..28])
        .trim_matches(char::from(0))
        .trim()
        .to_string();
    let password = String::from_utf8_lossy(&body[28..51])
        .trim_matches(char::from(0))
        .trim()
        .to_string();
    Some((account_name, password))
}

fn encode_accept_login(
    auth_code: u32,
    login_id1: u32,
    login_id2: u32,
    account_id: u32,
    last_login_ip: u32,
    last_login_time: &[u8; 24],
    sex: u8,
) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_slice(&auth_code.to_le_bytes());
    body.put_slice(&login_id1.to_le_bytes());
    body.put_slice(&login_id2.to_le_bytes());
    body.put_slice(&account_id.to_le_bytes());
    body.put_slice(&last_login_ip.to_le_bytes());
    body.put_slice(last_login_time);
    body.put_u8(sex);
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(AcAcceptLoginPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

fn encode_refuse_login(result: u8) -> Vec<u8> {
    let packet = AcRefuseLoginPacket::new(result);
    let mut body = bytes::BytesMut::new();
    body.put_slice(&packet.packet_id.to_le_bytes());
    body.put_u8(packet.result);
    body.put_slice(&packet.block_date);
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(AcRefuseLoginPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Login flow
// ---------------------------------------------------------------------------

async fn handle_client_login(
    state: Arc<AppState>,
    socket_addr: SocketAddr,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let client_ip = match socket_addr.ip() {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => v6.to_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED),
    };

    // 1. Check IP ban
    if state.ipban_enabled() {
        match state.ipban_service.check(client_ip).await {
            Ok(is_banned) => {
                if is_banned {
                    let _ = state
                        .loginlog_service
                        .log(client_ip, "", 0, "IP banned")
                        .await;
                    return Ok(encode_refuse_login(1));
                }
            }
            Err(e) => {
                warn!("IP ban check failed for {}: {}", client_ip, e);
            }
        }
    }

    // 2. Parse CA_LOGIN packet
    let (userid, password) = match read_ca_login_packet(body) {
        Some(p) => p,
        None => {
            return Ok(encode_refuse_login(1));
        }
    };

    if userid.is_empty() {
        return Ok(encode_refuse_login(1));
    }

    // 3. Look up account by userid
    match state.account_repo.load_str(&userid).await {
        Ok(account) => {
            // Check if banned
            if account.state != 0 {
                let _ = state
                    .loginlog_service
                    .log(client_ip, &userid, 0, "Account banned/expired")
                    .await;
                return Ok(encode_refuse_login(1));
            }

            // 4. Verify password
            let password_valid = if state.config.use_md5_passwords {
                let expected_hash = md5_hex(password.as_bytes());
                verify_md5_hex(&account.user_pass, &expected_hash)
            } else {
                account.user_pass == password
            };

            if !password_valid {
                let _ = state.ipban_service.log_failure(client_ip).await;
                let _ = state
                    .loginlog_service
                    .log_failed_password(client_ip, &userid)
                    .await;
                return Ok(encode_refuse_login(1));
            }

            // 5. Login success - update last login
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as u32;
            let mut updated_account = account.clone();
            updated_account.logincount = updated_account.logincount.saturating_add(1);
            updated_account.lastlogin = Some(
                chrono::DateTime::from_timestamp(now as i64, 0)
                    .unwrap_or_default()
                    .naive_utc(),
            );
            updated_account.last_ip = client_ip.to_string();

            let _ = state.account_repo.save(&updated_account, false).await;

            let _ = state.loginlog_service.log_success(client_ip, &userid).await;

            // 6. Generate auth code and login IDs
            let auth_code: u32 = rand::random();
            let login_id1: u32 = rand::random();
            let login_id2: u32 = rand::random();

            // Store auth node for char server validation
            let sex_char = match updated_account.sex {
                rathena_login::account::Sex::Male => 'M',
                rathena_login::account::Sex::Female => 'F',
                rathena_login::account::Sex::Server => 'S',
            };
            let auth_node = AuthNode {
                account_id: updated_account.account_id,
                login_id1,
                login_id2,
                sex: sex_char,
                ip: u32::from_be_bytes([0, 0, 0, 0]),
                clienttype: 0,
                expiry: now as u64 + state.config.auth_timeout,
            };
            state
                .shared_state
                .auth_db
                .write()
                .insert(updated_account.account_id, auth_node);

            let mut time_buf = [0u8; 24];
            let time_str = format!("{now}");
            time_buf[..time_str.len().min(24)].copy_from_slice(time_str.as_bytes());

            Ok(encode_accept_login(
                auth_code,
                login_id1,
                login_id2,
                updated_account.account_id,
                0,
                &time_buf,
                if sex_char == 'F' { 1 } else { 0 },
            ))
        }
        Err(rathena_login::account::AccountRepoError::NotFound) => {
            let _ = state
                .loginlog_service
                .log_failed_account(client_ip, &userid)
                .await;
            Ok(encode_refuse_login(0))
        }
        Err(e) => {
            error!("Account lookup failed for {}: {}", userid, e);
            Ok(encode_refuse_login(1))
        }
    }
}

// ---------------------------------------------------------------------------
// TCP client handler (port 6900)
// ---------------------------------------------------------------------------

async fn handle_client_connection(
    state: Arc<AppState>,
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
                            buffer.extend_from_slice(&data);
                        }

                        loop {
                            match decoder.decode_next_c2s() {
                                Ok(Some(frame)) => {
                                    let response = match frame.packet_id {
                                        CaLoginPacket::PACKET_ID => {
                                            handle_client_login(Arc::clone(&state), peer_addr, &frame.body).await
                                        }
                                        _ => {
                                            warn!("Unhandled client packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                            Ok(Vec::new())
                                        }
                                    };

                                    match response {
                                        Ok(resp) if !resp.is_empty() => {
                                            if let Err(e) = write_half.write_all(&resp).await {
                                                error!("Failed to write response to {}: {}", peer_addr, e);
                                                break;
                                            }
                                        }
                                        Err(e) => {
                                            error!("Login handler error for {}: {}", peer_addr, e);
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

// ---------------------------------------------------------------------------
// Inter-server handler (port 6901) - Char server connections
// ---------------------------------------------------------------------------

async fn handle_inter_server_connection(
    state: Arc<AppState>,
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
                            buffer.extend_from_slice(&data);
                        }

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
                                        let mut session = CharServerSession {
                                            server_id: 0,
                                            name: String::new(),
                                            ip: 0,
                                            port: 0,
                                            server_type: 0,
                                            new_display: 0,
                                            users: 0,
                                            authenticated: true,
                                        };
                                        let _ = state
                                            .loginchrif_handler
                                            .process_packet(0, &mut session, &frame.body)
                                            .await;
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

fn verify_inter_server_hmac(state: &AppState, body: &[u8]) -> bool {
    if !state.hmac_required {
        return true;
    }
    if body.len() < 32 {
        return false;
    }
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let mut mac = match HmacSha256::new_from_slice(&state.hmac_key) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(body);
    mac.verify_slice(&body[body.len() - 32..]).is_ok()
}

// ---------------------------------------------------------------------------
// HTTP routes (axum with State extractor)
// ---------------------------------------------------------------------------

async fn healthz(State(_state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    let body = serde_json::json!({"status": "healthy"});
    Ok(Json(body))
}

async fn readyz(State(_state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    Ok(Json(serde_json::json!({"status": "ready"})))
}

async fn metrics(State(state): State<Arc<AppState>>) -> Result<String, axum::http::StatusCode> {
    let metrics_text = state.metrics_exporter.export();
    Ok(format!(
        "# HELP login_up Login server is up\n# TYPE login_up gauge\nlogin_up 1\n{}",
        metrics_text
    ))
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = init_tracing(TracingConfig::default());
    info!("Starting rathena-login server...");

    let config_path = std::env::var("LOGIN_CONFIG_PATH")
        .unwrap_or_else(|_| "conf/login_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    let login_config = build_login_config(&yaml_config);
    info!(
        "Login server config: bind={}:{}, db={}",
        login_config.bind_ip, login_config.port,
        login_config.pool_config.database_url
    );

    let pool = Arc::new(ResilientPool::new(login_config.pool_config.clone()).await?);
    info!("Database pool created");

    let account_repo = Arc::new(SqlAccountRepository::new(
        pool.clone(),
        login_config.vip_enabled,
        login_config.vip_group,
    ));
    account_repo.init().await?;
    info!("Account repository initialized");

    let ipban_service = Arc::new(IpBanService::new(
        pool.clone(),
        Default::default(),
    ));
    ipban_service.init().await?;
    info!("IP ban service initialized");

    let loginlog_service = Arc::new(LoginLogService::new(
        pool.clone(),
        Default::default(),
    ));
    loginlog_service.init().await?;
    info!("Login log service initialized");

    let shared_state = Arc::new(SharedLoginState::new(
        login_config.subnet.clone(),
        login_config.max_char_servers,
    ));
    let sro_engine = Arc::new(rathena_protocol::obfuscation::SRPacketR2Engine::new());

    let loginclif_handler = LoginClifHandler::new(
        Arc::new(login_config.clone()),
        account_repo.clone(),
        ipban_service.clone(),
        loginlog_service.clone(),
        shared_state.clone(),
        sro_engine,
    );

    let account_reg2 = rathena_login::account_reg::AccountReg2Service::new(
        (*pool).clone(),
        rathena_login::account_reg::AccountReg2Config::default(),
    )
    .await?;

    let loginchrif_handler = LoginCharHandler::new(
        Arc::new(login_config.clone()),
        account_repo.clone(),
        Arc::new(account_reg2),
        loginlog_service.clone(),
        shared_state.clone(),
        0,
    );

    let hmac_key = if let Some(key) = &yaml_config.hmac_key {
        if key.is_empty() {
            rand::random::<[u8; 32]>().to_vec()
        } else {
            hex::decode(key).unwrap_or_else(|_| key.as_bytes().to_vec())
        }
    } else {
        rand::random::<[u8; 32]>().to_vec()
    };
    let hmac_required = yaml_config.hmac_required.unwrap_or(true);

    let state = Arc::new(AppState {
        config: login_config.clone(),
        account_repo,
        ipban_service,
        loginlog_service,
        shared_state,
        loginclif_handler,
        loginchrif_handler,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        hmac_key,
        hmac_required,
        metrics_exporter: NoopMetricsExporter,
    });

    // 1. Start TCP listener (client connections, port 6900)
    let client_addr = SocketAddr::new(
        login_config
            .bind_ip
            .parse::<std::net::IpAddr>()
            .unwrap_or(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        login_config.port,
    );
    let client_listener = TcpListener::bind(client_addr).await?;
    info!("Listening for client connections on {}", client_addr);

    let state_client = Arc::clone(&state);
    let client_handle = tokio::spawn(async move {
        loop {
            match client_listener.accept().await {
                Ok((stream, addr)) => {
                    let s = Arc::clone(&state_client);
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
    });

    // 2. Start inter-server listener (char server, port 6901)
    let inter_addr = SocketAddr::new(
        std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        yaml_config.char_server_port.unwrap_or(6901),
    );
    let inter_listener = TcpListener::bind(inter_addr).await?;
    info!("Listening for inter-server connections on {}", inter_addr);

    let state_inter = Arc::clone(&state);
    let inter_handle = tokio::spawn(async move {
        loop {
            match inter_listener.accept().await {
                Ok((stream, addr)) => {
                    let s = Arc::clone(&state_inter);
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
    });

    // 3. Start HTTP server (health/metrics, port 6902)
    let http_addr = SocketAddr::new(
        yaml_config
            .http_bind_ip
            .as_deref()
            .unwrap_or("0.0.0.0")
            .parse::<std::net::IpAddr>()
            .unwrap_or(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        yaml_config.http_bind_port.unwrap_or(6902),
    );

    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .with_state(Arc::clone(&state));

    let state_http = Arc::clone(&state);
    let http_handle = tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(http_addr).await {
            Ok(l) => l,
            Err(e) => {
                error!("Failed to bind HTTP address {}: {}", http_addr, e);
                return;
            }
        };
        info!("HTTP health/metrics listening on {}", http_addr);
        if let Err(e) = axum::serve(listener, app).await {
            error!("HTTP server error: {}", e);
        }
        info!("HTTP server shutting down");
        let _ = state_http;
    });

    info!("rathena-login server started. Press Ctrl+C to stop.");
    signal::ctrl_c().await.ok();
    info!("Shutdown signal received, initiating graceful shutdown...");

    state.shutdown.trigger()?;

    let _ = client_handle.await;
    let _ = inter_handle.await;
    let _ = http_handle.await;

    state.ipban_service.shutdown().await;
    pool.shutdown().await;

    info!("rathena-login server stopped gracefully.");
    Ok(())
}
