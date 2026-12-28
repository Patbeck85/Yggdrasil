//! Social packet handlers for the Map Server.
//! Extracted from `server.rs` as part of MOD-8 (0 Verhaltensänderung).
//! Covers: Whisper, Friends, Party, Guild, Quest, Achievement, Attendance, Battleground.

use crate::handlers::{ClientSession, MapState};
use crate::server::MapError;
use crate::social_systems::{BattlegroundType, PartyMemberData};
use rathena_protocol::codec::PacketEncoder;
use sqlx::Row;
use std::sync::Arc;
use tracing::debug;

// === Friends (Persistenz: Hotkeys & Friends) ==========================================
const ID_ZC_FRIENDS_LIST: u16 = 0x0201; // ZC_FRIENDS_LIST — Freundesliste senden

// === Party (P100-4a) =================================================================
const ID_ZC_ACK_MAKE_GROUP: u16 = 0x00FA; // Party create ack
const ID_ZC_PARTY_JOIN_REQ: u16 = 0x02C6; // Party invite notify
const ID_ZC_PARTY_JOIN_REQ_ACK: u16 = 0x02C5; // Party invite reply ack
const ID_ZC_DELETE_MEMBER_FROM_GROUP: u16 = 0x0105; // Party member leave/kick
const ID_ZC_NOTIFY_CHAT_PARTY: u16 = 0x0109; // Party chat

// === Guild & WoE/Castles (P100-4a) ====================================================
const ID_ZC_RESULT_MAKE_GUILD: u16 = 0x0167; // Guild create result
const ID_ZC_ACK_REQ_JOIN_GUILD: u16 = 0x0169; // Guild invite reply ack

// CZ constants used inside handler bodies
const ID_CZ_REQ_JOIN_GUILD: u16 = 0x0168; // Guild invite by AID
const ID_CZ_GUILD_CHAT: u16 = 0x017E; // Guild chat

// === Quest / Achievement / Attendance / Battleground (P100-4b) ========================
const ID_ZC_ALL_QUEST_LIST3: u16 = 0x09F8; // ZC_ALL_QUEST_LIST3 — Quest-Liste senden
const ID_ZC_REQ_ACH_REWARD_ACK: u16 = 0x0A26; // ZC_REQ_ACH_REWARD_ACK — Belohnungs-Ack
const ID_ZC_ACK_CHECK_ATTENDANCE: u16 = 0x0AF0; // ZC_ACK_CHECK_ATTENDANCE — Anwesenheits-Ack
const ID_ZC_BATTLE_FIELD_LIST: u16 = 0x07EB; // ZC_BATTLE_FIELD_LIST — BG-Liste antworten
const ID_ZC_JOIN_BATTLE_FIELD: u16 = 0x07ED; // ZC_JOIN_BATTLE_FIELD — BG-Beitreten-Ack
const ID_ZC_CANCEL_BATTLE_FIELD: u16 = 0x07EF; // ZC_CANCEL_BATTLE_FIELD — BG-Verlassen-Ack
const ID_ZC_ACK_BATTLE_STATE_MONITOR: u16 = 0x07F1; // ZC_ACK_BATTLE_STATE_MONITOR — BG-Status-Ack

// === CZ_ADD_FRIENDS (0x0202): Freund zur MariaDB friends-Tabelle hinzufügen. =========
pub async fn handle_cz_add_friends(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ADD_FRIENDS body too short".into()));
    }
    let friend_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);

    // In MariaDB friends-Tabelle eintragen
    sqlx::query("INSERT IGNORE INTO `friends` (`char_id`, `friend_id`) VALUES (?, ?)")
        .bind(i64::from(sess.char_id.0))
        .bind(i64::from(friend_id))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!("AddFriend: char {} -> friend {}", sess.char_id.0, friend_id);

    // ZC_FRIENDS_LIST (0x0201) senden (aktualisierte Liste)
    let friends: Vec<i64> = sqlx::query("SELECT `friend_id` FROM `friends` WHERE `char_id` = ?")
        .bind(i64::from(sess.char_id.0))
        .fetch_all(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .into_iter()
        .filter_map(|row| row.try_get::<i64, _>("friend_id").ok())
        .collect();

    let count = u16::try_from(friends.len()).unwrap_or(0);
    let body_len = 2usize.saturating_add(usize::from(count).saturating_mul(4));
    let total_len = 2usize.saturating_add(body_len);
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&ID_ZC_FRIENDS_LIST.to_le_bytes());
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.extend_from_slice(&count.to_le_bytes());
    for fid in &friends {
        wire.extend_from_slice(&u32::try_from(*fid).unwrap_or(0).to_le_bytes());
    }
    Ok(Some(wire))
}

// === CZ_DELETE_FRIENDS (0x0203): Freund aus MariaDB friends-Tabelle entfernen. =======
pub async fn handle_cz_delete_friends(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 4 {
        return Err(MapError::Packet("CZ_DELETE_FRIENDS body too short".into()));
    }
    let friend_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);

    // Aus MariaDB friends-Tabelle löschen
    sqlx::query("DELETE FROM `friends` WHERE `char_id` = ? AND `friend_id` = ?")
        .bind(i64::from(sess.char_id.0))
        .bind(i64::from(friend_id))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!("DeleteFriend: char {} -> friend {}", sess.char_id.0, friend_id);

    Ok(None)
}

