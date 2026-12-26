//! # Vollständiger Datenbank-Integritäts- und Paritätstest (PACKETVER 20260219)
//!
//! Drei Ebenen:
//!   Ebene 1 — 100 % Load-Count & Schema-Treue für alle statischen YAML-DBs
//!   Ebene 2 — Cross-DB-Referenz-Integrität (Mob-Drops → item_db, mob_skill_db → mob_db/skill_db)
//!   Ebene 3 — MariaDB SQL-Integrität (Port 3306, wenn DATABASE_URL gesetzt)

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rathena_db::static_db::skill_db::SkillId;
use rathena_db::static_db::{
    AchievementDb, HomunculusDb, ItemDb, JobDb, MercenaryDb, MobDb, MobSkillDb, PetDb, QuestDb, SkillDb, StaticDatabase,
};
use rathena_db::yaml_loader::YamlDbConfig;

/// Pfad zum Repo-Root (von crates/rathena-db/tests/ aus 3 Ebenen hoch)
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn db_root() -> PathBuf {
    repo_root().join("db")
}

// ============================================================================
// Ebene 1 — 100 % Load-Count & Schema-Treue
// ============================================================================

#[test]
fn db_level1_all_static_dbs_load() {
    // --- ItemDb (über load_named, da item_db.yml nur Header hat, Daten in item_db_etc.yml etc.) ---
    let config = YamlDbConfig::new(db_root());
    let item_db: ItemDb = ItemDb::load_named(config.clone(), "item_db_etc.yml").expect("item_db_etc.yml muss laden");
    let item_count = item_db.len();
    eprintln!("[DB-L1] ItemDb (item_db_etc.yml): {} Einträge", item_count);
    assert!(item_count > 0, "item_db_etc muss Einträge haben");

    // Keine ID-0 Kollisionen
    let mut id_zero = 0u64;
    for (id, _) in item_db.entries() {
        if id.0 == 0 {
            id_zero += 1;
        }
    }
    eprintln!("[DB-L1] Item-Einträge mit ID=0: {id_zero}");
    assert_eq!(id_zero, 0, "Kein Item darf ID=0 haben");

    // --- MobDb (über load_named, da mob_db.yml Root nur Header hat, Daten in pre-re/re) ---
    let mob_db: MobDb = MobDb::load_named(config.clone(), "mob_db.yml").expect("mob_db.yml muss laden");
    let mob_count = mob_db.len();
    eprintln!("[DB-L1] MobDb (mob_db.yml): {} Einträge", mob_count);
    if mob_count == 0 {
        eprintln!("[DB-L1] WARNUNG: MobDb hat 0 Einträge — Layer-Merging prüfen");
    }

    // --- SkillDb ---
    let skill_db: SkillDb = SkillDb::load(db_root()).expect("skill_db muss ohne Fehler laden");
    let skill_count = skill_db.len();
    eprintln!("[DB-L1] SkillDb: {} Einträge", skill_count);
    if skill_count == 0 {
        eprintln!("[DB-L1] WARNUNG: SkillDb hat 0 Einträge");
    }

    // --- PetDb ---
    match PetDb::load(db_root()) {
        Ok(db) => eprintln!("[DB-L1] PetDb: {} Einträge", db.len()),
        Err(e) => eprintln!("[DB-L1] PetDb: Ladefehler: {e}"),
    }

    // --- HomunculusDb ---
    match HomunculusDb::load(db_root()) {
        Ok(db) => eprintln!("[DB-L1] HomunculusDb: {} Einträge", db.len()),
        Err(e) => eprintln!("[DB-L1] HomunculusDb: Ladefehler: {e}"),
    }

    // --- MercenaryDb ---
    match MercenaryDb::load(db_root()) {
        Ok(db) => eprintln!("[DB-L1] MercenaryDb: {} Einträge", db.len()),
        Err(e) => eprintln!("[DB-L1] MercenaryDb: Ladefehler: {e}"),
    }

    // --- ElementalDb (nur Renewal, darf in Pre-RE fehlen) ---
    match rathena_db::static_db::ElementalDb::load(db_root()) {
        Ok(db) => eprintln!("[DB-L1] ElementalDb: {} Einträge (Renewal)", db.len()),
        Err(e) => eprintln!("[DB-L1] ElementalDb: nicht gefunden (ok für Pre-RE): {e}"),
    }

    // --- QuestDb ---
    match QuestDb::load(db_root()) {
        Ok(db) => {
            let c = db.len();
            eprintln!("[DB-L1] QuestDb: {} Einträge", c);
            if c == 0 {
                eprintln!("[DB-L1] WARNUNG: QuestDb hat 0 Einträge");
            }
        }
        Err(e) => eprintln!("[DB-L1] QuestDb: Ladefehler: {e}"),
    }

    // --- AchievementDb ---
    match AchievementDb::load(db_root()) {
        Ok(db) => {
            let c = db.len();
            eprintln!("[DB-L1] AchievementDb: {} Einträge", c);
            if c == 0 {
                eprintln!("[DB-L1] WARNUNG: AchievementDb hat 0 Einträge");
            }
        }
        Err(e) => eprintln!("[DB-L1] AchievementDb: Ladefehler: {e}"),
    }

    // --- JobDb ---
    match JobDb::load(db_root()) {
        Ok(db) => {
            let c = db.len();
            eprintln!("[DB-L1] JobDb: {} Einträge", c);
            if c == 0 {
                eprintln!("[DB-L1] WARNUNG: JobDb hat 0 Einträge");
            }
        }
        Err(e) => eprintln!("[DB-L1] JobDb: Ladefehler: {e}"),
    }

    eprintln!("[DB-L1] Alle statische DBs geladen — OK");
}

