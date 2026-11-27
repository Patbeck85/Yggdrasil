//! Account Repository Module
//!
//! SQLx-based implementation of the rAthena account database interface.
//! Supports VIP system, web authentication tokens, and brute-force IP ban integration.

use chrono::{NaiveDateTime, Utc};
use rathena_db::ResilientPool;
use std::sync::Arc;
use thiserror::Error;

/// Web authentication token length (matching rAthena constant)
pub const WEB_AUTH_TOKEN_LENGTH: usize = 32;
/// Username length (matching rAthena NAME_LENGTH)
pub const NAME_LENGTH: usize = 24;
/// Password length (matching rAthena PASSWD_LENGTH)
pub const PASSWD_LENGTH: usize = 32;
/// PIN code length
pub const PINCODE_LENGTH: usize = 4;

/// Account gender/sex enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, sqlx::Type)]
#[sqlx(type_name = "ENUM", rename_all = "lowercase")]
pub enum Sex {
    #[default]
    #[sqlx(rename = "M")]
    Male,
    #[sqlx(rename = "F")]
    Female,
    #[sqlx(rename = "S")]
    Server,
}

impl From<char> for Sex {
    fn from(c: char) -> Self {
        match c.to_ascii_uppercase() {
            'M' => Sex::Male,
            'F' => Sex::Female,
            'S' => Sex::Server,
            _ => Sex::Male,
        }
    }
}

impl From<Sex> for char {
    fn from(s: Sex) -> Self {
        match s {
            Sex::Male => 'M',
            Sex::Female => 'F',
            Sex::Server => 'S',
        }
    }
}

impl std::fmt::Display for Sex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", char::from(*self))
    }
}

/// Account state enumeration (matching rAthena packet 0x006a values + 1)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccountState {
    #[default]
    Ok = 0,
    Banned = 1,
    Expired = 2,
    InvalidPassword = 3,
    InvalidClientVersion = 4,
    Prohibited = 5,
    Unknown = 6,
}

impl From<i32> for AccountState {
    fn from(v: i32) -> Self {
        match v {
            0 => AccountState::Ok,
            1 => AccountState::Banned,
            2 => AccountState::Expired,
            3 => AccountState::InvalidPassword,
            4 => AccountState::InvalidClientVersion,
            5 => AccountState::Prohibited,
            _ => AccountState::Unknown,
        }
    }
}

/// Account data structure matching rAthena's mmo_account (`login` table).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Account {
    pub account_id: u32,
    pub userid: String,
    pub user_pass: String,
    pub sex: String,
    pub email: String,
    pub group_id: i8,
    pub state: u32,
    pub unban_time: u32,
    pub expiration_time: u32,
    pub logincount: u32,
    pub lastlogin: Option<NaiveDateTime>,
    pub last_ip: String,
    pub birthdate: Option<chrono::NaiveDate>,
    pub character_slots: u8,
    pub pincode: String,
    pub pincode_change: u32,
    pub vip_time: u32,
    pub old_group: i8,
    pub web_auth_token: String,
    pub web_auth_token_enabled: i8,
    pub language: String,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            account_id: 0,
            userid: String::new(),
            user_pass: String::new(),
            sex: "M".to_string(),
            email: "a@a.com".to_string(),
            group_id: 0,
            state: 0,
            unban_time: 0,
            expiration_time: 0,
            logincount: 0,
            lastlogin: None,
            last_ip: String::new(),
            birthdate: None,
            character_slots: 0,
            pincode: String::new(),
            pincode_change: 0,
            vip_time: 0,
            old_group: 0,
            web_auth_token: String::new(),
            web_auth_token_enabled: 0,
            language: String::new(),
        }
    }
}

impl Account {
    /// Creates a new account with default values
    pub fn new(
        userid: impl Into<String>,
        pass: impl Into<String>,
        sex: impl Into<String>,
        last_ip: impl Into<String>,
    ) -> Self {
        let now = Utc::now().timestamp();
        Self {
            userid: userid.into(),
            user_pass: pass.into(),
            sex: sex.into(),
            last_ip: last_ip.into(),
            expiration_time: u32::try_from(now + 2592000).unwrap_or(0), // 30 days default
            character_slots: 9,                                         // MIN_CHARS
            web_auth_token: generate_web_auth_token(),
            ..Default::default()
        }
    }

    /// Checks if the account is banned
    pub fn is_banned(&self) -> bool {
        i64::from(self.unban_time) > 0 && i64::from(self.unban_time) > Utc::now().timestamp()
    }

    /// Checks if the account is expired
    pub fn is_expired(&self) -> bool {
        i64::from(self.expiration_time) > 0 && i64::from(self.expiration_time) < Utc::now().timestamp()
    }

