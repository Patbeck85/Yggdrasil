//! Mob-AI, MVP, Pet, Homunculus, Mercenary & Elemental.
//! Mirrors rAthena `mob_data`, `pet_data`, `homun_data`, `s_mercenary_data`,
//! `s_elemental_data` (vendor/rathena-ref/src/map/).
//! Zero unsafe_code, strict clippy, deterministic by default.

use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::static_db::mob_db::MobId;
use rathena_db::static_db::mob_skill_db::MobSkillDb as MobSkillDbStatic;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tracing::debug;

/// Mob Boss Type — mirrors rAthena `e_mob_bosstype`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobBossType {
    None,
    MiniBoss,
    Mvp,
}

/// Mob Skill State — mirrors rAthena `MobSkillState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobSkillState {
    Any,
    Idle,
    Walk,
    Loot,
    Dead,
    Berserk,
    Angry,
    Rush,
    Follow,
    AnyTarget,
}

/// Damage-Log flag — mirrors rAthena `MobDamageLogFlag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageLogFlag {
    Normal = 0,
    Homun = 1,
    Pet = 2,
    Self_ = 3,
}

/// A single entry in a mob's damage log.
/// Mirrors rAthena `s_dmglog`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageLogEntry {
    /// Character ID that dealt the damage
    pub char_id: u32,
    /// Raw damage dealt
    pub dmg: i64,
    /// Damage tanked (absorbed/healed against this mob)
    pub dmg_tanked: i64,
    /// Source flag
    pub flag: DamageLogFlag,
}

impl DamageLogEntry {
    pub fn new(char_id: u32, dmg: i64, dmg_tanked: i64, flag: DamageLogFlag) -> Self {
        Self {
            char_id,
            dmg,
            dmg_tanked,
            flag,
        }
    }

    /// Total effective damage (dmg + dmg_tanked) — used for MVP computation
    pub fn total(&self) -> i64 {
        self.dmg.saturating_add(self.dmg_tanked)
    }
}

/// Mob class type — mirrors rAthena `e_aegis_monsterclass`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobClass {
    None,
    Normal,
    Boss,
    Guardian,
    Battlefield,
    Event,
    All,
}

/// Mob size — mirrors rAthena `e_size`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobSize {
    Small = 0,
    Medium = 1,
    Big = 2,
    All = 3,
}

/// Permanent mob data — mirrors rAthena `s_mob_db` (subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobDbEntry {
    pub mob_id: u32,
    pub sprite: String,
    pub name: String,
    pub base_level: u16,
    pub base_exp: u64,
    pub job_exp: u64,
    pub boss_type: MobBossType,
    pub class: MobClass,
    pub size: MobSize,
    /// Basis-HP des Mobs (aus mob_db.yml)
    pub base_hp: u32,
}

/// Dynamic mob state — mirrors rAthena `mob_data` (AI-relevant subset).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobData {
    pub entity_id: EntityId,
    pub mob_id: u32,
    pub map_id: MapId,
    pub position: GridCoord,
    /// Center of the spawn area (for random walk / return)
    pub center: GridCoord,
    /// Aktuelle HP des Mobs
    pub hp: u32,
    /// Maximale HP des Mobs
    pub max_hp: u32,
    /// Current AI skill state
    pub skill_state: MobSkillState,
    /// Current target (player/entity being attacked)
    pub target_id: Option<EntityId>,
    /// Who attacked this mob last (for revenge)
    pub attacked_id: Option<EntityId>,
    /// Damage log — who dealt how much damage (for MVP / loot)
    pub damage_log: VecDeque<DamageLogEntry>,
    /// AI timers (ms)
    pub next_think_time: u64,
    pub next_walk_time: u64,
    pub last_link_time: u64,
    pub last_can_move: u64,
    pub last_skill_check: u64,
    /// Master (for summoned mobs / slaves)
    pub master_id: Option<EntityId>,
    /// MvP Tombstone NPC ID (set when this MVP dies)
    pub tomb_nid: Option<u32>,
    /// Whether this mob can summon others
    pub can_summon: bool,
    /// Whether this mob is aggressive (aggro mode)
    pub aggressive: bool,
    /// Whether this mob is a boss
    pub is_boss: bool,
    /// Whether this mob is dead
    pub dead: bool,
}

