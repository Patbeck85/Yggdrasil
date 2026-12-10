//! Chaos integration tests — Fehlerinjektion für Resilienz-Validierung.

use rathena_tests::chaos::{ChaosConfig, ChaosEngine};
use rathena_tests::TestConfig;

#[test]
fn test_chaos_low_probability_passes() {
    let config = ChaosConfig {
        iterations: 100,
        injection_probability: 0.05,
        seed: 42,
    };
    let mut engine = ChaosEngine::new(config);
    let result = engine.run();

    assert!(result.passed, "Chaos test should pass: {:?}", result.error);
    assert_eq!(result.corruptions, 0);
    assert_eq!(result.duplicates, 0);
}

#[test]
fn test_chaos_higher_probability_still_passes() {
    let config = ChaosConfig {
        iterations: 200,
        injection_probability: 0.2,
        seed: 123,
    };
    let mut engine = ChaosEngine::new(config);
    let result = engine.run();

    assert!(
        result.passed,
        "Chaos test should handle higher probability: {:?}",
        result.error
    );
}

#[test]
fn test_chaos_deterministic_seed() {
    let config1 = ChaosConfig {
        iterations: 50,
        injection_probability: 0.15,
        seed: 7,
    };
    let config2 = ChaosConfig {
        iterations: 50,
        injection_probability: 0.15,
        seed: 7,
    };

    let mut engine1 = ChaosEngine::new(config1);
    let mut engine2 = ChaosEngine::new(config2);

    let result1 = engine1.run();
    let result2 = engine2.run();

    assert_eq!(result1.injections, result2.injections);
    assert_eq!(result1.corruptions, result2.corruptions);
    assert_eq!(result1.duplicates, result2.duplicates);
}

#[test]
fn test_chaos_from_test_config() {
    let test_config = TestConfig {
        chaos_iterations: 300,
        seed: 555,
        ..TestConfig::default()
    };
    let chaos_config: ChaosConfig = (&test_config).into();
    assert_eq!(chaos_config.iterations, 300);
    assert_eq!(chaos_config.seed, 555);

    let mut engine = ChaosEngine::new(chaos_config);
    let result = engine.run();
    assert!(result.passed);
}

#[test]
fn test_chaos_injection_count_tracked() {
    let config = ChaosConfig {
        iterations: 1000,
        injection_probability: 0.5,
        seed: 1,
    };
    let mut engine = ChaosEngine::new(config);
    let result = engine.run();

    // With 50% probability and 1000 iterations, we expect roughly 500 injections
    assert!(result.injections > 100, "Expected many injections with 50% probability");
    assert!(result.injections <= 1000, "Cannot have more injections than iterations");
}