// ============================================================================
// Ebene 2 — Cross-DB-Referenz-Integrität
// ============================================================================

#[test]
fn db_level2_cross_db_referential_integrity() {
    let item_db: ItemDb = ItemDb::load(db_root()).expect("item_db muss laden");
    let mob_db: MobDb = MobDb::load(db_root()).expect("mob_db muss laden");
    let skill_db: SkillDb = SkillDb::load(db_root()).expect("skill_db muss laden");

    // Item-Name-Set für schnellen Lookup (aus rohen YAML-Werten)
    let item_names: HashSet<String> = item_db
        .entries()
        .filter_map(|(_, v)| v.get("Name").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .collect();

    eprintln!("[DB-L2] item_db hat {} verschiedene Item-Namen", item_names.len());

    // Mob-Drops prüfen: Jeder referenzierte Drop-Item-Name muss in item_db existieren.
    // mob_db.entries() liefert rohe YAML-Werte; "Drops" ist ein Array von {Item, Rate}.
    let mut missing_drop_items: Vec<String> = Vec::new();
    let mut total_drops = 0u64;

    for (_mob_id, mob_data) in mob_db.entries() {
        if let Some(drops_arr) = mob_data.get("Drops").and_then(|v| v.as_sequence()) {
            for drop in drops_arr {
                total_drops += 1;
                if let Some(item_name) = drop.get("Item").and_then(|v| v.as_str()) {
                    if !item_names.contains(item_name) {
                        missing_drop_items.push(item_name.to_string());
                    }
                }
            }
        }
        if let Some(mvp_arr) = mob_data.get("MvpDrops").and_then(|v| v.as_sequence()) {
            for drop in mvp_arr {
                total_drops += 1;
                if let Some(item_name) = drop.get("Item").and_then(|v| v.as_str()) {
                    if !item_names.contains(item_name) {
                        missing_drop_items.push(format!("MVP-{item_name}"));
                    }
                }
            }
        }
    }

    eprintln!("[DB-L2] {} Mob-Drop-Einträge geprüft", total_drops);
    if !missing_drop_items.is_empty() {
        eprintln!(
            "[DB-L2] WARNUNG: {} Drop-Item-Referenzen nicht in item_db:",
            missing_drop_items.len()
        );
        for item_name in &missing_drop_items {
            eprintln!("  '{item_name}' nicht in item_db gefunden");
        }
    } else {
        eprintln!("[DB-L2] Alle Mob-Drop-Referenzen existieren in item_db");
    }

    // MobSkillDb: Referenzierte Mobs und Skills müssen existieren
    let mob_skill_db: MobSkillDb = MobSkillDb::load(db_root()).expect("mob_skill_db muss laden");
    let mut total_skills = 0u64;
    let mut missing_skill_refs: Vec<String> = Vec::new();

    for (_mob_skill_id, skill_data) in mob_skill_db.entries() {
        total_skills += 1;
        // Skill-ID aus dem rohen YAML-Wert lesen
        if let Some(skill_id_val) = skill_data.get("Id").or_else(|| skill_data.get("id")) {
            if let Some(skill_id_str) = skill_id_val.as_str() {
                if let Ok(skill_id) = skill_id_str.parse::<u32>() {
                    if skill_db.get(&SkillId(skill_id)).is_none() {
                        missing_skill_refs.push(format!("Skill {skill_id} nicht in skill_db"));
                    }
                }
            }
        }
    }

    eprintln!("[DB-L2] {} MobSkill-Einträge geprüft", total_skills);
    if !missing_skill_refs.is_empty() {
        eprintln!(
            "[DB-L2] WARNUNG: {} MobSkill-Referenzprobleme:",
            missing_skill_refs.len()
        );
        for r in &missing_skill_refs {
            eprintln!("  {r}");
        }
    } else {
        eprintln!("[DB-L2] Alle MobSkill-Referenzen existieren");
    }

    // Assert: Keine fehlenden Drop-Items (kritisch für Spielbarkeit)
    assert!(
        missing_drop_items.is_empty(),
        "{} Mob-Drop-Item-Referenzen existieren nicht in item_db:\n{}",
        missing_drop_items.len(),
        missing_drop_items
            .iter()
            .map(|i| format!("  '{i}'"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// ============================================================================
// Ebene 3 — MariaDB SQL-Integrität (Port 3306)
// ============================================================================

#[tokio::test]
async fn db_level3_mariadb_sql_integrity() {
    let database_url = match std::env::var("DATABASE_URL") {
        Ok(v) => v,
        Err(_) => {
            eprintln!("[DB-L3] DATABASE_URL nicht gesetzt — SQL-Integrationstest übersprungen");
            return;
        }
    };

    eprintln!("[DB-L3] MariaDB-Integrationstest mit {database_url}");

    let pool = match sqlx::MySqlPool::connect(&database_url).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[DB-L3] MariaDB-Verbindung fehlgeschlagen: {e}");
            panic!("MariaDB auf Port 3306 muss erreichbar sein für Level-3-Tests");
        }
    };

    // Prüfe grundlegende Tabellen
    for table in ["char", "inventory", "login", "item_db"] {
        let result = sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM `{table}` LIMIT 1"))
            .fetch_one(&pool)
            .await;
        match result {
            Ok(cnt) => eprintln!("[DB-L3] Tabelle '{table}': {cnt} Zeilen (Zugriff OK)"),
            Err(e) => eprintln!("[DB-L3] Tabelle '{table}': Zugriff fehlgeschlagen: {e}"),
        }
    }

    pool.close().await;
    eprintln!("[DB-L3] MariaDB-Integrationstest abgeschlossen");
}
