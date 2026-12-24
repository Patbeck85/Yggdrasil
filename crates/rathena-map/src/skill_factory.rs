//! Skill-System & Skill-Factory — Registry für alle Skill-IDs aus skill_db.yml.
//! Mirrors rAthena `s_skill_db`, `SkillDatabase`, `skill_timerskill`,
//! `s_skill_unit_group`, `skill_unit` (vendor/rathena-ref/src/map/skill.hpp).
//! Zero unsafe_code, strict clippy, deterministic by default.
use bitflags::bitflags;
use rathena_db::static_db::skill_db::SkillId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

/// Maximale Skill-Level (MAX_SKILL_LEVEL aus skill.hpp)
pub const MAX_SKILL_LEVEL: u16 = 13;

/// Min. Zeit zwischen AI-Skill-Checks (MOB_SKILL_INTERVAL aus mob.cpp)
pub const MOB_SKILL_INTERVAL_MS: u64 = 1000;

/// Timer-Skill Intervall (TIMERSKILL_INTERVAL aus skill.hpp)
pub const TIMERSKILL_INTERVAL_MS: u64 = 150;

/// Max. Timer-Skills gleichzeitig (MAX_SKILLTIMERSKILL aus skill.hpp)
pub const MAX_SKILL_TIMERSKILLS: u32 = 50;

/// Sicherheits-Castzeit (SECURITY_CASTTIME aus skill.hpp)
pub const SECURITY_CASTTIME_MS: u64 = 100;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct SkillInf: u16 {
        /// Nur zum Parsen der skill_db verwendet
        const PASSIVE = 0x00;
        /// Angriffs-Skill
        const ATTACK = 0x01;
        /// Boden-Skill (Grundfläche)
        const GROUND = 0x02;
        /// Selbst-Skill (Ziel wird automatisch gewählt)
        const SELF = 0x04;
        /// Support-Skill
        const SUPPORT = 0x10;
        /// Falle-Skill
        const TRAP = 0x20;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct SkillInf2: u64 {
        const ISQUEST = 1u64 << 0;
        const ISNPC = 1u64 << 1;
        const ISWEDDING = 1u64 << 2;
        const ISSPIRIT = 1u64 << 3;
        const ISGUILD = 1u64 << 4;
        const ISONG = 1u64 << 5;
        const ISENSEMBLE = 1u64 << 6;
        const ISTRAP = 1u64 << 7;
        const TARGETSELF = 1u64 << 8;
        const NOTARGETSELF = 1u64 << 9;
        const PARTYONLY = 1u64 << 10;
        const GUILDONLY = 1u64 << 11;
        const NOTARGETENEMY = 1u64 << 12;
        const ISAUTOSHADOWSPELL = 1u64 << 13;
        const ISCHORUS = 1u64 << 14;
        const IGNOREBGREDUCTION = 1u64 << 15;
        const IGNOREGVGREDUCTION = 1u64 << 16;
        const DISABLENEARNPC = 1u64 << 17;
        const TARGETTRAP = 1u64 << 18;
        const IGNORELANDPROTECTOR = 1u64 << 19;
        const ALLOWWHENHIDDEN = 1u64 << 20;
        const ALLOWWHENPERFORMING = 1u64 << 21;
        const TARGETEMPERIUM = 1u64 << 22;
        const IGNOREKAGEHUMI = 1u64 << 23;
        const ALTERRANGEVULTURE = 1u64 << 24;
        const ALTERRANGESNAKEEYE = 1u64 << 25;
        const ALTERRANGESHADOWJUMP = 1u64 << 26;
        const ALTERRANGERADIUS = 1u64 << 27;
        const ALTERRANGERESEARCHTRAP = 1u64 << 28;
        const IGNOREHOVERING = 1u64 << 29;
        const ALLOWONWARG = 1u64 << 30;
        const ALLOWONMADO = 1u64 << 31;
        const TARGETMANHOLE = 1u64 << 32;
        const TARGETHIDDEN = 1u64 << 33;
        const INCREASEDANCEWITHWUGDAMAGE = 1u64 << 34;
        const IGNOREWUGBITE = 1u64 << 35;
        const IGNOREAUTOGUARD = 1u64 << 36;
        const IGNORECICADA = 1u64 << 37;
        const SHOWSCALE = 1u64 << 38;
        const IGNOREGTB = 1u64 << 39;
        const TOGGLEABLE = 1u64 << 40;
        const IGNORENONCRITATKBONUS = 1u64 << 41;
    }
}

