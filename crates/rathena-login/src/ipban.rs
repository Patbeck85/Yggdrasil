//! IP Ban Module
//!
//! Implements brute-force IP ban protection matching rAthena's ipban.cpp logic.
//! Supports dynamic banning based on failed login attempts and automatic cleanup.

use chrono::{NaiveDateTime, Utc};
use rathena_db::ResilientPool;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::time::interval;
use tracing::{error, info, warn};

/// IP ban entry structure matching rAthena's ipbanlist table
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IpBanEntry {
    pub list: String,         // IP pattern (e.g., "192.168.1.*", "192.168.1.100")
    pub btime: NaiveDateTime, // Ban time
    pub rtime: NaiveDateTime, // Release time (expiration)
    pub reason: String,       // Ban reason
}

impl IpBanEntry {
    /// Creates a new IP ban entry for a /24 subnet (matching rAthena's default)
    pub fn new_subnet_ban(ip: Ipv4Addr, duration_minutes: u32, reason: impl Into<String>) -> Self {
        let octets = ip.octets();
        let subnet_pattern = format!("{}.{}.{}.*", octets[0], octets[1], octets[2]);
        let now = Utc::now().naive_utc();
        let release = now + chrono::Duration::minutes(duration_minutes as i64);

        Self {
            list: subnet_pattern,
            btime: now,
            rtime: release,
            reason: reason.into(),
        }
    }

    /// Checks if this ban entry matches the given IP
    pub fn matches_ip(&self, ip: Ipv4Addr) -> bool {
        let octets = ip.octets();
        let patterns = [
            format!("{}.*.*.*", octets[0]),
            format!("{}.{}.*.*", octets[0], octets[1]),
            format!("{}.{}.{}.*", octets[0], octets[1], octets[2]),
            format!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3]),
        ];
        patterns.contains(&self.list)
    }

    /// Checks if the ban is currently active
    pub fn is_active(&self) -> bool {
        self.rtime > Utc::now().naive_utc()
    }
}

/// IP Ban configuration
#[derive(Debug, Clone)]
pub struct IpBanConfig {
    /// Whether IP ban system is enabled
    pub enabled: bool,
    /// Database table name
    pub table_name: String,
    /// Whether dynamic password failure ban is enabled
    pub dynamic_pass_failure_ban: bool,
    /// Interval in minutes to check for failed attempts
    pub dynamic_pass_failure_ban_interval: u32,
    /// Number of failed attempts before ban
    pub dynamic_pass_failure_ban_limit: u32,
    /// Ban duration in minutes
    pub dynamic_pass_failure_ban_duration: u32,
    /// Cleanup interval in seconds
    pub cleanup_interval: u32,
}

impl Default for IpBanConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            table_name: "ipbanlist".to_string(),
            dynamic_pass_failure_ban: true,
            dynamic_pass_failure_ban_interval: 5,
            dynamic_pass_failure_ban_limit: 7,
            dynamic_pass_failure_ban_duration: 5,
            cleanup_interval: 60,
        }
    }
}

/// IP Ban errors
#[derive(Debug, Error)]
pub enum IpBanError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("IP ban system not initialized")]
    NotInitialized,
    #[error("IP ban system disabled")]
    Disabled,
    #[error("Invalid IP address: {0}")]
    InvalidIp(String),
    #[error("Configuration error: {0}")]
    Config(String),
}

/// Result type for IP ban operations
pub type IpBanResult<T> = Result<T, IpBanError>;

/// IP Ban service for checking and managing IP bans
pub struct IpBanService {
    pool: Arc<ResilientPool>,
    config: IpBanConfig,
    running: Arc<tokio::sync::Mutex<bool>>,
}

impl IpBanService {
    /// Creates a new IP ban service
    pub fn new(pool: Arc<ResilientPool>, config: IpBanConfig) -> Self {
        Self {
            pool,
            config,
            running: Arc::new(tokio::sync::Mutex::new(false)),
        }
    }

    /// Initializes the IP ban service (creates table if needed, runs initial cleanup)
    pub async fn init(&self) -> IpBanResult<()> {
        if !self.config.enabled {
            info!("IP ban system disabled");
            return Ok(());
        }

        // Run initial cleanup
        self.cleanup_expired_bans().await?;

        // Start cleanup timer if interval > 0
        if self.config.cleanup_interval > 0 {
            self.start_cleanup_timer().await;
        }

        info!("IP ban system initialized (table: {})", self.config.table_name);
        Ok(())
    }

