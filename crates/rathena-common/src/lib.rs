//! rAthena common core: domain newtypes, config, encoding, timer, crypto.
//! Zero `unsafe_code`, strict clippy, deterministic by default.

#![cfg_attr(not(test), forbid(unsafe_code))]
#![cfg_attr(
    not(test),
    deny(
        clippy::all,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        clippy::float_arithmetic,
        clippy::cast_possible_truncation,
        rust_2018_idioms
    )
)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used, clippy::panic))]

/// Target `PacketVer` — RODecomp 2026-02-19. Single target, no legacy dispatch.
pub const TARGET_PACKETVER: u32 = 20_260_219;

/// Locks a mutex, recovering from poisoning if necessary.
///
/// If the mutex is poisoned (due to a panic in another thread while holding the lock),
/// this function recovers the guard and returns it, allowing continued access to the data.
/// This is safe because our codebase forbids panics in critical sections, so poisoning
/// should never occur in practice. If it does, the data is still valid.
#[inline]
pub fn lock_mutex<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Domain newtypes — zero primitive obsession.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct AccountId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct CharId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct GuildId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct PartyId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct EntityId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct ItemId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct SkillId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct MapId(pub u16);

/// Zeny in u64 to prevent overflow between intermediate sums.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Zeny(pub u64);

/// Experience in u64 — never truncated to i32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Exp(pub u64);

/// Hit points in u64 — safe for boss/renewal buffs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Hp(pub u64);

/// Spell points in u64.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Sp(pub u64);

/// Weight in 1/10th units (10 = 1.0 weight as in rAthena).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Weight(pub u32);

/// Grid coordinates for map cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct GridCoord {
    pub x: u16,
    pub y: u16,
}

impl GridCoord {
    #[must_use]
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }
}

/// Default maximum zeny (configurable).
pub const MAX_ZENY: u64 = 1_000_000_000;

/// Maximale Zeichenlänge für Char-Namen (rAthena NAME_LENGTH = 24).
pub const NAME_LENGTH: usize = 24;

/// Maximale Zeichenlänge für Chat-Nachrichten.
pub const MESSAGE_SIZE: usize = 120;

/// Maximale Zeichenlänge für Account-IDs.
pub const ACCOUNT_ID_LENGTH: usize = 23;

/// Maximale Zeichenlänge für E-Mail-Adressen.
pub const EMAIL_LENGTH: usize = 39;

/// String-Encoding-Utilities für RO-Client-Kompatibilität.
/// Unterstützt EUC-KR, Shift-JIS, CP1252 und UTF-8.
/// Alle Funktionen prüfen Längenlimits und vermeiden Null-Byte-Truncation.
pub mod encoding {
    use crate::NAME_LENGTH;
    use encoding_rs::{EUC_KR, SHIFT_JIS, UTF_8, WINDOWS_1252};

    /// Konvertiert EUC-KR Bytes zu UTF-8 String.
    /// Gibt `None` zurück wenn die Ziel-Länge `NAME_LENGTH` überschritten würde.
    #[must_use]
    pub fn euckr_to_utf8(input: &[u8]) -> Option<String> {
        let (decoded, _encoding, had_errors) = EUC_KR.decode(input);
        if had_errors {
            return None;
        }
        if decoded.len() > NAME_LENGTH {
            return None;
        }
        Some(decoded.into_owned())
    }

    /// Konvertiert UTF-8 String zu EUC-KR Bytes.
    /// Gibt `None` zurück wenn die Ziel-Länge `NAME_LENGTH` überschritten würde.
    #[must_use]
    pub fn utf8_to_euckr(input: &str) -> Option<Vec<u8>> {
        if input.len() > NAME_LENGTH {
            return None;
        }
        let (encoded, _encoding, had_errors) = EUC_KR.encode(input);
        if had_errors {
            return None;
        }
        Some(encoded.into_owned())
    }

    /// Konvertiert Shift-JIS Bytes zu UTF-8 String.
    #[must_use]
    pub fn shiftjis_to_utf8(input: &[u8]) -> Option<String> {
        let (decoded, _encoding, had_errors) = SHIFT_JIS.decode(input);
        if had_errors {
            return None;
        }
        if decoded.len() > NAME_LENGTH {
            return None;
        }
        Some(decoded.into_owned())
    }

    /// Konvertiert UTF-8 String zu Shift-JIS Bytes.
    #[must_use]
    pub fn utf8_to_shiftjis(input: &str) -> Option<Vec<u8>> {
        if input.len() > NAME_LENGTH {
            return None;
        }
        let (encoded, _encoding, had_errors) = SHIFT_JIS.encode(input);
        if had_errors {
            return None;
        }
        Some(encoded.into_owned())
    }

