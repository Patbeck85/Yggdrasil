//! PlayerEntity module — core player data for the map server.
//! Manages pc data, AP (ability points), trait stats, and VIP status.

use bitflags::bitflags;
use rathena_common::{CharId, EntityId, Hp, MapId, Sp, Weight, Zeny};
use serde::{Deserialize, Serialize};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct PlayerState: u16 {
        /// Player is alive
        const ALIVE = 1 << 0;
        /// Player is dead
        const DEAD = 1 << 1;
        /// Player is sitting
        const SITTING = 1 << 2;
        /// Player is resting (HP/SP regen bonus)
        const RESTING = 1 << 3;
        /// Player is under a trade block
        const TRADE_BLOCKED = 1 << 4;
        /// Player is in a party
        const IN_PARTY = 1 << 5;
        /// Player is in a guild
        const IN_GUILD = 1 << 6;
        /// Player is GM
        const IS_GM = 1 << 7;
        /// Player is invisible to others
        const INVISIBLE = 1 << 8;
        /// Player is chatting blocked
        const CHAT_BLOCKED = 1 << 9;
        /// Player is in a battle ground
        const IN_BATTLEGROUND = 1 << 10;
        /// Player is in WoE
        const IN_WOE = 1 << 11;
        /// Player is mounted
        const MOUNTED = 1 << 12;
        /// Player is riding a dragon
        const RIDING_DRAGON = 1 << 13;
        /// Player is wearing a costume
        const WEARING_COSTUME = 1 << 14;
        /// Player has a pet active
        const HAS_PET = 1 << 15;
    }
}

impl Default for PlayerState {
    fn default() -> Self {
        Self::ALIVE
    }
}

/// Player VIP status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VipStatus {
    #[default]
    None,
    Basic,
    Premium,
    Platinum,
}

/// Trait stat bonuses
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TraitStats {
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    /// SPL — Magie-Potenz, skaliert S.MATK bei 4th-Job-Magieskills.
    pub spl: u16,
    /// POW — Körperkraft, skaliert P.ATK bei 4th-Job-Waffenskills.
    pub pow: u16,
    /// CON — Konstitution, erhöht physische/magische Resistenz.
    pub con: u16,
    /// CRT — Kritische Trefferwahrscheinlichkeit.
    pub crt: u16,
    /// STA — Ausdauer, erhöht physische Resistenz.
    pub sta: u16,
    /// WIS — Weisheit, erhöht magische Resistenz (MRES).
    pub wis: u16,
}

impl TraitStats {
    /// Total of all trait stats
    pub fn total(&self) -> u32 {
        (<i16 as std::convert::Into<i32>>::into(self.str.cast_signed()).cast_unsigned())
            .saturating_add(self.agi.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.vit.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.int.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.dex.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.luk.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.spl.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.pow.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.con.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.crt.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.sta.cast_signed().try_into().unwrap_or(0))
            .saturating_add(self.wis.cast_signed().try_into().unwrap_or(0))
    }
}

/// Player ability points (AP) - used for trait stat allocation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AbilityPoints {
    pub available: u32,
    pub spent: u32,
    pub total_earned: u32,
}

/// Core player entity data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerEntity {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub account_id: u32,
    pub name: String,
    pub map_id: MapId,
    pub state: PlayerState,
    pub vip: VipStatus,
    pub base_level: u16,
    pub job_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub zeny: Zeny,
    pub weight: Weight,
    pub max_weight: Weight,
    pub hp: Hp,
    pub max_hp: Hp,
    pub sp: Sp,
    pub max_sp: Sp,
    pub ability_points: AbilityPoints,
    pub trait_stats: TraitStats,
    pub attribute_points: u16,
    pub skill_points: u16,
    pub status_points: u16,
    pub karameta: u32,    // PK/kill count
    pub last_update: u64, // Unix epoch seconds
}