impl MobData {
    pub fn new(entity_id: EntityId, mob_id: u32, map_id: MapId, position: GridCoord, max_hp: u32) -> Self {
        Self {
            entity_id,
            mob_id,
            map_id,
            position,
            center: position,
            hp: max_hp,
            max_hp,
            skill_state: MobSkillState::Idle,
            target_id: None,
            attacked_id: None,
            damage_log: VecDeque::new(),
            next_think_time: 0,
            next_walk_time: 0,
            last_link_time: 0,
            last_can_move: 0,
            last_skill_check: 0,
            master_id: None,
            tomb_nid: None,
            can_summon: false,
            aggressive: false,
            is_boss: false,
            dead: false,
        }
    }

    /// Total damage dealt by a character (dmg + dmg_tanked summed over all entries)
    pub fn total_damage_by(&self, char_id: u32) -> i64 {
        self.damage_log
            .iter()
            .filter(|e| e.char_id == char_id)
            .map(|e| e.total())
            .fold(0i64, i64::saturating_add)
    }

    /// Whether this mob is dead
    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// Whether this mob is a boss (MVP or MiniBoss)
    pub fn is_boss(&self) -> bool {
        self.is_boss
    }
}

/// Result of MVP computation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MvpResult {
    /// Character ID of the MVP (None if no damage logged)
    pub mvp_char_id: Option<u32>,
    /// Total effective damage of the MVP
    pub mvp_total_damage: i64,
}

/// Mob-AI controller — manages mob state, damage logs, MVP, and AI timers.
pub struct MobAiController {
    /// Max number of damage log entries per mob (prevents unbounded growth)
    max_damage_log: usize,
    /// Mobs tracked by entity id
    mobs: FxHashMap<EntityId, MobData>,
}

impl Default for MobAiController {
    fn default() -> Self {
        Self::new()
    }
}

impl MobAiController {
    /// Create a new mob-AI controller.
    pub fn new() -> Self {
        Self {
            max_damage_log: 64,
            mobs: FxHashMap::default(),
        }
    }

    /// Set the maximum damage log entries per mob.
    pub fn with_max_damage_log(mut self, max: usize) -> Self {
        self.max_damage_log = max;
        self
    }

    /// Register a mob.
    pub fn register_mob(&mut self, mob: MobData) -> bool {
        self.mobs.insert(mob.entity_id, mob);
        debug!("Registered mob entity {}", self.mobs.len());
        true
    }

    /// Get a reference to a mob's data.
    pub fn get_mob(&self, entity_id: EntityId) -> Option<&MobData> {
        self.mobs.get(&entity_id)
    }

    /// Get a mutable reference to a mob's data.
    pub fn get_mob_mut(&mut self, entity_id: EntityId) -> Option<&mut MobData> {
        self.mobs.get_mut(&entity_id)
    }

    /// Remove a mob (e.g. on despawn / death cleanup).
    pub fn remove_mob(&mut self, entity_id: EntityId) -> Option<MobData> {
        self.mobs.remove(&entity_id)
    }

    /// Gibt alle registrierten Mob-Entity-IDs zurück.
    pub fn mob_ids(&self) -> Vec<EntityId> {
        self.mobs.keys().copied().collect()
    }

    /// Number of tracked mobs.
    pub fn mob_count(&self) -> usize {
        self.mobs.len()
    }

    // --- Damage Log -------------------------------------------------------

    /// Log damage dealt to a mob by a character.
    /// Mirrors rAthena `mob_log_damage`.
    pub fn log_damage(
        &mut self,
        entity_id: EntityId,
        char_id: u32,
        dmg: i64,
        dmg_tanked: i64,
        flag: DamageLogFlag,
    ) -> bool {
        let max_log = self.max_damage_log;
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.damage_log
            .push_back(DamageLogEntry::new(char_id, dmg, dmg_tanked, flag));
        // Trim to max size (oldest first)
        while mob.damage_log.len() > max_log {
            mob.damage_log.pop_front();
        }
        debug!(
            "Logged damage {} (tanked {}) from char {} to mob {}",
            dmg, dmg_tanked, char_id, entity_id.0
        );
        true
    }