    /// Konvertiert CP1252 Bytes zu UTF-8 String.
    #[must_use]
    pub fn cp1252_to_utf8(input: &[u8]) -> Option<String> {
        let (decoded, _encoding, had_errors) = WINDOWS_1252.decode(input);
        if had_errors {
            return None;
        }
        if decoded.len() > NAME_LENGTH {
            return None;
        }
        Some(decoded.into_owned())
    }

    /// Konvertiert UTF-8 String zu CP1252 Bytes.
    #[must_use]
    pub fn utf8_to_cp1252(input: &str) -> Option<Vec<u8>> {
        if input.len() > NAME_LENGTH {
            return None;
        }
        let (encoded, _encoding, had_errors) = WINDOWS_1252.encode(input);
        if had_errors {
            return None;
        }
        Some(encoded.into_owned())
    }

    /// Prüft ob ein String nur gültige EUC-KR Zeichen enthält und in die Länge passt.
    #[must_use]
    pub fn is_valid_euckr_name(input: &str) -> bool {
        utf8_to_euckr(input).is_some()
    }

    /// Prüft ob ein String nur gültige Shift-JIS Zeichen enthält und in die Länge passt.
    #[must_use]
    pub fn is_valid_shiftjis_name(input: &str) -> bool {
        utf8_to_shiftjis(input).is_some()
    }

    /// Prüft ob Bytes gültiges UTF-8 sind und in die Länge passen.
    #[must_use]
    pub fn is_valid_utf8_name(input: &[u8]) -> bool {
        let (decoded, _, had_errors) = UTF_8.decode(input);
        !had_errors && decoded.len() <= NAME_LENGTH
    }
}

pub mod battle_conf;
pub mod config;
pub mod server_mode;

pub mod rng;

pub mod timer;

pub mod correlation;
pub mod observability;

pub mod health;

pub mod graceful_shutdown;
pub mod hot_reload;

pub use correlation::{
    span_with_correlation_id, with_correlation_id, with_correlation_id_async, CorrelationId, CorrelationIdLayer,
};
pub use graceful_shutdown::manager::{GracefulShutdown, GracefulShutdownError, ShutdownManager, ShutdownPhase};
pub use graceful_shutdown::stopper::AcceptLoopStopper;
pub use hot_reload::{ConfigHandle, ConfigReloadError, ConfigSnapshot, HotReloadTask};
pub use observability::prometheus::{
    counter_inc, counter_inc_by, gauge_add, gauge_set, histogram_observe, measure_duration, PrometheusExporter,
};
pub use observability::{init_tracing, init_tracing_with_correlation, TracingConfig};

pub mod crypto;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20_260_219);
    }

    #[test]
    fn zeny_max_guard() {
        assert_eq!(MAX_ZENY, 1_000_000_000);
    }

    #[test]
    fn name_length_constant() {
        assert_eq!(NAME_LENGTH, 24);
    }

    #[test]
    fn message_size_constant() {
        assert_eq!(MESSAGE_SIZE, 120);
    }

    #[test]
    fn account_id_length_constant() {
        assert_eq!(ACCOUNT_ID_LENGTH, 23);
    }

    #[test]
    fn email_length_constant() {
        assert_eq!(EMAIL_LENGTH, 39);
    }

    #[test]
    fn euckr_roundtrip() {
        let original = "Test";
        let encoded = encoding::utf8_to_euckr(original).unwrap_or_else(|| unreachable!());
        let decoded = encoding::euckr_to_utf8(&encoded).unwrap_or_else(|| unreachable!());
        assert_eq!(decoded, original);
    }

    #[test]
    fn shiftjis_roundtrip() {
        let original = "テスト";
        let encoded = encoding::utf8_to_shiftjis(original).unwrap_or_else(|| unreachable!());
        let decoded = encoding::shiftjis_to_utf8(&encoded).unwrap_or_else(|| unreachable!());
        assert_eq!(decoded, original);
    }

    #[test]
    fn cp1252_roundtrip() {
        let original = "Café";
        let encoded = encoding::utf8_to_cp1252(original).unwrap_or_else(|| unreachable!());
        let decoded = encoding::cp1252_to_utf8(&encoded).unwrap_or_else(|| unreachable!());
        assert_eq!(decoded, original);
    }

    #[test]
    fn euckr_name_too_long() {
        let too_long = "a".repeat(NAME_LENGTH + 1);
        assert!(encoding::utf8_to_euckr(&too_long).is_none());
    }

    #[test]
    fn euckr_name_exact_limit() {
        let exact = "a".repeat(NAME_LENGTH);
        assert!(encoding::utf8_to_euckr(&exact).is_some());
    }

    #[test]
    fn invalid_euckr_bytes() {
        // Ungültige EUC-KR Sequenz
        let invalid = vec![0x81, 0x00];
        assert!(encoding::euckr_to_utf8(&invalid).is_none());
    }

    #[test]
    fn invalid_utf8_bytes() {
        // Ungültige UTF-8 Sequenz
        let invalid = vec![0xFF, 0xFE, 0x00];
        assert!(!encoding::is_valid_utf8_name(&invalid));
    }
}
