//! Movement-related packet handlers and helpers.
//! Extracted from `server.rs` as part of MOD-2 (0 Verhaltensänderung).

use crate::handlers::connection::{build_actor_stand_entry_body, build_actor_typed_entry_body};
use crate::handlers::{ClientSession, MapState};
use crate::server::MapError;
use bytes::{BufMut, BytesMut};
use futures::executor::block_on;
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::repositories::NewMemo;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::map_packets::{ZcNotifyMovePacket, ZcNpcAckMapMovePacket};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::task::block_in_place;
use tracing::debug;

// === Movement Packet-IDs (C2S + S2C, wortgleich aus vendor/rodecomp-ref/PacketId.h) ===

/// CZ_REQUEST_MOVE2 (0x035F): V2-Bewegung.
pub(crate) const ID_CZ_REQUEST_MOVE2: u16 = 0x035F;

/// CZ_CHANGE_DIRECTION (0x009B): Richtung ändern.
pub(crate) const ID_CZ_CHANGE_DIRECTION: u16 = 0x009B;

/// ZC_CHANGE_DIRECTION (0x009C): Richtung Antwort.
pub(crate) const ID_ZC_CHANGE_DIRECTION: u16 = 0x009C;

/// CZ_REQ_EMOTION (0x00BF): Emote anfordern.
pub(crate) const ID_CZ_REQ_EMOTION: u16 = 0x00BF;

/// ZC_EMOTION (0x00C0): Emote Antwort.
pub(crate) const ID_ZC_EMOTION: u16 = 0x00C0;

/// CZ_REQ_MEMO (0x011D): Memo-Punkt speichern.
pub(crate) const ID_CZ_MEMO: u16 = 0x011D;

/// ZC_ACK_MEMO (0x0122): Memo-Antwort.
pub(crate) const ID_ZC_ACK_MEMO: u16 = 0x0122;

// ============================================================================
// CZ_REQUEST_MOVE (0x0085, Fixed 10): update position, send ZC_NOTIFY_MOVE.
// ============================================================================

/// CZ_REQUEST_MOVE (0x0085, Fixed 10): update position, send ZC_NOTIFY_MOVE.
pub async fn handle_cz_request_move(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE body too short".into()));
    }

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // CZ_REQUEST_MOVE destination encoding: dest_x (2B LE), dest_y (2B LE) in first 4 bytes.
    let dest_x = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let dest_y = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    let new_pos = GridCoord::new(dest_x, dest_y);

    // === Warp-Trigger (P100-2): prüfe ob Zielkoordinate ein registrierter WarpEntry ist ===
    let warp_entries = state.warp_entries.read().await;
    if let Some(entries) = warp_entries.get(&state.map_name) {
        for entry in entries {
            if entry.x == dest_x.cast_signed() && entry.y == dest_y.cast_signed() {
                // Sofortiger Warp zum Ziel
                let (new_map_id, warp_packet) = do_warp_player(
                    &state,
                    encoder,
                    WarpPlayerParams {
                        entity_id: sess.entity_id,
                        char_id: sess.char_id,
                        current_map_id: sess.map_id,
                        map_name: entry.dest_map.clone(),
                        x: entry.dest_x as i32,
                        y: entry.dest_y as i32,
                    },
                )?;
                sess.map_id = new_map_id;
                sess.character.last_map = entry.dest_map.clone();
                sess.character.last_x = entry.dest_x.cast_unsigned();
                sess.character.last_y = entry.dest_y.cast_unsigned();
                return Ok(Some(warp_packet));
            }
        }
    }
    drop(warp_entries);

    // --- Widescreen AOI: alte sichtbare Entities vor dem Move berechnen ---
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = rates.view_area_size as i32;
    drop(rates);

    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let old_pos = map.get_actor(sess.entity_id).await.map(|a| a.position);

    let old_visible: HashSet<EntityId> = if let Some(pos) = old_pos {
        map.get_actors_in_radius(pos, view_area_size as u16)
            .await
            .into_iter()
            .map(|a| a.entity_id)
            .collect()
    } else {
        HashSet::new()
    };

    // Update actor position in slotmap/world.
    if let Some(mut actor) = map.get_actor(sess.entity_id).await {
        map.remove_actor(sess.entity_id).await;
        actor.set_position(new_pos);
        map.add_actor(actor).await;
    }

    // --- Widescreen AOI: neue sichtbare Entities nach dem Move berechnen ---
    let new_visible: HashSet<EntityId> = map
        .get_actors_in_radius(new_pos, view_area_size as u16)
        .await
        .into_iter()
        .map(|a| a.entity_id)
        .collect();

    let mut combined = Vec::new();

    // VANISH (0x0080, vanish_type=CLR_OUTSIGHT=0) fuer Entities die die Sichtweite verlassen haben
    let left: Vec<_> = old_visible
        .difference(&new_visible)
        .filter(|&&eid| eid != sess.entity_id)
        .collect();
    for &eid in left {
        let mut vanish_body = Vec::with_capacity(5);
        vanish_body.extend_from_slice(&eid.0.to_le_bytes());
        vanish_body.push(0u8); // vanish_type = CLR_OUTSIGHT
        if let Ok(pkt) = encoder.encode_s2c(0x0080, &vanish_body) {
            combined.extend_from_slice(&pkt);
        }
    }

    // NEWENTRY (0x0079) + STANDENTRY (0x0078) fuer neu eingetretene Entities
    let entered: Vec<_> = new_visible
        .difference(&old_visible)
        .filter(|&&eid| eid != sess.entity_id)
        .collect();
    for &eid in &entered {
        if let Some(other) = map.get_actor(*eid).await {
            let newentry_body = build_actor_typed_entry_body(&other);
            if let Ok(pkt) = encoder.encode_s2c(0x0079, &newentry_body) {
                combined.extend_from_slice(&pkt);
            }
            let standentry_body = build_actor_stand_entry_body(&other);
            if let Ok(pkt) = encoder.encode_s2c(0x0078, &standentry_body) {
                combined.extend_from_slice(&pkt);
            }
        }
    }

    // Charakter-Snapshot fuer Vollsave mit aktueller Position halten
    sess.character.last_map = state.map_name.clone();
    sess.character.last_x = dest_x;
    sess.character.last_y = dest_y;

    // Build ZC_NOTIFY_MOVE (0x0086, Fixed 16): body = aid(4) + move_start_time(4) + move_data(6) = 14 bytes.
    let mut move_body = BytesMut::new();
    move_body.put_slice(&sess.entity_id.0.to_le_bytes());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX))
        .unwrap_or(0);
    move_body.put_slice(&now.to_le_bytes());
    move_body.put_slice(&[0u8; 6]);
    let move_packet = encoder
        .encode_s2c(ZcNotifyMovePacket::PACKET_ID, &move_body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))?;

    let mut final_buf = move_packet;
    final_buf.extend_from_slice(&combined);

    if final_buf.is_empty() {
        Ok(None)
    } else {
        Ok(Some(final_buf))
    }
}

