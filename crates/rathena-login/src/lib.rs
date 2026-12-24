//! rAthena Login Server Library
//!
//! This crate provides the core functionality for the rAthena login server,
//! including account management, IP ban protection, login logging,
//! client packet handling (loginclif), char server communication (loginchrif),
//! subnet routing, and global account register persistence.
#![forbid(unsafe_code)]

pub mod account;
pub mod account_reg;
pub mod ipban;
pub mod login_attempt_limiter;
pub mod loginchrif;
pub mod loginclif;
pub mod loginlog;
pub mod password;
pub mod server;
pub mod shared;
pub mod subnet;

pub use account::{
    Account, AccountRepoError, AccountRepoResult, AccountRepository, AccountState, Sex, SqlAccountRepository,
    NAME_LENGTH, PASSWD_LENGTH, PINCODE_LENGTH, WEB_AUTH_TOKEN_LENGTH,
};
pub use account_reg::{AccountReg2Config, AccountReg2Ext, AccountReg2Service, RegType};
pub use ipban::{IpBanConfig, IpBanEntry, IpBanError, IpBanResult, IpBanService};
pub use loginchrif::{LoginCharError, LoginCharHandler};
pub use loginclif::{AuthResult, ClientState, LoginClientSession, LoginClifError, LoginClifHandler};
pub use loginlog::{LoginLogConfig, LoginLogEntry, LoginLogError, LoginLogResult, LoginLogService, LoginStats};
pub use shared::{AuthNode, CharServerInfo, CharServerSession, CharServerState, OnlineLoginData, SharedLoginState};
pub use subnet::{SubnetConfig, SubnetEntry, SubnetError};

use parking_lot::RwLock;
use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_db::ResilientPool;
use rathena_protocol::obfuscation::SRPacketR2Engine;
use std::collections::HashMap;
use std::sync::Arc;

/// Login server configuration
#[derive(Debug, Clone)]
pub struct LoginServerConfig {
    /// Bind IP address
    pub bind_ip: String,
    /// Login port
    pub port: u16,
    /// Database pool configuration
    pub pool_config: rathena_db::PoolConfig,
    /// VIP system enabled
    pub vip_enabled: bool,
    /// VIP group ID
    pub vip_group: u32,
    /// VIP system configuration
    pub vip_sys: VipSystemConfig,
    /// IP ban configuration
    pub ipban_config: IpBanConfig,
    /// Login log configuration
    pub loginlog_config: LoginLogConfig,
    /// New account creation flag (_M/_F suffix)
    pub new_account_flag: bool,
    /// Minimum account name length
    pub acc_name_min_length: usize,
    /// Minimum password length
    pub password_min_length: usize,
    /// Use MD5 passwords
    pub use_md5_passwords: bool,
    /// Group ID required to connect
    pub group_id_to_connect: i32,
    /// Minimum group ID to connect
    pub min_group_id_to_connect: i32,
    /// Characters per account
    pub chars_per_account: u8,
    /// Dynamic password failure IP ban enabled
    pub dynamic_pass_failure_ban: bool,
    /// Log login attempts
    pub log_login: bool,
    /// Date format for unblock time display
    pub date_format: String,
    /// IP ban enabled
    pub ipban_enabled: bool,
    /// Subnet configuration
    pub subnet: SubnetConfig,
    /// Auth timeout in seconds
    pub auth_timeout: u64,
    /// SRPacketR2 obfuscation enabled
    pub sro_enabled: bool,
    /// SRPacketR2 keys (3 keys for LCG)
    pub sro_keys: [u32; 3],
    /// Maximum number of char servers (for pre-allocation)
    pub max_char_servers: usize,
    /// TLS 1.3 enabled (tokio-rustls, zero-unsafe). Default false.
    pub tls_enabled: bool,
    /// Path to server certificate (PEM). Required if tls_enabled.
    pub tls_cert_path: Option<String>,
    /// Path to server private key (PKCS#8 PEM). Required if tls_enabled.
    pub tls_key_path: Option<String>,
}

/// VIP system configuration
#[derive(Debug, Clone, Default)]
pub struct VipSystemConfig {
    /// VIP group ID
    pub group: u32,
    /// Additional character slots for VIP
    pub char_increase: u8,
}

impl Default for LoginServerConfig {
    fn default() -> Self {
        Self {
            bind_ip: "0.0.0.0".to_string(),
            port: 6900,
            pool_config: rathena_db::PoolConfig::default(),
            vip_enabled: false,
            vip_group: 5,
            vip_sys: VipSystemConfig::default(),
            ipban_config: IpBanConfig::default(),
            loginlog_config: LoginLogConfig::default(),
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
            ipban_enabled: true,
            subnet: SubnetConfig::new(),
            auth_timeout: 30,
            sro_enabled: false,
            sro_keys: [0, 0, 0],
            max_char_servers: 32,
            tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
        }
    }
}

