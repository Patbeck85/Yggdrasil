//! rathena-game — Pure game rules for rAthena.
//!
//! This crate contains deterministic, side-effect-free game logic:
//! no Tokio, no sqlx, no network, no packet encoding, no session.
//!
//! The pilot scope is the Item domain:
//! - Consumability rules (item type → behaviour)
//! - Equip rules (level, gender, already-equipped)
//! - Stack arithmetic (checked subtraction, remainder)
//!
//! Combat System (Phase 3):
//! - Damage formulas (physical, magical, Pre-Renewal, Renewal)
//! - Trait scaling (POW, SPL, CON, STA, WIS, CRT)

pub mod combat;
pub mod traits;

/// Placeholder to ensure the crate compiles and has a test target.
/// Will be replaced by extracted rules in Schritt 4–6.
pub fn placeholder() -> &'static str {
    "rathena-game scaffold"
}

// ============================================================================
// Item-Regeln — Konsumierbarkeit (Schritt 4)
// Referenz: vendor/rathena-ref/src/common/mmo.hpp, e_item_type (Zeile 224+)
// ============================================================================

/// rAthena item type enum (e_item_type from vendor/rathena-ref/src/common/mmo.hpp).
/// Values match the IT_* constants in the reference:
///   IT_HEALING=0, IT_UNKNOWN=1, IT_USABLE=2, IT_ETC=3, IT_ARMOR=4,
///   IT_WEAPON=5, IT_CARD=6, IT_PET_EGG=7, IT_PET_ARMOR=8, IT_AMMO=10,
///   IT_DELAY_CONSUME=11, IT_CASH=18.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// Potion / Nahrung — konsumierbar.
    Healing,
    /// Unbekannt.
    Unknown,
    /// Gebrauchsgut (Scroll, Flügel, ...) — konsumierbar.
    Usable,
    /// Sonstiges (Materialien, ...) — nicht konsumierbar.
    Etc,
    /// Rüstung — nicht konsumierbar (ausrüstbar).
    Armor,
    /// Waffe — nicht konsumierbar (ausrüstbar).
    Weapon,
    /// Karte — nicht konsumierbar (ausrüstbar).
    Card,
    /// Pet-Ei.
    PetEgg,
    /// Pet-Rüstung.
    PetArmor,
    /// Munition.
    Ammo,
    /// Verzögerter Verbrauch.
    DelayConsume,
    /// Cash-Item — konsumierbar.
    Cash,
}

/// Prüft, ob ein Item-Typ konsumierbar ist.
///
/// Konsumierbar sind nur: Healing, Usable, Cash (gemäß rAthena `pc_useitem`
/// / `pc_isUseitem` in vendor/rathena-ref/src/map/pc.cpp).
pub fn is_consumable(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Healing | ItemKind::Usable | ItemKind::Cash)
}

// ============================================================================
// Item-Regeln — Equip (Schritt 5)
// Referenz: vendor/rathena-ref/src/map/pc.cpp, pc_isequip (Zeile 1850+)
// ============================================================================

/// Geschlecht (für Equip-Checks, aus rAthena `sex` Feld).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gender {
    Male,
    Female,
    /// Kein Geschlechts-Limit ("Both").
    Both,
}

/// Charakter-Daten für Equip-Checks (eigenes Struct, keine rathena-db-Abhängigkeit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CharacterData {
    pub base_level: u32,
    pub sex: Gender,
}

/// Item-Daten für Equip-Checks (eigenes Struct, keine rathena-db-Abhängigkeit).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemEquipData {
    pub item_kind: ItemKind,
    pub equip_level_min: Option<u32>,
    pub equip_level_max: Option<u32>,
    pub gender: Option<Gender>,
    pub weight: u32,
}

/// Ergebnis eines Equip-Versuchs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipOutcome {
    /// Item kann ausgerüstet werden; `sprite` ist die View-ID für den ACK.
    Equipped { sprite: u16 },
    /// Item kann nicht ausgerüstet werden.
    Rejected,
}

