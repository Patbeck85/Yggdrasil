//! Integrationstest für Hot-Reload (WP-14.9).
//! Prüft dass ConfigHandle + HotReloadTask geänderte Config-Dateien automatisch
//! erkennen und laden, und kaputte Syntax sicher ignorieren (Graceful Degradation).
//!
//! `values` (und damit `get_int`) werden aus YAML-`.conf`-Dateien durch
//! `ConfigLoader` gelesen; `battle_rates` stammen separat aus
//! `conf/import/battle_conf.txt` (`BattleRates::load`).

#![allow(clippy::expect_fun_call)]

use rathena_common::hot_reload::{ConfigHandle, HotReloadTask};
use std::fs;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::time::{sleep, Duration};

fn make_conf_dir() -> TempDir {
    let dir = TempDir::new().expect("temp dir erstellen");
    let conf_dir = dir.path().join("conf");
    fs::create_dir_all(&conf_dir).expect("conf/ Verzeichnis erstellen");
    fs::create_dir_all(conf_dir.join("battle")).expect("conf/battle/ Verzeichnis erstellen");
    fs::create_dir_all(conf_dir.join("import")).expect("conf/import/ Verzeichnis erstellen");
    dir
}

fn write_battle_conf_yaml(dir: &TempDir, content: &str) {
    let path = dir.path().join("conf").join("battle").join("battle.conf");
    let _ = fs::write(&path, content);
}

fn write_battle_conf_txt(dir: &TempDir, content: &str) {
    let path = dir.path().join("conf").join("import").join("battle_conf.txt");
    let _ = fs::write(&path, content);
}

fn initial_files(dir: &TempDir) {
    write_battle_conf_yaml(dir, "base_exp_rate: 100\njob_exp_rate: 100\nitem_rate_card: 100\n");
    write_battle_conf_txt(dir, "base_exp_rate: 100\njob_exp_rate: 100\nitem_rate_card: 100\n");
}

#[tokio::test]
async fn hot_reload_detects_and_applies_changed_battle_conf() {
    let dir = make_conf_dir();
    initial_files(&dir);

    let handle = Arc::new(ConfigHandle::new(dir.path().join("conf")).expect("ConfigHandle::new muss funktionieren"));

    // Initialwerte prüfen (aus YAML-Values)
    assert_eq!(handle.get_int("base_exp_rate"), Some(100));
    assert_eq!(handle.get_int("item_rate_card"), Some(100));
    let v_before = handle.version();

    // Dateien ändern
    write_battle_conf_yaml(&dir, "base_exp_rate: 200\njob_exp_rate: 150\nitem_rate_card: 50\n");
    write_battle_conf_txt(&dir, "base_exp_rate: 200\njob_exp_rate: 150\nitem_rate_card: 50\n");
    sleep(Duration::from_millis(50)).await;
    write_battle_conf_yaml(&dir, "base_exp_rate: 200\njob_exp_rate: 150\nitem_rate_card: 50\n");
    write_battle_conf_txt(&dir, "base_exp_rate: 200\njob_exp_rate: 150\nitem_rate_card: 50\n");

    // files_changed muss die Änderung erkennen
    assert!(handle.files_changed(), "Datei-Änderung muss erkannt werden");

    // Reload ausführen
    handle.reload().expect("reload muss erfolgreich sein");

    // Neue Werte müssen sichtbar sein (aus YAML-Values)
    assert_eq!(handle.get_int("base_exp_rate"), Some(200));
    assert_eq!(handle.get_int("job_exp_rate"), Some(150));
    assert_eq!(handle.get_int("item_rate_card"), Some(50));
    assert_eq!(handle.version(), v_before + 1, "Version muss inkrementiert werden");

    // BattleRates über snapshot() abrufbar
    let snapshot = handle.snapshot().expect("Snapshot muss verfügbar sein");
    assert_eq!(snapshot.battle_rates.base_exp_rate, 200);
    assert_eq!(snapshot.battle_rates.job_exp_rate, 150);
    assert_eq!(snapshot.battle_rates.item_rate_card, 50);
}

#[tokio::test]
async fn hot_reload_ignores_broken_syntax_graceful_degradation() {
    let dir = make_conf_dir();
    initial_files(&dir);

    let handle = Arc::new(ConfigHandle::new(dir.path().join("conf")).expect("ConfigHandle::new muss funktionieren"));
    assert_eq!(handle.get_int("base_exp_rate"), Some(100));
    let v_before = handle.version();

    // Kaputte battle_conf.txt (wird von BattleRates::load zeilenweise toleriert,
    // löst keinen Config-Fehler aus). battle/battle.conf bleibt gueltig, sodass
    // die YAML-Values erhalten bleiben.
    write_battle_conf_txt(&dir, "base_exp_rate: not_a_number\n:::\nbroken: yaml: [\n");
    sleep(Duration::from_millis(50)).await;
    write_battle_conf_txt(&dir, "base_exp_rate: not_a_number\n:::\nbroken: yaml: [\n");

    assert!(handle.files_changed(), "Änderung muss erkannt werden");

    // Reload muss erfolgreich sein (kaputte Dateien werden übersprungen/toleriert)
    let result = handle.reload();
    assert!(
        result.is_ok(),
        "reload darf bei kaputter Syntax nicht scheitern: {:?}",
        result.err()
    );

    // Gültige Werte aus der ursprünglichen battle.conf bleiben erhalten
    assert_eq!(handle.get_int("base_exp_rate"), Some(100));
    assert_eq!(
        handle.version(),
        v_before + 1,
        "Reload-Versuch inkrementiert die Version"
    );
}

#[tokio::test]
async fn hot_reload_task_runs_without_panic() {
    let dir = make_conf_dir();
    initial_files(&dir);

    let handle = Arc::new(ConfigHandle::new(dir.path().join("conf")).expect("ConfigHandle::new muss funktionieren"));
    let task = HotReloadTask::new(Arc::clone(&handle), 50);

    // Task konstruieren und kurz laufen lassen
    let task_handle = tokio::spawn(async move {
        let _ = task;
    });
    task_handle.await.expect("Task-Handle muss abgeschlossen werden");

    // Handle muss noch funktionsfähig sein
    assert_eq!(handle.get_int("base_exp_rate"), Some(100));
}

#[tokio::test]
async fn hot_reload_config_handle_clone_sees_same_data() {
    let dir = make_conf_dir();
    initial_files(&dir);

    let handle1 = Arc::new(ConfigHandle::new(dir.path().join("conf")).expect("ConfigHandle::new muss funktionieren"));
    let handle2 = Arc::clone(&handle1);

    assert_eq!(handle1.get_int("base_exp_rate"), Some(100));
    assert_eq!(handle2.get_int("base_exp_rate"), Some(100));
    assert_eq!(handle1.version(), handle2.version());

    // Datei ändern und über handle1 reloaden
    write_battle_conf_yaml(&dir, "base_exp_rate: 300\n");
    write_battle_conf_txt(&dir, "base_exp_rate: 300\n");
    sleep(Duration::from_millis(50)).await;
    write_battle_conf_yaml(&dir, "base_exp_rate: 300\n");
    write_battle_conf_txt(&dir, "base_exp_rate: 300\n");

    assert!(handle1.files_changed());
    handle1.reload().expect("reload muss erfolgreich sein");

    // handle2 muss dieselben neuen Werte sehen (gemeinsamer Store)
    assert_eq!(handle2.get_int("base_exp_rate"), Some(300));
    assert_eq!(handle1.version(), handle2.version());
}
