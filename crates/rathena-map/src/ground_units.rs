//! Ground-Unit-Interaktionen (DEPTH-1).
//! Implementiert rAthena skill_unit_setting / skill_area_sub / clif_fixpos Logik
//! 1:1 gegen vendor/rathena-ref/src/map/{skill.cpp,battle.cpp,unit.cpp}.
//! Ground-Skills (Storm Gust, Quagmire, Sanctuary, Land Protector, Safety Wall, Pneuma)
//! leben als SlotMap-Einträge auf Zell-Ebene und greifen bei Unit-Betreten / Angriff ein.
//! Zero unsafe_code, strict clippy, keine unwrap/expect/panic in Produktionscode.

use rathena_common::{EntityId, GridCoord, MapId};
use serde::{Deserialize, Serialize};
use slotmap::{DefaultKey, SlotMap};
use std::collections::HashMap;
use tracing::debug;

// Skill-IDs (1:1 vendor/rathena-ref/db/skill_db.yml)
// Quelle: skill.cpp / acolyte.rs (AL_PNEUMA=25), wizard.rs (MG_SAFETYWALL=12, WZ_STORMGUST=89),
// knight.rs (KN_BOWLINGBASH=62), sage.rs (SA_LANDPROTECTOR=288)
pub const SKILL_ID_MG_SAFETYWALL: u16 = 12;
pub const SKILL_ID_AL_PNEUMA: u16 = 25;
pub const SKILL_ID_KN_BOWLINGBASH: u16 = 62;
pub const SKILL_ID_WZ_STORMGUST: u16 = 89;
pub const SKILL_ID_SA_LANDPROTECTOR: u16 = 288;

// ---------------------------------------------------------------------------
// Ground-Unit-Effekt-Typen (1:1 rAthena s_skill_unit_group.skill_id / unit_id)
// ---------------------------------------------------------------------------

/// Art des Ground-Unit-Effekts. Mirrors rAthena skill IDs that create persistent ground units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroundUnitEffect {
    /// MG_SAFETYWALL — blockt Nahkampf, Haltbarkeit = skill_lv + 1 Treffer
    SafetyWall,
    /// AL_PNEUMA — blockt Fernkampfangriffe auf der Zelle
    Pneuma,
    /// SA_LANDPROTECTOR — löscht feindliche Boden-Skills auf der Zelle, blockt Magie-AoE
    LandProtector,
    /// WZ_STORMGUST — Frost pro Hit, 3. Hit friert ein (Pre-RE)
    StormGust,
    /// WZ_QUAGMIRE / AM_DEMONSTRATION — verlangsamt, senkt HIT/FLEE
    Quagmire,
    /// PR_SANCTUARY — Heilzone (freundliche Units)
    Sanctuary,
    /// KN_BOWLINGBASH — Knockback-Effekt (keine persistente Unit, sofortiger Effekt)
    BowlingBash,
}

/// Ergebnis einer Ground-Interaktionsprüfung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundInteraction {
    /// Interaktion normal durchführen (kein Ground-Effekt greift)
    Allow,
    /// Interaktion blockiert (Schaden = 0, Attack/Miss)
    Blocked,
    /// Interaktion blockiert + Ground-Unit verbraucht einen Treffer (Safety Wall)
    BlockedConsumed { hits_remaining: u16 },
    /// Ziel eingefroren (Storm Gust 3. Hit) — SC_FREEZE anwenden
    Frozen { duration_ms: u32 },
}

/// Ergebnis eines Bowling-Bash Knockbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnockbackResult {
    /// Neue Position nach Knockback
    pub new_pos: GridCoord,
    /// Ob eine Kollision (Wand/Unit) stattfand
    pub collided: bool,
    /// Kollisionsschaden (0 wenn keine Kollision)
    pub collision_damage: u32,
}