impl PlayerEntity {
    /// Create a new player entity
    pub fn new(entity_id: EntityId, char_id: CharId, account_id: u32, name: String, map_id: MapId) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        Self {
            entity_id,
            char_id,
            account_id,
            name,
            map_id,
            state: PlayerState::default(),
            vip: VipStatus::default(),
            base_level: 1,
            job_level: 1,
            base_exp: 0,
            job_exp: 0,
            zeny: Zeny(0),
            weight: Weight(0),
            max_weight: Weight(100),
            hp: Hp(100),
            max_hp: Hp(100),
            sp: Sp(50),
            max_sp: Sp(50),
            ability_points: AbilityPoints::default(),
            trait_stats: TraitStats::default(),
            attribute_points: 0,
            skill_points: 0,
            status_points: 0,
            karameta: 0,
            last_update: now,
        }
    }

    /// Check if player is alive
    pub fn is_alive(&self) -> bool {
        self.state.contains(PlayerState::ALIVE)
    }

    /// Check if player is dead
    pub fn is_dead(&self) -> bool {
        self.state.contains(PlayerState::DEAD)
    }

    /// Check if player is GM
    pub fn is_gm(&self) -> bool {
        self.state.contains(PlayerState::IS_GM)
    }

    /// Check if player has VIP
    pub fn has_vip(&self) -> bool {
        self.vip != VipStatus::None
    }

    /// Check if player is overweight
    pub fn is_overweight(&self) -> bool {
        self.weight.0 > self.max_weight.0
    }

    /// Get HP percentage
    pub fn hp_percent(&self) -> u8 {
        if self.max_hp.0 == 0 {
            0
        } else {
            let hp = self.hp.0;
            let max_hp = self.max_hp.0;
            let multiplied = hp.saturating_mul(100);
            let divided = multiplied.checked_div(max_hp).unwrap_or(0);
            u8::try_from(divided).unwrap_or(0)
        }
    }

    /// Get SP percentage
    pub fn sp_percent(&self) -> u8 {
        if self.max_sp.0 == 0 {
            0
        } else {
            let sp = self.sp.0;
            let max_sp = self.max_sp.0;
            let multiplied = sp.saturating_mul(100);
            let divided = multiplied.checked_div(max_sp).unwrap_or(0);
            u8::try_from(divided).unwrap_or(0)
        }
    }

    /// Set HP with clamping
    pub fn set_hp(&mut self, hp: u64) {
        self.hp = Hp(hp.min(self.max_hp.0));
        self.state.set(PlayerState::DEAD, hp == 0);
        self.state.set(PlayerState::ALIVE, hp > 0);
    }

    /// Set SP with clamping
    pub fn set_sp(&mut self, sp: u64) {
        self.sp = Sp(sp.min(self.max_sp.0));
    }

    /// Modify zeny with saturating arithmetic
    pub fn modify_zeny(&mut self, delta: i64) -> bool {
        if delta >= 0 {
            self.zeny = Zeny(self.zeny.0.saturating_add(delta.cast_unsigned()));
            true
        } else {
            let abs = delta.unsigned_abs();
            if self.zeny.0 >= abs {
                self.zeny = Zeny(self.zeny.0.saturating_sub(abs));
                true
            } else {
                false
            }
        }
    }

    /// Update last_update timestamp
    pub fn touch(&mut self) {
        self.last_update = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
    }

    /// Get display name
    pub fn display_name(&self) -> &str {
        &self.name
    }
}