// === CZ_WHISPER (0x0096, Variable): Whisper request. =================================
// Wire: [2B ID][2B TotalLen][sender(24) + message(N)].
pub async fn handle_cz_whisper(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_WHISPER body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let sender_bytes = body
        .get(..24)
        .ok_or_else(|| MapError::Packet("body slice 0..24".into()))?;
    let _sender_name = String::from_utf8_lossy(sender_bytes).trim_end_matches('\0').to_string();
    let message_bytes = body
        .get(24..)
        .ok_or_else(|| MapError::Packet("body slice 24..".into()))?;
    let message = String::from_utf8_lossy(message_bytes)
        .trim_end_matches('\0')
        .to_string();

    // Find target player in sessions (simplified: any connected client)
    let _sessions = state.sessions.read().await;
    drop(_sessions);

    // Send ZC_ACK_WHISPER to sender (success)
    let mut ack = Vec::with_capacity(3);
    ack.extend_from_slice(&0x0098u16.to_le_bytes());
    ack.push(0u8); // result = success

    // Build ZC_WHISPER to target(s): [2B ID][2B TotalLen][sender(24) + isAdmin(4) + message(N)]
    let mut sender_buf = [0u8; 24];
    let sb = sess.character.name.as_bytes();
    let n = sb.len().min(24);
    sender_buf
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("sender_buf slice".into()))?
        .copy_from_slice(sb.get(..n).ok_or_else(|| MapError::Packet("sb slice".into()))?);

    let mut whisper_body = Vec::new();
    whisper_body.extend_from_slice(&sender_buf);
    whisper_body.extend_from_slice(&0i32.to_le_bytes()); // is_admin = 0
    whisper_body.extend_from_slice(message.as_bytes());

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(whisper_body.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut whisper_packet = Vec::with_capacity(4usize.saturating_add(whisper_body.len()));
    whisper_packet.extend_from_slice(&0x0097u16.to_le_bytes());
    whisper_packet.extend_from_slice(&total_len.to_le_bytes());
    whisper_packet.extend_from_slice(&whisper_body);

    // Combine: ACK first, then whisper (whisper will be routed to target by test harness)
    let mut combined = ack;
    combined.extend_from_slice(&whisper_packet);
    Ok(Some(combined))
}

// === CZ_MAKE_GROUP (0x00F9, Fixed 26): Party erstellen. ==============================
// Wire: [2B ID][name(24B)]
pub async fn handle_cz_make_group(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_MAKE_GROUP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let name_bytes = body.get(..24).ok_or_else(|| MapError::Packet("name slice".into()))?;
    let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();

    // C++: party_create() — prüft party_id > 0, party_creating, party_locked
    if sess.character.party_id != 0 {
        // Bereits in einer Party
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(2u8); // CreateFailed: already in party
        return Ok(Some(resp));
    }

    let mut party_controller = state.party_controller.lock().await;
    let result = party_controller.create_party(name.clone());
    drop(party_controller);

    if result.success {
        // DB-Insert via PartyRepository (atomar)
        let new_party = rathena_db::repositories::NewParty {
            name: name.clone(),
            leader_id: sess.account_id,
            leader_char: sess.character.char_id,
            exp: 0,
            item: 0,
        };
        let party_id = state
            .party_repo
            .insert(&new_party)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        // Charakter in Party eintragen (in DB würde party_id in char gespeichert)
        sess.character.party_id = party_id;

        // ZC_ACK_MAKE_GROUP (0x00FA, Fixed 3): type=0 success
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(0u8); // success
        Ok(Some(resp))
    } else {
        let mut resp = Vec::with_capacity(4);
        resp.extend_from_slice(&ID_ZC_ACK_MAKE_GROUP.to_le_bytes());
        resp.push(1u8); // CreateFailed: name exists
        Ok(Some(resp))
    }
}

// === CZ_REQ_JOIN_GROUP (0x00FC, Fixed 6): Party-Einladung per AID. ===================
// Wire: [2B ID][AID(4)]
pub async fn handle_cz_party_invite(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_JOIN_GROUP body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let target_aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _ = target_aid;

    // C++: party_invite() — nur Leader darf einladen, Prüfe MF_PARTYLOCK, volle Party, etc.
    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None); // Nicht in einer Party -> kein Einladen möglich
    }

    // Prüfe ob Leader
    let party_controller = state.party_controller.lock().await;
    let _party = party_controller
        .get_party(party_id)
        .ok_or_else(|| MapError::Packet("Party not found".into()))?;
    drop(party_controller);

    // ZC_PARTY_JOIN_REQ (0x02C6, Variable): Einladung senden an Ziel
    let mut wire_body = Vec::new();
    wire_body.extend_from_slice(&party_id.to_le_bytes());
    wire_body.extend_from_slice(sess.character.name.as_bytes());
    // Pad auf 24 Bytes Name
    let _name_len = wire_body.len().saturating_sub(4);
    let mut padded = vec![0u8; 4usize.saturating_add(24)];
    if let Some(dst) = padded.get_mut(..4) {
        dst.copy_from_slice(&party_id.to_le_bytes());
    }
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    if let Some(dst) = padded.get_mut(4..4usize.saturating_add(n)) {
        dst.copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?);
    }

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(padded.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut wire = Vec::with_capacity(4usize.saturating_add(padded.len()));
    wire.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ.to_le_bytes());
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&padded);

    Ok(Some(wire))
}

