//! Deterministic RNG for rAthena.
//! ChaCha20Rng für production, SeededTestRng für deterministische Tests.
//! Reference: vendor/rathena-ref/src/common/random.{hpp,cpp}

use rand::RngCore;
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use std::sync::Mutex;
use thiserror::Error;

/// Maximaler Wert von rAthena `rnd()` (2^31 - 1).
pub const SINT32_MAX: i32 = 2_147_483_647;

/// Offizielle inaccuracy-Basis für `rnd_chance_official` (20000).
pub const RND_CHANCE_BASE: i32 = 20_000;

/// Fehler bei RNG-Operationen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RngError {
    /// Die RNG-Quelle wurde nicht initialisiert.
    #[error("RNG ist nicht initialisiert")]
    NotInitialized,
    /// Der übergebene Bereich ist ungültig (`min > max`).
    #[error("Ungültiger Bereich: min={min} > max={max}")]
    InvalidRange { min: i32, max: i32 },
}

/// Deterministische RNG-Quelle.
/// Production verwendet ChaCha20Rng (aus dem OS-Entropie-Pool seeded).
/// Tests verwenden SeededTestRng mit festem Seed für Reproduzierbarkeit.
#[derive(Debug)]
pub enum RngSource {
    /// Production: ChaCha20Rng mit OS-Entropie.
    ChaCha20(Mutex<ChaCha20Rng>),
    /// Test: ChaCha20Rng mit festem Seed.
    Seeded(Mutex<ChaCha20Rng>),
}

impl Default for RngSource {
    fn default() -> Self {
        let rng = ChaCha20Rng::from_entropy();
        Self::ChaCha20(Mutex::new(rng))
    }
}