/// Skill NK (Damage Properties) — mirrors rAthena `e_skill_nk`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillNk {
    Nodamage,
    Splash,
    Splashsplit,
    Ignoreatkcard,
    Ignoreelement,
    Ignoredefense,
    Ignoreflee,
    Ignoredefcard,
    Critical,
    Ignorelongcard,
    Simpledefense,
}

/// Skill Cast Type — mirrors rAthena `e_cast_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillCastType {
    Ground,
    Damage,
    Nodamage,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct SkillRequireFlag: u16 {
        const HPCOST = 0x1;
        const SPCOST = 0x2;
        const HPRATECOST = 0x4;
        const SPRATECOST = 0x8;
        const MAXHPTRIGGER = 0x10;
        const ZENYCOST = 0x20;
        const WEAPON = 0x40;
        const AMMO = 0x80;
        const STATE = 0x100;
        const STATUS = 0x200;
        const SPIRITSPHERECOST = 0x400;
        const ITEMCOST = 0x800;
        const EQUIPMENT = 0x1000;
        const APCOST = 0x2000;
        const APRATECOST = 0x4000;
    }
}

/// Skill Require State — mirrors rAthena `e_require_state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillRequireState {
    None,
    Hidden,
    Riding,
    Falcon,
    Cart,
    Shield,
    RecoverWeightRate,
    Water,
    RidingDragon,
    Wug,
    RidingWug,
    Mado,
    ElementalSpirit,
    ElementalSpirit2,
    Peco,
    Sunstance,
    Moonstance,
    Starstance,
    UniverseStance,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct SkillUnitFlag: u32 {
        const NONE = 0;
        const NOENEMY = 1 << 0;
        const NOREITERATION = 1 << 1;
        const NOFOOTSET = 1 << 2;
        const NOOVERLAP = 1 << 3;
        const PATHCHECK = 1 << 4;
        const NOPC = 1 << 5;
        const NOMOB = 1 << 6;
        const SKILL = 1 << 7;
        const DANCE = 1 << 8;
        const ENSEMBLE = 1 << 9;
        const SONG = 1 << 10;
        const DUALMODE = 1 << 11;
        const NOKNOCKBACK = 1 << 12;
        const RANGEDSINGLEUNIT = 1 << 13;
        const CRAZYWEEDIMMUNE = 1 << 14;
        const REMOVEDBYFIRERAIN = 1 << 15;
        const KNOCKBACKGROUP = 1 << 16;
        const HIDDENTRAP = 1 << 17;
    }
}

/// Einzelne Skill-Anforderung (s_skill_condition).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillCondition {
    /// HP-Kosten
    pub hp: i32,
    /// Max. HP zum Auslösen
    pub mhp: i32,
    /// SP-Kosten
    pub sp: i32,
    /// AP-Kosten
    pub ap: i32,
    /// HP-Rate-Kosten (%)
    pub hp_rate: i32,
    /// SP-Rate-Kosten (%)
    pub sp_rate: i32,
    /// AP-Rate-Kosten (%)
    pub ap_rate: i32,
    /// Zeny-Kosten
    pub zeny: i32,
    /// Waffen-Typ (Bitmask)
    pub weapon: i32,
    /// Munitions-Typ (Bitmask)
    pub ammo: i32,
    /// Munitions-Menge
    pub ammo_qty: i32,
    /// Status-Zustand
    pub state: i32,
    /// SpiritSphere-Kosten
    pub spiritball: i32,
    /// Erforderliche Items (IDs)
    pub itemid: [u32; 10],
    /// Erforderliche Item-Mengen
    pub amount: [i32; 10],
    /// Erforderliche Ausrüstung
    pub eq_item: Vec<u32>,
    /// Erforderliche Status-Änderungen (SC)
    pub status: Vec<i32>,
}

