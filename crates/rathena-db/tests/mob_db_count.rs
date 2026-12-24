//! Zählt die aktiven Mob-Einträge in der echten rAthena YAML-Datenbank
//! (`db/re/mob_db.yml`, EP172ALPHA).
//!
//! Belegt, dass `rathena-db` die eigentlichen Mob-Einträge lädt – inklusive
//! aller Renewal-Mobs – nachdem die „last key wins“-Deduplizierung doppelter
//! Mapping-Keys (z. B. `Body[2323].RaceGroups` mit doppeltem `EP172ALPHA`)
//! greift. Vor dem Fix wurde die gesamte `re`-Layer still uebersprungen
//! (serde_yaml `DuplicateKeyError` → Layer wird in `yaml_loader` verworfen).

use rathena_db::static_db::mob_db::MobDb;
use rathena_db::yaml_loader::YamlDbConfig;
use std::path::PathBuf;

fn db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../db")
}

/// Lädt die angegebene Mob-DB-Layer und gibt die Anzahl der Einträge zurück.
fn count_mob_entries(layer: &str) -> usize {
    let config = YamlDbConfig::new(db_root()).with_layers(vec![layer.to_string()]);
    MobDb::load_named(config, "mob_db.yml")
        .unwrap_or_else(|e| panic!("Konnte {layer}/mob_db.yml nicht laden: {e}"))
        .len()
}

/// Lädt die gemergte Mob-DB (Default-Layer: pre-re → re → import).
fn count_merged_mob_entries() -> usize {
    let config = YamlDbConfig::new(db_root());
    MobDb::load_named(config, "mob_db.yml")
        .unwrap_or_else(|e| panic!("Konnte gemergte mob_db nicht laden: {e}"))
        .len()
}

#[test]
fn mob_db_re_loads_all_active_entries() {
    let re = count_mob_entries("re");
    println!("RE mob_db.yml: {re} aktive Mob-Einträge");
    assert!(
        re > 2000,
        "RE mob_db.yml sollte ueber 2.000 aktive Mob-Einträge haben, hatte {re}"
    );
}

#[test]
fn mob_db_merged_loads_all_active_entries() {
    let merged = count_merged_mob_entries();
    println!("Gemergte mob_db (pre-re + re + import): {merged} aktive Mob-Einträge");
    assert!(
        merged > 2000,
        "Gemergte mob_db sollte ueber 2.000 aktive Mob-Einträge haben, hatte {merged}"
    );
}
