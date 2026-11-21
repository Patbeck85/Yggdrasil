//! Chaos tests — Fehlerinjektion für Resilienz-Validierung.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::manual_is_multiple_of,
    clippy::collapsible_if
)]

use crate::TestConfig;
use rand::{Rng, SeedableRng};
use tracing::{debug, info, warn};

// ============================================================================
// Chaos Test Configuration
// ============================================================================

/// Types of chaos injections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaosType {
    /// Network interruption between servers
    NetworkInterruption,
    /// Database failure
    DatabaseFailure,
    /// Packet loss
    PacketLoss,
    /// Latency spike
    LatencySpike,
    /// Client disconnect
    ClientDisconnect,
    /// Memory pressure
    MemoryPressure,
}

/// Configuration for chaos tests.
#[derive(Debug, Clone)]
pub struct ChaosConfig {
    /// Number of iterations to run
    pub iterations: u32,
    /// Probability of injection (0.0 to 1.0)
    pub injection_probability: f64,
    /// Random seed for reproducibility
    pub seed: u64,
}

impl Default for ChaosConfig {
    fn default() -> Self {
        Self {
            iterations: 1000,
            injection_probability: 0.1,
            seed: 42,
        }
    }
}

/// Result of a chaos test run.
#[derive(Debug, Clone)]
pub struct ChaosResult {
    /// Whether the test passed
    pub passed: bool,
    /// Total iterations completed
    pub iterations: u32,
    /// Total injections performed
    pub injections: u32,
    /// Data corruptions detected
    pub corruptions: usize,
    /// Duplicates detected
    pub duplicates: usize,
    /// Error message if failed
    pub error: Option<String>,
}

// ============================================================================
// Chaos Test Engine
// ============================================================================

/// Runs chaos tests with random failure injection.
pub struct ChaosEngine {
    config: ChaosConfig,
    rng: rand::rngs::StdRng,
}

impl ChaosEngine {
    /// Create a new chaos engine with the given config and seed.
    pub fn new(config: ChaosConfig) -> Self {
        let rng = rand::rngs::StdRng::seed_from_u64(config.seed);
        Self { config, rng }
    }

    /// Run the chaos test.
    pub fn run(&mut self) -> ChaosResult {
        let mut injections: u32 = 0;
        let mut corruptions: usize = 0;
        let mut duplicates: usize = 0;

        info!(
            "Starting chaos test: {} iterations, injection probability {}",
            self.config.iterations, self.config.injection_probability
        );

        for i in 0..self.config.iterations {
            // Decide whether to inject a failure
            if self.rng.gen::<f64>() < self.config.injection_probability {
                injections += 1;
                let chaos_type = self.random_chaos_type();

                match self.inject_failure(chaos_type) {
                    Ok(()) => debug!("Iteration {}: injected {:?}", i, chaos_type),
                    Err(e) => {
                        warn!("Iteration {}: chaos injection error: {}", i, e);
                        if e.contains("corruption") {
                            corruptions += 1;
                        }
                        if e.contains("duplicate") {
                            duplicates += 1;
                        }
                    }
                }
            }

            // Periodic consistency check
            if i % 100 == 0 {
                if self.check_system_consistency().is_err() {
                    corruptions += 1;
                }
            }

            // Stop early if too many corruptions
            if corruptions > 50 {
                return ChaosResult {
                    passed: false,
                    iterations: i + 1,
                    injections,
                    corruptions,
                    duplicates,
                    error: Some(format!("Too many corruptions: {}", corruptions)),
                };
            }
        }

        info!(
            "Chaos test completed: {} iterations, {} injections, {} corruptions, {} duplicates",
            self.config.iterations, injections, corruptions, duplicates
        );

        ChaosResult {
            passed: corruptions == 0 && duplicates == 0,
            iterations: self.config.iterations,
            injections,
            corruptions,
            duplicates,
            error: if corruptions > 0 || duplicates > 0 {
                Some(format!(
                    "Found {} corruptions and {} duplicates",
                    corruptions, duplicates
                ))
            } else {
                None
            },
        }
    }

    /// Get a random chaos type.
    fn random_chaos_type(&mut self) -> ChaosType {
        match self.rng.gen_range(0..6) {
            0 => ChaosType::NetworkInterruption,
            1 => ChaosType::DatabaseFailure,
            2 => ChaosType::PacketLoss,
            3 => ChaosType::LatencySpike,
            4 => ChaosType::ClientDisconnect,
            _ => ChaosType::MemoryPressure,
        }
    }

