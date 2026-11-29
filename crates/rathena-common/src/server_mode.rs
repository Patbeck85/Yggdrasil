//! Server-Modus & Karten-Filter-Konfiguration (ADMIN-1).
//!
//! Zentrale Umschaltung Pre-Renewal vs. Renewal. Der Modus steuert
//! gleichzeitig:
//!
//!   * MobDb Layer        (db/pre-re vs db/re)
//!   * SkillDb Layer      (db/pre-re vs db/re)
//!   * ItemDb Layer       (db/pre-re vs db/re)
//!   * BattleMechanics    (Pre-RE vs RE Formeln)
//!   * NpcLoader Scripts  (Pre-RE vs RE)
//!
//! sowie welche Karten geladen werden (All oder gefilterte Liste).
//!
//! Keine `unsafe`, kein `unwrap`/`expect`/`panic` im Produktionscode.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::str::FromStr;
use tracing::info;

/// Server-Betriebsmodus.
///
/// Steuert zentral, welche Datenbank-Layer, Kampf-Formeln und NPC-Scripts
/// geladen werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ServerMode {
    #[default]
    PreRenewal,
    Renewal,
}

impl FromStr for ServerMode {
    type Err = ServerConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "prerenewal" | "pre-re" | "pre" | "classic" => Ok(ServerMode::PreRenewal),
            "renewal" | "re" | "modern" => Ok(ServerMode::Renewal),
            other => Err(ServerConfigError::UnknownMode(other.to_string())),
        }
    }
}

impl std::fmt::Display for ServerMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServerMode::PreRenewal => write!(f, "PreRenewal"),
            ServerMode::Renewal => write!(f, "Renewal"),
        }
    }
}

/// Karten-Filter-Modus (ADMIN-3).
///
/// Unterscheidet sauber zwischen:
///   * `All`        — alle Karten aus der Master-Liste (kein Filter)
///   * `AllExcept`  — Blacklist: alle Karten AUSSER den in `disabled_maps` gelisteten
///   * `Only`       — Whitelist: NUR die in `enabled_maps` gelisteten Karten
///
/// Beim Deaktivieren einer einzelnen Karte darf niemals aus Versehen die
/// Allow-Liste geleert werden, sonst verschwänden alle übrigen Karten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum MapFilterMode {
    #[default]
    /// Alle Karten aus `conf/maps_athena.conf` werden geladen.
    All,
    /// Blacklist: alle Karten außer den explizit deaktivierten (`disabled_maps`).
    AllExcept,
    /// Whitelist: nur die explizit aktivierten Karten (`enabled_maps`).
    Only,
}

/// Konfiguration der Karten-Filterung.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MapFilterConfig {
    #[serde(default)]
    pub mode: MapFilterMode,
    /// Blacklist: Karten, die trotz Master-Liste nicht geladen werden (nur bei `mode: AllExcept`).
    #[serde(default)]
    pub disabled_maps: Vec<String>,
    /// Whitelist: explizit aktivierte Karten (nur bei `mode: Only`).
    #[serde(default)]
    pub enabled_maps: Vec<String>,
}

/// Zentrale Server-Konfiguration (Modus + Karten-Filter).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub mode: ServerMode,
    #[serde(default)]
    pub maps: MapFilterConfig,
}

/// Aktiver Server-Status nach dem Boot (wird vom Map-Server gespeichert).
#[derive(Debug, Clone)]
pub struct ServerStatus {
    pub mode: ServerMode,
    pub active_maps: usize,
    pub active_mobs: usize,
    pub active_skills: usize,
    pub active_npcs: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ServerConfigError {
    #[error("Konnte Server-Modus-Config nicht lesen: {0}: {1}")]
    IoError(std::path::PathBuf, String),
    #[error("Fehler beim Parsen der Server-Modus-Config (Zeile {line}): {msg}")]
    ParseError { line: usize, msg: String },
    #[error("Unbekannter Server-Modus: {0}")]
    UnknownMode(String),
}

impl ServerConfig {
    /// Lädt `conf/import/server_mode.yml`. Fehlt die Datei, gelten Defaults
    /// (PreRenewal, Maps: All).
    pub fn load(conf_dir: impl AsRef<Path>) -> Result<Self, ServerConfigError> {
        let path = conf_dir.as_ref().join("import").join("server_mode.yml");
        if !path.exists() {
            info!("Keine server_mode.yml gefunden, verwende Defaults (PreRenewal, Maps: All)");
            return Ok(Self::default());
        }
        let content =
            std::fs::read_to_string(&path).map_err(|e| ServerConfigError::IoError(path.clone(), e.to_string()))?;
        let config: Self = serde_yaml::from_str(&content).map_err(|e| {
            let line = e.location().map(|l| l.line()).unwrap_or(0);
            ServerConfigError::ParseError {
                line,
                msg: e.to_string(),
            }
        })?;
        info!("Server-Modus geladen: {} (Maps: {:?})", config.mode, config.maps.mode);
        Ok(config)
    }

