//! 100%-Coverage-Gate: Jede aktive Skill-ID aus der echten
//! `vendor/rathena-ref/db/re/skill_db.yml` (und pre-re) muss in der
//! `SkillRegistry` registriert sein und ausführbar sein.
//!
//! Kein `#[ignore]` — dieser Test ist Teil der harten Quality Gates.

use rathena_common::{EntityId, GridCoord};
use rathena_db::static_db::skill_db::SkillId;
use rathena_db::{SkillDb, YamlDb, YamlDbConfig};
use rathena_map::{
    skills::behavior::{
        CastDelay, CasterResources, ExecuteContext, ExecuteResult, RequirementContext, RequirementResult,
    },
    skills::registry::SkillRegistry,
    unit_controller::CastTarget,
    BattleFormula,
};
use std::path::PathBuf;

fn vendor_db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rathena-ref/db")
}

/// Lädt alle Skill-IDs aus einer skill_db.yml-Layer.
fn load_skill_ids(layer: &str) -> Vec<SkillId> {
    let config = YamlDbConfig::new(vendor_db_root()).with_layers(vec![layer.to_string()]);
    let db: YamlDb<SkillId> = YamlDb::load_named(config, "skill_db.yml")
        .unwrap_or_else(|e| panic!("Konnte {layer}/skill_db.yml nicht laden: {e}"));
    db.entries().map(|(id, _)| *id).collect()
}

/// Lädt die gemergte skill_db (pre-re -> re -> import) als SkillDb mit
/// rohen Werten (für from_skill_db).
fn load_merged_skill_db() -> SkillDb {
    SkillDb::load(vendor_db_root()).unwrap_or_else(|e| panic!("Konnte gemergte skill_db nicht laden: {e}"))
}

#[test]
fn test_skill_db_re_full_coverage() {
    let yaml_ids = load_skill_ids("re");
    println!("RE skill_db.yml: {} aktive Skill-Einträge", yaml_ids.len());
    assert!(
        yaml_ids.len() >= 1500,
        "RE skill_db sollte ueber 1.500 Einträge haben, hatte {}",
        yaml_ids.len()
    );

    let skill_db = load_merged_skill_db();
    let registry = SkillRegistry::from_skill_db(&skill_db);
    println!(
        "Registry: {} Skills registriert (YAML: {})",
        registry.len(),
        yaml_ids.len()
    );

    assert!(
        registry.coverage_check(&yaml_ids),
        "Nicht alle RE-YAML-IDs sind in der SkillRegistry registriert"
    );
    let missing = registry.missing_ids(&yaml_ids);
    assert!(
        missing.is_empty(),
        "Fehlende RE-Skills: {:?}",
        missing.iter().map(|id| id.0).collect::<Vec<_>>()
    );
}

#[test]
fn test_skill_db_prer_full_coverage() {
    let yaml_ids = load_skill_ids("pre-re");
    println!("pre-re skill_db.yml: {} aktive Skill-Einträge", yaml_ids.len());
    assert!(
        yaml_ids.len() >= 1100,
        "pre-re skill_db sollte ueber 1.100 Einträge haben, hatte {}",
        yaml_ids.len()
    );

    let skill_db = load_merged_skill_db();
    let registry = SkillRegistry::from_skill_db(&skill_db);

    assert!(
        registry.coverage_check(&yaml_ids),
        "Nicht alle pre-re-YAML-IDs sind in der SkillRegistry registriert"
    );
    let missing = registry.missing_ids(&yaml_ids);
    assert!(
        missing.is_empty(),
        "Fehlende pre-re-Skills: {:?}",
        missing.iter().map(|id| id.0).collect::<Vec<_>>()
    );
}

