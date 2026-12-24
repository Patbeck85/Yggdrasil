//! Integrationstest für ShardedWorldDirectory (WP-14.7).
//! Prüft Map-Registrierung, Lookup, Actor-Operationen und Shard-Verteilung
//! ohne Datenbank-Anbindung.

use rathena_common::{CharId, EntityId, MapId};
use rathena_map::{MapActor, MapConfig, ShardedWorldDirectory};

#[tokio::test]
async fn sharded_register_and_get_map() {
    let dir = ShardedWorldDirectory::new();
    let config = MapConfig {
        map_id: MapId(1),
        name: "prontera".to_string(),
        ..Default::default()
    };
    let map = dir.register_map(config.clone()).await;
    assert_eq!(map.config.map_id, MapId(1));
    assert_eq!(map.config.name, "prontera");

    let retrieved = dir.get_map(MapId(1)).await;
    assert!(retrieved.is_some());
    assert_eq!(retrieved.unwrap().config.map_id, MapId(1));

    assert!(dir.map_exists(MapId(1)).await);
    assert!(!dir.map_exists(MapId(999)).await);
}

#[tokio::test]
async fn sharded_add_get_remove_actor() {
    let dir = ShardedWorldDirectory::new();
    let config = MapConfig {
        map_id: MapId(42),
        name: "test".to_string(),
        ..Default::default()
    };
    let map = dir.register_map(config).await;

    let actor = MapActor::new_player(EntityId(1), MapId(42), CharId(7), "Hero".to_string());
    map.add_actor(actor).await;

    let retrieved = map.get_actor(EntityId(1)).await;
    assert!(retrieved.is_some());
    assert_eq!(retrieved.unwrap().name, "Hero");

    map.remove_actor(EntityId(1)).await;
    assert_eq!(map.actor_count().await, 0);
    assert!(map.get_actor(EntityId(1)).await.is_none());
}

#[tokio::test]
async fn sharded_maps_distributed_across_shards() {
    let dir = ShardedWorldDirectory::new();
    for i in 1u32..=48 {
        dir.register_map(MapConfig {
            map_id: MapId(i as u16),
            name: format!("map_{}", i),
            ..Default::default()
        })
        .await;
    }
    assert_eq!(dir.map_count().await, 48);
    let ids = dir.map_ids().await;
    assert_eq!(ids.len(), 48);
    for i in 1u32..=48 {
        assert!(ids.contains(&MapId(i as u16)));
    }
}

#[tokio::test]
async fn sharded_iter_maps() {
    let dir = ShardedWorldDirectory::new();
    dir.register_map(MapConfig {
        map_id: MapId(1),
        name: "m1".to_string(),
        ..Default::default()
    })
    .await;
    dir.register_map(MapConfig {
        map_id: MapId(2),
        name: "m2".to_string(),
        ..Default::default()
    })
    .await;

    let mut count = 0;
    dir.iter_maps(|_id, _map| {
        count += 1;
    })
    .await;
    assert_eq!(count, 2);
}
