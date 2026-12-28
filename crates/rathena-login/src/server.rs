//! Server-Modul: Startet den rathena-login TCP- und Inter-Server-Server.
//! Wird von main.rs (Binary) und von Integrationstests verwendet.

use crate::{
    account::{AccountRepository, SqlAccountRepository},
    ipban::IpBanService,
    login_attempt_limiter::{LoginAttemptLimiter, LoginLimitError},
    loginchrif::LoginCharHandler,
    loginclif::LoginClifHandler,
    loginlog::LoginLogService,
    shared::{AuthNode, CharServerSession, SharedLoginState},
    LoginServerConfig,
};
use bytes::{Buf, BufMut, BytesMut};
use chrono::DateTime;
use rathena_common::crypto::auth_hash::{md5_hex, verify_md5_hex};
use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_common::hot_reload::ConfigHandle;
use rathena_common::observability::{init_tracing_with_correlation, TracingConfig};
use rathena_common::server_mode::MaintenanceConfig;
use rathena_common::{
    counter_inc, gauge_add, with_correlation_id_async, AcceptLoopStopper, CorrelationId, GracefulShutdown,
    ShutdownManager,
};
use rathena_db::{PoolConfig, ResilientPool};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder};
use rathena_protocol::login_char_packets::{AcAcceptLoginPacket, AcRefuseLoginPacket, CaLoginPacket};
use rathena_protocol::rate_limit::RateLimiter;
use serde::Deserialize;
use std::fs;
use std::io::BufReader;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::signal;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

// ---------------------------------------------------------------------------
// LoginError – stark typisierte Fehler für den Server-Start
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Konnte Client-Listener nicht binden: {0}")]
    ClientBind(String),
    #[error("Konnte Inter-Server-Listener nicht binden: {0}")]
    InterBind(String),
    #[error("Server-Fehler: {0}")]
    Server(String),
}

// ---------------------------------------------------------------------------
// Configuration (YAML)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]

pub struct LoginConfigYaml {
    pub bind_ip: Option<String>,
    pub bind_port: Option<u16>,
    pub db_hostname: Option<String>,
    pub db_port: Option<u16>,
    pub db_username: Option<String>,
    pub db_password: Option<String>,
    pub db_database: Option<String>,
    pub char_server_port: Option<u16>,
    pub char_server_ip: Option<String>,
    pub inter_server_user: Option<String>,
    pub inter_server_pass: Option<String>,
    pub hmac_key: Option<String>,
    pub hmac_required: Option<bool>,
    pub http_bind_ip: Option<String>,
    pub http_bind_port: Option<u16>,
    pub log_level: Option<String>,
    pub vip_enabled: Option<bool>,
    pub ip_ban_enabled: Option<bool>,
    pub ip_ban_duration: Option<u32>,
    pub auth_timeout: Option<u64>,
    pub server_name: Option<String>,
    pub server_id: Option<u32>,
    /// TLS 1.3 enabled (tokio-rustls). Default false — Klartext-E2E-Tests laufen weiter.
    pub tls_enabled: Option<bool>,
    /// Path to server certificate (PEM). Required if tls_enabled.
    pub tls_cert_path: Option<String>,
    /// Path to server private key (PKCS#8 PEM). Required if tls_enabled.
    pub tls_key_path: Option<String>,
}

pub fn load_config(path: &str) -> Result<LoginConfigYaml, Box<dyn std::error::Error + Send + Sync>> {
    let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read config {path}: {e}"))?;
    let yaml_content: String = content
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with('#') && !trimmed.is_empty()
        })
        .collect::<Vec<&str>>()
        .join("\n");
    let config: LoginConfigYaml =
        serde_yaml::from_str(&yaml_content).map_err(|e| format!("Failed to parse config: {e}"))?;
    Ok(config)
}

pub fn build_login_config(
    yaml: &LoginConfigYaml,
) -> Result<LoginServerConfig, Box<dyn std::error::Error + Send + Sync>> {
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

    Ok(LoginServerConfig {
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
            circuit_breaker: rathena_db::CircuitBreakerConfig::default(),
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
        tls_enabled: yaml.tls_enabled.unwrap_or(false),
        tls_cert_path: yaml.tls_cert_path.clone(),
        tls_key_path: yaml.tls_key_path.clone(),
    })
}