    /// Checks if the account has VIP status active
    pub fn is_vip_active(&self) -> bool {
        i64::from(self.vip_time) > 0 && i64::from(self.vip_time) > Utc::now().timestamp()
    }

    /// Gets the account state as enum
    pub fn account_state(&self) -> AccountState {
        (self.state.cast_signed()).into()
    }
}

/// Generates a random web authentication token
fn generate_web_auth_token() -> String {
    use rand::Rng;
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::rng();
    (0..WEB_AUTH_TOKEN_LENGTH)
        .map(|_| CHARSET[rng.random_range(0..CHARSET.len())] as char)
        .collect()
}

/// Account repository errors
#[derive(Debug, Error)]
pub enum AccountRepoError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Pool error: {0}")]
    Pool(String),
    #[error("Account not found")]
    NotFound,
    #[error("Duplicate account: {0}")]
    Duplicate(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("VIP system not enabled")]
    VipDisabled,
}

/// Result type for account repository operations
pub type AccountRepoResult<T> = Result<T, AccountRepoError>;

/// Account repository trait defining the database operations
#[async_trait::async_trait]
pub trait AccountRepository: Send + Sync {
    /// Initializes the repository
    async fn init(&self) -> AccountRepoResult<()>;

    /// Creates a new account
    async fn create(&self, account: &mut Account) -> AccountRepoResult<()>;

    /// Removes an account by ID
    async fn remove(&self, account_id: u32) -> AccountRepoResult<bool>;

    /// Loads account by numeric ID
    async fn load_num(&self, account_id: u32) -> AccountRepoResult<Account>;

    /// Loads account by username (userid)
    async fn load_str(&self, userid: &str) -> AccountRepoResult<Account>;

    /// Saves (updates) an existing account
    async fn save(&self, account: &Account, refresh_token: bool) -> AccountRepoResult<()>;

    /// Enables web auth token for an account
    async fn enable_webtoken(&self, account_id: u32) -> AccountRepoResult<bool>;

    /// Disables web auth token for an account
    async fn disable_webtoken(&self, account_id: u32) -> AccountRepoResult<bool>;

    /// Removes all web auth tokens
    async fn remove_webtokens(&self) -> AccountRepoResult<u64>;

    /// Enables VIP monitoring for an account
    async fn enable_monitor_vip(&self, account_id: u32, vip_time: i64) -> AccountRepoResult<bool>;

    /// Disables VIP monitoring for an account
    async fn disable_monitor_vip(&self, account_id: u32) -> AccountRepoResult<bool>;

    /// Checks if an account exists by username
    async fn exists_by_userid(&self, userid: &str) -> AccountRepoResult<bool>;

    /// Gets the next available account ID (for manual assignment)
    async fn next_account_id(&self) -> AccountRepoResult<u32>;
}

/// SQLx-based account repository implementation
pub struct SqlAccountRepository {
    pool: Arc<ResilientPool>,
    vip_enabled: bool,
    vip_group: u32,
}

impl SqlAccountRepository {
    /// Creates a new SQL account repository
    pub fn new(pool: Arc<ResilientPool>, vip_enabled: bool, vip_group: u32) -> Self {
        Self {
            pool,
            vip_enabled,
            vip_group,
        }
    }

    /// Returns the inner pool reference
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }
}

#[async_trait::async_trait]
impl AccountRepository for SqlAccountRepository {
    async fn init(&self) -> AccountRepoResult<()> {
        // Health check to verify connection
        self.pool
            .health_check()
            .await
            .map_err(|e| AccountRepoError::Pool(e.to_string()))?;
        Ok(())
    }

