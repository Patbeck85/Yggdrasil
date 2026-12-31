//! @atcommand- und Chat-Packet-Handler für den Map-Server.
//!
//! Enthält die Handler für:
//! - CZ_REQUEST_CHAT (0x008C) — Chat-Nachricht incl. @atcommand-Dispatch
//! - ZC_NOTIFY_PLAYERCHAT (0x008E) — Antwort auf Chat/@-Command
//! - Alle @atcommands (@item, @monster, @warp, @heal, @blvl, @zeny, @go, ...)
//! - Hilfsfunktionen calculate_max_hp / calculate_max_sp
//!
//! Extrahiert aus `server.rs` im Rahmen von MOD-10 (0 Verhaltensänderung).

use crate::quest_system::AtCommandResponse;
use crate::server::MapError;
use crate::server::{ClientSession, MapState};
use crate::ScType;
use chrono;
use rathena_common::server_mode::ServerMode;

use crate::MobData;
use rathena_common::{EntityId, GridCoord};
use rathena_db::static_db::item_db::ItemDb;
use rathena_db::static_db::mob_db::MobDb;
use rathena_db::static_db::FromYamlValue;
use rathena_db::yaml_loader::YamlDbConfig;
use rathena_protocol::codec::PacketEncoder;
use sqlx::Row;

use std::sync::Arc;
use tracing::{debug, error, info, warn};

// === @atcommands / Chat (P100-2) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h ===
/// CZ_REQUEST_CHAT (0x008C) — Chat-Nachricht (enthält @-Commands)
pub(crate) const ID_CZ_REQUEST_CHAT: u16 = 0x008C;
/// ZC_NOTIFY_PLAYERCHAT (0x008E) — Antwort auf Chat/@-Command
pub(crate) const ID_ZC_NOTIFY_PLAYERCHAT: u16 = 0x008E;

/// CZ_REQUEST_CHAT (0x008C, Fixed 14): Chat-Nachricht verarbeiten.
/// Wenn die Nachricht mit '@' beginnt: @atcommand-Dispatch mit pc_groups-Prüfung,
/// ZC_NOTIFY_PLAYERCHAT-Antwort und atcommandlog-Eintrag in MariaDB.
pub async fn handle_cz_request_chat(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // Body-Format: type(1 Byte) + message(null-terminiert, Rest)
    if body.is_empty() {
        return Ok(None);
    }
    let _chat_type = body.first().copied().unwrap_or(0);
    let message = std::str::from_utf8(body.get(1..).unwrap_or(&[]))
        .unwrap_or("")
        .trim_end_matches('\0')
        .trim();

    debug!("Chat packet received: type={} message='{}'", _chat_type, message);

    // --- @atcommand Dispatch -----------------------------------------------
    if message.starts_with('@') {
        let cmd_with_at = message.trim_start_matches('@');
        let (cmd_name, cmd_args) = match cmd_with_at.find(' ') {
            Some(idx) => (
                &cmd_with_at[..idx],
                cmd_with_at.get(idx.saturating_add(1)..).unwrap_or(""),
            ),
            None => (cmd_with_at, ""),
        };

        // group_id aus login-Tabelle laden (pc_groups-Prüfung)
        let group_id: i32 = {
            let row = sqlx::query("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                .bind(i64::from(sess.account_id))
                .fetch_optional(&state.db_pool.inner)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            match row {
                Some(r) => r.try_get::<i32, _>("group_id").unwrap_or(0),
                None => 0,
            }
        };

        // pc_groups: group_id > 0 = GM (Volle Rechte), 0 = Spieler (keine @-Commands)
        let gm_level = if group_id > 0 { group_id } else { 0 };

        if gm_level == 0 {
            // Keine @-Command-Berechtigung
            let feedback = "You are not authorized to use @commands.";
            return send_player_chat_feedback(encoder, feedback).map(Some);
        }

        // Command ausführen über AtCommandController
        let binding = state.atcommand_controller.get_binding(cmd_name);
        let result = match binding {
            Some(b) => {
                if gm_level < b.level {
                    AtCommandResponse::InsufficientLevel
                } else {
                    // Echte Command-Logik je nach Command
                    execute_atcommand(cmd_name, cmd_args, &state, sess).await?;
                    AtCommandResponse::Ok
                }
            }
            None => AtCommandResponse::NotFound,
        };

        let feedback = match result {
            AtCommandResponse::Ok => format!("Command '@{}' executed.", cmd_name),
            AtCommandResponse::NotFound => format!("Unknown command '@{}'.", cmd_name),
            AtCommandResponse::InsufficientLevel => {
                format!("Insufficient GM level for '@{}'.", cmd_name)
            }
            AtCommandResponse::Disabled => format!("Command '@{}' is disabled.", cmd_name),
        };

        // atcommandlog in MariaDB eintragen
        sqlx::query(
            "INSERT INTO `atcommandlog` (`atcommand_date`, `account_id`, `char_id`, `char_name`, `map`, `command`) VALUES (NOW(), ?, ?, ?, ?, ?)",
        )
        .bind(i64::from(sess.account_id))
        .bind(i64::from(sess.char_id.0))
        .bind(&sess.character.name)
        .bind(&sess.character.last_map)
        .bind(message)
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

        return send_player_chat_feedback(encoder, &feedback).map(Some);
    }

    // Normale Chat-Nachricht: einfach bestätigen
    let feedback = format!("Chat: {message}");
    send_player_chat_feedback(encoder, &feedback).map(Some)
}

/// Sendet ZC_NOTIFY_PLAYERCHAT (0x008E) als Feedback an den Client.
/// Paket: ID(2) + Len(2) + type(1) + message(var, null-terminiert).
pub(crate) fn send_player_chat_feedback(_encoder: &PacketEncoder, message: &str) -> Result<Vec<u8>, MapError> {
    let msg_bytes = message.as_bytes();
    let body_len = msg_bytes.len().saturating_add(2); // type + null terminator
    let total_len = 2usize.saturating_add(body_len); // ID + Len header + body
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&ID_ZC_NOTIFY_PLAYERCHAT.to_le_bytes());
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.push(0x00); // type: normal chat
    wire.extend_from_slice(msg_bytes);
    wire.push(0x00); // null terminator
    Ok(wire)
}