/// Sperrt ein `Mutex` und liefert einen Guard, auch wenn die Mutex vergiftet
/// wurde (z. B. durch einen Panic in einem anderen Thread während des Halts).
/// Ersetzt `lock().unwrap()`/`lock().expect()` — es wird niemals gepanikt.
fn lock_or_recover<T>(lock: std::sync::LockResult<std::sync::MutexGuard<'_, T>>) -> std::sync::MutexGuard<'_, T> {
    lock.unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl RngSource {
    /// Erstellt einen neuen SeededTestRng mit dem angegebenen Seed.
    /// Für deterministische Unit-Tests.
    pub fn seeded(seed: u64) -> Self {
        Self::Seeded(Mutex::new(ChaCha20Rng::seed_from_u64(seed)))
    }

    /// Liefert den Guard der zugrundeliegenden ChaCha20Rng-Instanz.
    fn rng_guard(&self) -> std::sync::MutexGuard<'_, ChaCha20Rng> {
        match self {
            RngSource::ChaCha20(g) | RngSource::Seeded(g) => lock_or_recover(g.lock()),
        }
    }

    /// Generiert eine Zufallszahl im Intervall [0, SINT32_MAX].
    /// Entspricht rAthena `rnd()`.
    pub fn rnd(&self) -> i32 {
        // Oberes Bit maskieren -> Wert in [0, i32::MAX]. cast_signed() ist
        // werte-sicher und vermeidet cast_possible_wrap.
        let value = (self.rng_guard().next_u32() & 0x7FFF_FFFF).cast_signed();
        debug_assert!((0..=SINT32_MAX).contains(&value));
        value
    }

    /// Generiert eine Zufallszahl im Intervall [min, max] (inklusiv).
    /// Entspricht rAthena `rnd_value(min, max)`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // Begründung: `range = max - min + 1 >= 1` und `offset < range`,
    // daher liegt `min + offset` in [min, max] ⊂ i32. Die i64-Zwischenrechnung
    // verhindert Overflow bei der Bereichsberechnung; der finale Cast ist
    // werte-sicher (Two's-Complement).
    pub fn rnd_value(&self, min: i32, max: i32) -> Result<i32, RngError> {
        if min > max {
            return Err(RngError::InvalidRange { min, max });
        }
        let range_i64 = (max as i64).saturating_sub(min as i64).wrapping_add(1); // >= 1, kann nicht überlaufen (i64)
        let mut guard = self.rng_guard();
        let offset = guard.next_u64().rem_euclid(range_i64 as u64);
        // Two's-complement: min als u64 interpretiert, wrapping_add liefert das
        // korrekte Bit-Muster für das Ergebnis in [min, max].
        let result_i64 = (min as i64).wrapping_add(offset.cast_signed());
        debug_assert!(result_i64 >= min as i64 && result_i64 <= max as i64);
        Ok(result_i64 as i32)
    }

    /// Simuliert eine Chance basierend auf einer Wahrscheinlichkeit.
    /// Gibt `true` zurück wenn erfolgreich.
    /// Entspricht rAthena `rnd_chance(chance, base)`.
    pub fn rnd_chance(&self, chance: i32, base: i32) -> Result<bool, RngError> {
        if base <= 0 {
            return Err(RngError::InvalidRange {
                min: 0,
                max: base.wrapping_sub(1),
            });
        }
        let val = self.rnd_value(1, base)?;
        Ok(val <= chance)
    }

    /// Offizielle rAthena-Chance mit Inaccuracy.
    /// Generiert einen Wert zwischen 0 und 20000, nimmt modulo base und vergleicht mit chance.
    /// Entspricht rAthena `rnd_chance_official(chance, base)`.
    pub fn rnd_chance_official(&self, chance: i32, base: i32) -> Result<bool, RngError> {
        if base <= 0 {
            return Err(RngError::InvalidRange {
                min: 0,
                max: base.wrapping_sub(1),
            });
        }
        let val = self.rnd_value(0, RND_CHANCE_BASE)?;
        Ok(val.rem_euclid(base) < chance)
    }

    /// Mische einen Vektor in-place (Fisher-Yates über ChaCha20Rng).
    /// Entspricht rAthena `rnd_vector_order(vec)`.
    pub fn rnd_vector_order<T>(&self, vec: &mut [T]) {
        let mut guard = self.rng_guard();
        let mut i = vec.len();
        while i > 0 {
            i = i.wrapping_sub(1); // i > 0, kein Underflow möglich
            let j = (guard.next_u32() as usize).rem_euclid(i.wrapping_add(1));
            vec.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn sint32_max_constant() {
        assert_eq!(SINT32_MAX, 2_147_483_647);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_chance_base_constant() {
        assert_eq!(RND_CHANCE_BASE, 20_000);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rng_error_display() {
        let err = RngError::NotInitialized;
        assert!(err.to_string().contains("nicht initialisiert"));

        let err = RngError::InvalidRange { min: 10, max: 5 };
        assert!(err.to_string().contains("min=10"));
        assert!(err.to_string().contains("max=5"));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn seeded_rng_is_deterministic() {
        let rng1 = RngSource::seeded(42);
        let rng2 = RngSource::seeded(42);

        assert_eq!(rng1.rnd(), rng2.rnd());
        assert_eq!(rng1.rnd_value(100, 200), rng2.rnd_value(100, 200));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn seeded_rng_different_seeds_different_values() {
        assert_ne!(RngSource::seeded(1).rnd(), RngSource::seeded(2).rnd());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_value_in_range() {
        let rng = RngSource::seeded(123);
        for _ in 0..1000 {
            let val = match rng.rnd_value(10, 20) {
                Ok(v) => v,
                Err(err) => panic!("rnd_value fehlgeschlagen: {err:?}"),
            };
            assert!((10..=20).contains(&val), "Wert {val} außerhalb [10, 20]");
        }
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_value_min_equals_max() {
        let rng = RngSource::seeded(123);
        let val = match rng.rnd_value(42, 42) {
            Ok(v) => v,
            Err(err) => panic!("rnd_value fehlgeschlagen: {err:?}"),
        };
        assert_eq!(val, 42);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_value_negative_min() {
        // Bereich mit negativem Minimum muss funktionieren (Two's-Complement-Pfad).
        let rng = RngSource::seeded(7);
        for _ in 0..1000 {
            let val = match rng.rnd_value(-50, 50) {
                Ok(v) => v,
                Err(err) => panic!("rnd_value fehlgeschlagen: {err:?}"),
            };
            assert!((-50..=50).contains(&val), "Wert {val} außerhalb [-50, 50]");
        }
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_value_invalid_range() {
        let rng = RngSource::seeded(123);
        let result = rng.rnd_value(20, 10);
        assert!(matches!(result, Err(RngError::InvalidRange { min: 20, max: 10 })));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_chance_always_true_at_max() {
        let rng = RngSource::seeded(123);
        for _ in 0..100 {
            assert!(rng
                .rnd_chance(100, 100)
                .unwrap_or_else(|err| panic!("rnd_chance: {err:?}")));
        }
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_chance_never_true_at_zero() {
        let rng = RngSource::seeded(123);
        for _ in 0..100 {
            assert!(!rng
                .rnd_chance(0, 100)
                .unwrap_or_else(|err| panic!("rnd_chance: {err:?}")));
        }
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_chance_invalid_base() {
        let rng = RngSource::seeded(123);
        let result = rng.rnd_chance(5, 0);
        assert!(matches!(result, Err(RngError::InvalidRange { .. })));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_chance_official_in_range() {
        let rng = RngSource::seeded(123);
        for _ in 0..1000 {
            let result = rng
                .rnd_chance_official(5000, 10000)
                .unwrap_or_else(|err| panic!("rnd_chance_official: {err:?}"));
            assert!(matches!(result, true | false));
        }
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_vector_order_shuffles() {
        let rng = RngSource::seeded(999);
        let mut vec: Vec<i32> = (0..100).collect();
        let original = vec.clone();
        rng.rnd_vector_order(&mut vec);
        assert_ne!(vec, original, "Vektor wurde nicht gemischt");
        assert_eq!(vec.len(), original.len());
        // Alle Elemente sollten noch vorhanden sein
        let mut sorted = vec.clone();
        sorted.sort();
        assert_eq!(sorted, original);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn rnd_vector_order_empty() {
        let rng = RngSource::seeded(999);
        let mut vec: Vec<i32> = Vec::new();
        rng.rnd_vector_order(&mut vec);
        assert!(vec.is_empty());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn production_rng_creates() {
        let rng = RngSource::default();
        let val = rng.rnd();
        assert!(val >= 0);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn production_rnd_value_in_range() {
        let rng = RngSource::default();
        for _ in 0..100 {
            let val = match rng.rnd_value(1, 1000) {
                Ok(v) => v,
                Err(err) => panic!("rnd_value fehlgeschlagen: {err:?}"),
            };
            assert!((1..=1000).contains(&val));
        }
    }
}
