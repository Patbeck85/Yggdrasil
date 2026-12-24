//! Configuration loader for rAthena conf/ and conf/import/ files.
//! Supports YAML format with import/override semantics.
//!
//! Reference: vendor/rathena-ref/src/common/conf.{hpp,cpp}
//! Reference: vendor/rathena-ref/conf/battle/*.conf

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tracing::warn;

/// Fehler beim Laden oder Parsen von Konfigurationsdateien.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    #[error("Config-Datei nicht gefunden: {0}")]
    FileNotFound(PathBuf),

    #[error("IO-Fehler beim Lesen von {0}: {1}")]
    IoError(PathBuf, String),

    #[error("YAML-Parse-Fehler in {0}:{1}: {2}")]
    ParseError(PathBuf, usize, String),

    #[error("Unbekannter Config-Schlüssel: {0}")]
    UnknownKey(String),

    #[error("Typkonflikt für Schlüssel '{0}': erwartet {1}, gefunden {2}")]
    TypeMismatch(String, String, String),

    #[error("Wert außerhalb des gültigen Bereichs für '{0}': {1}")]
    ValueOutOfRange(String, String),
}

/// Ein einzelner Konfigurationswert (int, string oder bool).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConfigValue {
    Int(i64),
    Str(String),
    Bool(bool),
}

