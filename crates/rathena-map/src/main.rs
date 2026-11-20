//! rAthena map server (port 5121).
//! Binary entry point — library code lives in lib.rs.
use rathena_map::world_directory::{MapConfig, WorldDirectory};
use tracing_subscriber::fmt::init;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init();
    tracing::info!("rathena-map starting (WP-7.1, port 5121)");

    let world = WorldDirectory::new();
    let _map = world
        .register_map(MapConfig {
            map_id: rathena_common::MapId(1),
            name: "prontera".to_string(),
            ..Default::default()
        })
        .await;

    tracing::info!("Map server initialized");
    Ok(())
}