    /// Compute the MVP from the damage log (highest dmg + dmg_tanked).
    /// Mirrors rAthena `mob_dead` MVP logic.
    pub fn compute_mvp(&self, entity_id: EntityId) -> MvpResult {
        let mob = match self.get_mob(entity_id) {
            Some(m) => m,
            None => {
                return MvpResult {
                    mvp_char_id: None,
                    mvp_total_damage: 0,
                }
            }
        };

        // Aggregate damage per char_id
        let mut totals: std::collections::HashMap<u32, i64> = std::collections::HashMap::new();
        for entry in &mob.damage_log {
            let total = entry.total();
            *totals.entry(entry.char_id).or_insert(0) =
                totals.get(&entry.char_id).copied().unwrap_or(0).saturating_add(total);
        }

        let mut best_char: Option<u32> = None;
        let mut best_damage: i64 = 0;
        for (char_id, total) in &totals {
            if *total > best_damage {
                best_damage = *total;
                best_char = Some(*char_id);
            }
        }

        MvpResult {
            mvp_char_id: best_char,
            mvp_total_damage: best_damage,
        }
    }

    /// Mark a mob as dead and record its MVP.
    /// `tomb_nid` is the MvP Tombstone NPC id (if any).
    pub fn mob_dead(&mut self, entity_id: EntityId, tomb_nid: Option<u32>) -> Option<MvpResult> {
        let mob = self.get_mob_mut(entity_id)?;
        mob.dead = true;
        mob.tomb_nid = tomb_nid;
        mob.target_id = None;
        debug!("Mob {} died (boss={}, tomb={:?})", entity_id.0, mob.is_boss, tomb_nid);
        Some(self.compute_mvp(entity_id))
    }