/// Skill-Anforderungen pro Level (s_skill_require).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillRequire {
    /// HP-Kosten pro Level
    pub hp: [i32; MAX_SKILL_LEVEL as usize],
    /// Max. HP-Trigger pro Level
    pub mhp: [i32; MAX_SKILL_LEVEL as usize],
    /// SP-Kosten pro Level
    pub sp: [i32; MAX_SKILL_LEVEL as usize],
    /// AP-Kosten pro Level
    pub ap: [i32; MAX_SKILL_LEVEL as usize],
    /// HP-Rate-Kosten pro Level
    pub hp_rate: [i32; MAX_SKILL_LEVEL as usize],
    /// SP-Rate-Kosten pro Level
    pub sp_rate: [i32; MAX_SKILL_LEVEL as usize],
    /// AP-Rate-Kosten pro Level
    pub ap_rate: [i32; MAX_SKILL_LEVEL as usize],
    /// Zeny-Kosten pro Level
    pub zeny: [i32; MAX_SKILL_LEVEL as usize],
    /// Waffen-Typ
    pub weapon: i32,
    /// Munitions-Typ
    pub ammo: i32,
    /// Munitions-Menge pro Level
    pub ammo_qty: [i32; MAX_SKILL_LEVEL as usize],
    /// Status-Zustand
    pub state: i32,
    /// SpiritSphere-Kosten pro Level
    pub spiritball: [i32; MAX_SKILL_LEVEL as usize],
    /// Erforderliche Item-IDs
    pub itemid: [u32; 10],
    /// Erforderliche Item-Mengen
    pub amount: [i32; 10],
    /// Erforderliche Ausrüstung
    pub eq_item: Vec<u32>,
    /// Erforderliche Status-Änderungen
    pub status: Vec<i32>,
    /// Item-Kosten level-abhängig
    pub itemid_level_dependent: bool,
}

/// Voller Skill-Datenbankeintrag (s_skill_db).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDbEntry {
    /// Skill ID
    pub nameid: u16,
    /// AEGIS-Name
    pub name: String,
    /// Englischer Name / Beschreibung
    pub desc: String,
    /// Reichweite pro Level
    pub range: [i32; MAX_SKILL_LEVEL as usize],
    /// Treffer-Typ
    pub hit: i32,
    /// Inf-Flags
    pub inf: u16,
    /// Element pro Level
    pub element: [i32; MAX_SKILL_LEVEL as usize],
    /// Damage Properties (NK)
    pub nk: SkillNk,
    /// Splash-Effekt pro Level
    pub splash: [i32; MAX_SKILL_LEVEL as usize],
    /// Max. Level
    pub max: u16,
    /// Trefferanzahl pro Level
    pub num: [i32; MAX_SKILL_LEVEL as usize],
    /// Cast bei Treffer abbrechen
    pub castcancel: bool,
    /// Def-Rate während Cast
    pub cast_def_rate: u16,
    /// Skill-Typ (Battle Flag)
    pub skill_type: u16,
    /// Knockback pro Level
    pub blewcount: [i32; MAX_SKILL_LEVEL as usize],
    /// Inf2-Flags
    pub inf2: u16,
    /// Max. gleichzeitige Casts auf Map pro Level
    pub maxcount: [i32; MAX_SKILL_LEVEL as usize],
    /// Cast-Nodex-Flags
    pub castnodex: u8,
    /// Delay-Nodex-Flags
    pub delaynodex: u8,
    /// nocast-Zone
    pub nocast: u32,
    /// AP-Gewinn pro Level
    pub giveap: [i32; MAX_SKILL_LEVEL as usize],
    /// Unit ID
    pub unit_id: u16,
    /// Alternate Unit ID
    pub unit_id2: u16,
    /// Unit Layout pro Level
    pub unit_layout_type: [i32; MAX_SKILL_LEVEL as usize],
    /// Unit Reichweite pro Level
    pub unit_range: [i32; MAX_SKILL_LEVEL as usize],
    /// Unit Intervall
    pub unit_interval: i16,
    /// Unit Target
    pub unit_target: i32,
    /// Unit Flags
    pub unit_flag: u16,
    /// Cast-Zeit pro Level
    pub cast: [i32; MAX_SKILL_LEVEL as usize],
    /// Global Delay pro Level
    pub delay: [i32; MAX_SKILL_LEVEL as usize],
    /// Walk-Delay pro Level
    pub walkdelay: [i32; MAX_SKILL_LEVEL as usize],
    /// Upkeep-Time pro Level
    pub upkeep_time: [i32; MAX_SKILL_LEVEL as usize],
    /// Upkeep-Time2 pro Level
    pub upkeep_time2: [i32; MAX_SKILL_LEVEL as usize],
    /// Cooldown pro Level
    pub cooldown: [i32; MAX_SKILL_LEVEL as usize],
    /// Skill-Anforderung
    pub require: SkillRequire,
    /// Zusätzliche Reichweite für NoNearNPC
    pub unit_nonearnpc_range: u16,
    /// NPC-Typ für NoNearNPC
    pub unit_nonearnpc_type: u16,
    /// Default SC für Skill
    pub sc: i32,
}

