//! Hot-Reload von Konfigurationsdateien ohne Server-Neustart.
//! Überwacht conf/ (und Unterverzeichnisse) auf Datei-Änderungen und lädt
//! battle_conf.txt, battle/*.conf, import/*.conf etc. automatisch neu.
//!
//! # Verwendung
//!
//! ```ignore
//! use rathena_common::hot_reload::{ConfigHandle, HotReloadTask};
//!
//! let handle = ConfigHandle::new("conf").unwrap();
//! let task = HotReloadTask::new(handle.clone(), 5000);
//! tokio::spawn(async move { task.run().await });
//! // Alle Consumer lesen über handle.battle_config(), handle.get_int("key") etc.
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::battle_conf::BattleRates;
use crate::config::{ConfigLoader, ConfigValue};

/// Fehler beim Hot-Reload der Konfiguration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigReloadError {
    /// IO-Fehler beim Lesen einer Config-Datei.
    #[error("IO-Fehler: {0}")]
    Io(String),
    /// Parse-Fehler beim Einlesen der Config-Werte.
    #[error("Config-Parse-Fehler: {0}")]
    Parse(String),
}

/// Ein unveränderlicher Snapshot der aktuellen Konfiguration.
/// Consumer lesen konsistent aus diesem Snapshot, auch während ein Reload läuft.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConfigSnapshot {
    /// Monoton steigende Versionsnummer, inkrementiert bei jedem erfolgreichen Reload.
    pub version: u64,
    /// Unix-Zeitstempel (Millisekunden) des Ladezeitpunkts.
    pub loaded_at_ms: u64,
    /// Typisierte Battle-Config (aus conf/battle/*.conf).
    pub battle_config: crate::config::BattleConfig,
    /// Battle-Raten (aus conf/import/battle_conf.txt).
    pub battle_rates: BattleRates,
    /// Alle rohen Config-Werte (Schlüssel -> Wert).
    pub values: BTreeMap<String, ConfigValue>,
}

impl Default for ConfigSnapshot {
    fn default() -> Self {
        Self {
            version: 0,
            loaded_at_ms: now_ms(),
            battle_config: crate::config::BattleConfig::default(),
            battle_rates: BattleRates::defaults(),
            values: BTreeMap::new(),
        }
    }
}

/// Interner Store: hält den aktuellen Snapshot und merkt sich Datei-Modified-Zeiten.
#[derive(Debug)]
struct ConfigStore {
    snapshot: RwLock<ConfigSnapshot>,
    file_mtimes: RwLock<BTreeMap<PathBuf, u64>>,
    conf_dir: PathBuf,
    next_version: AtomicU64,
}

/// Thread-safe Handle zur aktuellen Konfiguration. Clone-baar, kann an alle
/// Server-Crates (login, char, map, web) weitergegeben werden.
#[derive(Debug, Clone)]
pub struct ConfigHandle {
    inner: Arc<ConfigStore>,
}

impl ConfigHandle {
    /// Erstellt einen neuen Store und lädt die initiale Konfiguration aus `conf_dir`.
    pub fn new(conf_dir: impl AsRef<Path>) -> Result<Self, ConfigReloadError> {
        let conf_dir = conf_dir.as_ref().to_path_buf();

        let snapshot = load_snapshot(&conf_dir, 1)?;

        let store = ConfigStore {
            snapshot: RwLock::new(snapshot.clone()),
            file_mtimes: RwLock::new(scan_file_mtimes(&conf_dir)),
            conf_dir,
            next_version: AtomicU64::new(2),
        };

        Ok(Self { inner: Arc::new(store) })
    }

    /// Lädt die Konfiguration neu von der Festplatte.
    /// Gibt `Ok(())` bei Erfolg (neuer Snapshot ist sichtbar) oder `Err` bei Fehler
    /// (alter Snapshot bleibt unverändert — Graceful Degradation).
    pub fn reload(&self) -> Result<(), ConfigReloadError> {
        let version = self.inner.next_version.fetch_add(1, Ordering::SeqCst);
        let snapshot = load_snapshot(&self.inner.conf_dir, version)?;

        let mut current = match self.inner.snapshot.write() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *current = snapshot;

        let mtimes = scan_file_mtimes(&self.inner.conf_dir);
        let mut stored_mtimes = match self.inner.file_mtimes.write() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *stored_mtimes = mtimes;

        Ok(())
    }

    /// Gibt die aktuelle Versionsnummer zurück.
    pub fn version(&self) -> u64 {
        match self.inner.snapshot.read() {
            Ok(guard) => guard.version,
            Err(poisoned) => poisoned.into_inner().version,
        }
    }