    /// Starts the periodic cleanup timer
    async fn start_cleanup_timer(&self) {
        let mut running = self.running.lock().await;
        if *running {
            return;
        }
        *running = true;
        drop(running);

        let pool = self.pool.clone();
        let table_name = self.config.table_name.clone();
        let interval_secs = self.config.cleanup_interval;

        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(interval_secs as u64));
            loop {
                interval.tick().await;
                if let Err(e) = Self::cleanup_expired_bans_static(&pool, &table_name).await {
                    error!("IP ban cleanup failed: {}", e);
                }
            }
        });
    }

    /// Static cleanup function for use in timer
    async fn cleanup_expired_bans_static(pool: &Arc<ResilientPool>, table_name: &str) -> IpBanResult<()> {
        let query = format!("DELETE FROM `{}` WHERE `rtime` <= NOW()", table_name);
        sqlx::query(&query)
            .execute(pool.pool())
            .await
            .map_err(IpBanError::Database)?;
        info!("IP ban cleanup executed");
        Ok(())
    }

    /// Checks if an IP is currently banned
    ///
    /// Returns true if the IP matches any active ban entry (including wildcard patterns).
    /// Verwendet parametrisierte Queries (Enterprise-Standard, kein SQL-Injection-Risiko).
    ///
    /// Referenz: vendor/rathena-ref/src/login/ipban.cpp:40-64 (ipban_check)
    /// Abweichung: rAthena verwendet SQL-Injection durch format-Strings;
    /// Yggdrasil verwendet parametrisierte Queries für Sicherheit.
    pub async fn check(&self, ip: Ipv4Addr) -> IpBanResult<bool> {
        if !self.config.enabled {
            return Ok(false);
        }

        let octets = ip.octets();
        // Parametrisierte Query mit Platzhaltern für die IP-Muster
        let query = format!(
            "SELECT COUNT(*) FROM `{}` WHERE `rtime` > NOW() \
             AND (`list` = ? OR `list` = ? OR `list` = ? OR `list` = ?)",
            self.config.table_name
        );

        let pattern1 = format!("{}.*.*.*", octets[0]);
        let pattern2 = format!("{}.{}.*.*", octets[0], octets[1]);
        let pattern3 = format!("{}.{}.{}.*", octets[0], octets[1], octets[2]);
        let pattern4 = format!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3]);

        let count: (i64,) = sqlx::query_as(&query)
            .bind(&pattern1)
            .bind(&pattern2)
            .bind(&pattern3)
            .bind(&pattern4)
            .fetch_one(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        Ok(count.0 > 0)
    }

    /// Logs a failed login attempt and potentially bans the IP
    ///
    /// Checks the number of failed attempts in the configured interval.
    /// If the limit is exceeded, creates a temporary ban entry.
    pub async fn log_failure(&self, ip: Ipv4Addr) -> IpBanResult<()> {
        if !self.config.enabled || !self.config.dynamic_pass_failure_ban {
            return Ok(());
        }

        // Count failed attempts in the interval
        let failures = self.count_failed_attempts(ip).await?;

        if failures >= self.config.dynamic_pass_failure_ban_limit as u64 {
            self.ban_ip(ip).await?;
            warn!(
                "IP {} banned after {} failed attempts in {} minutes",
                ip, failures, self.config.dynamic_pass_failure_ban_interval
            );
        }

        Ok(())
    }

    /// Counts failed login attempts for an IP in the configured interval
    async fn count_failed_attempts(&self, ip: Ipv4Addr) -> IpBanResult<u64> {
        let ip_str = ip.to_string();
        let interval = self.config.dynamic_pass_failure_ban_interval;

        // Nur fehlgeschlagene Versuche zählen (success = 0)
        // Referenz: vendor/rathena-ref/src/login/ipban.cpp:71-87 (ipban_log)
        // rAthena verwendet loginlog_failedattempts() mit success=0 Filter
        let query = "SELECT COUNT(*) FROM `loginlog` \
                     WHERE `ip` = ? AND `success` = 0 \
                     AND `time` > NOW() - INTERVAL ? MINUTE";

        let count: (i64,) = sqlx::query_as(query)
            .bind(&ip_str)
            .bind(i64::from(interval))
            .fetch_one(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        // u64::try_from für Enterprise-Konformität (kein as-Cast)
        u64::try_from(count.0).map_err(|_| IpBanError::InvalidIp("Anzahl zu groß für u64".to_string()))
    }

    /// Creates a ban entry for the given IP (subnet /24)
    async fn ban_ip(&self, ip: Ipv4Addr) -> IpBanResult<()> {
        let entry = IpBanEntry::new_subnet_ban(ip, self.config.dynamic_pass_failure_ban_duration, "Password error ban");

        let query = format!(
            r#"INSERT INTO `{}` (`list`, `btime`, `rtime`, `reason`) 
               VALUES (?, NOW(), NOW() + INTERVAL ? MINUTE, ?)"#,
            self.config.table_name
        );

        sqlx::query(&query)
            .bind(&entry.list)
            .bind(i64::from(self.config.dynamic_pass_failure_ban_duration))
            .bind(&entry.reason)
            .execute(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        Ok(())
    }

    /// Removes expired ban entries
    pub async fn cleanup_expired_bans(&self) -> IpBanResult<u64> {
        if !self.config.enabled {
            return Ok(0);
        }

        let query = format!("DELETE FROM `{}` WHERE `rtime` <= NOW()", self.config.table_name);
        let result = sqlx::query(&query)
            .execute(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        Ok(result.rows_affected())
    }

    /// Gets all active ban entries
    pub async fn list_active_bans(&self) -> IpBanResult<Vec<IpBanEntry>> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }

        let query = format!(
            "SELECT `list`, `btime`, `rtime`, `reason` FROM `{}` WHERE `rtime` > NOW() ORDER BY `btime` DESC",
            self.config.table_name
        );

        let bans = sqlx::query_as::<_, IpBanEntry>(&query)
            .fetch_all(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        Ok(bans)
    }

    /// Manually bans an IP with custom duration and reason
    pub async fn manual_ban(&self, ip: Ipv4Addr, duration_minutes: u32, reason: impl Into<String>) -> IpBanResult<()> {
        if !self.config.enabled {
            return Err(IpBanError::Disabled);
        }

        let entry = IpBanEntry::new_subnet_ban(ip, duration_minutes, reason);

        let query = format!(
            r#"INSERT INTO `{}` (`list`, `btime`, `rtime`, `reason`) 
               VALUES (?, NOW(), NOW() + INTERVAL ? MINUTE, ?)"#,
            self.config.table_name
        );

        sqlx::query(&query)
            .bind(&entry.list)
            .bind(i64::from(duration_minutes))
            .bind(&entry.reason)
            .execute(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        info!(
            "Manual ban applied for IP {} ({}) for {} minutes",
            ip, entry.list, duration_minutes
        );
        Ok(())
    }

    /// Manually unbans an IP pattern
    pub async fn manual_unban(&self, pattern: &str) -> IpBanResult<bool> {
        if !self.config.enabled {
            return Err(IpBanError::Disabled);
        }

        let query = format!("DELETE FROM `{}` WHERE `list` = ?", self.config.table_name);
        let result = sqlx::query(&query)
            .bind(pattern)
            .execute(self.pool.pool())
            .await
            .map_err(IpBanError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    /// Shuts down the IP ban service
    pub async fn shutdown(&self) {
        let mut running = self.running.lock().await;
        *running = false;
        // Run final cleanup
        let _ = self.cleanup_expired_bans().await;
        info!("IP ban service shut down");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn test_ip_ban_entry_new_subnet_ban() {
        let ip: Ipv4Addr = "192.168.1.100".parse().expect("operation failed");
        let entry = IpBanEntry::new_subnet_ban(ip, 5, "Test ban");

        assert_eq!(entry.list, "192.168.1.*");
        assert_eq!(entry.reason, "Test ban");
        assert!(entry.is_active());
    }

    #[test]
    fn test_ip_ban_entry_matches_ip() {
        let ip: Ipv4Addr = "192.168.1.100".parse().expect("operation failed");
        let entry = IpBanEntry::new_subnet_ban(ip, 5, "Test ban");

        // Should match the subnet
        let test_ip: Ipv4Addr = "192.168.1.50".parse().expect("operation failed");
        assert!(entry.matches_ip(test_ip));

        // Should not match different subnet
        let test_ip: Ipv4Addr = "192.168.2.50".parse().expect("operation failed");
        assert!(!entry.matches_ip(test_ip));
    }

    #[test]
    fn test_ip_ban_entry_is_active() {
        let ip: Ipv4Addr = "192.168.1.100".parse().expect("operation failed");
        let mut entry = IpBanEntry::new_subnet_ban(ip, 5, "Test ban");
        assert!(entry.is_active());

        // Expired ban
        entry.rtime = Utc::now().naive_utc() - chrono::Duration::minutes(10);
        assert!(!entry.is_active());
    }

    #[test]
    fn test_ip_ban_config_default() {
        let config = IpBanConfig::default();
        assert!(config.enabled);
        assert_eq!(config.table_name, "ipbanlist");
        assert!(config.dynamic_pass_failure_ban);
        assert_eq!(config.dynamic_pass_failure_ban_interval, 5);
        assert_eq!(config.dynamic_pass_failure_ban_limit, 7);
        assert_eq!(config.dynamic_pass_failure_ban_duration, 5);
        assert_eq!(config.cleanup_interval, 60);
    }

    #[test]
    fn test_octet_patterns() {
        let ip: Ipv4Addr = "192.168.1.100".parse().expect("operation failed");
        let octets = ip.octets();

        let patterns = [
            format!("{}.*.*.*", octets[0]),
            format!("{}.{}.*.*", octets[0], octets[1]),
            format!("{}.{}.{}.*", octets[0], octets[1], octets[2]),
            format!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3]),
        ];

        assert_eq!(patterns[0], "192.*.*.*");
        assert_eq!(patterns[1], "192.168.*.*");
        assert_eq!(patterns[2], "192.168.1.*");
        assert_eq!(patterns[3], "192.168.1.100");
    }
}
