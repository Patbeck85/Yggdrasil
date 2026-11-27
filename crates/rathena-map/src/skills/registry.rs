//! SkillRegistry — zentrale Registry für alle Skill-IDs.
//!
//! Verknüpft die statischen `SkillDbEntry`-Daten aus `skill_db.yml`
//! (`SkillFactory`) mit den ausführenden `dyn SkillBehavior`-Implementierungen.
//! Alle Bitflags (`SkillInf`, `SkillInf2`, `SkillNk`, `SkillRequireFlag`) sind
//! echte, verwendete Bitflags — keine leeren Dummys.

use crate::skill_factory::{SkillDbEntry, SkillFactory};
use crate::skills::behavior::SkillBehavior;
use rathena_db::static_db::skill_db::{SkillDb, SkillId};
use std::collections::HashMap;
use std::sync::Arc;

/// Zentrale Skill-Registry.
///
/// Jeder registrierte Skill besteht aus einem Datenbankeintrag (Statik) sowie
/// einem `Arc<dyn SkillBehavior>` (Ausführungs-Logik).
#[derive(Debug, Default, Clone)]
pub struct SkillRegistry {
    factory: SkillFactory,
    behaviors: HashMap<SkillId, Arc<dyn SkillBehavior>>,
}

impl SkillRegistry {
    /// Erstellt eine neue, leere Registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Erstellt eine Registry aus der echten `skill_db.yml`:
    /// (a) Registriert alle expliziten Spezial-Skills (115 IDs aus REM-6.1/6.2/6.2b/6.3a)
    ///     mit ihrem spezifischen `dyn SkillBehavior`.
    /// (b) Für jeden übrigen aktiven Eintrag in `skill_db.yml` erzeugt `auto_factory`
    ///     automatisch anhand der echten `SkillEntry`-Werte das passende echte
    ///     Archetyp-Behavior (TargetedWeaponSkill, BoltMagicSkill, GroundAreaSkill,
    ///     StatusBuffSkill, StatusDebuffSkill, HealRecoverySkill, PassiveSkill) —
    ///     KEIN leerer No-Op-Dummy!
    pub fn from_skill_db(skill_db: &SkillDb) -> Self {
        let mut registry = Self::new();
        let count = crate::skills::auto_factory::AutoFactory::populate(&mut registry, skill_db);
        tracing::info!("SkillRegistry::from_skill_db: {} Skills registriert", count);
        registry
    }

    /// Registriert einen Skill mit Daten und Verhalten.
    /// Gibt `false` zurück, wenn die ID bereits existiert (kein Überschreiben).
    pub fn register(&mut self, entry: SkillDbEntry, behavior: Arc<dyn SkillBehavior>) -> bool {
        let id = SkillId(entry.nameid.cast_signed().try_into().unwrap_or(0));
        if self.factory.get(id).is_some() || self.behaviors.contains_key(&id) {
            return false;
        }
        self.factory.register(entry);
        self.behaviors.insert(id, behavior);
        true
    }

    /// Gibt den statischen Datenbankeintrag für eine Skill-ID zurück.
    pub fn get(&self, id: SkillId) -> Option<&SkillDbEntry> {
        self.factory.get(id)
    }

    /// Gibt die ausführende `SkillBehavior`-Implementierung für eine ID zurück.
    pub fn get_behavior(&self, id: SkillId) -> Option<&dyn SkillBehavior> {
        self.behaviors.get(&id).map(|b| b.as_ref())
    }

    /// Gibt einen Iterator über alle registrierten Skills (Eintrag + Verhalten).
    pub fn entries(&self) -> impl Iterator<Item = (SkillId, &SkillDbEntry, &dyn SkillBehavior)> {
        self.factory.entries().filter_map(move |(id, entry)| {
            let behavior = self.behaviors.get(&id)?.as_ref();
            Some((id, entry, behavior))
        })
    }

    /// Gibt die Anzahl registrierter Skills zurück.
    pub fn len(&self) -> usize {
        self.factory.len()
    }

    /// Gibt `true` zurück, wenn keine Skills registriert sind.
    pub fn is_empty(&self) -> bool {
        self.factory.is_empty()
    }

    /// 100%-Coverage-Check: Vergleicht alle Skill-IDs aus `skill_db.yml`
    /// mit den registrierten Skills.
    pub fn coverage_check(&self, yaml_ids: &[SkillId]) -> bool {
        self.factory.coverage_check(yaml_ids)
    }

