//! Account repository with full CRUD operations.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::{NaiveDateTime, Utc};
use sqlx::{query, query_as, Row};

/// Account entity matching the `login` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Account {
    pub account_id: u32,
    pub userid: String,
    pub user_pass: String,
    pub sex: String, // 'M' or 'F'
    pub email: String,
    pub group_id: i8,
    pub state: u32,
    pub unban_time: u32,
    pub expiration_time: u32,
    pub logincount: u32,
    pub lastlogin: Option<NaiveDateTime>,
    pub last_ip: String,
    pub vip_time: u32,
    pub old_group: i8,
}

/// New account data for insertion (without auto-increment ID).
#[derive(Debug, Clone)]
pub struct NewAccount {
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
    pub vip_time: u32,
    pub old_group: i8,
}

/// Account repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct AccountRepository {
    pool: ResilientPool,
}

impl AccountRepository {
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    pub async fn insert(&self, account: &NewAccount) -> DbResult<u32> {
        let result = query(
            r#"
            INSERT INTO `login` (
                `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                `unban_time`, `expiration_time`, `logincount`, `lastlogin`,
                `last_ip`, `vip_time`, `old_group`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&account.userid)
        .bind(&account.user_pass)
        .bind(&account.sex)
        .bind(&account.email)
        .bind(account.group_id as i64)
                .bind(account.state.cast_signed())
                .bind(account.unban_time.cast_signed())
                .bind(account.expiration_time.cast_signed())
                .bind(account.logincount as i64)
                .bind(account.lastlogin)
                .bind(&account.last_ip)
                .bind(account.vip_time.cast_signed())
                .bind(account.old_group as i64)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        let id = u32::try_from(result.last_insert_id())
            .map_err(|e| DbError::Query(format!("last_insert_id overflow: {e}")))?;
        Ok(id)
    }

    pub async fn find_by_id(&self, account_id: u32) -> DbResult<Option<Account>> {
        let account = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            WHERE `account_id` = ?
            "#,
        )
        .bind(account_id.cast_signed())
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(account)
    }

    pub async fn find_by_userid(&self, userid: &str) -> DbResult<Option<Account>> {
        let account = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            WHERE `userid` = ?
            "#,
        )
        .bind(userid)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(account)
    }

    pub async fn find_by_email(&self, email: &str) -> DbResult<Option<Account>> {
        let account = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            WHERE `email` = ?
            "#,
        )
        .bind(email)
        .fetch_optional(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(account)
    }

    pub async fn update_password(&self, account_id: u32, new_password_hash: &str) -> DbResult<bool> {
        let result = query("UPDATE `login` SET `user_pass` = ? WHERE `account_id` = ?")
            .bind(new_password_hash)
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_last_login(&self, account_id: u32, ip: &str, _mac: &str) -> DbResult<bool> {
        let now = Utc::now().naive_utc();
        let result = query(
            r#"
            UPDATE `login`
            SET `lastlogin` = ?, `last_ip` = ?, `logincount` = `logincount` + 1
            WHERE `account_id` = ?
            "#,
        )
        .bind(now)
        .bind(ip)
        .bind(account_id.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_state(&self, account_id: u32, state: u32, unban_time: u32) -> DbResult<bool> {
        let result = query("UPDATE `login` SET `state` = ?, `unban_time` = ? WHERE `account_id` = ?")
            .bind(state.cast_signed())
            .bind(unban_time.cast_signed())
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_vip_time(&self, account_id: u32, vip_time: u32) -> DbResult<bool> {
        let result = query("UPDATE `login` SET `vip_time` = ? WHERE `account_id` = ?")
            .bind(vip_time.cast_signed())
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_pincode(&self, account_id: u32, pincode: &str, pincode_change: u64) -> DbResult<bool> {
        let result = query("UPDATE `login` SET `pincode` = ?, `pincode_change` = ? WHERE `account_id` = ?")
            .bind(pincode)
            .bind(pincode_change.cast_signed())
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn update_character_slots(&self, account_id: u32, slots: u8) -> DbResult<bool> {
        let result = query("UPDATE `login` SET `character_slots` = ? WHERE `account_id` = ?")
            .bind(slots as i64)
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn delete(&self, account_id: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `login` WHERE `account_id` = ?")
            .bind(account_id.cast_signed())
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn list(&self, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            ORDER BY `account_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(accounts)
    }

    pub async fn count(&self) -> DbResult<u64> {
        let row = query("SELECT COUNT(*) as count FROM `login`")
            .fetch_one(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let count: i64 = row.get::<i64, _>("count");
        Ok(count.cast_unsigned())
    }

    pub async fn find_by_group(&self, group_id: u32, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            WHERE `group_id` = ?
            ORDER BY `account_id` DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(group_id.cast_signed())
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(accounts)
    }

    pub async fn get_banned(&self, limit: u32, offset: u32) -> DbResult<Vec<Account>> {
        let accounts = query_as::<_, Account>(
            r#"
            SELECT `account_id`, `userid`, `user_pass`, `sex`, `email`, `group_id`, `state`,
                   `unban_time`, `expiration_time`, `logincount`, `lastlogin`, `last_ip`,
                   `vip_time`, `old_group`
            FROM `login`
            WHERE `state` != 0
            ORDER BY `unban_time` ASC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(accounts)
    }
}