// ---------------------------------------------------------------------------
// LoginState – shared server state (ersetzt AppState)
// ---------------------------------------------------------------------------

pub struct LoginState {
    pub config: LoginServerConfig,
    pub account_repo: Arc<SqlAccountRepository>,
    pub ipban_service: Arc<IpBanService>,
    pub loginlog_service: Arc<LoginLogService>,
    pub shared_state: Arc<SharedLoginState>,

    pub loginclif_handler: LoginClifHandler,

    pub loginchrif_handler: LoginCharHandler,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub hmac_key: Vec<u8>,
    pub hmac_required: bool,
    pub maintenance: Arc<std::sync::RwLock<MaintenanceConfig>>,
    /// Per-IP Rate Limiter (Token-Bucket) für Accept- und Packet-Loops.
    pub rate_limiter: Arc<RateLimiter>,
    /// Account-basierter Login-Versuchs-Limiter gegen verteiltes Brute-Force.
    pub login_attempt_limiter: Arc<LoginAttemptLimiter>,
    /// Geordneter Graceful Shutdown Manager für alle Server-Komponenten.
    pub shutdown_manager: Arc<ShutdownManager>,
    /// ConfigHandle für Hot-Reload aller conf/ Dateien (WP-14.9).
    pub config_handle: Arc<ConfigHandle>,
}

/// Baut den LoginState aus einer YAML-Konfiguration (Pool, Repos, Handler, HMAC-Key).
pub async fn build_login_state(
    yaml: LoginConfigYaml,
    mut shutdown_manager: Arc<ShutdownManager>,
) -> Result<Arc<LoginState>, Box<dyn std::error::Error + Send + Sync>> {
    let login_config = build_login_config(&yaml)?;

    let pool = Arc::new(ResilientPool::new(login_config.pool_config.clone()).await?);
    info!("Database pool created");

    // DB-Pool in den Shutdown-Manager einhängen (Phase CloseResources — laeuft nach FlushState).
    if let Some(m) = Arc::get_mut(&mut shutdown_manager) {
        m.register(Arc::clone(&pool) as Arc<dyn GracefulShutdown>);
    }

    let account_repo = Arc::new(SqlAccountRepository::new(
        pool.clone(),
        login_config.vip_enabled,
        login_config.vip_group,
    ));
    account_repo.init().await?;
    info!("Account repository initialized");

    let ipban_service = Arc::new(IpBanService::new(pool.clone(), Default::default()));
    ipban_service.init().await?;
    info!("IP ban service initialized");

    let loginlog_service = Arc::new(LoginLogService::new(pool.clone(), Default::default()));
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

    let account_reg2 =
        crate::account_reg::AccountReg2Service::new((*pool).clone(), crate::account_reg::AccountReg2Config::default())
            .await?;

    let loginchrif_handler = LoginCharHandler::new(
        Arc::new(login_config.clone()),
        account_repo.clone(),
        Arc::new(account_reg2),
        loginlog_service.clone(),
        shared_state.clone(),
    );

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

    // Wartungsmodus-Konfiguration laden (ADMIN-3).
    let maintenance_config = MaintenanceConfig::load("conf").unwrap_or_else(|e| {
        warn!("Konnte login_maintenance.yml nicht laden ({}), Wartungsmodus aus", e);
        MaintenanceConfig::default()
    });
    let maintenance = Arc::new(std::sync::RwLock::new(maintenance_config));
    let rate_limiter = Arc::new(RateLimiter::default());
    let login_attempt_limiter = Arc::new(LoginAttemptLimiter::new());

    let conf_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("conf");
    let config_handle =
        Arc::new(ConfigHandle::new(&conf_dir).map_err(|e| format!("Failed to create ConfigHandle: {e}"))?);

    Ok(Arc::new(LoginState {
        config: login_config,
        account_repo,
        ipban_service,
        loginlog_service,
        shared_state,
        loginclif_handler,
        loginchrif_handler,
        shutdown: Arc::new(ShutdownCoordinator::new()),
        hmac_key,
        hmac_required,
        maintenance,
        rate_limiter,
        login_attempt_limiter,
        shutdown_manager,
        config_handle: Arc::clone(&config_handle),
    }))
}

