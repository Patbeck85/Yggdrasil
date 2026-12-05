//! rAthena Map Server — Library crate.
//! WorldDirectory, Map-Actor, SlotMap & Spatial Grid (WP-7.1).
//! Zero unsafe_code, strict clippy.

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_arguments,
    rust_2018_idioms
)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::expect_fun_call)
)]
pub mod anticheat;
pub mod battle_formula;
pub mod channels;
pub mod delayed_damage_queue;
pub mod elemental_ai;
pub mod homunculus_ai;
pub mod instances;
pub mod item_bonus_engine;
pub mod item_ops;
pub mod line_of_sight;
pub mod map_actor;
pub mod mapflags;
pub mod mapreg;
pub mod marketplace;
pub mod mercenary_ai;
pub mod mob_ai;
pub mod mob_spawn_loader;
pub mod navigation;
pub mod npc_handler;
pub mod npc_loader;
pub mod packet_encoding;
pub mod packet_handler;
pub mod pathfinding;
pub mod pet_ai;
pub mod player_entity;
pub mod player_manager;
pub mod quest_system;
pub mod regs;
pub mod sc_data;
pub mod script_host_impl;
pub mod server;
pub mod skill_factory;
pub mod skills;
pub mod slot_map;
pub mod social_systems;
pub mod spatial_grid;
pub mod status_change_engine;
pub mod system_events;
pub mod test_helpers;
pub mod unit_controller;
pub mod world_directory;
pub mod zones;

// Re-export key types for convenience
pub use battle_formula::{BattleConfig, BattleFormula, DamageResult, DamageType};
pub use channels::{Channel, ChannelConfig, ChannelManager, ChannelType};
pub use delayed_damage_queue::{DelayedDamage, DelayedDamageQueue};
pub use elemental_ai::{
    ElementalController, ElementalData, ElementalId, ElementalMode, ElementalSkillMode, MAX_ELE_DISTANCE,
    MIN_ELE_DISTANCE, MIN_ELE_THINK_TIME,
};
pub use homunculus_ai::{HomGrade, HomState, HomType, HomunculusController, HomunculusData};
pub use instances::{InstanceConfig, InstanceManager, InstanceStatus, InstanceType, MapInstance};
pub use item_bonus_engine::{
    check_item_combo, AggregateBonuses, ItemBonus, ItemBonus2, ItemBonus3, ItemBonus4, ItemBonusEngine, ItemBonusSet,
    ItemCombo,
};
pub use item_ops::{
    EnchantGradeCalculator, EnchantGradeChance, EnchantGradeEntry, EnchantGradeGroup, EnchantGradeLevel,
    EnchantGradeOption, EnchantGradeResult, ItemOpsController, LaphineRequirement, LaphineSynthesisCalculator,
    LaphineSynthesisEntry, LaphineSynthesisResult, LaphineUpgradeCalculator, LaphineUpgradeEntry, LaphineUpgradeResult,
    RefineCalculator, RefineChance, RefineGroup, RefineLevel, RefineLevelEntry, RefineResult, ReformBaseItem,
    ReformCalculator, ReformEntry, ReformMaterial, ReformResult,
};
pub use line_of_sight::{can_see, has_line_of_sight, LineOfSightResult};
pub use map_actor::{ActorType, MapActor, MovementState};
pub use mapflags::MapFlags;
pub use mapreg::{MapVarEntry, MapVarRegistry, MapVarValue, VarScope};
pub use marketplace::{
    AutotradeEntry, Autotrader, BarterResult, BuyingStore, BuyingStoreController, BuyingStoreItem, BuyingStoreResult,
    CashItem, CashItemTab, CashShopBuyResult, CashShopController, CashShopEntry, CashShopResult, CashShopTab,
    MarketplaceController, StylistCosts, StylistDatabase, StylistLook, StylistOption, StylistResult, TradeController,
    TradeResponse, TradeResult, TradeSession, VendingController, VendingItem, VendingResult, VendingShop,
    MAX_BUYINGSTORE_SLOTS, TRADE_DISTANCE,
};
pub use mercenary_ai::{MercGuildType, MercenaryController, MercenaryData, MAX_MER_DISTANCE};
pub use mob_ai::{
    DamageLogEntry, DamageLogFlag, FloorItemDrop, LootOwnership, MobAiController, MobBossType, MobClass, MobData,
    MobDropEntry, MobSize, MobSkillCheckResult, MobSkillCondition, MobSkillState, MvpDropEntry,
};
pub use mob_spawn_loader::{MobSpawnLoader, MobSpawnLoaderConfig};
pub use navigation::{NavMode, NavState, NavigationService};
pub use npc_loader::{MapflagEntry, MonsterEntry, NpcEntry, NpcLoader, WarpEntry};
pub use pathfinding::{PathResult, Pathfinder};
pub use pet_ai::{PetCatchFlag, PetController, PetData, PetHungerState, PetIntimacyLevel, PetItemType};
pub use player_entity::{AbilityPoints, PlayerEntity, PlayerState, TraitStats, VipStatus};
pub use player_manager::{PlayerManager, PlayerSession};
pub use quest_system::{
    AchievementController, AchievementData, AchievementGroup, AchievementLevel, AchievementResult, AchievementReward,
    AchievementTarget, AtCommandBinding, AtCommandController, AtCommandResponse, AtCommandResult, AtCommandType,
    AttendanceController, AttendanceEntry, AttendanceResult, AttendanceReward, QuestController, QuestData,
    QuestDropItem, QuestObjective, QuestResponse, QuestResult, QuestSystemController, ReputationController,
    ReputationEntry, ReputationGroupEntry, ReputationResult, RodexController, RodexResponse, RodexResult,
};
pub use rathena_common::battle_conf::BattleRates;
pub use rathena_db::MobDb;
pub use regs::{RegEntry, RegScope, RegValue, RegsManager};
pub use sc_data::{ScData, ScDataManager, ScEntry, ScType};
pub use script_host_impl::{MapScriptHost, NpcDialogBuffer, NpcDialogBufferRegistry};
pub use skill_factory::{
    SkillCastType, SkillCondition, SkillDbEntry, SkillFactory, SkillInf, SkillInf2, SkillNk, SkillRequire,
    SkillRequireFlag, SkillRequireState, SkillUnit, SkillUnitFlag, SkillUnitGroup, Timerskill, MAX_SKILL_LEVEL,
    MAX_SKILL_TIMERSKILLS, MOB_SKILL_INTERVAL_MS, SECURITY_CASTTIME_MS,
};
pub use slot_map::{EntitySlot, EntitySlotMap, MapActorEntry as SlotMapEntry};
pub use social_systems::{
    BattlegroundController, BattlegroundMap, BattlegroundMemberData, BattlegroundQueue, BattlegroundTeam,
    BattlegroundType, BgApplyAck, BgQueueState, BgResult, ClanController, ClanData, ClanResponse, ClanResult,
    DuelController, DuelData, DuelResponse, DuelResult, GuildController, GuildData, GuildMember, GuildPosition,
    GuildResponse, GuildResult, PartyController, PartyData, PartyMemberData, PartyResponse, PartyResult,
    SocialSystemsController, MAX_BG_MEMBERS, MAX_GUARDIANS, MAX_PARTY, MAX_PARTY_BOOKING_JOBS,
    MAX_PARTY_BOOKING_RESULTS,
};
pub use spatial_grid::{SpatialGrid, DEFAULT_CELL_SIZE};
pub use status_change_engine::{
    build_zc_msg_state_change_body, ActiveSc, BonusEffect, DamageModResult, ScCategory, ScCombatFlags,
    StatusChangeEngine,
};
pub use world_directory::{MapConfig, WorldDirectory, WorldMap};
pub use zones::{Zone, ZoneManager, ZoneType};

