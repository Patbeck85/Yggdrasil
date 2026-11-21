//! SQLx-based repositories for persistent game data.
//! All queries use parametrized statements, auto-reconnect, and deadlock retry via ResilientPool.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use sqlx::FromRow;
use sqlx::MySql;
use std::time::Duration;

/// Re-export all repository types
pub use self::account::{Account, AccountRepository};
pub use self::character::{Character, CharacterRepository};
pub use self::guild::{Guild, GuildMember, GuildRepository, GuildSkill};
pub use self::hotkey::{Hotkey, HotkeyRepository};
pub use self::inventory::{InventoryItem, InventoryRepository};
pub use self::party::{Party, PartyMember, PartyRepository};
pub use self::regs::{GlobalRegStr, GlobalRegValue, RegsRepository};
pub use self::rodex::{Mail, MailRepository};
pub use self::sc_data::{ScDataRepository, StatusChange};
pub use self::storage::{StorageItem, StorageRepository};
pub use self::web::{
    WebAnnouncement, WebApiKey, WebAuditLog, WebBanLog, WebDashboardWidget, WebItemDb, WebMobDb, WebNotification,
    WebRepository, WebServerConfig, WebSession, WebSkillDb, WebToolAccess, WebUser,
};

mod account;
mod character;
mod guild;
mod hotkey;
mod inventory;
mod party;
mod regs;
mod rodex;
mod sc_data;
mod storage;
// mod web; // TODO: fix compilation errors

/// Trait for repositories that need a pool
pub trait Repository {
    type Pool: Clone;
    fn new(pool: Self::Pool) -> Self;
}

/// Macro to implement Repository trait for a type with a pool
#[macro_export]
macro_rules! impl_repository {
    ($name:ident, $pool_type:ty) => {
        impl crate::repositories::Repository for $name {
            type Pool = $pool_type;
            fn new(pool: Self::Pool) -> Self {
                Self { pool }
            }
        }
    };
}

/// Common pagination parameters
#[derive(Debug, Clone, Copy, Default)]
pub struct Pagination {
    pub limit: u32,
    pub offset: u32,
}

impl Pagination {
    pub fn new(limit: u32, offset: u32) -> Self {
        Self { limit, offset }
    }

    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = limit;
        self
    }

    pub fn offset(mut self, offset: u32) -> Self {
        self.offset = offset;
        self
    }

    pub fn to_limit_offset(&self) -> (u32, u32) {
        (self.limit, self.offset)
    }
}

impl From<Pagination> for (u32, u32) {
    fn from(p: Pagination) -> Self {
        p.to_limit_offset()
    }
}