    async fn create(&self, account: &mut Account) -> AccountRepoResult<()> {
        // Check for duplicate username
        if self.exists_by_userid(&account.userid).await? {
            return Err(AccountRepoError::Duplicate(account.userid.clone()));
        }

        // Assign account_id if not set
        if account.account_id == 0 {
            account.account_id = self.next_account_id().await?;
        }

        // Generate web auth token if empty
        if account.web_auth_token.is_empty() {
            account.web_auth_token = generate_web_auth_token();
        }

        let result = sqlx::query(
            r#"
            INSERT INTO `login` (
                `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                `birthdate`, `character_slots`, `pincode`, `pincode_change`,
                `vip_time`, `old_group`, `web_auth_token`, `web_auth_token_enabled`, `language`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(account.account_id)
        .bind(&account.userid)
        .bind(&account.user_pass)
        .bind(account.sex.to_string())
        .bind(&account.email)
        .bind(account.group_id)
        .bind(account.state)
        .bind(account.unban_time)
        .bind(account.expiration_time)
        .bind(account.logincount)
        .bind(account.lastlogin)
        .bind(&account.last_ip)
        .bind(account.birthdate)
        .bind(account.character_slots)
        .bind(&account.pincode)
        .bind(account.pincode_change)
        .bind(account.vip_time)
        .bind(account.old_group)
        .bind(&account.web_auth_token)
        .bind(account.web_auth_token_enabled)
        .bind(&account.language)
        .execute(self.pool.pool())
        .await
        .map_err(AccountRepoError::Database)?;

        if result.rows_affected() == 0 {
            return Err(AccountRepoError::Database(sqlx::Error::RowNotFound));
        }

        Ok(())
    }

    async fn remove(&self, account_id: u32) -> AccountRepoResult<bool> {
        let result = sqlx::query("DELETE FROM `login` WHERE `account_id` = ?")
            .bind(account_id)
            .execute(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    async fn load_num(&self, account_id: u32) -> AccountRepoResult<Account> {
        let account = sqlx::query_as::<_, Account>("SELECT * FROM `login` WHERE `account_id` = ?")
            .bind(account_id)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?
            .ok_or(AccountRepoError::NotFound)?;

        Ok(account)
    }

    async fn load_str(&self, userid: &str) -> AccountRepoResult<Account> {
        let account = sqlx::query_as::<_, Account>(
            r#"SELECT
                `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                `birthdate`, `character_slots`, `pincode`, `pincode_change`,
                `vip_time`, `old_group`, `web_auth_token`, `web_auth_token_enabled`, `language`
            FROM `login` WHERE `userid` = ?"#,
        )
        .bind(userid)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(AccountRepoError::Database)?
        .ok_or(AccountRepoError::NotFound)?;

        Ok(account)
    }

    async fn save(&self, account: &Account, refresh_token: bool) -> AccountRepoResult<()> {
        let web_auth_token = if refresh_token {
            generate_web_auth_token()
        } else {
            account.web_auth_token.clone()
        };

        let result = sqlx::query(
            r#"
            UPDATE `login` SET
                `user_pass` = ?, `sex` = ?, `email` = ?, `group_id` = ?, `state` = ?,
                `unban_time` = ?, `expiration_time` = ?, `logincount` = ?,
                `lastlogin` = ?, `last_ip` = ?, `birthdate` = ?, `vip_time` = ?, `old_group` = ?,
                `character_slots` = ?, `pincode` = ?, `pincode_change` = ?,
                `web_auth_token` = ?, `web_auth_token_enabled` = ?, `language` = ?
            WHERE `account_id` = ?
            "#,
        )
        .bind(&account.user_pass)
        .bind(account.sex.to_string())
        .bind(&account.email)
        .bind(account.group_id)
        .bind(account.state)
        .bind(account.unban_time)
        .bind(account.expiration_time)
        .bind(account.logincount)
        .bind(account.lastlogin)
        .bind(&account.last_ip)
        .bind(account.birthdate)
        .bind(account.vip_time)
        .bind(account.old_group)
        .bind(account.character_slots)
        .bind(&account.pincode)
        .bind(account.pincode_change)
        .bind(&web_auth_token)
        .bind(account.web_auth_token_enabled)
        .bind(&account.language)
        .bind(account.account_id)
        .execute(self.pool.pool())
        .await
        .map_err(AccountRepoError::Database)?;

        if result.rows_affected() == 0 {
            return Err(AccountRepoError::NotFound);
        }

        Ok(())
    }

    async fn enable_webtoken(&self, account_id: u32) -> AccountRepoResult<bool> {
        let token = generate_web_auth_token();
        let result = sqlx::query("UPDATE `login` SET `web_auth_token` = ? WHERE `account_id` = ?")
            .bind(&token)
            .bind(account_id)
            .execute(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    async fn disable_webtoken(&self, account_id: u32) -> AccountRepoResult<bool> {
        let result = sqlx::query("UPDATE `login` SET `web_auth_token` = '' WHERE `account_id` = ?")
            .bind(account_id)
            .execute(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    async fn remove_webtokens(&self) -> AccountRepoResult<u64> {
        let result = sqlx::query("UPDATE `login` SET `web_auth_token` = ''")
            .execute(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected())
    }

    async fn enable_monitor_vip(&self, account_id: u32, vip_time: i64) -> AccountRepoResult<bool> {
        if !self.vip_enabled {
            return Err(AccountRepoError::VipDisabled);
        }

        let new_group = if vip_time > 0 { self.vip_group } else { 0 };
        let result = sqlx::query(
            "UPDATE `login` SET `vip_time` = ?, `old_group` = `group_id`, `group_id` = ? WHERE `account_id` = ?",
        )
        .bind(vip_time)
        .bind(new_group)
        .bind(account_id)
        .execute(self.pool.pool())
        .await
        .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    async fn disable_monitor_vip(&self, account_id: u32) -> AccountRepoResult<bool> {
        if !self.vip_enabled {
            return Err(AccountRepoError::VipDisabled);
        }

        let result = sqlx::query(
            "UPDATE `login` SET `vip_time` = 0, `group_id` = `old_group`, `old_group` = 0 WHERE `account_id` = ?",
        )
        .bind(account_id)
        .execute(self.pool.pool())
        .await
        .map_err(AccountRepoError::Database)?;

        Ok(result.rows_affected() > 0)
    }

    async fn exists_by_userid(&self, userid: &str) -> AccountRepoResult<bool> {
        let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM `login` WHERE `userid` = ?")
            .bind(userid)
            .fetch_one(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(count.0 > 0)
    }

    async fn next_account_id(&self) -> AccountRepoResult<u32> {
        let max_id: Option<(u32,)> = sqlx::query_as("SELECT MAX(`account_id`) FROM `login`")
            .fetch_optional(self.pool.pool())
            .await
            .map_err(AccountRepoError::Database)?;

        Ok(max_id.map(|(id,)| id + 1).unwrap_or(2000000)) // START_ACCOUNT_NUM
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sex_from_char() {
        assert_eq!(Sex::from('M'), Sex::Male);
        assert_eq!(Sex::from('F'), Sex::Female);
        assert_eq!(Sex::from('S'), Sex::Server);
        assert_eq!(Sex::from('m'), Sex::Male);
        assert_eq!(Sex::from('f'), Sex::Female);
        assert_eq!(Sex::from('X'), Sex::Male); // default
    }

    #[test]
    fn test_sex_to_char() {
        assert_eq!(char::from(Sex::Male), 'M');
        assert_eq!(char::from(Sex::Female), 'F');
        assert_eq!(char::from(Sex::Server), 'S');
    }

    #[test]
    fn test_account_default() {
        let acc = Account::default();
        assert_eq!(acc.account_id, 0);
        assert_eq!(acc.sex, "M");
        assert_eq!(acc.email, "a@a.com");
        assert_eq!(acc.character_slots, 0);
    }

    #[test]
    fn test_account_new() {
        let acc = Account::new("testuser", "testpass", "M", "127.0.0.1");
        assert_eq!(acc.userid, "testuser");
        assert_eq!(acc.user_pass, "testpass");
        assert_eq!(acc.sex, "M");
        assert_eq!(acc.last_ip, "127.0.0.1");
        assert_eq!(acc.character_slots, 9);
        assert_eq!(acc.web_auth_token.len(), WEB_AUTH_TOKEN_LENGTH);
    }

    #[test]
    fn test_account_is_banned() {
        let now = Utc::now().timestamp();
        let mut acc = Account {
            unban_time: u32::try_from(now + 3600).unwrap_or(0),
            ..Default::default()
        };
        assert!(acc.is_banned());

        acc.unban_time = (now - 3600) as u32; // 1 hour in past
        assert!(!acc.is_banned());

        acc.unban_time = 0;
        assert!(!acc.is_banned());
    }

    #[test]
    fn test_account_is_expired() {
        let now = Utc::now().timestamp();
        let mut acc = Account {
            expiration_time: u32::try_from(now + 3600).unwrap_or(0),
            ..Default::default()
        };
        assert!(!acc.is_expired());

        acc.expiration_time = (now - 3600) as u32; // 1 hour in past
        assert!(acc.is_expired());

        acc.expiration_time = 0;
        assert!(!acc.is_expired());
    }

    #[test]
    fn test_account_is_vip_active() {
        let now = Utc::now().timestamp();
        let mut acc = Account {
            vip_time: u32::try_from(now + 3600).unwrap_or(0),
            ..Default::default()
        };
        assert!(acc.is_vip_active());

        acc.vip_time = (now - 3600) as u32; // 1 hour in past
        assert!(!acc.is_vip_active());

        acc.vip_time = 0;
        assert!(!acc.is_vip_active());
    }

    #[test]
    fn test_account_state_from_i32() {
        assert_eq!(AccountState::from(0), AccountState::Ok);
        assert_eq!(AccountState::from(1), AccountState::Banned);
        assert_eq!(AccountState::from(2), AccountState::Expired);
        assert_eq!(AccountState::from(3), AccountState::InvalidPassword);
        assert_eq!(AccountState::from(4), AccountState::InvalidClientVersion);
        assert_eq!(AccountState::from(5), AccountState::Prohibited);
        assert_eq!(AccountState::from(99), AccountState::Unknown);
    }

    #[test]
    fn test_generate_web_auth_token() {
        let token1 = generate_web_auth_token();
        let token2 = generate_web_auth_token();
        assert_eq!(token1.len(), WEB_AUTH_TOKEN_LENGTH);
        assert_eq!(token2.len(), WEB_AUTH_TOKEN_LENGTH);
        assert_ne!(token1, token2); // Should be different with high probability
    }
}