// ---------------------------------------------------------------------------
// start_login_listeners – bindet beide Listener und spawnet die Accept-Loops
// ---------------------------------------------------------------------------

/// Startet den Client-Listener (CA_LOGIN 0x0064 -> 0x0069/0x006A) und den
/// Inter-Server-Listener (HMAC-Registrierung 0x2712). Gibt die tatsächlichen
/// gebundenen Adressen zurueck (wichtig für "127.0.0.1:0").
///
/// Wenn `state.config.tls_enabled` ist, wird ein `tokio_rustls::TlsAcceptor`
/// aus dem konfigurierten Zertifikat/Key gebaut und jede Client-Verbindung
/// vor dem Packet-Handling durch den TLS-Handshake geschickt.
pub async fn start_login_listeners(
    state: Arc<LoginState>,
    client_addr: SocketAddr,
    inter_addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<(SocketAddr, SocketAddr), LoginError> {
    // --- Optional: TLS-Acceptor bauen (nur wenn tls_enabled == true) ---
    let tls_acceptor =
        if state.config.tls_enabled {
            let cert_path =
                state.config.tls_cert_path.clone().ok_or_else(|| {
                    LoginError::Server("tls_enabled=true aber tls_cert_path nicht gesetzt".to_string())
                })?;
            let key_path =
                state.config.tls_key_path.clone().ok_or_else(|| {
                    LoginError::Server("tls_enabled=true aber tls_key_path nicht gesetzt".to_string())
                })?;
            let config = build_rustls_server_config(&cert_path, &key_path)?;
            Some(Arc::new(TlsAcceptor::from(Arc::new(config))))
        } else {
            None
        };

    // 1. Client-Listener
    let client_listener = TcpListener::bind(client_addr)
        .await
        .map_err(|e| LoginError::ClientBind(e.to_string()))?;
    let actual_client_addr = client_listener.local_addr().map_err(LoginError::Io)?;
    info!("Listening for client connections on {}", actual_client_addr);

    let state_client = Arc::clone(&state);
    let shutdown_client = shutdown.clone();
    let acceptor_client = tls_acceptor.clone();
    tokio::spawn(async move {
        client_accept_loop(client_listener, state_client, acceptor_client, shutdown_client).await;
    });

    // 2. Inter-Server-Listener (Char-Server) — bleibt IMMER Klartext (kein TLS zwischen Servern)
    let inter_listener = TcpListener::bind(inter_addr)
        .await
        .map_err(|e| LoginError::InterBind(e.to_string()))?;
    let actual_inter_addr = inter_listener.local_addr().map_err(LoginError::Io)?;
    info!("Listening for inter-server connections on {}", actual_inter_addr);

    let state_inter = Arc::clone(&state);
    let shutdown_inter = shutdown.clone();
    tokio::spawn(async move {
        inter_accept_loop(inter_listener, state_inter, shutdown_inter).await;
    });

    Ok((actual_client_addr, actual_inter_addr))
}

/// Baut eine rustls ServerConfig aus PEM-Zertifikat und PKCS#8-Key.
fn build_rustls_server_config(cert_path: &str, key_path: &str) -> Result<rustls::ServerConfig, LoginError> {
    // Zertifikat laden
    let cert_file = fs::File::open(cert_path)
        .map_err(|e| LoginError::Server(format!("Konnte TLS-Zertifikat nicht öffnen {cert_path}: {e}")))?;
    let mut cert_reader = BufReader::new(cert_file);
    let certs: Result<Vec<_>, _> = rustls_pemfile::certs(&mut cert_reader).collect();
    let certs = certs
        .map_err(|e| LoginError::Server(format!("TLS-Zertifikat-PEM parse-Fehler: {e}")))?
        .into_iter()
        .collect::<Vec<_>>();

    // Private Key laden (PKCS#8)
    let key_file = fs::File::open(key_path)
        .map_err(|e| LoginError::Server(format!("Konnte TLS-Key nicht öffnen {key_path}: {e}")))?;
    let mut key_reader = BufReader::new(key_file);
    let key_der = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| LoginError::Server(format!("TLS-Key-PEM parse-Fehler: {e}")))?
        .ok_or_else(|| LoginError::Server("Kein privater TLS-Key gefunden".to_string()))?;

    let config = rustls::ServerConfig::builder()
        .with_client_cert_verifier(std::sync::Arc::new(rustls::server::NoClientAuth))
        .with_single_cert(certs, key_der)
        .map_err(|e| LoginError::Server(format!("TLS-ServerConfig-Fehler: {e}")))?;

    Ok(config)
}

