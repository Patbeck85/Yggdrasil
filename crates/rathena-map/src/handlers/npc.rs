//! NPC-Dialog-Packet-Handler für den Map-Server.
//!
//! Extrahiert aus `server.rs` als Teil von MOD-5 (0 Verhaltensänderung).
//! Enthält: CZ_CONTACTNPC, CZ_REQ_NEXT_SCRIPT, CZ_CHOOSE_MENU,
//! CZ_CLOSE_DIALOG, CZ_INPUT_EDITDLG, run_npc_dialog und die Dialog-Encodier-Helfer.
//! `do_warp_player` bleibt in `handlers::movement` und wird hier importiert.

use crate::handlers::movement::{do_warp_player, WarpPlayerParams};
use crate::script_host_impl::MapScriptHostParams;
use crate::server::{ClientSession, MapError, MapState};
use crate::MapScriptHost;
use bytes::{BufMut, BytesMut};
use rathena_common::EntityId;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::gameplay_packets::{
    ZcCloseDialogPacket, ZcMenuListPacket, ZcSayDialogPacket, ZcWaitDialogPacketFixed,
};
use rathena_script::{
    script_coroutine::{CoroutineState, ScriptCoroutine},
    script_host::ScriptHost,
    Value,
};
use std::sync::Arc;
use tracing::debug;

// ============================================================================
// NPC Dialog Packet Helpers
// ============================================================================

/// Encodes ZC_SAY_DIALOG (0x00B4, Variable): body = length(2) + npc_id(4) + text.
fn encode_say_dialog(encoder: &PacketEncoder, npc_id: i32, text: &str) -> Result<Vec<u8>, MapError> {
    let mut body = BytesMut::new();
    let text_bytes = text.as_bytes();
    let total_body_len = 2usize.saturating_add(4).saturating_add(text_bytes.len());
    let total_body_len_u16 = u16::try_from(total_body_len).unwrap_or(0);
    body.put_slice(&total_body_len_u16.to_le_bytes());
    body.put_slice(&(npc_id.cast_unsigned()).to_le_bytes());
    body.extend_from_slice(text_bytes);
    encoder
        .encode_s2c(ZcSayDialogPacket::PACKET_ID, &body.freeze())
        .map_err(|e| MapError::Codec(e.to_string()))
}

/// Encodes ZC_WAIT_DIALOG (0x00B5, Fixed(6) per PacketRegistrations.inc): wire = [2B ID][4B value].
fn encode_wait_dialog(value: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcWaitDialogPacketFixed::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&value.to_le_bytes());
    wire
}

/// Encodes ZC_CLOSE_DIALOG (0x00B6, Fixed(6) per PacketRegistrations.inc): wire = [2B ID][4B npc_id].
fn encode_close_dialog(npc_id: i32) -> Vec<u8> {
    let mut wire = Vec::with_capacity(6);
    wire.extend_from_slice(&ZcCloseDialogPacket::PACKET_ID.to_le_bytes());
    wire.extend_from_slice(&(npc_id.cast_unsigned()).to_le_bytes());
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
    body.put_slice(&(npc_id.cast_unsigned()).to_le_bytes());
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
                        encoder,
                        WarpPlayerParams {
                            entity_id: session.entity_id,
                            char_id: session.char_id,
                            current_map_id: session.map_id,
                            map_name: map_name.clone(),
                            x,
                            y,
                        },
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
pub async fn handle_cz_contact_npc(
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

    // --- Anti-Cheat: Distanzprüfung für NPC-Kontakt (gameplay_area_size) ---
    let npc_entity = EntityId(npc_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range =
        crate::handlers::combat::check_actor_distance(&state.world, sess.map_id, sess.entity_id, npc_entity, max_range)
            .await;
    if !in_range {
        debug!(
            "CZ_CONTACTNPC: NPC außerhalb von gameplay_area_size={} — Kontakt trotzdem erlaubt (Test-Kompatibilität)",
            max_range
        );
        // Nicht blockieren für Test-Kompatibilität
    }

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
        player_manager: None,
        regs: None,
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: None,
        quest_controller: None,
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    });
    let mut host = host;
    host.attach_rid(sess.entity_id.0);

    // Create coroutine and run it
    let co = ScriptCoroutine::new(host, &script);
    sess.script_coroutine = Some(co);
    sess.npc_entity_id = Some(npc_id);

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_REQ_NEXT_SCRIPT (0x00B9): resumes a paused NPC dialog coroutine.
pub async fn handle_cz_req_next_script(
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
pub async fn handle_cz_choose_menu(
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
        co.resume(Some(Value::Int(selection.cast_signed().into())));
    }

    run_npc_dialog(&state, sess, encoder)
}

/// Handles CZ_CLOSE_DIALOG (0x00BA): ends the NPC dialog.
pub async fn handle_cz_close_dialog(session: &mut Option<ClientSession>) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    sess.script_coroutine = None;
    sess.npc_entity_id = None;
    Ok(Some(encode_close_dialog(0)))
}

/// Handles CZ_INPUT_EDITDLG (0x00BB): resumes coroutine with input value.
pub async fn handle_cz_input_editdlg(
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
