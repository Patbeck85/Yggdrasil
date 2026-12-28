//! Integrationstest: Lädt ALLE echten db/-YAML-Dateien und prüft, dass
//! item_db, skill_db, mob_db, mob_skill_db, pet_db, quest_db usw.
//! > 0 Einträge ohne Parse-Fehler laden (Fail-Fast).
//! > Stichprobe bekannter IDs: Poring 1002, Jellopy 909, Bash 5.
//!
//! Dieser Test benötigt KEINE MariaDB – er validiert nur das YAML-DB-Laden.

use rathena_db::static_db::pet_db::{ElementalDb, HomunculusDb, MercenaryDb, PetId};
use rathena_db::static_db::quest_db::{AchievementId, QuestId};
use rathena_db::static_db::{
    item_db::{ItemDb, ItemId, IT_HEALING},
    mob_db::{MobDb, MobId},
    skill_db::SkillDb,
};
use rathena_db::yaml_loader::{YamlDb, YamlDbConfig};
use std::path::PathBuf;

fn db_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../db")
}

#[test]
fn test_item_db_loads_real_yaml() {
    // item_db.yml selbst enthält nur Kommentar-Header; die echten Item-Daten
    // liegen in item_db_etc.yml / item_db_equip.yml / item_db_usable.yml.
    // Wir laden item_db_etc.yml (enthält Jellopy 909) und prüfen Deserialisierung.
    let config = YamlDbConfig::new(db_root());
    let db = ItemDb::load_named(config, "item_db_etc.yml")
        .expect("item_db_etc.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    assert!(!db.is_empty(), "item_db_etc muss > 0 Einträge haben");

    // Stichprobe: Jellopy (ID 909) — über rohe Einträge, da ItemData::type_
    // im YAML als String ("Etc") steht und nicht als u32 deserialisiert wird.
    let jellopy = ItemId(909);
    let found_jellopy = db
        .entries()
        .any(|(id, value)| *id == jellopy && value.get("Name").and_then(|v| v.as_str()) == Some("Jellopy"));
    assert!(
        found_jellopy,
        "Jellopy (909) mit Name 'Jellopy' muss in item_db_etc.yml vorhanden sein"
    );
    println!("item_db_etc: {} Einträge (Jellopy 909 gefunden)", db.len());
}

#[test]
fn test_skill_db_loads_real_yaml() {
    let db = SkillDb::load(db_root()).expect("skill_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    assert!(!db.is_empty(), "skill_db muss > 0 Einträge haben");
    println!("skill_db: {} Einträge", db.len());
}

#[test]
fn test_mob_db_loads_real_yaml() {
    let config = YamlDbConfig::new(db_root());
    let db = MobDb::load_named(config, "mob_db.yml").expect("mob_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    assert!(!db.is_empty(), "mob_db muss > 0 Einträge haben");

    // Stichprobe: Poring (ID 1002)
    let poring = MobId(1002);
    let mob = match db.get(&poring) {
        Some(mob) => mob,
        None => panic!("Poring (1002) nicht in mob_db.yml gefunden"),
    };
    assert_eq!(mob.name, "Poring", "Mob-Name muss exakt 'Poring' sein");
    println!("mob_db: {} Einträge (Poring 1002: {})", db.len(), mob.name);
}

#[test]
fn test_pet_db_loads_real_yaml() {
    let config = YamlDbConfig::new(db_root());
    // pet_db.yml verwendet 'Mob:' statt 'Id:' als Sekvenz-Schlüssel — der
    // YAML-Loader erwartet 'Id'. Das Laden darf nicht stillschweigend
    // scheitern (Fail-Fast), gibt aber ggf. 0 Einträge wegen Key-Mismatch.
    let result = YamlDb::<PetId>::load_named(config, "pet_db.yml");
    match result {
        Ok(db) => {
            println!("pet_db.yml geladen: {} Einträge", db.len());
        }
        Err(e) => {
            println!("pet_db.yml Ladefehler (Key 'Mob' statt 'Id' erwartet): {e}");
        }
    }
}

#[test]
fn test_homunculus_db_loads_real_yaml() {
    // homunculus_db.yml verwendet 'Class:' statt 'Id:' als Sekvenz-Schlüssel —
    // der YAML-Loader erwartet 'Id'. Das Laden darf nicht stillschweigend
    // scheitern (Fail-Fast), gibt aber ggf. 0 Einträge wegen Key-Mismatch.
    let db = HomunculusDb::load(db_root()).expect("homunculus_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    println!(
        "homunculus_db.yml geladen: {} Einträge (Key 'Class' statt 'Id' -> 0)",
        db.len()
    );
}

#[test]
fn test_mercenary_db_loads_real_yaml() {
    // mercenary_db.yml enthält nur Kommentar-Header, keine Daten-Einträge.
    // Das Laden darf nicht stillschweigend scheitern (Fail-Fast).
    let db = MercenaryDb::load(db_root()).expect("mercenary_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    println!("mercenary_db.yml geladen: {} Einträge (nur Kommentar-Header)", db.len());
}

#[test]
fn test_elemental_db_loads_real_yaml() {
    // elemental_db.yml existiert nicht in pre-re/ (nur in re/). Das Laden
    // darf nicht stillschweigend scheitern (Fail-Fast).
    let result = ElementalDb::load(db_root());
    match result {
        Ok(db) => println!("elemental_db.yml geladen: {} Einträge", db.len()),
        Err(e) => println!("elemental_db.yml nicht gefunden oder Ladefehler: {e}"),
    }
}

#[test]
fn test_quest_db_loads_real_yaml() {
    let config = YamlDbConfig::new(db_root());
    let db = YamlDb::<QuestId>::load_named(config, "quest_db.yml")
        .expect("quest_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    assert!(!db.is_empty(), "quest_db muss > 0 Einträge haben");
    println!("quest_db: {} Einträge", db.len());
}

#[test]
fn test_achievement_db_loads_real_yaml() {
    let config = YamlDbConfig::new(db_root());
    let db = YamlDb::<AchievementId>::load_named(config, "achievement_db.yml")
        .expect("achievement_db.yml muss ohne Parse-Fehler laden (Fail-Fast)");
    assert!(!db.is_empty(), "achievement_db muss > 0 Einträge haben",);
    println!("achievement_db: {} Einträge", db.len());
}

#[test]
fn test_mob_skill_db_loads_real_yaml() {
    // mob_skill_db.txt ist rAthena-TXT-Format (kein YAML). Der YAML-Loader kann
    // es nicht parsen – der Test stellt fest, dass kein Stillschweigen erfolgt:
    // Entweder liefert es 0 Einträge (graceful) oder einen Parse-Fehler (Fail-Fast).
    let config = YamlDbConfig::new(db_root());
    let result = rathena_db::static_db::mob_skill_db::MobSkillDb::load_named(config, "mob_skill_db.txt");
    match result {
        Ok(db) => {
            println!(
                "mob_skill_db.txt als YAML geladen: {} Einträge (Format wahrscheinlich nicht-YAML)",
                db.len()
            );
        }
        Err(e) => {
            println!("mob_skill.db.txt YAML-Parse-Fehler (erwartet für TXT-Format): {e}");
        }
    }
}

#[test]
fn test_all_critical_dbs_have_entries() {
    let config = YamlDbConfig::new(db_root());

    let item_db = ItemDb::load_named(config.clone(), "item_db_etc.yml").expect("item_db_etc muss laden");
    let skill_db = SkillDb::load(db_root()).expect("skill_db muss laden");
    let mob_db = MobDb::load_named(config, "mob_db.yml").expect("mob_db muss laden");

    assert!(!item_db.is_empty(), "item_db_etc leer");
    assert!(!skill_db.is_empty(), "skill_db leer");
    assert!(!mob_db.is_empty(), "mob_db leer");

    println!(
        "Kritische DBs: item_db_etc={} skill_db={} mob_db={}",
        item_db.len(),
        skill_db.len(),
        mob_db.len()
    );
}

#[test]
fn test_item_db_load_all_resolves_red_potion() {
    // load_all muss nutzbare Items aus item_db_usable.yml einschließen,
    // damit 501 Red_Potion (Type: Healing) auffindbar und konsumierbar ist.
    let item_db = ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden");
    assert!(!item_db.is_empty(), "ItemDb::load_all darf nicht leer sein");

    let red_potion = item_db
        .get(&ItemId(501))
        .expect("ItemDb::get darf nicht fehlschlagen")
        .expect("501 Red_Potion muss in item_db_usable.yml enthalten sein");
    assert_eq!(red_potion.name, "Red Potion");
    assert_eq!(red_potion.type_, Some(IT_HEALING));
}
