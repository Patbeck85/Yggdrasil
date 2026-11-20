//! rAthena Login Server Library
//!
//! This crate provides the core functionality for the rAthena login server,
//! including account management, IP ban protection, and login logging.

pub mod account;
pub mod ipban;
pub mod loginlog;

pub use account::{
    Account, AccountRepoError, AccountRepoResult, AccountRepository, AccountState, Sex, SqlAccountRepository,
    NAME_LENGTH, PASSWD_LENGTH, PINCODE_LENGTH, WEB_AUTH_TOKEN_LENGTH,
};
pub use ipban::{IpBanConfig, IpBanEntry, IpBanError, IpBanResult, IpBanService};
pub use loginlog::{LoginLogConfig, LoginLogEntry, LoginLogError, LoginLogResult, LoginLogService, LoginStats};

use rathena_common::graceful_shutdown::ShutdownCoordinator;
use rathena_db::ResilientPool;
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
}

impl Default for LoginServerConfig {
    fn default() -> Self {
        Self {
            bind_ip: "0.0.0.0".to_string(),
            port: 6900,
            pool_config: rathena_db::PoolConfig::default(),
            vip_enabled: false,
            vip_group: 5,
            ipban_config: IpBanConfig::default(),
            loginlog_config: LoginLogConfig::default(),
            new_account_flag: true,
            acc_name_min_length: 6,
            password_min_length: 6,
            use_md5_passwords: false,
            group_id_to_connect: -1,
            min_group_id_to_connect: -1,
            chars_per_account: 9,
        }
    }
}

/// Login server context holding all services
pub struct LoginServerContext {
    pub config: LoginServerConfig,
    pub account_repo: Arc<dyn AccountRepository>,
    pub ipban_service: IpBanService,
    pub loginlog_service: LoginLogService,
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

        let ipban_service = IpBanService::new(pool.clone(), config.ipban_config.clone());
        let loginlog_service = LoginLogService::new(pool.clone(), config.loginlog_config.clone());

        // Initialize services
        account_repo.init().await?;
        ipban_service.init().await?;
        loginlog_service.init().await?;

        let shutdown = ShutdownCoordinator::new();

        Ok(Self {
            config,
            account_repo,
            ipban_service,
            loginlog_service,
            shutdown,
        })
    }

    /// Starts the login server (placeholder for actual server loop)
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
}