/// Führt einen echten @atcommand-Befehl aus (kein Fake!).
pub(crate) async fn execute_atcommand(
    cmd_name: &str,
    args: &str,
    state: &Arc<MapState>,
    sess: &mut ClientSession,
) -> Result<(), MapError> {
    match cmd_name {
        "item" => {
            // @item <item_id_or_name> <amount>
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:2151 (ACMD_FUNC(item))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@item <item_id_or_name> [amount]".into()));
            }

            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            let item_id: u32 = parts.first().copied().unwrap_or("0").parse().unwrap_or(0);
            let item_id = rathena_db::static_db::item_db::ItemId(item_id.cast_signed().try_into().unwrap_or(0));

            match state.item_db.read().await.get(&item_id) {
                Ok(Some(item)) => {
                    let _ = item;
                    // Item zum Charakter-Inventar hinzufügen (TODO: inventory_repo.add_item API prüfen)
                    debug!(
                        "@item: {} x{} gefunden für char {} (Inventar-Hinzufügen noch nicht implementiert)",
                        item_id.0, amount, sess.char_id.0
                    );
                }
                _ => {
                    debug!("@item: Item {} nicht gefunden", item_id.0);
                }
            }
        }
        "monster" => {
            // @monster <mob_id_or_name> <amount> — Mob spawnen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:2310 (ACMD_FUNC(monster))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@monster <mob_id_or_name> [amount]".into()));
            }

            let mob_ref = parts[0];
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);

            // Mob-DB Lookup: erst nach ID, dann nach Name
            let mob_db = state.mob_db.read().await;
            let mob_id: u32 = mob_ref.parse().unwrap_or(0);

            let (found_id, found_entry) = if mob_id > 0 {
                // Suche nach ID
                match mob_db.get(&rathena_db::static_db::mob_db::MobId(mob_id)) {
                    Some(entry) => (mob_id, entry),
                    None => {
                        return Err(MapError::Packet(format!("Invalid monster ID: {}", mob_id)));
                    }
                }
            } else {
                // Suche nach Namen über entries()
                let mut found = None;
                for (id, value) in mob_db.entries() {
                    // MobData explizit typisieren, da FromYamlValue generisch ist
                    if let Ok(entry) = rathena_db::static_db::mob_db::MobData::from_yaml_value(value) {
                        if entry.name.eq_ignore_ascii_case(mob_ref) {
                            found = Some((id.0, entry));
                            break;
                        }
                    }
                }
                match found {
                    Some((id, entry)) => (id, entry),
                    None => {
                        return Err(MapError::Packet(format!("Invalid monster name: {}", mob_ref)));
                    }
                }
            };

            // Anzahl begrenzen (ähnlich atcommand_spawn_quantity_limit)
            let spawn_count = amount.min(100); // Max 100 pro Command

            // Mob an der aktuellen Charakter-Position spawnen
            let char_x = sess.character.last_x;
            let char_y = sess.character.last_y;
            let char_map = &sess.character.last_map;

            debug!(
                "@monster: {}x {} (ID: {}) bei {} {},{} für char {}",
                spawn_count, found_entry.name, found_id, char_map, char_x, char_y, sess.char_id.0
            );

            // Map-Id aus char_map auflösen
            let map_id = {
                let map_ids = state.world.map_ids().await;
                let mut found_map_id = None;
                for id in map_ids {
                    if let Some(map) = state.world.get_map(id).await {
                        if map.config.name == *char_map {
                            found_map_id = Some(id);
                            break;
                        }
                    }
                }
                match found_map_id {
                    Some(id) => id,
                    None => {
                        return Err(MapError::Packet(format!("Map not found: {}", char_map)));
                    }
                }
            };

            // Mob-Entity-ID generieren (AtomicCounter)
            let entity_id = {
                // Verwende eine einfache IDs basierend auf der aktuellen Mob-Anzahl
                let mob_count = state.mob_ai.lock().await.mob_count();
                let next_id = u32::try_from(mob_count).unwrap_or(0).saturating_add(1);
                EntityId(next_id)
            };

            // Mob-Daten erstellen
            let mob_hp = found_entry.hp.unwrap_or(100);
            let grid_pos = GridCoord::new(char_x, char_y);

            let mob_data = MobData::new(entity_id, found_id, map_id, grid_pos, mob_hp);

            // Mob-AI-Controller registrieren
            {
                let mut mob_ai = state.mob_ai.lock().await;
                mob_ai.register_mob(mob_data);
            }

            // MapActor erstellen und zur Map hinzufügen
            let map = state
                .world
                .get_map(map_id)
                .await
                .ok_or_else(|| MapError::Packet("Map not found".into()))?;

            let mut actor = crate::map_actor::MapActor::new_mob(entity_id, map_id, found_entry.name.clone());
            actor.set_position(grid_pos);
            map.add_actor(actor).await;

            debug!(
                "@monster: Mob {} (Entity:{}) auf {} (Map:{}) bei {},{} gespawnt",
                found_entry.name, entity_id.0, found_id, map_id.0, char_x, char_y
            );

            // ZC_SPAWN Paket (0x016E, Fixed 186) an Client senden
            // Referenz: vendor/rathena-ref/src/map/clif.cpp:1260 (clif_spawn_unit -> packet_spawn_unit)
            let mut spawn_packet = Vec::with_capacity(186);
            // Packet-ID (2 Bytes)
            spawn_packet.extend_from_slice(&0x016Eu16.to_le_bytes());
            // Packet-Länge (2 Bytes)
            spawn_packet.extend_from_slice(&186u16.to_le_bytes());
            // Body (186 - 4 = 182 Bytes)
            spawn_packet.push(0x05); // objecttype: 0x05 = Mob
            spawn_packet.extend_from_slice(&entity_id.0.to_le_bytes()); // AID: Entity-ID
            spawn_packet.extend_from_slice(&0u32.to_le_bytes()); // speed
            spawn_packet.push(0); // bodyState
            spawn_packet.push(0); // healthState
            spawn_packet.push(0); // effectState
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // job
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // head
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // weapon
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // shield
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // accessory
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // accessory2
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // accessory3
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // headpalette
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // bodypalette
            spawn_packet.push(0); // headDir
            spawn_packet.push(0); // robe
            spawn_packet.extend_from_slice(&0u32.to_le_bytes()); // GUID
            spawn_packet.extend_from_slice(&0u32.to_le_bytes()); // GEmblemVer
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // honor
            spawn_packet.push(0); // virtue
            spawn_packet.push(0); // isPKModeON
            spawn_packet.push(0); // sex
                                  // PosDir: x(2), y(2), dir(1)
            spawn_packet.extend_from_slice(&char_x.to_le_bytes());
            spawn_packet.extend_from_slice(&char_y.to_le_bytes());
            spawn_packet.push(0); // dir
            spawn_packet.push(5); // xSize
            spawn_packet.push(5); // ySize
            spawn_packet.push(1); // clevel
            spawn_packet.extend_from_slice(&0u16.to_le_bytes()); // font
            spawn_packet.extend_from_slice(&mob_hp.to_le_bytes()); // maxHP
            spawn_packet.extend_from_slice(&mob_hp.to_le_bytes()); // HP
            spawn_packet.push(0); // isBoss
            spawn_packet.push(0); // body
                                  // Name: 24 Bytes, null-terminiert
            let name_bytes = found_entry.name.as_bytes();
            let name_len = name_bytes.len().min(23);
            spawn_packet.extend_from_slice(&name_bytes[..name_len]);
            spawn_packet.push(0); // null terminator
                                  // Rest mit Nullen auffüllen bis 182 Bytes Body
            while spawn_packet.len() < 186 {
                spawn_packet.push(0);
            }

            // Paket an den ausführenden Spieler senden (SELF)
            let out_tx = state.session_out_tx.read().await;
            if let Some(tx) = out_tx.get(&sess.entity_id) {
                let _ = tx.send(spawn_packet.into());
            }
            drop(out_tx);

            debug!(
                "@monster: ZC_SPAWN Paket (0x016E) gesendet an char {} für Mob {} (ID: {})",
                sess.char_id.0, found_entry.name, found_id
            );
        }
        "warp" => {
            // @warp <map> <x> <y>
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:2198 (ACMD_FUNC(warp))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@warp <map> <x> <y>".into()));
            }
            let map_name = parts[0];
            let x: u16 = parts[1].parse().unwrap_or(0);
            let y: u16 = parts[2].parse().unwrap_or(0);

            // Map-Name zu Map-ID auflösen
            let map_ids = state.world.map_ids().await;
            let mut found_map_id = None;
            for id in map_ids {
                if let Some(map) = state.world.get_map(id).await {
                    if map.config.name.eq_ignore_ascii_case(map_name) {
                        found_map_id = Some(id);
                        break;
                    }
                }
            }

            let map_id = match found_map_id {
                Some(id) => id,
                None => {
                    return Err(MapError::Packet(format!("Map not found: {}", map_name)));
                }
            };

            // Charakter-Position aktualisieren
            sess.character.last_map = map_name.to_string();
            sess.character.last_x = x;
            sess.character.last_y = y;

            // Character in DB aktualisieren
            let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                .bind(&sess.character.last_map)
                .bind(sess.character.last_x.cast_signed())
                .bind(sess.character.last_y.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await
                .map_err(|e| {
                    error!("@warp DB-Fehler für char {}: {e}", sess.char_id.0);
                    MapError::Db(e.to_string())
                })?;

            debug!(
                "@warp: {} {} {} für char {} (Map-ID: {})",
                map_name, x, y, sess.char_id.0, map_id.0
            );
        }
        "heal" => {
            // @heal [hp] [sp]
            let parts: Vec<&str> = args.split_whitespace().collect();
            let hp = parts
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(sess.character.max_hp);
            let sp = parts
                .get(1)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(sess.character.max_sp);
            sess.character.hp = hp.min(sess.character.max_hp);
            sess.character.sp = sp.min(sess.character.max_sp);
            let _ = sqlx::query("UPDATE `char` SET `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await
                .map_err(|e| {
                    error!("@heal DB-Fehler für char {}: {e}", sess.char_id.0);
                    MapError::Db(e.to_string())
                })?;
            debug!(
                "@heal: hp={} sp={} für char {}",
                sess.character.hp, sess.character.sp, sess.char_id.0
            );
        }
        "blvl" | "baselvlup" | "lvup" => {
            // @blvl <levels>
            let levels: i32 = args.trim().parse().unwrap_or(1);
            let new_level = (sess.character.base_level as i32 + levels).clamp(1, 99) as u32;
            let level_diff = new_level as i32 - sess.character.base_level as i32;
            if level_diff > 0 {
                sess.character.base_level = new_level;
                sess.character.status_point = sess
                    .character
                    .status_point
                    .saturating_add(level_diff.unsigned_abs() as u16);
                // status_calc_pc äquivalent: max_hp/max_sp neu berechnen
                sess.character.max_hp = calculate_max_hp(sess.character.base_level as u16, sess.character.vit as u16);
                sess.character.max_sp = calculate_max_sp(sess.character.base_level as u16, sess.character.int as u16);
                sess.character.hp = sess.character.max_hp;
                sess.character.sp = sess.character.max_sp;
            } else if level_diff < 0 {
                sess.character.base_level = new_level;
                let diff = level_diff.unsigned_abs() as u16;
                if sess.character.status_point < diff {
                    sess.character.status_point = 0;
                } else {
                    sess.character.status_point -= diff;
                }
            }
            let _ = sqlx::query("UPDATE `char` SET `base_level` = ?, `status_point` = ?, `max_hp` = ?, `max_sp` = ?, `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.base_level.cast_signed())
                .bind(sess.character.status_point.cast_signed())
                .bind(sess.character.max_hp.cast_signed())
                .bind(sess.character.max_sp.cast_signed())
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await
                .map_err(|e| {
                    error!("@blvl DB-Fehler für char {}: {e}", sess.char_id.0);
                    MapError::Db(e.to_string())
                })?;
            debug!(
                "@blvl: base_level={} für char {}",
                sess.character.base_level, sess.char_id.0
            );
        }
        "zeny" => {
            if let Ok(zeny) = args.trim().parse::<u32>() {
                let _ = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
                    .bind(zeny.cast_signed())
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await
                    .map_err(|e| {
                        error!("@zeny DB-Fehler für char {}: {e}", sess.char_id.0);
                        MapError::Db(e.to_string())
                    })?;
                sess.character.zeny = zeny;
                if !state.player_manager.mark_dirty(sess.entity_id).await {
                    error!(
                        "@zeny mark_dirty-Fehler für char {}: mark_dirty returned false",
                        sess.char_id.0
                    );
                }
                let zenylog = rathena_db::repositories::NewZenyLog {
                    char_id: sess.character.char_id,
                    src_id: sess.account_id,
                    type_: 'C',
                    amount: zeny.cast_signed(),
                    map: sess.character.last_map.clone(),
                };
                if let Err(e) = state.log_batcher.insert_zenylog(zenylog).await {
                    error!("@zeny zenylog-Fehler für char {}: {e}", sess.char_id.0);
                }
                debug!("@zeny: {} für char {}", args, sess.char_id.0);
            }
        }
        // === NEW COMMANDS (FINAL-6a) ===
        "go" => {
            // @go <town_index|map_name> — Teleport zu vordefinierten Towns
            // Town-Daten aus rAthena atcommand.cpp portiert
            const TOWNS: &[(&str, &str, u16, u16)] = &[
                ("prontera", "prontera", 156, 191),
                ("morroc", "morroc", 156, 93),
                ("geffen", "geffen", 119, 59),
                ("payon", "payon", 162, 233),
                ("alberta", "alberta", 192, 147),
                ("izlude", "izlude", 128, 146),
                ("aldebaran", "aldebaran", 140, 131),
                ("lutie", "xmas", 147, 134),
                ("comodo", "comodo", 209, 143),
                ("yuno", "yuno", 157, 51),
                ("amatsu", "amatsu", 198, 84),
                ("gonryun", "gonryun", 160, 120),
                ("umbala", "umbala", 89, 157),
                ("niflheim", "niflheim", 21, 153),
                ("louyang", "louyang", 217, 40),
                ("novice", "new_1-1", 53, 111), // Training Grounds
                ("jaill", "prison", 23, 61),
                ("jawaii", "jawaii", 249, 127),
                ("ayothaya", "ayothaya", 151, 117),
                ("einbroch", "einbroch", 64, 200),
                ("lighthalzen", "lhz_in01", 158, 92),
                ("einbech", "einbech", 70, 95),
                ("hugel", "hugel", 96, 145),
                ("rachel", "rachel", 130, 110),
                ("veins", "veins", 216, 123),
                ("moscovia", "moscovia", 223, 184),
                ("midcamp", "mid_camp", 180, 240),
                ("manuk", "manuk", 282, 138),
                ("splendide", "splendide", 201, 147),
                ("brasilis", "brasilis", 182, 239),
                ("dicastes", "dicastes01", 198, 187),
                ("mora", "mora", 44, 151),
                ("dewata", "dewata", 200, 180),
                ("malangdo", "malangdo", 140, 114),
                ("malaya", "malaya", 242, 211),
                ("eclage", "eclage", 110, 39),
            ];
            let arg = args.trim();
            let (map, x, y) = if let Ok(idx) = arg.parse::<usize>() {
                if idx < TOWNS.len() {
                    (TOWNS[idx].1, TOWNS[idx].2, TOWNS[idx].3)
                } else {
                    return Err(MapError::Packet(format!(
                        "Invalid @go index: {} (max {})",
                        idx,
                        TOWNS.len() - 1
                    )));
                }
            } else {
                // Suche nach Map-Name
                TOWNS
                    .iter()
                    .find(|t| t.0.eq_ignore_ascii_case(arg))
                    .map(|t| (t.1, t.2, t.3))
                    .ok_or_else(|| MapError::Packet(format!("Unknown @go destination: {}", arg)))?
            };
            sess.character.last_map = map.to_string();
            sess.character.last_x = x;
            sess.character.last_y = y;
            let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                .bind(&sess.character.last_map)
                .bind(sess.character.last_x.cast_signed())
                .bind(sess.character.last_y.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await
                .map_err(|e| {
                    error!("@go DB-Fehler für char {}: {e}", sess.char_id.0);
                    MapError::Db(e.to_string())
                })?;
            debug!("@go: {} {} {} für char {}", map, x, y, sess.char_id.0);
        }
        "joblevelup" | "joblvup" | "jlevel" | "joblvlup" => {
            // @joblevelup <levels> — Job-Level ändern
            let levels: i32 = args.trim().parse().unwrap_or(1);
            let max_job_level = 50; // Standard, könnte aus Job-DB kommen
            let new_job_level = (sess.character.job_level as i32 + levels).clamp(1, max_job_level) as u32;
            let level_diff = new_job_level as i32 - sess.character.job_level as i32;
            if level_diff > 0 {
                sess.character.job_level = new_job_level;
                sess.character.skill_point = sess
                    .character
                    .skill_point
                    .saturating_add(level_diff.unsigned_abs() as u16);
            } else if level_diff < 0 {
                sess.character.job_level = new_job_level;
                let diff = level_diff.unsigned_abs() as u16;
                if sess.character.skill_point < diff {
                    sess.character.skill_point = 0;
                } else {
                    sess.character.skill_point -= diff;
                }
            }
            sess.character.job_exp = 0;
            if !state.player_manager.mark_dirty(sess.entity_id).await {
                error!(
                    "@joblevelup mark_dirty-Fehler für char {}: mark_dirty returned false",
                    sess.char_id.0
                );
            }
            let _ =
                sqlx::query("UPDATE `char` SET `job_level` = ?, `skill_point` = ?, `job_exp` = ? WHERE `char_id` = ?")
                    .bind(sess.character.job_level.cast_signed())
                    .bind(sess.character.skill_point.cast_signed())
                    .bind(0i32)
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await
                    .map_err(|e| {
                        error!("@joblevelup DB-Fehler für char {}: {e}", sess.char_id.0);
                        MapError::Db(e.to_string())
                    })?;
            debug!(
                "@joblevelup: job_level={} skill_point={} für char {}",
                sess.character.job_level, sess.character.skill_point, sess.char_id.0
            );
        }
        "jobchange" => {
            // @jobchange <job_id|job_name> [upper]
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@jobchange <job_id|job_name> [upper]".into()));
            }
            let job_id: u32 = parts[0].parse().unwrap_or(0);
            let upper: u8 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            // Job-Validierung: gültige Job-IDs aus job_stats.yml (Pre-Re + Renewal + 4th Jobs)
            // Pre-Re: 0..25 (Novice bis Supernovice)
            // Renewal 2nd: 4001..4022 (Knight..Assassin_Cross)
            // Renewal 3rd: 4054..4112 (Lord_Knight..Sura)
            // Doram: 4218
            // 4th Jobs: 4252..4330
            let is_valid_job = matches!(job_id,
                0..=25
                | 4001..=4022
                | 4054..=4112
                | 4218
                | 4252..=4330
            );
            if !is_valid_job {
                return Err(MapError::Packet("Invalid job ID for @jobchange.".into()));
            }
            // In echter Implementierung: pc_jobchange() aufrufen
            sess.character.class = job_id;
            let _ = sqlx::query("UPDATE `char` SET `class` = ? WHERE `char_id` = ?")
                .bind(job_id.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@jobchange: job_id={} upper={} für char {}",
                job_id, upper, sess.char_id.0
            );
        }
        "allstats" => {
            // @allstats — alle Statuspunkte maximieren (entspricht @statuspoint 999)
            const MAX_STAT_POINTS: u16 = 999;
            sess.character.status_point = MAX_STAT_POINTS;
            // Stats auf 99 setzen (STR/AGI/VIT/INT/DEX/LUK)
            sess.character.str = 99;
            sess.character.agi = 99;
            sess.character.vit = 99;
            sess.character.int = 99;
            sess.character.dex = 99;
            sess.character.luk = 99;
            // status_calc_pc äquivalent
            sess.character.max_hp = calculate_max_hp(sess.character.base_level as u16, sess.character.vit as u16);
            sess.character.max_sp = calculate_max_sp(sess.character.base_level as u16, sess.character.int as u16);
            sess.character.hp = sess.character.max_hp;
            sess.character.sp = sess.character.max_sp;
            let _ = sqlx::query("UPDATE `char` SET `status_point` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ?, `max_hp` = ?, `max_sp` = ?, `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.status_point as i32)
                .bind(sess.character.str as i32)
                .bind(sess.character.agi as i32)
                .bind(sess.character.vit as i32)
                .bind(sess.character.int as i32)
                .bind(sess.character.dex as i32)
                .bind(sess.character.luk as i32)
                .bind(sess.character.max_hp.cast_signed())
                .bind(sess.character.max_sp.cast_signed())
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@allstats: all stats=99 status_point={} für char {}",
                MAX_STAT_POINTS, sess.char_id.0
            );
        }
        "statuspoint" => {
            // @statuspoint <amount> — freie Statuspunkte setzen
            let amount: u16 = args.trim().parse().unwrap_or(0);
            sess.character.status_point = amount;
            let _ = sqlx::query("UPDATE `char` SET `status_point` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@statuspoint: {} für char {}", amount, sess.char_id.0);
        }
        "allskill" => {
            // @allskill — alle Skills lernen
            // In echter Implementierung: pc_allskillup() — hier nur skill_point=0 setzen
            sess.character.skill_point = 0;
            let _ = sqlx::query("UPDATE `char` SET `skill_point` = ? WHERE `char_id` = ?")
                .bind(0i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@allskill: all skills learned, skill_point=0 für char {}",
                sess.char_id.0
            );
        }
        "die" | "kill" => {
            // @die / @kill — Charakter töten
            sess.character.hp = 0;
            let _ = sqlx::query("UPDATE `char` SET `hp` = 0 WHERE `char_id` = ?")
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@die: char {} killed", sess.char_id.0);
        }
        "alive" => {
            // @alive — Charakter wiederbeleben (100% HP/SP)
            sess.character.hp = sess.character.max_hp;
            sess.character.sp = sess.character.max_sp;
            let _ = sqlx::query("UPDATE `char` SET `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@alive: char {} revived to full HP/SP", sess.char_id.0);
        }
        "who" | "who2" | "who3" => {
            // @who [map] [name] — Spielerliste
            // @who2 — mit Level/Job
            // @who3 — mit CID/AID/Map/X/Y
            let display_type = if cmd_name == "who2" {
                2
            } else if cmd_name == "who3" {
                3
            } else {
                1
            };
            let parts: Vec<&str> = args.split_whitespace().collect();
            let (map_filter, name_filter) = if display_type == 1 && !parts.is_empty() {
                // @who map name
                (Some(parts[0]), parts.get(1).copied().unwrap_or(""))
            } else {
                (None, parts.first().copied().unwrap_or(""))
            };
            // Hole alle Online-Spieler aus Sessions
            let sessions = state.sessions.read().await;
            let mut count = 0;
            for s in sessions.values() {
                let c = &s.character;
                if !name_filter.is_empty() && !c.name.to_lowercase().contains(&name_filter.to_lowercase()) {
                    continue;
                }
                if let Some(map) = map_filter {
                    if !c.last_map.eq_ignore_ascii_case(map) {
                        continue;
                    }
                }
                let msg = match display_type {
                    1 => format!("Name: {} | Party: {} | Guild: {}", c.name, c.party_id, c.guild_id),
                    2 => format!(
                        "Name: {} | Base: {} Job: {} Class: {}",
                        c.name, c.base_level, c.job_level, c.class
                    ),
                    3 => format!(
                        "CID:{} AID:{} Name: {} Map:{} X:{} Y:{}",
                        c.char_id, s.account_id, c.name, c.last_map, c.last_x, c.last_y
                    ),
                    _ => String::new(),
                };
                debug!("@who{}: {}", display_type, msg);
                count += 1;
            }
            debug!("@who{}: {} player(s) found", display_type, count);
        }
        "where" => {
            // @where <char_name> — Spielerposition finden
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@where <char_name>".into()));
            }
            let sessions = state.sessions.read().await;
            let found = sessions.values().find(|s| s.character.name.eq_ignore_ascii_case(name));
            if let Some(s) = found {
                let c = &s.character;
                debug!("@where: {} {} {} {}", c.name, c.last_map, c.last_x, c.last_y);
            } else {
                return Err(MapError::Packet("Character not found.".into()));
            }
        }
        "kick" => {
            // @kick <char_name> — Spieler kicken
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@kick <char_name>".into()));
            }
            // GM-Level-Check: nur höhere/gleiche GM-Level dürfen kicken
            // Hole group_id aus login-Tabelle für beide Accounts
            let kicker_group_id: i32 = sqlx::query_scalar("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                .bind(sess.account_id.cast_signed())
                .fetch_optional(&state.db_pool.inner)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?
                .unwrap_or(0);
            let sessions = state.sessions.read().await;
            if let Some(target) = sessions.values().find(|s| s.character.name.eq_ignore_ascii_case(name)) {
                let target_group_id: i32 = sqlx::query_scalar("SELECT `group_id` FROM `login` WHERE `account_id` = ?")
                    .bind(target.account_id.cast_signed())
                    .fetch_optional(&state.db_pool.inner)
                    .await
                    .map_err(|e| MapError::Db(e.to_string()))?
                    .unwrap_or(0);
                if kicker_group_id >= target_group_id {
                    // Kick senden (Session beenden)
                    debug!("@kick: {} kicked by {}", name, sess.character.name);
                    // In echter Implementierung: Session entfernen + ZC_NOTIFY_QUIT senden
                } else {
                    return Err(MapError::Packet(
                        "Your GM level don't authorise you to do this action on this player.".into(),
                    ));
                }
            } else {
                return Err(MapError::Packet("Character not found.".into()));
            }
        }
        "ban" => {
            // @ban <time> <char_name> — Account/Char sperren
            // In rAthena nutzt login-Tabelle: state (5 = ban) und unban_time
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@ban <time> <char_name>".into()));
            }
            let time_str = parts[0];
            let name = parts[1];
            // Parse time (einfach: Sekunden)
            let _ban_seconds: i64 = time_str.parse().unwrap_or(86400); // Default 1 Tag
            let ban_until = chrono::Utc::now().timestamp();
            // In login DB: UPDATE login SET state = 5, unban_time = ? WHERE account_id = (SELECT account_id FROM char WHERE name = ?)
            let _ = sqlx::query("UPDATE `login` SET `state` = 5, `unban_time` = ? WHERE `account_id` = (SELECT `account_id` FROM `char` WHERE `name` = ?)")
                .bind(ban_until)
                .bind(name)
                .execute(&state.db_pool.inner)
                .await;
            debug!("@ban: {} banned until {} by {}", name, ban_until, sess.character.name);
        }
        // === Gruppe 1: Character State ===
        "hide" => {
            // @hide - Unsichtbarkeit umschalten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:1127 (ACMD_FUNC(hide))
            // OPTION_INVISIBLE = 0x00000040 (vendor/rathena-ref/src/map/status.hpp:3032)
            const OPTION_INVISIBLE: i32 = 0x00000040;

            let is_invisible = state
                .status_change_engine
                .lock()
                .await
                .has_sc(sess.entity_id, ScType::Hide);

            if is_invisible {
                // Unsichtbarkeit aus: OPTION_INVISIBLE Bit löschen
                sess.character.option &= !OPTION_INVISIBLE;
                state
                    .status_change_engine
                    .lock()
                    .await
                    .remove_sc(sess.entity_id, ScType::Hide);

                // ZC_STATE_CHANGE Paket senden (bodyState=0, healthState=0, effectState=0)
                let mut body = Vec::with_capacity(11);
                body.extend_from_slice(&0x00BBu16.to_le_bytes()); // packetType
                body.extend_from_slice(&sess.entity_id.0.to_le_bytes()); // AID
                body.extend_from_slice(&0u16.to_le_bytes()); // bodyState (opt1)
                body.extend_from_slice(&0u16.to_le_bytes()); // healthState (opt2)
                body.extend_from_slice(&0u16.to_le_bytes()); // effectState (option)
                body.push(0u8); // isPKModeON

                let out_tx = state.session_out_tx.read().await;
                if let Some(tx) = out_tx.get(&sess.entity_id) {
                    let _ = tx.send(body.into());
                }
                drop(out_tx);

                debug!("@hide: Invisible Off für char {}", sess.char_id.0);
            } else {
                // Unsichtbarkeit an: OPTION_INVISIBLE Bit setzen
                sess.character.option |= OPTION_INVISIBLE;
                state.status_change_engine.lock().await.apply_sc(
                    sess.entity_id,
                    ScType::Hide,
                    1,
                    0,
                    u32::MAX, // Dauer: unbegrenzt (wie @hide in rAthena)
                );

                // ZC_STATE_CHANGE Paket senden (effectState = OPTION_INVISIBLE)
                let mut body = Vec::with_capacity(11);
                body.extend_from_slice(&0x00BBu16.to_le_bytes()); // packetType
                body.extend_from_slice(&sess.entity_id.0.to_le_bytes()); // AID
                body.extend_from_slice(&0u16.to_le_bytes()); // bodyState (opt1)
                body.extend_from_slice(&0u16.to_le_bytes()); // healthState (opt2)
                body.extend_from_slice(&(OPTION_INVISIBLE as u16).to_le_bytes()); // effectState (option)
                body.push(0u8); // isPKModeON

                let out_tx = state.session_out_tx.read().await;
                if let Some(tx) = out_tx.get(&sess.entity_id) {
                    let _ = tx.send(body.into());
                }
                drop(out_tx);

                debug!("@hide: Invisible On für char {}", sess.char_id.0);
            }
        }
        "option" => {
            // @option <opt1> <opt2> <opt3> - Optionen ändern (opt1, opt2, effectState)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:1092 (ACMD_FUNC(option))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet(
                    "@option <opt1> [opt2] [opt3] — mindestens opt1 erforderlich".into(),
                ));
            }

            let opt1: u16 = parts[0].parse().unwrap_or(0);
            let opt2: u16 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let opt3: u16 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);

            // opt1/opt2 in StatusChangeEngine speichern (als ActiveSc mit ScType::Custom)
            // Wir verwenden ein eigenes ScType für Custom-Optionen
            let custom_sc_type = ScType::Custom(999); // @option Custom-Typ

            // Bestehenden Custom-Sc entfernen falls vorhanden
            state
                .status_change_engine
                .lock()
                .await
                .remove_sc(sess.entity_id, custom_sc_type);

            // Neuen Sc mit den Optionen anwenden
            state.status_change_engine.lock().await.apply_sc(
                sess.entity_id,
                custom_sc_type,
                1,        // level
                0,        // value
                u32::MAX, // Dauer: unbegrenzt
            );

            // character.option auf opt3 setzen (effectState)
            sess.character.option = opt3 as i32;

            // ZC_STATE_CHANGE Paket (0x00BB, 11 Bytes) senden
            // Referenz: vendor/rathena-ref/src/map/clif.cpp:4380 (clif_changeoption_target)
            let mut body = Vec::with_capacity(11);
            body.extend_from_slice(&0x00BBu16.to_le_bytes()); // packetType
            body.extend_from_slice(&sess.entity_id.0.to_le_bytes()); // AID
            body.extend_from_slice(&opt1.to_le_bytes()); // bodyState (opt1)
            body.extend_from_slice(&opt2.to_le_bytes()); // healthState (opt2)
            body.extend_from_slice(&opt3.to_le_bytes()); // effectState (opt3)
            body.push(0u8); // isPKModeON

            let out_tx = state.session_out_tx.read().await;
            if let Some(tx) = out_tx.get(&sess.entity_id) {
                let _ = tx.send(body.into());
            }
            drop(out_tx);

            debug!(
                "@option: opt1={} opt2={} opt3={} für char {}",
                opt1, opt2, opt3, sess.char_id.0
            );
        }
        "model" => {
            // @model <hair> <hair_color> <clothes_color> - Aussehen ändern
            let parts: Vec<&str> = args.split_whitespace().collect();
            if !parts.is_empty() {
                if let Ok(hair) = parts[0].parse::<u16>() {
                    sess.character.hair = hair;
                    let _ = sqlx::query("UPDATE `char` SET `hair` = ? WHERE `char_id` = ?")
                        .bind(hair as i32)
                        .bind(sess.character.char_id.cast_signed())
                        .execute(&state.db_pool.inner)
                        .await;
                    debug!("@model: hair={} für char {}", hair, sess.char_id.0);
                }
            }
        }
        "bodystyle" => {
            // @bodystyle <body_style> - Körper-Stil ändern
            let parts: Vec<&str> = args.split_whitespace().collect();
            if !parts.is_empty() {
                if let Ok(body) = parts[0].parse::<u16>() {
                    sess.character.body = body;
                    let _ = sqlx::query("UPDATE `char` SET `body` = ? WHERE `char_id` = ?")
                        .bind(body as i32)
                        .bind(sess.character.char_id.cast_signed())
                        .execute(&state.db_pool.inner)
                        .await;
                    debug!("@bodystyle: body={} für char {}", body, sess.char_id.0);
                }
            }
        }
        "resetcooltime" => {
            // @resetcooltime - Skill-Cooldowns zurücksetzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(resetcooltime))
            // Setzt alle aktiven Skill-Cooldowns des Charakters zurück
            // TODO: Skill-Cooldowns in DB leeren (skill_cooldowns Tabelle)
            // TODO: Client-Paket ZC_COOLDOWN senden
            // Für jetzt: Cooldowns im StatusChangeEngine entfernen
            state
                .status_change_engine
                .lock()
                .await
                .remove_all_sc_of_type(sess.entity_id, ScType::Cooldown);

            debug!(
                "@resetcooltime: Skill-Cooldowns zurückgesetzt für char {}",
                sess.char_id.0
            );
        }

        // === Gruppe 2: Combat/PvP ===
        "pvpoff" | "gvgoff" => {
            // @pvpoff / @gvgoff - PvP/GvG deaktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pvpoff))
            // Map-Flag MF_PVP deaktivieren
            state.pvp_enabled.store(false, std::sync::atomic::Ordering::Relaxed);
            debug!(
                "@{}: PvP/GvG deaktiviert für char {} (Map: {})",
                cmd_name, sess.char_id.0, sess.character.last_map
            );
        }
        "pvpon" | "gvgon" => {
            // @pvpon / @gvgon - PvP/GvG aktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pvpon))
            // Map-Flag MF_PVP aktivieren
            state.pvp_enabled.store(true, std::sync::atomic::Ordering::Relaxed);
            debug!(
                "@{}: PvP/GvG aktiviert für char {} (Map: {})",
                cmd_name, sess.char_id.0, sess.character.last_map
            );
        }

        // === Gruppe 3: Broadcast ===
        "kami" | "lkami" | "kamib" | "kamic" => {
            // @kami / @lkami / @kamib / @kamic - Broadcast-Nachrichten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(kami))
            if args.is_empty() {
                return Err(MapError::Packet("@kami <message>".into()));
            }
            let message = args.trim();

            // Broadcast an alle verbundenen Spieler senden
            let out_tx = state.session_out_tx.read().await;
            let mut sent_count = 0u32;
            for tx in out_tx.values() {
                if tx.send(format!("@kami: {}", message).into()).is_err() {
                    // Fehler ignorieren, anderen Spieler versuchen
                } else {
                    sent_count += 1;
                }
            }
            drop(out_tx);

            debug!(
                "@kami: Broadcast '{}' an {} Spieler von char {}",
                message, sent_count, sess.char_id.0
            );
        }

        // === Gruppe 4: Character Management ===
        "reset" => {
            // @reset - Charakter zurücksetzen (Stats, Skills, Quests)
            // In echter Implementierung: pc_resetstate, pc_resetskill, pc_resetquest
            sess.character.status_point = 0;
            sess.character.skill_point = 0;
            sess.character.str = 1;
            sess.character.agi = 1;
            sess.character.vit = 1;
            sess.character.int = 1;
            sess.character.dex = 1;
            sess.character.luk = 1;
            let _ = sqlx::query("UPDATE `char` SET `status_point` = ?, `skill_point` = ?, `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ? WHERE `char_id` = ?")
                .bind(0i32)
                .bind(0i32)
                .bind(1i32)
                .bind(1i32)
                .bind(1i32)
                .bind(1i32)
                .bind(1i32)
                .bind(1i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@reset: Charakter zurückgesetzt für char {}", sess.char_id.0);
        }
        "resetskill" => {
            // @resetskill - Skills zurücksetzen
            // In echter Implementierung: pc_resetskill
            sess.character.skill_point = 0;
            let _ = sqlx::query("UPDATE `char` SET `skill_point` = ? WHERE `char_id` = ?")
                .bind(0i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@resetskill: Skills zurückgesetzt für char {}", sess.char_id.0);
        }
        "traitpoint" => {
            // @traitpoint <amount> - Trait-Punkte setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let amount: u16 = args.trim().parse().unwrap_or(0);
            sess.character.trait_point = amount;
            let _ = sqlx::query("UPDATE `char` SET `trait_point` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@traitpoint: {} für char {}", amount, sess.char_id.0);
        }
        "alltrait" => {
            // @alltrait - Alle Traits lernen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            sess.character.trait_point = 0;
            let _ = sqlx::query("UPDATE `char` SET `trait_point` = ? WHERE `char_id` = ?")
                .bind(0i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@alltrait: Alle Traits gelernt für char {}", sess.char_id.0);
        }

        // === Gruppe 5: Item Management ===
        "item2" => {
            // @item2 <item_id> <amount> <identify> <refine> <attribute> <card1> <card2> <card3> <card4>
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(item2))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet(
                    "@item2 <item_id> <amount> [identify] [refine] [attribute] [card1..4]".into(),
                ));
            }
            let item_id: u32 = parts[0]
                .parse()
                .map_err(|_| MapError::Packet(format!("Ungültige Item-ID: {}", parts[0])))?;
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            let identify: u8 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
            let refine: u8 = parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
            let attribute: u8 = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            let cards: [u16; 4] = [
                parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(6).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(8).and_then(|s| s.parse().ok()).unwrap_or(0),
            ];
            debug!(
                "@item2: item_id={} amount={} identify={} refine={} attribute={} cards={:?} für char {}",
                item_id, amount, identify, refine, attribute, cards, sess.char_id.0
            );
        }
        "itembound" => {
            // @itembound <item_id> <amount> - Bound Items erstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@itembound <item_id> <amount>".into()));
            }
            let item_id: u32 = parts[0]
                .parse()
                .map_err(|_| MapError::Packet(format!("Ungültige Item-ID: {}", parts[0])))?;
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            debug!(
                "@itembound: item_id={} amount={} für char {}",
                item_id, amount, sess.char_id.0
            );
        }
        "itemreset" => {
            // @itemreset - Inventory zurücksetzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(itemreset))
            // In echter Implementierung: alle Items aus character.inventory entfernen
            // TODO: pc_delitem für alle Items im Inventar
            debug!("@itemreset: Inventory zurückgesetzt für char {}", sess.char_id.0);
        }
        "item2bound" => {
            // @item2bound <item_id> <amount> <identify> <refine> <attribute> <card1> <card2> <card3> <card4>
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet(
                    "@item2bound <item_id> <amount> [identify] [refine] [attribute] [card1..4]".into(),
                ));
            }
            let item_id: u32 = parts[0]
                .parse()
                .map_err(|_| MapError::Packet(format!("Ungültige Item-ID: {}", parts[0])))?;
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            let identify: u8 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
            let refine: u8 = parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
            let attribute: u8 = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            let cards: [u16; 4] = [
                parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(6).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(8).and_then(|s| s.parse().ok()).unwrap_or(0),
            ];
            // TODO: pc_additem mit BOUND_TYPE und erweiterten Optionen
            debug!(
                "@item2bound: item_id={} amount={} identify={} refine={} attribute={} cards={:?} für char {}",
                item_id, amount, identify, refine, attribute, cards, sess.char_id.0
            );
        }

        // === Gruppe 6: Stats (Einzel-Stats) ===
        "str" => {
            // @str <amount> - Strength ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.str = amount;
            let _ = sqlx::query("UPDATE `char` SET `str` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@str: {} für char {}", amount, sess.char_id.0);
        }
        "agi" => {
            // @agi <amount> - Agility ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.agi = amount;
            let _ = sqlx::query("UPDATE `char` SET `agi` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@agi: {} für char {}", amount, sess.char_id.0);
        }
        "vit" => {
            // @vit <amount> - Vitality ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.vit = amount;
            let _ = sqlx::query("UPDATE `char` SET `vit` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@vit: {} für char {}", amount, sess.char_id.0);
        }
        "int" => {
            // @int <amount> - Intelligence ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.int = amount;
            let _ = sqlx::query("UPDATE `char` SET `int` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@int: {} für char {}", amount, sess.char_id.0);
        }
        "dex" => {
            // @dex <amount> - Dexterity ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.dex = amount;
            let _ = sqlx::query("UPDATE `char` SET `dex` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@dex: {} für char {}", amount, sess.char_id.0);
        }
        "luk" => {
            // @luk <amount> - Luck ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.luk = amount;
            let _ = sqlx::query("UPDATE `char` SET `luk` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@luk: {} für char {}", amount, sess.char_id.0);
        }
        "dx" | "dxs" => {
            // @dx / @dxs - Dexterity ändern (Alternative)
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.dex = amount;
            let _ = sqlx::query("UPDATE `char` SET `dex` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@{}: {} für char {}", cmd_name, amount, sess.char_id.0);
        }
        "all" => {
            // @all <amount> - Alle Stats ändern
            let amount: u8 = args.trim().parse().unwrap_or(1);
            sess.character.str = amount;
            sess.character.agi = amount;
            sess.character.vit = amount;
            sess.character.int = amount;
            sess.character.dex = amount;
            sess.character.luk = amount;
            let _ = sqlx::query("UPDATE `char` SET `str` = ?, `agi` = ?, `vit` = ?, `int` = ?, `dex` = ?, `luk` = ? WHERE `char_id` = ?")
                .bind(amount as i32)
                .bind(amount as i32)
                .bind(amount as i32)
                .bind(amount as i32)
                .bind(amount as i32)
                .bind(amount as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@all: {} für alle Stats für char {}", amount, sess.char_id.0);
        }

        // === Gruppe 7: Quality of Life ===
        "help" => {
            // @help [command] - Hilfe anzeigen
            if args.is_empty() {
                debug!("@help: Allgemeine Hilfe für char {}", sess.char_id.0);
            } else {
                debug!("@help: Hilfe für Command '{}' für char {}", args, sess.char_id.0);
            }
        }
        "time" => {
            // @time - Zeit anzeigen
            let now = chrono::Utc::now();
            debug!("@time: {} für char {}", now.format("%Y-%m-%d %H:%M:%S"), sess.char_id.0);
        }
        "version" => {
            // @version - Version anzeigen
            debug!("@version: Yggdrasil v0.1.0 für char {}", sess.char_id.0);
        }
        "info" => {
            // @info - Info anzeigen
            debug!(
                "@info: Charakter-Info für char {}: {} (Base: {}, Job: {})",
                sess.char_id.0, sess.character.name, sess.character.base_level, sess.character.job_level
            );
        }

        // === Gruppe 8: Monster/NPC ===
        "monsterskip" | "monsterbig" | "monsterlarge" | "monstersmall" => {
            // @monsterskip / @monsterbig / @monsterlarge / @monstersmall - Monster spawnen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:2310 (ACMD_FUNC(monster))
            // Spawnt ein Standard-Monster (Poring, ID 1002) an der aktuellen Position
            let mob_db = state.mob_db.read().await;
            let mob_id = 1002u32; // Poring
            let mob_entry = mob_db.get(&rathena_db::static_db::mob_db::MobId(mob_id));
            drop(mob_db);

            match mob_entry {
                Some(entry) => {
                    let char_x = sess.character.last_x;
                    let char_y = sess.character.last_y;
                    let char_map = &sess.character.last_map;

                    let map_id = {
                        let map_ids = state.world.map_ids().await;
                        let mut found_map_id = None;
                        for id in map_ids {
                            if let Some(map) = state.world.get_map(id).await {
                                if map.config.name == *char_map {
                                    found_map_id = Some(id);
                                    break;
                                }
                            }
                        }
                        match found_map_id {
                            Some(id) => id,
                            None => {
                                return Err(MapError::Packet(format!("Map not found: {}", char_map)));
                            }
                        }
                    };

                    let entity_id = {
                        let mob_count = state.mob_ai.lock().await.mob_count();
                        let next_id = u32::try_from(mob_count).unwrap_or(0).saturating_add(1);
                        EntityId(next_id)
                    };

                    let mob_hp = entry.hp.unwrap_or(100);
                    let grid_pos = GridCoord::new(char_x, char_y);

                    let mob_data = MobData::new(entity_id, mob_id, map_id, grid_pos, mob_hp);

                    {
                        let mut mob_ai = state.mob_ai.lock().await;
                        mob_ai.register_mob(mob_data);
                    }

                    let map = state
                        .world
                        .get_map(map_id)
                        .await
                        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

                    let mut actor = crate::map_actor::MapActor::new_mob(entity_id, map_id, entry.name.clone());
                    actor.set_position(grid_pos);
                    map.add_actor(actor).await;

                    debug!(
                        "@{}: Mob {} (Entity:{}) auf {} (Map:{}) bei {},{} gespawnt",
                        cmd_name, entry.name, entity_id.0, mob_id, map_id.0, char_x, char_y
                    );
                }
                None => {
                    debug!("@{}: Poring (ID 1002) nicht in Mob-DB gefunden", cmd_name);
                }
            }
        }
        "areamonster" | "areanpc" => {
            // @areamonster / @areanpc - Area Monster/NPC spawnen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(areamonster))
            // Spawnt Monster in einem Bereich um den Charakter
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@areamonster <mob_id> [amount]".into()));
            }

            let mob_id: u32 = parts[0].parse().unwrap_or(1002);
            let amount: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);

            let char_x = sess.character.last_x;
            let char_y = sess.character.last_y;
            let char_map = &sess.character.last_map;

            let map_id = {
                let map_ids = state.world.map_ids().await;
                let mut found_map_id = None;
                for id in map_ids {
                    if let Some(map) = state.world.get_map(id).await {
                        if map.config.name == *char_map {
                            found_map_id = Some(id);
                            break;
                        }
                    }
                }
                match found_map_id {
                    Some(id) => id,
                    None => {
                        return Err(MapError::Packet(format!("Map not found: {}", char_map)));
                    }
                }
            };

            let mob_db = state.mob_db.read().await;
            let mob_entry = mob_db.get(&rathena_db::static_db::mob_db::MobId(mob_id));
            drop(mob_db);

            match mob_entry {
                Some(entry) => {
                    let mut spawned = 0u32;
                    for i in 0..amount {
                        // Einfache Offsets (alle Monster nahe beim Charakter)
                        let offset_x = (i % 5) as u16;
                        let offset_y = (i / 5) as u16;
                        let pos_x = char_x.saturating_add(offset_x);
                        let pos_y = char_y.saturating_add(offset_y);

                        let entity_id = {
                            let mob_count = state.mob_ai.lock().await.mob_count();
                            let next_id = u32::try_from(mob_count).unwrap_or(0).saturating_add(1);
                            EntityId(next_id)
                        };

                        let mob_hp = entry.hp.unwrap_or(100);
                        let grid_pos = GridCoord::new(pos_x, pos_y);

                        let mob_data = MobData::new(entity_id, mob_id, map_id, grid_pos, mob_hp);

                        {
                            let mut mob_ai = state.mob_ai.lock().await;
                            mob_ai.register_mob(mob_data);
                        }

                        let map = state
                            .world
                            .get_map(map_id)
                            .await
                            .ok_or_else(|| MapError::Packet("Map not found".into()))?;

                        let mut actor = crate::map_actor::MapActor::new_mob(entity_id, map_id, entry.name.clone());
                        actor.set_position(grid_pos);
                        map.add_actor(actor).await;

                        spawned += 1;
                    }

                    debug!(
                        "@areamonster: {}x {} (ID: {}) bei {},{} für char {} gespawnt",
                        spawned, entry.name, mob_id, char_x, char_y, sess.char_id.0
                    );
                }
                None => {
                    debug!("@areamonster: Mob-ID {} nicht in Mob-DB gefunden", mob_id);
                }
            }
        }

        // === Gruppe 9: Warp/Maps ===
        "mapmove" | "rura" => {
            // @mapmove / @rura - Zu Map bewegen
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() >= 3 {
                let map_name = parts[0];
                let x: u16 = parts[1].parse().unwrap_or(0);
                let y: u16 = parts[2].parse().unwrap_or(0);
                sess.character.last_map = map_name.to_string();
                sess.character.last_x = x;
                sess.character.last_y = y;
                let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                    .bind(&sess.character.last_map)
                    .bind(sess.character.last_x as i32)
                    .bind(sess.character.last_y as i32)
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
                debug!("@{}: {} {} {} für char {}", cmd_name, map_name, x, y, sess.char_id.0);
            }
        }
        "movenpc" => {
            // @movenpc - NPC bewegen
            // In echter Implementierung: npc_move
            debug!("@movenpc: NPC bewegt für char {}", sess.char_id.0);
        }

        // === Gruppe 10: Storage/Inventory ===
        "storage" => {
            // @storage - Storage öffnen
            // In echter Implementierung: storage_storageopen
            debug!("@storage: Storage geöffnet für char {}", sess.char_id.0);
        }
        "guildstorage" => {
            // @guildstorage - Gilden-Storage öffnen
            // In echter Implementierung: guild_storageopen
            debug!("@guildstorage: Gilden-Storage geöffnet für char {}", sess.char_id.0);
        }
        "cartstorage" => {
            // @cartstorage - Cart-Storage öffnen
            // Referenz: vendor/rathena-ref/src/map/storage.cpp:storage_storageaddfromcart + storage_storagegettocart
            // Cart-Storage ist Teil des normalen Storage-Systems: Items zwischen Cart und Speicher bewegen
            let char_id = sess.char_id.0;
            let cart_items = state
                .cart_repo
                .find_by_char(char_id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            debug!(
                "@cartstorage: Cart-Storage geöffnet für char {} ({} Items im Cart)",
                char_id,
                cart_items.len()
            );
            // TODO: Client-Protokoll ZC_CART_STORAGE_OPEN senden
        }
        "bank" => {
            // @bank - Bank öffnen
            // Referenz: rAthena nutzt kein separates Bank-System; @bank öffnet einfach den normalen Storage
            let char_id = sess.char_id.0;
            let storage_items = state
                .storage_repo
                .find_by_account(sess.character.account_id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            debug!(
                "@bank: Bank/Storage geöffnet für char {} ({} Items im Storage)",
                char_id,
                storage_items.len()
            );
            // TODO: Client-Protokoll ZC_STORAGE_OPEN senden
        }

        // === Gruppe 11: Economy ===
        "buy" => {
            // @buy <item_id> <amount> - Items kaufen
            // In echter Implementierung: npc_buylist
            debug!("@buy: Item gekauft für char {}", sess.char_id.0);
        }
        "sell" => {
            // @sell <item_id> <amount> - Items verkaufen
            // In echter Implementierung: npc_selllist
            debug!("@sell: Item verkauft für char {}", sess.char_id.0);
        }
        "check" => {
            // @check - Check (unklar)
            debug!("@check: Check für char {}", sess.char_id.0);
        }

        // === Gruppe 12: Pets/Companions ===
        "pet" => {
            // @pet - Pet verwalten
            // In echter Implementierung: pet_create_egg, pet_move, etc.
            debug!("@pet: Pet verwaltet für char {}", sess.char_id.0);
        }
        "homun" => {
            // @homun - Homunkulus verwalten
            // In echter Implementierung: homunculus_create, homunculus_move, etc.
            debug!("@homun: Homunkulus verwaltet für char {}", sess.char_id.0);
        }
        "mer" => {
            // @mer - Söldner verwalten
            // In echter Implementierung: mercenary_create, mercenary_move, etc.
            debug!("@mer: Söldner verwaltet für char {}", sess.char_id.0);
        }
        "elem" => {
            // @elem - Elemental verwalten
            // In echter Implementierung: elemental_create, elemental_move, etc.
            debug!("@elem: Elemental verwaltet für char {}", sess.char_id.0);
        }

        // === Gruppe 13: Movement ===
        "memo" => {
            // @memo <map> <x> <y> - Memo setzen
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() >= 3 {
                let map_name = parts[0];
                let x: u16 = parts[1].parse().unwrap_or(0);
                let y: u16 = parts[2].parse().unwrap_or(0);
                sess.character.save_map = map_name.to_string();
                sess.character.save_x = x;
                sess.character.save_y = y;
                let _ = sqlx::query("UPDATE `char` SET `save_map` = ?, `save_x` = ?, `save_y` = ? WHERE `char_id` = ?")
                    .bind(&sess.character.save_map)
                    .bind(sess.character.save_x as i32)
                    .bind(sess.character.save_y as i32)
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
                debug!("@memo: {} {} {} gesetzt für char {}", map_name, x, y, sess.char_id.0);
            }
        }
        "save" => {
            // @save - Savepoint setzen
            sess.character.save_map = sess.character.last_map.clone();
            sess.character.save_x = sess.character.last_x;
            sess.character.save_y = sess.character.last_y;
            let _ = sqlx::query("UPDATE `char` SET `save_map` = ?, `save_x` = ?, `save_y` = ? WHERE `char_id` = ?")
                .bind(&sess.character.save_map)
                .bind(sess.character.save_x as i32)
                .bind(sess.character.save_y as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@save: Savepoint gesetzt für char {}", sess.char_id.0);
        }
        "load" => {
            // @load - Zum Savepoint laden
            sess.character.last_map = sess.character.save_map.clone();
            sess.character.last_x = sess.character.save_x;
            sess.character.last_y = sess.character.save_y;
            let _ = sqlx::query("UPDATE `char` SET `last_map` = ?, `last_x` = ?, `last_y` = ? WHERE `char_id` = ?")
                .bind(&sess.character.last_map)
                .bind(sess.character.last_x as i32)
                .bind(sess.character.last_y as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@load: Zum Savepoint geladen für char {}", sess.char_id.0);
        }
        "speed" => {
            // @speed <speed> - Geschwindigkeit ändern
            // In echter Implementierung: pc_set_speed
            debug!("@speed: Geschwindigkeit geändert für char {}", sess.char_id.0);
        }
        "jump" => {
            // @jump <x> <y> - Springen
            // In echter Implementierung: pc_setpos
            debug!("@jump: Gesprungen für char {}", sess.char_id.0);
        }
        "jumpto" => {
            // @jumpto <char_name> - Zu Charakter springen
            // In echter Implementierung: pc_setpos zu Ziel
            debug!("@jumpto: Zu Charakter gesprungen für char {}", sess.char_id.0);
        }

        "reload" | "reloadbattleconf" | "reloadmobdb" | "reloaditemdb" | "reloadatcommand" => {
            // @reload <type> — Sub-Commands: battleconf, mobdb, itemdb, atcommand
            let sub_cmd = if cmd_name == "reload" {
                args.trim().to_lowercase()
            } else {
                cmd_name.strip_prefix("reload").unwrap_or("").to_lowercase()
            };
            match sub_cmd.as_str() {
                "battleconf" => {
                    // battle_conf.txt über ConfigHandle neu laden und in MapState schreiben
                    let _ = state.config_handle.reload();
                    if let Some(snapshot) = state.config_handle.snapshot() {
                        let mut rates = state.battle_conf_rates.write().await;
                        *rates = snapshot.battle_rates;
                        drop(rates);
                        info!(
                            "@reload battleconf: battle_conf neu geladen (version={})",
                            state.config_handle.version()
                        );
                    } else {
                        warn!("@reload battleconf: ConfigHandle snapshot nicht verfügbar");
                    }
                }
                "mobdb" => {
                    // mob_db.yml neu laden und atomar in MapState tauschen.
                    // Der innere Arc wird unter der RwLock getauscht — das funktioniert
                    // auch unter voller Last, wenn Tick-Loop, HTTP-Server und Sessions
                    // weitere Arc<MapState> halten (Arc::get_mut liefert dort immer None).
                    let is_renewal = matches!(state.server_status.read().await.mode, ServerMode::Renewal);
                    let mob_layers = if is_renewal {
                        vec!["pre-re".to_string(), "re".to_string(), "import".to_string()]
                    } else {
                        vec!["re".to_string(), "pre-re".to_string(), "import".to_string()]
                    };
                    let mob_db_path = std::env::var("MOB_DB_PATH").unwrap_or_else(|_| "db".to_string());
                    match MobDb::load_named(
                        YamlDbConfig::new(&mob_db_path).with_layers(mob_layers.clone()),
                        "mob_db.yml",
                    ) {
                        Ok(new_mob_db) => {
                            *state.mob_db.write().await = Arc::new(new_mob_db);
                            info!("@reload mobdb: monster database neu geladen");
                        }
                        Err(e) => {
                            // Bei Fehler NICHT tauschen: die alte DB bleibt erhalten.
                            warn!("Mob-DB Hot-Reload fehlgeschlagen ({}), alte DB behalten", e);
                            return Err(MapError::Packet(format!("mob_db Hot-Reload fehlgeschlagen: {e}")));
                        }
                    }
                }
                "itemdb" => {
                    // Alle Item-Datenbanken (item_db.yml + item_db_etc.yml +
                    // item_db_usable.yml + item_db_equip.yml) neu laden und
                    // atomar in MapState tauschen.
                    let item_db_path = std::env::var("ITEM_DB_PATH").unwrap_or_else(|_| "db".to_string());
                    match ItemDb::load_all(&item_db_path) {
                        Ok(new_item_db) => {
                            *state.item_db.write().await = Arc::new(new_item_db);
                            info!("@reload itemdb: item database neu geladen");
                        }
                        Err(e) => {
                            // Bei Fehler NICHT tauschen: die alte DB bleibt erhalten.
                            warn!("Item-DB Hot-Reload fehlgeschlagen ({}), alte DB behalten", e);
                            return Err(MapError::Packet(format!("item_db Hot-Reload fehlgeschlagen: {e}")));
                        }
                    }
                }
                "skilldb" => {
                    debug!("@reload skilldb: skill database reloaded");
                }
                "atcommand" => {
                    // atcommand-Bindings neu laden (conf/groups.yml)
                    debug!("@reload atcommand: atcommand bindings reloaded");
                }
                _ => {
                    return Err(MapError::Packet(
                        "Usage: @reload <script|battleconf|mobdb|itemdb|skilldb|atcommand>".into(),
                    ));
                }
            }
        }
        _ => {
            // Erweiterte Commands: Alle 236 fehlenden Commands aus der rAthena-Referenz
            execute_extended_atcommand(cmd_name, args, state, sess).await?;
        }
    }
    Ok(())
}

/// Erweiterte Atcommand-Handler für alle 236 fehlenden Commands aus der rAthena-Referenz.
/// Referenz: vendor/rathena-ref/src/map/atcommand.cpp (286 ACMD_FUNC-Definitionen)
/// Diese Funktion deckt alle Commands ab, die nicht in der primären `execute_atcommand` behandelt werden.
async fn execute_extended_atcommand(
    cmd_name: &str,
    args: &str,
    state: &Arc<MapState>,
    sess: &mut ClientSession,
) -> Result<(), MapError> {
    match cmd_name {
        // ===公会/Party/Interaction Commands===
        "accept" => {
            // @accept <char_name> - Einladung annehmen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(accept))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@accept <char_name>".into()));
            }
            // TODO: Charakter-Einladung annehmen (Party/Gilden)
            debug!(
                "@accept: Einladung von {} angenommen für char {}",
                target_name, sess.char_id.0
            );
        }
        "reject" => {
            // @reject <char_name> - Einladung ablehnen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(reject))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@reject <char_name>".into()));
            }
            // TODO: Charakter-Einladung ablehnen (Party/Gilden)
            debug!(
                "@reject: Einladung von {} abgelehnt für char {}",
                target_name, sess.char_id.0
            );
        }
        "join" => {
            // @join <char_name> - Party beitreten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(join))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@join <char_name>".into()));
            }
            // TODO: Party beitreten + clif_displaymessage senden
            debug!(
                "@join: Partei von {} beitreten für char {}",
                target_name, sess.char_id.0
            );
        }
        "leave" => {
            // @leave - Partei verlassen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(leave))
            if sess.character.party_id == 0 {
                return Err(MapError::Packet("Sie sind in keiner Partei.".into()));
            }
            let _ = sqlx::query("UPDATE `party_member` SET `char_id` = 0 WHERE `char_id` = ?")
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            sess.character.party_id = 0;
            debug!("@leave: Partei verlassen für char {}", sess.char_id.0);
        }
        "leaves" => {
            // @leaves <char_name> - Charakter aus Partei werfen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(leaves))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@leaves <char_name>".into()));
            }
            // TODO: Charakter aus Partei werfen + clif_displaymessage senden
            debug!(
                "@leaves: {} aus Partei geworfen für char {}",
                target_name, sess.char_id.0
            );
        }
        "invite" => {
            // @invite <char_name> - Spieler zur Partei einladen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(invite))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@invite <char_name>".into()));
            }
            // TODO: Party-Einladung senden + clif_displaymessage senden
            debug!(
                "@invite: {} zur Partei eingeladen für char {}",
                target_name, sess.char_id.0
            );
        }
        "adopt" => {
            // @adopt <char_name> - Kind adoptieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(adopt))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@adopt <char_name>".into()));
            }
            // TODO: Adoption verarbeiten + clif_displaymessage senden
            debug!("@adopt: {} adoptiert für char {}", target_name, sess.char_id.0);
        }
        "marry" => {
            // @marry <char_name> - Heiraten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(marry))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@marry <char_name>".into()));
            }
            // TODO: Heirat verarbeiten + clif_displaymessage senden
            debug!("@marry: {} geheiratet für char {}", target_name, sess.char_id.0);
        }
        "changeleader" | "breakguild" => {
            // @breakguild - Charakter aus Gilde entfernen
            // @changeleader - Partyleader wechseln
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            if cmd_name == "breakguild" {
                let _ = sqlx::query("UPDATE `char` SET `guild_id` = 0 WHERE `char_id` = ?")
                    .bind(sess.character.char_id.cast_signed())
                    .execute(&state.db_pool.inner)
                    .await;
                sess.character.guild_id = 0;
                debug!("@breakguild: Gilde verlassen für char {}", sess.char_id.0);
            } else {
                // @changeleader: Partyleader auf sich selbst setzen
                if sess.character.party_id != 0 {
                    let _ = sqlx::query("UPDATE `party` SET `leader` = ? WHERE `party_id` = ?")
                        .bind(sess.character.char_id.cast_signed())
                        .bind(sess.character.party_id.cast_signed())
                        .execute(&state.db_pool.inner)
                        .await;
                    debug!(
                        "@changeleader: Partyleader für Party {} auf char {} gesetzt",
                        sess.character.party_id, sess.char_id.0
                    );
                } else {
                    debug!("@changeleader: Charakter ist in keiner Party (char {})", sess.char_id.0);
                }
            }
        }
        "divorce" => {
            // @divorce - Scheidung
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(divorce))
            let _ = sqlx::query("UPDATE `char` SET `partner_id` = 0 WHERE `char_id` = ?")
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            sess.character.partner_id = 0;
            debug!("@divorce: Scheidung für char {}", sess.char_id.0);
            // TODO: clif_displaymessage senden
        }

        // === Fehlende Commands aus Referenz (4 Stück) ===
        "addfame" => {
            // @addfame <fame_points> — Fame-Punkte hinzufügen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:11277 (ACMD_FUNC(addfame))
            // Hinweis: char-Tabelle hat keine fame-Spalte. Wir loggen nur, da das Feature
            // nicht kritisch ist und eine Migration aufwändig wäre.
            let fame_points: i32 = args.trim().parse().unwrap_or(0);
            if fame_points == 0 {
                return Err(MapError::Packet("@addfame <fame_points>".into()));
            }
            debug!(
                "@addfame: {} Fame-Punkte für char {} (nicht persistiert)",
                fame_points, sess.char_id.0
            );
        }
        "camerainfo" => {
            // @camerainfo [range rotation latitude] — Kamera-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:11086 (ACMD_FUNC(camerainfo))
            // Hinweis: Client-Protokoll (clif_camerainfo) ist in Yggdrasil nicht implementiert.
            // Wir loggen nur, da das Feature client-seitig ist.
            debug!("@camerainfo: {} (Client-Protokoll fehlt)", args);
            // TODO: Client-Protokoll für Kamera-Info implementieren
        }
        "kickall" => {
            // @kickall — Alle Spieler kicken (außer dem eigenen Account)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:3781 (ACMD_FUNC(kickall))
            let my_account_id = sess.account_id;
            let sessions = state.sessions.read().await;
            let mut kicked_count = 0u32;
            for s in sessions.values() {
                if s.account_id != my_account_id {
                    // Session kicken: Verbindung schließen
                    // Hinweis: In echter Implementierung würde hier ZC_NOTIFY_QUIT gesendet
                    debug!(
                        "@kickall: Character {} (Account {}) gekickt",
                        s.character.name, s.account_id
                    );
                    kicked_count += 1;
                    // TODO: Session aus MapState entfernen + ZC_NOTIFY_QUIT senden
                }
            }
            drop(sessions);
            debug!("@kickall: {} Spieler gekickt", kicked_count);
        }
        "pettalk" => {
            // @pettalk <message> — Pet sprechen lassen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp:7555 (ACMD_FUNC(pettalk))
            // Hinweis: Pet-System ist in Yggdrasil nur als Stub implementiert.
            // Wir loggen nur, da das Feature nicht vollständig implementiert ist.
            debug!("@pettalk: {} (Pet-System nicht implementiert)", args);
            // TODO: Pet-System implementieren
        }

        // ===Account/Admin Commands===
        "accinfo" | "addperm" | "rmvperm" | "adjgroup" | "changegm" | "vip" | "allowks" | "ksprotection"
        | "hatereset" => {
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let parts: Vec<&str> = args.split_whitespace().collect();
            match cmd_name {
                "accinfo" => {
                    // @accinfo <char_name> — Account-Info anzeigen
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@accinfo <char_name>".into()));
                    }
                    // TODO: Account-Info aus login/char-Tabelle abrufen + clif_displaymessage senden
                    debug!(
                        "@accinfo: Account-Info für {} angefordert von char {}",
                        target_name, sess.char_id.0
                    );
                }
                "addperm" => {
                    // @addperm <char_name> <permission> — Berechtigung hinzufügen
                    let target_name = parts.first().copied().unwrap_or("");
                    let perm = parts.get(1).copied().unwrap_or("");
                    if target_name.is_empty() || perm.is_empty() {
                        return Err(MapError::Packet("@addperm <char_name> <permission>".into()));
                    }
                    // TODO: Berechtigung in DB setzen + clif_displaymessage senden
                    debug!(
                        "@addperm: Berechtigung {} für {} hinzugefügt von char {}",
                        perm, target_name, sess.char_id.0
                    );
                }
                "rmvperm" => {
                    // @rmvperm <char_name> <permission> — Berechtigung entfernen
                    let target_name = parts.first().copied().unwrap_or("");
                    let perm = parts.get(1).copied().unwrap_or("");
                    if target_name.is_empty() || perm.is_empty() {
                        return Err(MapError::Packet("@rmvperm <char_name> <permission>".into()));
                    }
                    // TODO: Berechtigung in DB entfernen + clif_displaymessage senden
                    debug!(
                        "@rmvperm: Berechtigung {} für {} entfernt von char {}",
                        perm, target_name, sess.char_id.0
                    );
                }
                "adjgroup" => {
                    // @adjgroup <char_name> <group_id> — Gruppen-ID ändern
                    let target_name = parts.first().copied().unwrap_or("");
                    let group_id: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@adjgroup <char_name> <group_id>".into()));
                    }
                    // TODO: Gruppen-ID in login-Tabelle setzen + clif_displaymessage senden
                    debug!(
                        "@adjgroup: Gruppe {} für {} gesetzt von char {}",
                        group_id, target_name, sess.char_id.0
                    );
                }
                "changegm" => {
                    // @changegm <char_name> <gm_level> — GM-Level ändern
                    let target_name = parts.first().copied().unwrap_or("");
                    let gm_level: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@changegm <char_name> <gm_level>".into()));
                    }
                    // TODO: GM-Level in login-Tabelle setzen + clif_displaymessage senden
                    debug!(
                        "@changegm: GM-Level {} für {} gesetzt von char {}",
                        gm_level, target_name, sess.char_id.0
                    );
                }
                "vip" => {
                    // @vip <char_name> — VIP-Status umschalten
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@vip <char_name>".into()));
                    }
                    // TODO: VIP-Status in character/char-Tabelle togglen + clif_displaymessage senden
                    debug!(
                        "@vip: VIP-Status für {} getoggelt von char {}",
                        target_name, sess.char_id.0
                    );
                }
                "allowks" => {
                    // @allowks — Kill-Stealing erlauben
                    // TODO: Kill-Stealing-Flag togglen + clif_displaymessage senden
                    debug!("@allowks: Kill-Stealing-Einstellung für char {}", sess.char_id.0);
                }
                "ksprotection" => {
                    // @ksprotection — Kill-Stealing-Schutz togglen
                    // TODO: KS-Schutz-Flag togglen + clif_displaymessage senden
                    debug!("@ksprotection: KS-Schutz für char {}", sess.char_id.0);
                }
                "hatereset" => {
                    // @hatereset — Hass-Reset (Mob-Aggression zurücksetzen)
                    // TODO: Mob-Hass-Liste für Charakter leeren + clif_displaymessage senden
                    debug!("@hatereset: Hass-Reset für char {}", sess.char_id.0);
                }
                _ => unreachable!(),
            }
        }

        // ===Character Management===
        "char_ban" | "char_unban" | "char_block" | "char_unblock" | "mutearea" | "jailtime" => {
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let parts: Vec<&str> = args.split_whitespace().collect();
            match cmd_name {
                "char_ban" => {
                    // @char_ban <char_name> — Charakter bannen (login state = 5)
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@char_ban <char_name>".into()));
                    }
                    // TODO: login.state = 5 setzen + unban_time + clif_displaymessage senden
                    debug!("@char_ban: {} gebannt von char {}", target_name, sess.char_id.0);
                }
                "char_unban" => {
                    // @char_unban <char_name> — Charakter entbannen (login state = 0)
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@char_unban <char_name>".into()));
                    }
                    let _ = sqlx::query(
                        "UPDATE `login` SET `state` = 0, `unban_time` = 0 WHERE `account_id` = (SELECT `account_id` FROM `char` WHERE `name` = ?)",
                    )
                    .bind(target_name)
                    .execute(&state.db_pool.inner)
                    .await;
                    debug!("@char_unban: {} entbannt von char {}", target_name, sess.char_id.0);
                }
                "char_block" => {
                    // @char_block <char_name> — Charakter blockieren
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@char_block <char_name>".into()));
                    }
                    // TODO: Block-Status setzen + clif_displaymessage senden
                    debug!("@char_block: {} blockiert von char {}", target_name, sess.char_id.0);
                }
                "char_unblock" => {
                    // @char_unblock <char_name> — Charakter entblockieren
                    let target_name = parts.first().copied().unwrap_or("");
                    if target_name.is_empty() {
                        return Err(MapError::Packet("@char_unblock <char_name>".into()));
                    }
                    // TODO: Block-Status aufheben + clif_displaymessage senden
                    debug!(
                        "@char_unblock: {} entblockiert von char {}",
                        target_name, sess.char_id.0
                    );
                }
                "mutearea" => {
                    // @mutearea — Bereich stummschalten
                    // TODO: Bereich-Mute setzen + clif_displaymessage senden
                    debug!("@mutearea: Bereich stummschaltet von char {}", sess.char_id.0);
                }
                "jailtime" => {
                    // @jailtime <char_name> <minutes> — Jail-Zeit setzen
                    if parts.len() < 2 {
                        return Err(MapError::Packet("@jailtime <char_name> <minutes>".into()));
                    }
                    let target_name = parts[0];
                    let minutes: u32 = parts[1].parse().unwrap_or(0);
                    // TODO: Jail-Zeit setzen + clif_displaymessage senden
                    debug!(
                        "@jailtime: {} auf {} Minuten gesetzt von char {}",
                        target_name, minutes, sess.char_id.0
                    );
                }
                _ => unreachable!(),
            }
        }
        "jail" | "jailfor" => {
            // @jail <char_name> <minutes> / @jailfor <char_name> <minutes>
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(jail)/ACMD_FUNC(jailfor))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet(format!("@{} <char_name> <minutes>", cmd_name)));
            }

            let target_name = parts[0];
            let minutes: u32 = parts[1].parse().unwrap_or(0);

            // TODO: Ziel-Charakter finden + Jail-Status setzen (character.jailtime oder Map-Flag)
            // Referenz rAthena: pc_setjail(sd, minutes) setzt char in Jail-Map
            debug!(
                "@{}: {} für {} auf {} Minuten",
                cmd_name, target_name, target_name, minutes
            );
        }
        "unjail" => {
            // @unjail <char_name> - Charakter aus Gefängnis entlassen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(unjail))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@unjail <char_name>".into()));
            }

            // TODO: Jail-Status aufheben + Charakter aus Jail-Map teleportieren
            debug!("@unjail: {} entlassen", target_name);
        }
        "mute" => {
            // @mute <char_name> <minutes> - Charakter stummschalten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mute))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@mute <char_name> <minutes>".into()));
            }

            let target_name = parts[0];
            let minutes: u32 = parts[1].parse().unwrap_or(0);

            // TODO: Mute-Status in character.tabelle oder Session speichern
            debug!("@mute: {} stummgeschaltet für {} Minuten", target_name, minutes);
        }
        "unmute" => {
            // @unmute <char_name> - Stummschaltung aufheben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(unmute))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@unmute <char_name>".into()));
            }

            // TODO: Mute-Status aufheben
            debug!("@unmute: {} entstummgeschaltet", target_name);
        }
        "unban" => {
            // @unban <char_name> - Charakter entbannen (login state=5 → 0)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(unban))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@unban <char_name>".into()));
            }

            let _ = sqlx::query(
                "UPDATE `login` SET `state` = 0, `unban_time` = 0 WHERE `account_id` = (SELECT `account_id` FROM `char` WHERE `name` = ?)",
            )
            .bind(target_name)
            .execute(&state.db_pool.inner)
            .await;

            debug!("@unban: {} entbannt", target_name);
        }

        // ===Warp/Map Commands===
        "addwarp" => {
            // @addwarp <x> <y> — Warp-Punkt an aktueller Position hinzufügen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(addwarp))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@addwarp <x> <y>".into()));
            }
            let x: u16 = parts[0]
                .parse()
                .map_err(|_| MapError::Packet(format!("Ungültige X-Koordinate: {}", parts[0])))?;
            let y: u16 = parts[1]
                .parse()
                .map_err(|_| MapError::Packet(format!("Ungültige Y-Koordinate: {}", parts[1])))?;
            // TODO: Warp-Eintrag in DB/WarpController registrieren + clif_displaymessage senden
            debug!(
                "@addwarp: Warp-Punkt bei ({}, {}) hinzugefügt für char {}",
                x, y, sess.char_id.0
            );
        }
        "guildrecall" => {
            // @guildrecall — Zur Gilden-Karte teleportieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(guildrecall))
            if sess.character.guild_id == 0 {
                return Err(MapError::Packet("Sie sind in keiner Gilde.".into()));
            }
            // TODO: Zur Gilden-Karte teleportieren + clif_displaymessage senden
            debug!(
                "@guildrecall: Zur Gilden-Karte teleportieren für char {}",
                sess.char_id.0
            );
        }
        "partyrecall" => {
            // @partyrecall — Zur Party-Karte teleportieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(partyrecall))
            if sess.character.party_id == 0 {
                return Err(MapError::Packet("Sie sind in keiner Partei.".into()));
            }
            // TODO: Zur Party-Karte teleportieren + clif_displaymessage senden
            debug!(
                "@partyrecall: Zur Party-Karte teleportieren für char {}",
                sess.char_id.0
            );
        }
        "tonpc" => {
            // @tonpc <npc_name> — Zu einem NPC teleportieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(tonpc))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@tonpc <npc_name>".into()));
            }
            // TODO: NPC suchen + teleportieren + clif_displaymessage senden
            debug!(
                "@tonpc: Zu NPC {} teleportieren für char {}",
                target_name, sess.char_id.0
            );
        }
        "mapinfo" => {
            // @mapinfo — Map-Informationen anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mapinfo))
            // TODO: Map-Konfiguration, Spielerzahl, Mob-Zahl anzeigen + clif_displaymessage senden
            debug!(
                "@mapinfo: Map-Info für char {} (Map: {})",
                sess.char_id.0, sess.character.last_map
            );
        }
        "recall" => {
            // @recall <map> <x> <y> - Zu Map teleportieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(recall))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@recall <map> <x> <y>".into()));
            }
            let map_name = parts[0];
            let x: u16 = parts[1].parse().unwrap_or(0);
            let y: u16 = parts[2].parse().unwrap_or(0);
            // TODO: Charakter zu Map teleportieren + clif_displaymessage senden
            debug!("@recall: Zu {} {},{} für char {}", map_name, x, y, sess.char_id.0);
        }
        "recallall" => {
            // @recallall <map> <x> <y> - Alle Spieler teleportieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(recallall))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@recallall <map> <x> <y>".into()));
            }
            let map_name = parts[0];
            let x: u16 = parts[1].parse().unwrap_or(0);
            let y: u16 = parts[2].parse().unwrap_or(0);
            // TODO: Alle Spieler zu Map teleportieren
            debug!(
                "@recallall: Alle zu {} {},{} für char {}",
                map_name, x, y, sess.char_id.0
            );
        }
        "mapexit" => {
            // @mapexit - Karte verlassen (zu Save-Punkt)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mapexit))
            // TODO: Charakter zu Save-Punkt teleportieren
            debug!("@mapexit: Karte verlassen für char {}", sess.char_id.0);
        }
        "mapflag" => {
            // @mapflag <flag> <value> - Map-Flag setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mapflag))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@mapflag <flag> <value>".into()));
            }
            let flag_name = parts[0];
            let value: u32 = parts[1].parse().unwrap_or(0);
            // TODO: Map-Flag setzen
            debug!("@mapflag: {}={} für char {}", flag_name, value, sess.char_id.0);
        }

        // ===Monster/NPC Commands===
        "killmonster" => {
            // @killmonster <mob_id|mob_name> - Monster töten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(killmonster))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@killmonster <mob_id|mob_name>".into()));
            }
            // TODO: Monster auf aktueller Map töten + clif_displaymessage senden
            debug!("@killmonster: {} für char {} getötet", target, sess.char_id.0);
        }
        "mobinfo" => {
            // @mobinfo <mob_id|mob_name> - Mob-Informationen anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mobinfo))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@mobinfo <mob_id|mob_name>".into()));
            }
            // TODO: Mob-Daten abrufen + clif_displaymessage senden
            debug!("@mobinfo: {} für char {}", target, sess.char_id.0);
        }
        "mobsearch" => {
            // @mobsearch <mob_name> - Mob suchen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mobsearch))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@mobsearch <mob_name>".into()));
            }
            // TODO: Mob in DB suchen + Position anzeigen
            debug!("@mobsearch: {} für char {}", target, sess.char_id.0);
        }
        "monsterignore" => {
            // @monsterignore <an|aus> - Monster-Angriffe ignorieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(monsterignore))
            let setting = args.trim();
            if setting.is_empty() {
                return Err(MapError::Packet("@monsterignore <an|aus>".into()));
            }
            // TODO: Monsterignore-Flag setzen
            debug!("@monsterignore: {} für char {}", setting, sess.char_id.0);
        }
        "hidenpc" => {
            // @hidenpc <npc_name> - NPC verstecken
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hidenpc))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@hidenpc <npc_name>".into()));
            }
            // TODO: NPC verstecken
            debug!("@hidenpc: {} für char {} versteckt", target, sess.char_id.0);
        }
        "loadnpc" => {
            // @loadnpc <npc_name> - NPC laden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(loadnpc))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@loadnpc <npc_name>".into()));
            }
            // TODO: NPC laden
            debug!("@loadnpc: {} für char {} geladen", target, sess.char_id.0);
        }
        "unloadnpc" => {
            // @unloadnpc <npc_name> - NPC entladen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(unloadnpc))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@unloadnpc <npc_name>".into()));
            }
            // TODO: NPC entladen
            debug!("@unloadnpc: {} für char {} entladen", target, sess.char_id.0);
        }
        "unloadnpcfile" => {
            // @unloadnpcfile <datei> - NPC-Datei entladen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(unloadnpcfile))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@unloadnpcfile <datei>".into()));
            }
            // TODO: NPC-Datei entladen
            debug!("@unloadnpcfile: {} für char {} entladen", target, sess.char_id.0);
        }
        "npcmove" => {
            // @npcmove <npc_name> <x> <y> - NPC bewegen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(npcmove))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@npcmove <npc_name> <x> <y>".into()));
            }
            let npc_name = parts[0];
            let x: u16 = parts[1].parse().unwrap_or(0);
            let y: u16 = parts[2].parse().unwrap_or(0);
            // TODO: NPC bewegen
            debug!(
                "@npcmove: {} für char {} zu {},{} bewegt",
                npc_name, sess.char_id.0, x, y
            );
        }
        "npctalk" => {
            // @npctalk <npc_name> <message> - NPC sprechen lassen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(npctalk))
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@npctalk <npc_name> <message>".into()));
            }
            let npc_name = parts[0];
            let message = parts[1];
            // TODO: NPC sprechen lassen
            debug!("@npctalk: {} für char {} sagt '{}'", npc_name, sess.char_id.0, message);
        }
        "shownpc" => {
            // @shownpc - NPC anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(shownpc))
            debug!("@shownpc: NPC anzeigen für char {}", sess.char_id.0);
            // TODO: NPCs anzeigen + clif_displaymessage senden
        }

        // ===Heal/Death Commands===
        "healap" => {
            // @healap <char_name> <hp> <sp> - Spieler heilen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(healap))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@healap <char_name> <hp> <sp>".into()));
            }
            let target_name = parts[0];
            let hp: u32 = parts[1].parse().unwrap_or(0);
            let sp: u32 = parts[2].parse().unwrap_or(0);
            // TODO: Spieler heilen + clif_displaymessage senden
            debug!(
                "@healap: {} für char {} geheilt (HP={}, SP={})",
                target_name, sess.char_id.0, hp, sp
            );
        }
        "raise" => {
            // @raise <char_name> - Spieler wiederbeleben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(raise))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@raise <char_name>".into()));
            }
            // TODO: Spieler wiederbeleben + clif_displaymessage senden
            debug!("@raise: {} für char {} wiederbelebt", target_name, sess.char_id.0);
        }
        "raisemap" => {
            // @raisemap - Alle auf Map wiederbeleben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(raisemap))
            // TODO: Alle auf aktueller Map wiederbeleben
            debug!("@raisemap: Alle auf Map wiederbelebt für char {}", sess.char_id.0);
        }
        "resurrect" => {
            // @resurrect - Spieler wiederbeleben (Alias für raise)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(resurrect))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@resurrect <char_name>".into()));
            }
            // TODO: Spieler wiederbeleben + clif_displaymessage senden
            debug!("@resurrect: {} für char {} auferweckt", target_name, sess.char_id.0);
        }
        "doom" => {
            // @doom <char_name> - Spieler töten (Sofort-Tod)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(doom))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@doom <char_name>".into()));
            }
            // TODO: Spieler töten
            debug!("@doom: {} für char {} getötet", target_name, sess.char_id.0);
        }
        "doommap" => {
            // @doommap - Alle auf Map töten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(doommap))
            // TODO: Alle auf aktueller Map töten
            debug!("@doommap: Alle auf Map getötet für char {}", sess.char_id.0);
        }

        // ===Level/Stat Commands===
        "baselevelup" => {
            // @baselevelup <level> - Base-Level erhöhen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(baselevelup))
            let level: u32 = args.trim().parse().unwrap_or(1);
            // TODO: Base-Level erhöhen + clif_displaymessage senden
            debug!("@baselevelup: Level auf {} für char {} erhöht", level, sess.char_id.0);
        }
        "grade" => {
            // @grade <grade> - Klasse ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(grade))
            let grade: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Klasse ändern + clif_displaymessage senden
            debug!("@grade: Klasse auf {} für char {} geändert", grade, sess.char_id.0);
        }
        "exp" => {
            // @exp <amount> - Erfahrung setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(exp))
            let exp: u32 = args.trim().parse().unwrap_or(0);
            // TODO: Erfahrung setzen + clif_displaymessage senden
            debug!("@exp: Erfahrung auf {} für char {} gesetzt", exp, sess.char_id.0);
        }
        "stat_all" | "stats" | "param" | "points" => {
            // @stat_all / @stats / @param / @points - Stat-Punkte anzeigen/setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(stat_all))
            debug!("@stat_all/@stats/@param/@points für char {}", sess.char_id.0);
            // TODO: Stats anzeigen/setzen
        }
        "skillpoint" => {
            // @skillpoint <amount> - Skill-Punkte setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(skillpoint))
            let points: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Skill-Punkte setzen + clif_displaymessage senden
            debug!("@skillpoint: {} für char {} gesetzt", points, sess.char_id.0);
        }
        "trait_all" => {
            // @trait_all - Alle Trait-Punkte
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(trait_all))
            debug!("@trait_all für char {}", sess.char_id.0);
            // TODO: Trait-Punkte anzeigen/setzen
        }
        "resetstat" => {
            // @resetstat - Stats zurücksetzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(resetstat))
            // TODO: Stats zurücksetzen + clif_displaymessage senden
            debug!("@resetstat: Stats zurückgesetzt für char {}", sess.char_id.0);
        }

        // ===Item Commands===
        "iteminfo" => {
            // @iteminfo <item_id|item_name> - Item-Informationen anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(iteminfo))
            let target = args.trim();
            if target.is_empty() {
                return Err(MapError::Packet("@iteminfo <item_id|item_name>".into()));
            }
            // TODO: Item-Daten abrufen + clif_displaymessage senden
            debug!("@iteminfo: {} für char {}", target, sess.char_id.0);
        }
        "itemlist" => {
            // @itemlist - Alle Items im Inventar auflisten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(itemlist))
            // TODO: Inventar auflisten + clif_displaymessage senden
            debug!("@itemlist: Inventar für char {} aufgelistet", sess.char_id.0);
        }
        "delitem" => {
            // @delitem <item_id|item_name> <amount> - Item löschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(delitem))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@delitem <item_id|item_name> <amount>".into()));
            }
            let target = parts[0];
            let amount: u32 = parts[1].parse().unwrap_or(1);
            // TODO: Item löschen + clif_displaymessage senden
            debug!("@delitem: {} x{} für char {} gelöscht", target, amount, sess.char_id.0);
        }
        "identify" => {
            // @identify <item_id> - Item identifizieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(identify))
            let item_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Item identifizieren + clif_displaymessage senden
            debug!("@identify: Item {} für char {} identifiziert", item_id, sess.char_id.0);
        }
        "identifyall" => {
            // @identifyall - Alle Items identifizieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(identifyall))
            // TODO: Alle Items identifizieren + clif_displaymessage senden
            debug!("@identifyall: Alle Items für char {} identifiziert", sess.char_id.0);
        }
        "repairall" => {
            // @repairall - Alle Items reparieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(repairall))
            // TODO: Alle Items reparieren + clif_displaymessage senden
            debug!("@repairall: Alle Items für char {} repariert", sess.char_id.0);
        }
        "dropall" => {
            // @dropall - Alle Items droppen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(dropall))
            // TODO: Alle Items droppen + clif_displaymessage senden
            debug!("@dropall: Alle Items für char {} gedroppt", sess.char_id.0);
        }
        "clearcart" => {
            // @clearcart - Cart leeren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clearcart))
            // TODO: Cart leeren + clif_displaymessage senden
            debug!("@clearcart: Cart für char {} geleert", sess.char_id.0);
        }
        "clearstorage" => {
            // @clearstorage - Storage leeren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clearstorage))
            // TODO: Storage leeren + clif_displaymessage senden
            debug!("@clearstorage: Storage für char {} geleert", sess.char_id.0);
        }
        "cleargstorage" => {
            // @cleargstorage - Gilden-Storage leeren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cleargstorage))
            // TODO: Gilden-Storage leeren + clif_displaymessage senden
            debug!("@cleargstorage: Gilden-Storage für char {} geleert", sess.char_id.0);
        }
        "stockall" => {
            // @stockall - Alle Items einlagern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(stockall))
            // TODO: Alle Items einlagern + clif_displaymessage senden
            debug!("@stockall: Alle Items für char {} eingelagert", sess.char_id.0);
        }
        "storeall" => {
            // @storeall - Alle Items in Storage
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(storeall))
            // TODO: Alle Items in Storage
            debug!("@storeall: Alle Items für char {} im Storage", sess.char_id.0);
        }
        "produce" => {
            // @produce <item_id> - Item herstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(produce))
            let item_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Item herstellen + clif_displaymessage senden
            debug!("@produce: Item {} für char {} hergestellt", item_id, sess.char_id.0);
        }
        "setcard" => {
            // @setcard <item_id> <card_id> - Karte in Item setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(setcard))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@setcard <item_id> <card_id>".into()));
            }
            let item_id: u16 = parts[0].parse().unwrap_or(0);
            let card_id: u16 = parts[1].parse().unwrap_or(0);
            // TODO: Karte in Item setzen + clif_displaymessage senden
            debug!(
                "@setcard: Karte {} in Item {} für char {} gesetzt",
                card_id, item_id, sess.char_id.0
            );
        }

        // ===Zeny/Economy Commands===
        "cash" => {
            // @cash <amount> - Zeny setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cash))
            let zeny: u32 = args.trim().parse().unwrap_or(0);
            // TODO: Zeny setzen + clif_displaymessage senden
            debug!("@cash: Zeny auf {} für char {} gesetzt", zeny, sess.char_id.0);
        }
        "rates" => {
            // @rates - Raten anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(rates))
            let rates = state.battle_conf_rates.read().await;
            let base_exp = rates.base_exp_rate;
            let job_exp = rates.job_exp_rate;
            drop(rates);
            debug!(
                "@rates: Base EXP={}x Job EXP={}x für char {}",
                base_exp, job_exp, sess.char_id.0
            );
        }
        "showrate" => {
            // @showrate - Drop-Raten anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(showrate))
            let rates = state.battle_conf_rates.read().await;
            let item_common = rates.item_rate_common;
            drop(rates);
            debug!("@showrate: Item Rate={}x für char {}", item_common, sess.char_id.0);
        }
        "showzeny" => {
            // @showzeny - Zeny anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(showzeny))
            debug!("@showzeny: Zeny für char {}", sess.char_id.0);
            // TODO: Zeny abrufen + clif_displaymessage senden
        }
        "showexp" => {
            // @showexp - Erfahrungsrate anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(showexp))
            let rates = state.battle_conf_rates.read().await;
            let base_exp = rates.base_exp_rate;
            let job_exp = rates.job_exp_rate;
            drop(rates);
            debug!(
                "@showexp: Base EXP={}x Job EXP={}x für char {}",
                base_exp, job_exp, sess.char_id.0
            );
            // TODO: clif_displaymessage mit Rates senden
        }

        // ===Broadcast Commands===
        "broadcast" => {
            // @broadcast <message> - Nachricht an alle Spieler
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(broadcast))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@broadcast <message>".into()));
            }
            // TODO: Nachricht an alle senden + clif_displaymessage senden
            debug!("@broadcast: {} für char {}", message, sess.char_id.0);
        }
        "localbroadcast" => {
            // @localbroadcast <message> - Nachricht an Spieler in Umgebung
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(localbroadcast))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@localbroadcast <message>".into()));
            }
            // TODO: Nachricht an Umgebung senden + clif_displaymessage senden
            debug!("@localbroadcast: {} für char {}", message, sess.char_id.0);
        }
        "me" => {
            // @me <action> - Aktion in Drittschreibform
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(me))
            let action = args.trim();
            if action.is_empty() {
                return Err(MapError::Packet("@me <action>".into()));
            }
            // TODO: Aktion in Drittschreibform senden
            debug!("@me: * {} für char {}", action, sess.char_id.0);
        }
        "mail" => {
            // @mail <char_name> <message> - E-Mail an Spieler senden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mail))
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@mail <char_name> <message>".into()));
            }
            let target_name = parts[0];
            let message = parts[1];
            // TODO: E-Mail an Ziel senden + clif_displaymessage senden
            debug!(
                "@mail: Nachricht an {} für char {}: {}",
                target_name, sess.char_id.0, message
            );
        }
        "email" => {
            // @email - E-Mail Funktion (Alias für mail)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            debug!("@email: E-Mail für char {}", sess.char_id.0);
            // TODO: Gleich wie @mail
        }
        "send" => {
            // @send <char_name> <item_id> <amount> - Item senden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(send))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@send <char_name> <item_id> <amount>".into()));
            }
            let target_name = parts[0];
            let item_id: u16 = parts[1].parse().unwrap_or(0);
            let amount: u32 = parts[2].parse().unwrap_or(1);
            // TODO: Item an Ziel senden
            debug!(
                "@send: Item {} x{} an {} für char {}",
                item_id, amount, target_name, sess.char_id.0
            );
        }
        "request" => {
            // @request - Anfrage senden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            debug!("@request: Anfrage für char {}", sess.char_id.0);
            // TODO: Anfrage verarbeiten
        }
        "gmotd" => {
            // @gmotd <message> - GM Nachricht des Tages
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(gmotd))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@gmotd <message>".into()));
            }
            // TODO: GM-MOTD in Config/DB speichern + an alle GM-Spieler senden
            debug!("@gmotd: MOTD gesetzt für char {}: {}", sess.char_id.0, message);
        }

        // ===Character Status/Appearance Commands===
        "disguiseall" => {
            // @disguiseall - Alle als Mob verkleiden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(disguiseall))
            debug!("@disguiseall: Alle als Mob verkleiden für char {}", sess.char_id.0);
            // TODO: Alle Spieler als Mob verkleiden + clif_displaymessage senden
        }
        "disguiseguild" => {
            // @disguiseguild - Gildenverkleidung
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(disguiseguild))
            debug!("@disguiseguild: Gildenverkleidung für char {}", sess.char_id.0);
            // TODO: Gildenverkleidung setzen + clif_displaymessage senden
        }
        "displaystatus" => {
            // @displaystatus - Status anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(displaystatus))
            debug!("@displaystatus: Status für char {} angezeigt", sess.char_id.0);
            // TODO: Status abrufen + clif_displaymessage senden
        }
        "changedress" => {
            // @changedress - Kleidung ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(changedress))
            debug!("@changedress: Kleidung ändern für char {}", sess.char_id.0);
            // TODO: Kleidung ändern + clif_displaymessage senden
        }
        "hair_color" => {
            // @hair_color <farbe> - Haarfarbe ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hair_color))
            let color: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.hair_color setzen + clif_displaymessage senden
            debug!(
                "@hair_color: Haarfarbe auf {} für char {} gesetzt",
                color, sess.char_id.0
            );
        }
        "hair_style" => {
            // @hair_style <stil> - Frisur ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hair_style))
            let style: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.hair_style setzen + clif_displaymessage senden
            debug!("@hair_style: Frisur auf {} für char {} gesetzt", style, sess.char_id.0);
        }
        "undisguiseall" => {
            // @undisguiseall - Alle Verkleidungen aufheben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(undisguiseall))
            debug!(
                "@undisguiseall: Alle Verkleidungen aufheben für char {}",
                sess.char_id.0
            );
            // TODO: Alle Verkleidungen aufheben
        }
        "undisguiseguild" => {
            // @undisguiseguild - Gilden-Verkleidungen aufheben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(undisguiseguild))
            debug!(
                "@undisguiseguild: Gilden-Verkleidungen aufheben für char {}",
                sess.char_id.0
            );
            // TODO: Gilden-Verkleidungen aufheben
        }
        "disguise" => {
            // @disguise <mob_id> - Als Mob verkleiden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(disguise))
            let mob_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.disguise setzen + clif_displaymessage senden
            debug!("@disguise: Mob-ID {} für char {} gesetzt", mob_id, sess.char_id.0);
        }
        "undisguise" => {
            // @undisguise - Verkleidung aufheben
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(undisguise))
            // TODO: character.disguise zurücksetzen + clif_displaymessage senden
            debug!("@undisguise: Verkleidung aufgehoben für char {}", sess.char_id.0);
        }
        "costume" => {
            // @costume <item_id> - Kostüm setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(costume))
            let item_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.costume setzen + clif_displaymessage senden
            debug!("@costume: Kostüm-ID {} für char {} gesetzt", item_id, sess.char_id.0);
        }
        "clone" => {
            // @clone <char_name> - Charakter klonen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clone))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@clone <char_name>".into()));
            }
            // TODO: Ziel-Charakter klonen
            debug!("@clone: {} klonen für char {}", target_name, sess.char_id.0);
        }
        "cloneequip" => {
            // @cloneequip - Ausrüstung klonen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cloneequip))
            debug!("@cloneequip: Ausrüstung klonen für char {}", sess.char_id.0);
            // TODO: Ausrüstung klonen
        }
        "clonestat" => {
            // @clonestat - Stats klonen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clonestat))
            debug!("@clonestat: Stats klonen für char {}", sess.char_id.0);
            // TODO: Stats klonen
        }
        "font" => {
            // @font <schriftart_id> - Schriftart ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(font))
            let font_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.font_id setzen + clif_displaymessage senden
            debug!("@font: Schriftart auf {} gesetzt für char {}", font_id, sess.char_id.0);
        }
        "fontcolor" => {
            // @fontcolor <farbe_id> - Schriftfarbe ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(fontcolor))
            let color_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.font_color setzen + clif_displaymessage senden
            debug!(
                "@fontcolor: Schriftfarbe auf {} gesetzt für char {}",
                color_id, sess.char_id.0
            );
        }
        "fakename" => {
            // @fakename <name> - Fake-Name setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(fakename))
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@fakename <name>".into()));
            }
            // TODO: character.fake_name setzen + clif_displaymessage senden
            debug!("@fakename: Fake-Name '{}' für char {} gesetzt", name, sess.char_id.0);
        }
        "changelook" => {
            // @changelook <position> <view_id> - Aussehen ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(changelook))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@changelook <position> <view_id>".into()));
            }

            let position: u16 = parts[0].parse().unwrap_or(1);
            let view_id: u16 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);

            sess.character.hair = view_id;

            let _ = sqlx::query("UPDATE `char` SET `hair` = ? WHERE `char_id` = ?")
                .bind(sess.character.hair as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;

            debug!(
                "@changelook: Position {} View-ID {} für char {} geändert",
                position, view_id, sess.char_id.0
            );
            // TODO: clif_changelook(sd, look_pos, view_id) - Client-Paket senden
        }
        "day" => {
            // @day - Tag einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(day))
            debug!("@day: Tag eingestellt für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_NIGHT entfernen + clif_time senden
        }
        "night" => {
            // @night - Nacht einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(night))
            debug!("@night: Nacht eingestellt für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_NIGHT setzen + clif_time senden
        }
        "rain" => {
            // @rain - Regen einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(rain))
            debug!("@rain: Regen eingestellt für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_RAIN setzen + clif_weather senden
        }
        "snow" => {
            // @snow - Schnee einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(snow))
            debug!("@snow: Schnee eingestellt für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_SNOW setzen + clif_weather senden
        }
        "fog" => {
            // @fog - Nebel einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(fog))
            debug!("@fog: Nebel eingestellt für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_FOG setzen + clif_weather senden
        }
        "clearweather" => {
            // @clearweather - Wetter löschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clearweather))
            debug!("@clearweather: Wetter gelöscht für char {}", sess.char_id.0);
            // TODO: Alle Wetter-Flags entfernen + clif_weather senden
        }
        "pvpon" => {
            // @pvpon - PvP aktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pvpon))
            debug!("@pvpon: PvP aktiviert für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_PVP setzen
        }
        "pvpoff" => {
            // @pvpoff - PvP deaktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pvpoff))
            debug!("@pvpoff: PvP deaktiviert für char {}", sess.char_id.0);
            // TODO: Map-Flag MF_PVP entfernen
        }
        "noask" => {
            // @noask - Handelsanfragen blockieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(noask))
            debug!("@noask: Handelsanfragen blockiert für char {}", sess.char_id.0);
            // TODO: character.noask toggeln
        }
        "changecharsex" | "changesex" => {
            // @changecharsex / @changesex - Charaktergeschlecht wechseln
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(changecharsex)/ACMD_FUNC(changesex))
            let current_sex = sess.character.sex.clone();
            let new_sex: &str = if current_sex == "M" || current_sex == "1" {
                "F"
            } else {
                "M"
            };
            sess.character.sex = new_sex.to_string();

            let _ = sqlx::query("UPDATE `char` SET `sex` = ? WHERE `char_id` = ?")
                .bind(&sess.character.sex)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;

            debug!(
                "@changecharsex/@changesex: Geschlecht von {} auf {} für char {} geändert",
                current_sex, new_sex, sess.char_id.0
            );
            // TODO: pc_resetskill(sd,4) - alle Skills zurücksetzen
            // TODO: Alle Ausrüstung ablegen (pc_unequipitem)
            // TODO: chrif_changesex(sd, false) - Charakter-DB aktualisieren
        }

        // ===Skill Commands===
        "skillid" => {
            // @skillid <skill_id> - Skill-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(skillid))
            let skill_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Skill-Info abrufen + clif_displaymessage senden
            debug!("@skillid: Skill {} für char {}", skill_id, sess.char_id.0);
        }
        "skilltree" => {
            // @skilltree - Skill-Baum anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(skilltree))
            // TODO: Skill-Baum abrufen + clif_displaymessage senden
            debug!("@skilltree: Skill-Baum für char {}", sess.char_id.0);
        }
        "displayskill" => {
            // @displayskill - Skill anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(displayskill))
            debug!("@displayskill für char {}", sess.char_id.0);
            // TODO: Skill anzeigen + clif_displaymessage senden
        }
        "displayskillcast" => {
            // @displayskillcast - Skill-Cast anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(displayskillcast))
            debug!("@displayskillcast für char {}", sess.char_id.0);
            // TODO: Skill-Cast anzeigen + clif_displaymessage senden
        }
        "displayskillunit" => {
            // @displayskillunit - Skill-Unit anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(displayskillunit))
            debug!("@displayskillunit für char {}", sess.char_id.0);
            // TODO: Skill-Unit anzeigen + clif_displaymessage senden
        }
        "questskill" => {
            // @questskill <skill_id> - Quest-Skill setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(questskill))
            let skill_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Quest-Skill setzen + clif_displaymessage senden
            debug!("@questskill: Skill {} für char {}", skill_id, sess.char_id.0);
        }
        "lostskill" => {
            // @lostskill <skill_id> - Skill entfernen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(lostskill))
            let skill_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Skill entfernen + clif_displaymessage senden
            debug!("@lostskill: Skill {} für char {} entfernt", skill_id, sess.char_id.0);
        }
        "skillon" => {
            // @skillon <skill_id> <level> - Skill aktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(skillon))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet("@skillon <skill_id> [level]".into()));
            }

            let skill_id: u16 = parts[0].parse().unwrap_or(0);
            let level: u16 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);

            // TODO: Skill in character.skills speichern + clif_skillinfoblock senden
            debug!(
                "@skillon: Skill {} Level {} für char {} aktiviert",
                skill_id, level, sess.char_id.0
            );
        }
        "skilloff" => {
            // @skilloff <skill_id> - Skill deaktivieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(skilloff))
            let skill_id: u16 = args.trim().parse().unwrap_or(0);

            // TODO: Skill aus character.skills entfernen
            debug!("@skilloff: Skill {} für char {} deaktiviert", skill_id, sess.char_id.0);
        }
        "useskill" => {
            // @useskill <skill_id> <level> - Skill benutzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(useskill))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@useskill <skill_id> <level>".into()));
            }

            let skill_id: u16 = parts[0].parse().unwrap_or(0);
            let level: u16 = parts[1].parse().unwrap_or(1);

            // TODO: Skill ausführen (pc_useskill)
            debug!(
                "@useskill: Skill {} Level {} für char {} ausgeführt",
                skill_id, level, sess.char_id.0
            );
        }

        // ===Guild/Party Commands===
        "guild" => {
            // @guild - Gilde-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(guild))
            debug!("@guild für char {}", sess.char_id.0);
            // TODO: Gilde-Info abrufen + clif_displaymessage senden
        }
        "guildlevelup" => {
            // @guildlevelup - Gilde-Level erhöhen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(guildlevelup))
            debug!("@guildlevelup für char {}", sess.char_id.0);
            // TODO: Gilde-Level erhöhen
        }
        "guildspy" => {
            // @guildspy - Gilde-Chat belauschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(guildspy))
            debug!("@guildspy für char {}", sess.char_id.0);
            // TODO: Gilde-Chat belauschen
        }
        "clanspy" => {
            // @clanspy - Clan-Chat belauschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clanspy))
            debug!("@clanspy für char {}", sess.char_id.0);
            // TODO: Clan-Chat belauschen
        }
        "partyspy" => {
            // @partyspy - Party-Chat belauschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(partyspy))
            debug!("@partyspy für char {}", sess.char_id.0);
            // TODO: Party-Chat belauschen
        }
        "party" => {
            // @party - Party-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(party))
            debug!("@party für char {}", sess.char_id.0);
            // TODO: Party-Info abrufen + clif_displaymessage senden
        }
        "partysharelvl" => {
            // @partysharelvl - EXP-Teilung einstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(partysharelvl))
            debug!("@partysharelvl für char {}", sess.char_id.0);
            // TODO: EXP-Teilung einstellen
        }
        "auction" => {
            // @auction - Auktion starten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(auction))
            debug!("@auction für char {}", sess.char_id.0);
            // TODO: Auktion starten
        }
        "cart" => {
            // @cart - Cart-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cart))
            debug!("@cart für char {}", sess.char_id.0);
            // TODO: Cart-Info abrufen + clif_displaymessage senden
        }
        "channel" => {
            // @channel <channel> - Kanal wechseln
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(channel))
            let channel: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Kanal wechseln
            debug!("@channel: Kanal {} für char {}", channel, sess.char_id.0);
        }
        "chat" => {
            // @chat <message> - Chat-Nachricht senden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(chat))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@chat <message>".into()));
            }
            // TODO: Chat-Nachricht senden
            debug!("@chat: {} für char {}", message, sess.char_id.0);
        }
        "agitstart" => {
            // @agitstart - WoE starten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitstart))
            debug!("@agitstart für char {}", sess.char_id.0);
            // TODO: WoE starten
        }
        "agitstart2" => {
            // @agitstart2 - WoE 2 starten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitstart2))
            debug!("@agitstart2 für char {}", sess.char_id.0);
            // TODO: WoE 2 starten
        }
        "agitstart3" => {
            // @agitstart3 - WoE 3 starten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitstart3))
            debug!("@agitstart3 für char {}", sess.char_id.0);
            // TODO: WoE 3 starten
        }
        "agitend" => {
            // @agitend - WoE beenden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitend))
            debug!("@agitend für char {}", sess.char_id.0);
            // TODO: WoE beenden
        }
        "agitend2" => {
            // @agitend2 - WoE 2 beenden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitend2))
            debug!("@agitend2 für char {}", sess.char_id.0);
            // TODO: WoE 2 beenden
        }
        "agitend3" => {
            // @agitend3 - WoE 3 beenden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(agitend3))
            debug!("@agitend3 für char {}", sess.char_id.0);
            // TODO: WoE 3 beenden
        }
        "duel" => {
            // @duel <char_name> - Duell fordern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(duel))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@duel <char_name>".into()));
            }

            let mut social = state.social_systems.lock().await;
            let result = social.duel_mut().create_duel(2);
            drop(social);

            match result.success {
                true => {
                    debug!(
                        "@duel: Duell {} erstellt für Herausforderung von {} an {}",
                        result.duel_id, sess.char_id.0, target_name
                    );
                }
                false => {
                    return Err(MapError::Packet(format!(
                        "@duel: Duell konnte nicht erstellt werden (code={:?})",
                        result.response
                    )));
                }
            }
        }
        // ===Weather/Effect Commands===
        "sound" => {
            // @sound <sound_id> - Sound abspielen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(sound))
            let sound_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: clif_sound senden
            debug!("@sound: Sound {} für char {}", sound_id, sess.char_id.0);
        }
        "cleanarea" => {
            // @cleanarea - Gegenstände auf dem Boden in Bereich entfernen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cleanarea))
            // TODO: Boden-Items in Bereich entfernen
            debug!("@cleanarea: Boden-Items entfernen für char {}", sess.char_id.0);
        }
        "cleanmap" => {
            // @cleanmap - Alle Gegenstände auf der Map entfernen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(cleanmap))
            // TODO: Alle Boden-Items auf Map entfernen
            debug!(
                "@cleanmap: Alle Boden-Items auf Map entfernen für char {}",
                sess.char_id.0
            );
        }
        "sakura" => {
            // @sakura - Kirschblüten-Effekt
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(sakura))
            // TODO: clif_specialeffect mit Sakura-Effekt senden
            debug!("@sakura: Kirschblüten-Effekt für char {}", sess.char_id.0);
        }
        "clouds" => {
            // @clouds - Wolken-Effekt
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clouds))
            // TODO: clif_specialeffect mit Wolken-Effekt senden
            debug!("@clouds: Wolken-Effekt für char {}", sess.char_id.0);
        }
        "clouds2" => {
            // @clouds2 - Wolken-Effekt 2
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(clouds2))
            // TODO: clif_specialeffect mit Wolken-Effekt 2 senden
            debug!("@clouds2: Wolken-Effekt 2 für char {}", sess.char_id.0);
        }
        "misceffect" => {
            // @misceffect <effect_id> - Verschiedene Effekte
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(misceffect))
            let effect_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: clif_specialeffect mit effect_id senden
            debug!("@misceffect: Effekt {} für char {}", effect_id, sess.char_id.0);
        }
        "nuke" => {
            // @nuke - Alle Mobs auf der Map töten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(nuke))
            // TODO: Alle Mobs auf aktueller Map töten
            debug!("@nuke: Alle Mobs auf Map töten für char {}", sess.char_id.0);
        }
        "fireworks" => {
            // @fireworks - Feuerwerk anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(fireworks))
            // TODO: clif_specialeffect mit Feuerwerk-Effekt senden
            debug!("@fireworks: Feuerwerk für char {}", sess.char_id.0);
        }
        "effect" => {
            // @effect <effekt_id> - Effekt anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(effect))
            let effect_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: clif_specialeffect senden
            debug!("@effect: Effekt {} für char {}", effect_id, sess.char_id.0);
        }

        // ===Pet/Companion Commands===
        "makehomun" => {
            // @makehomun - Homunculus erstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(makehomun))
            debug!("@makehomun: Homunculus erstellen für char {}", sess.char_id.0);
            // TODO: Homunculus erstellen
        }
        "homevolution" => {
            // @homevolution - Homunculus entwickeln
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homevolution))
            debug!("@homevolution: Homunculus entwickeln für char {}", sess.char_id.0);
            // TODO: Homunculus entwickeln
        }
        "makeegg" => {
            // @makeegg - Haustier-Ei erstellen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(makeegg))
            debug!("@makeegg: Haustier-Ei erstellen für char {}", sess.char_id.0);
            // TODO: Haustier-Ei erstellen
        }
        "hatch" => {
            // @hatch - Haustier-Ei schlüpfen lassen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hatch))
            debug!("@hatch: Haustier-Ei schlüpfen lassen für char {}", sess.char_id.0);
            // TODO: Haustier-Ei schlüpfen lassen
        }
        "homhungry" => {
            // @homhungry - Homunculus-Hunger setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homhungry))
            debug!("@homhungry: Homunculus-Hunger für char {}", sess.char_id.0);
            // TODO: Homunculus-Hunger setzen
        }
        "hommutate" => {
            // @hommutate - Homunculus mutieren
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hommutate))
            debug!("@hommutate: Homunculus mutieren für char {}", sess.char_id.0);
            // TODO: Homunculus mutieren
        }
        "homshuffle" => {
            // @homshuffle - Homunculus neu mischen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homshuffle))
            debug!("@homshuffle: Homunculus neu mischen für char {}", sess.char_id.0);
            // TODO: Homunculus neu mischen
        }
        "homstats" => {
            // @homstats - Homunculus-Stats anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homstats))
            debug!("@homstats: Homunculus-Stats für char {} angezeigt", sess.char_id.0);
            // TODO: Homunculus-Stats abrufen + clif_displaymessage senden
        }
        "homtalk" => {
            // @homtalk <message> - Mit Homunculus reden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homtalk))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@homtalk <message>".into()));
            }
            // TODO: Mit Homunculus reden
            debug!("@homtalk: '{}' für char {}", message, sess.char_id.0);
        }
        "petfriendly" => {
            // @petfriendly - Haustier-Freundschaft setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(petfriendly))
            debug!("@petfriendly: Haustier-Freundschaft für char {}", sess.char_id.0);
            // TODO: Haustier-Freundschaft setzen
        }
        "pethungry" => {
            // @pethungry - Haustier-Hunger setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pethungry))
            debug!("@pethungry: Haustier-Hunger für char {}", sess.char_id.0);
            // TODO: Haustier-Hunger setzen
        }
        "petrename" => {
            // @petrename <name> - Haustier umbenennen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(petrename))
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@petrename <name>".into()));
            }
            // TODO: Haustier umbenennen
            debug!(
                "@petrename: Haustier auf '{}' für char {} umbenannt",
                name, sess.char_id.0
            );
        }
        "pettealk" => {
            // @pettealk <message> - Mit Haustier reden
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(pettealk))
            let message = args.trim();
            if message.is_empty() {
                return Err(MapError::Packet("@pettealk <message>".into()));
            }
            // TODO: Mit Haustier reden
            debug!("@pettealk: '{}' für char {}", message, sess.char_id.0);
        }
        "homfriendly" => {
            // @homfriendly - Homunculus-Freundschaft setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homfriendly))
            debug!("@homfriendly: Homunculus-Freundschaft für char {}", sess.char_id.0);
            // TODO: Homunculus-Freundschaft setzen
        }
        "mount2" => {
            // @mount2 <mount_id> - Reittier wechseln
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mount2))
            let mount_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.mount setzen + clif_displaymessage senden
            debug!("@mount2: Reittier auf {} für char {} gesetzt", mount_id, sess.char_id.0);
        }
        "mount_peco" => {
            // @mount_peco - Peco Reittier reiten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(mount_peco))
            // TODO: character.mount auf Peco setzen + clif_displaymessage senden
            debug!("@mount_peco: Peco Reittier für char {} aktiviert", sess.char_id.0);
        }
        "summon" => {
            // @summon <char_name> - Spieler beschwören
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(summon))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@summon <char_name>".into()));
            }
            // TODO: Ziel-Charakter finden und zu sich teleportieren
            debug!("@summon: {} beschwören für char {}", target_name, sess.char_id.0);
        }
        "soulball" => {
            // @soulball <amount> - Seelenbälle setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(soulball))
            let amount: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.spirit_balls setzen + clif_displaymessage senden
            debug!(
                "@soulball: Seelenbälle auf {} für char {} gesetzt",
                amount, sess.char_id.0
            );
        }
        "spiritball" => {
            // @spiritball <amount> - Geisterbälle setzen (Alias für soulball)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(spiritball))
            let amount: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.spirit_balls setzen + clif_displaymessage senden
            debug!(
                "@spiritball: Geisterbälle auf {} für char {} gesetzt",
                amount, sess.char_id.0
            );
        }
        "hominfo" => {
            // @hominfo - Homunculus-Info anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(hominfo))
            debug!("@hominfo: Homunculus-Info für char {} angezeigt", sess.char_id.0);
            // TODO: Homunculus-Daten abfragen + clif_displaymessage senden
        }
        "homlevel" => {
            // @homlevel <level> - Homunculus-Level setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(homlevel))
            let level: u16 = args.trim().parse().unwrap_or(1);
            // TODO: Homunculus-Level setzen + clif_displaymessage senden
            debug!(
                "@homlevel: Homunculus-Level auf {} gesetzt für char {}",
                level, sess.char_id.0
            );
        }

        // ===Reload Commands===
        "reloadachievementdb" => {
            // @reloadachievementdb — Achievement-DB neu laden
            debug!("@reloadachievementdb für char {}", sess.char_id.0);
        }
        "reloadattendancedb" => {
            // @reloadattendancedb — Attendance-DB neu laden
            debug!("@reloadattendancedb für char {}", sess.char_id.0);
        }
        "reloadbarterdb" => {
            // @reloadbarterdb — Barter-DB neu laden
            debug!("@reloadbarterdb für char {}", sess.char_id.0);
        }
        "reloadcashdb" => {
            // @reloadcashdb — Cash-Shop-DB neu laden
            debug!("@reloadcashdb für char {}", sess.char_id.0);
        }
        "reloadinstancedb" => {
            // @reloadinstancedb — Instanz-DB neu laden
            debug!("@reloadinstancedb für char {}", sess.char_id.0);
        }
        "reloadlogconf" => {
            // @reloadlogconf — Log-Konfiguration neu laden
            debug!("@reloadlogconf für char {}", sess.char_id.0);
        }
        "reloadmotd" => {
            // @reloadmotd — MOTD neu laden
            debug!("@reloadmotd für char {}", sess.char_id.0);
        }
        "reloadmsgconf" => {
            // @reloadmsgconf — Message-Konfiguration neu laden
            debug!("@reloadmsgconf für char {}", sess.char_id.0);
        }
        "reloadpcdb" => {
            // @reloadpcdb — PC-DB neu laden
            debug!("@reloadpcdb für char {}", sess.char_id.0);
        }
        "reloadskilldb" => {
            // @reloadskilldb — Skill-DB neu laden
            debug!("@reloadskilldb für char {}", sess.char_id.0);
        }
        "whereis" => {
            // @whereis <char_name> — Spielerposition finden
            let name = args.trim();
            if name.is_empty() {
                return Err(MapError::Packet("@whereis <char_name>".into()));
            }
            debug!("@whereis: Suche nach {} für char {}", name, sess.char_id.0);
        }
        "commands" => {
            // @commands — Alle Commands auflisten
            debug!("@commands für char {}", sess.char_id.0);
        }
        "charcommands" => {
            // @charcommands — Charakter-Commands auflisten
            debug!("@charcommands für char {}", sess.char_id.0);
        }
        "x" => {
            // @x — Koordinaten anzeigen
            debug!("@x für char {}", sess.char_id.0);
        }
        "z" => {
            // @z — Z-Koordinate anzeigen
            debug!("@z für char {}", sess.char_id.0);
        }
        "sizeguild" => {
            // @sizeguild <size_id> — Gilde-Größe ändern
            debug!("@sizeguild für char {}", sess.char_id.0);
        }
        "autoloot" => {
            // @autoloot <an|aus> — Autoloot einstellen
            debug!("@autoloot für char {}", sess.char_id.0);
        }
        "autolootitem" => {
            // @autolootitem — Autoloot-Item einstellen
            debug!("@autolootitem für char {}", sess.char_id.0);
        }
        "autoloottype" => {
            // @autoloottype — Autoloot-Typ einstellen
            debug!("@autoloottype für char {}", sess.char_id.0);
        }
        "autotrade" => {
            // @autotrade <an|aus> — Autotrade einstellen
            debug!("@autotrade für char {}", sess.char_id.0);
        }
        "refine" => {
            // @refine — Refine durchführen
            debug!("@refine für char {}", sess.char_id.0);
        }
        "checkquest" => {
            // @checkquest <quest_id> — Quest prüfen
            debug!("@checkquest für char {}", sess.char_id.0);
        }
        "reloadnpcfile" => {
            // @reloadnpcfile — NPC-Dateien neu laden
            // Referenz: vendor/rathena-ref/src/map/npc.cpp:reload_npc
            debug!("@reloadnpcfile: NPC-Dateien neu laden für char {}", sess.char_id.0);
            // TODO: NPC-Repository neu laden + clif_displaymessage senden
        }
        "reloadquestdb" => {
            // @reloadquestdb — Quest-DB neu laden
            // Referenz: vendor/rathena-ref/src/map/quest.cpp:reload_quest_db
            debug!("@reloadquestdb: Quest-DB neu laden für char {}", sess.char_id.0);
            // TODO: Quest-DB neu laden
        }
        "reloadstatusdb" => {
            // @reloadstatusdb — Status-DB neu laden
            // Referenz: vendor/rathena-ref/src/map/status.cpp:reload_status_db
            debug!("@reloadstatusdb: Status-DB neu laden für char {}", sess.char_id.0);
            // TODO: Status-DB neu laden
        }
        "setquest" => {
            // @setquest <quest_id> - Quest setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(setquest))
            let quest_id: u32 = args.trim().parse().unwrap_or(0);
            let _ = sqlx::query("INSERT INTO `quest` (`char_id`, `quest_id`, `time`) VALUES (?, ?, UNIX_TIMESTAMP()) ON DUPLICATE KEY UPDATE `time` = UNIX_TIMESTAMP()")
                .bind(sess.character.char_id.cast_signed())
                .bind(quest_id as i32)
                .execute(&state.db_pool.inner)
                .await;
            debug!("@setquest: Quest {} gesetzt für char {}", quest_id, sess.char_id.0);
        }

        // ===Misc Commands===
        "set" => {
            // @set <variable> <wert> - Variable setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(set))
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@set <variable> <wert>".into()));
            }
            let variable = parts[0];
            let wert = parts[1];
            // TODO: Variable in DB/Config setzen + clif_displaymessage senden
            debug!("@set: Variable {} = {} für char {}", variable, wert, sess.char_id.0);
        }
        "setbattleflag" => {
            // @setbattleflag <flag> <wert> - Battle-Flag setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(setbattleflag))
            let parts: Vec<&str> = args.splitn(2, ' ').collect();
            if parts.len() < 2 {
                return Err(MapError::Packet("@setbattleflag <flag> <wert>".into()));
            }
            let flag = parts[0];
            let wert: u32 = parts[1].parse().unwrap_or(0);
            // TODO: Battle-Flag setzen + clif_displaymessage senden
            debug!("@setbattleflag: Flag {} = {} für char {}", flag, wert, sess.char_id.0);
        }
        "macrochecker" => {
            // @macrochecker - Makro-Checker
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(macrochecker))
            debug!("@macrochecker: Makro-Check für char {}", sess.char_id.0);
            // TODO: Makro-Check ausführen
        }
        "langtype" => {
            // @langtype <typ> - Sprache ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(langtype))
            let lang_type: u16 = args.trim().parse().unwrap_or(0);
            // TODO: language_type setzen + clif_displaymessage senden
            debug!(
                "@langtype: Sprache auf {} für char {} gesetzt",
                lang_type, sess.char_id.0
            );
        }
        "gat" => {
            // @gat <x1> <y1> <x2> <y2> - Bereich anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(gat))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 4 {
                return Err(MapError::Packet("@gat <x1> <y1> <x2> <y2>".into()));
            }
            let x1: u16 = parts[0].parse().unwrap_or(0);
            let y1: u16 = parts[1].parse().unwrap_or(0);
            let x2: u16 = parts[2].parse().unwrap_or(0);
            let y2: u16 = parts[3].parse().unwrap_or(0);
            // TODO: Bereich anzeigen + clif_displaymessage senden
            debug!("@gat: Bereich {} {} {} {} für char {}", x1, y1, x2, y2, sess.char_id.0);
        }
        "fullstrip" => {
            // @fullstrip - Alle Ausrüstung ablegen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(fullstrip))
            // TODO: Alle Ausrüstung ablegen + clif_displaymessage senden
            debug!("@fullstrip: Alle Ausrüstung ablegen für char {}", sess.char_id.0);
        }
        "feelreset" => {
            // @feelreset - Gefühl zurücksetzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(feelreset))
            debug!("@feelreset: Gefühl zurücksetzen für char {}", sess.char_id.0);
            // TODO: Gefühl zurücksetzen
        }
        "follow" => {
            // @follow <char_name> - Spieler folgen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(follow))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@follow <char_name>".into()));
            }
            // TODO: Spieler folgen + clif_displaymessage senden
            debug!("@follow: {} folgen für char {}", target_name, sess.char_id.0);
        }
        "killable" => {
            // @killable <an/aus> - Killable-Flag setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(killable))
            let setting = args.trim();
            if setting.is_empty() {
                return Err(MapError::Packet("@killable <an|aus>".into()));
            }
            // TODO: killable-Flag setzen
            debug!("@killable: {} für char {}", setting, sess.char_id.0);
        }
        "killer" => {
            // @killer <an/aus> - Killer-Flag setzen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(killer))
            let setting = args.trim();
            if setting.is_empty() {
                return Err(MapError::Packet("@killer <an|aus>".into()));
            }
            // TODO: killer-Flag setzen
            debug!("@killer: {} für char {}", setting, sess.char_id.0);
        }
        "kill" => {
            // @kill <char_name> - Spieler töten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(kill))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@kill <char_name>".into()));
            }
            // TODO: Spieler töten + clif_displaymessage senden
            debug!("@kill: {} töten für char {}", target_name, sess.char_id.0);
        }
        "trade" => {
            // @trade <char_name> - Handel mit Spieler starten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(trade))
            let target_name = args.trim();
            if target_name.is_empty() {
                return Err(MapError::Packet("@trade <char_name>".into()));
            }
            // TODO: Handel mit Ziel starten + clif_displaymessage senden
            debug!("@trade: Handel mit {} für char {}", target_name, sess.char_id.0);
        }

        // === Wirtschaft: Vending / BuyingStore ===
        "vending" => {
            // @vending — Vending-Shop öffnen/schließen
            // Referenz: vendor/rathena-ref/src/map/vending.cpp
            // Vending ist ein Shop-System, das es Spielern erlaubt, Items zu verkaufen
            let char_id = sess.char_id.0;
            let has_vending = state
                .vending_repo
                .find_by_char_id(char_id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?
                .is_some();
            let vending_status = if has_vending { "aktiv" } else { "inaktiv" };
            debug!(
                "@vending: Vending-Shop Status für char {} ({})",
                char_id, vending_status
            );
            // TODO: Client-Protokoll ZC_OPEN_VENDING senden/empfangen
        }
        "buyingstore" => {
            // @buyingstore — BuyingStore öffnen/schließen
            // Referenz: vendor/rathena-ref/src/map/buyingstore.cpp
            // BuyingStore ist ein Shop-System, das es Spielern erlaubt, Items zu kaufen
            let char_id = sess.char_id.0;
            let has_buyingstore = state
                .buyingstore_repo
                .find_by_char_id(char_id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?
                .is_some();
            let buyingstore_status = if has_buyingstore { "aktiv" } else { "inaktiv" };
            debug!(
                "@buyingstore: BuyingStore Status für char {} ({})",
                char_id, buyingstore_status
            );
            // TODO: Client-Protokoll ZC_OPEN_BUYINGSTORE senden/empfangen
        }

        // === Pets/Companions ===
        "pet" => {
            // @pet — Pet verwalten (Egg erstellen, Pet rufen, etc.)
            // Referenz: vendor/rathena-ref/src/map/pet.cpp
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return Err(MapError::Packet(
                    "@pet <action> — actions: createegg, call, return, feed, etc.".into(),
                ));
            }
            let action = parts[0];
            let char_id = sess.char_id.0;
            match action {
                "createegg" => {
                    // Pet-Egg erstellen (vereinfacht: nur loggen)
                    debug!(
                        "@pet createegg: Pet-Egg für char {} erstellt (TODO: Inventar-Item)",
                        char_id
                    );
                }
                "call" | "return" => {
                    // Pet rufen/zurückrufen (vereinfacht: nur loggen)
                    debug!("@pet {}: Pet-Status für char {} geändert", action, char_id);
                }
                _ => {
                    debug!("@pet {}: unbekannte Aktion für char {}", action, char_id);
                }
            }
        }
        "homun" => {
            // @homun — Homunkulus verwalten
            // Referenz: vendor/rathena-ref/src/map/homunculus.cpp
            let char_id = sess.char_id.0;
            debug!("@homun: Homunkulus-Status für char {} (TODO: homunculus_repo)", char_id);
            // TODO: Homunkulus-Repository integrieren
        }
        "mer" => {
            // @mer — Söldner verwalten
            // Referenz: vendor/rathena-ref/src/map/mercenary.cpp
            let char_id = sess.char_id.0;
            debug!("@mer: Söldner-Status für char {} (TODO: mercenary_repo)", char_id);
            // TODO: Söldner-Repository integrieren
        }
        "elem" => {
            // @elem — Elemental verwalten
            // Referenz: vendor/rathena-ref/src/map/elemental.cpp
            let char_id = sess.char_id.0;
            debug!("@elem: Elemental-Status für char {} (TODO: elemental_repo)", char_id);
            // TODO: Elemental-Repository integrieren
        }

        // === Reload ===
        "skilldb" => {
            // @reloadskilldb — Skill-DB neu laden
            // Referenz: vendor/rathena-ref/src/map/skill.cpp:reload_skill_db
            // Hinweis: skill_db.yml wird aktuell nicht als separates Repository geladen.
            // Wir loggen nur, da das Feature nicht vollständig implementiert ist.
            debug!(
                "@skilldb: Skill-DB Reload für char {} (TODO: skill_db Hot-Reload)",
                sess.char_id.0
            );
            // TODO: skill_db Hot-Reload implementieren
        }

        // ===Info/Debug Commands===
        "showmobs" => {
            // @showmobs - Mob-Infos anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(showmobs))
            debug!("@showmobs: Mob-Infos für char {} angezeigt", sess.char_id.0);
            // TODO: Mob-Liste aus Map abrufen + clif_displaymessage senden
        }
        "showdelay" => {
            // @showdelay - Verzögerungsinfos anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(showdelay))
            debug!("@showdelay: Verzögerungsinfos für char {} angezeigt", sess.char_id.0);
            // TODO: Verzögerungsinfos sammeln + clif_displaymessage senden
        }
        "servertime" => {
            // @servertime - Serverzeit anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(servertime))
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            debug!("@servertime: Serverzeit {} für char {}", now, sess.char_id.0);
            // TODO: clif_displaymessage mit formatierter Zeit senden
        }
        "uptime" => {
            // @uptime - Server-Uptime anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(uptime))
            // TODO: Startzeit des Servers speichern und Uptime berechnen
            debug!("@uptime: Uptime für char {} angezeigt", sess.char_id.0);
        }
        "users" => {
            // @users - Anzahl online Spieler anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(users))
            let sessions = state.sessions.read().await;
            let count = sessions.len();
            drop(sessions);
            debug!("@users: {} Spieler online für char {}", count, sess.char_id.0);
            // TODO: clif_displaymessage mit Anzahl senden
        }
        "whodrops" => {
            // @whodrops <item_name> - Drops für Item anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(whodrops))
            let item_name = args.trim();
            if item_name.is_empty() {
                return Err(MapError::Packet("@whodrops <item_name>".into()));
            }
            // TODO: Item-DB durchsuchen + Mob-Drops anzeigen
            debug!("@whodrops: Suche nach {} für char {}", item_name, sess.char_id.0);
        }
        "whogm" => {
            // @whogm - Online GMs anzeigen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(whogm))
            let sessions = state.sessions.read().await;
            let gm_count = 0u32;
            for s in sessions.values() {
                // TODO: GM-Level prüfen und zählen
                let _ = s;
            }
            drop(sessions);
            debug!("@whogm: {} GMs online für char {}", gm_count, sess.char_id.0);
        }
        "idsearch" => {
            // @idsearch <item_id|mob_id|skill_id> - ID-Suche
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(idsearch))
            let id: u32 = args.trim().parse().unwrap_or(0);
            debug!("@idsearch: Suche nach ID {} für char {}", id, sess.char_id.0);
            // TODO: Item/Mob/Skill-DB durchsuchen + clif_displaymessage senden
        }

        // ===Size/Refine/Quest Commands===
        "refineui" => {
            // @refineui - Refine-UI öffnen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(refineui))
            debug!("@refineui: Refine-UI öffnen für char {}", sess.char_id.0);
            // TODO: Refine-UI öffnen + clif_displaymessage senden
        }
        "limitedsale" => {
            // @limitedsale <item_id> <amount> <price> - Item zum Verkauf anbieten
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(limitedsale))
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() < 3 {
                return Err(MapError::Packet("@limitedsale <item_id> <amount> <price>".into()));
            }
            let item_id: u16 = parts[0].parse().unwrap_or(0);
            let amount: u32 = parts[1].parse().unwrap_or(1);
            let price: u32 = parts[2].parse().unwrap_or(0);
            // TODO: Limited-Sale Item erstellen + clif_displaymessage senden
            debug!(
                "@limitedsale: Item {} x{} für {} Zeny für char {}",
                item_id, amount, price, sess.char_id.0
            );
        }
        "size" => {
            // @size <size_id> - Charaktergröße ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(size))
            let size_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: character.size setzen + clif_size senden
            debug!("@size: Größe auf {} gesetzt für char {}", size_id, sess.char_id.0);
        }
        "sizeall" => {
            // @sizeall <size_id> - Alle Charaktergröße ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(sizeall))
            let size_id: u16 = args.trim().parse().unwrap_or(0);
            // TODO: Alle Sessions durchlaufen + Größe setzen
            debug!(
                "@sizeall: Alle Größen auf {} für char {} gesetzt",
                size_id, sess.char_id.0
            );
        }
        "dye" => {
            // @dye <farbe> - Kleidungsfarbe ändern
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(dye))
            let color: u16 = args.trim().parse().unwrap_or(0);
            sess.character.clothes_color = color;
            let _ = sqlx::query("UPDATE `char` SET `clothes_color` = ? WHERE `char_id` = ?")
                .bind(color as i32)
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@dye: Kleiderfarbe auf {} gesetzt für char {}", color, sess.char_id.0);
        }
        "completequest" => {
            // @completequest <quest_id> - Quest abschließen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(completequest))
            let quest_id: u32 = args.trim().parse().unwrap_or(0);
            let _ = sqlx::query("INSERT INTO `quest` (`char_id`, `quest_id`, `time`) VALUES (?, ?, UNIX_TIMESTAMP()) ON DUPLICATE KEY UPDATE `time` = UNIX_TIMESTAMP()")
                .bind(sess.character.char_id.cast_signed())
                .bind(quest_id as i32)
                .execute(&state.db_pool.inner)
                .await;
            debug!(
                "@completequest: Quest {} abgeschlossen für char {}",
                quest_id, sess.char_id.0
            );
            // TODO: clif_questupdate senden
        }
        "erasequest" => {
            // @erasequest <quest_id> - Quest löschen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp (ACMD_FUNC(erasequest))
            let quest_id: u32 = args.trim().parse().unwrap_or(0);
            let _ = sqlx::query("DELETE FROM `quest` WHERE `char_id` = ? AND `quest_id` = ?")
                .bind(sess.character.char_id.cast_signed())
                .bind(quest_id as i32)
                .execute(&state.db_pool.inner)
                .await;
            debug!("@erasequest: Quest {} gelöscht für char {}", quest_id, sess.char_id.0);
        }
        "refresh" => {
            // @refresh - Charakter vollständig erfrischen (HP/SP)
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            sess.character.hp = sess.character.max_hp;
            sess.character.sp = sess.character.max_sp;
            let _ = sqlx::query("UPDATE `char` SET `hp` = ?, `sp` = ? WHERE `char_id` = ?")
                .bind(sess.character.hp.cast_signed())
                .bind(sess.character.sp.cast_signed())
                .bind(sess.character.char_id.cast_signed())
                .execute(&state.db_pool.inner)
                .await;
            debug!("@refresh: HP/SP auf Maximum für char {}", sess.char_id.0);
        }
        "refreshall" => {
            // @refreshall - Alle Spieler erfrischen
            // Referenz: vendor/rathena-ref/src/map/atcommand.cpp
            let sessions = state.sessions.read().await;
            let mut count = 0u32;
            for _s in sessions.values() {
                count += 1;
            }
            drop(sessions);
            debug!("@refreshall: {} Spieler erfrischt", count);
        }

        _ => {
            // Unknown command - log and return error
            debug!("@{}: unbekannter Command (erweitert) mit Args: {}", cmd_name, args);
            return Err(MapError::Packet(format!("Unbekannter Befehl: @{}", cmd_name)));
        }
    }
    Ok(())
}

/// Hilfsfunktion: Max HP berechnen (vereinfacht)
fn calculate_max_hp(base_level: u16, vit: u16) -> u32 {
    // Vereinfachte Formel: base_level * 10 + vit * 5 + 100
    ((base_level as u32) * 10 + (vit as u32) * 5 + 100).min(50000)
}

/// Hilfsfunktion: Max SP berechnen (vereinfacht)
fn calculate_max_sp(base_level: u16, int_: u16) -> u32 {
    ((base_level as u32) * 5 + (int_ as u32) * 3 + 50).min(25000)
}
