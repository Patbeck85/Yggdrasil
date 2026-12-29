//! Trait-Statistiken für 4th-Job-Skalierung.
//!
//! Diese Struktur wurde aus `rathena-map/src/player_entity.rs` migriert,
//! um sie in `rathena-game` für die Schadensformel verwenden zu können.

use serde::{Deserialize, Serialize};

/// Trait-Statistiken für 4th-Job-Skalierung.
///
/// Diese Stats werden verwendet, um die Schadensformel zu skalieren:
/// - `pow` skaliert P.ATK (physische Angriffe)
/// - `spl` skaliert S.MATK (magische Angriffe)
/// - `con` und `sta` erhöhen physische Resistenz
/// - `wis` erhöht magische Resistenz
/// - `crt` liefert Kritische-Treffer-Wahrscheinlichkeit
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TraitStats {
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    /// SPL — Magie-Potenz, skaliert S.MATK bei 4th-Job-Magieskills.
    pub spl: u16,
    /// POW — Körperkraft, skaliert P.ATK bei 4th-Job-Waffenskills.
    pub pow: u16,
    /// CON — Konstitution, erhöht physische/magische Resistenz.
    pub con: u16,
    /// CRT — Kritische Trefferwahrscheinlichkeit.
    pub crt: u16,
    /// STA — Ausdauer, erhöht physische Resistenz.
    pub sta: u16,
    /// WIS — Weisheit, erhöht magische Resistenz (MRES).
    pub wis: u16,
}
