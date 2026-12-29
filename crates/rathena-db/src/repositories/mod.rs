//! SQLx-based repositories for persistent game data.
//! All queries use parametrized statements, auto-reconnect, and deadlock retry via ResilientPool.

/// Re-export all repository types
pub use self::account::{Account, AccountRepository, NewAccount};
pub use self::buyingstore::{BuyingStore, BuyingStoreItem, BuyingStoreRepository, NewBuyingStore, NewBuyingStoreItem};
pub use self::cart::{CartItem, CartRepository, NewCartItem};
pub use self::character::{Character, CharacterRepository, CharacterStats, NewCharacter};
pub use self::guild::{Guild, GuildMember, GuildRepository, GuildSkill, NewGuild};
pub use self::hotkey::{Hotkey, HotkeyRepository, NewHotkey};
pub use self::inventory::{InventoryItem, InventoryRepository, NewInventoryItem};
pub use self::log::{
    AtCommandLog, CharLog, LogRepository, MvpLog, NewAtCommandLog, NewCharLog, NewMvpLog, NewPickLog, NewZenyLog,
    PickLog, ZenyLog,
};
pub use self::memo::{Memo, MemoRepository, NewMemo};
pub use self::mob::{MobCombatStats, MobRepository, MobSkill};
pub use self::party::{NewParty, Party, PartyRepository};
pub use self::regs::{
    AccRegNum, AccRegStr, CharRegNum, CharRegStr, GlobalAccRegNum, GlobalAccRegStr, MapReg, NewAccRegNum, NewAccRegStr,
    NewCharRegNum, NewCharRegStr, NewGlobalAccRegNum, NewGlobalAccRegStr, NewMapReg, RegsRepository,
};
pub use self::rodex::{Mail, MailRepository, NewMail, NewMailAttachment};
pub use self::sc_data::{NewStatusChange, ScDataRepository, StatusChange};
pub use self::skill::{NewSkill, Skill, SkillRepository};
pub use self::storage::{GuildStorageItem, NewGuildStorageItem, NewStorageItem, StorageItem, StorageRepository};
pub use self::vending::{NewVending, NewVendingItem, Vending, VendingItem, VendingRepository};
pub use self::web::{CharConfig, GuildEmblem, MerchantConfig, UserConfig, WebRepository};

mod account;
mod buyingstore;
mod cart;
mod character;
mod guild;
mod hotkey;
mod inventory;
mod log;
mod memo;
mod mob;
mod party;
mod regs;
mod rodex;
mod sc_data;
mod skill;
mod storage;
mod vending;
mod web;

/// Trait for repositories that need a pool
pub trait Repository {
    type Pool: Clone;
    fn new(pool: Self::Pool) -> Self;
}

/// Macro to implement Repository trait for a type with a pool
#[macro_export]
macro_rules! impl_repository {
    ($name:ident, $pool_type:ty) => {
        impl $crate::repositories::Repository for $name {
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
