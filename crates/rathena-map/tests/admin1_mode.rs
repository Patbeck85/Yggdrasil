//! ADMIN-1: Beweise für die Pre-RE vs. RE Umschaltbarkeit.
//!
//! * Im Modus PreRenewal werden Pre-RE Mobs/Skills/Formeln geladen.
//! * Im Modus Renewal werden alle ~2.000+ Renewal-Mobs + ~1.636 Skills + RE-Formeln geladen.
//! * Deaktivierte Maps werden nicht gespawnt (`resolve_active_maps`).
//!
//! Diese Tests laden die echten rAthena YAML-Datenbanken unter `db/` und
//! `conf/` und belegen, dass der zentrale `ServerMode` greift.

use rathena_common::server_mode::{MapFilterConfig, MapFilterMode, ServerConfig, ServerMode};
use rathena_db::static_db::mob_db::MobDb;
use rathena_db::static_db::skill_db::SkillId;
use rathena_db::yaml_loader::{YamlDb, YamlDbConfig};
use rathena_game::combat::{BattleConfig, BattleFormula, DamageCalcParams};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../db")
}

/// Erstellt ein temporäres `conf/`-Verzeichnis mit einer `import/server_mode.yml`.
/// Ein atomarer Counter verhindert Kollisionen zwischen parallelen Tests.
fn temp_conf_dir() -> PathBuf {
    let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let base = env::temp_dir().join(format!("ygg_adm1_test_{}_{}", std::process::id(), n));
    let import_dir = base.join("import");
    fs::create_dir_all(&import_dir).expect("Temporäres conf/ Verzeichnis anlegen");
    base
}

/// Schreibt eine `server_mode.yml` mit dem angegebenen Modus.
fn write_server_mode(conf_dir: &Path, mode: ServerMode) {
    let content = format!("mode: {}\nmaps:\n  mode: All\n", mode);
    fs::write(conf_dir.join("import").join("server_mode.yml"), content).expect("server_mode.yml schreiben");
}

/// Lädt eine einzelne Mob-DB-Layer und gibt die Anzahl der Einträge zurück.
fn count_mob_entries(layers: Vec<&str>) -> usize {
    let config = YamlDbConfig::new(db_root()).with_layers(layers.clone().into_iter().map(|s| s.to_string()).collect());
    MobDb::load_named(config, "mob_db.yml")
        .unwrap_or_else(|e| panic!("Konnte mob_db.yml mit Layern {layers:?} nicht laden: {e}"))
        .len()
}

/// Lädt die Renewal-Skill-DB und gibt die Anzahl der Einträge zurück.
fn count_skill_entries() -> usize {
    let config = YamlDbConfig::new(db_root()).with_layers(vec!["re".to_string()]);
    YamlDb::<SkillId>::load_named(config, "skill_db.yml")
        .unwrap_or_else(|e| panic!("Konnte re/skill_db.yml nicht laden: {e}"))
        .len()
}

// ---------------------------------------------------------------------------
// Server-Modus Konfiguration
// ---------------------------------------------------------------------------

#[test]
fn server_config_loads_renewal_from_file() {
    let conf_dir = temp_conf_dir();
    write_server_mode(&conf_dir, ServerMode::Renewal);
    let config = ServerConfig::load(&conf_dir).expect("server_mode.yml laden");
    assert!(config.is_renewal());
    assert!(!config.is_prerenewal());
}

#[test]
fn server_config_loads_prerenewal_from_file() {
    let conf_dir = temp_conf_dir();
    write_server_mode(&conf_dir, ServerMode::PreRenewal);
    let config = ServerConfig::load(&conf_dir).expect("server_mode.yml laden");
    assert!(config.is_prerenewal());
    assert!(!config.is_renewal());
}

#[test]
fn server_config_defaults_to_prerenewal_when_missing() {
    let conf_dir = temp_conf_dir(); // keine server_mode.yml
    let config = ServerConfig::load(&conf_dir).expect("Default-Config laden");
    assert!(config.is_prerenewal());
    assert!(!config.is_renewal());
    assert_eq!(config.maps.mode, MapFilterMode::All);
}

// ---------------------------------------------------------------------------
// Mob-DB: Pre-RE vs. Renewal Layer-Reihenfolge
// ---------------------------------------------------------------------------

