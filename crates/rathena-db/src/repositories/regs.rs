//! Global registers repository for character/account variables.
//! Backed by the real rAthena schema:
//! `acc_reg_num`, `acc_reg_str`, `char_reg_num`, `char_reg_str`,
//! `global_acc_reg_num`, `global_acc_reg_str` and `mapreg`.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::{query, query_as, Row};

// ==================== Account registers (numeric) ====================

/// Integer register for an account (`acc_reg_num`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AccRegNum {
    pub account_id: u32,
    pub key: Vec<u8>,
    pub index: u32,
    pub value: i64,
}

/// New integer account register for insertion.
#[derive(Debug, Clone)]
pub struct NewAccRegNum {
    pub account_id: u32,
    pub key: Vec<u8>,
    pub index: u32,
    pub value: i64,
}

/// String register for an account (`acc_reg_str`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AccRegStr {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: String,
}

/// New string account register for insertion.
#[derive(Debug, Clone)]
pub struct NewAccRegStr {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: String,
}

// ==================== Character registers (numeric) ====================

/// Integer register for a character (`char_reg_num`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CharRegNum {
    pub char_id: u64,
    pub key: String,
    pub index: u32,
    pub value: i64,
}

/// New integer character register for insertion.
#[derive(Debug, Clone)]
pub struct NewCharRegNum {
    pub char_id: u64,
    pub key: String,
    pub index: u32,
    pub value: i64,
}

/// String register for a character (`char_reg_str`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CharRegStr {
    pub char_id: u64,
    pub key: String,
    pub index: u32,
    pub value: String,
}

/// New string character register for insertion.
#[derive(Debug, Clone)]
pub struct NewCharRegStr {
    pub char_id: u64,
    pub key: String,
    pub index: u32,
    pub value: String,
}

// ==================== Global account registers ====================

/// Integer register for a global account (`global_acc_reg_num`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GlobalAccRegNum {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: i64,
}

/// New integer global account register for insertion.
#[derive(Debug, Clone)]
pub struct NewGlobalAccRegNum {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: i64,
}

/// String register for a global account (`global_acc_reg_str`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GlobalAccRegStr {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: String,
}

/// New string global account register for insertion.
#[derive(Debug, Clone)]
pub struct NewGlobalAccRegStr {
    pub account_id: u32,
    pub key: String,
    pub index: u32,
    pub value: String,
}

// ==================== Map registers ====================

/// Map register (`mapreg`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MapReg {
    pub varname: Vec<u8>,
    pub index: u32,
    pub value: String,
}

/// New map register for insertion.
#[derive(Debug, Clone)]
pub struct NewMapReg {
    pub varname: Vec<u8>,
    pub index: u32,
    pub value: String,
}

/// Registers repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct RegsRepository {
    pool: ResilientPool,
}

impl RegsRepository {
    /// Creates a new `RegsRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    // ==================== acc_reg_num ====================

