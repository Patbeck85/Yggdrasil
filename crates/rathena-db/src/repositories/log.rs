//! Log repositories for rAthena logging tables.
//! Backed by the real rAthena schema: `picklog`, `zenylog`, `mvplog`, `charlog`, `atcommandlog`, `branchlog`, `cashlog`, `chatlog`, `feedinglog`, `loginlog`, `npclog` tables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::query;

/// Pick log entry matching the `picklog` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PickLog {
    pub id: u32,
    pub time: NaiveDateTime,
    pub char_id: u32,
    pub type_: String, // enum: M,P,L,T,V,S,N,C,A,R,G,E,B,O,I,X,D,U,$,F,Y,Z,Q,H,J,W,0,1,2,3
    pub nameid: u32,
    pub amount: i32,
    pub refine: u8,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub map: String,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// New pick log for insertion.
#[derive(Debug, Clone)]
pub struct NewPickLog {
    pub char_id: u32,
    pub type_: char,
    pub nameid: u32,
    pub amount: i32,
    pub refine: u8,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub map: String,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// Zeny log entry matching the `zenylog` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ZenyLog {
    pub id: u32,
    pub time: NaiveDateTime,
    pub char_id: u32,
    pub src_id: u32,
    pub type_: String, // enum: T,V,P,M,S,N,D,C,A,E,I,B,K,J,X,0,2
    pub amount: i32,
    pub map: String,
}

/// New zeny log for insertion.
#[derive(Debug, Clone)]
pub struct NewZenyLog {
    pub char_id: u32,
    pub src_id: u32,
    pub type_: char,
    pub amount: i32,
    pub map: String,
}

/// MVP log entry matching the `mvplog` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MvpLog {
    pub mvp_id: u32,
    pub mvp_date: NaiveDateTime,
    pub kill_char_id: u32,
    pub monster_id: i16,
    pub prize: u32,
    pub mvpexp: u64,
    pub map: String,
}

/// New MVP log for insertion.
#[derive(Debug, Clone)]
pub struct NewMvpLog {
    pub kill_char_id: u32,
    pub monster_id: i16,
    pub prize: u32,
    pub mvpexp: u64,
    pub map: String,
}

/// Character log entry matching the `charlog` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CharLog {
    pub id: u64,
    pub time: NaiveDateTime,
    pub char_msg: String,
    pub account_id: u32,
    pub char_num: i8,
    pub name: String,
    pub str: u32,
    pub agi: u32,
    pub vit: u32,
    pub int: u32,
    pub dex: u32,
    pub luk: u32,
    pub hair: i8,
    pub hair_color: u32,
}

/// New character log for insertion.
#[derive(Debug, Clone)]
pub struct NewCharLog {
    pub char_msg: String,
    pub account_id: u32,
    pub char_num: i8,
    pub name: String,
    pub str: u32,
    pub agi: u32,
    pub vit: u32,
    pub int: u32,
    pub dex: u32,
    pub luk: u32,
    pub hair: u8,
    pub hair_color: u32,
}

/// AtCommand log entry matching the `atcommandlog` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AtCommandLog {
    pub atcommand_id: u32,
    pub atcommand_date: NaiveDateTime,
    pub account_id: u32,
    pub char_id: u32,
    pub char_name: String,
    pub map: String,
    pub command: String,
}

/// New atcommand log for insertion.
#[derive(Debug, Clone)]
pub struct NewAtCommandLog {
    pub account_id: u32,
    pub char_id: u32,
    pub char_name: String,
    pub map: String,
    pub command: String,
}

/// Log repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct LogRepository {
    pool: ResilientPool,
}

impl LogRepository {
    /// Creates a new `LogRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    // ==================== picklog ====================