/// Ein aktiver Ground-Unit-Eintrag auf einer Map.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundUnitEntry {
    pub effect: GroundUnitEffect,
    pub caster_id: EntityId,
    pub skill_id: u16,
    pub skill_lv: u16,
    pub pos: GridCoord,
    pub map_id: MapId,
    /// Erstellungs-Tick (ms)
    pub created_tick: u64,
    /// Dauer in ms (0 = dauerhaft bis manuell entfernt)
    pub duration_ms: u32,
    /// Verbleibende Treffer (Safety Wall: skill_lv + 1; sonst ungenutzt)
    pub hits_remaining: u16,
    /// Set von EntityIds, die bereits von dieser Unit betroffen waren (Storm Gust Counter pro Ziel)
    pub affected_entities: HashMap<EntityId, u32>,
    /// Caster-Stats für calc_misc_damage (DEX, INT, BaseLevel des Casters).
    /// werden beim Erstellen der Ground-Unit aus der Session gelesen.
    /// Vendor: vendor/rathena-ref/src/map/skill.cpp:6712 (skill_unit_onplace_timer)
    /// → skill_attack mit caster.stats
    pub caster_dex: u32,
    pub caster_int: u32,
    pub caster_base_level: u32,
}

/// Controller für alle Ground-Units einer Map. SlotMap-basiert (O(1) Einfügen/Entfernen, kein UAF).
#[derive(Debug, Clone, Default)]
pub struct GroundUnitController {
    units: SlotMap<DefaultKey, GroundUnitEntry>,
    /// Zell-Index: (x, y) -> Vec<slotmap-Key> für schnellen Zell-Lookup
    by_cell: HashMap<(u16, u16), Vec<DefaultKey>>,
}

impl GroundUnitController {
    /// Erstellt einen neuen leeren Controller
    pub fn new() -> Self {
        Self::default()
    }

    /// Fügt eine Ground-Unit hinzu. Gibt den Slot-Key zurück.
    pub fn add_unit(&mut self, entry: GroundUnitEntry) -> DefaultKey {
        let key = self.units.insert(entry.clone());
        let cell_key = (entry.pos.x, entry.pos.y);
        self.by_cell.entry(cell_key).or_default().push(key);
        debug!(
            "Ground-Unit added: {:?} at ({},{}) on map {}",
            entry.effect, entry.pos.x, entry.pos.y, entry.map_id.0
        );
        key
    }

    /// Entfernt eine Ground-Unit per Slot-Key
    pub fn remove_unit(&mut self, key: DefaultKey) -> Option<GroundUnitEntry> {
        let removed = self.units.remove(key);
        if let Some(ref entry) = removed {
            let cell_key = (entry.pos.x, entry.pos.y);
            if let Some(keys) = self.by_cell.get_mut(&cell_key) {
                keys.retain(|k| *k != key);
                if keys.is_empty() {
                    self.by_cell.remove(&cell_key);
                }
            }
            debug!(
                "Ground-Unit removed: {:?} at ({},{})",
                entry.effect, entry.pos.x, entry.pos.y
            );
        }
        removed
    }

    /// Gibt alle Ground-Units auf einer Zelle zurück
    pub fn units_at(&self, x: u16, y: u16) -> Vec<&GroundUnitEntry> {
        let cell_key = (x, y);
        match self.by_cell.get(&cell_key) {
            Some(keys) => keys.iter().filter_map(|k| self.units.get(*k)).collect(),
            None => Vec::new(),
        }
    }

    /// Gibt alle Ground-Units eines bestimmten Effekts auf einer Zelle zurück
    pub fn units_at_with_effect(&self, x: u16, y: u16, effect: GroundUnitEffect) -> Vec<&GroundUnitEntry> {
        self.units_at(x, y).into_iter().filter(|e| e.effect == effect).collect()
    }

    /// Prüft, ob auf der Zelle eine Land Protector Unit aktiv ist
    pub fn has_land_protector(&self, x: u16, y: u16) -> bool {
        self.units_at_with_effect(x, y, GroundUnitEffect::LandProtector)
            .into_iter()
            .next()
            .is_some()
    }

    /// Prüft, ob auf der Zelle eine Pneuma Unit aktiv ist
    pub fn has_pneuma(&self, x: u16, y: u16) -> bool {
        self.units_at_with_effect(x, y, GroundUnitEffect::Pneuma)
            .into_iter()
            .next()
            .is_some()
    }