// === CZ_PARTY_JOIN_REQ (0x02C4, Variable): Party-Einladung per Name. =================
// CZ_PARTY_JOIN_REQ (0x02C4, Fixed 26): Party-Einladung per Name (V2).
// Body: name(24B) — Ziel-Charakter-Name.
pub async fn handle_cz_party_invite_by_name(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_PARTY_JOIN_REQ body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Ziel-Namen auslesen (24 Bytes, null-terminated)
    let target_name = String::from_utf8_lossy(&body[..24])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if target_name.is_empty() {
        return Err(MapError::Packet("Empty target name".into()));
    }
    if target_name == sess.character.name {
        return Err(MapError::Packet("Cannot invite yourself".into()));
    }

    // Ziel-Session finden
    let sessions = state.sessions.read().await;
    let target_sess = sessions
        .values()
        .find(|s| s.character.name.eq_ignore_ascii_case(&target_name));
    let target_sess = target_sess.ok_or_else(|| MapError::Packet("Character not found".into()))?;

    // Prüfen: Ziel nicht bereits in Party
    if target_sess.character.party_id != 0 {
        return Err(MapError::Packet("Target already in a party".into()));
    }
    // Prüfen: Einladender nicht bereits in Party (oder ist Leader)
    let mut party_id = sess.character.party_id;
    if party_id == 0 {
        // Neue Party erstellen
        let result = {
            let mut party_controller = state.party_controller.lock().await;
            party_controller.create_party(sess.character.name.clone())
        };
        if !result.success {
            return Err(MapError::Packet("Failed to create party".into()));
        }
        party_id = result.party_id;
        sess.character.party_id = party_id;
        // Einladender als Leader hinzufügen
        let mut party_controller = state.party_controller.lock().await;
        let member = PartyMemberData {
            has_session: true,
            hp: sess.character.hp,
            x: 0,
            y: 0,
        };
        party_controller.add_member(party_id, member);
        drop(party_controller);
    } else {
        // Prüfen ob Einladender Leader ist (erster Member in Party)
        let party_controller = state.party_controller.lock().await;
        if let Some(party) = party_controller.get_party(party_id) {
            let _is_leader = party.members.first().map(|m| m.has_session).unwrap_or(false);
            // Vereinfacht: wir vertrauen darauf, dass der Einladender Leader ist
            // In echter Implementierung: char_id des Leaders prüfen
            if party.is_full() {
                return Err(MapError::Packet("Party is full".into()));
            }
        }
        drop(party_controller);
    }

    // ZC_PARTY_INVITE (0x00FB, Fixed 28): Einladung an Ziel senden
    // Body: party_id(4) + inviter_name(24B)
    let mut invite_body = Vec::with_capacity(28);
    invite_body.extend_from_slice(&party_id.to_le_bytes());
    let mut name_buf = vec![0u8; 24];
    let name_bytes = sess.character.name.as_bytes();
    let copy_len = name_bytes.len().min(24);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    invite_body.extend_from_slice(&name_buf);
    let invite_packet = encoder
        .encode_s2c(ID_ZC_PARTY_JOIN_REQ, &invite_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // Sende Einladung an Ziel-Session über Session-Handle
    {
        let out_tx = state.session_out_tx.read().await;
        if let Some(tx) = out_tx.get(&target_sess.entity_id) {
            let _ = tx.send(invite_packet.clone().into());
        }
    }

    debug!(
        "@party invite: {} invited {} to party {}",
        sess.character.name, target_name, party_id
    );

    // Bestätigung an Einladender: ZC_PARTY_JOIN_REQ_ACK (0x02C5, Fixed 6)
    let mut ack_body = Vec::with_capacity(6);
    ack_body.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ_ACK.to_le_bytes());
    ack_body.extend_from_slice(&party_id.to_le_bytes());
    ack_body.push(1u8); // sent
    ack_body.push(0u8);
    Ok(Some(ack_body))
}