/// Login server context holding all services
pub struct LoginServerContext {
    pub config: LoginServerConfig,
    pub account_repo: Arc<dyn AccountRepository>,
    pub account_reg2: Arc<AccountReg2Service>,
    pub ipban_service: Arc<IpBanService>,
    pub loginlog_service: Arc<LoginLogService>,
    pub subnet: Arc<RwLock<SubnetConfig>>,
    pub char_servers: Arc<RwLock<Vec<CharServerInfo>>>,
    pub auth_db: Arc<RwLock<HashMap<u32, AuthNode>>>,
    pub online_db: Arc<RwLock<HashMap<u32, OnlineLoginData>>>,
    pub sro_engine: Arc<SRPacketR2Engine>,
    pub loginclif_handler: LoginClifHandler,
    pub loginchrif_handler: LoginCharHandler,
    pub shutdown: ShutdownCoordinator,
}

impl LoginServerContext {
    /// Creates a new login server context
    pub async fn new(config: LoginServerConfig) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let pool = Arc::new(ResilientPool::new(config.pool_config.clone()).await?);

        let account_repo = Arc::new(SqlAccountRepository::new(
            pool.clone(),
            config.vip_enabled,
            config.vip_group,
        ));

        // AccountReg2Service takes ResilientPool (not Arc), so deref the pool
        let account_reg2 = Arc::new(AccountReg2Service::new((*pool).clone(), AccountReg2Config::default()).await?);

        let ipban_service = Arc::new(IpBanService::new(pool.clone(), config.ipban_config.clone()));
        let loginlog_service = Arc::new(LoginLogService::new(pool.clone(), config.loginlog_config.clone()));

        // Initialize services
        account_repo.init().await?;
        ipban_service.init().await?;
        loginlog_service.init().await?;
        // account_reg2 table is created in its constructor

        let shutdown = ShutdownCoordinator::new();

        // Create shared state
        let shared_state = Arc::new(SharedLoginState::new(config.subnet.clone(), config.max_char_servers));
        let sro_engine = Arc::new(SRPacketR2Engine::new());

        // Create handlers
        let loginclif_handler = LoginClifHandler::new(
            Arc::new(config.clone()),
            account_repo.clone(),
            ipban_service.clone(),
            loginlog_service.clone(),
            shared_state.clone(),
            sro_engine.clone(),
        );

        let loginchrif_handler = LoginCharHandler::new(
            Arc::new(config.clone()),
            account_repo.clone(),
            account_reg2.clone(),
            loginlog_service.clone(),
            shared_state.clone(),
        );

        Ok(Self {
            config,
            account_repo,
            account_reg2,
            ipban_service,
            loginlog_service,
            subnet: shared_state.subnet.clone(),
            char_servers: shared_state.char_servers.clone(),
            auth_db: shared_state.auth_db.clone(),
            online_db: shared_state.online_db.clone(),
            sro_engine,
            loginclif_handler,
            loginchrif_handler,
            shutdown,
        })
    }

    /// Starts the login server (TODO for actual server loop)
    pub async fn run(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // TODO: Implement actual server loop with:
        // - TCP listener on config.port
        // - Packet handling using rathena-protocol
        // - Authentication flow
        // - Char server communication

        // Subscribe to shutdown signals
        let shutdown_receiver = self.shutdown.subscribe();

        // Wait for shutdown signal
        ShutdownCoordinator::wait_for_shutdown(shutdown_receiver).await;

        // Graceful shutdown
        self.ipban_service.shutdown().await;

        Ok(())
    }

    /// Get the appropriate char server IP for a client (LAN subnet check)
    /// Equivalent to rAthena's `lan_subnetcheck(ip)`
    pub fn lan_subnetcheck(&self, client_ip: u32) -> u32 {
        self.subnet.read().check(client_ip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_login_server_config_default() {
        let config = LoginServerConfig::default();
        assert_eq!(config.port, 6900);
        assert_eq!(config.bind_ip, "0.0.0.0");
        assert!(!config.vip_enabled);
        assert_eq!(config.vip_group, 5);
        assert!(config.new_account_flag);
        assert_eq!(config.acc_name_min_length, 6);
        assert_eq!(config.password_min_length, 6);
    }

    #[test]
    fn test_vip_system_config_default() {
        let config = VipSystemConfig::default();
        assert_eq!(config.group, 0);
        assert_eq!(config.char_increase, 0);
    }
}