/// Timer-Skill Eintrag (skill_timerskill).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timerskill {
    /// Timer-ID
    pub timer: i32,
    /// Quelle (Caster)
    pub src_id: i32,
    /// Ziel
    pub target_id: i32,
    /// Map
    pub map: i32,
    /// Ziel-X
    pub x: i16,
    /// Ziel-Y
    pub y: i16,
    /// Skill ID
    pub skill_id: u16,
    /// Skill Level
    pub skill_lv: u16,
    /// Typ (BF_ Flag)
    pub r#type: i32,
    /// Flag
    pub flag: i32,
}

/// Skill Unit (skill_unit).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillUnit {
    /// Skill-Group-Referenz
    pub group_id: i32,
    /// Limit (Lebenszeit-Tick)
    pub limit: i64,
    /// Wert 1
    pub val1: i32,
    /// Wert 2
    pub val2: i32,
    /// Reichweite
    pub range: i16,
    /// Aktiv
    pub alive: bool,
    /// Versteckt
    pub hidden: bool,
}

/// Skill Unit Group (s_skill_unit_group).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillUnitGroup {
    /// Caster ID / RID
    pub src_id: i32,
    /// Party ID
    pub party_id: i32,
    /// Guild ID
    pub guild_id: i32,
    /// Battleground ID
    pub bg_id: i32,
    /// Map
    pub map: i32,
    /// Target Flag (BCT_*)
    pub target_flag: i32,
    /// BL Flag (BL_*)
    pub bl_flag: i32,
    /// Initialisierungs-Tick
    pub tick: i64,
    /// Lebensdauer
    pub limit: i64,
    /// Timer-Intervall
    pub interval: i32,
    /// Skill ID
    pub skill_id: u16,
    /// Skill Level
    pub skill_lv: u16,
    /// Wert 1
    pub val1: i32,
    /// Wert 2
    pub val2: i32,
    /// Wert 3
    pub val3: i32,
    /// Unit ID (Client-Effekt)
    pub unit_id: i32,
    /// Skill Group ID
    pub group_id: i32,
    /// Verlinkte Gruppe (wird gelöscht wenn diese gelöscht wird)
    pub link_group_id: i32,
    /// Anzahl Units in Gruppe
    pub unit_count: i32,
    /// Anzahl lebender Units
    pub alive_count: i32,
    /// Verwendetes Item
    pub item_id: u32,
}

/// Skill Factory — zentrale Registry für alle Skill-IDs aus skill_db.yml.
/// Bietet Lookup, Registrierung und den 100%-Coverage-Check gegen skill_db.yml.
#[derive(Debug, Clone)]
pub struct SkillFactory {
    /// Registrierte Skills, keyed by SkillId
    skills: HashMap<SkillId, SkillDbEntry>,
    /// Nächste freie Unit-Group-ID
    next_group_id: i32,
}

impl Default for SkillFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl SkillFactory {
    /// Erstellt eine neue, leere Skill-Factory.
    pub fn new() -> Self {
        Self {
            skills: HashMap::new(),
            next_group_id: 1,
        }
    }

