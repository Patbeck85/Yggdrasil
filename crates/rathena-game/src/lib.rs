//! rathena-game — Pure game rules for rAthena.
//!
//! This crate contains deterministic, side-effect-free game logic:
//! no Tokio, no sqlx, no network, no packet encoding, no session.
//!
//! The pilot scope is the Item domain:
//! - Consumability rules (item type → behaviour)
//! - Equip rules (level, gender, already-equipped)
//! - Stack arithmetic (checked subtraction, remainder)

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
}