    /// Gibt eine Kopie der typisierten BattleConfig zurück.
    pub fn battle_config(&self) -> crate::config::BattleConfig {
        match self.inner.snapshot.read() {
            Ok(guard) => guard.battle_config.clone(),
            Err(poisoned) => poisoned.into_inner().battle_config.clone(),
        }
    }

    /// Gibt einen einzelnen Config-Wert als i64 zurück.
    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.inner.snapshot.read() {
            Ok(guard) => match guard.values.get(key) {
                Some(ConfigValue::Int(v)) => Some(*v),
                Some(ConfigValue::Bool(b)) => Some(if *b { 1 } else { 0 }),
                _ => None,
            },
            Err(poisoned) => match poisoned.into_inner().values.get(key) {
                Some(ConfigValue::Int(v)) => Some(*v),
                Some(ConfigValue::Bool(b)) => Some(if *b { 1 } else { 0 }),
                _ => None,
            },
        }
    }

    /// Gibt einen einzelnen Config-Wert als String zurück.
    pub fn get_str(&self, key: &str) -> Option<String> {
        match self.inner.snapshot.read() {
            Ok(guard) => match guard.values.get(key) {
                Some(ConfigValue::Str(s)) => Some(s.clone()),
                _ => None,
            },
            Err(poisoned) => match poisoned.into_inner().values.get(key) {
                Some(ConfigValue::Str(s)) => Some(s.clone()),
                _ => None,
            },
        }
    }

    /// Gibt einen einzelnen Config-Wert als bool zurück.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.inner.snapshot.read() {
            Ok(guard) => match guard.values.get(key) {
                Some(ConfigValue::Bool(b)) => Some(*b),
                Some(ConfigValue::Int(v)) => Some(*v != 0),
                _ => None,
            },
            Err(poisoned) => match poisoned.into_inner().values.get(key) {
                Some(ConfigValue::Bool(b)) => Some(*b),
                Some(ConfigValue::Int(v)) => Some(*v != 0),
                _ => None,
            },
        }
    }

    /// Gibt den Unix-Zeitstempel des letzten erfolgreichen Ladevorgangs zurück.
    pub fn loaded_at_ms(&self) -> u64 {
        match self.inner.snapshot.read() {
            Ok(guard) => guard.loaded_at_ms,
            Err(poisoned) => poisoned.into_inner().loaded_at_ms,
        }
    }

    /// Gibt eine Kopie des aktuellen ConfigSnapshot zurück (inkl. battle_rates).
    /// Nützlich für Consumer die nach einem Reload die aktuellen BattleRates
    /// oder andere Werte aus dem Snapshot auslesen wollen.
    pub fn snapshot(&self) -> Option<ConfigSnapshot> {
        match self.inner.snapshot.read() {
            Ok(guard) => Some(guard.clone()),
            Err(poisoned) => Some(poisoned.into_inner().clone()),
        }
    }

    /// Gibt eine Kopie aller rohen Config-Werte zurück.
    pub fn values(&self) -> BTreeMap<String, ConfigValue> {
        match self.inner.snapshot.read() {
            Ok(guard) => guard.values.clone(),
            Err(poisoned) => poisoned.into_inner().values.clone(),
        }
    }

    /// Prüft ob sich mindestens eine conf-Datei seit dem letzten Scan geändert hat.
    pub fn files_changed(&self) -> bool {
        let current_mtimes = scan_file_mtimes(&self.inner.conf_dir);
        let stored_mtimes = match self.inner.file_mtimes.read() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        };
        current_mtimes != stored_mtimes
    }
}

/// Hintergrund-Task: pollt periodisch das conf/ Verzeichnis und lädt bei Änderungen neu.
#[derive(Debug)]
pub struct HotReloadTask {
    handle: Arc<ConfigHandle>,
    poll_interval_ms: u64,
}

impl HotReloadTask {
    /// Erstellt einen neuen Hot-Reload Task mit dem angegebenen Polling-Intervall (ms).
    pub fn new(handle: Arc<ConfigHandle>, poll_interval_ms: u64) -> Self {
        Self {
            handle,
            poll_interval_ms,
        }
    }

    /// Läuft endlos: prüft alle `poll_interval_ms` Millisekunden ob conf-Dateien
    /// geändert wurden und lädt sie bei Bedarf neu. Fehler werden geloggt, aber
    /// brechen den Task nicht ab.
    pub async fn run(self) {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_millis(self.poll_interval_ms));
        loop {
            interval.tick().await;
            if self.handle.files_changed() {
                match self.handle.reload() {
                    Ok(()) => {
                        tracing::info!("Config hot-reload completed (version={})", self.handle.version());
                    }
                    Err(e) => {
                        tracing::warn!("Config hot-reload failed: {}", e);
                    }
                }
            }
        }
    }
}

