//! Account repository with full CRUD operations.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::{query, query_as, MySql, Row};

/// Account entity matching the `accounts` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Account {
    pub account_id: u32,
    pub userid: String,
    pub user_pass: String,
    pub sex: String, // 'M' or 'F'
    pub email: String,
    pub group_id: u32,
    pub state: i32,
    pub unban_time: u64,
    pub expiration_time: u64,
    pub logincount: u32,
    pub lastlogin: Option<NaiveDateTime>,
    pub last_ip: String,
    pub vip_time: u64,
    pub old_group: u32,
    pub character_slots: u8,
    pub pincode: String,
    pub pincode_change: u64,
    pub last_mac: String,
    pub last_ip2: String,
}

/// New account data for insertion (without auto-increment ID).
#[derive(Debug, Clone)]
pub struct NewAccount {
    pub userid: String,
    pub user_pass: String,
    pub sex: String,
    pub email: String,
    pub group_id: u32,
    pub state: i32,
    pub unban_time: u64,
    pub expiration_time: u64,
    pub logincount: u32,
    pub lastlogin: Option<NaiveDateTime>,
    pub last_ip: String,
    pub vip_time: u64,
    pub old_group: u32,
    pub character_slots: u8,
    pub pincode: String,
    pub pincode_change: u64,
    pub last_mac: String,
    pub last_ip2: String,
}

/// Account repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct AccountRepository {
    pool: ResilientPool,
}

impl AccountRepository {
    /// Creates a new `AccountRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    /// Inserts a new account.
    /// Returns the auto-generated `account_id`.
    pub async fn insert(&self, account: &NewAccount) -> DbResult<u32> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `accounts` (
                    `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                    `unban_time`, `expiration_time`, `logincount`, `lastlogin`,
                    `last_ip`, `vip_time`, `old_group`, `character_slots`,
                    `pincode`, `pincode_change`, `last_mac`, `last_ip2`
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                    account.userid,
                    account.user_pass,
                    account.sex.to_string(),
                    account.email,
                    account.group_id as i64,
                    account.state as i64,
                    account.unban_time as i64,
                    account.expiration_time as i64,
                    account.logincount as i64,
                    account.lastlogin,
                    account.last_ip,
                    account.vip_time as i64,
                    account.old_group as i64,
                    account.character_slots as i64,
                    account.pincode,
                    account.pincode_change as i64,
                    account.last_mac,
                    account.last_ip2,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Finds an account by account_id.
    pub async fn find_by_id(&self, account_id: u32) -> DbResult<Option<Account>> {
        let account = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                WHERE `account_id` = ?
                "#,
                    account_id as i64
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(account)
    }

    /// Finds an account by userid (unique).
    pub async fn find_by_userid(&self, userid: &str) -> DbResult<Option<Account>> {
        let account = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                WHERE `userid` = ?
                "#,
                    userid
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(account)
    }

    /// Finds an account by email.
    pub async fn find_by_email(&self, email: &str) -> DbResult<Option<Account>> {
        let account = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                WHERE `email` = ?
                "#,
                    email
                )
                .fetch_optional(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(account)
    }

    /// Updates an account's password.
    pub async fn update_password(&self, account_id: u32, new_password_hash: &str) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `accounts` SET `user_pass` = ? WHERE `account_id` = ?",
                    new_password_hash,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates an account's last login info.
    pub async fn update_last_login(&self, account_id: u32, ip: &str, mac: &str) -> DbResult<bool> {
        let now = chrono::Utc::now().naive_utc();
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                UPDATE `accounts`
                SET `lastlogin` = ?, `last_ip` = ?, `last_mac` = ?, `logincount` = `logincount` + 1
                WHERE `account_id` = ?
                "#,
                    now,
                    ip,
                    mac,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates account state (ban/unban).
    pub async fn update_state(&self, account_id: u32, state: i32, unban_time: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `accounts` SET `state` = ?, `unban_time` = ? WHERE `account_id` = ?",
                    state as i64,
                    unban_time as i64,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates VIP time.
    pub async fn update_vip_time(&self, account_id: u32, vip_time: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `accounts` SET `vip_time` = ? WHERE `account_id` = ?",
                    vip_time as i64,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates PIN code.
    pub async fn update_pincode(&self, account_id: u32, pincode: &str, pincode_change: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `accounts` SET `pincode` = ?, `pincode_change` = ? WHERE `account_id` = ?",
                    pincode,
                    pincode_change as i64,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates character slots.
    pub async fn update_character_slots(&self, account_id: u32, slots: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `accounts` SET `character_slots` = ? WHERE `account_id` = ?",
                    slots as i64,
                    account_id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes an account by ID.
    pub async fn delete(&self, account_id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `accounts` WHERE `account_id` = ?", account_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists accounts with pagination.
    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                ORDER BY `account_id` DESC
                LIMIT ? OFFSET ?
                "#,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(accounts)
    }

    /// Counts total accounts.
    pub async fn count(&self) -> DbResult<u64> {
        let row = self
            .pool
            .query_with_retry(|p| async move {
                query!("SELECT COUNT(*) as count FROM `accounts`")
                    .fetch_one(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        let count: i64 = row.get::<_, String>("count")?;
        Ok(count as u64)
    }

    /// Gets accounts by group_id.
    pub async fn find_by_group(&self, group_id: u32, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                WHERE `group_id` = ?
                ORDER BY `account_id` DESC
                LIMIT ? OFFSET ?
                "#,
                    group_id as i64,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(accounts)
    }

    /// Gets banned accounts.
    pub async fn get_banned(&self, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = self
            .pool
            .query_with_retry(|p| async move {
                query_as!(
                    Account,
                    r#"
                SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                       `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                       `vip_time`, `old_group`, `character_slots`, `pincode`, `pincode_change`,
                       `last_mac`, `last_ip2`
                FROM `accounts`
                WHERE `state` != 0
                ORDER BY `unban_time` ASC
                LIMIT ? OFFSET ?
                "#,
                    limit as i64,
                    offset as i64
                )
                .fetch_all(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(accounts)
    }
}