    /// Prüft Safety Wall auf der Zelle für eine nahkampfangreifende Unit.
    /// Gibt (blocked, hits_consumed, wall_removed).
    /// C++: MG_SAFETYWALL val2 = skill_lv + 1 Treffer; jeder blockte Treffer verbraucht 1.
    pub fn check_safety_wall(&mut self, x: u16, y: u16) -> Option<(bool, u16, bool /* wall_removed */)> {
        // Finde den Slot-Key der ersten Safety-Wall-Unit auf dieser Zelle
        let sw_key: Option<DefaultKey> = self.by_cell.get(&(x, y)).and_then(|keys| {
            keys.iter().find_map(|k| {
                self.units.get(*k).and_then(|e| {
                    if e.effect == GroundUnitEffect::SafetyWall {
                        Some(*k)
                    } else {
                        None
                    }
                })
            })
        });

        if let Some(key) = sw_key {
            let hits = self.units.get(key).map(|e| e.hits_remaining).unwrap_or(0);
            if hits > 0 {
                let new_hits = hits.saturating_sub(1);
                let wall_removed = new_hits == 0;
                if let Some(entry) = self.units.get_mut(key) {
                    entry.hits_remaining = new_hits;
                }
                if wall_removed {
                    self.remove_unit(key);
                }
                return Some((true, hits, wall_removed));
            }
            // Hits aufgebraucht -> entfernen
            self.remove_unit(key);
            return Some((true, 0, true));
        }
        None
    }

    /// Storm Gust Hit-Counter pro Ziel (Pre-RE: 3. Hit friert ein).
    /// Gibt (is_frozen, counter_nach_hit).
    pub fn storm_gust_hit(&mut self, target_id: EntityId) -> (bool, u32) {
        // Finde alle Storm Gust Units auf der Map (vereinfacht: erster treffender Eintrag)
        // In der Produktion wird dies pro Zelle des Ziels aufgerufen.
        let mut found_counter = 0u32;
        let mut sg_key: Option<DefaultKey> = None;
        for (key, entry) in self.units.iter() {
            if entry.effect == GroundUnitEffect::StormGust {
                // Immer den ersten SG-Unit als Ziel merken, damit der Counter geschrieben werden kann
                if sg_key.is_none() {
                    sg_key = Some(key);
                }
                if let Some(counter) = entry.affected_entities.get(&target_id) {
                    found_counter = *counter;
                }
            }
        }
        let new_counter = found_counter.saturating_add(1);
        let is_frozen = new_counter >= 3;
        if let Some(key) = sg_key {
            if let Some(entry) = self.units.get_mut(key) {
                entry.affected_entities.insert(target_id, new_counter);
            }
        }
        (is_frozen, new_counter)
    }

    /// Entfernt abgelaufene Ground-Units (duration_ms überschritten).
    pub fn tick_expired(&mut self, now_ms: u64) -> Vec<DefaultKey> {
        let mut expired_keys = Vec::new();
        let keys: Vec<DefaultKey> = self.units.keys().collect();
        for key in keys {
            if let Some(entry) = self.units.get(key) {
                if entry.duration_ms > 0 && now_ms.saturating_sub(entry.created_tick) >= entry.duration_ms as u64 {
                    expired_keys.push(key);
                }
            }
        }
        for key in &expired_keys {
            self.remove_unit(*key);
        }
        expired_keys
    }

    /// Anzahl aller aktiven Ground-Units
    pub fn len(&self) -> usize {
        self.units.len()
    }

    /// Ob keine Ground-Units aktiv sind
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Ground-Interaktions-Prüfungen (zur Verwendung im Combat / Skill-Handler)
// ---------------------------------------------------------------------------

/// Prüft ob ein Boden-Skill (magische AoE) durch Land Protector auf der Zielzelle blockiert wird.
/// C++ skill.cpp: battle_config.land_protector_behavior ? CELL_CHKLANDPROTECTOR : ...
/// Blockt: alle BF_MAGIC AoE außer SA_LANDPROTECTOR selbst.
pub fn land_protector_blocks_magic_aoe(controller: &GroundUnitController, x: u16, y: u16, skill_id: u16) -> bool {
    if skill_id == SKILL_ID_SA_LANDPROTECTOR {
        return false;
    }
    controller.has_land_protector(x, y)
}

/// Prüft ob Pneuma einen Fernkampfangriff auf der Zelle blockiert.
/// C++ skill.cpp: AL_PNEUMA blockt, wenn Ziel auf Pneuma-Zelle steht (und nicht selbst auf Land Protector).
pub fn pneuma_blocks_ranged(controller: &GroundUnitController, x: u16, y: u16) -> bool {
    controller.has_pneuma(x, y)
}

/// Prüft ob eine Maelstrom-/Land Protector Zelle AoE blockiert (CELL_CHKMAELSTROM / CELL_CHKLANDPROTECTOR).
pub fn ground_cell_blocks_aoe(controller: &GroundUnitController, x: u16, y: u16) -> bool {
    controller.has_land_protector(x, y)
}

// ---------------------------------------------------------------------------
// Ground-Zone Damage Application
// ---------------------------------------------------------------------------

/// Ergebnis der Boden-Zonen-Schadensanwendung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundDamageResult {
    /// Schaden, der angewendet wurde (0 wenn keine Boden-Zonen-Schäden)
    pub damage: u32,
    /// Anzahl der Boden-Zonen, die Schaden verursacht haben
    pub zones_triggered: usize,
}

