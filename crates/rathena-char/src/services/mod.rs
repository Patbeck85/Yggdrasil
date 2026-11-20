//! Inter-Server Services for Char Server (WP-5.2)
//!
//! Implements int_* services that handle map server requests:
//! - Kafra/Multi-Storage (with storage tabs)
//! - Guild Storage (Mutex-protected)
//! - Party, Guild, RODEX, Auction services
//! - Pet, Homunculus, Mercenary, Elemental services
//! - Quest, Achievement, Clan services
//! - #var / sc_data / hotkey persistence

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::unnecessary_cast,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::derivable_impls
)]

pub mod auction;
pub mod global_vars;
pub mod guild;
pub mod guild_storage;
pub mod mercenary_elemental;
pub mod party;
pub mod pet_homun;
pub mod quest_achievement_clan;
pub mod rodex;
pub mod storage;

pub use auction::AuctionService;
pub use global_vars::GlobalVarsService;
pub use guild::GuildService;
pub use guild_storage::GuildStorageService;
pub use mercenary_elemental::MercenaryElementalService;
pub use party::PartyService;
pub use pet_homun::PetHomunculusService;
pub use quest_achievement_clan::QuestAchievementClanService;
pub use rodex::RodexService;
pub use storage::StorageService;

/// Result type for inter-server services
pub type ServiceResult<T> = Result<T, ServiceError>;

/// Inter-server service errors
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("Character not found: gid={0}")]
    CharacterNotFound(u32),
    #[error("Account not found: {0}")]
    AccountNotFound(u32),
    #[error("Storage full")]
    StorageFull,
    #[error("Item not found in storage: slot={0}")]
    ItemNotFound(u16),
    #[error("Invalid storage tab: {0}")]
    InvalidStorageTab(u8),
    #[error("Guild not found: gid={0}")]
    GuildNotFound(u32),
    #[error("Party not found: pid={0}")]
    PartyNotFound(u32),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Packet error: {0}")]
    Packet(String),
    #[error("Mutex poisoned: {0}")]
    MutexPoisoned(String),
    #[error("Insufficient zeny: required={0}, available={1}")]
    InsufficientZeny(u32, u32),
    #[error("Invalid operation: {0}")]
    InvalidOperation(String),
}