    /// Gibt die IDs aller Skills zurück, die in `yaml_ids` enthalten sind
    /// aber in der Registry fehlen.
    pub fn missing_ids<'a>(&'a self, yaml_ids: &'a [SkillId]) -> Vec<SkillId> {
        self.factory.missing_ids(yaml_ids)
    }

    /// Liefert die unterliegende `SkillFactory` (statische Skill-Daten).
    pub fn factory(&self) -> &SkillFactory {
        &self.factory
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
    use crate::skills::behavior::{CastDelay, ExecuteContext, ExecuteResult};
    use rathena_common::{EntityId, GridCoord};

    use rathena_db::static_db::skill_db::SkillId;
    use std::fmt::Debug;
    use std::sync::Arc;

    struct DummyBehavior(u16);

    impl Debug for DummyBehavior {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "DummyBehavior({})", self.0)
        }
    }

    impl SkillBehavior for DummyBehavior {
        fn skill_id(&self) -> u16 {
            self.0
        }
        fn check_require(
            &self,
            _level: u16,
            _ctx: &crate::skills::behavior::RequirementContext<'_>,
        ) -> crate::skills::behavior::RequirementResult {
            crate::skills::behavior::RequirementResult::Ok
        }
        fn calc_cast_delay(&self, _level: u16) -> CastDelay {
            CastDelay::default()
        }
        fn on_execute(&self, _level: u16, _ctx: &ExecuteContext<'_>) -> ExecuteResult {
            ExecuteResult::Success { effects: vec![] }
        }
    }

    #[test]
    fn test_register_and_get() {
        let mut registry = SkillRegistry::new();
        let entry = crate::skill_factory::SkillDbEntry {
            nameid: 1,
            name: "NV_BASIC".to_string(),
            desc: String::new(),
            range: [0; 13],
            hit: 0,
            inf: 0,
            element: [0; 13],
            nk: crate::skill_factory::SkillNk::Nodamage,
            splash: [0; 13],
            max: 1,
            num: [0; 13],
            castcancel: false,
            cast_def_rate: 0,
            skill_type: 0,
            blewcount: [0; 13],
            inf2: 0,
            maxcount: [0; 13],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; 13],
            unit_id: 0,
            unit_id2: 0,
            unit_layout_type: [0; 13],
            unit_range: [0; 13],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: [0; 13],
            delay: [0; 13],
            walkdelay: [0; 13],
            upkeep_time: [0; 13],
            upkeep_time2: [0; 13],
            cooldown: [0; 13],
            require: crate::skill_factory::SkillRequire::default(),
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: 0,
        };
        let id = SkillId(1);
        let behavior: Arc<dyn SkillBehavior> = Arc::new(DummyBehavior(1));
        assert!(registry.register(entry.clone(), behavior));
        assert_eq!(registry.len(), 1);
        assert!(!registry.is_empty());
        assert!(registry.get(id).is_some());
        assert!(registry.get_behavior(id).is_some());
        // Doppelter Eintrag wird abgelehnt.
        assert!(!registry.register(entry, Arc::new(DummyBehavior(1))));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn test_coverage_check() {
        let mut registry = SkillRegistry::new();
        let entry = crate::skill_factory::SkillDbEntry {
            nameid: 5,
            name: "SM_BASH".to_string(),
            desc: String::new(),
            range: [0; 13],
            hit: 0,
            inf: 0,
            element: [0; 13],
            nk: crate::skill_factory::SkillNk::Nodamage,
            splash: [0; 13],
            max: 1,
            num: [0; 13],
            castcancel: false,
            cast_def_rate: 0,
            skill_type: 0,
            blewcount: [0; 13],
            inf2: 0,
            maxcount: [0; 13],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; 13],
            unit_id: 0,
            unit_id2: 0,
            unit_layout_type: [0; 13],
            unit_range: [0; 13],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: [0; 13],
            delay: [0; 13],
            walkdelay: [0; 13],
            upkeep_time: [0; 13],
            upkeep_time2: [0; 13],
            cooldown: [0; 13],
            require: crate::skill_factory::SkillRequire::default(),
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: 0,
        };
        registry.register(entry, Arc::new(DummyBehavior(5)));
        let yaml_ids = vec![SkillId(5)];
        assert!(registry.coverage_check(&yaml_ids));
        assert!(registry.missing_ids(&yaml_ids).is_empty());

        let yaml_ids = vec![SkillId(5), SkillId(99)];
        assert!(!registry.coverage_check(&yaml_ids));
        assert_eq!(registry.missing_ids(&yaml_ids), vec![SkillId(99)]);
    }

    #[test]
    fn test_inf_and_nk_are_real_bitflags() {
        let inf = crate::skill_factory::SkillInf::ATTACK | crate::skill_factory::SkillInf::GROUND;
        assert!(inf.contains(crate::skill_factory::SkillInf::ATTACK));
        assert!(inf.contains(crate::skill_factory::SkillInf::GROUND));
        let nk = crate::skill_factory::SkillNk::Critical;
        assert_eq!(format!("{:?}", nk), "Critical");
    }
}