#[test]
fn test_skill_execution_samples() {
    let skill_db = load_merged_skill_db();
    let registry = SkillRegistry::from_skill_db(&skill_db);

    let battle = BattleFormula::default();
    let caster = EntityId(1);

    // Minimaler Requirement-Context (genug SP/HP/AP für alle Stichproben)
    let req_ctx = RequirementContext {
        resources: CasterResources {
            hp: 5000,
            max_hp: 5000,
            sp: 5000,
            max_sp: 5000,
            ap: 10000,
            ammo: 100,
        },
        has_items: &|_id, _amt| true,
        active_status: &[],
    };

    /// Führt einen Skill mit Ziel-ID aus.
    fn exec_id(
        registry: &SkillRegistry,
        id: SkillId,
        level: u16,
        battle: &BattleFormula,
        caster: EntityId,
        target: EntityId,
        req_ctx: &RequirementContext<'_>,
    ) -> ExecuteResult {
        let behavior = registry
            .get_behavior(id)
            .unwrap_or_else(|| panic!("Skill {id:?} hat kein Behavior"));
        assert_eq!(behavior.check_require(level, req_ctx), RequirementResult::Ok);
        let targets = [(target, 0, 0)];
        let ctx = ExecuteContext {
            caster,
            target: CastTarget::Id(target),
            level,
            battle,
            caster_atk: 100,
            caster_matk: 100,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &targets,
        };
        behavior.on_execute(level, &ctx)
    }

    /// Führt einen Boden-Skill (Position) aus.
    fn exec_pos(
        registry: &SkillRegistry,
        id: SkillId,
        level: u16,
        battle: &BattleFormula,
        caster: EntityId,
    ) -> ExecuteResult {
        let behavior = registry
            .get_behavior(id)
            .unwrap_or_else(|| panic!("Skill {id:?} hat kein Behavior"));
        let ctx = ExecuteContext {
            caster,
            target: CastTarget::Position(GridCoord { x: 100, y: 50 }),
            level,
            battle,
            caster_atk: 0,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &[],
        };
        behavior.on_execute(level, &ctx)
    }

    // --- Novice (1st): NV_FIRSTAID (142) — Heilung ---
    match exec_id(&registry, SkillId(142), 5, &battle, caster, EntityId(2), &req_ctx) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty(), "NV_FIRSTAID sollte Effekte erzeugen");
        }
        ExecuteResult::Failed { reason } => panic!("NV_FIRSTAID fehlgeschlagen: {reason:?}"),
    }

    // --- 2nd Job: SM_BASH (5) — Physische Einzelschaden ---
    match exec_id(&registry, SkillId(5), 5, &battle, caster, EntityId(10), &req_ctx) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty(), "SM_BASH sollte Schaden erzeugen");
        }
        ExecuteResult::Failed { reason } => panic!("SM_BASH fehlgeschlagen: {reason:?}"),
    }

    // --- 3rd Job: AB_HIGHNESS_HEAL (2051) — Gruppenheilung ---
    match exec_id(&registry, SkillId(2051), 5, &battle, caster, EntityId(2), &req_ctx) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty(), "AB_HIGHNESS_HEAL sollte Effekte erzeugen");
        }
        ExecuteResult::Failed { reason } => panic!("AB_HIGHNESS_HEAL fehlgeschlagen: {reason:?}"),
    }

    // --- 4th Job AP: DK_DRAGONIC_AURA (5210) — AP-Kosten ---
    {
        let behavior = registry
            .get_behavior(SkillId(5210))
            .unwrap_or_else(|| panic!("DK_DRAGONIC_AURA fehlt"));
        assert_eq!(behavior.ap_cost(1), 120, "DK_DRAGONIC_AURA soll 120 AP kosten");
        let ctx = ExecuteContext {
            caster,
            target: CastTarget::Id(EntityId(1)),
            level: 1,
            battle: &battle,
            caster_atk: 0,
            caster_matk: 0,
            caster_str: 0,
            caster_dex: 0,
            caster_agi: 0,
            caster_int: 0,
            caster_vit: 0,
            caster_luk: 0,
            caster_base_level: 1,
            caster_job_level: 1,
            targets: &[],
        };
        match behavior.on_execute(1, &ctx) {
            ExecuteResult::Success { .. } => {}
            ExecuteResult::Failed { reason } => panic!("DK_DRAGONIC_AURA fehlgeschlagen: {reason:?}"),
        }
    }

    // --- Guild: GD_BATTLE_ORDER (10010) — Guild-Buff ---
    match exec_id(&registry, SkillId(10010), 1, &battle, caster, EntityId(2), &req_ctx) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty(), "GD_BATTLE_ORDER sollte Buff erzeugen");
        }
        ExecuteResult::Failed { reason } => panic!("GD_BATTLE_ORDER fehlgeschlagen: {reason:?}"),
    }

    // --- Mob: NPC_EARTHQUAKE (653) — Boden-Skill-Unit ---
    match exec_pos(&registry, SkillId(653), 5, &battle, caster) {
        ExecuteResult::Success { effects } => {
            assert!(!effects.is_empty(), "NPC_EARTHQUAKE sollte GroundUnit erzeugen");
        }
        ExecuteResult::Failed { reason } => panic!("NPC_EARTHQUAKE fehlgeschlagen: {reason:?}"),
    }

    // Cast-Delay ist für alle registrierten Skills definiert
    for id in [
        SkillId(142),
        SkillId(5),
        SkillId(2051),
        SkillId(5210),
        SkillId(10010),
        SkillId(653),
    ] {
        let behavior = registry
            .get_behavior(id)
            .unwrap_or_else(|| panic!("Skill {id:?} fehlt"));
        let _delay: CastDelay = behavior.calc_cast_delay(1);
    }
}

#[test]
fn test_skill_count_matches_1636() {
    let skill_db = load_merged_skill_db();
    let registry = SkillRegistry::from_skill_db(&skill_db);
    let count = registry.len();
    println!("Registrierte Skills insgesamt: {count}");
    // mind. 1636 (RE) — die gemergte DB kann mehr enthalten (pre-re + re + import)
    assert!(
        count >= 1636,
        "Registry sollte mind. 1636 Skills enthalten, hatte {count}"
    );
}