    /// Inserts or updates an integer account register.
    pub async fn set_acc_reg_num(&self, reg: &NewAccRegNum) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `acc_reg_num` (`account_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind(reg.account_id.cast_signed())
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets an integer account register value.
    pub async fn get_acc_reg_num(&self, account_id: u32, key: &str, index: u32) -> DbResult<Option<i64>> {
        let row = query("SELECT `value` FROM `acc_reg_num` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .fetch_optional(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<i64, _>("value")))
    }

    /// Deletes an integer account register.
    pub async fn delete_acc_reg_num(&self, account_id: u32, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `acc_reg_num` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all integer registers for an account.
    pub async fn get_all_acc_reg_num_by_account(&self, account_id: u32) -> DbResult<Vec<AccRegNum>> {
        let regs = query_as::<_, AccRegNum>(
            "SELECT `account_id`, `key`, `index`, `value` FROM `acc_reg_num` WHERE `account_id` = ?",
        )
        .bind(account_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== acc_reg_str ====================

    /// Inserts or updates a string account register.
    pub async fn set_acc_reg_str(&self, reg: &NewAccRegStr) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `acc_reg_str` (`account_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind(reg.account_id.cast_signed())
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(&reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a string account register value.
    pub async fn get_acc_reg_str(&self, account_id: u32, key: &str, index: u32) -> DbResult<Option<String>> {
        let row = query("SELECT `value` FROM `acc_reg_str` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .fetch_optional(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<String, _>("value")))
    }

    /// Deletes a string account register.
    pub async fn delete_acc_reg_str(&self, account_id: u32, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `acc_reg_str` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all string registers for an account.
    pub async fn get_all_acc_reg_str_by_account(&self, account_id: u32) -> DbResult<Vec<AccRegStr>> {
        let regs = query_as::<_, AccRegStr>(
            "SELECT `account_id`, `key`, `index`, `value` FROM `acc_reg_str` WHERE `account_id` = ?",
        )
        .bind(account_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== char_reg_num ====================

    /// Inserts or updates an integer character register.
    pub async fn set_char_reg_num(&self, reg: &NewCharRegNum) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `char_reg_num` (`char_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind({
            let val_0 = i64::try_from(reg.char_id).map_err(|e| DbError::Query(format!("reg.char_id overflow: {e}")))?;
            val_0
        })
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets an integer character register value.
    pub async fn get_char_reg_num(&self, char_id: u64, key: &str, index: u32) -> DbResult<Option<i64>> {
        let row = query("SELECT `value` FROM `char_reg_num` WHERE `char_id` = ? AND `key` = ? AND `index` = ?")
            .bind({
                let val_1 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
                val_1
            })
            .bind(key)
            .bind(i64::from(index))
            .fetch_optional(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<i64, _>("value")))
    }

    /// Deletes an integer character register.
    pub async fn delete_char_reg_num(&self, char_id: u64, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `char_reg_num` WHERE `char_id` = ? AND `key` = ? AND `index` = ?")
            .bind({
                let val_2 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
                val_2
            })
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all integer registers for a character.
    pub async fn get_all_char_reg_num_by_char(&self, char_id: u64) -> DbResult<Vec<CharRegNum>> {
        let regs = query_as::<_, CharRegNum>(
            "SELECT `char_id`, `key`, `index`, `value` FROM `char_reg_num` WHERE `char_id` = ?",
        )
        .bind({
            let val_3 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
            val_3
        })
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== char_reg_str ====================

    /// Inserts or updates a string character register.
    pub async fn set_char_reg_str(&self, reg: &NewCharRegStr) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `char_reg_str` (`char_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind({
            let val_4 = i64::try_from(reg.char_id).map_err(|e| DbError::Query(format!("reg.char_id overflow: {e}")))?;
            val_4
        })
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(&reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a string character register value.
    pub async fn get_char_reg_str(&self, char_id: u64, key: &str, index: u32) -> DbResult<Option<String>> {
        let row = query("SELECT `value` FROM `char_reg_str` WHERE `char_id` = ? AND `key` = ? AND `index` = ?")
            .bind({
                let val_5 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
                val_5
            })
            .bind(key)
            .bind(i64::from(index))
            .fetch_optional(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<String, _>("value")))
    }

    /// Deletes a string character register.
    pub async fn delete_char_reg_str(&self, char_id: u64, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `char_reg_str` WHERE `char_id` = ? AND `key` = ? AND `index` = ?")
            .bind({
                let val_6 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
                val_6
            })
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all string registers for a character.
    pub async fn get_all_char_reg_str_by_char(&self, char_id: u64) -> DbResult<Vec<CharRegStr>> {
        let regs = query_as::<_, CharRegStr>(
            "SELECT `char_id`, `key`, `index`, `value` FROM `char_reg_str` WHERE `char_id` = ?",
        )
        .bind({
            let val_7 = i64::try_from(char_id).map_err(|e| DbError::Query(format!("char_id overflow: {e}")))?;
            val_7
        })
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== global_acc_reg_num ====================

    /// Inserts or updates an integer global account register.
    pub async fn set_global_acc_reg_num(&self, reg: &NewGlobalAccRegNum) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `global_acc_reg_num` (`account_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind(reg.account_id.cast_signed())
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets an integer global account register value.
    pub async fn get_global_acc_reg_num(&self, account_id: u32, key: &str, index: u32) -> DbResult<Option<i64>> {
        let row =
            query("SELECT `value` FROM `global_acc_reg_num` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
                .bind(account_id.cast_signed())
                .bind(key)
                .bind(i64::from(index))
                .fetch_optional(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<i64, _>("value")))
    }

    /// Deletes an integer global account register.
    pub async fn delete_global_acc_reg_num(&self, account_id: u32, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `global_acc_reg_num` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all integer registers for a global account.
    pub async fn get_all_global_acc_reg_num_by_account(&self, account_id: u32) -> DbResult<Vec<GlobalAccRegNum>> {
        let regs = query_as::<_, GlobalAccRegNum>(
            "SELECT `account_id`, `key`, `index`, `value` FROM `global_acc_reg_num` WHERE `account_id` = ?",
        )
        .bind(account_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== global_acc_reg_str ====================

    /// Inserts or updates a string global account register.
    pub async fn set_global_acc_reg_str(&self, reg: &NewGlobalAccRegStr) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `global_acc_reg_str` (`account_id`, `key`, `index`, `value`)
            VALUES (?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind(reg.account_id.cast_signed())
        .bind(&reg.key)
        .bind(i64::from(reg.index))
        .bind(&reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a string global account register value.
    pub async fn get_global_acc_reg_str(&self, account_id: u32, key: &str, index: u32) -> DbResult<Option<String>> {
        let row =
            query("SELECT `value` FROM `global_acc_reg_str` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
                .bind(account_id.cast_signed())
                .bind(key)
                .bind(i64::from(index))
                .fetch_optional(&self.pool.inner)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<String, _>("value")))
    }

    /// Deletes a string global account register.
    pub async fn delete_global_acc_reg_str(&self, account_id: u32, key: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `global_acc_reg_str` WHERE `account_id` = ? AND `key` = ? AND `index` = ?")
            .bind(account_id.cast_signed())
            .bind(key)
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all string registers for a global account.
    pub async fn get_all_global_acc_reg_str_by_account(&self, account_id: u32) -> DbResult<Vec<GlobalAccRegStr>> {
        let regs = query_as::<_, GlobalAccRegStr>(
            "SELECT `account_id`, `key`, `index`, `value` FROM `global_acc_reg_str` WHERE `account_id` = ?",
        )
        .bind(account_id.cast_signed())
        .fetch_all(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }

    // ==================== mapreg ====================

    /// Inserts or updates a map register.
    pub async fn set_map_var(&self, reg: &NewMapReg) -> DbResult<bool> {
        let result = query(
            r#"
            INSERT INTO `mapreg` (`varname`, `index`, `value`)
            VALUES (?, ?, ?)
            ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)
            "#,
        )
        .bind(&reg.varname)
        .bind(i64::from(reg.index))
        .bind(&reg.value)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets a map register value.
    pub async fn get_map_var(&self, varname: &str, index: u32) -> DbResult<Option<String>> {
        let row = query("SELECT `value` FROM `mapreg` WHERE `varname` = ? AND `index` = ?")
            .bind(varname.as_bytes())
            .bind(i64::from(index))
            .fetch_optional(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(row.map(|r| r.get::<String, _>("value")))
    }

    /// Deletes a map register.
    pub async fn delete_map_var(&self, varname: &str, index: u32) -> DbResult<bool> {
        let result = query("DELETE FROM `mapreg` WHERE `varname` = ? AND `index` = ?")
            .bind(varname.as_bytes())
            .bind(i64::from(index))
            .execute(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets all map registers.
    pub async fn get_all_map_vars(&self) -> DbResult<Vec<MapReg>> {
        let regs = query_as::<_, MapReg>("SELECT `varname`, `index`, `value` FROM `mapreg`")
            .fetch_all(&self.pool.inner)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(regs)
    }
}
