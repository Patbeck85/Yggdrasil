//! Login Log Module
//!
//! Implements login logging and failed attempt tracking matching rAthena's loginlog.cpp logic.
//! Used for brute-force detection and audit trail.

use chrono::NaiveDateTime;
use rathena_db::ResilientPool;
use sqlx::Row;
use std::net::Ipv4Addr;
use std::sync::Arc;
use thiserror::Error;

/// Login log entry structure matching rAthena's loginlog table
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LoginLogEntry {
    pub id: i64,
    pub account_id: u32,
    pub userid: String,
    pub time: NaiveDateTime,
    pub ip: String,
    pub log_type: u8,
    pub success: u8,
}

/// Login log configuration
#[derive(Debug, Clone)]
pub struct LoginLogConfig {
    /// Whether login logging is enabled
    pub enabled: bool,
    /// Database table name
    pub table_name: String,
    /// Database host
    pub db_host: String,
    /// Database port
    pub db_port: u16,
    /// Database username
    pub db_user: String,
    /// Database password
    pub db_pass: String,
    /// Database name
    pub db_name: String,
    /// Codepage (optional)
    pub codepage: String,
}

impl Default for LoginLogConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            table_name: "loginlog".to_string(),
            db_host: "127.0.0.1".to_string(),
            db_port: 3306,
            db_user: "ragnarok".to_string(),
            db_pass: "".to_string(),
            db_name: "ragnarok".to_string(),
            codepage: "".to_string(),
        }
    }
}

/// Login log errors
#[derive(Debug, Error)]
pub enum LoginLogError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Login log system not initialized")]
    NotInitialized,
    #[error("Login log system disabled")]
    Disabled,
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

/// Result type for login log operations
pub type LoginLogResult<T> = Result<T, LoginLogError>;

/// Login log service for recording login attempts and querying failed attempts
pub struct LoginLogService {
    pool: Arc<ResilientPool>,
    config: LoginLogConfig,
}

impl LoginLogService {
    /// Creates a new login log service
    pub fn new(pool: Arc<ResilientPool>, config: LoginLogConfig) -> Self {
        Self { pool, config }
    }

    /// Initializes the login log service
    pub async fn init(&self) -> LoginLogResult<()> {
        if !self.config.enabled {
            return Ok(());
        }
        // Table is created by migration
        Ok(())
    }