/// Lädt einen kompletten ConfigSnapshot aus dem angegebenen Verzeichnis.
fn load_snapshot(conf_dir: &Path, version: u64) -> Result<ConfigSnapshot, ConfigReloadError> {
    // 1. YAML-Config laden (conf/*.conf, conf/battle/*.conf, conf/import/*.conf)
    let mut loader = ConfigLoader::new(conf_dir);
    loader.load_all().map_err(|e| ConfigReloadError::Parse(e.to_string()))?;

    // 2. Battle-Raten laden (conf/import/battle_conf.txt)
    let battle_conf_path = conf_dir.join("import").join("battle_conf.txt");
    let battle_rates = if battle_conf_path.exists() {
        BattleRates::load(battle_conf_path.to_str().unwrap_or(""))
    } else {
        BattleRates::defaults()
    };

    Ok(ConfigSnapshot {
        version,
        loaded_at_ms: now_ms(),
        battle_config: loader.battle_config().clone(),
        battle_rates,
        values: loader.values().clone(),
    })
}

/// Scannt alle conf-Dateien rekursiv und gibt ihre Modified-Zeiten (ms) zurück.
fn scan_file_mtimes(conf_dir: &Path) -> BTreeMap<PathBuf, u64> {
    let mut mtimes = BTreeMap::new();
    let _ = collect_conf_files(conf_dir, &mut mtimes);
    mtimes
}