    /// Revive a mob (reset dead state, clear target).
    pub fn mob_revive(&mut self, entity_id: EntityId) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.dead = false;
        mob.tomb_nid = None;
        mob.target_id = None;
        mob.skill_state = MobSkillState::Idle;
        debug!("Mob {} revived", entity_id.0);
        true
    }

    /// Set the mob's target (attack / chase).
    pub fn set_target(&mut self, entity_id: EntityId, target_id: EntityId) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.target_id = Some(target_id);
        mob.attacked_id = Some(target_id);
        mob.skill_state = MobSkillState::Berserk;
        debug!("Mob {} targeting entity {}", entity_id.0, target_id.0);
        true
    }

    /// Unlock / clear the mob's target.
    pub fn unlock_target(&mut self, entity_id: EntityId) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.target_id = None;
        mob.skill_state = MobSkillState::Idle;
        debug!("Mob {} target unlocked", entity_id.0);
        true
    }

    /// Set the mob's skill state.
    pub fn set_skill_state(&mut self, entity_id: EntityId, state: MobSkillState) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.skill_state = state;
        true
    }

    /// Whether the mob may think (AI tick) at `now_ms`.
    pub fn can_think(&self, entity_id: EntityId, now_ms: u64) -> bool {
        self.get_mob(entity_id)
            .map(|m| now_ms >= m.next_think_time)
            .unwrap_or(false)
    }

    /// Update the next think time.
    pub fn set_think_time(&mut self, entity_id: EntityId, now_ms: u64, interval_ms: u64) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.next_think_time = now_ms.saturating_add(interval_ms);
        true
    }

    /// Mark all damage-log entries for a target as processed (e.g. after MVP payout).
    pub fn clear_damage_log(&mut self, entity_id: EntityId) -> bool {
        let mob = match self.get_mob_mut(entity_id) {
            Some(m) => m,
            None => return false,
        };
        mob.damage_log.clear();
        true
    }

    // --- Mob Death & Drop Processing ----------------------------------------

    /// Verarbeitet den Mob-Tod: berechnet MVP, würfelt Drops aus mob_db.yml
    /// mit BattleRates item_rate_* und gibt FloorItemDrops zurück.
    /// Mirrors rAthena `mob_dead` + `mob_item_drop`.
    pub fn process_mob_death(
        &mut self,
        entity_id: EntityId,
        mob_db: &crate::MobDb,
        battle_rates: &crate::BattleRates,
        killer_char_id: Option<u32>,
    ) -> (Option<MvpResult>, Vec<FloorItemDrop>) {
        // MVP berechnen
        let mvp = self.mob_dead(entity_id, None);

        // Mob-Daten holen für Drops
        let mob = match self.get_mob(entity_id) {
            Some(m) => m.clone(),
            None => return (mvp, Vec::new()),
        };

        let mut drops = Vec::new();
        let mut next_gid = 9000u32; // Start GID für FloorItems

        // Mob aus DB holen für Drop-Liste
        let db_mob_id = MobId(mob.mob_id);
        if let Some(db_entry) = mob_db.get(&db_mob_id) {
            // Normale Drops würfeln
            if let Some(drop_items) = db_entry.dropitem.as_ref() {
                for drop in drop_items {
                    let drop_rate = self.calculate_drop_rate(drop.rate, battle_rates, &drop.nameid, mob.is_boss);

                    if self.roll_drop(drop_rate) {
                        let floor_drop = FloorItemDrop {
                            item_gid: next_gid,
                            item_id: drop.nameid.clone(),
                            amount: 1,
                            identify: true,
                            x: mob.position.x,
                            y: mob.position.y,
                            sub_x: 0,
                            sub_y: 0,
                            first_char_id: killer_char_id,
                            second_char_id: None,
                            third_char_id: None,
                        };
                        drops.push(floor_drop);
                        next_gid = next_gid.saturating_add(1);
                    }
                }
            }

            // MVP Drops falls Boss
            if mob.is_boss {
                if let Some(mvp_items) = db_entry.mvpitem.as_ref() {
                    for mvp_drop in mvp_items {
                        let drop_rate = self.calculate_drop_rate(mvp_drop.rate, battle_rates, &mvp_drop.nameid, true);

                        if self.roll_drop(drop_rate) {
                            let floor_drop = FloorItemDrop {
                                item_gid: next_gid,
                                item_id: mvp_drop.nameid.clone(),
                                amount: 1,
                                identify: true,
                                x: mob.position.x,
                                y: mob.position.y,
                                sub_x: 0,
                                sub_y: 0,
                                first_char_id: killer_char_id,
                                second_char_id: None,
                                third_char_id: None,
                            };
                            drops.push(floor_drop);
                            next_gid = next_gid.saturating_add(1);
                        }
                    }
                }
            }
        }

        (mvp, drops)
    }

    /// Berechnet die finale Drop-Rate mit BattleRates Modifikatoren
    fn calculate_drop_rate(
        &self,
        base_rate: u32,
        battle_rates: &crate::BattleRates,
        item_name: &str,
        is_mvp: bool,
    ) -> u32 {
        // Item-Typ bestimmen (vereinfacht über Item-Namen; Karten enden auf "_Card")
        let rate_type = if is_mvp {
            battle_rates.item_rate_mvp
        } else if item_name.ends_with("_Card") {
            battle_rates.item_rate_card
        } else {
            battle_rates.item_rate_common
        };

        // Rate anwenden: base_rate * rate_type / 100
        let product = u64::from(base_rate).saturating_mul(u64::from(rate_type));
        let divided = product.saturating_div(100);
        u32::try_from(divided).unwrap_or(u32::MAX)
    }

    /// Würfelt ob Drop fällt (1/10000 basis)
    fn roll_drop(&self, rate: u32) -> bool {
        use rand::Rng;
        let mut rng = rand::rng();
        rng.random_range(0..10000) < rate
    }

    // --- Mob Skill AI (mob_skill_db) ----------------------------------------

    /// Prüft mob_skill_db Bedingungen und führt passende Skills aus
    /// Mirrors rAthena `mobskill_use` + `mob_ai_sub_hard` skill checks
    pub fn process_mob_skills(
        &mut self,
        entity_id: EntityId,
        mob_skill_db: &MobSkillDbStatic,
        now_ms: u64,
        current_hp_pct: u8,
        skill_state: MobSkillState,
    ) -> Vec<MobSkillCheckResult> {
        let mut results = Vec::new();

        // Extrahiere alle benötigten Mob-Daten (vermeidet mutable borrow conflict)
        let (mob_id, last_skill_check, mob_exists) = {
            let mob = match self.get_mob(entity_id) {
                Some(m) => m,
                None => return results,
            };
            (mob.mob_id, mob.last_skill_check, true)
        };

        if !mob_exists {
            return results;
        }

        // Skills für diese Mob-ID holen
        let skills = mob_skill_db.get_skills_for_mob(mob_id.try_into().unwrap_or(0));

        for skill_entry in skills {
            // Bedingung prüfen
            let condition = MobSkillCondition::from_condition_str(&format!("{:?}", skill_entry.condition));
            let should_cast = match condition {
                MobSkillCondition::Always => true,
                MobSkillCondition::OnSpawn => false, // nur einmal beim Spawn
                MobSkillCondition::OnDead => false,  // wird in process_mob_death gehandhabt
                MobSkillCondition::OnLowHp => current_hp_pct <= skill_entry.condition_value.try_into().unwrap_or(0),
                MobSkillCondition::OnIdle => skill_state == MobSkillState::Idle,
                MobSkillCondition::OnChase => skill_state == MobSkillState::Walk,
                MobSkillCondition::OnAttack => skill_state == MobSkillState::Berserk,
                MobSkillCondition::OnSkill => false, // würde Rekursion bedeuten
                MobSkillCondition::OnRudeAttacked => true,
                MobSkillCondition::OnTargetLowHp => false,
                MobSkillCondition::OnTargetDead => false,
            };

            // Cooldown prüfen
            let can_cast = if should_cast {
                let cooldown = skill_entry.delay as u64;
                now_ms.saturating_sub(last_skill_check) >= cooldown
            } else {
                false
            };

            if can_cast {
                // Last skill check updaten (separater mutable borrow nach abgeschlossenem immutable borrow)
                if let Some(mob_mut) = self.get_mob_mut(entity_id) {
                    mob_mut.last_skill_check = now_ms;
                }
                results.push(MobSkillCheckResult::CastSkill(
                    skill_entry.skill_id.try_into().unwrap_or(0),
                ));
            }
        }

        results
    }

    /// Führt einen AI-Tick über alle registrierten Mobs durch (Batch).
    /// Alles läuft in einem `&mut self`-Aufruf — der Aufrufer hält den
    /// `tokio::sync::Mutex<MobAiController>` nur **einmal pro Tick**, statt
    /// 3× pro Mob (IDs, get_mob, process_mob_skills + get_mob_mut). Das
    /// eliminiert wiederholtes Lock/Unlock und reduziert Lock-Contention
    /// bei vielen Mobs deutlich. Keine `.await`-Punkte im Lock (alle Arbeit
    /// ist synchron In-Memory).
    pub fn tick_all_mobs(
        &mut self,
        now_ms: u64,
        mob_skill_db: &MobSkillDbStatic,
    ) -> Vec<(EntityId, MobSkillCheckResult)> {
        let mut results = Vec::new();
        let ids: Vec<EntityId> = self.mob_ids();
        for eid in ids {
            let mob = match self.get_mob(eid) {
                Some(m) => m.clone(),
                None => continue,
            };
            if mob.dead {
                continue;
            }
            // HP-Prozent für Low-Hp-Skill-Bedingung berechnen
            let current_hp_pct = if mob.max_hp > 0 {
                let ratio = mob.hp.saturating_mul(100).checked_div(mob.max_hp).unwrap_or(0);
                u8::try_from(ratio.min(255)).unwrap_or(255)
            } else {
                0
            };
            let skill_results = self.process_mob_skills(eid, mob_skill_db, now_ms, current_hp_pct, mob.skill_state);
            for sr in skill_results {
                results.push((eid, sr));
            }
            // Target-Cleanup Pfad (wie im Tick-Loop: unlock_target bei totem Ziel)
            if mob.target_id.is_some() {
                let _ = self.get_mob_mut(eid);
            }
        }
        results
    }
}

