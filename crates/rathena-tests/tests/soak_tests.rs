//! Soak integration tests — 24h Dauerstabilität (zeitkomprimiert).

use rathena_tests::soak::{SoakConfig, SoakEngine};
use rathena_tests::TestConfig;

#[test]
fn test_soak_short_duration_passes() {
    let config = SoakConfig {
        duration_minutes: 5,
        compression_ratio: 0.041667,
        check_interval: 50,
    };
    let engine = SoakEngine::new(config);
    let result = engine.run();

    assert!(result.passed, "Soak test should pass: {:?}", result.error);
    assert_eq!(result.simulated_minutes, 5);
    assert_eq!(result.memory_leaks, 0);
    assert_eq!(result.consistency_violations, 0);
}

#[test]
fn test_soak_consistency_checks() {
    let config = SoakConfig {
        duration_minutes: 10,
        compression_ratio: 0.041667,
        check_interval: 100,
    };
    let engine = SoakEngine::new(config);
    let result = engine.run();

    assert!(result.passed);
    assert!(result.iterations > 0);
    assert!(result.error.is_none());
}

#[test]
fn test_soak_from_test_config() {
    let test_config = TestConfig {
        soak_duration_minutes: 30,
        ..TestConfig::default()
    };
    let soak_config: SoakConfig = (&test_config).into();
    assert_eq!(soak_config.duration_minutes, 30);

    let engine = SoakEngine::new(soak_config);
    let result = engine.run();
    assert!(result.passed);
}

#[test]
fn test_soak_memory_no_leaks() {
    let config = SoakConfig {
        duration_minutes: 20,
        compression_ratio: 0.041667,
        check_interval: 200,
    };
    let engine = SoakEngine::new(config);
    let result = engine.run();

    assert!(result.passed);
    assert_eq!(result.memory_leaks, 0, "No memory leaks allowed in soak test");
}