/// Battle-Config Struktur (entspricht vendor/rathena-ref/src/map/battle.hpp Battle_Config).
/// Alle Felder sind i32 (wie im C++ Original).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BattleConfig {
    pub warp_point_debug: i32,
    pub enable_critical: i32,
    pub mob_critical_rate: i32,
    pub critical_rate: i32,
    pub enable_baseatk: i32,
    pub enable_baseatk_renewal: i32,
    pub enable_perfect_flee: i32,
    pub cast_rate: i32,
    pub delay_rate: i32,
    pub delay_dependon_dex: i32,
    pub delay_dependon_agi: i32,
    pub sdelay_attack_enable: i32,
    pub left_cardfix_to_right: i32,
    pub cardfix_monster_physical: i32,
    pub skill_add_range: i32,
    pub skill_out_range_consume: i32,
    pub skill_amotion_leniency: i32,
    pub skillrange_by_distance: i32,
    pub use_weapon_skill_range: i32,
    pub pc_damage_delay_rate: i32,
    pub defnotenemy: i32,
    pub vs_traps_bctall: i32,
    pub traps_setting: i32,
    pub clear_unit_ondeath: i32,
    pub clear_unit_onwarp: i32,
    pub random_monster_checklv: i32,
    pub attr_recover: i32,
    pub item_auto_get: i32,
    pub flooritem_lifetime: i32,
    pub first_attack_loot_bonus: i32,
    pub mvp_to_loot_priority: i32,
    pub item_first_get_time: i32,
    pub item_second_get_time: i32,
    pub item_third_get_time: i32,
    pub mvp_item_first_get_time: i32,
    pub mvp_item_second_get_time: i32,
    pub mvp_item_third_get_time: i32,
    pub base_exp_rate: i32,
    pub job_exp_rate: i32,
    pub drop_rate0item: i32,
    pub death_penalty_type: i32,
    pub death_penalty_base: i32,
    pub death_penalty_job: i32,
    pub pvp_exp: i32,
    pub gtb_sc_immunity: i32,
    pub zeny_penalty: i32,
    pub restart_hp_rate: i32,
    pub restart_sp_rate: i32,
    pub mvp_exp_rate: i32,
    pub mvp_hp_rate: i32,
    pub monster_hp_rate: i32,
    pub view_range_rate: i32,
    pub chase_range_rate: i32,
    pub atc_spawn_quantity_limit: i32,
    pub atc_slave_clone_limit: i32,
    pub partial_name_scan: i32,
    pub skillfree: i32,
    pub skillup_limit: i32,
    pub wp_rate: i32,
    pub pp_rate: i32,
    pub monster_active_enable: i32,
    pub monster_damage_delay_rate: i32,
    pub monster_loot_type: i32,
    pub mob_skill_rate: i32,
    pub mob_skill_delay: i32,
    pub mob_count_rate: i32,
    pub no_spawn_on_player: i32,
    pub force_random_spawn: i32,
    pub mob_spawn_delay: i32,
    pub plant_spawn_delay: i32,
    pub boss_spawn_delay: i32,
    pub slaves_inherit_mode: i32,
    pub slaves_inherit_speed: i32,
    pub summons_trigger_autospells: i32,
    pub pc_walk_delay_rate: i32,
    pub walk_delay_rate: i32,
    pub multihit_delay: i32,
    pub infinite_endure: i32,
    pub quest_skill_learn: i32,
    pub quest_skill_reset: i32,
    pub basic_skill_check: i32,
    pub guild_emperium_check: i32,
    pub guild_exp_limit: i32,
    pub guild_max_castles: i32,
    pub guild_skill_relog_delay: i32,
    pub guild_skill_relog_type: i32,
    pub emergency_call: i32,
    pub guild_aura: i32,
    pub pc_invincible_time: i32,
    pub pet_catch_rate: i32,
    pub pet_rename: i32,
    pub pet_friendly_rate: i32,
    pub pet_hungry_delay_rate: i32,
    pub pet_hungry_friendly_decrease: i32,
    pub pet_status_support: i32,
    pub pet_attack_support: i32,
    pub pet_damage_support: i32,
    pub pet_support_min_friendly: i32,
    pub pet_support_rate: i32,
    pub pet_attack_exp_to_master: i32,
    pub pet_attack_exp_rate: i32,
    pub pet_lv_rate: i32,
    pub pet_max_stats: i32,
    pub pet_max_atk1: i32,
    pub pet_max_atk2: i32,
    pub pet_no_gvg: i32,
    pub pet_equip_required: i32,
    pub pet_unequip_destroy: i32,
    pub pet_master_dead: i32,
    pub skill_min_damage: i32,
    pub finger_offensive_type: i32,
    pub heal_exp: i32,
    pub max_heal_lv: i32,
    pub max_heal: i32,
    pub resurrection_exp: i32,
    pub shop_exp: i32,
    pub combo_delay_rate: i32,
    pub item_check: i32,
    pub item_use_interval: i32,
    pub cashfood_use_interval: i32,
    pub wedding_modifydisplay: i32,
    pub wedding_ignorepalette: i32,
    pub xmas_ignorepalette: i32,
    pub summer_ignorepalette: i32,
    pub hanbok_ignorepalette: i32,
    pub oktoberfest_ignorepalette: i32,
    pub natural_healhp_interval: i32,
    pub natural_healsp_interval: i32,
    pub natural_heal_skill_interval: i32,
    pub natural_heal_weight_rate: i32,
    pub arrow_decrement: i32,
    pub ammo_unequip: i32,
    pub ammo_check_weapon: i32,
    pub max_aspd: i32,
    pub max_walk_speed: i32,
    pub max_hp_lv99: i32,
    pub max_hp_lv150: i32,
    pub max_hp: i32,
    pub max_sp: i32,
    pub max_lv: i32,
    pub aura_lv: i32,
    pub max_parameter: i32,
    pub max_baby_parameter: i32,
    pub max_cart_weight: i32,
    pub skill_log: i32,
    pub battle_log: i32,
    pub etc_log: i32,
    pub save_clothcolor: i32,
    pub undead_detect_type: i32,
    pub auto_counter_type: i32,
    pub min_hitrate: i32,
    pub max_hitrate: i32,
    pub agi_penalty_target: i32,
    pub agi_penalty_type: i32,
    pub agi_penalty_count: i32,
    pub agi_penalty_num: i32,
    pub vit_penalty_target: i32,
    pub vit_penalty_type: i32,
    pub vit_penalty_count: i32,
    pub vit_penalty_num: i32,
    pub weapon_defense_type: i32,
    pub magic_defense_type: i32,
    pub skill_reiteration: i32,
    pub skill_nofootset: i32,
    pub pc_cloak_check_type: i32,
    pub monster_cloak_check_type: i32,
    pub estimation_type: i32,
    pub gvg_short_damage_rate: i32,
    pub gvg_long_damage_rate: i32,
    pub gvg_weapon_damage_rate: i32,
    pub gvg_magic_damage_rate: i32,
    pub gvg_misc_damage_rate: i32,
    pub gvg_flee_penalty: i32,
    pub pk_short_damage_rate: i32,
    pub pk_long_damage_rate: i32,
    pub pk_weapon_damage_rate: i32,
    pub pk_magic_damage_rate: i32,
    pub pk_misc_damage_rate: i32,
    pub mob_changetarget_byskill: i32,
    pub attack_direction_change: i32,
    pub land_skill_limit: i32,
    pub monster_class_change_recover: i32,
    pub produce_item_name_input: i32,
    pub display_skill_fail: i32,
    pub chat_warpportal: i32,
    pub mob_warp: i32,
    pub dead_branch_active: i32,
    pub vending_max_value: i32,
    pub vending_over_max: i32,
    pub vending_tax: i32,
    pub vending_tax_min: i32,
    pub show_steal_in_same_party: i32,
    pub party_share_type: i32,
    pub party_hp_mode: i32,
}