/// Prüft, ob ein Item an einen Charakter anlegbar ist.
///
/// Gemäß rAthena `pc_isequip` (vendor/rathena-ref/src/map/pc.cpp, Zeile 1850+):
///  * Item darf nicht bereits ausgerüstet sein (`item_equip != 0` → abgelehnt).
///  * Typ muss ausrüstbar sein (Waffe, Rüstung oder Munition).
///  * `equip_level_min` / `equip_level_max` gegen Charakter-Level prüfen.
///  * Geschlechts-Restriktion aus `item.gender` prüfen.
///  * Gewicht prüfen (`max_weight` als Parameter, nicht hardcodiert).
///
/// Abweichungen von rAthena (bewusst vereinfacht, im Commit dokumentiert):
///  * Kein Spirit-of-Super-Novice-Bonus.
///  * Kein "broken equip" Check (attribute == 1).
///  * Kein `itemdb_isNoEquip` Check (restricted items).
///  * Kein Ammo-spezifischer Weapon-Typ-Check (W_BOW etc.).
pub fn check_equipable(char: &CharacterData, item: &ItemEquipData, item_equip: u8, max_weight: u32) -> EquipOutcome {
    // Item darf nicht bereits ausgerüstet sein
    if item_equip != 0 {
        return EquipOutcome::Rejected;
    }

    // Typ muss ausrüstbar sein (Waffe, Rüstung oder Munition)
    let is_equippable = matches!(item.item_kind, ItemKind::Armor | ItemKind::Weapon | ItemKind::Ammo);
    if !is_equippable {
        return EquipOutcome::Rejected;
    }

    // EquipLevelMin prüfen
    if let Some(min_level) = item.equip_level_min {
        if char.base_level < min_level {
            return EquipOutcome::Rejected;
        }
    }

    // EquipLevelMax prüfen
    if let Some(max_level) = item.equip_level_max {
        if char.base_level > max_level {
            return EquipOutcome::Rejected;
        }
    }

    // Geschlechts-Restriktion prüfen
    if let Some(gender) = item.gender {
        if gender != Gender::Both && gender != char.sex {
            return EquipOutcome::Rejected;
        }
    }

    // Gewicht prüfen (max_weight als Parameter, nicht hardcodiert)
    if item.weight > max_weight {
        return EquipOutcome::Rejected;
    }

    EquipOutcome::Equipped { sprite: 0 }
}

// ============================================================================
// Item-Regeln — Stack-Arithmetik (Schritt 6)
// Referenz: rAthena pc_useitem (vendor/rathena-ref/src/map/pc.cpp)
// ============================================================================

/// Fehler bei der Stack-Arithmetik.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StackError {
    /// Nicht genug Menge vorhanden (`amount < consume`).
    #[error("nicht genug Menge: {available} vorhanden, {requested} benötigt")]
    InsufficientAmount { available: u32, requested: u32 },
    /// Überlauf bei der Subtraktion (sollte nie auftreten, da amount >= consume).
    #[error("Überlauf bei der Stack-Berechnung")]
    Overflow,
}