// Re-export packet handlers for E2E tests
pub use server::{
    handle_cz_ack_exchange_item,
    handle_cz_add_exchange_item,
    // Barter
    handle_cz_barter,
    handle_cz_cancel_exchange_item,
    handle_cz_conclude_exchange_item,
    handle_cz_exec_exchange_item,
    handle_cz_homunculus_food,
    handle_cz_homunculus_menu,
    handle_cz_mercenary_create,
    handle_cz_mercenary_delete,
    handle_cz_open_all_rodex,
    handle_cz_pc_purchase_itemlist_frommc,
    handle_cz_pet_egg_select,
    handle_cz_pet_food,
    // Pet / Mercenary / Homunculus
    handle_cz_pet_menu,
    handle_cz_pet_return_egg,
    handle_cz_req_delete_rodex,
    handle_cz_req_exchange_item,
    handle_cz_req_item_from_rodex,
    handle_cz_req_open_buying_store,
    handle_cz_req_open_store2,
    handle_cz_req_random_enchant,
    handle_cz_req_read_rodex,
    // Refine / Enchant
    handle_cz_req_refine,
    handle_cz_req_refine_try,
    handle_cz_req_send_rodex2,
    handle_cz_req_trade_buying_store,
    handle_cz_req_zeny_from_rodex,
    // CashShop
    handle_cz_se_pc_buy_cashitem_list,
    handle_cz_se_pc_close_cashshop,
    handle_cz_search_store_click,
    // SearchStore
    handle_cz_search_store_info,
    handle_cz_search_store_info_next,
};
