//! System-Event-Dispatcher für NPC-Script-Labels.
//! Feuert Events (z.B. OnPCLoginEvent, OnClock1200, OnMinute30) auf
//! alle geladenen NPC-Scripts, die ein passendes Label besitzen.
//! Event-Format: "NPCName::LabelName" — entspricht rAthena's npc_event_do_clock / npc_script_event.

use crate::server::MapState;
use rathena_protocol::codec::PacketEncoder;
use rathena_script::script_host::ScriptHost;
use std::sync::Arc;

/// Feuert ein System-Event auf alle geladenen NPC-Scripts, die ein passendes Label besitzen.
pub async fn fire_system_event(state: &Arc<MapState>, event_label: &str) {
    let scripts = state.npc_scripts.read().await;
    for script in scripts.values() {
        if script.labels.contains_key(event_label) {
            let npc_name = format!("npc_{}", event_label);
            let event = format!("{}::{}", npc_name, event_label);
            // Temporärer MapScriptHost für Event-Ausführung
            let host = crate::script_host_impl::MapScriptHost::new(crate::script_host_impl::MapScriptHostParams {
                world: Arc::clone(&state.world),
                character_repo: Some(Arc::clone(&state.character_repo)),
                inventory_repo: Some(Arc::clone(&state.inventory_repo)),
                storage_repo: Some(Arc::clone(&state.storage_repo)),
                db_pool: Some(Arc::clone(&state.db_pool)),
                item_db: Some(Arc::clone(&state.item_db)),
                mob_skill_db: Some(Arc::clone(&state.mob_skill_db)),
                combos_db: Some(Arc::clone(&state.combos_db)),
                refine_db: Some(Arc::clone(&state.refine_db)),
                enchantgrade_db: Some(Arc::clone(&state.enchantgrade_db)),
                randomopt_db: Some(Arc::clone(&state.randomopt_db)),
                randomopt_group_db: Some(Arc::clone(&state.randomopt_group_db)),
                laphine_synthesis_db: Some(Arc::clone(&state.laphine_synthesis_db)),
                laphine_upgrade_db: Some(Arc::clone(&state.laphine_upgrade_db)),
                player_manager: Some(Arc::clone(&state.player_manager)),
                regs: Some(Arc::clone(&state.regs)),
                regs_repo: Some(Arc::clone(&state.regs_repo)),
                guild_controller: None,
                party_controller: None,
                instance_manager: Some(Arc::clone(&state.instance_manager)),
                quest_controller: None,
                encoder: Arc::new(PacketEncoder::new()),
            });
            let mut host = host;
            if let Err(e) = host.do_event(&event) {
                tracing::debug!("fire_system_event {} failed: {}", event, e);
            }
        }
    }
    drop(scripts);
}
