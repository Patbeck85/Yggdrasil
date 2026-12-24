//! Concurrency dupe integration tests — Item-Duplikation unter Last.

use rathena_tests::dupe::{DupeConfig, DupeEngine};

#[tokio::test]
async fn test_dupe_low_concurrency_passes() {
    let config = DupeConfig {
        concurrency: 10,
        rounds: 5,
        seed: 42,
    };
    let engine = DupeEngine::new(config);
    let result = engine.run().await;

    assert!(result.passed, "Dupe test should pass: {:?}", result.error);
    assert_eq!(result.duplicates, 0);
    assert_eq!(result.inconsistencies, 0);
}

#[tokio::test]
async fn test_dupe_higher_concurrency_passes() {
    let config = DupeConfig {
        concurrency: 50,
        rounds: 10,
        seed: 123,
    };
    let engine = DupeEngine::new(config);
    let result = engine.run().await;

    assert!(
        result.passed,
        "Dupe test should handle higher concurrency: {:?}",
        result.error
    );
}

#[tokio::test]
async fn test_dupe_deterministic_seed() {
    let config1 = DupeConfig {
        concurrency: 20,
        rounds: 5,
        seed: 7,
    };
    let config2 = DupeConfig {
        concurrency: 20,
        rounds: 5,
        seed: 7,
    };

    let engine1 = DupeEngine::new(config1);
    let engine2 = DupeEngine::new(config2);

    let result1 = engine1.run().await;
    let result2 = engine2.run().await;

    assert_eq!(result1.operations, result2.operations);
    assert_eq!(result1.duplicates, result2.duplicates);
    assert_eq!(result1.inconsistencies, result2.inconsistencies);
}

#[tokio::test]
async fn test_dupe_operations_count() {
    let config = DupeConfig {
        concurrency: 10,
        rounds: 3,
        seed: 42,
    };
    let engine = DupeEngine::new(config);
    let result = engine.run().await;

    // 10 concurrent ops * 3 rounds = 30 operations
    assert_eq!(result.operations, 30);
}

#[tokio::test]
async fn test_dupe_no_duplicates_under_load() {
    let config = DupeConfig {
        concurrency: 100,
        rounds: 20,
        seed: 999,
    };
    let engine = DupeEngine::new(config);
    let result = engine.run().await;

    assert_eq!(result.duplicates, 0, "No item duplicates allowed under concurrent load");
    assert_eq!(
        result.inconsistencies, 0,
        "No inconsistencies allowed under concurrent load"
    );
}