/// Konfigurations-Loader: liest YAML-Dateien aus conf/ und wendet conf/import/ als Override an.
#[derive(Debug, Clone, Default)]
pub struct ConfigLoader {
    /// Basis-Pfad zum conf/ Verzeichnis.
    conf_dir: PathBuf,
    /// Geparste Config-Werte (Schlüssel -> Wert).
    values: BTreeMap<String, ConfigValue>,
    /// Battle-Config (typisiert).
    battle_config: BattleConfig,
}

impl ConfigLoader {
    /// Erstellt einen neuen ConfigLoader mit dem angegebenen conf-Verzeichnis.
    pub fn new<P: AsRef<Path>>(conf_dir: P) -> Self {
        Self {
            conf_dir: conf_dir.as_ref().to_path_buf(),
            ..Default::default()
        }
    }

    /// Lädt eine einzelne YAML-Konfigurationsdatei und merged die Werte.
    pub fn load_file(&mut self, path: &Path) -> Result<(), ConfigError> {
        let content =
            std::fs::read_to_string(path).map_err(|e| ConfigError::IoError(path.to_path_buf(), e.to_string()))?;

        let map: BTreeMap<String, ConfigValue> = serde_yaml::from_str(&content).map_err(|e| {
            let line = e.location().map(|l| l.line()).unwrap_or(0);
            ConfigError::ParseError(path.to_path_buf(), line, e.to_string())
        })?;

        for (key, value) in map {
            self.values.insert(key, value);
        }

        Ok(())
    }

    /// Lädt alle conf/*.conf und conf/battle/*.conf Dateien, dann wendet
    /// conf/import/*.conf als Override an (import hat Vorrang).
    pub fn load_all(&mut self) -> Result<(), ConfigError> {
        // 1. Lade Haupt-Config-Dateien
        for entry in
            std::fs::read_dir(&self.conf_dir).map_err(|e| ConfigError::IoError(self.conf_dir.clone(), e.to_string()))?
        {
            let entry = entry.map_err(|e| ConfigError::IoError(self.conf_dir.clone(), e.to_string()))?;
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|ext| ext == "conf") {
                if let Err(e) = self.load_file(&path) {
                    warn!(
                        "Config-Datei uebersprungen (kein valides YAML): {}: {e}",
                        path.display()
                    );
                    continue;
                }
            }
        }

        // 2. Lade battle/*.conf Dateien
        let battle_dir = self.conf_dir.join("battle");
        if battle_dir.is_dir() {
            for entry in
                std::fs::read_dir(&battle_dir).map_err(|e| ConfigError::IoError(battle_dir.clone(), e.to_string()))?
            {
                let entry = entry.map_err(|e| ConfigError::IoError(battle_dir.clone(), e.to_string()))?;
                let path = entry.path();
                if path.is_file() && path.extension().is_some_and(|ext| ext == "conf") {
                    if let Err(e) = self.load_file(&path) {
                        warn!(
                            "Config-Datei uebersprungen (kein valides YAML): {}: {e}",
                            path.display()
                        );
                        continue;
                    }
                }
            }
        }