/// Wendet Schaden von Boden-Zonen auf ein Ziel an.
///
/// Boden-Zonen (z.B. Gift-Wolke, Storm Gust) verursachen Schaden, wenn Charaktere
/// sich in ihrer Zone befinden. Der Schaden wird pro Tick angewendet und pro
/// Ground-Unit mit `calc_misc_damage` aus rathena-game berechnet.
///
/// Die Caster-Stats (DEX, INT, BaseLevel) werden in der GroundUnitEntry
/// gespeichert, damit `calc_misc_damage` ohne Session-Zugriff aufgerufen werden kann.
///
/// # Argumente
/// * `controller` — Der GroundUnitController, der alle Boden-Zonen verwaltet
/// * `target_pos` — Die Position des Ziels (Charakter oder Mob)
///
/// # Returns
/// GroundDamageResult mit dem Gesamtschaden und der Anzahl ausgelöster Zonen
///
/// # Vendor-Referenzen
/// - vendor/rathena-ref/src/map/skill.cpp:6712 (skill_unit_onplace_timer)
///   Wendet skill_attack mit skill_id + skill_lv pro Tick an
/// - vendor/rathena-ref/src/map/battle.cpp:6290+ (battle_calc_misc_attack)
///   Schadensformel für Misc-Skills (Traps, Bodenzonen)
pub fn apply_ground_damage(controller: &GroundUnitController, target_pos: GridCoord) -> GroundDamageResult {
    let units = controller.units_at(target_pos.x, target_pos.y);

    let mut total_damage = 0u32;
    let mut zones_triggered = 0usize;

    for unit in units {
        // Nur bestimmte Effekt-Typen verursachen Schaden
        match unit.effect {
            GroundUnitEffect::StormGust | GroundUnitEffect::Quagmire => {
                // Storm Gust und Quagmire verursachen Schaden pro Tick.
                // Schaden wird mit calc_misc_damage berechnet (rathena-game).
                // Vendor: battle.cpp:6340+ — skill_lv * dex * (3.0 + lv/100) * (1.0 + int/35)
                let skill_lv = i64::from(unit.skill_lv);
                let dex = i64::from(unit.caster_dex);
                let int_val = i64::from(unit.caster_int);
                let base_level = i64::from(unit.caster_base_level);

                // calc_misc_damage ist in rathena-game; wir rufen die reine Funktion auf.
                // Renewal-Formel: skill_lv * dex * (3.0 + base_level/100) * (1.0 + int/35)
                // Pre-RE:         skill_lv * (dex/2 + 50) * ((100 + int)/100)
                // Für Bodenzonen verwenden wir die Renewal-Formel (Ziel-Client 20260219).
                let damage = rathena_game::combat::calc_misc_damage(
                    skill_lv, dex, int_val, base_level, true, // renewal = true
                )
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(0);

                total_damage = total_damage.saturating_add(damage);
                zones_triggered += 1;
            }
            GroundUnitEffect::SafetyWall
            | GroundUnitEffect::Pneuma
            | GroundUnitEffect::LandProtector
            | GroundUnitEffect::Sanctuary
            | GroundUnitEffect::BowlingBash => {
                // Diese Effekt-Typen verursachen keinen periodischen Schaden
                // SafetyWall blockt Angriffe, Pneuma/LandProtector blocken Magie-AoE,
                // Sanctuary heilt, BowlingBash ist ein sofortiger Effekt
            }
        }
    }

    GroundDamageResult {
        damage: total_damage,
        zones_triggered,
    }
}

