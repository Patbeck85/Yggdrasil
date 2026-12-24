//! Zählt die aktiven Skill-Einträge in den echten rAthena YAML-Datenbanken
//! (`vendor/rathena-ref/db/re/skill_db.yml` und `pre-re/skill_db.yml`).
//! Belegt, dass `rathena-db` die eigentlichen Skill-Einträge lädt – nicht nur
//! den 151-Zeilen-Import-Header im Root.

use rathena_db::static_db::skill_db::SkillId;
use rathena_db::yaml_loader::{YamlDb, YamlDbConfig};
use std::path::PathBuf;

fn vendor_db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rathena-ref/db")
}

/// Lädt eine einzelne Skill-DB-Layer und gibt die Anzahl der Einträge zurück.
fn count_skill_entries(layer: &str) -> usize {
    let config = YamlDbConfig::new(vendor_db_root()).with_layers(vec![layer.to_string()]);
    let db: YamlDb<SkillId> = YamlDb::load_named(config, "skill_db.yml")
        .unwrap_or_else(|e| panic!("Konnte {layer}/skill_db.yml nicht laden: {e}"));
    db.len()
}

#[test]
fn skill_db_re_loads_all_active_entries() {
    let re = count_skill_entries("re");
    println!("RE skill_db.yml: {re} aktive Skill-Einträge");
    assert!(re > 1500, "RE skill_db sollte ueber 1.500 Einträge haben, hatte {re}");
}

#[test]
fn skill_db_prer_loads_all_active_entries() {
    let prer = count_skill_entries("pre-re");
    println!("pre-re skill_db.yml: {prer} aktive Skill-Einträge");
    assert!(
        prer > 1100,
        "pre-re skill_db sollte ueber 1.100 Einträge haben, hatte {prer}"
    );
}

#[test]
fn skill_db_merged_loads_all_active_entries() {
    // Default-Layer: pre-re -> re -> import (spaetere Layer ueberschreiben fruehere)
    let config = YamlDbConfig::new(vendor_db_root());
    let db: YamlDb<SkillId> = YamlDb::load_named(config, "skill_db.yml")
        .unwrap_or_else(|e| panic!("Konnte gemergte skill_db nicht laden: {e}"));
    let merged = db.len();
    println!("Gemergte skill_db (pre-re + re + import): {merged} aktive Skill-Einträge");
    assert!(
        merged >= 1500,
        "Gemergte DB sollte mindestens die RE-Einträge abdecken, hatte {merged}"
    );
}