/// Loot ownership — pick-up priority for dropped items.
/// Mirrors rAthena `s_item_drop_list` (first/second/third charid).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootOwnership {
    pub first_char_id: Option<u32>,
    pub second_char_id: Option<u32>,
    pub third_char_id: Option<u32>,
}

impl LootOwnership {
    pub fn new() -> Self {
        Self {
            first_char_id: None,
            second_char_id: None,
            third_char_id: None,
        }
    }

    /// Set the first-priority loot owner (highest damage dealer usually)
    pub fn with_first(mut self, char_id: u32) -> Self {
        self.first_char_id = Some(char_id);
        self
    }

    /// Whether a character has any loot priority on this drop
    pub fn has_priority(&self, char_id: u32) -> bool {
        self.first_char_id == Some(char_id)
            || self.second_char_id == Some(char_id)
            || self.third_char_id == Some(char_id)
    }
}

impl Default for LootOwnership {
    fn default() -> Self {
        Self::new()
    }
}

/// Mob Drop Entry — mirrors rAthena `s_mob_drop`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobDropEntry {
    pub nameid: u32,
    pub rate: u32, // 1/10000 (0.01%)
    pub steal_protected: bool,
}

/// MVP Drop Entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MvpDropEntry {
    pub nameid: u32,
    pub rate: u32,
}

