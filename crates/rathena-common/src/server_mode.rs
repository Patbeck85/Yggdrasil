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

/// Karten-Filter-Modus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MapFilterMode {
    #[default]
    /// Alle Karten aus `conf/maps_athena.conf` werden geladen.
    All,
    /// Nur die explizit konfigurierten Karten werden geladen.
    List,
}

/// Konfiguration der Karten-Filterung.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct MapFilterConfig {
    #[serde(default)]
    pub mode: MapFilterMode,
    /// Explizite Allow-Liste (nur wenn `mode: List` und nicht leer).
    #[serde(default)]
    pub enabled_maps: Vec<String>,
    /// Karten, die trotz Master-Liste nicht geladen werden.
    #[serde(default)]
    pub disabled_maps: Vec<String>,
}

/// Zentrale Server-Konfiguration (Modus + Karten-Filter).
#[derive(Debug, Clone, Deserialize)]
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
    /// (`conf/maps_athena.conf`) unter Anwendung der `enabled_maps` /
    /// `disabled_maps`-Filter.
    #[must_use]
    pub fn resolve_active_maps(&self, all_maps: &[String]) -> Vec<String> {
        match self.maps.mode {
            MapFilterMode::All => all_maps.to_vec(),
            MapFilterMode::List => {
                if !self.maps.enabled_maps.is_empty() {
                    // Explizite Allow-Liste: nur Karten, die auch in der Master-Liste sind.
                    self.maps
                        .enabled_maps
                        .iter()
                        .filter(|m| all_maps.iter().any(|am| am == *m))
                        .cloned()
                        .collect()
                } else {
                    // Alle Karten aus der Master-Liste abzüglich disabled_maps.
                    let disabled: HashSet<&str> = self.maps.disabled_maps.iter().map(|s| s.as_str()).collect();
                    all_maps
                        .iter()
                        .filter(|m| !disabled.contains(m.as_str()))
                        .cloned()
                        .collect()
                }
            }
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
    fn resolve_active_maps_disabled() {
        let config = ServerConfig {
            mode: ServerMode::PreRenewal,
            maps: MapFilterConfig {
                mode: MapFilterMode::List,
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
                mode: MapFilterMode::List,
                enabled_maps: vec!["prontera".to_string()],
                ..Default::default()
            },
        };
        let all = vec!["prontera".to_string(), "geffen".to_string()];
        assert_eq!(config.resolve_active_maps(&all), vec!["prontera".to_string()]);
    }
}
