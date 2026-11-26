//! Map Server — echter TCP Map-Server auf Port 5121.
//! Verdrahtet WorldDirectory, SlotMap, MapActor und Char-Inter-Link.
//! Zero unsafe_code, strict clippy, kein unwrap/expect/panic in Produktion.

use crate::{MapActor, MapConfig, MapScriptHost, WorldDirectory};
use bytes::{BufMut, BytesMut};
use futures;
use hmac::{Hmac, Mac};
use rathena_common::{CharId, EntityId, GridCoord, MapId};
use rathena_db::{Character, CharacterRepository, ResilientPool};
use rathena_protocol::codec::{PacketDecoder, PacketEncoder, PacketFrame};
use rathena_protocol::gameplay_packets::{
    ZcCloseDialogPacket, ZcMenuListPacket, ZcSayDialogPacket, ZcWaitDialogPacketFixed,
};
use rathena_protocol::map_packets::{ZcAcceptEnterPacket, ZcAidPacket, ZcNotifyMovePacket, ZcNpcAckMapMovePacket};
use rathena_script::{
    script_coroutine::{CoroutineState, ScriptCoroutine},
    script_host::ScriptHost,
    Value,
};
use serde::Deserialize;
use sha2::Sha256;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

type HmacSha256 = Hmac<Sha256>;

const INTER_AUTH_PACKET_ID: u16 = 0x2712;
const INTER_AUTH_ACK: &[u8; 2] = &[0x12, 0x27];
const TIMEOUT_SECS: u64 = 10;
const TICK_INTERVAL_MS: u64 = 100;

/// Errors for the map server.
#[derive(Debug, Error)]
pub enum MapError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Codec error: {0}")]
    Codec(String),
    #[error("Database error: {0}")]
    Db(String),
    #[error("Inter-server error: {0}")]
    InterServer(String),
    #[error("Packet error: {0}")]
    Packet(String),
    #[error("Bind error: {0}")]
    Bind(String),
    #[error("Shutdown in progress")]
    Shutdown,
}

/// Map configuration loaded from YAML — no password fields.
#[derive(Debug, Clone, Deserialize)]
pub struct MapConfigYaml {
    pub bind_ip: Option<String>,
    pub bind_port: Option<u16>,
    pub map_name: Option<String>,
    pub map_id: Option<u16>,
    pub http_bind_port: Option<u16>,
    pub log_level: Option<String>,
}

/// Shared server state for the map server.
pub struct MapState {
    pub world: Arc<WorldDirectory>,
    pub character_repo: Arc<CharacterRepository>,
    pub inventory_repo: Arc<rathena_db::InventoryRepository>,
    pub db_pool: Arc<ResilientPool>,
    pub hmac_key: Vec<u8>,
    pub map_name: String,
    pub map_id: MapId,
    pub char_inter_port: u16,
    pub shutdown: Arc<ShutdownCoordinator>,
    pub sessions: Arc<RwLock<HashMap<EntityId, ClientSession>>>,
    /// Optional character cache for testing (gid -> Character).
    pub character_cache: Arc<RwLock<HashMap<u32, Character>>>,
    /// NPC scripts indexed by entity ID (loaded by NpcLoader at boot).
    pub npc_scripts: Arc<RwLock<HashMap<u32, rathena_script::ast::Script>>>,
}

/// Client session tracked during an active map connection.
#[derive(Debug, Clone)]
pub struct ClientSession {
    pub entity_id: EntityId,
    pub char_id: CharId,
    pub account_id: u32,
    pub map_id: MapId,
    /// Active NPC dialog coroutine (if the player is in an NPC conversation).
    pub script_coroutine: Option<ScriptCoroutine<MapScriptHost>>,
    /// NPC entity ID the player is currently talking to.
    pub npc_entity_id: Option<u32>,
}

/// Graceful shutdown coordinator for the map server.
#[derive(Debug)]
pub struct ShutdownCoordinator {
    tx: broadcast::Sender<()>,
    shutting_down: std::sync::atomic::AtomicBool,
}