    /// Registriert einen Skill-Eintrag. Gibt `false` zurück, wenn die ID
    /// bereits existiert (kein Überschreiben).
    pub fn register(&mut self, entry: SkillDbEntry) -> bool {
        let id = SkillId(entry.nameid.cast_signed().try_into().unwrap_or(0));
        if self.skills.contains_key(&id) {
            debug!("Skill ID {} bereits registriert, Überschreiben verhindert", id.0);
            return false;
        }
        debug!(
            "Skill registriert: ID={} Name={} MaxLevel={}",
            id.0, entry.name, entry.max
        );
        self.skills.insert(id, entry);
        true
    }

    /// Gibt den Skill-Eintrag für eine ID zurück.
    pub fn get(&self, id: SkillId) -> Option<&SkillDbEntry> {
        self.skills.get(&id)
    }

    /// Gibt einen Iterator über alle registrierten Skills.
    pub fn entries(&self) -> impl Iterator<Item = (SkillId, &SkillDbEntry)> {
        self.skills.iter().map(|(id, entry)| (*id, entry))
    }

    /// Gibt die Anzahl registrierter Skills zurück.
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    /// Gibt `true` zurück, wenn keine Skills registriert sind.
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Generiert die nächste Skill-Unit-Group-ID.
    pub fn next_group_id(&mut self) -> i32 {
        let id = self.next_group_id;
        self.next_group_id = self.next_group_id.saturating_add(1);
        id
    }

    /// Prüft ob ein Skill eine Attacke ist (INF_ATTACK_Flag gesetzt).
    pub fn is_attack_skill(&self, id: SkillId) -> bool {
        self.get(id)
            .map(|e| (e.inf & SkillInf::ATTACK.bits()) != 0)
            .unwrap_or(false)
    }

    /// Prüft ob ein Skill ein Boden-Skill ist (INF_GROUND_Flag gesetzt).
    pub fn is_ground_skill(&self, id: SkillId) -> bool {
        self.get(id)
            .map(|e| (e.inf & SkillInf::GROUND.bits()) != 0)
            .unwrap_or(false)
    }

    /// Prüft ob ein Skill ein Selbst-Skill ist (INF_SELF_Flag gesetzt).
    pub fn is_self_skill(&self, id: SkillId) -> bool {
        self.get(id)
            .map(|e| (e.inf & SkillInf::SELF.bits()) != 0)
            .unwrap_or(false)
    }

    /// Gibt die Cast-Zeit für ein Skill-Level zurück.
    pub fn get_cast_time(&self, id: SkillId, level: u16) -> Option<i32> {
        let idx = level as usize;
        self.get(id).and_then(|e| e.cast.get(idx).copied())
    }

    /// Gibt die Reichweite für ein Skill-Level zurück.
    pub fn get_range(&self, id: SkillId, level: u16) -> Option<i32> {
        let idx = level as usize;
        self.get(id).and_then(|e| e.range.get(idx).copied())
    }

    /// 100%-Coverage-Check: Vergleicht alle Skill-IDs aus `skill_db.yml`
    /// (geladen via `rathena-db::YamlDb`) mit den registrierten Skills.
    /// Gibt `true` zurück, wenn jede YAML-ID in der Factory vorhanden ist.
    pub fn coverage_check(&self, yaml_ids: &[SkillId]) -> bool {
        for id in yaml_ids {
            if !self.skills.contains_key(id) {
                debug!(
                    "Coverage-Fehler: Skill ID {} in skill_db.yml aber nicht in Factory registriert",
                    id.0
                );
                return false;
            }
        }
        true
    }

    /// Gibt die IDs aller Skills zurück, die in `yaml_ids` enthalten sind
    /// aber in der Factory fehlen (für detaillierte Coverage-Analyse).
    pub fn missing_ids<'a>(&'a self, yaml_ids: &'a [SkillId]) -> Vec<SkillId> {
        yaml_ids
            .iter()
            .filter(|id| !self.skills.contains_key(id))
            .copied()
            .collect()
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
    use rathena_db::static_db::skill_db::SkillId;