// ============================================================================
// CZ_REQUEST_MOVE2 (0x035F, Fixed 5): V2-Bewegung.
// ============================================================================

/// CZ_REQUEST_MOVE2 (0x035F, Fixed 5): V2-Bewegung.
pub async fn handle_cz_request_move2(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE2 body too short".into()));
    }
    // 0x035F: x(2) + y(2) + dir(1) = 5 bytes body
    let _x = u16::from_le_bytes([body.first().copied().unwrap_or(0), body.get(1).copied().unwrap_or(0)]);
    let _y = u16::from_le_bytes([body.get(2).copied().unwrap_or(0), body.get(3).copied().unwrap_or(0)]);
    let _dir = body.get(4).copied().unwrap_or(0);
    debug!("Move2: x={} y={} dir={}", _x, _y, _dir);
    Ok(None)
}

// ============================================================================
// CZ_CHANGE_DIRECTION (0x009B) / CZ_REQ_EMOTION (0x00BF)
// ============================================================================

/// CZ_CHANGE_DIRECTION (0x009B): Richtung ändern. Antwortet mit ZC_CHANGE_DIRECTION (0x009C).
pub async fn handle_cz_change_direction(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Ok(None);
    }
    let _direction = body.first().copied().unwrap_or(0);
    debug!("ChangeDirection: dir={}", _direction);
    // ZC_CHANGE_DIRECTION (0x009C, Fixed 3): ID(2) + dir(1) — kein Längenfeld bei Fixed-Paketen
    let mut wire = Vec::with_capacity(3);
    wire.extend_from_slice(&ID_ZC_CHANGE_DIRECTION.to_le_bytes());
    wire.push(_direction);
    Ok(Some(wire))
}

/// CZ_REQ_EMOTION (0x00BF): Emote. Antwortet mit ZC_EMOTION (0x00C0).
pub async fn handle_cz_req_emotion(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Ok(None);
    }
    let _emotion_id = body.first().copied().unwrap_or(0);
    debug!("Emotion: id={}", _emotion_id);
    // ZC_EMOTION (0x00C0, Fixed 3): ID(2) + emotion_id(1) — kein Längenfeld bei Fixed-Paketen
    let mut wire = Vec::with_capacity(3);
    wire.extend_from_slice(&ID_ZC_EMOTION.to_le_bytes());
    wire.push(_emotion_id);
    Ok(Some(wire))
}

// ============================================================================
// CZ_MEMO (0x011D): Memo-Punkt speichern.
// ============================================================================