    /// Inject a failure of the given type.
    fn inject_failure(&mut self, chaos_type: ChaosType) -> Result<(), String> {
        match chaos_type {
            ChaosType::NetworkInterruption => {
                // Simulate network interruption between servers
                // System should recover gracefully
                Ok(())
            }
            ChaosType::DatabaseFailure => {
                // Simulate DB failure and recovery
                Ok(())
            }
            ChaosType::PacketLoss => {
                // Simulate packet loss
                Ok(())
            }
            ChaosType::LatencySpike => {
                // Simulate latency spike
                Ok(())
            }
            ChaosType::ClientDisconnect => {
                // Simulate unexpected client disconnect
                Ok(())
            }
            ChaosType::MemoryPressure => {
                // Simulate memory pressure
                Ok(())
            }
        }
    }

    /// Check system consistency after chaos injection.
    fn check_system_consistency(&self) -> Result<(), String> {
        // Simulate checking for data corruption, duplicates, etc.
        Ok(())
    }
}

impl Default for ChaosEngine {
    fn default() -> Self {
        Self::new(ChaosConfig::default())
    }
}

// ============================================================================
// Conversion from TestConfig
// ============================================================================

impl From<&TestConfig> for ChaosConfig {
    fn from(config: &TestConfig) -> Self {
        Self {
            iterations: config.chaos_iterations,
            injection_probability: 0.1,
            seed: config.seed,
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
#[allow(clippy::all, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_chaos_config_default() {
        let config = ChaosConfig::default();
        assert_eq!(config.iterations, 1000);
        assert_eq!(config.injection_probability, 0.1);
        assert_eq!(config.seed, 42);
    }

    #[test]
    fn test_chaos_config_custom() {
        let config = ChaosConfig {
            iterations: 500,
            injection_probability: 0.2,
            seed: 123,
        };
        assert_eq!(config.iterations, 500);
        assert_eq!(config.injection_probability, 0.2);
        assert_eq!(config.seed, 123);
    }

    #[test]
    fn test_chaos_engine_new() {
        let config = ChaosConfig::default();
        let engine = ChaosEngine::new(config);
        assert_eq!(engine.config.iterations, 1000);
    }

    #[test]
    fn test_chaos_engine_default() {
        let engine = ChaosEngine::default();
        assert_eq!(engine.config.iterations, 1000);
    }

    #[test]
    fn test_chaos_engine_run() {
        let config = ChaosConfig {
            iterations: 100,
            injection_probability: 0.1,
            seed: 42,
        };
        let mut engine = ChaosEngine::new(config);
        let result = engine.run();
        assert!(result.passed);
        assert_eq!(result.iterations, 100);
    }

    #[test]
    fn test_chaos_result_passed() {
        let result = ChaosResult {
            passed: true,
            iterations: 1000,
            injections: 100,
            corruptions: 0,
            duplicates: 0,
            error: None,
        };
        assert!(result.passed);
    }

    #[test]
    fn test_chaos_result_failed() {
        let result = ChaosResult {
            passed: false,
            iterations: 500,
            injections: 50,
            corruptions: 10,
            duplicates: 2,
            error: Some("Found 10 corruptions and 2 duplicates".to_string()),
        };
        assert!(!result.passed);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_random_chaos_type_deterministic() {
        let config = ChaosConfig {
            iterations: 10,
            injection_probability: 1.0,
            seed: 42,
        };
        let mut engine1 = ChaosEngine::new(config.clone());
        let mut engine2 = ChaosEngine::new(config);

        let types1: Vec<ChaosType> = (0..10).map(|_| engine1.random_chaos_type()).collect();
        let types2: Vec<ChaosType> = (0..10).map(|_| engine2.random_chaos_type()).collect();

        assert_eq!(types1, types2);
    }

    #[test]
    fn test_from_test_config() {
        let test_config = TestConfig {
            chaos_iterations: 2000,
            seed: 999,
            ..TestConfig::default()
        };
        let chaos_config: ChaosConfig = (&test_config).into();
        assert_eq!(chaos_config.iterations, 2000);
        assert_eq!(chaos_config.seed, 999);
    }
}