        // 3. Lade import/ als Override (hat Vorrang)
        let import_dir = self.conf_dir.join("import");
        if import_dir.is_dir() {
            for entry in
                std::fs::read_dir(&import_dir).map_err(|e| ConfigError::IoError(import_dir.clone(), e.to_string()))?
            {
                let entry = entry.map_err(|e| ConfigError::IoError(import_dir.clone(), e.to_string()))?;
                let path = entry.path();
                if path.is_file() && path.extension().is_some_and(|ext| ext == "conf") {
                    if let Err(e) = self.load_file(&path) {
                        warn!(
                            "Config-Datei uebersprungen (kein valides YAML): {}: {e}",
                            path.display()
                        );
                        continue;
                    }
                }
            }
            // Auch battle/import/ falls vorhanden
            let battle_import_dir = import_dir.join("battle");
            if battle_import_dir.is_dir() {
                for entry in std::fs::read_dir(&battle_import_dir)
                    .map_err(|e| ConfigError::IoError(battle_import_dir.clone(), e.to_string()))?
                {
                    let entry = entry.map_err(|e| ConfigError::IoError(battle_import_dir.clone(), e.to_string()))?;
                    let path = entry.path();
                    if path.is_file() && path.extension().is_some_and(|ext| ext == "conf") {
                        if let Err(e) = self.load_file(&path) {
                            warn!(
                                "Config-Datei uebersprungen (kein valides YAML): {}: {e}",
                                path.display()
                            );
                            continue;
                        }
                    }
                }
            }
        }

        // 4. BattleConfig aus den gemergten Werten aufbauen
        self.build_battle_config()?;