impl Default for PlayerEntity {
    fn default() -> Self {
        Self {
            entity_id: EntityId(0),
            char_id: CharId(0),
            account_id: 0,
            name: String::new(),
            map_id: MapId(0),
            state: PlayerState::default(),
            vip: VipStatus::default(),
            base_level: 1,
            job_level: 1,
            base_exp: 0,
            job_exp: 0,
            zeny: Zeny(0),
            weight: Weight(0),
            max_weight: Weight(100),
            hp: Hp(100),
            max_hp: Hp(100),
            sp: Sp(50),
            max_sp: Sp(50),
            ability_points: AbilityPoints::default(),
            trait_stats: TraitStats::default(),
            attribute_points: 0,
            skill_points: 0,
            status_points: 0,
            karameta: 0,
            last_update: 0,
        }
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;

    #[test]
    fn test_player_entity_new() {
        let player = PlayerEntity::new(EntityId(1), CharId(42), 100, "TestHero".to_string(), MapId(5));
        assert_eq!(player.entity_id, EntityId(1));
        assert_eq!(player.char_id, CharId(42));
        assert_eq!(player.account_id, 100);
        assert_eq!(player.name, "TestHero");
        assert_eq!(player.map_id, MapId(5));
        assert!(player.is_alive());
        assert!(!player.is_dead());
        assert!(!player.is_gm());
        assert!(!player.has_vip());
    }

    #[test]
    fn test_player_entity_default() {
        let player = PlayerEntity::default();
        assert_eq!(player.entity_id, EntityId(0));
        assert_eq!(player.name, "");
        assert_eq!(player.base_level, 1);
        assert_eq!(player.job_level, 1);
        assert_eq!(player.zeny.0, 0);
        assert_eq!(player.hp_percent(), 100);
        assert_eq!(player.sp_percent(), 100);
    }

    #[test]
    fn test_player_state_flags() {
        let mut state = PlayerState::ALIVE;
        assert!(state.contains(PlayerState::ALIVE));
        assert!(!state.contains(PlayerState::DEAD));

        state.insert(PlayerState::DEAD);
        assert!(state.contains(PlayerState::DEAD));
        assert!(state.contains(PlayerState::ALIVE));

        state.remove(PlayerState::DEAD);
        assert!(!state.contains(PlayerState::DEAD));
        assert!(state.contains(PlayerState::ALIVE));
    }

    #[test]
    fn test_player_vip_status() {
        assert_eq!(VipStatus::default(), VipStatus::None);
        let player = PlayerEntity::new(EntityId(1), CharId(1), 1, "Test".to_string(), MapId(1));
        assert!(!player.has_vip());
    }

    #[test]
    fn test_modify_zeny() {
        let mut player = PlayerEntity::new(EntityId(1), CharId(1), 1, "Test".to_string(), MapId(1));
        player.zeny = Zeny(1000);

        assert!(player.modify_zeny(500));
        assert_eq!(player.zeny.0, 1500);

        assert!(player.modify_zeny(-200));
        assert_eq!(player.zeny.0, 1300);

        // Cannot go negative
        assert!(!player.modify_zeny(-2000));
        assert_eq!(player.zeny.0, 1300);
    }

    #[test]
    fn test_set_hp() {
        let mut player = PlayerEntity::new(EntityId(1), CharId(1), 1, "Test".to_string(), MapId(1));
        player.max_hp = Hp(1000);
        player.hp = Hp(500);

        player.set_hp(0);
        assert!(player.is_dead());
        assert!(!player.is_alive());

        player.set_hp(500);
        assert!(player.is_alive());
        assert!(!player.is_dead());

        // Clamp to max
        player.set_hp(2000);
        assert_eq!(player.hp.0, 1000);
    }

    #[test]
    fn test_is_overweight() {
        let mut player = PlayerEntity::new(EntityId(1), CharId(1), 1, "Test".to_string(), MapId(1));
        player.max_weight = Weight(100);
        player.weight = Weight(50);
        assert!(!player.is_overweight());

        player.weight = Weight(150);
        assert!(player.is_overweight());
    }

    #[test]
    fn test_trait_stats_total() {
        let stats = TraitStats {
            str: 10,
            agi: 20,
            vit: 30,
            int: 40,
            dex: 50,
            luk: 60,
            ..Default::default()
        };
        assert_eq!(stats.total(), 210);
    }

    #[test]
    fn test_player_serialization() {
        let player = PlayerEntity::new(EntityId(1), CharId(42), 100, "Hero".to_string(), MapId(5));
        let json = serde_json::to_string(&player).unwrap();
        assert!(json.contains("Hero"));
        assert!(json.contains("42"));
        assert!(json.contains("100"));

        let deserialized: PlayerEntity = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.char_id, CharId(42));
        assert_eq!(deserialized.name, "Hero");
    }
}