/// CZ_MEMO (0x011D, Fixed(2)): Memo-Punkt speichern (aktueller Stand der Session).
/// Body: 0 Bytes (nur Paket-Header, CZ_REQ_MEMO sendet keinen Body).
/// Speichert last_map/last_x/last_y der aktiven Session in MariaDB `memo`
/// (max. 3 Slots pro Char), analog pc_memo in vendor/rathena-ref/src/map/pc.cpp.
pub async fn handle_cz_memo(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Max. 3 Memo-Slots prüfen (rathena-ref: MAX_MEMOPOINTS)
    let existing_memos = state
        .memo_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    if existing_memos.len() >= 3 {
        // Slots voll -> ZC_ACK_MEMO mit result 0 (Fehler)
        let packet = encoder
            .encode_s2c(ID_ZC_ACK_MEMO, &[0u8])
            .map_err(|e| MapError::Codec(e.to_string()))?;
        return Ok(Some(packet));
    }

    // Aktuelle Map + Position aus der Session speichern (nicht aus dem Body)
    let new_memo = NewMemo {
        char_id: sess.character.char_id,
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
    };
    state
        .memo_repo
        .insert(&new_memo)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // ZC_ACK_MEMO (0x0122): Body = result(1) - 1 = success, 0 = fail
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_MEMO, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// ============================================================================
// WarpPlayerParams + do_warp_player
// ============================================================================

/// Warps a player to a new map: aktualisiert die Actor-Position im MapState
/// (WorldDirectory / SlotMap), persistiert die Position in der MariaDB `char`-Tabelle
/// und kodiert ZC_NPCACK_MAPMOVE (0x0091) ueber den Encoder.
pub struct WarpPlayerParams {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub current_map_id: MapId,
    pub map_name: String,
    pub x: i32,
    pub y: i32,
}

pub fn do_warp_player(
    state: &Arc<MapState>,
    encoder: &PacketEncoder,
    params: WarpPlayerParams,
) -> Result<(MapId, Vec<u8>), MapError> {
    let WarpPlayerParams {
        entity_id,
        char_id,
        current_map_id,
        map_name,
        x,
        y,
    } = params;
    let char_id_u64 = char_id.0 as u64;
    let new_pos = GridCoord::new(
        u16::try_from(x).map_err(|_| MapError::Packet("Warp-Koordinate X außerhalb des Bereichs".into()))?,
        u16::try_from(y).map_err(|_| MapError::Packet("Warp-Koordinate Y außerhalb des Bereichs".into()))?,
    );
    let map_name_owned = map_name.to_string();

    // Alle Map-/DB-Zugriffe sind async; auf dem Tokio-Runtime ausführen (block_in_place,
    // da do_warp_player aus dem synchronen Dialog-Loop heraus aufgerufen wird).
    let (target_map_id, packet) = block_in_place(|| {
        block_on(async {
            // 1. Ziel-Map-ID anhand des Namens auflösen.
            let target_map_id = {
                let mut found: Option<MapId> = None;
                for mid in state.world.map_ids().await {
                    if let Some(m) = state.world.get_map(mid).await {
                        if m.config.name == map_name_owned {
                            found = Some(mid);
                            break;
                        }
                    }
                }
                found.ok_or_else(|| MapError::Packet(format!("Ziel-Map '{map_name_owned}' nicht gefunden")))?
            };

            // 2. Actor-Position im MapState aktualisieren (SlotMap / WorldDirectory).
            // Bei Map-Wechsel: vom alten Map entfernen, auf Ziel-Map einfuegen.
            if target_map_id != current_map_id {
                if let Some(old_map) = state.world.get_map(current_map_id).await {
                    if let Some(mut actor) = old_map.get_actor(entity_id).await {
                        old_map.remove_actor(entity_id).await;
                        actor.set_position(new_pos);
                        actor.map_id = target_map_id;
                        if let Some(target_map) = state.world.get_map(target_map_id).await {
                            target_map.add_actor(actor).await;
                        }
                    }
                }
            } else {
                // Gleiche Map: Actor entfernen, mit neuer Position wieder einfuegen.
                if let Some(map) = state.world.get_map(current_map_id).await {
                    if let Some(mut actor) = map.get_actor(entity_id).await {
                        map.remove_actor(entity_id).await;
                        actor.set_position(new_pos);
                        map.add_actor(actor).await;
                    }
                }
            }

            // 3. Position in der MariaDB `char`-Tabelle persistieren.
            state
                .character_repo
                .update_position(char_id_u64, &map_name_owned, new_pos.x, new_pos.y, 1)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;

            // 4. ZC_NPCACK_MAPMOVE (0x0091) ueber den Encoder kodieren.
            // Wire (Fixed 22): [2B ID][Body]; Body = map_name[16] + x(2) + y(2) = 20 Bytes.
            let mut body = BytesMut::new();
            let mut map_bytes = [0u8; 16];
            let nb = map_name_owned.as_bytes();
            let n = nb.len().min(16);
            map_bytes
                .get_mut(..n)
                .ok_or_else(|| MapError::Packet("map_bytes slice".into()))?
                .copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("nb slice".into()))?);
            body.put_slice(&map_bytes);
            body.put_slice(&new_pos.x.to_le_bytes());
            body.put_slice(&new_pos.y.to_le_bytes());
            let packet = encoder
                .encode_s2c(ZcNpcAckMapMovePacket::PACKET_ID, &body.freeze())
                .map_err(|e| MapError::Codec(e.to_string()))?;

            Ok::<(MapId, Vec<u8>), MapError>((target_map_id, packet))
        })
    })?;

    Ok((target_map_id, packet))
}
