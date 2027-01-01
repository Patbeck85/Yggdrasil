//! Connection-related packet handlers and helpers.
//! Extracted from `server.rs` as part of MOD-1 (0 Verhaltensänderung).

use crate::handlers::{ClientSession, MapState};
use crate::map_actor::{ActorType, MapActor};
use crate::script_host_impl::{MapScriptHost, MapScriptHostParams};
use crate::server::MapError;
use bytes::{BufMut, BytesMut};
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::{static_db::skill_db::SkillId, Character};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::gameplay_packets::ZcSkillinfoListPacket;
use rathena_protocol::map_packets::{ZcAcceptEnterPacket, ZcAidPacket};
use rathena_script::script_host::ScriptHost;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, error, info};

/// ZC_NOTIFY_TIME (0x007F, Fixed 6): Server-Zeit Antwort.
const ID_ZC_NOTIFY_TIME: u16 = 0x007F;

/// CZ_ENTER2 (0x0436, Fixed 23): enter zone request.
/// Loads char from MariaDB by GID (char_id), spawns MapActor, sends ZC_AID + ZC_ACCEPT_ENTER.
pub(crate) async fn handle_cz_enter2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    info!("handle_cz_enter2 called, body len: {}", body.len());
    if body.len() >= 4 {
        info!(
            "body[0..4]: {:02X} {:02X} {:02X} {:02X}",
            body.first().copied().unwrap_or(0),
            body.get(1).copied().unwrap_or(0),
            body.get(2).copied().unwrap_or(0),
            body.get(3).copied().unwrap_or(0)
        );
    }
    if body.len() < 21 {
        error!("CZ_ENTER2 body too short: {}", body.len());
        return Err(MapError::Packet("CZ_ENTER2 body too short".into()));
    }

    let aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    let gid = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);

    info!("CZ_ENTER2: aid={}, gid={}", aid, gid);

    info!("Looking up character by gid {}", gid);
    // Try character cache first (for testing), then fall back to DB.
    let character = {
        let cache = state.character_cache.read().await;
        cache.get(&gid).cloned()
    };
    let character = match character {
        Some(c) => {
            info!("Character found in cache: {} (id={})", c.name, c.char_id);
            c
        }
        None => {
            info!("Character not in cache, querying DB...");
            state
                .character_repo
                .find_by_id(gid as u64)
                .await
                .map_err(|e| {
                    error!("DB error finding char by gid {}: {}", gid, e);
                    MapError::Db(e.to_string())
                })?
                .ok_or_else(|| {
                    error!("Character not found for gid {}", gid);
                    MapError::Packet("Character not found".into())
                })?
        }
    };

    info!("Found character: {} (id={})", character.name, character.char_id);

    // Load skills from MariaDB skill table
    let skills = state
        .skill_repo
        .get_all(character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    info!("Loaded {} skills for character {}", skills.len(), character.char_id);

    // Build ZC_SKILLINFO_LIST (0x010F, Variable)
    // Body: count(2) + [skill_id(2) + level(2) + sp_cost(2) + range(2) + upgradable(1)] * count
    let skill_count = u16::try_from(skills.len()).unwrap_or(0);
    let skill_body_len = 2usize.saturating_add(skills.len().saturating_mul(9));
    let mut skill_list_body = Vec::with_capacity(skill_body_len);
    skill_list_body.extend_from_slice(&skill_count.to_le_bytes());
    for skill in &skills {
        let skill_id_u32 = skill.id.into();
        let sp_cost_bytes = skill_sp_cost_to_i16_bytes(&state.skill_registry, skill_id_u32, skill.lv.into())?;
        skill_list_body.extend_from_slice(&skill.id.to_le_bytes());
        skill_list_body.extend_from_slice(&skill.lv.to_le_bytes());
        skill_list_body.extend_from_slice(&sp_cost_bytes);
        skill_list_body.extend_from_slice(&0i16.to_le_bytes()); // range
        skill_list_body.push(1u8); // upgradable
    }
    let skill_list_packet = encoder
        .encode_s2c(ZcSkillinfoListPacket::PACKET_ID, &skill_list_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_SKILLINFO_LIST packet, len: {}", skill_list_packet.len());

    let char_id = CharId(character.char_id);
    let account_id = character.account_id;
    let entity_id = EntityId(aid);
    let map_id = state.map_id;

    // Create player actor.
    let actor = MapActor::new_player(entity_id, map_id, char_id, character.name.clone());

    // Spawn in WorldDirectory / SlotMap.
    let map = state
        .world
        .get_map(map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    map.add_actor(actor).await;

    // Register session.
    let client_session = ClientSession {
        entity_id,
        char_id,
        account_id,
        map_id,
        character: character.clone(),
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    };
    *session = Some(client_session.clone());
    state.sessions.write().await.insert(entity_id, client_session);

    // Build ZC_AID (0x0283, Fixed 6 per PacketRegistrations.inc): body = aid(4) only
    let mut aid_body = BytesMut::new();
    aid_body.put_slice(&aid.to_le_bytes());
    let aid_packet = encoder
        .encode_s2c(ZcAidPacket::PACKET_ID, &aid_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_AID packet, len: {}", aid_packet.len());

    // Build ZC_ACCEPT_ENTER (0x0073, Fixed 11): body = result(1) + padding(8) = 9 bytes.
    let mut accept_body = BytesMut::new();
    accept_body.put_u8(1); // result = success
    accept_body.put_slice(&[0u8; 8]);
    let accept_packet = encoder
        .encode_s2c(ZcAcceptEnterPacket::PACKET_ID, &accept_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;
    info!("Built ZC_ACCEPT_ENTER packet, len: {}", accept_packet.len());

    let mut combined = Vec::new();
    combined.extend_from_slice(&aid_packet);
    combined.extend_from_slice(&accept_packet);
    combined.extend_from_slice(&skill_list_packet);

    info!("Player {} entered map {} as entity {}", aid, map_id.0, entity_id.0);

    // --- COMP-2a: OnPCLoginEvent feuern auf alle NPC-Labels ---
    let _ = fire_system_event(&state, "OnPCLoginEvent").await;

    Ok(Some(combined))
}

/// CZ_NOTIFY_ACTORINIT (0x007D, Fixed 2): mark player as active and send
/// actor entry packets (NEWENTRY/STANDENTRY) for all entities within view_area_size.
pub(crate) async fn handle_cz_notify_actor_init(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    debug!("Actor init for entity {}", sess.entity_id.0);

    // --- Widescreen AOI: view_area_size getrennt von gameplay_area_size ---
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = rates.view_area_size as i32;
    drop(rates);

    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let self_actor = match map.get_actor(sess.entity_id).await {
        Some(a) => a,
        None => return Ok(None),
    };

    // Sammle alle Entities innerhalb von view_area_size (ausser self)
    let nearby = map
        .get_actors_in_radius(sess_actor_pos(&self_actor), view_area_size as u16)
        .await;

    let mut combined = Vec::new();
    let mut scratch = BytesMut::new();

    for other in nearby {
        if other.entity_id == sess.entity_id {
            continue;
        }
        // NEWENTRY (0x0079, ActorTypedEntryPacket, 55 bytes Fixed)
        let newentry_body = build_actor_typed_entry_body(&other);
        if let Ok(pkt) = encoder.encode_s2c_into(0x0079, &newentry_body, &mut scratch) {
            combined.extend_from_slice(&pkt);
        }
        // STANDENTRY (0x0078, ActorStandEntryPacket, 84 bytes Fixed-with-header)
        let standentry_body = build_actor_stand_entry_body(&other);
        if let Ok(pkt) = encoder.encode_s2c_into(0x0078, &standentry_body, &mut scratch) {
            combined.extend_from_slice(&pkt);
        }
    }

    if combined.is_empty() {
        Ok(None)
    } else {
        Ok(Some(combined))
    }
}

/// Position eines MapActor als GridCoord extrahieren.
pub(crate) fn sess_actor_pos(actor: &MapActor) -> GridCoord {
    actor.position
}

/// Baut den Body für ZC_NOTIFY_NEWENTRY (0x0079, ActorTypedEntryPacket, 53 bytes body).
/// Body: object_type(1) + aid(4) + speed(2) + body_state(2) + health_state(2) + effect_state(2) + job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2) + guild_id(4) + guild_version(2) + honor(2) + virtue(2) + pk_mode(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2)
pub(crate) fn build_actor_typed_entry_body(actor: &MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(53);
    // object_type: 1=Player, 2=NPC, 3=Mob
    let object_type = match actor.actor_type {
        ActorType::Player => 1u8,
        ActorType::Npc => 2u8,
        ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // aid (4) - verwende entity_id als aid
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes());
    // speed(2) + body_state(2) + health_state(2) + effect_state(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // speed
    body.extend_from_slice(&0i16.to_le_bytes()); // body_state
    body.extend_from_slice(&0i16.to_le_bytes()); // health_state
    body.extend_from_slice(&0i16.to_le_bytes()); // effect_state
                                                 // job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // job
    body.extend_from_slice(&0i16.to_le_bytes()); // head
    body.extend_from_slice(&0i16.to_le_bytes()); // weapon
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory
    body.extend_from_slice(&0i16.to_le_bytes()); // shield
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0i16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // head_dir
                                                 // guild_id(4) + guild_version(2) + honor(2) + virtue(2)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0i16.to_le_bytes()); // guild_version
    body.extend_from_slice(&0i16.to_le_bytes()); // honor
    body.extend_from_slice(&0i16.to_le_bytes()); // virtue
                                                 // pk_mode(1) + sex(1)
    body.push(0u8); // pk_mode
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level

    debug_assert_eq!(body.len(), 53, "NEWENTRY body must be 53 bytes");
    body
}

/// Baut den Body für ZC_NOTIFY_STANDENTRY (0x0078, ActorStandEntryPacket, 80 bytes body).
/// Body: object_type(1) + account_id(4) + character_id(4) + speed(2) + body_state(2) + health_state(2) + effect_state(4) + job(2) + head(2) + weapon(8) + accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_direction(2) + robe(2) + guild_id(4) + emblem_version(2) + honor(2) + virtue(4) + is_pk_mode_on(1) + sex(1) + pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2) + max_hp(4) + hp(4) + is_boss(1) + body(2)
pub(crate) fn build_actor_stand_entry_body(actor: &MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(80);
    // object_type (1)
    let object_type = match actor.actor_type {
        ActorType::Player => 1u8,
        ActorType::Npc => 2u8,
        ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // account_id(4) + character_id(4)
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes()); // account_id = entity_id
    body.extend_from_slice(&actor.char_id.unwrap_or(rathena_common::CharId(0)).0.to_le_bytes()); // character_id
                                                                                                 // speed(2) + body_state(2) + health_state(2) + effect_state(4)
    body.extend_from_slice(&0u16.to_le_bytes()); // speed
    body.extend_from_slice(&0u16.to_le_bytes()); // body_state
    body.extend_from_slice(&0u16.to_le_bytes()); // health_state
    body.extend_from_slice(&0u32.to_le_bytes()); // effect_state
                                                 // job(2) + head(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // job
    body.extend_from_slice(&0u16.to_le_bytes()); // head
                                                 // weapon(8) - i64
    body.extend_from_slice(&0i64.to_le_bytes()); // weapon
                                                 // accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_direction(2) + robe(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0u16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // head_direction
    body.extend_from_slice(&0u16.to_le_bytes()); // robe
                                                 // guild_id(4) + emblem_version(2) + honor(2) + virtue(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0u16.to_le_bytes()); // emblem_version
    body.extend_from_slice(&0u16.to_le_bytes()); // honor
    body.extend_from_slice(&0u32.to_le_bytes()); // virtue
                                                 // is_pk_mode_on(1) + sex(1)
    body.push(0u8); // is_pk_mode_on
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level
    body.extend_from_slice(&0u16.to_le_bytes()); // font
                                                 // max_hp(4) + hp(4) + is_boss(1) + body(2)
    body.extend_from_slice(&0i32.to_le_bytes()); // max_hp
    body.extend_from_slice(&0i32.to_le_bytes()); // hp
    body.push(0u8); // is_boss
    body.extend_from_slice(&0u16.to_le_bytes()); // body

    debug_assert_eq!(body.len(), 80, "STANDENTRY body must be 80 bytes");
    body
}

/// CZ_REQUEST_TIME (0x007E) / CZ_REQUEST_TIME2 (0x0360): TimeSync.
/// Antwortet mit ZC_NOTIFY_TIME (0x007F) und aktueller Server-Zeit.
pub async fn handle_cz_request_time(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_NOTIFY_TIME (0x007F, Fixed 6): ID(2) + Len(2) + timestamp(4)
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ID_ZC_NOTIFY_TIME.to_le_bytes());
    wire.extend_from_slice(&timestamp.to_le_bytes());
    Ok(Some(wire))
}

/// CZ_REQUEST_TIME2 (0x0360): Alias für TimeSync, gleiche Antwort wie 0x007E.
pub(crate) async fn handle_cz_request_time2(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    handle_cz_request_time(Arc::clone(&_state), _session, _body, _encoder).await
}

/// Vollsave des Charakters (alle geaenderten Daten) bei Logout / Auto-Save echt in MariaDB `char`.
/// Der Caller uebergibt den bereits kopierten Charakter; der Sessions-Lock wird nicht ueber den .await gehalten.
pub async fn save_character_full(state: Arc<MapState>, char_id: CharId, character: &Character) -> Result<(), MapError> {
    state
        .character_repo
        .update_full(char_id.0 as u64, character)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    Ok(())
}

/// Entfernt einen Actor aus Slotmap/World (ohne DB-Save).
pub(crate) async fn remove_actor(state: Arc<MapState>, entity_id: EntityId, map_id: MapId) -> Result<(), MapError> {
    let map = state
        .world
        .get_map(map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    map.remove_actor(entity_id).await;
    Ok(())
}

/// ============================================================================
/// COMP-2a: System-Event-Dispatcher für NPC-Script-Labels
/// ============================================================================
/// Feuert ein System-Event (z.B. OnPCLoginEvent, OnClock1200, OnMinute30) auf
/// alle geladenen NPC-Scripts, die ein passendes Label besitzen.
/// Event-Format: "NPCName::LabelName" — entspricht rAthena's npc_event_do_clock / npc_script_event.
pub(crate) async fn fire_system_event(state: &Arc<MapState>, event_label: &str) -> Result<(), MapError> {
    let scripts = state.npc_scripts.read().await;
    for script in scripts.values() {
        if script.labels.contains_key(event_label) {
            let npc_name = format!("npc_{}", event_label);
            let event = format!("{}::{}", npc_name, event_label);
            // Temporärer MapScriptHost für Event-Ausführung
            let host = MapScriptHost::new(MapScriptHostParams {
                world: Arc::clone(&state.world),
                character_repo: Some(Arc::clone(&state.character_repo)),
                inventory_repo: Some(Arc::clone(&state.inventory_repo)),
                storage_repo: Some(Arc::clone(&state.storage_repo)),
                db_pool: Some(Arc::clone(&state.db_pool)),
                item_db: Some(Arc::clone(&*state.item_db.read().await)),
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
                encoder: Arc::new(rathena_protocol::codec::PacketEncoder::new()),
                rng: None,
            });
            let mut host = host;
            if let Err(e) = host.do_event(&event) {
                error!("fire_system_event {} failed: {}", event, e);
                return Err(MapError::Script(e.to_string()));
            }
        }
    }
    drop(scripts);
    Ok(())
}

/// Konvertiert die SP-Kosten einer Skill-ID/Level-Kombination in i16-Bytes für das Paket.
/// Liest die SP-Kosten aus der `skill_db.yml` (über `SkillRegistry`) und wandelt sie mit
/// `i16::try_from` um. Bei Überlauf wird ein `MapError::Packet` zurückgegeben und geloggt,
/// niemals ein stiller Default-Wert verwendet.
fn skill_sp_cost_to_i16_bytes(
    registry: &crate::skills::registry::SkillRegistry,
    skill_id: u32,
    level: u16,
) -> Result<[u8; 2], MapError> {
    let id = SkillId(skill_id);
    let sp_cost = registry
        .get(id)
        .and_then(|entry| entry.require.sp.get(level as usize).copied())
        .unwrap_or(0);
    i16::try_from(sp_cost).map(|v| v.to_le_bytes()).map_err(|e| {
        error!(
            "SP cost {} for skill {} level {} exceeds i16: {}",
            sp_cost, skill_id, level, e
        );
        MapError::Packet(format!("SP cost overflow for skill {}", skill_id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill_factory::{SkillDbEntry, SkillNk};
    use crate::skills::registry::SkillRegistry;
    use rathena_db::static_db::skill_db::SkillId;
    use std::sync::Arc;

    struct DummyBehavior(u16);

    impl std::fmt::Debug for DummyBehavior {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "DummyBehavior({})", self.0)
        }
    }

    impl crate::skills::behavior::SkillBehavior for DummyBehavior {
        fn skill_id(&self) -> u16 {
            self.0
        }
        fn max_level(&self) -> u16 {
            10
        }
        fn is_attack_skill(&self) -> bool {
            false
        }
        fn nk(&self) -> SkillNk {
            SkillNk::Nodamage
        }
        fn inf(&self) -> crate::skill_factory::SkillInf {
            crate::skill_factory::SkillInf::SUPPORT
        }
        fn check_require(
            &self,
            _level: u16,
            _ctx: &crate::skills::behavior::RequirementContext<'_>,
        ) -> crate::skills::behavior::RequirementResult {
            crate::skills::behavior::RequirementResult::Ok
        }
        fn calc_cast_delay(&self, _level: u16) -> crate::skills::behavior::CastDelay {
            crate::skills::behavior::CastDelay::default()
        }
        fn on_execute(
            &self,
            _level: u16,
            _ctx: &crate::skills::behavior::ExecuteContext<'_>,
        ) -> crate::skills::behavior::ExecuteResult {
            crate::skills::behavior::ExecuteResult::Success { effects: vec![] }
        }
    }

    /// Rot-Test: CR_GRANDCROSS Level 1 hat SP=37 laut skill_db.yml. Die Paket-Bytes
    /// müssen 37 (0x25, 0x00) tragen, nicht 0.
    #[test]
    fn skill_sp_cost_to_i16_bytes_cr_grandcross_level1() {
        let mut registry = SkillRegistry::new();
        let entry = SkillDbEntry {
            nameid: 254,
            name: "CR_GRANDCROSS".to_string(),
            desc: String::new(),
            range: [11; 13],
            hit: 0,
            inf: 0,
            element: [1; 13],
            nk: SkillNk::Splash,
            splash: [7; 13],
            max: 10,
            num: [1; 13],
            castcancel: false,
            cast_def_rate: 0,
            skill_type: 0,
            blewcount: [0; 13],
            inf2: 0,
            maxcount: [0; 13],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; 13],
            unit_id: 0,
            unit_id2: 0,
            unit_layout_type: [0; 13],
            unit_range: [0; 13],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: [0; 13],
            delay: [0; 13],
            walkdelay: [0; 13],
            upkeep_time: [0; 13],
            upkeep_time2: [0; 13],
            cooldown: [0; 13],
            require: crate::skill_factory::SkillRequire {
                sp: [0, 37, 40, 43, 46, 49, 52, 55, 58, 61, 64, 67, 70],
                ..Default::default()
            },
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: 0,
        };
        let _id = SkillId(254);
        registry.register(entry, Arc::new(DummyBehavior(254)));

        let result = skill_sp_cost_to_i16_bytes(&registry, 254, 1);
        assert!(result.is_ok(), "SP-Kosten für CR_GRANDCROSS Level 1 müssen lesbar sein");
        let bytes = result.unwrap();
        assert_eq!(bytes, [0x25, 0x00], "SP=37 muss als i16 little-endian 0x25 0x00 sein");
    }

    /// Test: Skill, der nicht in der Registry ist, liefert SP=0 (Default ohne Fehler).
    #[test]
    fn skill_sp_cost_to_i16_bytes_unknown_skill() {
        let registry = SkillRegistry::new();
        let result = skill_sp_cost_to_i16_bytes(&registry, 99999, 1);
        assert!(result.is_ok(), "Unbekannter Skill darf nicht fehlschlagen");
        assert_eq!(result.unwrap(), [0x00, 0x00], "Unbekannter Skill hat SP=0");
    }

    /// Test: i16-Überlauf wird als Fehler zurückgegeben, nicht still auf 0 gesetzt.
    #[test]
    fn skill_sp_cost_to_i16_bytes_overflow() {
        let mut registry = SkillRegistry::new();
        let entry = SkillDbEntry {
            nameid: 1,
            name: "OVERFLOW_TEST".to_string(),
            desc: String::new(),
            range: [0; 13],
            hit: 0,
            inf: 0,
            element: [0; 13],
            nk: SkillNk::Nodamage,
            splash: [0; 13],
            max: 1,
            num: [0; 13],
            castcancel: false,
            cast_def_rate: 0,
            skill_type: 0,
            blewcount: [0; 13],
            inf2: 0,
            maxcount: [0; 13],
            castnodex: 0,
            delaynodex: 0,
            nocast: 0,
            giveap: [0; 13],
            unit_id: 0,
            unit_id2: 0,
            unit_layout_type: [0; 13],
            unit_range: [0; 13],
            unit_interval: 0,
            unit_target: 0,
            unit_flag: 0,
            cast: [0; 13],
            delay: [0; 13],
            walkdelay: [0; 13],
            upkeep_time: [0; 13],
            upkeep_time2: [0; 13],
            cooldown: [0; 13],
            require: crate::skill_factory::SkillRequire {
                sp: [0, i32::MAX, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..Default::default()
            },
            unit_nonearnpc_range: 0,
            unit_nonearnpc_type: 0,
            sc: 0,
        };
        let _id = SkillId(1);
        registry.register(entry, Arc::new(DummyBehavior(1)));

        let result = skill_sp_cost_to_i16_bytes(&registry, 1, 1);
        assert!(result.is_err(), "i16-Überlauf muss Fehler zurückgeben");
    }
}
