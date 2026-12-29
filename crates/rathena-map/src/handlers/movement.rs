//! Movement-related packet handlers and helpers.
//! Extracted from `server.rs` as part of MOD-2 (0 Verhaltensänderung).

use crate::handlers::{ClientSession, MapState};
use crate::pathfinding::{Pathfinder, MAX_WALKPATH};
use crate::server::MapError;
use bytes::{BufMut, Bytes, BytesMut};
use futures::executor::block_on;
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::repositories::NewMemo;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::map_packets::ZcNpcAckMapMovePacket;
use std::sync::Arc;
use tokio::task::block_in_place;
use tracing::{debug, warn};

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

// === S2C Movement Packet-IDs (wortgleich aus vendor/rodecomp-ref/PacketId.h) ===

/// ZC_NOTIFY_PLAYERMOVE (0x0087): Eigenes Gehen an Self.
/// Body = move_start_time(4) + packed 6B Coords. Fixed(12) per lengths.rs.
pub(crate) const ID_ZC_NOTIFY_PLAYERMOVE: u16 = 0x0087;

/// ZC_NOTIFY_MOVE (0x0086): Gehen an AOI-Nachbarn.
/// Body = aid(4) + move_start_time(4) + packed 6B Coords. Fixed(16) per lengths.rs.
pub(crate) const ID_ZC_NOTIFY_MOVE: u16 = 0x0086;

/// Server-autoritativ vorgebbares Walk-Tempo (ms pro Zell-Schritt).
/// Der Server schreitet selbst Zelle für Zelle vor → Speedhack strukturell verhindert.
pub(crate) const DEFAULT_WALK_SPEED_MS: u32 = 200;

/// Mindestabstand (ms) zwischen zwei Re-Path-Klicks. Klicks darunter werden ignoriert.
pub(crate) const REPATH_MIN_INTERVAL_MS: u64 = 50;

/// Aktiver Zell-fuer-Zell-Walk eines Spielers (Anti-Rubberbanding).
/// path[0] ist die Zelle, auf der der Spieler beim Walk-Start stand; path[1..] die restlichen Schritte.
#[derive(Debug, Clone)]
pub struct WalkState {
    pub path: Vec<GridCoord>,
    pub next_idx: usize,
    pub speed_ms: u32,
    pub last_step_tick: u64,
    pub start_tick: u64,
    pub dest_x: u16,
    pub dest_y: u16,
    pub map_id: MapId,
    pub active: bool,
    pub last_path_request_tick: u64,
}

// ============================================================================
// CZ_REQUEST_MOVE (0x0085, Fixed 10): update position, start cell-by-cell walk.
// ============================================================================

/// CZ_REQUEST_MOVE (0x0085, Fixed 10): startet einen server-autoritativen,
/// zell-für-zell Walk zum Ziel. Teleportiert NICHT sofort ans Ziel.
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

    // CZ_REQUEST_MOVE destination encoding: dest_x (2B LE), dest_y (2B LE) in den ersten 4 Bytes.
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

    // === Warp-Trigger (P100-2): Ziel ist ein registrierter WarpEntry? ===
    let warp_entries = state.warp_entries.read().await;
    let warp_target: Option<(String, i32, i32)> = warp_entries.get(&state.map_name).and_then(|entries| {
        entries.iter().find_map(|entry| {
            if entry.x == dest_x.cast_signed() && entry.y == dest_y.cast_signed() {
                Some((entry.dest_map.clone(), entry.dest_x as i32, entry.dest_y as i32))
            } else {
                None
            }
        })
    });
    drop(warp_entries);

    if let Some((map_name, x, y)) = warp_target {
        let session_map_name = map_name.clone();
        let (new_map_id, warp_packet) = do_warp_player(
            &state,
            encoder,
            WarpPlayerParams {
                entity_id: sess.entity_id,
                char_id: sess.char_id,
                current_map_id: sess.map_id,
                map_name,
                x,
                y,
            },
        )?;
        sess.map_id = new_map_id;
        sess.character.last_map = session_map_name;
        sess.character.last_x = u16::try_from(x).unwrap_or(0);
        sess.character.last_y = u16::try_from(y).unwrap_or(0);
        return Ok(Some(warp_packet));
    }

    // Walk initialisieren: A*-Pfad ab aktueller Zelle, server-autoritatives Stepping.
    initiate_walk(state, sess, dest_x, dest_y).await
}