    fn test_entry(id: u16, name: &str) -> SkillDbEntry {
        SkillDbEntry {
            nameid: id,
            name: name.to_string(),
            desc: String::new(),
            range: [0; MAX_SKILL_LEVEL as usize],
            hit: 0,
            inf: 0,
            element: [0; MAX_SKILL_LEVEL as usize],
            nk: SkillNk::Nodamage,
            splash: [0; MAX_SKILL_LEVEL as usize],
            max: 1,
            num: [0; MAX_SKILL_LEVEL as usize],
            castcancel: false,
            cast_def_rate: 0,
            skill_type: 0,
            blewcount: [0; MAX_SKILL_LEVEL as usize],
            inf2: 0,
            maxcount: [0; MAX_SKILL_LEVEL as usize],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; MAX_SKILL_LEVEL as usize],
            unit_id: 0,
            unit_id2: 0,
            unit_layout_type: [0; MAX_SKILL_LEVEL as usize],
            unit_range: [0; MAX_SKILL_LEVEL as usize],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: [0; MAX_SKILL_LEVEL as usize],
            delay: [0; MAX_SKILL_LEVEL as usize],
            walkdelay: [0; MAX_SKILL_LEVEL as usize],
            upkeep_time: [0; MAX_SKILL_LEVEL as usize],
            upkeep_time2: [0; MAX_SKILL_LEVEL as usize],
            cooldown: [0; MAX_SKILL_LEVEL as usize],
            require: SkillRequire::default(),
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: 0,
        }
    }

    #[test]
    fn test_factory_new_is_empty() {
        let factory = SkillFactory::new();
        assert_eq!(factory.len(), 0);
        assert!(factory.is_empty());
    }

    #[test]
    fn test_register_and_get() {
        let mut factory = SkillFactory::new();
        let entry = test_entry(1, "NV_BASIC");
        let id = SkillId(1);

        assert!(factory.register(entry));
        assert_eq!(factory.len(), 1);
        assert!(!factory.is_empty());

        let retrieved = factory.get(id);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "NV_BASIC");
    }

    #[test]
    fn test_register_duplicate_rejected() {
        let mut factory = SkillFactory::new();
        let entry = test_entry(1, "NV_BASIC");

        assert!(factory.register(entry.clone()));
        assert!(!factory.register(entry)); // Duplicate
        assert_eq!(factory.len(), 1);
    }

    #[test]
    fn test_get_nonexistent() {
        let factory = SkillFactory::new();
        assert!(factory.get(SkillId(999)).is_none());
    }

    #[test]
    fn test_entries_iterator() {
        let mut factory = SkillFactory::new();
        factory.register(test_entry(1, "A"));
        factory.register(test_entry(2, "B"));

        let mut ids: Vec<u32> = factory.entries().map(|(id, _)| id.0).collect();
        ids.sort();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn test_next_group_id() {
        let mut factory = SkillFactory::new();
        assert_eq!(factory.next_group_id(), 1);
        assert_eq!(factory.next_group_id(), 2);
        assert_eq!(factory.next_group_id(), 3);
    }

    #[test]
    fn test_is_attack_skill() {
        let mut factory = SkillFactory::new();
        let mut entry = test_entry(1, "ATTACK");
        entry.inf = SkillInf::ATTACK.bits();
        factory.register(entry);

        assert!(factory.is_attack_skill(SkillId(1)));
        assert!(!factory.is_attack_skill(SkillId(999)));
    }

    #[test]
    fn test_is_ground_skill() {
        let mut factory = SkillFactory::new();
        let mut entry = test_entry(2, "GROUND");
        entry.inf = SkillInf::GROUND.bits();
        factory.register(entry);

        assert!(factory.is_ground_skill(SkillId(2)));
        assert!(!factory.is_ground_skill(SkillId(999)));
    }

    #[test]
    fn test_is_self_skill() {
        let mut factory = SkillFactory::new();
        let mut entry = test_entry(3, "SELF");
        entry.inf = SkillInf::SELF.bits();
        factory.register(entry);

        assert!(factory.is_self_skill(SkillId(3)));
        assert!(!factory.is_self_skill(SkillId(999)));
    }

    #[test]
    fn test_get_cast_time() {
        let mut factory = SkillFactory::new();
        let mut entry = test_entry(1, "CAST");
        entry.cast[0] = 1000;
        entry.cast[1] = 800;
        factory.register(entry);

        assert_eq!(factory.get_cast_time(SkillId(1), 0), Some(1000));
        assert_eq!(factory.get_cast_time(SkillId(1), 1), Some(800));
        assert_eq!(factory.get_cast_time(SkillId(1), 12), Some(0)); // Level 12 existiert im Array
        assert_eq!(factory.get_cast_time(SkillId(999), 0), None); // Unknown skill
    }

    #[test]
    fn test_get_range() {
        let mut factory = SkillFactory::new();
        let mut entry = test_entry(1, "RANGE");
        entry.range[0] = 5;
        entry.range[1] = 10;
        factory.register(entry);

        assert_eq!(factory.get_range(SkillId(1), 0), Some(5));
        assert_eq!(factory.get_range(SkillId(1), 1), Some(10));
        assert_eq!(factory.get_range(SkillId(1), 12), Some(0)); // Level 12 existiert im Array
    }

    #[test]
    fn test_coverage_check_all_present() {
        let mut factory = SkillFactory::new();
        factory.register(test_entry(1, "A"));
        factory.register(test_entry(2, "B"));

        let yaml_ids = vec![SkillId(1), SkillId(2)];
        assert!(factory.coverage_check(&yaml_ids));
    }

    #[test]
    fn test_coverage_check_missing() {
        let mut factory = SkillFactory::new();
        factory.register(test_entry(1, "A"));

        let yaml_ids = vec![SkillId(1), SkillId(2), SkillId(3)];
        assert!(!factory.coverage_check(&yaml_ids));
    }

    #[test]
    fn test_missing_ids() {
        let mut factory = SkillFactory::new();
        factory.register(test_entry(1, "A"));

        let yaml_ids = vec![SkillId(1), SkillId(2), SkillId(3)];
        let missing = factory.missing_ids(&yaml_ids);
        assert_eq!(missing.len(), 2);
        assert!(missing.contains(&SkillId(2)));
        assert!(missing.contains(&SkillId(3)));
    }

    #[test]
    fn test_coverage_check_empty() {
        let factory = SkillFactory::new();
        assert!(factory.coverage_check(&[]));
    }

    #[test]
    fn test_skill_inf_bitflags() {
        let inf = SkillInf::ATTACK | SkillInf::GROUND;
        assert!(inf.contains(SkillInf::ATTACK));
        assert!(inf.contains(SkillInf::GROUND));
        assert!(!inf.contains(SkillInf::SELF));
    }

    #[test]
    fn test_skill_inf2_bitflags() {
        let inf2 = SkillInf2::ISNPC | SkillInf2::ISTRAP;
        assert!(inf2.contains(SkillInf2::ISNPC));
        assert!(inf2.contains(SkillInf2::ISTRAP));
        assert!(!inf2.contains(SkillInf2::ISGUILD));
    }

    #[test]
    fn test_skill_nk_serialization() {
        assert_eq!(serde_json::to_string(&SkillNk::Critical).unwrap(), "\"Critical\"");
        assert_eq!(serde_json::to_string(&SkillNk::Nodamage).unwrap(), "\"Nodamage\"");
    }

    #[test]
    fn test_skill_cast_type_serialization() {
        assert_eq!(serde_json::to_string(&SkillCastType::Ground).unwrap(), "\"Ground\"");
    }

    #[test]
    fn test_skill_require_flag_bitflags() {
        let flags = SkillRequireFlag::HPCOST | SkillRequireFlag::SPCOST | SkillRequireFlag::ZENYCOST;
        assert!(flags.contains(SkillRequireFlag::HPCOST));
        assert!(flags.contains(SkillRequireFlag::SPCOST));
        assert!(flags.contains(SkillRequireFlag::ZENYCOST));
        assert!(!flags.contains(SkillRequireFlag::WEAPON));
    }

    #[test]
    fn test_skill_unit_flag_bitflags() {
        let flags = SkillUnitFlag::NOPC | SkillUnitFlag::NOMOB;
        assert!(flags.contains(SkillUnitFlag::NOPC));
        assert!(flags.contains(SkillUnitFlag::NOMOB));
        assert!(!flags.contains(SkillUnitFlag::DANCE));
    }

    #[test]
    fn test_skill_require_state_serialization() {
        assert_eq!(serde_json::to_string(&SkillRequireState::Riding).unwrap(), "\"Riding\"");
        assert_eq!(serde_json::to_string(&SkillRequireState::None).unwrap(), "\"None\"");
    }

    #[test]
    fn test_skill_condition_default() {
        let cond = SkillCondition::default();
        assert_eq!(cond.hp, 0);
        assert_eq!(cond.sp, 0);
        assert_eq!(cond.zeny, 0);
        assert_eq!(cond.itemid, [0; 10]);
        assert_eq!(cond.amount, [0; 10]);
        assert!(cond.eq_item.is_empty());
        assert!(cond.status.is_empty());
    }

    #[test]
    fn test_skill_require_default() {
        let req = SkillRequire::default();
        assert_eq!(req.hp, [0; MAX_SKILL_LEVEL as usize]);
        assert_eq!(req.sp, [0; MAX_SKILL_LEVEL as usize]);
        assert_eq!(req.zeny, [0; MAX_SKILL_LEVEL as usize]);
        assert!(req.eq_item.is_empty());
        assert!(req.status.is_empty());
        assert!(!req.itemid_level_dependent);
    }

    #[test]
    fn test_skill_db_entry_clone() {
        let entry = test_entry(42, "CLONE_TEST");
        let cloned = entry.clone();
        assert_eq!(cloned.nameid, 42);
        assert_eq!(cloned.name, "CLONE_TEST");
    }

    #[test]
    fn test_timerskill_default_fields() {
        let ts = Timerskill {
            timer: 1,
            src_id: 10,
            target_id: 20,
            map: 5,
            x: 100,
            y: 200,
            skill_id: 1,
            skill_lv: 5,
            r#type: 0,
            flag: 0,
        };
        assert_eq!(ts.src_id, 10);
        assert_eq!(ts.target_id, 20);
        assert_eq!(ts.skill_id, 1);
        assert_eq!(ts.skill_lv, 5);
    }

    #[test]
    fn test_skill_unit_group_default_fields() {
        let group = SkillUnitGroup {
            src_id: 1,
            party_id: 0,
            guild_id: 0,
            bg_id: 0,
            map: 5,
            target_flag: 0,
            bl_flag: 0,
            tick: 1000,
            limit: 60000,
            interval: 1000,
            skill_id: 1,
            skill_lv: 1,
            val1: 0,
            val2: 0,
            val3: 0,
            unit_id: 0,
            group_id: 1,
            link_group_id: 0,
            unit_count: 1,
            alive_count: 1,
            item_id: 0,
        };
        assert_eq!(group.src_id, 1);
        assert_eq!(group.skill_id, 1);
        assert_eq!(group.unit_count, 1);
    }

    #[test]
    fn test_skill_unit_default_fields() {
        let unit = SkillUnit {
            group_id: 1,
            limit: 60000,
            val1: 0,
            val2: 0,
            range: 5,
            alive: true,
            hidden: false,
        };
        assert!(unit.alive);
        assert!(!unit.hidden);
        assert_eq!(unit.range, 5);
    }

    #[test]
    fn test_constants() {
        assert_eq!(MAX_SKILL_LEVEL, 13);
        assert_eq!(MOB_SKILL_INTERVAL_MS, 1000);
        assert_eq!(TIMERSKILL_INTERVAL_MS, 150);
        assert_eq!(MAX_SKILL_TIMERSKILLS, 50);
        assert_eq!(SECURITY_CASTTIME_MS, 100);
    }

    #[test]
    fn test_register_many_skills() {
        let mut factory = SkillFactory::new();
        for i in 1..=100 {
            factory.register(test_entry(u16::try_from(i).unwrap_or(0), &format!("SKILL_{}", i)));
        }
        assert_eq!(factory.len(), 100);
        for i in 1..=100u32 {
            assert!(factory.get(SkillId(i)).is_some());
        }
    }

    #[test]
    fn test_skill_inf_serialization() {
        let json = serde_json::to_string(&SkillInf::ATTACK).unwrap();
        let deserialized: SkillInf = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, SkillInf::ATTACK);
    }

    #[test]
    fn test_skill_inf2_serialization() {
        let json = serde_json::to_string(&SkillInf2::ISGUILD).unwrap();
        let deserialized: SkillInf2 = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, SkillInf2::ISGUILD);
    }
}