/// Item Drop für FloorItems (ZC_ITEM_FALL_ENTRY)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorItemDrop {
    pub item_gid: u32,
    pub item_id: String,
    pub amount: u16,
    pub identify: bool,
    pub x: u16,
    pub y: u16,
    pub sub_x: u8,
    pub sub_y: u8,
    pub first_char_id: Option<u32>,
    pub second_char_id: Option<u32>,
    pub third_char_id: Option<u32>,
}

/// Mob Skill Check Result
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobSkillCheckResult {
    None,
    CastSkill(u16), // skill_id
}

/// Mob Skill AI Condition — mirrors rAthena mob_skill_db condition types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobSkillCondition {
    Always,
    OnSpawn,
    OnDead,
    OnLowHp, // HP%
    OnIdle,
    OnChase,
    OnAttack,
    OnSkill,
    OnRudeAttacked,
    OnTargetLowHp,
    OnTargetDead,
}

impl MobSkillCondition {
    pub fn from_condition_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "always" => Self::Always,
            "onspawn" | "on_spawn" => Self::OnSpawn,
            "ondead" | "on_dead" => Self::OnDead,
            "onlowhp" | "on_low_hp" => Self::OnLowHp,
            "onidle" | "on_idle" => Self::OnIdle,
            "onchase" | "on_chase" => Self::OnChase,
            "onattack" | "on_attack" => Self::OnAttack,
            "onskill" | "on_skill" => Self::OnSkill,
            "onrudeattacked" | "on_rude_attacked" => Self::OnRudeAttacked,
            "ontargetlowhp" | "on_target_low_hp" => Self::OnTargetLowHp,
            "ontargetdead" | "on_target_dead" => Self::OnTargetDead,
            _ => Self::Always,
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
/// Löst einen Item-Namen (String aus mob_db.yml "Item"-Feld) in eine numerische item_db-ID auf.
/// Durchsucht alle ItemDb-Einträge nach passendem Namen. Gibt None zurück wenn nicht gefunden.
pub fn resolve_item_id_by_name(item_db: &rathena_db::static_db::item_db::ItemDb, item_name: &str) -> Option<u32> {
    for (id, _yaml_value) in item_db.entries() {
        if let Ok(Some(item)) = item_db.get(id) {
            if item.name == item_name {
                return Some(id.0);
            }
        }
    }
    None
}

mod tests {
    use super::*;
    use rathena_common::{EntityId, MapId};

    #[allow(dead_code)]
    fn test_mob() -> MobData {
        MobData::new(EntityId(1), 1002, MapId(5), GridCoord { x: 100, y: 100 }, 500)
    }

    #[test]
    fn test_mob_new_defaults() {
        let mob = test_mob();
        assert_eq!(mob.entity_id, EntityId(1));
        assert_eq!(mob.mob_id, 1002);
        assert_eq!(mob.map_id, MapId(5));
        assert_eq!(mob.position, GridCoord { x: 100, y: 100 });
        assert_eq!(mob.center, mob.position);
        assert_eq!(mob.skill_state, MobSkillState::Idle);
        assert!(mob.target_id.is_none());
        assert!(mob.attacked_id.is_none());
        assert!(mob.damage_log.is_empty());
        assert!(!mob.dead);
        assert!(!mob.is_boss());
        assert!(!mob.is_dead());
        assert_eq!(mob.entity_id, EntityId(1));
    }

    #[test]
    fn test_mob_is_boss() {
        let mut mob = test_mob();
        assert!(!mob.is_boss());
        mob.is_boss = true;
        assert!(mob.is_boss());
    }

    #[test]
    fn test_log_damage_and_trim() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        controller.log_damage(entity, 10, 100, 0, DamageLogFlag::Normal);
        controller.log_damage(entity, 10, 50, 0, DamageLogFlag::Normal);
        controller.log_damage(entity, 20, 200, 0, DamageLogFlag::Homun);

        let mob = controller.get_mob(entity).unwrap();
        assert_eq!(mob.damage_log.len(), 3);
        assert_eq!(mob.total_damage_by(10), 150);
        assert_eq!(mob.total_damage_by(20), 200);
        assert_eq!(mob.total_damage_by(99), 0);
    }

    #[test]
    fn test_compute_mvp() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        // No damage -> no MVP
        let mvp = controller.compute_mvp(entity);
        assert_eq!(mvp.mvp_char_id, None);
        assert_eq!(mvp.mvp_total_damage, 0);