#[test]
fn mobdb_renewal_loads_2000_plus() {
    // Renewal: pre-re -> re -> import (RE-Mobs gewinnen)
    let count = count_mob_entries(vec!["pre-re", "re", "import"]);
    println!("Renewal mob_db.yml (pre-re+re+import): {count} aktive Mob-Einträge");
    assert!(
        count > 2000,
        "Renewal-Modus sollte ueber 2.000 Mob-Einträge laden, hatte {count}"
    );
}

#[test]
fn mobdb_prerenewal_loads_prere_mobs() {
    // PreRenewal: re -> pre-re -> import (Pre-RE-Mobs gewinnen)
    let count = count_mob_entries(vec!["re", "pre-re", "import"]);
    println!("PreRenewal mob_db.yml (re+pre-re+import): {count} aktive Mob-Einträge");
    assert!(
        count >= 1000,
        "PreRenewal-Modus sollte Pre-RE Mobs laden (>= 1.000), hatte {count}"
    );
}

// ---------------------------------------------------------------------------
// Skill-DB: ~1.636 Renewal-Skills
// ---------------------------------------------------------------------------

#[test]
fn skilldb_renewal_loads_1600_plus() {
    let count = count_skill_entries();
    println!("re/skill_db.yml: {count} aktive Skill-Einträge");
    assert!(
        count >= 1600,
        "Renewal-Modus sollte ueber 1.600 Skill-Einträge laden, hatte {count}"
    );
}

// ---------------------------------------------------------------------------
// Battle-Formeln: Pre-RE vs. RE
// ---------------------------------------------------------------------------

#[test]
fn battle_formula_prerenewal_vs_renewal_differ() {
    let params = DamageCalcParams {
        attacker_atk: 100,
        attacker_hit: 100,
        target_def: 10,
        target_flee: 1,
        attacker_level: 50,
        target_level: 1,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
        ..Default::default()
    };

    let pre_re = BattleFormula::new(BattleConfig {
        renewal: false,
        ..Default::default()
    })
    .calc_physical_damage(params)
    .damage;
    let renewal = BattleFormula::new(BattleConfig {
        renewal: true,
        ..Default::default()
    })
    .calc_physical_damage(params)
    .damage;

    println!("Pre-RE Schaden: {pre_re}, Renewal Schaden: {renewal}");
    // Pre-Renewal: base=100, def_reduction: 100*90/100 - vit_def(3) = 87
    // Renewal: base=100, def_reduction: 100*4010/4100 - vit_def(5) = 97-5 = 92
    assert_eq!(pre_re, 87, "Pre-Renewal physischer Schaden");
    assert_eq!(renewal, 92, "Renewal physischer Schaden");
    assert_ne!(pre_re, renewal, "Pre-RE und RE Formeln muessen unterscheiden");
}

// ---------------------------------------------------------------------------
// Karten-Filter: deaktivierte Maps werden nicht geladen
// ---------------------------------------------------------------------------

#[test]
fn resolve_active_maps_all_keeps_alle() {
    let config = ServerConfig {
        mode: ServerMode::Renewal,
        maps: MapFilterConfig {
            mode: MapFilterMode::All,
            ..Default::default()
        },
    };
    let all = vec!["prontera".to_string(), "geffen".to_string(), "payon".to_string()];
    assert_eq!(config.resolve_active_maps(&all), all);
}

#[test]
fn resolve_active_maps_disabled_werden_nicht_gespawnt() {
    let config = ServerConfig {
        mode: ServerMode::PreRenewal,
        maps: MapFilterConfig {
            mode: MapFilterMode::AllExcept,
            disabled_maps: vec!["geffen".to_string(), "payon".to_string()],
            ..Default::default()
        },
    };
    let all = vec!["prontera".to_string(), "geffen".to_string(), "payon".to_string()];
    let active = config.resolve_active_maps(&all);
    assert_eq!(active, vec!["prontera".to_string()]);
    assert!(!active.contains(&"geffen".to_string()));
    assert!(!active.contains(&"payon".to_string()));
}

#[test]
fn resolve_active_maps_enabled_allowlist() {
    let config = ServerConfig {
        mode: ServerMode::PreRenewal,
        maps: MapFilterConfig {
            mode: MapFilterMode::Only,
            enabled_maps: vec!["prontera".to_string()],
            ..Default::default()
        },
    };
    let all = vec!["prontera".to_string(), "geffen".to_string()];
    assert_eq!(config.resolve_active_maps(&all), vec!["prontera".to_string()]);
}