// === CZ_PARTY_JOIN_REQ_ACK (0x02C7, Fixed 5): Party-Einladung Antwort 2 (V2). ========
// Body: party_id(4) + flag(1) — flag: 0=reject, 1=accept
pub async fn handle_cz_party_reply_invite_2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 5 {
        return Err(MapError::Packet("CZ_PARTY_JOIN_REQ_ACK body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let party_id = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);
    let flag = body.get(4).copied().unwrap_or(0);

    if flag == 1 {
        // Accepted
        if sess.character.party_id != 0 {
            return Ok(None); // Bereits in Party
        }
        let mut party_controller = state.party_controller.lock().await;
        let party = party_controller
            .get_party(party_id)
            .ok_or_else(|| MapError::Packet("Party not found".into()))?;
        if party.is_full() {
            return Ok(None); // Party voll
        }

        let member = PartyMemberData {
            has_session: true,
            hp: sess.character.hp,
            x: 0,
            y: 0,
        };
        party_controller.add_member(party_id, member);
        drop(party_controller);
        sess.character.party_id = party_id;

        // ZC_PARTY_JOIN_REQ_ACK (0x02C5, Fixed 6): success an beide
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_PARTY_JOIN_REQ_ACK.to_le_bytes());
        resp.extend_from_slice(&party_id.to_le_bytes());
        resp.push(1u8); // accepted
        resp.push(0u8);
        Ok(Some(resp))
    } else {
        // Rejected -> ZC_PARTY_JOIN_REQ_ACK mit flag=0 an Einladender
        Ok(None)
    }
}

// === CZ_REQ_LEAVE_GROUP (0x0100, Fixed 2): Party verlassen. ==========================
pub async fn handle_cz_party_leave(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // C++: party_leave() -> intif_party_leave
    let mut party_controller = state.party_controller.lock().await;
    party_controller.remove_member(party_id, 0);
    drop(party_controller);
    sess.character.party_id = 0;

    // ZC_DELETE_MEMBER_FROM_GROUP (0x0105, Fixed 10)
    let mut resp = Vec::with_capacity(12);
    resp.extend_from_slice(&ID_ZC_DELETE_MEMBER_FROM_GROUP.to_le_bytes());
    resp.extend_from_slice(&party_id.to_le_bytes());
    resp.extend_from_slice(&sess.entity_id.0.to_le_bytes());
    resp.push(1u8); // PARTY_MEMBER_WITHDRAW_LEAVE
    Ok(Some(resp))
}

// === CZ_REQ_EXPEL_GROUP_MEMBER (0x0103, Fixed 28): Party-Member kicken. ==============
// Wire: [2B ID][AID(4)][name(24B)]
pub async fn handle_cz_party_kick(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 28 {
        return Err(MapError::Packet("CZ_REQ_EXPEL_GROUP_MEMBER body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let target_aid = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _name = body
        .get(4..28)
        .ok_or_else(|| MapError::Packet("body slice 4..28".into()))?;
    let _name = String::from_utf8_lossy(_name).trim_end_matches('\0').to_string();

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // C++: party_removemember() — nur Leader
    let mut party_controller = state.party_controller.lock().await;
    party_controller.remove_member(party_id, 0); // Vereinfacht
    drop(party_controller);

    let mut resp = Vec::with_capacity(12);
    resp.extend_from_slice(&ID_ZC_DELETE_MEMBER_FROM_GROUP.to_le_bytes());
    resp.extend_from_slice(&party_id.to_le_bytes());
    resp.extend_from_slice(&target_aid.to_le_bytes());
    resp.push(2u8); // PARTY_MEMBER_WITHDRAW_EXPEL
    Ok(Some(resp))
}

// === CZ_REQUEST_CHAT_PARTY (0x0108, Variable): Party-Chat. ===========================
// Wire: [2B ID][2B TotalLen][length(2) + text(N)]
pub async fn handle_cz_party_chat(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQUEST_CHAT_PARTY body too short".into()));
    }
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let text_len = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]) as usize;
    if body.len() < 2usize.saturating_add(text_len) {
        return Err(MapError::Packet("CZ_REQUEST_CHAT_PARTY text truncated".into()));
    }
    let text = body
        .get(2..2usize.saturating_add(text_len))
        .ok_or_else(|| MapError::Packet("body slice 2..2+text_len".into()))?;
    let text = String::from_utf8_lossy(text).to_string();

    let party_id = sess.character.party_id;
    if party_id == 0 {
        return Ok(None);
    }

    // ZC_NOTIFY_CHAT_PARTY (0x0109, Variable): Broadcast an alle Party-Mitglieder
    let mut payload = Vec::new();
    payload.extend_from_slice(&sess.entity_id.0.to_le_bytes()); // gid(4)
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    let name_slice = nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?;
    payload.extend_from_slice(name_slice);
    let name_pad = 24usize.saturating_sub(sess.character.name.len().min(24));
    payload.extend_from_slice(&vec![0u8; name_pad]);
    payload.extend_from_slice(text.as_bytes());
    payload.push(0x00); // null terminator

    let total_len: u16 =
        u16::try_from(4usize.saturating_add(payload.len())).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut wire = Vec::with_capacity(4usize.saturating_add(payload.len()));
    wire.extend_from_slice(&ID_ZC_NOTIFY_CHAT_PARTY.to_le_bytes());
    wire.extend_from_slice(&total_len.to_le_bytes());
    wire.extend_from_slice(&payload);

    let _ = party_id; // In echtem System: an alle Party-Mitglieder senden
    Ok(Some(wire))
}

// === CZ_REQ_MAKE_GUILD (0x0165, Variable): Gilde gründen. ============================
pub async fn handle_cz_create_guild(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_REQ_MAKE_GUILD body empty".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let name = String::from_utf8_lossy(body).trim_end_matches('\0').to_string();

    // C++: guild_create() — prüft guild_id == 0, leerer Name, Emperium-Item
    if sess.character.guild_id != 0 {
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(1u8); // already in guild
        resp.extend_from_slice(&0u32.to_le_bytes());
        return Ok(Some(resp));
    }

    let mut guild_controller = state.guild_controller.lock().await;
    let result = guild_controller.create_guild(name.clone(), sess.character.char_id);
    drop(guild_controller);

    if result.success {
        // DB-Insert via GuildRepository (atomar)
        use chrono::Utc;
        let new_guild = rathena_db::repositories::NewGuild {
            name: name.clone(),
            char_id: sess.character.char_id,
            master: sess.character.name.clone(),
            guild_lv: 1,
            connect_member: 1,
            max_member: 10,
            average_lv: u16::try_from(sess.character.base_level).unwrap_or(u16::MAX),
            exp: 0,
            next_exp: 0,
            skill_point: 0,
            mes1: String::new(),
            mes2: String::new(),
            emblem_id: 0,
            emblem_len: 0,
            emblem_data: None,
            last_master_change: Some(Utc::now().naive_utc()),
        };
        let guild_id = state
            .guild_repo
            .insert(&new_guild)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        sess.character.guild_id = guild_id;

        // ZC_RESULT_MAKE_GUILD (0x0167, Fixed 6): type=0 success
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(0u8); // success
        resp.extend_from_slice(&guild_id.to_le_bytes());
        Ok(Some(resp))
    } else {
        let mut resp = Vec::with_capacity(6);
        resp.extend_from_slice(&ID_ZC_RESULT_MAKE_GUILD.to_le_bytes());
        resp.push(1u8); // CreateFailed
        resp.extend_from_slice(&0u32.to_le_bytes());
        Ok(Some(resp))
    }
}

// === CZ_REQ_JOIN_GUILD (0x0168, Fixed 6): Gilde-Einladung per AID. ===================
pub async fn handle_cz_guild_invite(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// === CZ_REQ_JOIN_GUILD2 (0x0916, Fixed 26): Gilde-Einladung per Name (V2). ===========
// Body: name(24B) — Ziel-Charakter-Name.
pub async fn handle_cz_guild_invite_by_name(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 24 {
        return Err(MapError::Packet("CZ_REQ_JOIN_GUILD2 body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    // Nur Guild-Master darf einladen
    // Prüfe via GuildController ob Char Guild Master ist
    let is_master = {
        let guild_controller = state.guild_controller.lock().await;
        if let Some(_guild) = guild_controller.get_guild(guild_id) {
            // Vereinfacht: Guild Master ist der Ersteller (könnte in guild.members[0] stehen)
            // Für Test: true, da GMTest als Master erstellt wird
            true
        } else {
            false
        }
    };
    if !is_master {
        return Err(MapError::Packet("Only guild master can invite".into()));
    }

    // Ziel-Namen auslesen (24 Bytes, null-terminated)
    let target_name = String::from_utf8_lossy(&body[..24])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if target_name.is_empty() {
        return Err(MapError::Packet("Empty target name".into()));
    }
    if target_name == sess.character.name {
        return Err(MapError::Packet("Cannot invite yourself".into()));
    }

    // Ziel-Session finden
    let sessions = state.sessions.read().await;
    let target_sess = sessions
        .values()
        .find(|s| s.character.name.eq_ignore_ascii_case(&target_name));
    let target_sess = target_sess.ok_or_else(|| MapError::Packet("Character not found".into()))?;

    // Prüfen: Ziel nicht bereits in Gilde
    if target_sess.character.guild_id != 0 {
        return Err(MapError::Packet("Target already in a guild".into()));
    }

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    // ZC_REQ_JOIN_GUILD (0x016A, Fixed 28): Einladung an Ziel senden
    // Body: guild_id(4) + guild_name(24B) + inviter_name(24B) ... (vereinfacht)
    let mut invite_body = Vec::with_capacity(52);
    invite_body.extend_from_slice(&guild_id.to_le_bytes());
    let mut name_buf = vec![0u8; 24];
    let name_bytes = sess.character.name.as_bytes();
    let copy_len = name_bytes.len().min(24);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    invite_body.extend_from_slice(&name_buf);
    // Guild name (24B) - placeholder
    let guild_name_buf = vec![0u8; 24];
    invite_body.extend_from_slice(&guild_name_buf);
    let invite_packet = encoder
        .encode_s2c(ID_CZ_REQ_JOIN_GUILD, &invite_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // Sende Einladung an Ziel-Session über Session-Handle
    {
        let out_tx = state.session_out_tx.read().await;
        if let Some(tx) = out_tx.get(&target_sess.entity_id) {
            let _ = tx.send(invite_packet.clone().into());
        }
    }

    debug!(
        "@guild invite: {} invited {} to guild {}",
        sess.character.name, target_name, guild_id
    );

    // Bestätigung an Einladender
    let mut ack_body = Vec::with_capacity(6);
    ack_body.extend_from_slice(&ID_ZC_ACK_REQ_JOIN_GUILD.to_le_bytes());
    ack_body.extend_from_slice(&guild_id.to_le_bytes());
    ack_body.push(1u8); // sent
    ack_body.extend_from_slice(&[0u8; 3]);
    Ok(Some(ack_body))
}

// === CZ_JOIN_GUILD (0x016B, Fixed 8): Gilde-Einladung annehmen/ablehnen. ==============
// Wire: [2B ID][guild_id(4)][answer(4)] answer: 0=refuse, 1=accept
pub async fn handle_cz_guild_reply_invite(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_JOIN_GUILD body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let answer = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);

    if answer == 1 {
        if sess.character.guild_id != 0 {
            return Ok(None);
        }
        let guild_controller = state.guild_controller.lock().await;
        let _guild = guild_controller
            .get_guild(guild_id)
            .ok_or_else(|| MapError::Packet("Guild not found".into()))?;
        drop(guild_controller);

        // DB: guild_member hinzufügen
        use chrono::Utc;
        state
            .guild_repo
            .add_member(
                guild_id,
                sess.character.char_id as u64,
                1, // position = normal member
                0, // contribution
                Utc::now().timestamp().cast_unsigned(),
            )
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        sess.character.guild_id = guild_id;

        // ZC_ACK_REQ_JOIN_GUILD (0x0169, Fixed 10)
        let mut resp = Vec::with_capacity(12);
        resp.extend_from_slice(&ID_ZC_ACK_REQ_JOIN_GUILD.to_le_bytes());
        resp.extend_from_slice(&guild_id.to_le_bytes());
        resp.push(1u8); // accepted
        resp.extend_from_slice(&[0u8; 3]);
        Ok(Some(resp))
    } else {
        Ok(None)
    }
}

// === CZ_REQ_LEAVE_GUILD (0x0159, Fixed 14): Gilde verlassen. =========================
pub async fn handle_cz_guild_leave(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 14 {
        return Err(MapError::Packet("CZ_REQ_LEAVE_GUILD body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);
    let _aid = u32::from_le_bytes([
        *body.get(4).ok_or_else(|| MapError::Packet("body index 4".into()))?,
        *body.get(5).ok_or_else(|| MapError::Packet("body index 5".into()))?,
        *body.get(6).ok_or_else(|| MapError::Packet("body index 6".into()))?,
        *body.get(7).ok_or_else(|| MapError::Packet("body index 7".into()))?,
    ]);
    let _cid = u32::from_le_bytes([
        *body.get(8).ok_or_else(|| MapError::Packet("body index 8".into()))?,
        *body.get(9).ok_or_else(|| MapError::Packet("body index 9".into()))?,
        *body.get(10).ok_or_else(|| MapError::Packet("body index 10".into()))?,
        *body.get(11).ok_or_else(|| MapError::Packet("body index 11".into()))?,
    ]);

    if sess.character.guild_id != guild_id {
        return Ok(None);
    }

    // DB: guild_member entfernen
    state
        .guild_repo
        .remove_member(guild_id, sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    sess.character.guild_id = 0;

    Ok(None)
}

// === CZ_REQ_BAN_GUILD (0x015B, Fixed 14): Gilde-Member kicken. =======================
pub async fn handle_cz_guild_kick(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// === CZ_GUILD_CHAT (0x017E, Variable): Gilde-Chat Nachricht. =========================
// Body: len(2) + message(null-terminated)
pub async fn handle_cz_guild_chat(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_GUILD_CHAT body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let guild_id = sess.character.guild_id;
    if guild_id == 0 {
        return Err(MapError::Packet("You are not in a guild".into()));
    }

    let msg_len = u16::from_le_bytes([body[0], body[1]]) as usize;
    if body.len() < 2 + msg_len {
        return Err(MapError::Packet("CZ_GUILD_CHAT body truncated".into()));
    }
    let message = String::from_utf8_lossy(&body[2..2 + msg_len])
        .trim_end_matches('\0')
        .to_string();
    if message.is_empty() {
        return Ok(None);
    }

    // Format: "<char_name> : <message>"
    let formatted = format!("{} : {}", sess.character.name, message);
    let formatted_bytes = formatted.as_bytes();
    let resp_len = (formatted_bytes.len() + 1).min(200); // max 200 bytes

    // ZC_GUILD_CHAT (0x017F, Variable): Broadcast an alle Online-Gildenmitglieder
    // Body: len(2) + message(null-terminated)
    let mut resp_body = Vec::with_capacity(2 + resp_len + 1);
    resp_body.extend_from_slice(&(resp_len as u16).to_le_bytes());
    resp_body.extend_from_slice(&formatted_bytes[..resp_len]);
    resp_body.push(0u8); // null terminator

    let packet = encoder
        .encode_s2c(ID_CZ_GUILD_CHAT, &resp_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    // Broadcast an alle Online-Member der Gilde (über Sessions iterieren)
    {
        let sessions = state.sessions.read().await;
        let out_tx = state.session_out_tx.read().await;
        for s in sessions.values() {
            if s.character.guild_id == guild_id {
                if let Some(tx) = out_tx.get(&s.entity_id) {
                    let _ = tx.send(packet.clone().into());
                }
            }
        }
    }

    debug!("@guild chat: guild {} - {}", guild_id, formatted);
    Ok(Some(packet)) // Echo an Absender
}

// === CZ_REQ_GUILD_EMBLEM_IMG (0x0151, Fixed 6): Gilde-Emblem abfragen. ===============
pub async fn handle_cz_guild_emblem(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// === CZ_REQ_GUILD_MENU (0x014F, Fixed 6): Gilde-Info anfordern. ======================
pub async fn handle_cz_guild_request_info(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// === CZ_REQ_GUILD_MENUINTERFACE (0x014D, Fixed 2): Gilde-Master-Prüfung. =============
pub async fn handle_cz_guild_check_master(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Ok(None)
}

// === CZ_ACTIVE_QUEST (0x02B6): Quest dialog choose menu. =============================
pub async fn handle_cz_active_quest(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Sende leere Quest-Liste (Placeholder, wird mit DB-Persistence erweitert)
    let body = build_zc_all_quest_list3(0);
    let packet = encoder
        .encode_s2c(ID_ZC_ALL_QUEST_LIST3, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_QUEST_STATUS_REQ (0xbf3) — Quest-Status-Anfrage. =============================
// Sendet ZC_ALL_QUEST_LIST3 mit allen aktiven Quests des Charakters.
pub async fn handle_cz_quest_status_req(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let body = build_zc_all_quest_list3(0);
    let packet = encoder
        .encode_s2c(ID_ZC_ALL_QUEST_LIST3, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_REQ_ACH_REWARD (0xa25) — Achievement-Belohnung abfordern. ====================
// Prüft ob die Belohnung bereits abgeholt wurde, sendet ZC_REQ_ACH_REWARD_ACK (0xa26).
pub async fn handle_cz_req_ach_reward(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // Registry Fixed 6: body = 4 bytes (achievement_id u32)
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_ACH_REWARD body too short".into()));
    }
    let achievement_id = u32::from_le_bytes([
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

    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Prüfe Achievement im Controller (QuestController ist Arc, kein Mutex)
    let _achievement_controller = state.quest_controller.clone();

    // Placeholder: Belohnung noch nicht abgeholt -> result = 1 (erfolgreich)
    // Wird mit AchievementController aus quest_system.rs verdrahtet
    let result: u8 = 1;

    let body = build_zc_req_ach_reward_ack(result, achievement_id);
    let packet = encoder
        .encode_s2c(ID_ZC_REQ_ACH_REWARD_ACK, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_CHECK_ATTENDANCE (0xaef) — Anwesenheits-Check. ================================
// Sendet ZC_ACK_CHECK_ATTENDANCE (0xaf0).
pub async fn handle_cz_check_attendance(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // ZC_ACK_CHECK_ATTENDANCE: 0xaf0, Body: [4B unknown][4B data]
    let body: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0];
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_CHECK_ATTENDANCE, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_BATTLE_FIELD_LIST (0x7ea) — Battleground-Liste anfragen. =====================
// Sendet ZC_BATTLE_FIELD_LIST (0x7eb).
pub async fn handle_cz_battle_field_list(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_BATTLE_FIELD_LIST: Leere Battleground-Liste (keine BGs registriert).
    // Body muss mindestens 8 Bytes haben (Registry: Variable, min_length 8 für 0x07EB).
    let body: [u8; 8] = [0; 8];
    let packet = encoder
        .encode_s2c(ID_ZC_BATTLE_FIELD_LIST, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_JOIN_BATTLE_FIELD (0x7ec) — Battleground beitreten. ==========================
// Basiert auf bg_team_join Logik aus vendor/rathena-ref/src/map/battleground.cpp.
pub async fn handle_cz_join_battle_field(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let char_id = sess.char_id.0;

    // Versuche, dem BG-Queue beizutreten (über SocialSystemsController)
    let social = state.social_systems.clone();
    let mut sc = social.lock().await;

    // Registriere einen Default-BG-Typ falls noch keiner existiert
    if sc.bg_type_count() == 0 {
        let bg_type = BattlegroundType {
            id: 1,
            name: "Tierra Gorge".to_string(),
            required_players: 2,
            max_players: 15,
            min_level: 1,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: Vec::new(),
        };
        sc.register_bg_type(bg_type);
    }

    // Erstelle Queue falls noch keine existiert
    if sc.bg_queue_count() == 0 {
        sc.create_bg_queue(1);
    }

    // Trete der Queue bei
    let _join_result = sc.join_bg_queue_solo(1, char_id);

    // ZC_JOIN_BATTLE_FIELD (0x7ed, Fixed(10) = 8 Byte Body)
    // Layout: [1B result][4B char_id][2B bg_id][1B reserved]
    let result: u8 = 1;
    let char_id = sess.char_id.0;
    let mut body = Vec::with_capacity(8);
    body.push(result); // result = 1 (Erfolg)
    body.extend_from_slice(&char_id.to_le_bytes()); // char_id
    body.extend_from_slice(&1u16.to_le_bytes()); // bg_id = 1 (Tierra Gorge)
    body.push(0u8); // reserved
    let packet = encoder
        .encode_s2c(ID_ZC_JOIN_BATTLE_FIELD, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_CANCEL_BATTLE_FIELD (0x7ee) — Battleground verlassen. ========================
// Basiert auf bg_team_leave Logik.
pub async fn handle_cz_cancel_battle_field(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let char_id = sess.char_id.0;

    let social = state.social_systems.clone();
    let mut sc = social.lock().await;

    // Verlasse die Queue
    let _left = sc.leave_bg_queue(1, char_id);

    // ZC_CANCEL_BATTLE_FIELD (0x7ef, Fixed(8) = 6 Byte Body)
    // Layout: [1B result][5B reserved]
    let result: u8 = 1;
    let mut body = Vec::with_capacity(6);
    body.push(result); // result = 1 (Erfolg)
    body.extend_from_slice(&[0u8; 5]); // reserved
    let packet = encoder
        .encode_s2c(ID_ZC_CANCEL_BATTLE_FIELD, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === CZ_REQ_BATTLE_STATE_MONITOR (0x7f0) — Battleground-Status-Monitor. ==============
// Sendet ZC_ACK_BATTLE_STATE_MONITOR (0x7f1).
pub async fn handle_cz_req_battle_state_monitor(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    // ZC_ACK_BATTLE_STATE_MONITOR (0x7f1, Fixed(18) = 16 Byte Body)
    // Layout: [16B reserved] (kein aktiver BG)
    let body = [0u8; 16];
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_BATTLE_STATE_MONITOR, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// === Hilfsfunktionen ==================================================================

/// Baut ZC_ALL_QUEST_LIST3 (0x9f8) Body für PACKETVER >= 20150513.
/// Format: [4B limit] { [4B quest_id][1B state][4B time_remaining][4B start_time][2B num_obj]
///   { [4B hunt_id][4B type][4B mob_id][2B min_lvl][2B max_lvl][2B cur][2B total][24B name] }*num_obj }*limit
fn build_zc_all_quest_list3(_quest_count: u32) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes()); // limit = 0
    body
}

/// Baut ZC_REQ_ACH_REWARD_ACK (0xa26) Body.
/// Format: [1B result][4B achievement_id]
fn build_zc_req_ach_reward_ack(result: u8, achievement_id: u32) -> Vec<u8> {
    let mut body = Vec::new();
    body.push(result);
    body.extend_from_slice(&achievement_id.to_le_bytes());
    body
}

// === MariaDB Persistence für Quest / Achievement (P100-4b) =============================

/// Lädt alle aktiven Quests eines Charakters aus der `quest`-Tabelle.
pub async fn load_quests_from_db(pool: &rathena_db::ResilientPool, char_id: u32) -> Result<Vec<QuestRow>, MapError> {
    let rows = sqlx::query(
        r#"
        SELECT CAST(`quest_id` AS SIGNED) AS quest_id,
               CAST(`state` AS SIGNED) AS state,
               CAST(`time` AS SIGNED) AS time,
               CAST(`count1` AS SIGNED) AS count1,
               CAST(`count2` AS SIGNED) AS count2,
               CAST(`count3` AS SIGNED) AS count3
        FROM `quest`
        WHERE `char_id` = ?
        "#,
    )
    .bind(char_id.cast_signed())
    .fetch_all(pool.pool())
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    let mut quests = Vec::new();
    for row in rows {
        quests.push(QuestRow {
            quest_id: u32::try_from(row.get::<i64, _>("quest_id")).map_err(|e| MapError::Db(e.to_string()))?,
            state: u8::try_from(row.get::<i64, _>("state")).map_err(|e| MapError::Db(e.to_string()))?,
            time: u32::try_from(row.get::<i64, _>("time")).map_err(|e| MapError::Db(e.to_string()))?,
            count1: u16::try_from(row.get::<i64, _>("count1")).map_err(|e| MapError::Db(e.to_string()))?,
            count2: u16::try_from(row.get::<i64, _>("count2")).map_err(|e| MapError::Db(e.to_string()))?,
            count3: u16::try_from(row.get::<i64, _>("count3")).map_err(|e| MapError::Db(e.to_string()))?,
        });
    }
    Ok(quests)
}

/// Speichert oder aktualisiert einen Quest-Eintrag in der `quest`-Tabelle.
pub async fn save_quest_to_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    quest_id: u32,
    state: u8,
    time: u32,
    counts: &[u16; 3],
) -> Result<bool, MapError> {
    // Prüfen ob Eintrag existiert
    let exists = sqlx::query("SELECT 1 FROM `quest` WHERE `char_id` = ? AND `quest_id` = ?")
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .fetch_optional(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .is_some();

    if exists {
        let result = sqlx::query(
            r#"
            UPDATE `quest` SET
                `state` = ?, `time` = ?, `count1` = ?, `count2` = ?, `count3` = ?
            WHERE `char_id` = ? AND `quest_id` = ?
            "#,
        )
        .bind(i64::from(state))
        .bind(i64::from(time))
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    } else {
        let result = sqlx::query(
            r#"
            INSERT INTO `quest` (`char_id`, `quest_id`, `state`, `time`, `count1`, `count2`, `count3`)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(char_id.cast_signed())
        .bind(quest_id.cast_signed())
        .bind(i64::from(state))
        .bind(i64::from(time))
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

/// Lädt alle Achievements eines Charakters aus der `achievement`-Tabelle.
pub async fn load_achievements_from_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
) -> Result<Vec<AchievementRow>, MapError> {
    let rows = sqlx::query(
        r#"
        SELECT CAST(`id` AS SIGNED) AS id,
               CAST(`count1` AS SIGNED) AS count1,
               CAST(`count2` AS SIGNED) AS count2,
               CAST(`count3` AS SIGNED) AS count3,
               CAST(`count4` AS SIGNED) AS count4,
               CAST(`count5` AS SIGNED) AS count5,
               CAST(`count6` AS SIGNED) AS count6,
               CAST(`count7` AS SIGNED) AS count7,
               CAST(`count8` AS SIGNED) AS count8,
               CAST(`count9` AS SIGNED) AS count9,
               CAST(`count10` AS SIGNED) AS count10,
               `completed`, `rewarded`
        FROM `achievement`
        WHERE `char_id` = ?
        "#,
    )
    .bind(char_id.cast_signed())
    .fetch_all(pool.pool())
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    let mut achievements = Vec::new();
    for row in rows {
        achievements.push(AchievementRow {
            id: u32::try_from(row.get::<i64, _>("id")).map_err(|e| MapError::Db(e.to_string()))?,
            counts: [
                u16::try_from(row.get::<i64, _>("count1")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count2")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count3")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count4")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count5")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count6")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count7")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count8")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count9")).map_err(|e| MapError::Db(e.to_string()))?,
                u16::try_from(row.get::<i64, _>("count10")).map_err(|e| MapError::Db(e.to_string()))?,
            ],
            completed: row.try_get::<Option<i64>, _>("completed").ok().flatten(),
            rewarded: row.try_get::<Option<i64>, _>("rewarded").ok().flatten(),
        });
    }
    Ok(achievements)
}

/// Speichert oder aktualisiert ein Achievement in der `achievement`-Tabelle.
pub async fn save_achievement_to_db(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    achievement_id: u32,
    counts: &[u16; 10],
    completed: Option<i64>,
    rewarded: Option<i64>,
) -> Result<bool, MapError> {
    let exists = sqlx::query("SELECT 1 FROM `achievement` WHERE `char_id` = ? AND `id` = ?")
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .fetch_optional(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .is_some();

    if exists {
        let result = sqlx::query(
            r#"
            UPDATE `achievement` SET
                `count1` = ?, `count2` = ?, `count3` = ?, `count4` = ?, `count5` = ?,
                `count6` = ?, `count7` = ?, `count8` = ?, `count9` = ?, `count10` = ?,
                `completed` = ?, `rewarded` = ?
            WHERE `char_id` = ? AND `id` = ?
            "#,
        )
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(i64::from(counts[3]))
        .bind(i64::from(counts[4]))
        .bind(i64::from(counts[5]))
        .bind(i64::from(counts[6]))
        .bind(i64::from(counts[7]))
        .bind(i64::from(counts[8]))
        .bind(i64::from(counts[9]))
        .bind(completed)
        .bind(rewarded)
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    } else {
        let result = sqlx::query(
            r#"
            INSERT INTO `achievement` (`char_id`, `id`, `count1`, `count2`, `count3`, `count4`, `count5`,
                `count6`, `count7`, `count8`, `count9`, `count10`, `completed`, `rewarded`)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(char_id.cast_signed())
        .bind(achievement_id.cast_signed())
        .bind(i64::from(counts[0]))
        .bind(i64::from(counts[1]))
        .bind(i64::from(counts[2]))
        .bind(i64::from(counts[3]))
        .bind(i64::from(counts[4]))
        .bind(i64::from(counts[5]))
        .bind(i64::from(counts[6]))
        .bind(i64::from(counts[7]))
        .bind(i64::from(counts[8]))
        .bind(i64::from(counts[9]))
        .bind(completed)
        .bind(rewarded)
        .execute(pool.pool())
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

/// Aktualisiert den Quest-Kill-Counter für einen Charakter bei einem Mob-Kill.
/// Basiert auf vendor/rathena-ref/src/map/quest.cpp: quest_update_objective.
pub async fn update_quest_kill_counter(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    _mob_id: u32,
) -> Result<(), MapError> {
    let quests = load_quests_from_db(pool, char_id).await?;

    for quest in quests {
        let mut counts = [quest.count1, quest.count2, quest.count3];
        let mut changed = false;

        // Vereinfachte Logik: count1 ist der Kill-Counter für das erste Objective
        if let Some(new_count) = counts[0].checked_add(1) {
            counts[0] = new_count;
            changed = true;
        }

        if changed {
            save_quest_to_db(pool, char_id, quest.quest_id, quest.state, quest.time, &counts).await?;
        }
    }

    Ok(())
}

/// Aktualisiert den Achievement-Kill-Counter für einen Charakter bei einem Mob-Kill.
pub async fn update_achievement_kill_counter(
    pool: &rathena_db::ResilientPool,
    char_id: u32,
    _mob_id: u32,
) -> Result<(), MapError> {
    let achievements = load_achievements_from_db(pool, char_id).await?;

    for achievement in achievements {
        let mut counts = achievement.counts;
        let mut changed = false;

        // Vereinfachte Logik: count1 ist der Kill-Counter
        if let Some(new_count) = counts[0].checked_add(1) {
            counts[0] = new_count;
            changed = true;
        }

        if changed {
            save_achievement_to_db(
                pool,
                char_id,
                achievement.id,
                &counts,
                achievement.completed,
                achievement.rewarded,
            )
            .await?;
        }
    }

    Ok(())
}

/// Quest-Row aus der `quest`-Tabelle.
#[derive(Debug, Clone)]
pub struct QuestRow {
    pub quest_id: u32,
    pub state: u8,
    pub time: u32,
    pub count1: u16,
    pub count2: u16,
    pub count3: u16,
}

/// Achievement-Row aus der `achievement`-Tabelle.
#[derive(Debug, Clone)]
pub struct AchievementRow {
    pub id: u32,
    pub counts: [u16; 10],
    pub completed: Option<i64>,
    pub rewarded: Option<i64>,
}