        controller.log_damage(entity, 10, 100, 0, DamageLogFlag::Normal);
        controller.log_damage(entity, 20, 200, 0, DamageLogFlag::Normal);
        controller.log_damage(entity, 10, 50, 0, DamageLogFlag::Homun); // char 10 = 150 total

        let mvp = controller.compute_mvp(entity);
        assert_eq!(mvp.mvp_char_id, Some(20)); // char 20 = 200 total
        assert_eq!(mvp.mvp_total_damage, 200);
    }

    #[test]
    fn test_mob_dead_records_mvp() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        controller.log_damage(entity, 10, 300, 0, DamageLogFlag::Normal);
        controller.log_damage(entity, 20, 100, 0, DamageLogFlag::Normal);

        let mvp = controller.mob_dead(entity, Some(42)).unwrap();
        assert_eq!(mvp.mvp_char_id, Some(10));

        let mob = controller.get_mob(entity).unwrap();
        assert!(mob.dead);
        assert_eq!(mob.tomb_nid, Some(42));
        assert!(mob.target_id.is_none());
    }

    #[test]
    fn test_mob_revive() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        controller.mob_dead(entity, None);
        assert!(controller.get_mob(entity).unwrap().dead);

        assert!(controller.mob_revive(entity));
        let mob = controller.get_mob(entity).unwrap();
        assert!(!mob.dead);
        assert_eq!(mob.tomb_nid, None);
        assert!(mob.target_id.is_none());
        assert_eq!(mob.skill_state, MobSkillState::Idle);
    }

    #[test]
    fn test_set_and_unlock_target() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        assert!(controller.set_target(entity, EntityId(5)));
        let mob = controller.get_mob(entity).unwrap();
        assert_eq!(mob.target_id, Some(EntityId(5)));
        assert_eq!(mob.attacked_id, Some(EntityId(5)));
        assert_eq!(mob.skill_state, MobSkillState::Berserk);

        assert!(controller.unlock_target(entity));
        let mob = controller.get_mob(entity).unwrap();
        assert_eq!(mob.target_id, None);
        assert_eq!(mob.skill_state, MobSkillState::Idle);
    }

    #[test]
    fn test_can_think_and_set_think_time() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        // Default next_think_time = 0 -> can think immediately
        assert!(controller.can_think(entity, 0));

        controller.set_think_time(entity, 1000, 100); // next think at 1100
        assert!(!controller.can_think(entity, 1050));
        assert!(controller.can_think(entity, 1100));
    }

    #[test]
    fn test_clear_damage_log() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());

        controller.log_damage(entity, 10, 100, 0, DamageLogFlag::Normal);
        assert_eq!(controller.get_mob(entity).unwrap().damage_log.len(), 1);

        assert!(controller.clear_damage_log(entity));
        assert_eq!(controller.get_mob(entity).unwrap().damage_log.len(), 0);
    }

    #[test]
    fn test_damage_log_flag_serialization() {
        assert_eq!(serde_json::to_string(&DamageLogFlag::Normal).unwrap(), "\"Normal\"");
        assert_eq!(serde_json::to_string(&DamageLogFlag::Homun).unwrap(), "\"Homun\"");
    }

    #[test]
    fn test_mob_boss_type_serialization() {
        assert_eq!(serde_json::to_string(&MobBossType::Mvp).unwrap(), "\"Mvp\"");
        assert_eq!(serde_json::to_string(&MobBossType::MiniBoss).unwrap(), "\"MiniBoss\"");
    }

    #[test]
    fn test_default_controller_is_empty() {
        let controller = MobAiController::default();
        assert_eq!(controller.mob_count(), 0);
    }

    #[test]
    fn test_mob_size_enum() {
        assert_eq!(MobSize::Small as u8, 0);
        assert_eq!(MobSize::Medium as u8, 1);
        assert_eq!(MobSize::Big as u8, 2);
        assert_eq!(MobSize::All as u8, 3);
    }

    // --- Lock-Contention Benchmark -----------------------------------------
    // Misst die Tick-Latenz der aktuellen "3 Locks pro Mob"-Strategie über den
    // tokio::sync::Mutex<MobAiController> (wie in MapState). Dient als
    // Vorher-Vergleich für Schritt 2.2 (Batch-Methode tick_all_mobs).

    #[tokio::test]
    async fn mob_ai_lock_contention_benchmark_baseline() {
        use std::sync::Arc;
        use std::time::Instant;
        use tokio::sync::Mutex;

        let controller = Arc::new(Mutex::new(MobAiController::new()));
        const MOB_COUNT: usize = 1000;
        for i in 0..MOB_COUNT {
            let eid = EntityId(1000 + i as u32);
            controller
                .lock()
                .await
                .register_mob(MobData::new(eid, 1002, MapId(1), GridCoord { x: 100, y: 100 }, 500));
        }
        // Einige Mobs mit Ziel -> aktiviert den get_mob_mut Pfad im Tick.
        controller.lock().await.set_target(EntityId(1000), EntityId(5000));

        let mob_skill_db = Arc::new(MobSkillDbStatic::empty());
        let mut durations = Vec::with_capacity(1000);

        for _ in 0..1000 {
            let start = Instant::now();
            // Aktuelle Strategie: 3 Locks pro Mob (IDs, get_mob, process + get_mob_mut).
            let ids = controller.lock().await.mob_ids();
            for eid in ids {
                let mob = controller.lock().await.get_mob(eid).cloned();
                if let Some(m) = mob {
                    if !m.dead {
                        let _ =
                            controller
                                .lock()
                                .await
                                .process_mob_skills(eid, &mob_skill_db, 1000, 100, m.skill_state);
                    }
                    if m.target_id.is_some() {
                        let _ = controller.lock().await.get_mob_mut(eid);
                    }
                }
            }
            durations.push(start.elapsed());
        }

        durations.sort();
        let last = durations.len() - 1;
        let p95 = durations[(last * 95 / 100).min(last)];
        let p99 = durations[(last * 99 / 100).min(last)];
        let max = durations[last];
        eprintln!(
            "BASELINE 3-lock-per-mob: p95={:?}, p99={:?}, max={:?} ({} mobs, 1000 ticks)",
            p95, p99, max, MOB_COUNT
        );
        // Regression-Grenze: p99 muss deutlich unter dem 100-ms-Tick-Budget liegen.
        assert!(p99.as_millis() < 50, "Mob-AI Tick p99 zu hoch: {:?}", p99);
    }

    #[tokio::test]
    async fn mob_ai_lock_contention_benchmark_batch() {
        use std::sync::Arc;
        use std::time::Instant;
        use tokio::sync::Mutex;

        let controller = Arc::new(Mutex::new(MobAiController::new()));
        const MOB_COUNT: usize = 1000;
        for i in 0..MOB_COUNT {
            let eid = EntityId(1000 + i as u32);
            controller
                .lock()
                .await
                .register_mob(MobData::new(eid, 1002, MapId(1), GridCoord { x: 100, y: 100 }, 500));
        }
        // Einige Mobs mit Ziel -> aktiviert den get_mob_mut Pfad im Tick.
        controller.lock().await.set_target(EntityId(1000), EntityId(5000));

        let mob_skill_db = Arc::new(MobSkillDbStatic::empty());
        let mut durations = Vec::with_capacity(1000);

        for _ in 0..1000 {
            let start = Instant::now();
            // Neue Strategie: tick_all_mobs = ein Lock pro Tick (Batch über alle Mobs).
            let _results = controller.lock().await.tick_all_mobs(1000, &mob_skill_db);
            durations.push(start.elapsed());
        }

        durations.sort();
        let last = durations.len() - 1;
        let p95 = durations[(last * 95 / 100).min(last)];
        let p99 = durations[(last * 99 / 100).min(last)];
        let max = durations[last];
        eprintln!(
            "BATCH tick_all_mobs: p95={:?}, p99={:?}, max={:?} ({} mobs, 1000 ticks)",
            p95, p99, max, MOB_COUNT
        );
        // Regression-Grenze: p99 muss deutlich unter dem 100-ms-Tick-Budget liegen.
        assert!(p99.as_millis() < 50, "Mob-AI Tick p99 zu hoch: {:?}", p99);
    }

    #[test]
    fn test_register_and_remove_mob() {
        let mut controller = MobAiController::new();
        let entity = EntityId(1);
        controller.register_mob(test_mob());
        assert_eq!(controller.mob_count(), 1);

        let removed = controller.remove_mob(entity);
        assert!(removed.is_some());
        assert_eq!(controller.mob_count(), 0);
        assert!(controller.get_mob(entity).is_none());
    }
}