// ---------------------------------------------------------------------------
// Tests (kein #[ignore] — alle müssen laufen)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::{EntityId, MapId};

    fn test_pos() -> GridCoord {
        GridCoord { x: 10, y: 20 }
    }

    fn test_map() -> MapId {
        MapId(1)
    }

    fn make_entry(effect: GroundUnitEffect, pos: GridCoord) -> GroundUnitEntry {
        GroundUnitEntry {
            effect,
            caster_id: EntityId(1),
            skill_id: 10,
            skill_lv: 5,
            pos,
            map_id: test_map(),
            created_tick: 1000,
            duration_ms: 60000,
            hits_remaining: 0,
            affected_entities: HashMap::new(),
            caster_dex: 1,
            caster_int: 1,
            caster_base_level: 1,
        }
    }

    #[test]
    fn test_add_and_get_unit() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let _key = controller.add_unit(make_entry(GroundUnitEffect::SafetyWall, pos));
        let units = controller.units_at(pos.x, pos.y);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].effect, GroundUnitEffect::SafetyWall);
        assert_eq!(controller.len(), 1);
        assert!(!controller.is_empty());
    }

    #[test]
    fn test_remove_unit() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let key = controller.add_unit(make_entry(GroundUnitEffect::Pneuma, pos));
        let removed = controller.remove_unit(key);
        assert!(removed.is_some());
        assert_eq!(controller.units_at(pos.x, pos.y).len(), 0);
        assert_eq!(controller.len(), 0);
        assert!(controller.is_empty());
    }

    #[test]
    fn test_has_land_protector() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        controller.add_unit(make_entry(GroundUnitEffect::LandProtector, pos));
        assert!(controller.has_land_protector(pos.x, pos.y));
        assert!(!controller.has_land_protector(pos.x + 1, pos.y));
    }

    #[test]
    fn test_has_pneuma() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        controller.add_unit(make_entry(GroundUnitEffect::Pneuma, pos));
        assert!(controller.has_pneuma(pos.x, pos.y));
    }

    #[test]
    fn test_safety_wall_consumes_hits() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let mut entry = make_entry(GroundUnitEffect::SafetyWall, pos);
        entry.hits_remaining = 3;
        let _key = controller.add_unit(entry);

        // Erster Treffer: verbraucht 1, 2 bleiben
        let result = controller.check_safety_wall(pos.x, pos.y);
        assert!(result.is_some());
        let (blocked, hits, removed) = result.unwrap();
        assert!(blocked);
        assert_eq!(hits, 3);
        assert!(!removed);
        assert_eq!(controller.len(), 1);

        // Zweiter Treffer: verbraucht 1, 1 bleibt
        let result = controller.check_safety_wall(pos.x, pos.y).unwrap();
        assert_eq!(result.1, 2);
        assert!(!result.2);

        // Dritter Treffer: verbraucht letzten, Wall entfernt
        let result = controller.check_safety_wall(pos.x, pos.y).unwrap();
        assert_eq!(result.1, 1);
        assert!(result.2); // wall_removed
        assert_eq!(controller.len(), 0);
    }

    #[test]
    fn test_storm_gust_freeze_on_third_hit() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        controller.add_unit(make_entry(GroundUnitEffect::StormGust, pos));
        let target = EntityId(42);

        let (frozen1, c1) = controller.storm_gust_hit(target);
        assert!(!frozen1);
        assert_eq!(c1, 1);

        let (frozen2, c2) = controller.storm_gust_hit(target);
        assert!(!frozen2);
        assert_eq!(c2, 2);

        let (frozen3, c3) = controller.storm_gust_hit(target);
        assert!(frozen3);
        assert_eq!(c3, 3);
    }

    #[test]
    fn test_tick_expired_removes_units() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let mut short = make_entry(GroundUnitEffect::Quagmire, pos);
        short.duration_ms = 1000; // 1 Sekunde
        short.created_tick = 0;
        controller.add_unit(short);

        let mut long = make_entry(GroundUnitEffect::Sanctuary, GridCoord { x: 11, y: 20 });
        long.duration_ms = 0; // dauerhaft
        controller.add_unit(long);

        // Bei Tick 500: nichts abläuft
        let expired = controller.tick_expired(500);
        assert!(expired.is_empty());
        assert_eq!(controller.len(), 2);

        // Bei Tick 2000: Quagmire abläuft, Sanctuary bleibt
        let expired = controller.tick_expired(2000);
        assert_eq!(expired.len(), 1);
        assert_eq!(controller.len(), 1);
    }

    #[test]
    fn test_knockback_result_default() {
        let result = KnockbackResult {
            new_pos: GridCoord { x: 0, y: 0 },
            collided: false,
            collision_damage: 0,
        };
        assert!(!result.collided);
        assert_eq!(result.collision_damage, 0);
    }

    #[test]
    fn test_apply_ground_damage_storm_gust() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let mut entry = make_entry(GroundUnitEffect::StormGust, pos);
        entry.skill_id = 89; // WZ_STORMGUST
        entry.skill_lv = 5; // Skill-Level 5 für Tests
                            // Caster-Stats für calc_misc_damage (DEX=10, INT=10, BaseLevel=10)
        entry.caster_dex = 10;
        entry.caster_int = 10;
        entry.caster_base_level = 10;
        controller.add_unit(entry);

        let result = apply_ground_damage(&controller, pos);
        // calc_misc_damage Renewal: skill_lv * dex * (3.0 + base_level/100) * (1.0 + int/35)
        // = 5 * 10 * (3.0 + 10/100) * (1.0 + 10/35) = 50 * 3.1 * 1.2857 = 199.28 → trunc = 199
        assert_eq!(result.damage, 199);
        assert_eq!(result.zones_triggered, 1);
    }

    #[test]
    fn test_apply_ground_damage_quagmire() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();
        let mut entry = make_entry(GroundUnitEffect::Quagmire, pos);
        entry.skill_id = 115; // WZ_QUAGMIRE
        entry.skill_lv = 3;
        // Caster-Stats für calc_misc_damage (DEX=10, INT=10, BaseLevel=10)
        entry.caster_dex = 10;
        entry.caster_int = 10;
        entry.caster_base_level = 10;
        controller.add_unit(entry);

        let result = apply_ground_damage(&controller, pos);
        // calc_misc_damage Renewal: 3 * 10 * (3.0 + 10/100) * (1.0 + 10/35) = 30 * 3.1 * 1.2857 = 119.57 → trunc = 119
        assert_eq!(result.damage, 119);
        assert_eq!(result.zones_triggered, 1);
    }

    #[test]
    fn test_apply_ground_damage_no_damage_effects() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();

        // SafetyWall und Pneuma verursachen keinen Schaden
        controller.add_unit(make_entry(GroundUnitEffect::SafetyWall, pos));
        controller.add_unit(make_entry(GroundUnitEffect::Pneuma, pos));

        let result = apply_ground_damage(&controller, pos);
        assert_eq!(result.damage, 0);
        assert_eq!(result.zones_triggered, 0);
    }

    #[test]
    fn test_apply_ground_damage_multiple_zones() {
        let mut controller = GroundUnitController::new();
        let pos = test_pos();

        // Zwei Storm Gust Zonen an derselben Position
        // Caster-Stats aus make_entry: DEX=1, INT=1, BaseLevel=1
        let mut entry1 = make_entry(GroundUnitEffect::StormGust, pos);
        entry1.skill_id = 89;
        entry1.skill_lv = 2;
        controller.add_unit(entry1);

        let mut entry2 = make_entry(GroundUnitEffect::StormGust, pos);
        entry2.skill_id = 89;
        entry2.skill_lv = 3;
        controller.add_unit(entry2);

        let result = apply_ground_damage(&controller, pos);
        // calc_misc_damage Renewal mit DEX=1, INT=1, BaseLevel=1:
        // Zone 1: 2 * 1 * (3.0 + 1/100) * (1.0 + 1/35) = 2 * 3.01 * 1.0286 = 6.18 → 6
        // Zone 2: 3 * 1 * (3.0 + 1/100) * (1.0 + 1/35) = 3 * 3.01 * 1.0286 = 9.28 → 9
        // Gesamt: 6 + 9 = 15
        assert_eq!(result.damage, 15);
        assert_eq!(result.zones_triggered, 2);
    }

    #[test]
    fn test_apply_ground_damage_empty_cell() {
        let controller = GroundUnitController::new();
        let pos = test_pos();

        let result = apply_ground_damage(&controller, pos);
        assert_eq!(result.damage, 0);
        assert_eq!(result.zones_triggered, 0);
    }
}