    /// Inserts a pick log entry.
    pub async fn insert_picklog(&self, log: &NewPickLog) -> DbResult<u32> {
        let type_str = log.type_.to_string();

        let result = query(
            r#"
            INSERT INTO `picklog` (
                `time`, `char_id`, `type`, `nameid`, `amount`, `refine`,
                `card0`, `card1`, `card2`, `card3`,
                `option_id0`, `option_val0`, `option_parm0`,
                `option_id1`, `option_val1`, `option_parm1`,
                `option_id2`, `option_val2`, `option_parm2`,
                `option_id3`, `option_val3`, `option_parm3`,
                `option_id4`, `option_val4`, `option_parm4`,
                `unique_id`, `map`, `bound`, `enchantgrade`
            ) VALUES (
                NOW(), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?
            )
            "#,
        )
        .bind(log.char_id.cast_signed())
        .bind(&type_str)
        .bind(log.nameid.cast_signed())
        .bind(log.amount)
        .bind(i64::from(log.refine))
        .bind(log.card0.cast_signed())
        .bind(log.card1.cast_signed())
        .bind(log.card2.cast_signed())
        .bind(log.card3.cast_signed())
        .bind(log.option_id0)
        .bind(log.option_val0)
        .bind(log.option_parm0)
        .bind(log.option_id1)
        .bind(log.option_val1)
        .bind(log.option_parm1)
        .bind(log.option_id2)
        .bind(log.option_val2)
        .bind(log.option_parm2)
        .bind(log.option_id3)
        .bind(log.option_val3)
        .bind(log.option_parm3)
        .bind(log.option_id4)
        .bind(log.option_val4)
        .bind(log.option_parm4)
        .bind(log.unique_id.cast_signed())
        .bind(&log.map)
        .bind(i64::from(log.bound))
        .bind(i64::from(log.enchantgrade))
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id() as u32)
    }

    // ==================== zenylog ====================

    /// Inserts a zeny log entry.
    pub async fn insert_zenylog(&self, log: &NewZenyLog) -> DbResult<u32> {
        let type_str = log.type_.to_string();

        let result = query(
            "INSERT INTO `zenylog` (`time`, `char_id`, `src_id`, `type`, `amount`, `map`) VALUES (NOW(), ?, ?, ?, ?, ?)",
        )
        .bind(log.char_id.cast_signed())
        .bind(log.src_id.cast_signed())
        .bind(&type_str)
        .bind(log.amount)
        .bind(&log.map)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id() as u32)
    }

    // ==================== mvplog ====================

    /// Inserts an MVP log entry.
    pub async fn insert_mvplog(&self, log: &NewMvpLog) -> DbResult<u32> {
        let result = query(
            "INSERT INTO `mvplog` (`mvp_date`, `kill_char_id`, `monster_id`, `prize`, `mvpexp`, `map`) VALUES (NOW(), ?, ?, ?, ?, ?)",
        )
        .bind(log.kill_char_id.cast_signed())
        .bind(log.monster_id)
        .bind(log.prize)
        .bind(log.mvpexp.cast_signed())
        .bind(&log.map)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id() as u32)
    }

    // ==================== charlog ====================

    /// Inserts a character log entry (create/delete).
    pub async fn insert_charlog(&self, log: &NewCharLog) -> DbResult<u64> {
        let result = query(
            r#"
            INSERT INTO `charlog` (`time`, `char_msg`, `account_id`, `char_num`, `name`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `hair`, `hair_color`)
            VALUES (NOW(), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&log.char_msg)
        .bind(log.account_id.cast_signed())
        .bind(log.char_num)
        .bind(&log.name)
        .bind(log.str.cast_signed())
        .bind(log.agi.cast_signed())
        .bind(log.vit.cast_signed())
        .bind(log.int.cast_signed())
        .bind(log.dex.cast_signed())
        .bind(log.luk.cast_signed())
        .bind(log.hair)
        .bind(log.hair_color.cast_signed())
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id())
    }

    // ==================== atcommandlog ====================

    /// Inserts an atcommand log entry.
    pub async fn insert_atcommandlog(&self, log: &NewAtCommandLog) -> DbResult<u32> {
        let result = query(
            "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
        )
        .bind(log.account_id.cast_signed())
        .bind(log.char_id.cast_signed())
        .bind(&log.char_name)
        .bind(&log.map)
        .bind(&log.command)
        .execute(&self.pool.inner)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(result.last_insert_id() as u32)
    }
}