impl Clone for ShutdownCoordinator {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            shutting_down: std::sync::atomic::AtomicBool::new(
                self.shutting_down.load(std::sync::atomic::Ordering::SeqCst),
            ),
        }
    }
}

impl Default for ShutdownCoordinator {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(16);
        Self {
            tx,
            shutting_down: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl ShutdownCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.tx.subscribe()
    }

    pub fn trigger(&self) -> Result<(), MapError> {
        if self.shutting_down.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(MapError::Shutdown);
        }
        let _ = self.tx.send(());
        Ok(())
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Starts the map server: binds TcpListener, returns local_addr, spawns accept-loop +
/// inter-client + map-actor tick-loop.
pub async fn start_map_server(
    state: Arc<MapState>,
    addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<SocketAddr, MapError> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| MapError::Bind(e.to_string()))?;
    let local_addr = listener.local_addr().map_err(MapError::Io)?;
    info!("Map server listening on {}", local_addr);

    // Register the map in WorldDirectory.
    let map_config = MapConfig {
        map_id: state.map_id,
        name: state.map_name.clone(),
        width: 100,
        height: 100,
        cell_size: 16,
        pvp: false,
        save_point: false,
    };
    state.world.register_map(map_config).await;

    let char_inter_port = state.char_inter_port;

    // Inter-client to Char server (port from state).
    let state_inter = Arc::clone(&state);
    let shutdown_inter = shutdown.clone();
    tokio::spawn(async move {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), char_inter_port);
        if let Err(e) = inter_client_task(state_inter, addr, shutdown_inter).await {
            error!("Inter-client task error: {}", e);
        }
    });

    // Accept loop.
    let state_accept = Arc::clone(&state);
    let shutdown_accept = shutdown.clone();
    tokio::spawn(async move {
        accept_loop(listener, state_accept, shutdown_accept).await;
    });

    // Map actor tick loop.
    let state_tick = Arc::clone(&state);
    let shutdown_tick = shutdown.clone();
    tokio::spawn(async move {
        map_actor_tick_loop(state_tick, shutdown_tick).await;
    });

    Ok(local_addr)
}