/// Verarbeitet den Verbrauch einer Item-Menge mit checked Arithmetik.
///
/// Prüft, ob `amount >= consume`, und berechnet den Restbetrag `remaining = amount - consume`.
/// Gibt `Err(StackError::InsufficientAmount)` zurück, wenn nicht genug Menge vorhanden ist.
/// Gibt `Err(StackError::Overflow)` zurück, wenn die Subtraktion überlaufen würde
/// (sollte nie auftreten, da `amount >= consume` geprüft wird).
pub fn consume_amount(amount: u32, consume: u32) -> Result<u32, StackError> {
    if amount < consume {
        return Err(StackError::InsufficientAmount {
            available: amount,
            requested: consume,
        });
    }
    amount.checked_sub(consume).ok_or(StackError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_returns_string() {
        assert_eq!(placeholder(), "rathena-game scaffold");
    }

    // -----------------------------------------------------------------------
    // is_consumable Tests — alle Typwerte aus rAthena (vendor/rathena-ref/src/common/mmo.hpp)
    // -----------------------------------------------------------------------

    #[test]
    fn consumable_types() {
        // Konsumierbar: Healing, Usable, Cash
        assert!(is_consumable(ItemKind::Healing), "IT_HEALING muss konsumierbar sein");
        assert!(is_consumable(ItemKind::Usable), "IT_USABLE muss konsumierbar sein");
        assert!(is_consumable(ItemKind::Cash), "IT_CASH muss konsumierbar sein");
    }

    #[test]
    fn non_consumable_types() {
        // Nicht konsumierbar: alle anderen
        assert!(
            !is_consumable(ItemKind::Unknown),
            "IT_UNKNOWN darf nicht konsumierbar sein"
        );
        assert!(!is_consumable(ItemKind::Etc), "IT_ETC darf nicht konsumierbar sein");
        assert!(!is_consumable(ItemKind::Armor), "IT_ARMOR darf nicht konsumierbar sein");
        assert!(
            !is_consumable(ItemKind::Weapon),
            "IT_WEAPON darf nicht konsumierbar sein"
        );
        assert!(!is_consumable(ItemKind::Card), "IT_CARD darf nicht konsumierbar sein");
        assert!(
            !is_consumable(ItemKind::PetEgg),
            "IT_PET_EGG darf nicht konsumierbar sein"
        );
        assert!(
            !is_consumable(ItemKind::PetArmor),
            "IT_PET_ARMOR darf nicht konsumierbar sein"
        );
        assert!(!is_consumable(ItemKind::Ammo), "IT_AMMO darf nicht konsumierbar sein");
        assert!(
            !is_consumable(ItemKind::DelayConsume),
            "IT_DELAY_CONSUME darf nicht konsumierbar sein"
        );
    }

    #[test]
    fn all_item_kinds_covered() {
        // Stellt sicher, dass alle rAthena-Item-Typen im Enum vertreten sind.
        // (Kompilierprüfung: das Match unten muss vollständig sein.)
        fn exhaustive(kind: ItemKind) -> bool {
            match kind {
                ItemKind::Healing => true,
                ItemKind::Unknown => true,
                ItemKind::Usable => true,
                ItemKind::Etc => true,
                ItemKind::Armor => true,
                ItemKind::Weapon => true,
                ItemKind::Card => true,
                ItemKind::PetEgg => true,
                ItemKind::PetArmor => true,
                ItemKind::Ammo => true,
                ItemKind::DelayConsume => true,
                ItemKind::Cash => true,
            }
        }
        // Wenn ein neuer Typ hinzukommt, muss das Match hier angepasst werden.
        // (Rust-Compiler-Zwang.)
        assert!(exhaustive(ItemKind::Healing));
        assert!(exhaustive(ItemKind::Cash));
    }

    // -----------------------------------------------------------------------
    // check_equipable Tests — Level, Geschlecht, bereits ausgerüstet, Typ, Gewicht
    // -----------------------------------------------------------------------

    fn char_male(level: u32) -> CharacterData {
        CharacterData {
            base_level: level,
            sex: Gender::Male,
        }
    }

    fn char_female(level: u32) -> CharacterData {
        CharacterData {
            base_level: level,
            sex: Gender::Female,
        }
    }

    fn item_weapon() -> ItemEquipData {
        ItemEquipData {
            item_kind: ItemKind::Weapon,
            equip_level_min: None,
            equip_level_max: None,
            gender: None,
            weight: 100,
        }
    }

    #[test]
    fn equip_weapon_accepted() {
        let char = char_male(50);
        let item = item_weapon();
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "IT_WEAPON mit erfülltem Level muss akzeptiert werden"
        );
    }

    #[test]
    fn equip_etc_rejected() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.item_kind = ItemKind::Etc;
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Rejected,
            "IT_ETC darf nicht ausgerüstet werden"
        );
    }

    #[test]
    fn equip_already_equipped_rejected() {
        let char = char_male(50);
        let item = item_weapon();
        assert_eq!(
            check_equipable(&char, &item, 1, 25000),
            EquipOutcome::Rejected,
            "Bereits ausgestattetes Item darf nicht erneut ausgerüstet werden"
        );
    }

    #[test]
    fn equip_level_too_low_rejected() {
        let char = char_male(5);
        let mut item = item_weapon();
        item.equip_level_min = Some(10);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Rejected,
            "Level 5 darf Item mit Level 10 nicht ausrüsten"
        );
    }

    #[test]
    fn equip_level_exact_min_accepted() {
        let char = char_male(10);
        let mut item = item_weapon();
        item.equip_level_min = Some(10);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "Level 10 darf Item mit equip_level_min=10 ausrüsten"
        );
    }

    #[test]
    fn equip_level_too_high_rejected() {
        let char = char_male(100);
        let mut item = item_weapon();
        item.equip_level_max = Some(50);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Rejected,
            "Level 100 darf Item mit equip_level_max=50 nicht ausrüsten"
        );
    }

    #[test]
    fn equip_level_exact_max_accepted() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.equip_level_max = Some(50);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "Level 50 darf Item mit equip_level_max=50 ausrüsten"
        );
    }

    #[test]
    fn equip_gender_male_item_on_male_accepted() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.gender = Some(Gender::Male);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "Männlicher Char darf Männer-Item tragen"
        );
    }

    #[test]
    fn equip_gender_male_item_on_female_rejected() {
        let char = char_female(50);
        let mut item = item_weapon();
        item.gender = Some(Gender::Male);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Rejected,
            "Weiblicher Char darf Männer-Item nicht tragen"
        );
    }

    #[test]
    fn equip_gender_both_accepted() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.gender = Some(Gender::Both);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "Both-Geschlecht darf von jedem getragen werden"
        );
    }

    #[test]
    fn equip_weight_exact_max_accepted() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.weight = 25000;
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Equipped { sprite: 0 },
            "Gewicht genau auf der Grenze muss akzeptiert werden"
        );
    }

    #[test]
    fn equip_weight_over_max_rejected() {
        let char = char_male(50);
        let mut item = item_weapon();
        item.weight = 25001;
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipOutcome::Rejected,
            "Gewicht über der Grenze muss abgelehnt werden"
        );
    }

    // -----------------------------------------------------------------------
    // consume_amount Tests — Restbetrag 0, Überlauf, Menge > Bestand, Menge 0
    // -----------------------------------------------------------------------

    #[test]
    fn consume_amount_exact_returns_zero() {
        // amount == consume → remaining == 0
        assert_eq!(consume_amount(5, 5), Ok(0), "5 - 5 muss 0 ergeben");
    }

    #[test]
    fn consume_amount_partial_returns_remainder() {
        // amount > consume → remaining > 0
        assert_eq!(consume_amount(10, 3), Ok(7), "10 - 3 muss 7 ergeben");
    }

    #[test]
    fn consume_amount_insufficient_returns_error() {
        // amount < consume → InsufficientAmount
        let result = consume_amount(2, 5);
        assert!(
            matches!(
                result,
                Err(StackError::InsufficientAmount {
                    available: 2,
                    requested: 5
                })
            ),
            "Menge größer als Bestand muss InsufficientAmount liefern"
        );
    }

    #[test]
    fn consume_amount_zero_consume_returns_same() {
        // consume == 0 → remaining == amount
        assert_eq!(consume_amount(100, 0), Ok(100), "100 - 0 muss 100 ergeben");
    }

    #[test]
    fn consume_amount_zero_amount_zero_consume_returns_zero() {
        // amount == 0, consume == 0 → remaining == 0
        assert_eq!(consume_amount(0, 0), Ok(0), "0 - 0 muss 0 ergeben");
    }

    #[test]
    fn consume_amount_zero_amount_positive_consume_returns_insufficient() {
        // amount == 0, consume > 0 → InsufficientAmount
        let result = consume_amount(0, 1);
        assert!(
            matches!(
                result,
                Err(StackError::InsufficientAmount {
                    available: 0,
                    requested: 1
                })
            ),
            "0 verfügbar, 1 benötigt muss InsufficientAmount liefern"
        );
    }

    #[test]
    fn consume_amount_overflow_impossible() {
        // checked_sub sollte nie überlaufen, da amount >= consume geprüft wird.
        // Aber wir testen den Edge-Case: amount = u32::MAX, consume = 0.
        assert_eq!(
            consume_amount(u32::MAX, 0),
            Ok(u32::MAX),
            "u32::MAX - 0 muss u32::MAX ergeben"
        );
    }
}