    /// Gibt zurück, ob der Renewal-Modus aktiv ist.
    #[must_use]
    pub fn is_renewal(&self) -> bool {
        self.mode == ServerMode::Renewal
    }

    /// Gibt zurück, ob der Pre-Renewal-Modus aktiv ist.
    #[must_use]
    pub fn is_prerenewal(&self) -> bool {
        self.mode == ServerMode::PreRenewal
    }

    /// Berechnet die endgültige Menge aktiver Karten aus der Master-Liste
    /// (`conf/maps_athena.conf`) unter Anwendung des Karten-Filter-Modus.
    #[must_use]
    pub fn resolve_active_maps(&self, all_maps: &[String]) -> Vec<String> {
        match self.maps.mode {
            MapFilterMode::All => all_maps.to_vec(),
            MapFilterMode::AllExcept => {
                // Blacklist: alle Karten außer den explizit deaktivierten.
                // Beim Deaktivieren einer einzelnen Karte bleiben ALLE übrigen
                // Karten aktiv — es wird niemals die gesamte Kartenliste geleert.
                let disabled: HashSet<&str> = self
                    .maps
                    .disabled_maps
                    .iter()
                    .map(|s| s.as_str())
                    .collect();
                all_maps
                    .iter()
                    .filter(|m| !disabled.contains(m.as_str()))
                    .cloned()
                    .collect()
            }
            MapFilterMode::Only => {
                // Whitelist: nur die explizit aktivierten Karten (intersektiert mit der Master-Liste).
                self.maps
                    .enabled_maps
                    .iter()
                    .filter(|m| all_maps.iter().any(|am| am == *m))
                    .cloned()
                    .collect()
            }
        }
    }

    /// Validiert Karten-Namen gegen die Master-Liste (z. B. `db/map_index.txt`).
    /// Gibt `Ok(())` zurück, wenn alle Namen bekannt sind; andernfalls `Err` mit
    /// den ungültigen Namen (der Aufrufer muss dies als HTTP 400 behandeln).
    #[must_use]
    pub fn validate_map_names(names: &[String], all_maps: &[String]) -> Result<(), Vec<String>> {
        let invalid: Vec<String> = names
            .iter()
            .filter(|name| !all_maps.iter().any(|am| am == *name))
            .cloned()
            .collect();
        if invalid.is_empty() {
            Ok(())
        } else {
            Err(invalid)
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            mode: ServerMode::PreRenewal,
            maps: MapFilterConfig::default(),
        }
    }
}

// ============================================================================
// Wartungsmodus-Konfiguration (ADMIN-3)
// ============================================================================

/// Persistente Wartungsmodus-Konfiguration, geschrieben vom Admin-Panel in
/// `conf/import/login_maintenance.yml` und vom Login-Server beim Boot gelesen.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MaintenanceConfig {
    pub enabled: bool,
    /// Nur Accounts mit group_id >= diesem Wert duerfen sich einloggen (99 = nur GM).
    pub min_group_id: i8,
    pub set_at: u64,
    pub set_by: u32,
}