async fn client_accept_loop(
    listener: TcpListener,
    state: Arc<LoginState>,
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
                            warn!("Login-Verbindungslimit ueberschritten fuer {ip}, Verbindung abgelehnt");
                            let _ = stream.shutdown().await;
                            continue;
                        }
                        let peer_addr = stream.peer_addr().unwrap_or(addr);
                        gauge_add("active_sessions", "currently active sessions", 1);
                        // TCP_NODELAY vor möglichem TLS-Handshake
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
                        let cid = CorrelationId::new();
                        tokio::spawn(async move {
                            let fut = async move {
                                if let Some(acc) = &acceptor {
                                    match acc.accept(stream).await {
                                        Ok(tls_stream) => {
                                            handle_client_connection(s, peer_addr, tls_stream).await
                                        }
                                        Err(e) => {
                                            error!("TLS Handshake fehlgeschlagen für {peer_addr}: {e}");
                                            Ok::<(), _>(())
                                        }
                                    }
                                } else {
                                    handle_client_connection(s, peer_addr, stream).await
                                }
                            };
                            if let Err(e) = with_correlation_id_async(cid, fut).await {
                                warn!("Client handler error for {peer_addr}: {e}");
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

async fn inter_accept_loop(listener: TcpListener, state: Arc<LoginState>, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((stream, addr)) => {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move {
                            let cid = CorrelationId::new();
                            let fut = async move {
                                if let Err(e) = handle_inter_server_connection(s, stream).await {
                                    warn!("Inter-server handler error for {}: {}", addr, e);
                                }
                            };
                            let _ = with_correlation_id_async(cid, fut).await;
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

fn read_ca_login_packet(body: &[u8]) -> Option<(String, String)> {
    if body.len() < CaLoginPacket::BODY_LEN {
        return None;
    }
    let _version = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    let account_name = String::from_utf8_lossy(&body[4..28])
        .trim_matches(char::from(0))
        .trim()
        .to_string();
    let password = String::from_utf8_lossy(&body[28..52])
        .trim_matches(char::from(0))
        .trim()
        .to_string();
    let _client_type = body[52];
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

/// Kodiert AC_REFUSE_LOGIN (0x006A).
/// 0x006A ist im S2C-Registry als Fixed(23) registriert: Wire = [2B ID][21B Body].
/// Der Body enthaelt daher NICHT die Packet-ID (die wird vom Encoder vorangestellt).
fn encode_refuse_login(result: u8) -> Vec<u8> {
    let mut body = bytes::BytesMut::new();
    body.put_u8(result); // 1 Byte
    body.put_slice(&[0u8; 20]); // block_date, 20 Bytes
                                // Body = 21 Bytes (Fixed(23) erwartet 23 - 2 = 21 Body-Bytes)
    let encoder = PacketEncoder::new();
    encoder
        .encode_s2c(AcRefuseLoginPacket::PACKET_ID, &body.freeze())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Login flow
// ---------------------------------------------------------------------------

async fn handle_client_login(
    state: Arc<LoginState>,
    socket_addr: SocketAddr,
    body: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let client_ip = match socket_addr.ip() {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => v6.to_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED),
    };

    // 1. Check IP ban
    if state.config.ipban_enabled {
        match state.ipban_service.check(client_ip).await {
            Ok(is_banned) => {
                if is_banned {
                    let _ = state.loginlog_service.log(client_ip, "", 0, "IP banned").await;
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

    // 2a. Account-based rate limit check (distributed brute-force protection)
    match state.login_attempt_limiter.check(&userid) {
        Ok(()) => {}
        Err(LoginLimitError::AccountBanned { remaining_secs }) => {
            warn!("Account {} rate-limited: try again in {}s", userid, remaining_secs);
            let _ = state
                .loginlog_service
                .log(client_ip, &userid, 0, "account rate-limited")
                .await;
            return Ok(encode_refuse_login(1));
        }
        Err(LoginLimitError::LockPoisoned(_)) => {
            error!("Login attempt limiter lock poisoned, rejecting login");
            return Ok(encode_refuse_login(1));
        }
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
                let _ = state.loginlog_service.log_failed_password(client_ip, &userid).await;
                // Account-basiertes Rate Limiting: fehlgeschlagener Versuch registrieren
                let _ = state.login_attempt_limiter.record_failure(&userid);
                return Ok(encode_refuse_login(1));
            }

            // 4b. Wartungsmodus (ADMIN-3): Nur Accounts mit group_id >= min_group_id
            // duerfen einloggen; normale Spieler erhalten AC_REFUSE_LOGIN.
            let refuse = {
                let maint = match state.maintenance.read() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                maint.enabled && account.group_id < maint.min_group_id
            }; // Guard wird hier verworfen, bevor auf .await wird
            if refuse {
                let _ = state
                    .loginlog_service
                    .log(client_ip, &userid, 0, "maintenance mode refused")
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
            updated_account.lastlogin = Some(DateTime::from_timestamp(now as i64, 0).unwrap_or_default().naive_utc());
            updated_account.last_ip = client_ip.to_string();

            let _ = state.account_repo.save(&updated_account, false).await;

            let _ = state.loginlog_service.log_success(client_ip, &userid).await;

            // Reset account attempt counter on successful login
            state.login_attempt_limiter.reset(&userid);

            // 6. Generate auth code and login IDs
            let auth_code: u32 = rand::random();
            let login_id1: u32 = rand::random();
            let login_id2: u32 = rand::random();

            // Store auth node for char server validation
            let sex_char = updated_account.sex.chars().next().unwrap_or('M');
            let auth_node = AuthNode {
                account_id: updated_account.account_id,
                login_id1,
                login_id2,
                auth_code, // auth_code, der an den Client gesendet wurde (für Inter-Server-ReqAuth)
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
            let time_str = now.to_string();
            time_buf[..time_str.len().min(24)].copy_from_slice(time_str.as_bytes());

            counter_inc("login_success_total", "successful logins");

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
        Err(crate::account::AccountRepoError::NotFound) => {
            counter_inc("login_failure_total", "failed logins");
            let _ = state.loginlog_service.log_failed_account(client_ip, &userid).await;
            Ok(encode_refuse_login(0))
        }
        Err(e) => {
            counter_inc("login_failure_total", "failed logins");
            error!("Account lookup failed for {}: {}", userid, e);
            Ok(encode_refuse_login(1))
        }
    }
}

// ---------------------------------------------------------------------------
// TCP client handler (client port) - generisch über Klartext-TcpStream oder
// tokio_rustls::TlsStream<TcpStream> (wenn TLS aktiv).
// ---------------------------------------------------------------------------

async fn handle_client_connection<S>(
    state: Arc<LoginState>,
    peer_addr: SocketAddr,
    mut stream: S,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let mut buffer = bytes::BytesMut::new();

    loop {
        match stream.read_buf(&mut buffer).await {
            Ok(0) => {
                info!("Client disconnected: {}", peer_addr);
                gauge_add("active_sessions", "currently active sessions", -1);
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
                                    warn!(
                                        "Login Rate-Limit ueberschritten fuer {peer_addr}, Verbindung wird geschlossen"
                                    );
                                    break;
                                }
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
                                        stream.write_all(&resp).await?;
                                        stream.flush().await?;
                                    }
                                    Err(e) => {
                                        error!("Login handler error for {}: {}", peer_addr, e);
                                        return Err(e);
                                    }
                                    _ => {}
                                }
                            }
                            Ok(None) => break,
                            Err(e) => {
                                counter_inc("packet_decode_errors_total", "packet decode errors");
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
    Ok(())
}

// ---------------------------------------------------------------------------
// Inter-server handler (inter-server port) - Char server connections
// ---------------------------------------------------------------------------

async fn handle_inter_server_connection(
    state: Arc<LoginState>,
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
                                            if frame.packet_id == 0x2710 || frame.packet_id == 0x2712 {
                                                if state.hmac_required {
                                                    let now = SystemTime::now()
                                                        .duration_since(UNIX_EPOCH)
                                                        .unwrap_or_default()
                                                        .as_secs();
                                                    match verify_inter_server_hmac_payload(
                                                        &state.hmac_key,
                                                        0, // Login-Server-ID (Platzhalter, aus Config zukünftig)
                                                        &frame.body,
                                                        now,
                                                        300, // 5-Minuten-Replay-Fenster
                                                    ) {
                                                        Ok(()) => {
                                                            authenticated = true;
                                                            let ack: Vec<u8> = vec![0x12, 0x27, 0x00, 0x00];
                                                            let _ = write_half.write_all(&ack).await;
                                                            info!("Inter-server authenticated: {}", peer_addr);
                                                        }
                                                        Err(e) => {
                                                            warn!("Inter-server HMAC failed from {}: {}", peer_addr, e);
                                                            break;
                                                        }
                                                    }
                                                } else {
                                                    // HMAC nicht erforderlich — direkte Authentifizierung
                                                    authenticated = true;
                                                    let ack: Vec<u8> = vec![0x12, 0x27, 0x00, 0x00];
                                                    let _ = write_half.write_all(&ack).await;
                                                    info!("Inter-server authenticated (HMAC disabled): {}", peer_addr);
                                                }
                                            } else {
                                                warn!("Unauthenticated packet 0x{:04X} from {}", frame.packet_id, peer_addr);
                                                break;
                                            }
                                        } else {
                                            // ECHTE Inter-Server-Auth: ReqAuth (0x2714) vom Char-Server
                                            if frame.packet_id == 0x2714 {
                                                if frame.body.len() >= 8 {
                                                    use std::io::Cursor;
                                                    let mut cursor = Cursor::new(&frame.body);
                                                    let req_account_id = cursor.get_u32_le();
                                                    let req_auth_code = cursor.get_u32_le();

                                                    debug!(
                                                        "ReqAuth from Char: account_id={}, auth_code=0x{:08X}",
                                                        req_account_id, req_auth_code
                                                    );

                                                    let node = {
                                                        let auth_db = state.shared_state.auth_db.read();
                                                        auth_db.get(&req_account_id).cloned()
                                                    };

                                                    let mut buf = BytesMut::new();
                                                    buf.put_u16_le(0x2713); // AuthReqAck
                                                    buf.put_u16_le(5); // Length = ID(2)+Len(2)+Body(1) = 5
                                                    buf.put_u8(0); // result: ok

                                                    let auth_ok = match node {
                                                        Some(n) => n.auth_code == req_auth_code,
                                                        None => false,
                                                    };

                                                    if auth_ok {
                                                        buf.put_u8(0); // result: ok
                                                    } else {
                                                        buf.put_u8(1); // result: failed
                                                    }
                                                    let _ = write_half.write_all(&buf.freeze()).await;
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

// ---------------------------------------------------------------------------
// main() entry point for the binary
// ---------------------------------------------------------------------------

pub async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = init_tracing_with_correlation(TracingConfig::default());
    info!("Starting rathena-login server...");

    let config_path = std::env::var("LOGIN_CONFIG_PATH").unwrap_or_else(|_| "conf/login_athena.conf".to_string());
    let yaml_config = load_config(&config_path)?;
    info!("Configuration loaded from {}", config_path);

    // Shutdown-Token + Phase-1-Stopper (WP-14.4).
    let shutdown = CancellationToken::new();
    let mut shutdown_manager = ShutdownManager::new();
    shutdown_manager.register(Arc::new(AcceptLoopStopper::new("login_accept_loop", {
        let shutdown = shutdown.clone();
        move || shutdown.cancel()
    })));

    let state = build_login_state(yaml_config, Arc::new(shutdown_manager)).await?;

    let client_addr: SocketAddr = "127.0.0.1:6900".parse()?;
    let inter_addr: SocketAddr = "127.0.0.1:6901".parse()?;

    let (c_addr, i_addr) = start_login_listeners(Arc::clone(&state), client_addr, inter_addr, shutdown.clone()).await?;

    // Hintergrund-Task: periodischer cleanup() des Login Attempt Limiters (Memory-DoS-Schutz, WP-14.3)
    let limiter = Arc::clone(&state.login_attempt_limiter);
    let shutdown_cleanup = shutdown.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    limiter.cleanup();
                }
                _ = shutdown_cleanup.cancelled() => {
                    break;
                }
            }
        }
    });

    info!("rathena-login server started: client={}, inter={}", c_addr, i_addr);
    info!("Press Ctrl+C to stop.");

    signal::ctrl_c().await.ok();
    info!("Shutdown signal received, initiating graceful shutdown...");

    // Graceful Shutdown Phase 1-3: Verbindungen ablehnen, Transaktionen abbrechen, State flushen
    if let Err(e) = state.shutdown_manager.shutdown().await {
        for err in e {
            warn!("Graceful shutdown error: {}", err);
        }
    }

    // Phase 4: Shutdown-Signal senden (Pool wird über ShutdownManager + ResilientPool geschlossen)
    state.shutdown.trigger().ok();

    info!("rathena-login server stopped gracefully.");
    Ok(())
}

// ---------------------------------------------------------------------------
// Inter-Server Auth (B-10): HMAC-SHA256 mit Replay-Schutz & Server-ID-Binding
// ---------------------------------------------------------------------------

/// Fehler bei der Inter-Server-HMAC-Authentifizierung.
#[derive(Debug, thiserror::Error)]
pub enum InterServerAuthError {
    #[error("HMAC not required (disabled)")]
    HmacNotRequired,
    #[error("Body too short: {0} bytes (minimum {1})")]
    BodyTooShort(usize, usize),
    #[error("Timestamp outside replay window: age={0}s, max={1}s")]
    TimestampOutsideWindow(i64, u64),
    #[error("HMAC verification failed")]
    HmacInvalid,
    #[error("Failed to create HMAC context")]
    HmacContext,
}

/// Verifiziert ein Inter-Server-Paket mit HMAC-SHA256, Replay-Schutz und Server-ID-Binding.
///
/// `body` muss das Format [ServerID: u32 LE][Timestamp: u64 LE][Payload][HMAC: 32B] haben.
/// `now` ist der aktuelle Unix-Timestamp in Sekunden.
/// `window` ist das maximale Alter in Sekunden (Replay-Fenster).
pub(crate) fn verify_inter_server_hmac_payload(
    key: &[u8],
    server_id: u32,
    body: &[u8],
    now: u64,
    window: u64,
) -> Result<(), InterServerAuthError> {
    const MIN_BODY_LEN: usize = 4 + 8 + 32; // ServerID + Timestamp + HMAC

    if body.len() < MIN_BODY_LEN {
        return Err(InterServerAuthError::BodyTooShort(body.len(), MIN_BODY_LEN));
    }

    let (header, mac_and_payload) = body.split_at(12);
    let (payload, expected_mac) = mac_and_payload.split_at(mac_and_payload.len() - 32);

    let received_server_id = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let received_timestamp = u64::from_le_bytes([
        header[4], header[5], header[6], header[7], header[8], header[9], header[10], header[11],
    ]);

    // Server-ID muss übereinstimmen (Binding) — server_id == 0 bedeutet Platzhalter,
    // jeder fremde Server-ID wird akzeptiert (wird durch Config ersetzt).
    if server_id != 0 && received_server_id != server_id {
        return Err(InterServerAuthError::HmacInvalid);
    }

    // Replay-Schutz: Timestamp darf nicht zu alt sein
    let age = if now >= received_timestamp {
        now - received_timestamp
    } else {
        return Err(InterServerAuthError::TimestampOutsideWindow(-1, window));
    };
    if age > window {
        return Err(InterServerAuthError::TimestampOutsideWindow(age as i64, window));
    }

    // HMAC-SHA256 über [ServerID][Timestamp][Payload] verifizieren (constant-time)
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(key).map_err(|_| InterServerAuthError::HmacContext)?;
    mac.update(&received_server_id.to_le_bytes());
    mac.update(&received_timestamp.to_le_bytes());
    mac.update(payload);
    mac.verify_slice(expected_mac)
        .map_err(|_| InterServerAuthError::HmacInvalid)?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Tests (Test-First: Inter-Server HMAC Auth)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &[u8] = b"test_key_32_bytes_long!!";
    const TEST_SERVER_ID: u32 = 1;
    const TEST_TIMESTAMP: u64 = 1_700_000_000;
    const TEST_WINDOW: u64 = 300;

    /// Berechnet den HMAC-SHA256 für ein Inter-Server-Paket (nur für Tests).
    fn compute_inter_server_hmac(key: &[u8], server_id: u32, timestamp: u64, payload: &[u8]) -> [u8; 32] {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        type HmacSha256 = Hmac<Sha256>;

        let mut mac = match HmacSha256::new_from_slice(key) {
            Ok(m) => m,
            Err(_) => return [0u8; 32],
        };
        mac.update(&server_id.to_le_bytes());
        mac.update(&timestamp.to_le_bytes());
        mac.update(payload);
        mac.finalize().into_bytes().into()
    }

    fn build_body(server_id: u32, timestamp: u64, payload: &[u8], key: &[u8]) -> Vec<u8> {
        let mac = compute_inter_server_hmac(key, server_id, timestamp, payload);
        let mut body = Vec::new();
        body.extend_from_slice(&server_id.to_le_bytes());
        body.extend_from_slice(&timestamp.to_le_bytes());
        body.extend_from_slice(payload);
        body.extend_from_slice(&mac);
        body
    }

    #[test]
    fn test_verify_valid_hmac_ok() {
        let body = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Hello Inter-Server", TEST_KEY);
        let result =
            verify_inter_server_hmac_payload(TEST_KEY, TEST_SERVER_ID, &body, TEST_TIMESTAMP + 10, TEST_WINDOW);
        assert!(result.is_ok(), "expected Ok but got {:?}", result);
    }

    #[test]
    fn test_verify_invalid_mac() {
        let mut body = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Hello", TEST_KEY);
        let last_idx = body.len() - 1;
        body[last_idx] ^= 0xFF;
        let result =
            verify_inter_server_hmac_payload(TEST_KEY, TEST_SERVER_ID, &body, TEST_TIMESTAMP + 10, TEST_WINDOW);
        assert!(matches!(result, Err(InterServerAuthError::HmacInvalid)));
    }

    #[test]
    fn test_verify_body_too_short() {
        let body = vec![0u8; 10];
        let result =
            verify_inter_server_hmac_payload(TEST_KEY, TEST_SERVER_ID, &body, TEST_TIMESTAMP + 10, TEST_WINDOW);
        assert!(matches!(result, Err(InterServerAuthError::BodyTooShort(10, 44))));
    }

    #[test]
    fn test_verify_timestamp_outside_window() {
        let body = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Hello", TEST_KEY);
        let now = TEST_TIMESTAMP + 400;
        let result = verify_inter_server_hmac_payload(TEST_KEY, TEST_SERVER_ID, &body, now, TEST_WINDOW);
        assert!(matches!(
            result,
            Err(InterServerAuthError::TimestampOutsideWindow(400, 300))
        ));
    }

    #[test]
    fn test_verify_wrong_server_id() {
        let body = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Hello", TEST_KEY);
        let result = verify_inter_server_hmac_payload(TEST_KEY, 999, &body, TEST_TIMESTAMP + 10, TEST_WINDOW);
        assert!(matches!(result, Err(InterServerAuthError::HmacInvalid)));
    }

    #[test]
    fn test_verify_different_payload_rejected() {
        let body1 = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Payload A", TEST_KEY);
        let body2 = build_body(TEST_SERVER_ID, TEST_TIMESTAMP, b"Payload B", TEST_KEY);
        let mut mixed = body1.clone();
        mixed.truncate(mixed.len() - 32);
        mixed.extend_from_slice(&body2[body2.len() - 32..]);
        let result =
            verify_inter_server_hmac_payload(TEST_KEY, TEST_SERVER_ID, &mixed, TEST_TIMESTAMP + 10, TEST_WINDOW);
        assert!(matches!(result, Err(InterServerAuthError::HmacInvalid)));
    }

    #[test]
    fn test_compute_hmac_deterministic() {
        let mac1 = compute_inter_server_hmac(TEST_KEY, TEST_SERVER_ID, TEST_TIMESTAMP, b"test");
        let mac2 = compute_inter_server_hmac(TEST_KEY, TEST_SERVER_ID, TEST_TIMESTAMP, b"test");
        assert_eq!(mac1, mac2);
    }

    #[test]
    fn test_compute_hmac_different_key() {
        let mac1 = compute_inter_server_hmac(TEST_KEY, TEST_SERVER_ID, TEST_TIMESTAMP, b"test");
        let mac2 = compute_inter_server_hmac(b"different_key_32_bytes!!!", TEST_SERVER_ID, TEST_TIMESTAMP, b"test");
        assert_ne!(mac1, mac2);
    }
}