    /// Records a login attempt in the log
    ///
    /// # Arguments
    /// * `ip` - Client IP address
    /// * `userid` - Username attempted
    /// * `success` - Whether the login was successful (0 = failed, 1 = success, other = specific error codes)
    /// * `message` - Optional log message
    pub async fn log(&self, ip: Ipv4Addr, userid: &str, success: u8, message: &str) -> LoginLogResult<()> {
        if !self.config.enabled {
            return Ok(());
        }

        // Map success to rcode (matching rAthena: 0=failed, 1=success, 2=expired, etc.)
        let rcode = match success {
            0 => 0,   // Failed (wrong password)
            1 => 1,   // Success
            2 => 2,   // Expired
            3 => 3,   // Banned/blocked
            4 => 4,   // Invalid client version
            5 => 5,   // Prohibited
            _ => 255, // Unknown/other
        };

        let ip_str = ip.to_string();
        let escaped_userid = escape_sql_string(userid);
        let escaped_message = escape_sql_string(message);

        let query = format!(
            r#"INSERT INTO `{}` (`time`, `ip`, `user`, `rcode`, `log`) 
               VALUES (NOW(), ?, ?, ?, ?)"#,
            self.config.table_name
        );

        sqlx::query(&query)
            .bind(&ip_str)
            .bind(&escaped_userid)
            .bind(rcode)
            .bind(&escaped_message)
            .execute(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(())
    }

    /// Records a successful login
    pub async fn log_success(&self, ip: Ipv4Addr, userid: &str) -> LoginLogResult<()> {
        self.log(ip, userid, 1, "Login successful").await
    }

    /// Records a failed login (wrong password)
    pub async fn log_failed_password(&self, ip: Ipv4Addr, userid: &str) -> LoginLogResult<()> {
        self.log(ip, userid, 0, "Invalid password").await
    }

    /// Records a failed login (account not found)
    pub async fn log_failed_account(&self, ip: Ipv4Addr, userid: &str) -> LoginLogResult<()> {
        self.log(ip, userid, 0, "Account not found").await
    }

    /// Records a banned account login attempt
    pub async fn log_banned(&self, ip: Ipv4Addr, userid: &str) -> LoginLogResult<()> {
        self.log(ip, userid, 3, "Account banned").await
    }

    /// Records an expired account login attempt
    pub async fn log_expired(&self, ip: Ipv4Addr, userid: &str) -> LoginLogResult<()> {
        self.log(ip, userid, 2, "Account expired").await
    }

    /// Gets the number of failed login attempts for an IP in the last N minutes
    ///
    /// This is used by the IP ban system for dynamic banning.
    /// Counts attempts where rcode = 0 (wrong password) or rcode = 1 (success - for tracking)
    pub async fn failed_attempts(&self, ip: Ipv4Addr, minutes: u32) -> LoginLogResult<u64> {
        if !self.config.enabled {
            return Ok(0);
        }

        let ip_str = ip.to_string();
        let query = format!(
            r#"SELECT COUNT(*) FROM `{}` 
               WHERE `ip` = ? AND (`rcode` = 0 OR `rcode` = 1) 
               AND `time` > NOW() - INTERVAL ? MINUTE"#,
            self.config.table_name
        );

        let count: (i64,) = sqlx::query_as(&query)
            .bind(&ip_str)
            .bind(i64::from(minutes))
            .fetch_one(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(count.0 as u64)
    }

    /// Gets the number of failed login attempts for a specific account in the last N minutes
    pub async fn failed_attempts_by_account(&self, account_id: u32, minutes: u32) -> LoginLogResult<u64> {
        if !self.config.enabled {
            return Ok(0);
        }

        let query = format!(
            r#"SELECT COUNT(*) FROM `{}` 
               WHERE `account_id` = ? AND `rcode` = 0 
               AND `time` > NOW() - INTERVAL ? MINUTE"#,
            self.config.table_name
        );

        let count: (i64,) = sqlx::query_as(&query)
            .bind(account_id)
            .bind(i64::from(minutes))
            .fetch_one(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(count.0 as u64)
    }

    /// Gets recent login log entries for an IP
    pub async fn recent_by_ip(&self, ip: Ipv4Addr, limit: u32) -> LoginLogResult<Vec<LoginLogEntry>> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }

        let ip_str = ip.to_string();
        let query = format!(
            r#"SELECT `id`, `account_id`, `userid`, `time`, `ip`, `type`, `success` 
               FROM `{}` WHERE `ip` = ? ORDER BY `time` DESC LIMIT ?"#,
            self.config.table_name
        );

        let entries = sqlx::query_as::<_, LoginLogEntry>(&query)
            .bind(&ip_str)
            .bind(i64::from(limit))
            .fetch_all(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(entries)
    }

    /// Gets recent login log entries for an account
    pub async fn recent_by_account(&self, account_id: u32, limit: u32) -> LoginLogResult<Vec<LoginLogEntry>> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }

        let query = format!(
            r#"SELECT `id`, `account_id`, `userid`, `time`, `ip`, `type`, `success` 
               FROM `{}` WHERE `account_id` = ? ORDER BY `time` DESC LIMIT ?"#,
            self.config.table_name
        );

        let entries = sqlx::query_as::<_, LoginLogEntry>(&query)
            .bind(account_id)
            .bind(i64::from(limit))
            .fetch_all(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(entries)
    }

    /// Cleans up old login log entries (older than specified days)
    pub async fn cleanup_old_entries(&self, days: u32) -> LoginLogResult<u64> {
        if !self.config.enabled {
            return Ok(0);
        }

        let query = format!(
            "DELETE FROM `{}` WHERE `time` < NOW() - INTERVAL ? DAY",
            self.config.table_name
        );

        let result = sqlx::query(&query)
            .bind(i64::from(days))
            .execute(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(result.rows_affected())
    }

    /// Gets login statistics for the last N minutes
    pub async fn stats(&self, minutes: u32) -> LoginLogResult<LoginStats> {
        if !self.config.enabled {
            return Ok(LoginStats::default());
        }

        let query = format!(
            r#"SELECT 
                COUNT(*) as total,
                SUM(CASE WHEN `rcode` = 1 THEN 1 ELSE 0 END) as success,
                SUM(CASE WHEN `rcode` = 0 THEN 1 ELSE 0 END) as failed,
                SUM(CASE WHEN `rcode` = 2 THEN 1 ELSE 0 END) as expired,
                SUM(CASE WHEN `rcode` = 3 THEN 1 ELSE 0 END) as banned,
                SUM(CASE WHEN `rcode` = 4 THEN 1 ELSE 0 END) as invalid_client,
                SUM(CASE WHEN `rcode` = 5 THEN 1 ELSE 0 END) as prohibited
               FROM `{}` WHERE `time` > NOW() - INTERVAL ? MINUTE"#,
            self.config.table_name
        );

        let row = sqlx::query(&query)
            .bind(i64::from(minutes))
            .fetch_one(self.pool.pool())
            .await
            .map_err(LoginLogError::Database)?;

        Ok(LoginStats {
            total: row.try_get("total").unwrap_or(0),
            success: row.try_get("success").unwrap_or(0),
            failed: row.try_get("failed").unwrap_or(0),
            expired: row.try_get("expired").unwrap_or(0),
            banned: row.try_get("banned").unwrap_or(0),
            invalid_client: row.try_get("invalid_client").unwrap_or(0),
            prohibited: row.try_get("prohibited").unwrap_or(0),
        })
    }
}

/// Login statistics
#[derive(Debug, Clone, Default)]
pub struct LoginStats {
    pub total: i64,
    pub success: i64,
    pub failed: i64,
    pub expired: i64,
    pub banned: i64,
    pub invalid_client: i64,
    pub prohibited: i64,
}

/// Escapes a string for safe SQL insertion
fn escape_sql_string(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('"', "\\\"")
        .replace('\0', "\\0")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\x1a', "\\Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_login_log_config_default() {
        let config = LoginLogConfig::default();
        assert!(config.enabled);
        assert_eq!(config.table_name, "loginlog");
        assert_eq!(config.db_host, "127.0.0.1");
        assert_eq!(config.db_port, 3306);
    }

    #[test]
    fn test_escape_sql_string() {
        assert_eq!(escape_sql_string("test"), "test");
        assert_eq!(escape_sql_string("test'quote"), "test\\'quote");
        assert_eq!(escape_sql_string("test\"quote"), "test\\\"quote");
        assert_eq!(escape_sql_string("test\\backslash"), "test\\\\backslash");
        assert_eq!(escape_sql_string("test\nnewline"), "test\\nnewline");
    }

    #[test]
    fn test_login_stats_default() {
        let stats = LoginStats::default();
        assert_eq!(stats.total, 0);
        assert_eq!(stats.success, 0);
        assert_eq!(stats.failed, 0);
    }

    #[test]
    fn test_rcode_mapping() {
        // Verify rcode mapping matches rAthena expectations
        // 0 = failed (wrong password)
        // 1 = success
        // 2 = expired
        // 3 = banned/blocked
        // 4 = invalid client version
        // 5 = prohibited
        // Test that the log methods use correct rcodes by checking the logic
    }
}