/// Accept loop: accepts incoming client connections and spawns a handler per connection.
async fn accept_loop(listener: TcpListener, state: Arc<MapState>, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((stream, addr)) => {
                        let s = Arc::clone(&state);
                        tokio::spawn(async move {
                            if let Err(e) = client_handler(s, stream).await {
                                warn!("Client handler error for {}: {}", addr, e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {}", e);
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Map accept loop shutting down");
                break;
            }
        }
    }
}

/// Per-client handler: decodes C2S packets, routes them, sends S2C responses.
async fn client_handler(state: Arc<MapState>, stream: TcpStream) -> Result<(), MapError> {
    let peer_addr = stream.peer_addr().map_err(MapError::Io)?;
    info!("Client connected from {}", peer_addr);

    let mut decoder = PacketDecoder::new();
    let encoder = PacketEncoder::new();
    let (mut read_half, mut write_half) = stream.into_split();
    let mut buffer = BytesMut::new();
    let mut shutdown_rx = state.shutdown.subscribe();
    let mut session: Option<ClientSession> = None;

    loop {
        tokio::select! {
            result = read_half.read_buf(&mut buffer) => {
                match result {
                    Ok(0) => {
                        info!("Client disconnected: {}", peer_addr);
                        break;
                    }
                    Ok(n) => {
                        if n > 0 {
                            let data = buffer.split_to(n).freeze();
                            info!("Raw read {} bytes: {:02X?}", n, data.get(..std::cmp::min(n, 32)));
                            decoder
                                .feed(&data)
                                .map_err(|e| MapError::Codec(e.to_string()))?;

                            loop {
                                match decoder.decode_next_c2s() {
                                    Ok(Some(frame)) => {
                                        let response = handle_packet(
                                            Arc::clone(&state),
                                            &mut session,
                                            frame,
                                            &encoder,
                                        )
                                        .await;
                                        match response {
                                            Ok(Some(bytes)) => {
                                                write_half
                                                    .write_all(&bytes)
                                                    .await
                                                    .map_err(MapError::Io)?;
                                                write_half
                                                    .flush()
                                                    .await
                                                    .map_err(MapError::Io)?;
                                            }
                                            Ok(None) => {}
                                            Err(e) => {
                                                error!("Packet handling error for {}: {}", peer_addr, e);
                                            }
                                        }
                                    }
                                    Ok(None) => break,
                                    Err(e) => {
                                        error!(
                                            "Packet decode error from {}: {}",
                                            peer_addr, e
                                        );
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("Read error from {}: {}", peer_addr, e);
                        break;
                    }
                }
            }
            _ = async {
                let _ = shutdown_rx.recv().await;
            } => {
                info!(
                    "Shutdown signal received, closing client connection {}",
                    peer_addr
                );
                break;
            }
        }
    }

    // On disconnect: save position + remove actor from slotmap/world.
    if let Some(s) = session {
        let _ = save_char_position(Arc::clone(&state), s.char_id, s.map_id).await;
        let _ = remove_actor(Arc::clone(&state), s.entity_id, s.map_id).await;
        state.sessions.write().await.remove(&s.entity_id);
    }

    Ok(())
}

/// Routes a decoded C2S packet to the appropriate handler.
async fn handle_packet(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    frame: PacketFrame,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    match frame.packet_id {
        0x0436 => handle_cz_enter2(Arc::clone(&state), session, &frame.body, encoder).await,
        0x007D => handle_cz_notify_actor_init(session),
        0x0085 => handle_cz_request_move(Arc::clone(&state), session, &frame.body, encoder).await,
        0x008C => handle_cz_request_chat(session, &frame.body, encoder),
        // === NPC Dialog Packets (REM-5.3b) ===
        0x0090 => handle_cz_contact_npc(Arc::clone(&state), session, &frame.body, encoder).await,
        0x00B9 => handle_cz_req_next_script(Arc::clone(&state), session, encoder).await,
        0x00B8 => handle_cz_choose_menu(Arc::clone(&state), session, &frame.body, encoder).await,
        0x0146 => handle_cz_close_dialog(session).await,
        0x0143 => handle_cz_input_editdlg(Arc::clone(&state), session, &frame.body, encoder).await,
        _ => {
            debug!("Unhandled client packet 0x{:04X}", frame.packet_id);
            Ok(None)
        }
    }
}

/// CZ_ENTER2 (0x0436, Fixed 23): enter zone request.
/// Loads char from MariaDB by GID (char_id), spawns MapActor, sends ZC_AID + ZC_ACCEPT_ENTER.
async fn handle_cz_enter2(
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
        script_coroutine: None,
        npc_entity_id: None,
    };
    *session = Some(client_session.clone());
    state.sessions.write().await.insert(entity_id, client_session);

    // Build ZC_AID (0x0283, Fixed 20): body = aid(4) + gid(4) + auth_code(4) + unk1(4) + unk2(2) = 18 bytes.
    let mut aid_body = BytesMut::new();
    aid_body.put_slice(&aid.to_le_bytes());
    aid_body.put_slice(&0u32.to_le_bytes()); // gid
    aid_body.put_slice(&0i32.to_le_bytes()); // auth_code
    aid_body.put_slice(&0u32.to_le_bytes()); // unk1
    aid_body.put_slice(&0u16.to_le_bytes()); // unk2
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

    info!("Player {} entered map {} as entity {}", aid, map_id.0, entity_id.0);
    Ok(Some(combined))
}

/// CZ_NOTIFY_ACTORINIT (0x007D, Fixed 2): mark player as active.
fn handle_cz_notify_actor_init(session: &mut Option<ClientSession>) -> Result<Option<Vec<u8>>, MapError> {
    if let Some(s) = session {
        debug!("Actor init for entity {}", s.entity_id.0);
    }
    Ok(None)
}

/// CZ_REQUEST_MOVE (0x0085, Fixed 10): update position, send ZC_NOTIFY_MOVE.
async fn handle_cz_request_move(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQUEST_MOVE body too short".into()));
    }

    let sess = session
        .as_ref()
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

    // Update actor position in slotmap/world.
    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    if let Some(mut actor) = map.get_actor(sess.entity_id).await {
        map.remove_actor(sess.entity_id).await;
        actor.set_position(new_pos);
        map.add_actor(actor).await;
    }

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

    Ok(Some(move_packet))
}

/// CZ_REQUEST_CHAT (0x008C, Fixed 14): echo chat notification back.
fn handle_cz_request_chat(
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    debug!("Chat packet received");
    Ok(None)
}

// ============================================================================
// NPC Dialog Packet Helpers (REM-5.3b)
// ============================================================================

/// Encodes ZC_SAY_DIALOG (0x00B4, Variable): body = length(2) + npc_id(4) + text.
fn encode_say_dialog(encoder: &PacketEncoder, npc_id: i32, text: &str) -> Result<Vec<u8>, MapError> {
    let mut body = BytesMut::new();
    let text_bytes = text.as_bytes();
    let total_body_len = 2usize.saturating_add(4).saturating_add(text_bytes.len());
    let total_body_len_u16 = u16::try_from(total_body_len).unwrap_or(0);
    body.put_slice(&total_body_len_u16.to_le_bytes());
    body.put_slice(&npc_id.cast_unsigned().to_le_bytes());
    body.extend_from_slice(text_bytes);
    encoder
        .encode_s2c(ZcSayDialogPacket::PACKET_ID, &body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Encodes ZC_WAIT_DIALOG (0x00B5, Fixed 6): packet_id(2) + value(4).
fn encode_wait_dialog(value: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcWaitDialogPacketFixed::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&value.to_le_bytes());
    wire
}

/// Encodes ZC_CLOSE_DIALOG (0x00B6, Fixed 6): packet_id(2) + npc_id(4).
fn encode_close_dialog(npc_id: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcCloseDialogPacket::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&npc_id.cast_unsigned().to_le_bytes());
    wire
}

/// Encodes ZC_MENU_LIST (0x00B7, Variable): body = length(2) + npc_id(4) + text (newline-separated options).
fn encode_menu_list(encoder: &PacketEncoder, npc_id: i32, options: &[&str]) -> Result<Vec<u8>, MapError> {
    let mut body = BytesMut::new();
    let text = options.join("\n");
    let text_bytes = text.as_bytes();
    let total_body_len = 2usize.saturating_add(4).saturating_add(text_bytes.len());
    let total_body_len_u16 = u16::try_from(total_body_len).unwrap_or(0);
    body.put_slice(&total_body_len_u16.to_le_bytes());
    body.put_slice(&npc_id.cast_unsigned().to_le_bytes());
    body.extend_from_slice(text_bytes);
    encoder
        .encode_s2c(ZcMenuListPacket::PACKET_ID, &body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Runs the NPC dialog coroutine until it yields or finishes, collecting
/// dialog packets to send to the client.
///
/// Flow pro Iteration:
///   1. Say-Dialogs für alle gepufferten Nachrichten senden (und Buffer leeren)
///   2. Pending Warp ausfuehren: MapState-Actor-Position + MariaDB `char`-Tabelle
///      aktualisieren + ZC_NPCACK_MAPMOVE über den Encoder senden
///   3. Bei Finish/Close: ZC_CLOSE_DIALOG senden, Session freigeben
///   4. Bei Yield: close2/closed -> Close; options -> ZC_MENU_LIST;
///      ansonsten ZC_WAIT_DIALOG (Client muss CZ_REQ_NEXT_SCRIPT senden)
fn run_npc_dialog(
    state: &Arc<MapState>,
    session: &mut ClientSession,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let mut combined = Vec::new();

    loop {
        match session.script_coroutine.as_mut() {
            Some(co) => {
                let cont = co.run().map_err(|e| MapError::Packet(e.to_string()))?;

                // Dialog-Buffer sauber mit if let Some() entpacken (NpcDialogBuffer mit
                // named fields statt 5er-Tupel). Puffer wird bei Bedarf angelegt.
                let host = co.host();
                let rid = host.attached_rid().unwrap_or(0);
                let buffer = host.dialogs.get_or_create_buffer(rid, |b| b.clone());

                let npc_id = session.npc_entity_id.unwrap_or(0).cast_signed();

                // 1. Say-Dialogs für alle gepufferten Nachrichten senden, Buffer leeren.
                if !buffer.messages.is_empty() {
                    for msg in &buffer.messages {
                        combined.extend_from_slice(&encode_say_dialog(encoder, npc_id, msg)?);
                    }
                    let _ = host.dialogs.with_buffer(rid, |b| b.messages.clear());
                }

                // 2. Pending Warp ausführen (vor Close, damit Warp-Paket vor dem
                //    Schließen des Dialogs an den Client geht).
                if let Some((map_name, x, y)) = buffer.pending_warp {
                    let (new_map_id, warp_packet) = do_warp_player(
                        state,
                        session.entity_id,
                        session.char_id,
                        session.map_id,
                        encoder,
                        &map_name,
                        x,
                        y,
                    )?;
                    session.map_id = new_map_id;
                    combined.extend_from_slice(&warp_packet);
                    let _ = host.dialogs.with_buffer(rid, |b| b.pending_warp = None);
                    // Coroutine nach dem Warp weiterlaufen lassen
                    continue;
                }

                // 3. Coroutine beendet -> Close-Dialog senden und Session freigeben.
                if !cont {
                    match co.state() {
                        CoroutineState::Finished | CoroutineState::Closed => {
                            combined.extend_from_slice(&encode_close_dialog(npc_id));
                            session.script_coroutine = None;
                            session.npc_entity_id = None;
                            return Ok(Some(combined));
                        }
                        _ => return Ok(Some(combined)),
                    }
                }

                // 4. Yielded — auf Client-Eingabe warten.
                if buffer.close2 || buffer.closed {
                    combined.extend_from_slice(&encode_close_dialog(npc_id));
                    session.script_coroutine = None;
                    session.npc_entity_id = None;
                    return Ok(Some(combined));
                }
                if !buffer.options.is_empty() {
                    // Menü angezeigt -> auf CZ_CHOOSE_MENU warten
                    let opts: Vec<&str> = buffer.options.iter().map(|s| s.as_str()).collect();
                    combined.extend_from_slice(&encode_menu_list(encoder, npc_id, &opts)?);
                    return Ok(Some(combined));
                }
                // Keine weitere Ausgabe -> ZC_WAIT_DIALOG senden, Coroutine ruht bis
                // der Client CZ_REQ_NEXT_SCRIPT sendet.
                combined.extend_from_slice(&encode_wait_dialog(1));
                return Ok(Some(combined));
            }
            None => return Ok(None),
        }
    }
}

/// Handles CZ_CONTACTNPC (0x0090): starts an NPC dialog coroutine.
async fn handle_cz_contact_npc(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_CONTACTNPC body too short".into()));
    }
    let npc_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _contact_type = body
        .get(4)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 4".into()))?;

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Look up NPC script by entity ID
    let scripts = state.npc_scripts.read().await;
    let script = scripts.get(&npc_id).cloned();
    drop(scripts);

    let script = match script {
        Some(s) => s,
        None => {
            debug!("No script for NPC entity {}", npc_id);
            return Ok(None);
        }
    };

    // Create MapScriptHost for this session
    let host = MapScriptHost::new(
        Arc::clone(&state.world),
        Some(Arc::clone(&state.character_repo)),
        Some(Arc::clone(&state.inventory_repo)),
        Some(Arc::clone(&state.db_pool)),
        None,
        None,
        None,
        None,
        None,
        None,
        Arc::new(PacketEncoder::new()),
    );
    let mut host = host;
    host.attach_rid(sess.entity_id.0);

    // Create coroutine and run it
    let co = ScriptCoroutine::new(host, &script);
    sess.script_coroutine = Some(co);
    sess.npc_entity_id = Some(npc_id);

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_REQ_NEXT_SCRIPT (0x00B9): resumes a paused NPC dialog coroutine.
async fn handle_cz_req_next_script(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_CHOOSE_MENU (0x00B8): resumes coroutine with menu selection.
async fn handle_cz_choose_menu(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_CHOOSE_MENU body too short".into()));
    }
    let _npc_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let selection = body
        .get(4)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 4".into()))?;

    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if let Some(co) = sess.script_coroutine.as_mut() {
        co.resume(Some(Value::Int(selection as i64)));
    }

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_CLOSE_DIALOG (0x00BA): ends the NPC dialog.
async fn handle_cz_close_dialog(session: &mut Option<ClientSession>) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    sess.script_coroutine = None;
    sess.npc_entity_id = None;
    Ok(Some(encode_close_dialog(0)))
}

/// Handles CZ_INPUT_EDITDLG (0x00BB): resumes coroutine with input value.
async fn handle_cz_input_editdlg(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let _input = String::from_utf8_lossy(body);
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if let Some(co) = sess.script_coroutine.as_mut() {
        co.resume(Some(Value::Str(_input.to_string())));
    }

    run_npc_dialog(&state, sess, encoder)
}

/// Warps a player to a new map: aktualisiert die Actor-Position im MapState
/// (WorldDirectory / SlotMap), persistiert die Position in der MariaDB `char`-Tabelle
/// und kodiert ZC_NPCACK_MAPMOVE (0x0091) ueber den Encoder.
fn do_warp_player(
    state: &Arc<MapState>,
    entity_id: EntityId,
    char_id: CharId,
    current_map_id: MapId,
    encoder: &PacketEncoder,
    map_name: &str,
    x: i32,
    y: i32,
) -> Result<(MapId, Vec<u8>), MapError> {
    let char_id_u64 = char_id.0 as u64;
    let new_pos = GridCoord::new(
        u16::try_from(x).map_err(|_| MapError::Packet("Warp-Koordinate X außerhalb des Bereichs".into()))?,
        u16::try_from(y).map_err(|_| MapError::Packet("Warp-Koordinate Y außerhalb des Bereichs".into()))?,
    );
    let map_name_owned = map_name.to_string();

    // Alle Map-/DB-Zugriffe sind async; auf dem Tokio-Runtime ausführen (block_in_place,
    // da do_warp_player aus dem synchronen Dialog-Loop heraus aufgerufen wird).
    let (target_map_id, packet) = tokio::task::block_in_place(|| {
        futures::executor::block_on(async {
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

/// Persists character position to MariaDB on disconnect.
async fn save_char_position(state: Arc<MapState>, char_id: CharId, _map_id: MapId) -> Result<(), MapError> {
    state
        .character_repo
        .update_position(char_id.0 as u64, &state.map_name, 0, 0, 0)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    Ok(())
}

/// Removes an actor from slotmap/world on disconnect.
async fn remove_actor(state: Arc<MapState>, entity_id: EntityId, map_id: MapId) -> Result<(), MapError> {
    let map = state
        .world
        .get_map(map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;
    map.remove_actor(entity_id).await;
    Ok(())
}

/// Inter-client task: connects to Char inter-server (port 6122), performs HMAC auth,
/// registers map name via GetMapName (0x2afa), then waits for shutdown.
async fn inter_client_task(
    state: Arc<MapState>,
    char_inter_addr: SocketAddr,
    shutdown: CancellationToken,
) -> Result<(), MapError> {
    info!("Connecting to Char inter-server at {}", char_inter_addr);

    let stream = tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), TcpStream::connect(char_inter_addr))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout connecting to char: {}", e)))?
        .map_err(MapError::Io)?;

    let (mut read_half, mut write_half) = stream.into_split();

    // Build HMAC auth packet (0x2712): [2B ID][2B TotalLen][Payload][MAC32].
    let mut payload = BytesMut::new();
    payload.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    payload.put_slice(&[0u8; 28]);
    let payload_vec = payload.freeze().to_vec();

    let mut mac = HmacSha256::new_from_slice(&state.hmac_key)
        .map_err(|e| MapError::InterServer(format!("HMAC key invalid: {}", e)))?;
    mac.update(&payload_vec);
    let mac_bytes = mac.finalize().into_bytes();

    let total_len: u16 = u16::try_from(4usize.saturating_add(payload_vec.len()).saturating_add(mac_bytes.len()))
        .map_err(|e| MapError::InterServer(e.to_string()))?;

    let mut wire = BytesMut::new();
    wire.put_slice(&INTER_AUTH_PACKET_ID.to_le_bytes());
    wire.put_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload_vec);
    wire.extend_from_slice(&mac_bytes);

    tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), write_half.write_all(&wire.freeze()))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout sending auth: {}", e)))?
        .map_err(MapError::Io)?;

    // Read ack.
    let mut ack_buf = [0u8; 2];
    tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), read_half.read_exact(&mut ack_buf))
        .await
        .map_err(|e| MapError::InterServer(format!("Timeout reading ack: {}", e)))?
        .map_err(MapError::Io)?;

    if ack_buf != *INTER_AUTH_ACK {
        return Err(MapError::InterServer("Invalid inter-server ack".into()));
    }

    info!("Map server authenticated at Char inter-server");

    // Send GetMapName (0x2afa): variable, [2B ID][2B TotalLen][Body].
    let mut var_body = BytesMut::new();
    var_body.put_u16_le(1); // count of map names
    let mut map_name_padded = [0u8; 15];
    let name_bytes = state.map_name.as_bytes();
    let n = name_bytes.len().min(15);
    map_name_padded
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("padding slice".into()))?
        .copy_from_slice(
            name_bytes
                .get(..n)
                .ok_or_else(|| MapError::Packet("name slice".into()))?,
        );

    let var_total_len =
        u16::try_from(4usize.saturating_add(var_body.len())).map_err(|e| MapError::InterServer(e.to_string()))?;
    let mut var_wire = BytesMut::new();
    var_wire.put_slice(&0x2afau16.to_le_bytes());
    var_wire.put_slice(&var_total_len.to_le_bytes());
    var_wire.extend_from_slice(&var_body.freeze());

    tokio::time::timeout(
        Duration::from_secs(TIMEOUT_SECS),
        write_half.write_all(&var_wire.freeze()),
    )
    .await
    .map_err(|e| MapError::InterServer(format!("Timeout sending GetMapName: {}", e)))?
    .map_err(MapError::Io)?;

    info!("Map name '{}' registered at Char server", state.map_name);

    // Wait for shutdown.
    while !shutdown.is_cancelled() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    Ok(())
}

/// Map actor tick loop: periodic tick over all maps and actors.
async fn map_actor_tick_loop(state: Arc<MapState>, shutdown: CancellationToken) {
    let mut interval = tokio::time::interval(Duration::from_millis(TICK_INTERVAL_MS));
    loop {
        tokio::select! {
            _ = interval.tick() => {
                let map_ids = state.world.map_ids().await;
                for map_id in map_ids {
                    if let Some(map) = state.world.get_map(map_id).await {
                        let _actors = map
                            .get_actors_in_area(
                                GridCoord::new(0, 0),
                                GridCoord::new(100, 100),
                            )
                            .await;
                        // Tick logic could go here.
                    }
                }
            }
            _ = shutdown.cancelled() => {
                info!("Map actor tick loop shutting down");
                break;
            }
        }
    }
}

// Unit tests for the map server logic (no DB required).
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn map_error_display() {
        let err = MapError::Packet("test".into());
        assert_eq!(err.to_string(), "Packet error: test");
    }

    #[test]
    fn shutdown_coordinator_default_not_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(!coordinator.is_shutting_down());
    }

    #[test]
    fn shutdown_coordinator_trigger_sets_shutting_down() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(coordinator.is_shutting_down());
    }

    #[test]
    fn shutdown_coordinator_trigger_twice_returns_error() {
        let coordinator = ShutdownCoordinator::new();
        assert!(coordinator.trigger().is_ok());
        assert!(matches!(coordinator.trigger(), Err(MapError::Shutdown)));
    }
}