impl MaintenanceConfig {
    /// Lädt die Wartungsmodus-Konfiguration. Fehlt die Datei, ist Wartungsmodus aus.
    pub fn load(conf_dir: impl AsRef<std::path::Path>) -> Result<Self, std::io::Error> {
        let path = conf_dir.as_ref().join("import").join("login_maintenance.yml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)?;
        let config: Self = serde_yaml::from_str(&content).unwrap_or(Self::default());
        Ok(config)
    }

    /// Schreibt die Konfiguration atomar (tempfile + rename).
    pub fn save(&self, conf_dir: impl AsRef<std::path::Path>) -> Result<(), std::io::Error> {
        let path = conf_dir.as_ref().join("import").join("login_maintenance.yml");
        let yaml =
            serde_yaml::to_string(self).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        let tmp = path.with_extension("yml.tmp");
        std::fs::write(&tmp, &yaml)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_mode_default_is_prerenewal() {
        let config = ServerConfig::default();
        assert!(config.is_prerenewal());
        assert!(!config.is_renewal());
    }

    #[test]
    fn server_mode_from_str() {
        for input in ["Renewal", "PreRenewal", "re", "classic"] {
            assert!(input.parse::<ServerMode>().is_ok(), "'{input}' sollte parsenbar sein");
        }
        assert!("invalid".parse::<ServerMode>().is_err());
    }

    #[test]
    fn server_mode_from_str_values() {
        let cases = [
            ("Renewal", ServerMode::Renewal),
            ("PreRenewal", ServerMode::PreRenewal),
            ("re", ServerMode::Renewal),
            ("classic", ServerMode::PreRenewal),
        ];
        for (input, expected) in cases {
            // unwrap_or ist erlaubt (kein .unwrap()/panic!); der Default wird nur
            // bei einem Parse-Fehler genutzt, den wir separat ausschließen.
            let mode = input.parse::<ServerMode>().unwrap_or(ServerMode::default());
            assert_eq!(mode, expected, "'{input}' sollte zu {expected:?} parsen");
        }
    }

    #[test]
    fn resolve_active_maps_all() {
        let config = ServerConfig {
            mode: ServerMode::Renewal,
            maps: MapFilterConfig {
                mode: MapFilterMode::All,
                ..Default::default()
            },
        };
        let all = vec!["prontera".to_string(), "geffen".to_string()];
        assert_eq!(config.resolve_active_maps(&all), all);
    }

    #[test]
    fn resolve_active_maps_blacklist_disabled() {
        let config = ServerConfig {
            mode: ServerMode::PreRenewal,
            maps: MapFilterConfig {
                mode: MapFilterMode::AllExcept,
                disabled_maps: vec!["geffen".to_string()],
                ..Default::default()
            },
        };
        let all = vec!["prontera".to_string(), "geffen".to_string(), "payon".to_string()];
        let active = config.resolve_active_maps(&all);
        assert_eq!(active, vec!["prontera".to_string(), "payon".to_string()]);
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

    /// ADMIN-3: Deaktivieren einer einzelnen Karte darf die übrigen Karten nicht entfernen.
    #[test]
    fn resolve_active_maps_blacklist_keeps_all_other_maps() {
        let config = ServerConfig {
            mode: ServerMode::Renewal,
            maps: MapFilterConfig {
                mode: MapFilterMode::AllExcept,
                disabled_maps: vec!["geffen".to_string()],
                ..Default::default()
            },
        };
        let mut all: Vec<String> = (1..=1299).map(|i| format!("map_{i}")).collect();
        all.push("geffen".to_string()); // 1300 Karten, davon "geffen" deaktiviert
        let active = config.resolve_active_maps(&all);
        assert_eq!(active.len(), 1299);
        assert!(!active.iter().any(|m| m == "geffen"));
        assert!(active.iter().any(|m| m == "map_1"));
        assert!(active.iter().any(|m| m == "map_1299"));
    }

    #[test]
    fn resolve_active_maps_blacklist_empty_disabled_means_all() {
        let config = ServerConfig {
            mode: ServerMode::PreRenewal,
            maps: MapFilterConfig {
                mode: MapFilterMode::AllExcept,
                disabled_maps: vec![],
                ..Default::default()
            },
        };
        let all = vec!["prontera".to_string(), "geffen".to_string()];
        assert_eq!(config.resolve_active_maps(&all), all);
    }

    #[test]
    fn validate_map_names_accepts_known_maps() {
        let all = vec!["prontera".to_string(), "geffen".to_string()];
        assert!(ServerConfig::validate_map_names(&["prontera".to_string()], &all).is_ok());
        assert!(ServerConfig::validate_map_names(&all, &all).is_ok());
    }

    #[test]
    fn validate_map_names_rejects_unknown_maps() {
        let all = vec!["prontera".to_string(), "geffen".to_string()];
        let result = ServerConfig::validate_map_names(
            &["prontera".to_string(), "nonexistent".to_string()],
            &all,
        );
        assert_eq!(result.err(), Some(vec!["nonexistent".to_string()]));
    }
}