/// Sammelt rekursiv alle .conf und .txt Dateien mit ihren Modified-Zeiten.
fn collect_conf_files(dir: &Path, mtimes: &mut BTreeMap<PathBuf, u64>) -> std::io::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let _ = collect_conf_files(&path, mtimes);
        } else if path.is_file() {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext == "conf" || ext == "txt" {
                if let Ok(metadata) = path.metadata() {
                    if let Ok(modified) = metadata.modified() {
                        if let Ok(duration) = modified.duration_since(UNIX_EPOCH) {
                            mtimes.insert(path, u64::try_from(duration.as_millis()).unwrap_or(u64::MAX));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Aktuelle Zeit in Millisekunden seit Unix-Epoche.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn make_temp_conf_dir() -> TempDir {
        TempDir::new().expect("temp dir erstellen")
    }

    fn write_conf_file(dir: &TempDir, relative_path: &str, content: &str) -> PathBuf {
        let path = dir.path().join(relative_path);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, content);
        path
    }

    #[test]
    fn config_handle_new_creates_store_with_defaults() {
        let dir = make_temp_conf_dir();
        let handle = ConfigHandle::new(dir.path()).expect("ConfigHandle::new muss erfolgreich sein");
        // Version startet bei 1 (erster erfolgreicher Ladevorgang)
        assert_eq!(handle.version(), 1);
        // Default BattleConfig (alle 0)
        let bc = handle.battle_config();
        assert_eq!(bc.max_aspd, 0);
        assert_eq!(bc.base_exp_rate, 0);
    }

    #[test]
    fn config_handle_reload_increments_version() {
        let dir = make_temp_conf_dir();
        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        let v1 = handle.version();

        // Schreibe eine neue conf-Datei und lade neu
        write_conf_file(&dir, "battle.conf", "max_aspd: 196\nbase_exp_rate: 100\n");
        let result = handle.reload();
        assert!(result.is_ok(), "reload muss erfolgreich sein: {:?}", result.err());

        let v2 = handle.version();
        assert_eq!(v2, v1 + 1, "Version muss um 1 inkrementiert werden");
    }

    #[test]
    fn config_handle_get_int_reads_from_snapshot() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "battle.conf", "max_aspd: 196\nbase_exp_rate: 100\n");

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        assert_eq!(handle.get_int("max_aspd"), Some(196));
        assert_eq!(handle.get_int("base_exp_rate"), Some(100));
        assert_eq!(handle.get_int("nonexistent_key"), None);
        Ok(())
    }

    #[test]
    fn config_handle_get_str_and_bool() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "test.conf", "server_name: \"yggdrasil\"\nenable_debug: true\n");

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        assert_eq!(handle.get_str("server_name"), Some("yggdrasil".to_string()));
        assert_eq!(handle.get_bool("enable_debug"), Some(true));
        assert_eq!(handle.get_bool("nonexistent"), None);
        Ok(())
    }

    #[test]
    fn config_handle_battle_config_returns_typed_config() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(
            &dir,
            "battle/battle.conf",
            "max_aspd: 196\nmax_hp: 99999\nparty_hp_mode: 1\n",
        );

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        let bc = handle.battle_config();
        assert_eq!(bc.max_aspd, 196);
        assert_eq!(bc.max_hp, 99999);
        assert_eq!(bc.party_hp_mode, 1);
        Ok(())
    }

    #[test]
    fn config_handle_cloned_sees_same_snapshot() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "battle.conf", "max_aspd: 196\n");

        let handle1 = ConfigHandle::new(dir.path()).expect("erfolgreich");
        let handle2 = handle1.clone();

        assert_eq!(handle1.version(), handle2.version());
        assert_eq!(handle1.get_int("max_aspd"), handle2.get_int("max_aspd"));

        // Reload über handle1 muss bei handle2 sichtbar sein
        write_conf_file(&dir, "battle.conf", "max_aspd: 250\n");
        handle1.reload()?;

        assert_eq!(handle2.get_int("max_aspd"), Some(250));
        assert_eq!(handle1.version(), handle2.version());
        Ok(())
    }

    #[test]
    fn config_handle_files_changed_detects_modification() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        let path = write_conf_file(&dir, "test.conf", "value: 1\n");

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        // Nach erstem Scan sollten keine Änderungen erkannt werden
        assert!(!handle.files_changed(), "keine Änderung unmittelbar nach dem Laden");

        // Datei modifizieren (schreiben ändert mtime)
        let _ = fs::write(&path, "value: 2\n");
        // Kurze Pause, damit sich die mtime unterscheidet (Dateisystem-Auflösung)
        std::thread::sleep(std::time::Duration::from_millis(10));
        let _ = fs::write(&path, "value: 3\n");

        assert!(handle.files_changed(), "Datei-Änderung muss erkannt werden");
        Ok(())
    }

    #[test]
    fn config_handle_reload_on_file_change_integrates() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "battle.conf", "max_aspd: 150\nbase_exp_rate: 50\n");

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        assert_eq!(handle.get_int("max_aspd"), Some(150));
        assert_eq!(handle.get_int("base_exp_rate"), Some(50));

        // Datei ändern
        write_conf_file(&dir, "battle.conf", "max_aspd: 196\nbase_exp_rate: 100\n");
        // Kurze Pause für mtime-Änderung (Windows-Dateisystem braucht länger)
        std::thread::sleep(std::time::Duration::from_millis(100));

        assert!(handle.files_changed(), "Änderung muss erkannt werden");
        handle.reload()?;

        assert_eq!(handle.get_int("max_aspd"), Some(196));
        assert_eq!(handle.get_int("base_exp_rate"), Some(100));
        assert_eq!(handle.battle_config().max_aspd, 196);
        assert_eq!(handle.battle_config().base_exp_rate, 100);
        Ok(())
    }

    #[test]
    fn config_handle_reload_on_invalid_file_keeps_old_snapshot() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "valid.conf", "max_aspd: 150\n");
        write_conf_file(&dir, "battle.conf", "max_aspd: not_a_number\n:::\nbroken: yaml: [\n");
        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        // Gültige Datei wird geladen, ungültige (Legacy-Format) beim Start übersprungen
        assert_eq!(handle.get_int("max_aspd"), Some(150));
        let v_before = handle.version();

        // battle.conf bleibt ungültig; ein weiterer Reload darf die gültigen Daten nicht zerstören
        std::thread::sleep(std::time::Duration::from_millis(10));

        let result = handle.reload();
        assert!(
            result.is_ok(),
            "nicht-YAML-Config wird uebersprungen statt als Fehler behandelt: {:?}",
            result.err()
        );

        // Teil-Fehler darf den alten Snapshot nicht zerstoeren: gültige Daten bleiben erhalten
        assert_eq!(handle.get_int("max_aspd"), Some(150));
        assert_eq!(
            handle.version(),
            v_before + 1,
            "Version muss beim Reload-Versuch inkrementiert werden"
        );
        Ok(())
    }

    #[test]
    fn config_handle_loaded_at_ms_is_set() {
        let dir = make_temp_conf_dir();
        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        let loaded_at = handle.loaded_at_ms();
        assert!(loaded_at > 0, "loaded_at_ms muss größer als 0 sein");
        assert!(loaded_at <= now_ms(), "loaded_at_ms darf nicht in der Zukunft liegen");
    }

    #[test]
    fn config_handle_values_returns_all_raw_values() -> Result<(), Box<dyn std::error::Error>> {
        let dir = make_temp_conf_dir();
        write_conf_file(&dir, "test.conf", "int_key: 42\nstr_key: \"hello\"\nbool_key: true\n");

        let handle = ConfigHandle::new(dir.path()).expect("erfolgreich");
        let values = handle.values();
        assert_eq!(values.get("int_key"), Some(&ConfigValue::Int(42)));
        assert_eq!(values.get("str_key"), Some(&ConfigValue::Str("hello".to_string())));
        assert_eq!(values.get("bool_key"), Some(&ConfigValue::Bool(true)));
        Ok(())
    }
}