        Ok(())
    }

    /// Baut die typisierte BattleConfig aus den gemergten Config-Werten.
    fn build_battle_config(&mut self) -> Result<(), ConfigError> {
        let mut config = BattleConfig::default();

        // Jedes Feld wird aus self.values gelesen, falls vorhanden
        macro_rules! load_field {
            ($field:ident) => {
                if let Some(ConfigValue::Int(v)) = self.values.get(stringify!($field)) {
                    config.$field = i32::try_from(*v)
                        .map_err(|_| ConfigError::ValueOutOfRange(stringify!($field).to_string(), (*v).to_string()))?;
                } else if let Some(ConfigValue::Bool(b)) = self.values.get(stringify!($field)) {
                    config.$field = if *b { 1 } else { 0 };
                }
            };
        }

        load_field!(warp_point_debug);
        load_field!(enable_critical);
        load_field!(mob_critical_rate);
        load_field!(critical_rate);
        load_field!(enable_baseatk);
        load_field!(enable_baseatk_renewal);
        load_field!(enable_perfect_flee);
        load_field!(cast_rate);
        load_field!(delay_rate);
        load_field!(delay_dependon_dex);
        load_field!(delay_dependon_agi);
        load_field!(sdelay_attack_enable);
        load_field!(left_cardfix_to_right);
        load_field!(cardfix_monster_physical);
        load_field!(skill_add_range);
        load_field!(skill_out_range_consume);
        load_field!(skill_amotion_leniency);
        load_field!(skillrange_by_distance);
        load_field!(use_weapon_skill_range);
        load_field!(pc_damage_delay_rate);
        load_field!(defnotenemy);
        load_field!(vs_traps_bctall);
        load_field!(traps_setting);
        load_field!(clear_unit_ondeath);
        load_field!(clear_unit_onwarp);
        load_field!(random_monster_checklv);
        load_field!(attr_recover);
        load_field!(item_auto_get);
        load_field!(flooritem_lifetime);
        load_field!(first_attack_loot_bonus);
        load_field!(mvp_to_loot_priority);
        load_field!(item_first_get_time);
        load_field!(item_second_get_time);
        load_field!(item_third_get_time);
        load_field!(mvp_item_first_get_time);
        load_field!(mvp_item_second_get_time);
        load_field!(mvp_item_third_get_time);
        load_field!(base_exp_rate);
        load_field!(job_exp_rate);
        load_field!(drop_rate0item);
        load_field!(death_penalty_type);
        load_field!(death_penalty_base);
        load_field!(death_penalty_job);
        load_field!(pvp_exp);
        load_field!(gtb_sc_immunity);
        load_field!(zeny_penalty);
        load_field!(restart_hp_rate);
        load_field!(restart_sp_rate);
        load_field!(mvp_exp_rate);
        load_field!(mvp_hp_rate);
        load_field!(monster_hp_rate);
        load_field!(view_range_rate);
        load_field!(chase_range_rate);
        load_field!(atc_spawn_quantity_limit);
        load_field!(atc_slave_clone_limit);
        load_field!(partial_name_scan);
        load_field!(skillfree);
        load_field!(skillup_limit);
        load_field!(wp_rate);
        load_field!(pp_rate);
        load_field!(monster_active_enable);
        load_field!(monster_damage_delay_rate);
        load_field!(monster_loot_type);
        load_field!(mob_skill_rate);
        load_field!(mob_skill_delay);
        load_field!(mob_count_rate);
        load_field!(no_spawn_on_player);
        load_field!(force_random_spawn);
        load_field!(mob_spawn_delay);
        load_field!(plant_spawn_delay);
        load_field!(boss_spawn_delay);
        load_field!(slaves_inherit_mode);
        load_field!(slaves_inherit_speed);
        load_field!(summons_trigger_autospells);
        load_field!(pc_walk_delay_rate);
        load_field!(walk_delay_rate);
        load_field!(multihit_delay);
        load_field!(infinite_endure);
        load_field!(quest_skill_learn);
        load_field!(quest_skill_reset);
        load_field!(basic_skill_check);
        load_field!(guild_emperium_check);
        load_field!(guild_exp_limit);
        load_field!(guild_max_castles);
        load_field!(guild_skill_relog_delay);
        load_field!(guild_skill_relog_type);
        load_field!(emergency_call);
        load_field!(guild_aura);
        load_field!(pc_invincible_time);
        load_field!(pet_catch_rate);
        load_field!(pet_rename);
        load_field!(pet_friendly_rate);
        load_field!(pet_hungry_delay_rate);
        load_field!(pet_hungry_friendly_decrease);
        load_field!(pet_status_support);
        load_field!(pet_attack_support);
        load_field!(pet_damage_support);
        load_field!(pet_support_min_friendly);
        load_field!(pet_support_rate);
        load_field!(pet_attack_exp_to_master);
        load_field!(pet_attack_exp_rate);
        load_field!(pet_lv_rate);
        load_field!(pet_max_stats);
        load_field!(pet_max_atk1);
        load_field!(pet_max_atk2);
        load_field!(pet_no_gvg);
        load_field!(pet_equip_required);
        load_field!(pet_unequip_destroy);
        load_field!(pet_master_dead);
        load_field!(skill_min_damage);
        load_field!(finger_offensive_type);
        load_field!(heal_exp);
        load_field!(max_heal_lv);
        load_field!(max_heal);
        load_field!(resurrection_exp);
        load_field!(shop_exp);
        load_field!(combo_delay_rate);
        load_field!(item_check);
        load_field!(item_use_interval);
        load_field!(cashfood_use_interval);
        load_field!(wedding_modifydisplay);
        load_field!(wedding_ignorepalette);
        load_field!(xmas_ignorepalette);
        load_field!(summer_ignorepalette);
        load_field!(hanbok_ignorepalette);
        load_field!(oktoberfest_ignorepalette);
        load_field!(natural_healhp_interval);
        load_field!(natural_healsp_interval);
        load_field!(natural_heal_skill_interval);
        load_field!(natural_heal_weight_rate);
        load_field!(arrow_decrement);
        load_field!(ammo_unequip);
        load_field!(ammo_check_weapon);
        load_field!(max_aspd);
        load_field!(max_walk_speed);
        load_field!(max_hp_lv99);
        load_field!(max_hp_lv150);
        load_field!(max_hp);
        load_field!(max_sp);
        load_field!(max_lv);
        load_field!(aura_lv);
        load_field!(max_parameter);
        load_field!(max_baby_parameter);
        load_field!(max_cart_weight);
        load_field!(skill_log);
        load_field!(battle_log);
        load_field!(etc_log);
        load_field!(save_clothcolor);
        load_field!(undead_detect_type);
        load_field!(auto_counter_type);
        load_field!(min_hitrate);
        load_field!(max_hitrate);
        load_field!(agi_penalty_target);
        load_field!(agi_penalty_type);
        load_field!(agi_penalty_count);
        load_field!(agi_penalty_num);
        load_field!(vit_penalty_target);
        load_field!(vit_penalty_type);
        load_field!(vit_penalty_count);
        load_field!(vit_penalty_num);
        load_field!(weapon_defense_type);
        load_field!(magic_defense_type);
        load_field!(skill_reiteration);
        load_field!(skill_nofootset);
        load_field!(pc_cloak_check_type);
        load_field!(monster_cloak_check_type);
        load_field!(estimation_type);
        load_field!(gvg_short_damage_rate);
        load_field!(gvg_long_damage_rate);
        load_field!(gvg_weapon_damage_rate);
        load_field!(gvg_magic_damage_rate);
        load_field!(gvg_misc_damage_rate);
        load_field!(gvg_flee_penalty);
        load_field!(pk_short_damage_rate);
        load_field!(pk_long_damage_rate);
        load_field!(pk_weapon_damage_rate);
        load_field!(pk_magic_damage_rate);
        load_field!(pk_misc_damage_rate);
        load_field!(mob_changetarget_byskill);
        load_field!(attack_direction_change);
        load_field!(land_skill_limit);
        load_field!(monster_class_change_recover);
        load_field!(produce_item_name_input);
        load_field!(display_skill_fail);
        load_field!(chat_warpportal);
        load_field!(mob_warp);
        load_field!(dead_branch_active);
        load_field!(vending_max_value);
        load_field!(vending_over_max);
        load_field!(vending_tax);
        load_field!(vending_tax_min);
        load_field!(show_steal_in_same_party);
        load_field!(party_share_type);
        load_field!(party_hp_mode);

        self.battle_config = config;
        Ok(())
    }

    /// Gibt einen einzelnen Config-Wert als i64 zurück.
    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.values.get(key) {
            Some(&ConfigValue::Int(v)) => Some(v),
            Some(&ConfigValue::Bool(b)) => Some(if b { 1 } else { 0 }),
            _ => None,
        }
    }

    /// Gibt einen einzelnen Config-Wert als String zurück.
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.values.get(key).and_then(|v| match v {
            ConfigValue::Str(s) => Some(s.as_str()),
            _ => None,
        })
    }

    /// Gibt einen einzelnen Config-Wert als bool zurück.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.values.get(key) {
            Some(&ConfigValue::Bool(b)) => Some(b),
            Some(&ConfigValue::Int(v)) => Some(v != 0),
            _ => None,
        }
    }

    /// Gibt die typisierte BattleConfig zurück.
    pub fn battle_config(&self) -> &BattleConfig {
        &self.battle_config
    }

    /// Gibt alle rohen Config-Werte zurück.
    pub fn values(&self) -> &BTreeMap<String, ConfigValue> {
        &self.values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_temp_conf_dir() -> Result<tempfile::TempDir, std::io::Error> {
        tempfile::tempdir()
    }

    fn write_conf_file(dir: &tempfile::TempDir, filename: &str, content: &str) -> Result<PathBuf, std::io::Error> {
        let path = dir.path().join(filename);
        std::fs::write(&path, content)?;
        Ok(path)
    }

    #[test]
    fn config_error_display() {
        let err = ConfigError::FileNotFound(PathBuf::from("test.conf"));
        assert!(err.to_string().contains("test.conf"));
    }

    #[test]
    fn config_value_int() {
        let v = ConfigValue::Int(42);
        assert!(matches!(v, ConfigValue::Int(42)));
    }

    #[test]
    fn config_value_bool() {
        let v = ConfigValue::Bool(true);
        assert!(matches!(v, ConfigValue::Bool(true)));
    }

    #[test]
    fn config_value_str() {
        let v = ConfigValue::Str("hello".to_string());
        assert!(matches!(v, ConfigValue::Str(s) if s == "hello"));
    }

    #[test]
    fn battle_config_default_all_zero() {
        let config = BattleConfig::default();
        assert_eq!(config.max_aspd, 0);
        assert_eq!(config.base_exp_rate, 0);
        assert_eq!(config.max_hp, 0);
        assert_eq!(config.party_hp_mode, 0);
    }

    #[test]
    fn load_single_conf_file() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let dir = make_temp_conf_dir()?;
        let path = write_conf_file(&dir, "test.conf", "max_aspd: 196\nbase_exp_rate: 100\n")?;

        let mut loader = ConfigLoader::new(dir.path());
        loader.load_file(&path)?;

        assert_eq!(loader.get_int("max_aspd"), Some(196));
        assert_eq!(loader.get_int("base_exp_rate"), Some(100));
        Ok(())
    }

    #[test]
    fn bool_as_int() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let dir = make_temp_conf_dir()?;
        let path = write_conf_file(&dir, "test.conf", "pet_rename: 1\n")?;

        let mut loader = ConfigLoader::new(dir.path());
        loader.load_file(&path)?;

        assert_eq!(loader.get_int("pet_rename"), Some(1));
        Ok(())
    }

    #[test]
    fn import_overrides_main_config() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let dir = make_temp_conf_dir()?;

        // Haupt-Config
        write_conf_file(&dir, "battle.conf", "max_aspd: 150\nbase_exp_rate: 50\n")?;

        // Import-Config überschreibt
        let import_dir = dir.path().join("import");
        std::fs::create_dir_all(&import_dir)?;
        write_conf_file(&dir, "import/battle.conf", "max_aspd: 196\nbase_exp_rate: 100\n")?;
        // Korrektur: die Datei muss im import/ Verzeichnis liegen, nicht im Root
        let _ = std::fs::remove_file(dir.path().join("import/battle.conf"));
        write_conf_file(&dir, "import/battle.conf", "max_aspd: 196\nbase_exp_rate: 100\n")?;

        let mut loader = ConfigLoader::new(dir.path());
        loader.load_all()?;

        // Import-Werte müssen gewinnen
        assert_eq!(loader.get_int("max_aspd"), Some(196));
        assert_eq!(loader.get_int("base_exp_rate"), Some(100));
        assert_eq!(loader.battle_config().max_aspd, 196);
        assert_eq!(loader.battle_config().base_exp_rate, 100);
        Ok(())
    }

    #[test]
    fn battle_config_from_yaml() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let dir = make_temp_conf_dir()?;
        let battle_dir = dir.path().join("battle");
        std::fs::create_dir_all(&battle_dir)?;
        write_conf_file(
            &dir,
            "battle/battle.conf",
            "max_aspd: 196\nmax_hp: 99999\nparty_hp_mode: 1\n",
        )?;

        let mut loader = ConfigLoader::new(dir.path());
        loader.load_all()?;

        let bc = loader.battle_config();
        assert_eq!(bc.max_aspd, 196);
        assert_eq!(bc.max_hp, 99999);
        assert_eq!(bc.party_hp_mode, 1);
        Ok(())
    }

    #[test]
    fn missing_file_returns_error() -> Result<(), std::io::Error> {
        let dir = make_temp_conf_dir()?;
        let mut loader = ConfigLoader::new(dir.path());
        let result = loader.load_file(Path::new("nonexistent.conf"));
        assert!(result.is_err());
        Ok(())
    }
}
