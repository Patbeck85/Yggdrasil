// === Battle-Konfiguration (conf/import/battle_conf.txt).
//! Liest und schreibt die EXP/Drop-Raten atomar (Tempfile + Rename + .bak).
//! Keine unsafe, kein unwrap/expect/panic im Produktionscode.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Pfad zur battle_conf.txt (relativ zum Arbeitsverzeichnis des Web-Panels).
pub const BATTLE_CONF_PATH: &str = "conf/import/battle_conf.txt";

/// Alle bearbeitbaren EXP/Drop-Raten und Sichtbarkeits-Bereiche aus battle_conf.txt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BattleRates {
    pub base_exp_rate: u32,
    pub job_exp_rate: u32,
    pub item_rate_common: u32,
    pub item_rate_heal: u32,
    pub item_rate_use: u32,
    pub item_rate_equip: u32,
    pub item_rate_card: u32,
    pub item_rate_mvp: u32,
    pub max_lv: u32,
    /// Widescreen Area of Interest — Sichtbarkeit für NEWENTRY/STANDENTRY/VANISH (Default 18).
    pub view_area_size: u32,
    /// Gameplay-Area — Mob-Aggro ACTIVE_AI_RANGE, Pet-Distanz, Skill-Caps (Default 14).
    pub gameplay_area_size: u32,
}

impl BattleRates {
    /// Standardwerte (rAthena-Default).
    pub fn defaults() -> Self {
        Self {
            base_exp_rate: 100,
            job_exp_rate: 100,
            item_rate_common: 100,
            item_rate_heal: 100,
            item_rate_use: 100,
            item_rate_equip: 100,
            item_rate_card: 100,
            item_rate_mvp: 100,
            max_lv: 255,
            view_area_size: 18,
            gameplay_area_size: 14,
        }
    }

    /// Liest battle_conf.txt von der Festplatte. Fehlende oder ungültige Zeilen
    /// werden mit dem Standardwert aufgefüllt.
    pub fn load(path: &str) -> Self {
        let mut rates = Self::defaults();
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return rates,
        };
        let parsed = parse_battle_conf(&content);
        if let Some(v) = parsed.get("base_exp_rate") {
            rates.base_exp_rate = *v;
        }
        if let Some(v) = parsed.get("job_exp_rate") {
            rates.job_exp_rate = *v;
        }
        if let Some(v) = parsed.get("item_rate_common") {
            rates.item_rate_common = *v;
        }
        if let Some(v) = parsed.get("item_rate_heal") {
            rates.item_rate_heal = *v;
        }
        if let Some(v) = parsed.get("item_rate_use") {
            rates.item_rate_use = *v;
        }
        if let Some(v) = parsed.get("item_rate_equip") {
            rates.item_rate_equip = *v;
        }
        if let Some(v) = parsed.get("item_rate_card") {
            rates.item_rate_card = *v;
        }
        if let Some(v) = parsed.get("item_rate_mvp") {
            rates.item_rate_mvp = *v;
        }
        if let Some(v) = parsed.get("max_lv") {
            rates.max_lv = *v;
        }
        if let Some(v) = parsed.get("view_area_size") {
            rates.view_area_size = *v;
        }
        if let Some(v) = parsed.get("gameplay_area_size") {
            rates.gameplay_area_size = *v;
        }
        rates
    }

    /// Schreibt die Raten als battle_conf.txt-Format (key: value pro Zeile).
    pub fn to_conf_text(&self) -> String {
        format!(
            "base_exp_rate: {}\njob_exp_rate: {}\nitem_rate_common: {}\nitem_rate_heal: {}\nitem_rate_use: {}\nitem_rate_equip: {}\nitem_rate_card: {}\nitem_rate_mvp: {}\nmax_lv: {}\nview_area_size: {}\ngameplay_area_size: {}\n",
            self.base_exp_rate,
            self.job_exp_rate,
            self.item_rate_common,
            self.item_rate_heal,
            self.item_rate_use,
            self.item_rate_equip,
            self.item_rate_card,
            self.item_rate_mvp,
            self.max_lv,
            self.view_area_size,
            self.gameplay_area_size
        )
    }
}

/// Parsed battle_conf.txt als Key/Value Map.
type ConfMap = HashMap<String, u32>;

/// Parst den Inhalt einer battle_conf.txt.
/// Zeilen im Format `key: value`; `//`-Kommentare und Leerzeilen werden ignoriert.
fn parse_battle_conf(content: &str) -> ConfMap {
    let mut map: ConfMap = Default::default();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if let Ok(parsed) = value.parse::<u32>() {
            map.insert(key.to_string(), parsed);
        }
    }
    map
}

/// Schreibt battle_conf.txt atomar: .bak Backup, dann Tempfile + Rename.
pub fn write_atomic(path: &str, rates: &BattleRates) -> Result<(), String> {
    let path = Path::new(path);

    // 1. .bak Backup anlegen (falls Datei existiert).
    if path.exists() {
        let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let bak_path = path.with_extension("txt.bak");
        fs::write(&bak_path, &content).map_err(|e| e.to_string())?;
    }

    // 2. Tempfile schreiben, dann atomar rename.
    let tmp_path = path.with_extension("txt.tmp");
    let text = rates.to_conf_text();
    fs::write(&tmp_path, &text).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults() {
        let rates = BattleRates::defaults();
        assert_eq!(rates.base_exp_rate, 100);
        assert_eq!(rates.max_lv, 255);
        assert_eq!(rates.view_area_size, 18);
        assert_eq!(rates.gameplay_area_size, 14);
    }

    #[test]
    fn test_parse_battle_conf() {
        let content = "// Kommentar\nbase_exp_rate: 200\njob_exp_rate: 150\n   item_rate_card: 50   \ninvalid: notanumber\nmax_lv: 255\nview_area_size: 14\ngameplay_area_size: 10\n";
        let map = parse_battle_conf(content);
        assert_eq!(map.get("base_exp_rate"), Some(&200));
        assert_eq!(map.get("job_exp_rate"), Some(&150));
        assert_eq!(map.get("item_rate_card"), Some(&50));
        assert!(!map.contains_key("invalid"));
        assert_eq!(map.get("max_lv"), Some(&255));
        assert_eq!(map.get("view_area_size"), Some(&14));
        assert_eq!(map.get("gameplay_area_size"), Some(&10));
    }

    #[test]
    fn test_to_conf_text_roundtrip() {
        let rates = BattleRates {
            base_exp_rate: 300,
            job_exp_rate: 200,
            item_rate_common: 100,
            item_rate_heal: 100,
            item_rate_use: 100,
            item_rate_equip: 100,
            item_rate_card: 10,
            item_rate_mvp: 100,
            max_lv: 255,
            view_area_size: 20,
            gameplay_area_size: 12,
        };
        let text = rates.to_conf_text();
        let map = parse_battle_conf(&text);
        assert_eq!(map.get("base_exp_rate"), Some(&300));
        assert_eq!(map.get("job_exp_rate"), Some(&200));
        assert_eq!(map.get("item_rate_card"), Some(&10));
        assert_eq!(map.get("max_lv"), Some(&255));
        assert_eq!(map.get("view_area_size"), Some(&20));
        assert_eq!(map.get("gameplay_area_size"), Some(&12));
    }

    #[test]
    fn test_load_uses_defaults_when_file_missing() {
        let rates = BattleRates::load("conf/import/does_not_exist.txt");
        assert_eq!(rates, BattleRates::defaults());
    }
}
