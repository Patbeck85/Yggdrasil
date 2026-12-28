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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_returns_string() {
        assert_eq!(placeholder(), "rathena-game scaffold");
    }
}