/// CZ_REQUEST_MOVE2 (0x035F, Fixed 10): V2-Bewegung — gleiche Walk-Logik wie CZ_REQUEST_MOVE.
/// Akzeptiert sowohl 5-Byte-Body (x2+y2+dir1, legacy) als auch 8-Byte-Body (x2+y2+padding4).
pub async fn handle_cz_request_move2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE2 body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let dest_x = u16::from_le_bytes([body[0], body[1]]);
    let dest_y = u16::from_le_bytes([body[2], body[3]]);
    // 0x035F übermittelt zudem Richtung (Byte 4), die für den Walk-Zielwert nicht benötigt wird.
    let _dir = body.get(4).copied().unwrap_or(0);
    debug!("Move2: x={} y={} dir={}", dest_x, dest_y, _dir);
    initiate_walk(state, sess, dest_x, dest_y).await
}

/// Startet einen server-autoritativen Zell-für-Zell-Walk für `sess` zum Ziel.
/// Sendet sofort ZC_NOTIFY_PLAYERMOVE (0x0087) an Self und ZC_NOTIFY_MOVE (0x0086)
/// an die AOI-Nachbar-Spieler. Das schrittweise Vorrücken übernimmt `walk_tick_loop`.
async fn initiate_walk(
    state: Arc<MapState>,
    sess: &mut ClientSession,
    dest_x: u16,
    dest_y: u16,
) -> Result<Option<Vec<u8>>, MapError> {
    let now = server_tick_ms();

    // Anti-Cheat: Re-Path-Klicks enger als 50ms werden ignoriert.
    {
        let walk_states = state.walk_states.read().await;
        if let Some(s) = walk_states.get(&sess.entity_id) {
            if now.saturating_sub(s.last_path_request_tick) < REPATH_MIN_INTERVAL_MS {
                return Ok(None);
            }
        }
    }

    let map_id = sess.map_id;
    let Some(map) = state.world.get_map(map_id).await else {
        return Ok(None);
    };
    let cur_pos = map
        .get_actor(sess.entity_id)
        .await
        .map(|a| a.position)
        .unwrap_or_else(|| GridCoord::new(sess.character.last_x, sess.character.last_y));

    // A*-Pfad (8-direktional, Corner-Cutting-Regel nach path.cpp) ab aktueller Zelle.
    // Nahtloses Re-Pathing: der Pfad beginnt immer bei der aktuellen Zwischen-Zelle.
    let pathfinder = Pathfinder::new(map.config.width, map.config.height);
    let result = pathfinder.find_path_diagonal(cur_pos, GridCoord::new(dest_x, dest_y), |cell| {
        is_cell_blocked(cell, &map)
    });
    if !result.found || result.path.is_empty() || result.path.len() > MAX_WALKPATH {
        return Ok(None);
    }
    let path = result.path;

    // WalkState (path[0] = aktuelle Zelle, path[1..] = noch auszuführende Schritte).
    let walk_state = WalkState {
        path: path.clone(),
        next_idx: 1,
        speed_ms: DEFAULT_WALK_SPEED_MS,
        last_step_tick: now,
        start_tick: now,
        dest_x,
        dest_y,
        map_id,
        active: true,
        last_path_request_tick: now,
    };
    state.walk_states.write().await.insert(sess.entity_id, walk_state);

    // 0x0087 an den Walkenden selbst ueber das direkte Antwortpaket (zurueck an den Client).
    // 0x0086 an AOI-Nachbarn ueber den walk_tx_map Kanal (für den Walk-Tick-Loop und
    // nachbarliche Sichtbarkeit).
    let next_cell = path.get(1).copied().unwrap_or(cur_pos);
    let move_data = pack_move_data(cur_pos.x, cur_pos.y, next_cell.x, next_cell.y);
    let start_tick = u32::try_from(now & 0xFFFF_FFFF).unwrap_or(0);

    // 0x0087 ZC_NOTIFY_PLAYERMOVE an Self (direkte Antwort an den Client).
    let mut pkt87 = Vec::with_capacity(12);
    pkt87.extend_from_slice(&ID_ZC_NOTIFY_PLAYERMOVE.to_le_bytes());
    pkt87.extend_from_slice(&start_tick.to_le_bytes());
    pkt87.extend_from_slice(&move_data);

    // 0x0086 ZC_NOTIFY_MOVE an AOI-Nachbar-Spieler ueber deren Outbound-Kanäle.
    let pkt86 = build_notify_move(sess.entity_id, start_tick, &move_data);
    let rates = state.battle_conf_rates.read().await;
    let view_area_size = u16::try_from(rates.view_area_size).unwrap_or(u16::MAX);
    drop(rates);
    let neighbors = map.get_actors_in_radius(cur_pos, view_area_size).await;
    for nb in neighbors {
        if nb.entity_id == sess.entity_id {
            continue;
        }
        if let Some(tx) = state.walk_tx_map.read().await.get(&nb.entity_id) {
            let _ = tx.send(Bytes::from(pkt86.clone()));
        }
    }

    // Session-Position bleibt bis zum tatsächlichen Ankunft auf der aktuellen Zelle.
    sess.character.last_map = state.map_name.clone();
    sess.character.last_x = cur_pos.x;
    sess.character.last_y = cur_pos.y;

    Ok(Some(pkt87))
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

            // 3. Position in der MariaDB `char`-Tabelle persistieren
            // (fehler-tolerant: Respawn/Warp darf nicht am DB-Zugang scheitern)
            if let Err(e) = state
                .character_repo
                .update_position(char_id_u64, &map_name_owned, new_pos.x, new_pos.y, 1)
                .await
            {
                warn!("do_warp_player: Positionspersistierung fuer Char {char_id_u64} fehlgeschlagen: {e}");
            }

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

/// Gibt den aktuellen, monotonen Server-Tick in Millisekunden zurück.
/// Einheitliche Zeitquelle fuer ZC_NOTIFY_TIME (0x007F) und
/// ZC_NOTIFY_PLAYERMOVE (0x0087) (NET-OPT-1).
pub fn server_tick_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

/// Packt zwei Koordinatenpaare (x1,y1,x2,y2) in 6 Bytes
/// (C++ WBUFPOS2-Format, wie in clif_walkok verwendet).
pub(crate) fn pack_move_data(x1: u16, y1: u16, x2: u16, y2: u16) -> [u8; 6] {
    let mut d = [0u8; 6];
    d[0] = (x1 & 0xFF) as u8;
    d[1] = ((x1 >> 8) & 0x0F) as u8 | (((y1 & 0x0F) as u8) << 4);
    d[2] = ((y1 >> 4) & 0xFF) as u8;
    d[3] = (x2 & 0xFF) as u8;
    d[4] = ((x2 >> 8) & 0x0F) as u8 | (((y2 & 0x0F) as u8) << 4);
    d[5] = ((y2 >> 4) & 0xFF) as u8;
    d
}

/// Erzeugt das ZC_NOTIFY_MOVE (0x0086) Wire-Paket (Fixed 16: [2B ID][14B Body]).
pub(crate) fn build_notify_move(aid: EntityId, start_tick: u32, move_data: &[u8; 6]) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(16);
    pkt.extend_from_slice(&ID_ZC_NOTIFY_MOVE.to_le_bytes());
    pkt.extend_from_slice(&aid.0.to_le_bytes());
    pkt.extend_from_slice(&start_tick.to_le_bytes());
    pkt.extend_from_slice(move_data);
    pkt
}

/// Prueft, ob eine Grid-Zelle auf der Map nicht begehbar ist.
/// Fehlender Eintrag in cell_flags = begehbar (Bit 0 = walkable).
fn is_cell_blocked(cell: GridCoord, map: &crate::world_directory::WorldMap) -> bool {
    let flags = map.cell_flags.read().unwrap_or_else(|e| e.into_inner());
    let walkable = flags
        .get(&(cell.x as i32, cell.y as i32))
        .map(|f| (f & 0x1) != 0)
        .unwrap_or(true);
    !walkable
}
