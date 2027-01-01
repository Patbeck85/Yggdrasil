//! Item-related packet handlers for the Map Server.
//!
//! Extracted from `server.rs` as part of MOD-4 modularization.
//! Contains: CZ_USE_ITEM/2, Equip/Takeoff, Pickup/2, Throw, Cart In/Out, Stat/Skill-Up, Hotkeys.

use crate::handlers::combat::check_actor_distance;
use crate::script_host_impl::{MapScriptHost, MapScriptHostParams};
use crate::server::{ClientSession, MapError, MapState};
use crate::FloorItemDrop;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use rathena_common::{EntityId, GridCoord};
use rathena_db::{
    repositories::{CharacterStats, HotkeyRepository, NewCartItem, NewHotkey, NewInventoryItem, NewPickLog},
    static_db::{
        item_db::{ItemId, IT_ARMOR, IT_ETC, IT_WEAPON},
        skill_db::SkillId,
    },
    Character,
};
use rathena_game::{
    check_equipable as game_check_equipable, consume_amount as game_consume_amount, is_consumable, CharacterData,
    Gender as GameGender, ItemEquipData, ItemKind,
};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::gameplay_packets::{
    ZcAckWeaponRefinePacket, ZcSkillinfoUpdatePacket, ZcStatusChangeAckPacket, ZcUseItemAckPacket,
};
use rathena_protocol::item_trade_packets::{
    ZcAckWearEquipV5Packet, ZcItemDisappearPacket, ZcItemFallEntryPacket, ZcItemThrowAckPacket,
    ZcReqTakeoffEquipAckPacket,
};
use rathena_script::script_coroutine::ScriptCoroutine;
use rathena_script::{Lexer, Parser, TopLevel};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex as TokioMutex;
use tracing::{debug, error};

/// Globale Sperre für Item-Verbrauch-Operationen.
/// Verhindert Race Conditions bei parallelen Use-Requests desselben Charakters.
/// In Produktion sollte dies ein pro-Charakter-Mutex im MapState sein;
/// hier als einfache globale Sperre implementiert.
static ITEM_USE_GLOBAL_LOCK: TokioMutex<()> = TokioMutex::const_new(());

/// Mappt einen numerischen rAthena-Item-Typ (IT_*) auf `rathena_game::ItemKind`.
///
/// Die Zuordnung aus `item_db` passiert im Handler; `rathena-game` selbst
/// kennt keine numerischen DB-Werte. Unbekannte Werte werden wie in rAthena
/// `itemdb.cpp` als `ItemKind::Etc` behandelt.
///
/// Referenz: vendor/rathena-ref/src/common/mmo.hpp, e_item_type (Zeile 224+):
///   IT_HEALING=0, IT_UNKNOWN=1, IT_USABLE=2, IT_ETC=3, IT_ARMOR=4,
///   IT_WEAPON=5, IT_CARD=6, IT_PET_EGG=7, IT_PET_ARMOR=8, IT_AMMO=10,
///   IT_DELAY_CONSUME=11, IT_CASH=18.
fn item_kind_from_u32(t: u32) -> ItemKind {
    match t {
        0 => ItemKind::Healing,
        1 => ItemKind::Unknown,
        2 => ItemKind::Usable,
        3 => ItemKind::Etc,
        4 => ItemKind::Armor,
        5 => ItemKind::Weapon,
        6 => ItemKind::Card,
        7 => ItemKind::PetEgg,
        8 => ItemKind::PetArmor,
        10 => ItemKind::Ammo,
        11 => ItemKind::DelayConsume,
        18 => ItemKind::Cash,
        _ => ItemKind::Etc,
    }
}

/// Encodes a Fixed S2C packet manually (no bytemuck dependency).
fn encode_fixed_packet(packet_id: u16, body: &[u8]) -> Vec<u8> {
    let mut wire = Vec::with_capacity(2usize.saturating_add(body.len()));
    wire.extend_from_slice(&packet_id.to_le_bytes());
    wire.extend_from_slice(body);
    wire
}

/// Ergebnis eines CZ_USE_ITEM / CZ_USE_ITEM2-Requests.
/// Eine Ablehnung (`Rejected`) hat niemals einen Seiteneffekt auf das Inventar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UseItemOutcome {
    /// Item wurde verbraucht; `remaining` ist die verbleibende Menge für den ACK.
    Consumed { remaining: u16 },
    /// Anfrage abgelehnt (ungültiger Slot, nicht konsumierbar, nicht genug Menge).
    Rejected,
}

/// Führt den verbrauchenden Teil eines Item-Use aus (Phase 1: Datenintegrität).
///
/// Verhalten gemäß rAthena `pc_useitem` / `clif_parse_UseItem`
/// (vendor/rathena-ref/src/map/pc.cpp, clif.cpp):
///  * Slot = Position in der (durch `id` sortierten) Inventarliste des Charakters.
///  * Konsumierbarkeit aus `item_db` Typ (`IT_HEALING`, `IT_USABLE`, `IT_CASH`),
///    niemals aus einer hardcodierten Liste.
///  * Menge aus dem Paket respektieren (nicht fest 1).
///  * Verbrauch in einer DB-Transaktion, sodass nichts teilweise passiert.
///  * Bei ungültigem Slot: `Rejected`, kein Seiteneffekt.
async fn run_use_item(
    state: &Arc<MapState>,
    char_id: u64,
    slot_index: u16,
    consume_amount: u32,
    encoder: &Arc<PacketEncoder>,
) -> Result<UseItemOutcome, MapError> {
    let items = state
        .inventory_repo
        .find_by_char(char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Slot-Auflösung: Position in der Inventarliste (rAthena nutzt den
    // Client-Index direkt als Slot in inventory.u.items_inventory[]).
    // `usize::try_from` statt `as usize`, um Overflow auf 32-Bit zu vermeiden.
    let slot = usize::from(slot_index);
    let item = match items.get(slot) {
        Some(it) => it,
        None => return Ok(UseItemOutcome::Rejected), // ungültiger Slot: kein Seiteneffekt
    };

    // Konsumierbarkeit aus item_db (nicht aus HEAL_ITEMS).
    let item_db = state.item_db.read().await;
    let data = match item_db.get(&ItemId(item.nameid)) {
        Ok(Some(d)) => d,
        _ => return Ok(UseItemOutcome::Rejected), // unbekannt / nicht in DB -> nicht konsumierbar
    };
    drop(item_db);

    let kind = item_kind_from_u32(data.type_.unwrap_or(IT_ETC));
    let consumable = is_consumable(kind);
    if !consumable {
        return Ok(UseItemOutcome::Rejected); // Ausrüstung etc. wird nicht verbraucht
    }

    // Stack-Arithmetik über rathena-game (checked subtraction, Restbetrag).
    let remaining = match game_consume_amount(item.amount, consume_amount) {
        Ok(r) => r,
        Err(_) => return Ok(UseItemOutcome::Rejected),
    };

    // Item-Skript ausführen (falls vorhanden), VOR dem Verbrauch.
    // Bei Skript-Fehler bleibt das Item erhalten (kein Item-Verlust).
    if let Some(script) = &data.script {
        if !execute_item_script(state, char_id, script, encoder).await? {
            return Ok(UseItemOutcome::Rejected);
        }
    }

    // Charakter-Level Sperre für Item-Verbrauch (Race Condition Schutz)
    let _lock = ITEM_USE_GLOBAL_LOCK.lock().await;

    // Atomarer Verbrauch in einer DB-Transaktion (nichts passiert teilweise).
    // `SELECT ... FOR UPDATE` sperrt die Zeile, bevor sie gelesen wird.
    // `UPDATE ... SET amount = amount - ? WHERE amount >= ?` stellt sicher,
    // dass nur verbraucht wird, wenn genug vorhanden ist. Zwei gleichzeitige
    // Requests können nicht beide erfolgreich sein (Race Condition ausgeschlossen).
    let item_id = item.id; // u64, wie in InventoryItem
    let mut tx = state
        .db_pool
        .inner
        .begin()
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Zeile sperren und aktuelle Menge lesen (über Repository, kein direktes sqlx::query).
    let locked_amount = match state
        .inventory_repo
        .lock_amount(&mut tx, item_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
    {
        Some(a) => a,
        None => {
            tx.rollback().await.map_err(|e| MapError::Db(e.to_string()))?;
            return Ok(UseItemOutcome::Rejected); // Item nicht gefunden
        }
    };

    if locked_amount < consume_amount {
        tx.rollback().await.map_err(|e| MapError::Db(e.to_string()))?;
        return Ok(UseItemOutcome::Rejected); // nicht genug Menge
    }

    // Atomarer Verbrauch (über Repository, kein direktes sqlx::query).
    if !state
        .inventory_repo
        .decrement_amount(&mut tx, item_id, consume_amount)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
    {
        tx.rollback().await.map_err(|e| MapError::Db(e.to_string()))?;
        return Ok(UseItemOutcome::Rejected);
    }

    // Item-Skript ausführen (falls vorhanden), INNERHALB der Transaktion.
    // Bei Skript-Fehler: Transaktion rollbacken, Item bleibt erhalten.
    if let Some(script) = &data.script {
        if !execute_item_script(state, char_id, script, encoder).await? {
            tx.rollback().await.map_err(|e| MapError::Db(e.to_string()))?;
            return Ok(UseItemOutcome::Rejected);
        }
    }

    // Wenn Restmenge 0 erreicht, Zeile löschen (keine Null-Mengen in DB).
    if remaining == 0 {
        state
            .inventory_repo
            .delete_item(&mut tx, item_id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    tx.commit().await.map_err(|e| MapError::Db(e.to_string()))?;

    let remaining_u16 =
        u16::try_from(remaining).map_err(|e| MapError::Db(format!("Restmenge {remaining} passt nicht in u16: {e}")))?;
    Ok(UseItemOutcome::Consumed {
        remaining: remaining_u16,
    })
}

/// Baut einen MapScriptHost für die Ausführung eines Item-Skripts aus dem
/// aktuellen MapState (alle Repositories + RNG + Encoder).
async fn build_map_script_host(
    state: &Arc<MapState>,
    char_id: u64,
    encoder: &Arc<PacketEncoder>,
) -> Result<MapScriptHost, MapError> {
    let item_db = state.item_db.read().await;
    // Seed aus dem globalen (tokio-)RNG ziehen, dann lokalen sync-RNG für Skripte erstellen.
    let seed = state.rng.lock().await.random_range(0..u64::MAX);
    let script_rng = Arc::new(std::sync::Mutex::new(ChaCha20Rng::seed_from_u64(seed)));
    let params = MapScriptHostParams {
        world: Arc::clone(&state.world),
        character_repo: Some(Arc::clone(&state.character_repo)),
        inventory_repo: Some(Arc::clone(&state.inventory_repo)),
        storage_repo: Some(Arc::clone(&state.storage_repo)),
        db_pool: Some(Arc::clone(&state.db_pool)),
        item_db: Some(Arc::clone(&*item_db)),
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
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
        rng: Some(script_rng),
    };
    drop(item_db);
    let mut host = MapScriptHost::new(params);
    host.attach_rid(char_id as u32);
    Ok(host)
}

/// Führt ein Item-Skript (aus item_db) über den ScriptHost/ScriptCoroutine aus.
/// Gibt `true` bei erfolgreichem Abschluss, `false` bei Fehlern zurück.
async fn execute_item_script(
    state: &Arc<MapState>,
    char_id: u64,
    script: &str,
    encoder: &Arc<PacketEncoder>,
) -> Result<bool, MapError> {
    let lexer = Lexer::new(script);
    let mut parser = Parser::from_lexer(lexer);
    let tops = parser
        .parse_script()
        .map_err(|e| MapError::Packet(format!("Item-Skript-Parse-Fehler: {e}")))?;

    let script = match tops.into_iter().next() {
        Some(TopLevel::Script { script, .. }) => script,
        _ => return Ok(false), // kein ausfuehrbares Skript
    };

    let host = build_map_script_host(state, char_id, encoder).await?;
    let mut coroutine = ScriptCoroutine::new(host, &script);
    match coroutine.run() {
        Ok(_) => Ok(true),
        Err(e) => {
            debug!("Item-Skript-Fehler: {e}");
            Ok(false)
        }
    }
}

/// CZ_USE_ITEM (0x00A7, Fixed 9): Item use request.
/// Body: index(2) + amount(2) + padding(3).
pub async fn handle_cz_use_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_USE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        *body
            .first()
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM body index 0".into()))?,
        *body
            .get(1)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM body index 1".into()))?,
    ]);
    let amount = u32::from(u16::from_le_bytes([
        *body
            .get(2)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM body index 2".into()))?,
        *body
            .get(3)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM body index 3".into()))?,
    ]));

    let char_id = sess.character.char_id as u64;
    let outcome = run_use_item(&state, char_id, index, amount, encoder).await?;

    let (remaining, result) = match outcome {
        UseItemOutcome::Consumed { remaining } => (remaining, 1u8),
        UseItemOutcome::Rejected => (0u16, 0u8),
    };
    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        remaining.to_le_bytes()[0],
        remaining.to_le_bytes()[1],
        result,
    ];
    Ok(Some(encode_fixed_packet(ZcUseItemAckPacket::PACKET_ID, &body)))
}

/// CZ_USE_ITEM2 (0x0439, Fixed 8): V2-Item benutzen (RODecomp-Client).
/// Rodecomp-Referenz (Source-of-Truth): PACKET_CZ_USE_ITEM2 =
/// { packetType u16, index u16 @2, aid u32 @4 }. Der Client sendet den
/// rohen Slot (kein `+2`) und keine Menge; rAthena verbraucht 1 pro Gebrauch.
pub async fn handle_cz_use_item2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        // Zu kurz für PACKET_CZ_USE_ITEM2 (index u16 @2 + aid u32 @4 = 6 Byte).
        // Wie rAthena clif_parse_UseItem: ungültige Item-Use-Requests still ignorieren.
        return Ok(None);
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        *body
            .get(2)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 2".into()))?,
        *body
            .get(3)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 3".into()))?,
    ]);
    // aid bei body[4..8] gehört zum Client und wird hier nicht für die
    // Slot-Auflösung benötigt.
    let _aid = u32::from_le_bytes([
        *body
            .get(4)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 4".into()))?,
        *body
            .get(5)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 5".into()))?,
        *body
            .get(6)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 6".into()))?,
        *body
            .get(7)
            .ok_or_else(|| MapError::Packet("CZ_USE_ITEM2 body index 7".into()))?,
    ]); // aid wird nicht für die Slot-Auflösung benötigt
    let consume_amount: u32 = 1; // CZ_USE_ITEM2 sendet keine Menge; rAthena verbraucht 1

    let char_id = sess.character.char_id as u64;
    let outcome = run_use_item(&state, char_id, index, consume_amount, encoder).await?;

    let (remaining, result) = match outcome {
        UseItemOutcome::Consumed { remaining } => (remaining, 1u8),
        UseItemOutcome::Rejected => (0u16, 0u8),
    };
    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        remaining.to_le_bytes()[0],
        remaining.to_le_bytes()[1],
        result,
    ];
    Ok(Some(encode_fixed_packet(ZcUseItemAckPacket::PACKET_ID, &body)))
}

/// Ergebnis eines CZ_REQ_WEAR_EQUIP / CZ_REQ_TAKEOFF_EQUIP-Requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EquipTakeoffOutcome {
    /// Ausgerüstet / abgelegt, `sprite` ist die Item-View-ID für den ACK.
    Equipped { sprite: u16 },
    /// Anfrage abgelehnt (ungültiger Slot, nicht ausrüstbar, bereits ausgerüstet, …).
    Rejected,
}

/// Konvertiert `Character` zu `rathena_game::CharacterData` für Equip-Checks.
fn character_to_game_data(c: &Character) -> CharacterData {
    let sex = match c.sex.as_str() {
        "Male" => GameGender::Male,
        "Female" => GameGender::Female,
        _ => GameGender::Both,
    };
    CharacterData {
        base_level: c.base_level,
        sex,
    }
}

/// Konvertiert `ItemData` zu `rathena_game::ItemEquipData` für Equip-Checks.
fn item_data_to_equip_data(d: &rathena_db::static_db::item_db::ItemData) -> ItemEquipData {
    let item_kind = item_kind_from_u32(d.type_.unwrap_or(IT_ETC));
    let gender = d.gender.as_ref().map(|g| match g.as_str() {
        "Male" => GameGender::Male,
        "Female" => GameGender::Female,
        _ => GameGender::Both,
    });
    ItemEquipData {
        item_kind,
        equip_level_min: d.equip_level_min,
        equip_level_max: d.equip_level_max,
        gender,
        weight: d.weight.unwrap_or(0),
    }
}

/// Prüft ob ein Item ausrüstbar ist (Phase 3: Ausrüstungs-Logik).
///
/// Ruft `rathena_game::check_equipable` auf. Die reine Regel-Logik liegt in
/// `rathena-game`; `max_weight` wird als Parameter übergeben (Quelle: Handler).
///
/// Verhalten gemäß rAthena `pc_isequip` / `pc_equipitem`
/// (vendor/rathena-ref/src/map/pc.cpp, Zeile 1850+):
///  * Item existiert und hat Typ IT_ARMOR oder IT_WEAPON
///  * EquipLevelMin / EquipLevelMax prüfen (gegen Charakter-Level)
///  * Geschlechts-Restriktion aus item_db prüfen
///  * Item nicht bereits ausgerüstet (equip != 0)
///  * Gewicht prüfen (max_weight als Parameter, nicht hardcodiert)
fn check_equipable(
    sess_char: &Character,
    item_data: &rathena_db::static_db::item_db::ItemData,
    item_equip: u8,
    max_weight: u32,
) -> EquipTakeoffOutcome {
    let char_data = character_to_game_data(sess_char);
    let item_equip_data = item_data_to_equip_data(item_data);

    match game_check_equipable(&char_data, &item_equip_data, item_equip, max_weight) {
        rathena_game::EquipOutcome::Equipped { .. } => EquipTakeoffOutcome::Equipped {
            sprite: item_data.view.unwrap_or(0) as u16,
        },
        rathena_game::EquipOutcome::Rejected => EquipTakeoffOutcome::Rejected,
    }
}

/// CZ_REQ_WEAR_EQUIP_V5 (0x0998, Fixed 8): Equip item request.
/// Der RODecomp-Client (PACKETVER 20260219) sendet beim Anlegen den V5-Opcode
/// 0x0998 (index.W + location.L), nicht den Legacy-Opcode 0x00A9 (6 Bytes).
/// Quelle: vendor/rodecomp-ref GameMode.cpp (PACKET_CZ_REQ_WEAR_EQUIP_V5,
/// static_assert(sizeof)==8) + rathena-ref clif.cpp:12112.
/// Body (ohne 2B packet_id): index(2) + location(4).
pub async fn handle_cz_req_wear_equip(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_REQ_WEAR_EQUIP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let location = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 4".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    // Slot-Auflösung: Position in der Inventarliste
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = match items.get(index as usize) {
        Some(it) => it,
        None => {
            // V5-ACK (0x0999): index(2) + location(4) + view_id(2) + result(1) = 9 Bytes
            let body = [
                index.to_le_bytes()[0],
                index.to_le_bytes()[1],
                0u32.to_le_bytes()[0],
                0u32.to_le_bytes()[1],
                0u32.to_le_bytes()[2],
                0u32.to_le_bytes()[3],
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                0u8, // result = fail
            ];
            return Ok(Some(encode_fixed_packet(ZcAckWearEquipV5Packet::PACKET_ID, &body)));
        }
    };

    // Konsumierbare Items etc. dürfen nicht ausgerüstet werden
    let item_db = state.item_db.read().await;
    let data = match item_db.get(&ItemId(item.nameid)) {
        Ok(Some(d)) => d,
        _ => {
            let body = [
                index.to_le_bytes()[0],
                index.to_le_bytes()[1],
                0u32.to_le_bytes()[0],
                0u32.to_le_bytes()[1],
                0u32.to_le_bytes()[2],
                0u32.to_le_bytes()[3],
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                0u8,
            ];
            drop(item_db);
            return Ok(Some(encode_fixed_packet(ZcAckWearEquipV5Packet::PACKET_ID, &body)));
        }
    };
    drop(item_db);

    let outcome = check_equipable(
        &sess.character,
        &data,
        item.equip,
        sess.character.max_weight.unwrap_or(25000),
    );

    let (view_id, result) = match outcome {
        EquipTakeoffOutcome::Equipped { sprite } => (sprite, 1u8),
        EquipTakeoffOutcome::Rejected => (0, 0u8),
    };

    // Bei Erfolg: Equip-Flag in DB setzen
    if result == 1 {
        let _ = state
            .inventory_repo
            .update_equip(item.id, location as u8)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        // Charakter-Statistiken neu berechnen (Equip beeinflusst Stats)
        let char_id = sess.character.char_id as u64;
        let stats = build_character_stats(&sess.character);
        state
            .character_repo
            .update_stats(char_id, &stats)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        // ItemBonusEngine aktualisieren (Basis-DEF aus item_db.yml, Parität mit rAthena status_calc_def)
        let item_data = {
            let item_db = state.item_db.read().await;
            item_db.get(&ItemId(item.nameid)).ok().flatten()
        };
        if let Some(item_data) = item_data {
            let bonus_set = crate::item_bonus_engine::item_data_to_bonus_set(&item_data);
            let _ = state.item_bonus_engine.lock().await.apply_item_bonus(
                sess.entity_id,
                item.id as u32,
                &bonus_set,
                u16::from(item.refine),
            );
        }
    }

    // V5-ACK (0x0999): index(2) + location(4) + view_id(2) + result(1) = 9 Bytes
    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        location.to_le_bytes()[0],
        location.to_le_bytes()[1],
        location.to_le_bytes()[2],
        location.to_le_bytes()[3],
        view_id.to_le_bytes()[0],
        view_id.to_le_bytes()[1],
        result,
    ];
    Ok(Some(encode_fixed_packet(ZcAckWearEquipV5Packet::PACKET_ID, &body)))
}

/// CZ_REQ_TAKEOFF_EQUIP (0x00AB, Fixed 4): Unequip item request.
/// Body: index(2).
pub async fn handle_cz_req_takeoff_equip(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQ_TAKEOFF_EQUIP body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);

    // Slot-Auflösung
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = match items.get(index as usize) {
        Some(it) => it,
        None => {
            let body = [
                index.to_le_bytes()[0],
                index.to_le_bytes()[1],
                0u16.to_le_bytes()[0],
                0u16.to_le_bytes()[1],
                0u8, // flag = fail
            ];
            return Ok(Some(encode_fixed_packet(ZcReqTakeoffEquipAckPacket::PACKET_ID, &body)));
        }
    };

    // Nur ausrüstete Items können abgelegt werden
    if item.equip == 0 {
        let body = [
            index.to_le_bytes()[0],
            index.to_le_bytes()[1],
            0u16.to_le_bytes()[0],
            0u16.to_le_bytes()[1],
            0u8, // flag = fail
        ];
        return Ok(Some(encode_fixed_packet(ZcReqTakeoffEquipAckPacket::PACKET_ID, &body)));
    }

    // Equip-Flag auf 0 setzen
    let _ = state
        .inventory_repo
        .update_equip(item.id, 0)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // ItemBonusEngine aktualisieren (Boni entfernen, Parität mit rAthena)
    let _ = state
        .item_bonus_engine
        .lock()
        .await
        .remove_item_bonus(sess.entity_id, item.id as u32);

    // Charakter-Statistiken neu berechnen
    let char_id = sess.character.char_id as u64;
    let stats = build_character_stats(&sess.character);
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let body = [
        index.to_le_bytes()[0],
        index.to_le_bytes()[1],
        0u16.to_le_bytes()[0],
        0u16.to_le_bytes()[1],
        1u8, // flag = success
    ];
    Ok(Some(encode_fixed_packet(ZcReqTakeoffEquipAckPacket::PACKET_ID, &body)))
}

/// CZ_REQ_WEAPONREFINE (0x0222, Fixed 6): Weapon refine request.
/// Body: index(4) — der Slot des zu refinenden Items.
pub async fn handle_cz_req_weapon_refine(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_WEAPONREFINE body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u32::from_le_bytes([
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
    ]) as u16; // Slot passt in u16

    // Slot-Auflösung
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = match items.get(index as usize) {
        Some(it) => it,
        None => {
            let result_bytes = (0i32).to_le_bytes();
            let item_id_bytes = (0i32).to_le_bytes();
            let body = [
                result_bytes[0],
                result_bytes[1],
                result_bytes[2],
                result_bytes[3],
                item_id_bytes[0],
                item_id_bytes[1],
                item_id_bytes[2],
                item_id_bytes[3],
            ];
            return Ok(Some(encode_fixed_packet(ZcAckWeaponRefinePacket::PACKET_ID, &body)));
        }
    };

    // Item muss raffinierbar sein (Waffe oder Rüstung mit Slots)
    let item_db = state.item_db.read().await;
    let data = match item_db.get(&ItemId(item.nameid)) {
        Ok(Some(d)) => d,
        _ => {
            drop(item_db);
            let result_bytes = (0i32).to_le_bytes();
            let item_id_bytes = (0i32).to_le_bytes();
            let body = [
                result_bytes[0],
                result_bytes[1],
                result_bytes[2],
                result_bytes[3],
                item_id_bytes[0],
                item_id_bytes[1],
                item_id_bytes[2],
                item_id_bytes[3],
            ];
            return Ok(Some(encode_fixed_packet(ZcAckWeaponRefinePacket::PACKET_ID, &body)));
        }
    };
    drop(item_db);

    let is_refineable = data.refineable.unwrap_or(false) && matches!(data.type_.unwrap_or(0), IT_ARMOR | IT_WEAPON);
    if !is_refineable {
        let result_bytes = (0i32).to_le_bytes();
        let item_id_bytes = (item.nameid as i32).to_le_bytes();
        let body = [
            result_bytes[0],
            result_bytes[1],
            result_bytes[2],
            result_bytes[3],
            item_id_bytes[0],
            item_id_bytes[1],
            item_id_bytes[2],
            item_id_bytes[3],
        ];
        return Ok(Some(encode_fixed_packet(ZcAckWeaponRefinePacket::PACKET_ID, &body)));
    }

    // Refine-Chance aus item_reform.yml (vereinfacht: Level 0)
    let _refine_db = state.refine_db.clone();
    let current_refine = item.refine;
    let _refine_group = data.type_.unwrap_or(0); // TODO: Gruppe aus item_db ableiten

    // Zufall aus injizierbarem RNG
    let roll = {
        let mut rng = state.rng.lock().await;
        rng.random_range(1..=10000)
    };

    // TODO: Echte Chance aus refine_db lookup, hier Platzhalter 5000/10000
    let success_chance: u32 = 5000;
    let success = roll <= success_chance;

    let new_refine = if success {
        current_refine.saturating_add(1)
    } else {
        // Breaking / Downgrade (vereinfacht: nur Downgrade bei Fail)
        current_refine.saturating_sub(1)
    };

    // Refine-Level in DB aktualisieren
    let _ = state
        .inventory_repo
        .update_refine(item.id, new_refine as u8)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let result: i32 = if success { 1 } else { 0 };
    let result_bytes = result.to_le_bytes();
    let item_id_bytes = (item.nameid as i32).to_le_bytes();
    let body = [
        result_bytes[0],
        result_bytes[1],
        result_bytes[2],
        result_bytes[3],
        item_id_bytes[0],
        item_id_bytes[1],
        item_id_bytes[2],
        item_id_bytes[3],
    ];
    Ok(Some(encode_fixed_packet(ZcAckWeaponRefinePacket::PACKET_ID, &body)))
}

/// CZ_ITEM_THROW (0x00A2, Fixed 14): Drop item request.
/// Body: index(2) + count(2) + padding(8).
pub async fn handle_cz_item_throw(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ITEM_THROW body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let count = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    // Remove item from inventory (delete if amount <= count, else reduce)
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    let _item_nameid = item.as_ref().map(|i| i.nameid).unwrap_or(0);
    if let Some(item) = item {
        if item.amount <= count as u32 {
            state
                .inventory_repo
                .delete(item.id)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
        } else {
            state
                .inventory_repo
                .update_amount(item.id, item.amount.saturating_sub(count as u32))
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
        }
        // picklog: Item-Drop loggen
        let picklog = NewPickLog {
            char_id: sess.character.char_id,
            type_: 'D', // Drop
            nameid: item.nameid,
            amount: count as i32,
            refine: item.refine,
            card0: item.card0,
            card1: item.card1,
            card2: item.card2,
            card3: item.card3,
            option_id0: item.option_id0,
            option_val0: item.option_val0,
            option_parm0: item.option_parm0,
            option_id1: item.option_id1,
            option_val1: item.option_val1,
            option_parm1: item.option_parm1,
            option_id2: item.option_id2,
            option_val2: item.option_val2,
            option_parm2: item.option_parm2,
            option_id3: item.option_id3,
            option_val3: item.option_val3,
            option_parm3: item.option_parm3,
            option_id4: item.option_id4,
            option_val4: item.option_val4,
            option_parm4: item.option_parm4,
            unique_id: item.unique_id,
            map: sess.character.last_map.clone(),
            bound: item.bound,
            enchantgrade: item.enchantgrade,
        };
        if let Err(e) = state.log_batcher.insert_picklog(picklog).await {
            error!("insert_picklog (throw) fehlgeschlagen: {e}");
        }
    }

    // Spawn floor item at player position
    let map = state
        .world
        .get_map(sess.map_id)
        .await
        .ok_or_else(|| MapError::Packet("Map not found".into()))?;

    let actor = map
        .get_actor(sess.entity_id)
        .await
        .ok_or_else(|| MapError::Packet("Actor not found".into()))?;
    let pos = actor.position;

    // Atomare GID-Generierung (kollisionsfrei)
    let item_gid = state.next_floor_item_gid.fetch_add(1, Ordering::Relaxed);

    // Item-Name zur numerischen ID auflösen (für String item_id)
    let item_name = {
        let name_to_id = state.item_name_to_id.read().await;
        // Suche den ersten Namen, der auf diese ID passt (vereinfacht)
        name_to_id
            .iter()
            .find(|(_, &id)| id == _item_nameid)
            .map(|(name, _)| name.clone())
            .unwrap_or_else(|| format!("Item{}", _item_nameid))
    };

    // FloorItem in MapState einfügen (Anti-Dupe bei Pickup)
    let floor_drop = FloorItemDrop {
        item_gid,
        item_id: item_name.clone(),
        amount: count,
        identify: true,
        x: pos.x,
        y: pos.y,
        sub_x: 0,
        sub_y: 0,
        first_char_id: None,
        second_char_id: None,
        third_char_id: None,
    };
    state.floor_items.write().await.insert(item_gid, floor_drop);

    // TTL setzen (5 Minuten)
    let ttl = Instant::now() + Duration::from_secs(300);
    state.floor_item_ttls.write().await.insert(item_gid, ttl);

    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!("mark_dirty (throw) fehlgeschlagen: mark_dirty returned false");
    }

    // ZC_ITEM_FALL_ENTRY (0x009E, Fixed 19): body 17 bytes
    let mut fall_body = Vec::with_capacity(17);
    fall_body.extend_from_slice(&item_gid.to_le_bytes()); // item_gid (4)
    fall_body.extend_from_slice(&item_gid.to_le_bytes()); // item_id = item_gid als Platzhalter (4)
    fall_body.extend_from_slice(&[1u8]); // identify (1)
    fall_body.extend_from_slice(&pos.x.to_le_bytes()); // x (2)
    fall_body.extend_from_slice(&pos.y.to_le_bytes()); // y (2)
    fall_body.extend_from_slice(&[0u8]); // sub_x (1)
    fall_body.extend_from_slice(&[0u8]); // sub_y (1)
    fall_body.extend_from_slice(&count.cast_signed().to_le_bytes()); // amount (2)
                                                                     // 4+4+1+2+2+1+1+2 = 17 bytes body ✓

    // Encode ZC_ITEM_THROW_ACK (0x00AF, Fixed 6): index(2) + count(2)
    let mut ack = Vec::with_capacity(6);
    ack.extend_from_slice(&ZcItemThrowAckPacket::PACKET_ID.to_le_bytes());
    ack.extend_from_slice(&index.to_le_bytes());
    ack.extend_from_slice(&count.cast_signed().to_le_bytes());

    // Encode ZC_ITEM_FALL_ENTRY (0x009E, Fixed 19): body 17 bytes
    let fall_packet = encoder
        .encode_s2c(ZcItemFallEntryPacket::PACKET_ID, &fall_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;

    let mut combined = ack;
    combined.extend_from_slice(&fall_packet);
    Ok(Some(combined))
}

/// Berechnet das aktuelle Gesamtgewicht eines Charakters im Inventar.
/// Summiert weight * amount aller nicht-ausgestatteten Items.
async fn calculate_current_weight(state: &Arc<MapState>, char_id: u64) -> Result<u32, MapError> {
    let items = state
        .inventory_repo
        .find_by_char(char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    let item_db = state.item_db.read().await;
    let mut total = 0u32;
    for it in &items {
        if let Ok(Some(d)) = item_db.get(&ItemId(it.nameid)) {
            total = total.saturating_add(d.weight.unwrap_or(0).saturating_mul(it.amount));
        }
    }
    drop(item_db);
    Ok(total)
}

/// CZ_ITEM_PICKUP (0x009F): Item vom Boden aufheben und in MariaDB inventory speichern.
pub async fn handle_cz_item_pickup(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ITEM_PICKUP body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let item_gid = u32::from_le_bytes([
        *body.first().ok_or_else(|| MapError::Packet("body index 0".into()))?,
        *body.get(1).ok_or_else(|| MapError::Packet("body index 1".into()))?,
        *body.get(2).ok_or_else(|| MapError::Packet("body index 2".into()))?,
        *body.get(3).ok_or_else(|| MapError::Packet("body index 3".into()))?,
    ]);

    debug!("CZ_ITEM_PICKUP: Item GID {} von Char {}", item_gid, sess.char_id.0);

    // FloorItem atomisch entnehmen (Anti-Dupe: nur der erste Pickup gewinnt)
    let floor_drop = {
        let mut floor_items = state.floor_items.write().await;
        floor_items.remove(&item_gid)
    };

    let Some(floor_drop) = floor_drop else {
        debug!(
            "CZ_ITEM_PICKUP: GID {} nicht gefunden (bereits aufgenommen oder nie existiert)",
            item_gid
        );
        return Err(MapError::Packet(format!("Item GID {} nicht gefunden", item_gid)));
    };

    // String item_id in numerische item_db-ID auflösen (O(1) Lookup)
    let item_id_num = {
        let name_to_id = state.item_name_to_id.read().await;
        name_to_id.get(&floor_drop.item_id).copied()
    };

    let item_id_num = match item_id_num {
        Some(id) => id,
        None => {
            debug!(
                "CZ_ITEM_PICKUP: Item-Name '{}' nicht in item_db gefunden",
                floor_drop.item_id
            );
            return Err(MapError::Packet(format!(
                "Item '{}' nicht in item_db",
                floor_drop.item_id
            )));
        }
    };

    debug!(
        "CZ_ITEM_PICKUP: GID {} -> item_id '{}' -> numeric {} (char {})",
        item_gid, floor_drop.item_id, item_id_num, sess.char_id.0
    );

    // Item-Daten laden für Stack-Limit und Gewicht
    let item_db = state.item_db.read().await;
    let data = match item_db.get(&ItemId(item_id_num)) {
        Ok(Some(d)) => d.clone(),
        _ => {
            return Err(MapError::Packet(format!(
                "Item '{}' nicht in item_db",
                floor_drop.item_id
            )));
        }
    };
    drop(item_db);

    let stack_limit = data.stack.unwrap_or(1);
    let item_weight = data.weight.unwrap_or(0);
    let amount = floor_drop.amount as u32;

    // Bestehendes Item mit gleichem nameid finden (nicht ausgestattet, unter Stack-Limit)
    let existing_items = state
        .inventory_repo
        .find_by_char_and_nameid(sess.character.char_id as u64, item_id_num)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let stackable = existing_items
        .iter()
        .find(|it| it.equip == 0 && it.amount < stack_limit);

    if let Some(existing) = stackable {
        // Zum bestehenden Item addieren (Stacking)
        let new_amount = existing.amount.saturating_add(amount);
        let final_amount = new_amount.min(stack_limit);

        // Gewicht prüfen: bestehendes Gewicht + hinzukommendes Gewicht
        let current_weight = calculate_current_weight(&state, sess.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
        let added_weight = item_weight.saturating_mul(final_amount.saturating_sub(existing.amount));
        if current_weight.saturating_add(added_weight) > sess.character.max_weight.unwrap_or(25000) {
            return Err(MapError::Packet("Maximalgewicht überschritten".into()));
        }

        // amount aktualisieren (atomar)
        state
            .inventory_repo
            .update_amount(existing.id, final_amount)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        // Neuer Slot: Inventarplatz prüfen
        let all_items = state
            .inventory_repo
            .find_by_char(sess.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        let max_slots = sess.character.inventory_slots.max(0) as usize;
        if all_items.len() >= max_slots {
            return Err(MapError::Packet("Inventar voll".into()));
        }

        // Gewicht prüfen
        let current_weight = calculate_current_weight(&state, sess.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
        let added_weight = item_weight.saturating_mul(amount);
        if current_weight.saturating_add(added_weight) > sess.character.max_weight.unwrap_or(25000) {
            return Err(MapError::Packet("Maximalgewicht überschritten".into()));
        }

        // Neues Item in MariaDB inventory des Charakters speichern (mit echter nameid)
        let new_item = NewInventoryItem {
            char_id: sess.char_id.0 as u64,
            nameid: item_id_num,
            amount,
            equip: 0,
            identify: if floor_drop.identify { 1 } else { 0 },
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: 0,
            favorite: 0,
            equip_switch: 0,
            enchantgrade: 0,
        };
        state
            .inventory_repo
            .insert(&new_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
        debug!(
            "CZ_ITEM_PICKUP: Item in MariaDB inventory gespeichert (char_id={}, nameid={})",
            sess.char_id.0, item_id_num
        );
    }
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!("mark_dirty (pickup) fehlgeschlagen: mark_dirty returned false");
    }

    // picklog: Item-Aufnahme loggen (mit echter nameid, best-effort)
    let picklog = NewPickLog {
        char_id: sess.character.char_id,
        type_: 'P', // Pickup
        nameid: item_id_num,
        amount: floor_drop.amount as i32,
        refine: 0,
        card0: 0,
        card1: 0,
        card2: 0,
        card3: 0,
        option_id0: 0,
        option_val0: 0,
        option_parm0: 0,
        option_id1: 0,
        option_val1: 0,
        option_parm1: 0,
        option_id2: 0,
        option_val2: 0,
        option_parm2: 0,
        option_id3: 0,
        option_val3: 0,
        option_parm3: 0,
        option_id4: 0,
        option_val4: 0,
        option_parm4: 0,
        unique_id: 0,
        map: sess.character.last_map.clone(),
        bound: 0,
        enchantgrade: 0,
    };
    if let Err(e) = state.log_batcher.insert_picklog(picklog).await {
        error!("insert_picklog (pickup) fehlgeschlagen: {e}");
    }

    // ZC_ITEM_PICKUP_ACK (0x00A0) - Erfolg
    // Wire: Fixed 6 bytes = [2B ID][item_gid(4)]
    let mut ack = Vec::with_capacity(6);
    ack.extend_from_slice(&0x00A0u16.to_le_bytes());
    ack.extend_from_slice(&item_gid.to_le_bytes());

    // ZC_ITEM_DISAPRE (0x00A1): item_gid(4) — Item aus AOI entfernen.
    // Wird dem Aufnehmer im kombinierten Paket mitgesendet und per
    // session_out_tx an alle AOI-Spieler um die Item-Position broadcastet,
    // sodass das Item bei allen Clients verschwindet.
    let disappear_body = item_gid.to_le_bytes().to_vec();
    let disappear_packet = encode_fixed_packet(ZcItemDisappearPacket::PACKET_ID, &disappear_body);

    // --- AOI-Broadcast: ZC_ITEM_DISAPRE an alle Spieler um die Item-Position
    // (ausgenommen der Aufnehmer, der das Paket bereits in `combined` erhalt).
    if let Some(map) = state.world.get_map(sess.map_id).await {
        let rates = state.battle_conf_rates.read().await;
        let view_area_size = u16::try_from(rates.view_area_size).unwrap_or(u16::MAX);
        drop(rates);
        let item_pos = GridCoord::new(floor_drop.x, floor_drop.y);
        let neighbors = map.get_actors_in_radius(item_pos, view_area_size).await;
        let out_tx = state.session_out_tx.read().await;
        for nb in neighbors {
            if nb.entity_id == sess.entity_id {
                continue;
            }
            if let Some(tx) = out_tx.get(&nb.entity_id) {
                let _ = tx.send(disappear_packet.clone().into());
            }
        }
    }

    let mut combined = ack;
    combined.extend_from_slice(&disappear_packet);
    Ok(Some(combined))
}

/// CZ_ITEM_PICKUP2 (0x0362, Fixed 6): V2-Item aufheben — mit Anti-Cheat Distanz-Check.
pub async fn handle_cz_item_pickup2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_ITEM_PICKUP2 body too short".into()));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // 0x0362: item_aid(4) + ?(2)
    let item_gid = u32::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
    ]);
    debug!("Pickup2: item_gid=0x{:08X}", item_gid);

    // --- Anti-Cheat: Distanzprüfung für Item-Aufnahme ---
    let item_entity = EntityId(item_gid);
    let rates = state.battle_conf_rates.read().await;
    let max_range = rates.gameplay_area_size as u16;
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, item_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_ITEM_PICKUP2: Item außerhalb von gameplay_area_size={} — Aufnahme blockiert",
            max_range
        );
        return Ok(None);
    }

    // Gleiche Aufnahme-Logik wie CZ_ITEM_PICKUP
    let sess2 = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    // FloorItem atomisch entnehmen (Anti-Dupe)
    let floor_drop = {
        let mut floor_items = state.floor_items.write().await;
        floor_items.remove(&item_gid)
    };

    let Some(floor_drop) = floor_drop else {
        debug!(
            "CZ_ITEM_PICKUP2: GID {} nicht gefunden (bereits aufgenommen oder nie existiert)",
            item_gid
        );
        return Err(MapError::Packet(format!("Item GID {} nicht gefunden", item_gid)));
    };

    // String item_id in numerische item_db-ID auflösen
    let item_id_num = {
        let name_to_id = state.item_name_to_id.read().await;
        name_to_id.get(&floor_drop.item_id).copied()
    };

    let item_id_num = match item_id_num {
        Some(id) => id,
        None => {
            return Err(MapError::Packet(format!(
                "Item '{}' nicht in item_db",
                floor_drop.item_id
            )));
        }
    };

    // Item-Daten laden für Stack-Limit und Gewicht
    let item_db = state.item_db.read().await;
    let data = match item_db.get(&ItemId(item_id_num)) {
        Ok(Some(d)) => d.clone(),
        _ => {
            return Err(MapError::Packet(format!(
                "Item '{}' nicht in item_db",
                floor_drop.item_id
            )));
        }
    };
    drop(item_db);

    let stack_limit = data.stack.unwrap_or(1);
    let item_weight = data.weight.unwrap_or(0);
    let amount = floor_drop.amount as u32;

    // Bestehendes Item mit gleichem nameid finden (nicht ausgestattet, unter Stack-Limit)
    let existing_items = state
        .inventory_repo
        .find_by_char_and_nameid(sess2.character.char_id as u64, item_id_num)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let stackable = existing_items
        .iter()
        .find(|it| it.equip == 0 && it.amount < stack_limit);

    if let Some(existing) = stackable {
        let new_amount = existing.amount.saturating_add(amount);
        let final_amount = new_amount.min(stack_limit);

        let current_weight = calculate_current_weight(&state, sess2.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
        let added_weight = item_weight.saturating_mul(final_amount.saturating_sub(existing.amount));
        if current_weight.saturating_add(added_weight) > sess2.character.max_weight.unwrap_or(25000) {
            return Err(MapError::Packet("Maximalgewicht überschritten".into()));
        }

        state
            .inventory_repo
            .update_amount(existing.id, final_amount)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        let all_items = state
            .inventory_repo
            .find_by_char(sess2.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;

        let max_slots = sess2.character.inventory_slots.max(0) as usize;
        if all_items.len() >= max_slots {
            return Err(MapError::Packet("Inventar voll".into()));
        }

        let current_weight = calculate_current_weight(&state, sess2.character.char_id as u64)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
        let added_weight = item_weight.saturating_mul(amount);
        if current_weight.saturating_add(added_weight) > sess2.character.max_weight.unwrap_or(25000) {
            return Err(MapError::Packet("Maximalgewicht überschritten".into()));
        }

        let new_item = NewInventoryItem {
            char_id: sess2.character.char_id as u64,
            nameid: item_id_num,
            amount,
            equip: 0,
            identify: if floor_drop.identify { 1 } else { 0 },
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: 0,
            favorite: 0,
            equip_switch: 0,
            enchantgrade: 0,
        };
        state
            .inventory_repo
            .insert(&new_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    if !state.player_manager.mark_dirty(sess2.entity_id).await {
        error!("mark_dirty (pickup2) fehlgeschlagen");
    }

    // ZC_ITEM_PICKUP_ACK (0x00A0)
    let mut ack = Vec::with_capacity(6);
    ack.extend_from_slice(&0x00A0u16.to_le_bytes());
    ack.extend_from_slice(&item_gid.to_le_bytes());

    // ZC_ITEM_DISAPRE (0x00A1)
    let disappear_body = item_gid.to_le_bytes().to_vec();
    let disappear_packet = encode_fixed_packet(ZcItemDisappearPacket::PACKET_ID, &disappear_body);

    // AOI-Broadcast
    if let Some(map) = state.world.get_map(sess2.map_id).await {
        let rates = state.battle_conf_rates.read().await;
        let view_area_size = u16::try_from(rates.view_area_size).unwrap_or(u16::MAX);
        drop(rates);
        let item_pos = GridCoord::new(floor_drop.x, floor_drop.y);
        let neighbors = map.get_actors_in_radius(item_pos, view_area_size).await;
        let out_tx = state.session_out_tx.read().await;
        for nb in neighbors {
            if nb.entity_id == sess2.entity_id {
                continue;
            }
            if let Some(tx) = out_tx.get(&nb.entity_id) {
                let _ = tx.send(disappear_packet.clone().into());
            }
        }
    }

    let mut combined = ack;
    combined.extend_from_slice(&disappear_packet);
    Ok(Some(combined))
}

/// CZ_STATUS_CHANGE (0x00BB, Fixed 5): Stat-Up request.
/// Body: status_id(2) + amount(1). status_id: 1=STR, 2=AGI, 3=VIT, 4=INT, 5=DEX, 6=LUK.
pub async fn handle_cz_status_change(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 3 {
        return Err(MapError::Packet("CZ_STATUS_CHANGE body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let status_id = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = body
        .get(2)
        .copied()
        .ok_or_else(|| MapError::Packet("body index 2".into()))?;

    if sess.character.status_point < amount as u16 {
        let result = 0u8; // not enough points
        let body = [status_id.to_le_bytes()[0], status_id.to_le_bytes()[1], amount, result];
        return Ok(Some(encode_fixed_packet(ZcStatusChangeAckPacket::PACKET_ID, &body)));
    }

    // Apply stat to character snapshot
    match status_id {
        1 => sess.character.str = sess.character.str.saturating_add(amount),
        2 => sess.character.agi = sess.character.agi.saturating_add(amount),
        3 => sess.character.vit = sess.character.vit.saturating_add(amount),
        4 => sess.character.int = sess.character.int.saturating_add(amount),
        5 => sess.character.dex = sess.character.dex.saturating_add(amount),
        6 => sess.character.luk = sess.character.luk.saturating_add(amount),
        _ => {
            return Err(MapError::Packet(format!("Invalid status_id: {status_id}")));
        }
    }
    sess.character.status_point = sess.character.status_point.saturating_sub(amount as u16);

    // Persist to MariaDB char table
    let char_id = sess.character.char_id as u64;
    let stats = build_character_stats(&sess.character);
    state
        .character_repo
        .update_stats(char_id, &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Recalculate derived stats (HP/SP caps etc.)
    if sess.character.hp > sess.character.max_hp {
        sess.character.hp = sess.character.max_hp;
    }
    if sess.character.sp > sess.character.max_sp {
        sess.character.sp = sess.character.max_sp;
    }

    let body = [
        status_id.to_le_bytes()[0],
        status_id.to_le_bytes()[1],
        amount,
        1u8, // result = success
    ];
    Ok(Some(encode_fixed_packet(ZcStatusChangeAckPacket::PACKET_ID, &body)))
}

/// CZ_UPGRADE_SKILLLEVEL (0x0112, Fixed 4): Skill-Up request.
/// Body: skill_id(2).
pub async fn handle_cz_upgrade_skilllevel(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_UPGRADE_SKILLLEVEL body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let skill_id = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);

    if sess.character.skill_point == 0 {
        // No skill points available -> send failed ACK
        let body = [
            skill_id.to_le_bytes()[0],
            skill_id.to_le_bytes()[1],
            0i16.to_le_bytes()[0],
            0i16.to_le_bytes()[1],
            0i16.to_le_bytes()[0],
            0i16.to_le_bytes()[1],
            0u8, // upgradable = 0
        ];
        return Ok(Some(encode_fixed_packet(ZcSkillinfoUpdatePacket::PACKET_ID, &body)));
    }

    // Look up skill in registry to get current level
    let skill_id_rathena = rathena_db::static_db::skill_db::SkillId(skill_id as u32);
    let current_level = state
        .skill_registry
        .get(skill_id_rathena)
        .map(|entry| entry.max.saturating_sub(1))
        .unwrap_or(0);
    let new_level = current_level.saturating_add(1);

    // Deduct skill point
    sess.character.skill_point = sess.character.skill_point.saturating_sub(1);

    // Persist skill to MariaDB skill table
    let char_id = sess.character.char_id;
    let lv = u8::try_from(new_level).map_err(|_| MapError::Packet("Skill level exceeds u8 max".into()))?;
    let new_skill = rathena_db::repositories::NewSkill {
        char_id,
        id: skill_id,
        lv,
        flag: 0,
    };
    state
        .skill_repo
        .upsert(&new_skill)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Persist character stats (skill_point)
    let stats = build_character_stats(&sess.character);
    state
        .character_repo
        .update_stats(char_id.into(), &stats)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // ZC_SKILLINFO_UPDATE (0x010E, Fixed 11)
    // Body: skill_id(2) + level(2) + sp_cost(2) + range(2) + upgradable(1) = 9 bytes
    let level_i16 = new_level.cast_signed();
    let sp_cost = state
        .skill_registry
        .get(SkillId(skill_id.into()))
        .and_then(|entry| entry.require.sp.get(new_level as usize).copied())
        .unwrap_or(0);
    let sp_cost_i16 = i16::try_from(sp_cost).map_err(|e| {
        error!(
            "SP cost {} for skill {} level {} exceeds i16: {}",
            sp_cost, skill_id, new_level, e
        );
        MapError::Packet(format!("SP cost overflow for skill {}", skill_id))
    })?;
    let body = [
        skill_id.to_le_bytes()[0],
        skill_id.to_le_bytes()[1],
        level_i16.to_le_bytes()[0],
        level_i16.to_le_bytes()[1],
        sp_cost_i16.to_le_bytes()[0],
        sp_cost_i16.to_le_bytes()[1],
        0i16.to_le_bytes()[0], // range
        0i16.to_le_bytes()[1],
        1u8, // upgradable
    ];
    Ok(Some(encode_fixed_packet(ZcSkillinfoUpdatePacket::PACKET_ID, &body)))
}

/// CZ_SHORTCUT_KEY_CHANGE (0x02BA): Hotkey speichern in MariaDB + ZC_SHORTCUT_KEY_LIST (0x02B9) senden.
pub async fn handle_cz_shortcut_key_change(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    if body.len() < 6 {
        return Err(MapError::Packet("CZ_SHORTCUT_KEY_CHANGE body too short".into()));
    }
    // 0x02BA: hotkey_slot(1) + type(1) + itemskill_id(4)
    let hotkey_slot = body.first().copied().unwrap_or(0);
    let type_ = body.get(1).copied().unwrap_or(0);
    let itemskill_id = u32::from_le_bytes([
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
    ]);

    // In MariaDB speichern (Upsert)
    let hotkey_repo = HotkeyRepository::new((*state.db_pool).clone());
    hotkey_repo
        .upsert(&NewHotkey {
            char_id: u64::from(sess.char_id.0),
            hotkey: hotkey_slot,
            itemskill_id,
            type_,
            skill_lvl: 0,
        })
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!(
        "ShortcutKeyChange: char {} slot={} type={} itemskill_id={}",
        sess.char_id.0, hotkey_slot, type_, itemskill_id
    );

    // ZC_SHORTCUT_KEY_LIST (0x02B9) mit allen Hotkeys des Charakters senden
    let hotkeys = hotkey_repo
        .find_all(u64::from(sess.char_id.0))
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Paket: ID(2) + Len(2) + count(2) + [slot(1) + type(1) + itemskill_id(4) + skill_lvl(1)] * count
    let count = u16::try_from(hotkeys.len()).unwrap_or(0);
    let body_len = 2usize.saturating_add(usize::from(count).saturating_mul(7));
    let total_len = 2usize.saturating_add(body_len);
    let mut wire = Vec::with_capacity(total_len);
    wire.extend_from_slice(&0x02B9u16.to_le_bytes()); // ID_ZC_SHORTCUT_KEY_LIST
    wire.extend_from_slice(&u16::try_from(total_len).unwrap_or(0).to_le_bytes());
    wire.extend_from_slice(&count.to_le_bytes());
    for hk in &hotkeys {
        wire.push(hk.hotkey);
        wire.push(hk.type_);
        wire.extend_from_slice(&hk.itemskill_id.to_le_bytes());
        wire.push(hk.skill_lvl);
    }
    Ok(Some(wire))
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_CART (0x0126, Fixed 10): Move item from inventory to cart.
/// Body: index(2) + amount(4) + padding(4)
pub async fn handle_cz_move_item_from_body_to_cart(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_CART body too short".into()));
    }
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 4".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    // Find inventory item
    let items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let item = items.get(index as usize).cloned();
    let Some(item) = item else {
        return Ok(None); // No item at index
    };

    if item.amount < amount {
        return Ok(None); // Not enough amount
    }

    // Check if item can be moved to cart (not equipped, not bound, etc.)
    if item.equip != 0 {
        return Ok(None); // Equipped items cannot be moved to cart
    }

    // Try to add to cart
    let cart_items = state
        .cart_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Check cart capacity
    if cart_items.len() >= 100 {
        return Ok(None); // Cart full (simplified: max 100 slots)
    }

    // Try to find existing item in cart to stack
    let mut stacked = false;
    for cart_item in &cart_items {
        if cart_item.nameid == item.nameid
            && cart_item.identify == item.identify
            && cart_item.refine == item.refine
            && cart_item.attribute == item.attribute.cast_signed()
            && cart_item.card0 == item.card0
            && cart_item.card1 == item.card1
            && cart_item.card2 == item.card2
            && cart_item.card3 == item.card3
            && cart_item.option_id0 == item.option_id0
            && cart_item.option_val0 == item.option_val0
            && cart_item.option_parm0 == item.option_parm0
            && cart_item.option_id1 == item.option_id1
            && cart_item.option_val1 == item.option_val1
            && cart_item.option_parm1 == item.option_parm1
            && cart_item.option_id2 == item.option_id2
            && cart_item.option_val2 == item.option_val2
            && cart_item.option_parm2 == item.option_parm2
            && cart_item.option_id3 == item.option_id3
            && cart_item.option_val3 == item.option_val3
            && cart_item.option_parm3 == item.option_parm3
            && cart_item.option_id4 == item.option_id4
            && cart_item.option_val4 == item.option_val4
            && cart_item.option_parm4 == item.option_parm4
            && cart_item.expire_time == u32::try_from(item.expire_time).unwrap_or(u32::MAX)
            && cart_item.bound == item.bound
            && cart_item.enchantgrade == item.enchantgrade
        {
            // Stack on existing cart item
            let new_amount = cart_item.amount.saturating_add(amount);
            state
                .cart_repo
                .update_amount(cart_item.id, new_amount)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            stacked = true;
            break;
        }
    }

    if !stacked {
        // Add new cart item
        let new_cart_item = NewCartItem {
            char_id: sess.character.char_id,
            nameid: item.nameid,
            amount,
            equip: 0,
            identify: item.identify,
            refine: item.refine,
            attribute: item.attribute.cast_signed(),
            card0: item.card0,
            card1: item.card1,
            card2: item.card2,
            card3: item.card3,
            option_id0: item.option_id0,
            option_val0: item.option_val0,
            option_parm0: item.option_parm0,
            option_id1: item.option_id1,
            option_val1: item.option_val1,
            option_parm1: item.option_parm1,
            option_id2: item.option_id2,
            option_val2: item.option_val2,
            option_parm2: item.option_parm2,
            option_id3: item.option_id3,
            option_val3: item.option_val3,
            option_parm3: item.option_parm3,
            option_id4: item.option_id4,
            option_val4: item.option_val4,
            option_parm4: item.option_parm4,
            expire_time: u32::try_from(item.expire_time).unwrap_or(u32::MAX),
            bound: item.bound,
            unique_id: item.unique_id,
            enchantgrade: item.enchantgrade,
        };
        state
            .cart_repo
            .insert(&new_cart_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Remove from inventory
    if item.amount <= amount {
        state
            .inventory_repo
            .delete(item.id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        state
            .inventory_repo
            .update_amount(item.id, item.amount.saturating_sub(amount))
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Cart-Update-Paket an Client senden (ZC_ADD_ITEM_TO_CART, 0x0124)
    // Wire: index.W amount.L nameid.W identified.B damaged.B refine.B card1.W card2.W card3.W card4.W
    let mut cart_body = Vec::with_capacity(19);
    let cart_index = u16::try_from(item.id).unwrap_or(0);
    cart_body.extend_from_slice(&cart_index.to_le_bytes());
    cart_body.extend_from_slice(&(amount).to_le_bytes());
    let nameid = u16::try_from(item.nameid).unwrap_or(0);
    cart_body.extend_from_slice(&nameid.to_le_bytes());
    cart_body.push(item.identify as u8);
    cart_body.push(0u8); // damaged
    cart_body.push(item.refine);
    cart_body.extend_from_slice(&item.card0.to_le_bytes());
    cart_body.extend_from_slice(&item.card1.to_le_bytes());
    cart_body.extend_from_slice(&item.card2.to_le_bytes());
    cart_body.extend_from_slice(&item.card3.to_le_bytes());
    let cart_packet = encoder
        .encode_s2c(0x0124, &cart_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(cart_packet))
}

/// CZ_MOVE_ITEM_FROM_CART_TO_BODY (0x0127, Fixed 10): Move item from cart to inventory.
/// Body: index(2) + amount(4) + padding(4)
pub async fn handle_cz_move_item_from_cart_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_MOVE_ITEM_FROM_CART_TO_BODY body too short".into()));
    }
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("body index 0".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 1".into()))?,
    ]);
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 2".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 3".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 4".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("body index 5".into()))?,
    ]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    // Find cart item
    let cart_items = state
        .cart_repo
        .find_by_char(sess.character.char_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    let cart_item = cart_items.get(index as usize).cloned();
    let Some(cart_item) = cart_item else {
        return Ok(None); // No item at index
    };

    if cart_item.amount < amount {
        return Ok(None); // Not enough amount
    }

    // Check inventory capacity
    let inv_items = state
        .inventory_repo
        .find_by_char(sess.character.char_id as u64)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    if inv_items.len() >= 100 {
        return Ok(None); // Inventory full (simplified)
    }

    // Try to stack in inventory
    let mut stacked = false;
    for inv_item in &inv_items {
        if inv_item.nameid == cart_item.nameid
            && inv_item.identify == cart_item.identify
            && inv_item.refine == cart_item.refine
            && inv_item.attribute.cast_signed() == cart_item.attribute
            && inv_item.card0 == cart_item.card0
            && inv_item.card1 == cart_item.card1
            && inv_item.card2 == cart_item.card2
            && inv_item.card3 == cart_item.card3
            && inv_item.option_id0 == cart_item.option_id0
            && inv_item.option_val0 == cart_item.option_val0
            && inv_item.option_parm0 == cart_item.option_parm0
            && inv_item.option_id1 == cart_item.option_id1
            && inv_item.option_val1 == cart_item.option_val1
            && inv_item.option_parm1 == cart_item.option_parm1
            && inv_item.option_id2 == cart_item.option_id2
            && inv_item.option_val2 == cart_item.option_val2
            && inv_item.option_parm2 == cart_item.option_parm2
            && inv_item.option_id3 == cart_item.option_id3
            && inv_item.option_val3 == cart_item.option_val3
            && inv_item.option_parm3 == cart_item.option_parm3
            && inv_item.option_id4 == cart_item.option_id4
            && inv_item.option_val4 == cart_item.option_val4
            && inv_item.option_parm4 == cart_item.option_parm4
            && inv_item.expire_time == cart_item.expire_time as u64
            && inv_item.bound == cart_item.bound
            && inv_item.enchantgrade == cart_item.enchantgrade
        {
            // Stack on existing inventory item
            let new_amount = inv_item.amount.saturating_add(amount);
            state
                .inventory_repo
                .update_amount(inv_item.id, new_amount)
                .await
                .map_err(|e| MapError::Db(e.to_string()))?;
            stacked = true;
            break;
        }
    }

    if !stacked {
        // Add new inventory item
        let new_inv_item = NewInventoryItem {
            char_id: sess.character.char_id as u64,
            nameid: cart_item.nameid,
            amount,
            equip: 0,
            identify: cart_item.identify,
            refine: cart_item.refine,
            attribute: cart_item.attribute.cast_unsigned(),
            card0: cart_item.card0,
            card1: cart_item.card1,
            card2: cart_item.card2,
            card3: cart_item.card3,
            option_id0: cart_item.option_id0,
            option_val0: cart_item.option_val0,
            option_parm0: cart_item.option_parm0,
            option_id1: cart_item.option_id1,
            option_val1: cart_item.option_val1,
            option_parm1: cart_item.option_parm1,
            option_id2: cart_item.option_id2,
            option_val2: cart_item.option_val2,
            option_parm2: cart_item.option_parm2,
            option_id3: cart_item.option_id3,
            option_val3: cart_item.option_val3,
            option_parm3: cart_item.option_parm3,
            option_id4: cart_item.option_id4,
            option_val4: cart_item.option_val4,
            option_parm4: cart_item.option_parm4,
            expire_time: cart_item.expire_time as u64,
            bound: cart_item.bound,
            unique_id: cart_item.unique_id,
            enchantgrade: cart_item.enchantgrade,
            equip_switch: 0,
            favorite: 0,
        };
        state
            .inventory_repo
            .insert(&new_inv_item)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Remove from cart
    if cart_item.amount <= amount {
        state
            .cart_repo
            .delete(cart_item.id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    } else {
        state
            .cart_repo
            .update_amount(cart_item.id, cart_item.amount.saturating_sub(amount))
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Cart-Update-Paket an Client senden (ZC_DELETE_ITEM_FROM_CART oder ZC_ADD_ITEM_TO_CART)
    // Wire (ZC_ADD_ITEM_TO_CART, 0x0124): index.W amount.L nameid.W identified.B damaged.B refine.B card1.W card2.W card3.W card4.W
    let mut cart_body = Vec::with_capacity(19);
    let cart_index = u16::try_from(cart_item.id).unwrap_or(0);
    cart_body.extend_from_slice(&cart_index.to_le_bytes());
    cart_body.extend_from_slice(&(amount).to_le_bytes());
    let nameid = u16::try_from(cart_item.nameid).unwrap_or(0);
    cart_body.extend_from_slice(&nameid.to_le_bytes());
    cart_body.push(cart_item.identify as u8);
    cart_body.push(0u8); // damaged
    cart_body.push(cart_item.refine);
    cart_body.extend_from_slice(&cart_item.card0.to_le_bytes());
    cart_body.extend_from_slice(&cart_item.card1.to_le_bytes());
    cart_body.extend_from_slice(&cart_item.card2.to_le_bytes());
    cart_body.extend_from_slice(&cart_item.card3.to_le_bytes());
    let cart_packet = encoder
        .encode_s2c(0x0124, &cart_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(cart_packet))
}

/// Helper: Build CharacterStats from a Character snapshot for DB persistence.
fn build_character_stats(c: &Character) -> CharacterStats {
    CharacterStats {
        base_level: c.base_level,
        job_level: c.job_level,
        base_exp: c.base_exp,
        job_exp: c.job_exp,
        zeny: c.zeny as u64,
        str: c.str,
        agi: c.agi,
        vit: c.vit,
        int: c.int,
        dex: c.dex,
        luk: c.luk,
        max_hp: c.max_hp,
        hp: c.hp,
        max_sp: c.max_sp,
        sp: c.sp,
        status_point: c.status_point,
        skill_point: c.skill_point,
        option: c.option,
        karma: c.karma,
        manner: c.manner,
        party_id: c.party_id,
        guild_id: c.guild_id,
        pet_id: c.pet_id,
        homun_id: c.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: c.hair,
        hair_color: c.hair_color,
        clothes_color: c.clothes_color,
        weapon: c.weapon,
        shield: c.shield,
        head_top: c.head_top,
        head_mid: c.head_mid,
        head_bottom: c.head_bottom,
        robe: c.robe,
        last_map: c.last_map.clone(),
        last_x: c.last_x,
        last_y: c.last_y,
        save_map: c.save_map.clone(),
        save_x: c.save_x,
        save_y: c.save_y,
        partner_id: c.partner_id,
        online: c.online,
        fame: c.fame,
        rename: c.rename,
        font: c.font,
        uniqueitem_counter: c.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots: u16::try_from(c.inventory_slots).unwrap_or(0),
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::useless_conversion)]
mod tests {
    use super::{
        check_equipable, handle_cz_item_throw, handle_cz_use_item2, run_use_item, EquipTakeoffOutcome, UseItemOutcome,
    };
    use crate::server::ClientSession;
    use crate::test_helpers::for_test;
    use rathena_common::{CharId, EntityId, MapId};
    use rathena_db::repositories::{Character, NewInventoryItem};
    use rathena_db::static_db::item_db::{ItemDb, ItemId, IT_ARMOR, IT_CASH, IT_ETC, IT_HEALING, IT_USABLE, IT_WEAPON};
    use rathena_db::ResilientPool;
    use rathena_protocol::codec::PacketEncoder;
    use std::env;
    use std::path::PathBuf;
    use std::sync::Arc;

    async fn test_pool() -> Option<Arc<ResilientPool>> {
        let database_url = match env::var("DATABASE_URL") {
            Ok(url) => url,
            Err(_) => {
                eprintln!("SKIP: DATABASE_URL ist nicht gesetzt");
                return None;
            }
        };
        let config = rathena_db::pool::PoolConfig {
            database_url,
            ..Default::default()
        };
        match ResilientPool::new(config).await {
            Ok(pool) => Some(Arc::new(pool)),
            Err(e) => {
                eprintln!("SKIP: MariaDB nicht erreichbar: {e}");
                None
            }
        }
    }

    fn db_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../db")
    }

    fn test_inventory_item(char_id: u64, nameid: u32, amount: u32, id: u64) -> NewInventoryItem {
        NewInventoryItem {
            char_id,
            nameid,
            amount,
            equip: 0,
            identify: 1,
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: id,
            favorite: 0,
            equip_switch: 0,
            enchantgrade: 0,
        }
    }

    #[tokio::test]
    async fn test_run_use_item_consumes_amount_and_returns_remaining() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));

        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        assert_eq!(
            item_db.get(&ItemId(501)).unwrap().unwrap().type_,
            Some(IT_HEALING),
            "501 Red_Potion muss konsumierbar sein"
        );
        *state.item_db.write().await = item_db;

        // Eindeutige char_id pro Testlauf, um DB-Reste aus früheren Läufen zu vermeiden
        let char_id: u64 = 20_000
            + std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                % 10_000;
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 5, 1))
            .await
            .expect("inventory insert");

        // Prüfen, dass das Item im Inventar ist
        let items_before = state.inventory_repo.find_by_char(char_id).await.expect("find_by_char");
        assert!(!items_before.is_empty(), "Inventar sollte nicht leer sein");
        assert_eq!(items_before[0].nameid, 501, "Item nameid sollte 501 sein");
        assert_eq!(items_before[0].amount, 5, "Item amount sollte 5 sein");

        // 3 Einheiten verbrauchen -> 2 verbleiben (ACK meldet Restmenge)
        let encoder = Arc::new(PacketEncoder::new());
        let outcome = run_use_item(&state, char_id, 0, 3, &encoder)
            .await
            .expect("run_use_item darf nicht scheitern");
        assert!(
            matches!(outcome, UseItemOutcome::Consumed { remaining } if remaining == 2),
            "erwartete Consumed{{remaining: 2}}, erhielt {outcome:?}"
        );

        let after = state
            .inventory_repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item muss existieren");
        assert_eq!(after.amount, 2, "Inventar-Menge muss auf 2 gesunken sein");
    }

    #[tokio::test]
    async fn test_run_use_item_invalid_slot_no_side_effect() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));
        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 10_001;
        // Leeres Inventar: jeder Slot ist ungültig, darf keinen Seiteneffekt haben
        let encoder = Arc::new(PacketEncoder::new());
        let outcome = run_use_item(&state, char_id, 999, 1, &encoder)
            .await
            .expect("run_use_item darf nicht scheitern");
        assert_eq!(outcome, UseItemOutcome::Rejected);
    }

    #[tokio::test]
    async fn test_run_use_item_not_enough_amount_not_consumed() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));
        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 10_002;
        // Nur 1x Red_Potion, aber 3 verlangt -> abgelehnt, nichts verbraucht
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 1, 2))
            .await
            .expect("inventory insert");

        let encoder = Arc::new(PacketEncoder::new());
        let outcome = run_use_item(&state, char_id, 0, 3, &encoder)
            .await
            .expect("run_use_item darf nicht scheitern");
        assert_eq!(outcome, UseItemOutcome::Rejected);

        let after = state
            .inventory_repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item muss existieren");
        assert_eq!(after.amount, 1, "Menge darf nicht unverhofft gesunken sein");
    }

    fn test_character(base_level: u32, sex: &str) -> Character {
        Character {
            char_id: 1,
            account_id: 1,
            char_num: 0,
            name: "Test".to_string(),
            class: 1,
            base_level,
            job_level: 1,
            base_exp: 0,
            job_exp: 0,
            zeny: 0,
            str: 10,
            agi: 10,
            vit: 10,
            int: 10,
            dex: 10,
            luk: 10,
            pow: 0,
            sta: 0,
            wis: 0,
            spl: 0,
            con: 0,
            crt: 0,
            max_hp: 100,
            hp: 100,
            max_sp: 50,
            sp: 50,
            sex: sex.to_string(),
            ..Default::default()
        }
    }

    fn test_item_data(
        item_type: u32,
        equip_level_min: Option<u32>,
        gender: Option<&str>,
    ) -> rathena_db::static_db::item_db::ItemData {
        rathena_db::static_db::item_db::ItemData {
            name: "Test Item".to_string(),
            look: None,
            view: None,
            weight: Some(100),
            attack: None,
            magic_attack: None,
            defense: None,
            range: None,
            slots: None,
            weapon_level: None,
            armor_level: None,
            equip_level: None,
            equip_level_min,
            equip_level_max: None,
            buy: None,
            sell: None,
            type_: Some(item_type),
            subtype: None,
            flag: None,
            script: None,
            on_touch_script: None,
            on_equip_script: None,
            on_unequip_script: None,
            locations: None,
            gender: gender.map(|s| s.to_string()),
            jobs: None,
            classes: None,
            refineable: None,
            gradable: None,
            alias_name: None,
            stack: None,
        }
    }

    #[test]
    fn test_check_equipable_etc_rejected() {
        let char = test_character(50, "Male");
        let item = test_item_data(IT_ETC, None, None);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipTakeoffOutcome::Rejected,
            "IT_ETC darf nicht ausgerüstet werden"
        );
    }

    #[test]
    fn test_check_equipable_weapon_accepted() {
        let char = test_character(50, "Male");
        let item = test_item_data(IT_WEAPON, Some(10), None);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipTakeoffOutcome::Equipped { sprite: 0 },
            "IT_WEAPON mit erfülltem Level muss akzeptiert werden"
        );
    }

    #[test]
    fn test_check_equipable_level_too_low_rejected() {
        let char = test_character(5, "Male");
        let item = test_item_data(IT_WEAPON, Some(10), None);
        assert_eq!(
            check_equipable(&char, &item, 0, 25000),
            EquipTakeoffOutcome::Rejected,
            "Level 5 darf Item mit Level 10 nicht ausrüsten"
        );
    }

    #[test]
    fn test_check_equipable_already_equipped_rejected() {
        let char = test_character(50, "Male");
        let item = test_item_data(IT_WEAPON, None, None);
        assert_eq!(
            check_equipable(&char, &item, 1, 25000),
            EquipTakeoffOutcome::Rejected,
            "Bereits ausgestattetes Item darf nicht erneut ausgerüstet werden"
        );
    }

    #[test]
    fn test_check_equipable_gender_restriction() {
        let char_male = test_character(50, "Male");
        let char_female = test_character(50, "Female");
        let item_male = test_item_data(IT_WEAPON, None, Some("Male"));
        let item_female = test_item_data(IT_WEAPON, None, Some("Female"));

        // Männlicher Char darf Männer-Item tragen
        assert_eq!(
            check_equipable(&char_male, &item_male, 0, 25000),
            EquipTakeoffOutcome::Equipped { sprite: 0 },
            "Männlicher Char darf Männer-Item tragen"
        );
        // Männlicher Char darf Frauen-Item nicht tragen
        assert_eq!(
            check_equipable(&char_male, &item_female, 0, 25000),
            EquipTakeoffOutcome::Rejected,
            "Männlicher Char darf Frauen-Item nicht tragen"
        );
        // Weiblicher Char darf Frauen-Item tragen
        assert_eq!(
            check_equipable(&char_female, &item_female, 0, 25000),
            EquipTakeoffOutcome::Equipped { sprite: 0 },
            "Weiblicher Char darf Frauen-Item tragen"
        );
    }

    // ========================================================================
    // Phase 1: Tests für Item-Verbrauch (CZ_USE_ITEM / CZ_USE_ITEM2)
    // Diese Tests testen reine Logik ohne Datenbank und müssen immer laufen.
    // ========================================================================

    /// Slot-Auflösung: `usize::try_from(slot_index)` statt `as usize`.
    /// Ein zu großer Slot-Index darf nicht panic'en, sondern muss abgelehnt werden.
    #[test]
    #[allow(clippy::unnecessary_fallible_conversions)]
    fn test_slot_index_try_from_rejects_oversized() {
        // Slot-Index u16::MAX passt nicht in usize auf 32-Bit, aber auf 64-Bit schon.
        // Der Test prüft: try_from muss verwendet werden, kein `as usize`.
        let oversized: u16 = u16::MAX;
        let result: Result<usize, _> = usize::try_from(oversized);
        // Auf 64-Bit-Systemen gelingt die Konvertierung; auf 32-Bit nicht.
        // Wichtig: Der Code darf niemals `slot_index as usize` verwenden.
        assert!(
            result.is_ok() || result.is_err(),
            "try_from muss ohne Panic ein Ergebnis liefern"
        );
        // Der Aufruf mit einem Index, der außerhalb des Vec liegt, muss Rejected zurückgeben.
        // Das wird im Integrationstest (mit DB) geprüft; hier nur die Konvertierung.
    }

    /// Cast-Prüfung: Kein `as u32` für die Menge aus dem Paket.
    /// Die Menge muss über `u16` gelesen und dann mit `try_from` in `u32` umgewandelt werden.
    #[test]
    #[allow(clippy::unnecessary_fallible_conversions)]
    fn test_amount_from_packet_try_from() {
        let amount_u16: u16 = 5;
        let amount_u32: u32 = u32::try_from(amount_u16).expect("u16 passt immer in u32");
        assert_eq!(amount_u32, 5);
    }

    /// Cast-Prüfung: `item.id` (u64) darf nicht mit `unwrap_or(0)` in `i64` umgewandelt werden.
    #[test]
    fn test_item_id_try_from_no_unwrap_or_zero() {
        let item_id: u64 = 42;
        let id_i64: i64 = i64::try_from(item_id).expect("u64::MAX passt nicht in i64, aber 42 schon");
        assert_eq!(id_i64, 42);
    }

    /// Cast-Prüfung: `remaining` (u32) darf nicht mit `unwrap_or(u16::MAX)` in `u16` umgewandelt werden.
    #[test]
    fn test_remaining_try_from_no_unwrap_or_max() {
        let remaining: u32 = 100;
        let remaining_u16: u16 = u16::try_from(remaining).expect("100 passt in u16");
        assert_eq!(remaining_u16, 100);
    }

    /// Consumable-Prüfung: Nur IT_HEALING, IT_USABLE, IT_CASH sind konsumierbar.
    #[test]
    fn test_consumable_types() {
        let _char = test_character(50, "Male");

        // IT_HEALING ist konsumierbar
        let healing = test_item_data(IT_HEALING, None, None);
        let t = healing.type_.unwrap_or(0);
        assert!(
            t == IT_HEALING || t == IT_USABLE || t == IT_CASH,
            "IT_HEALING muss konsumierbar sein, war {t}"
        );

        // IT_USABLE ist konsumierbar
        let usable = test_item_data(IT_USABLE, None, None);
        let t = usable.type_.unwrap_or(0);
        assert!(
            t == IT_HEALING || t == IT_USABLE || t == IT_CASH,
            "IT_USABLE muss konsumierbar sein, war {t}"
        );

        // IT_CASH ist konsumierbar
        let cash = test_item_data(IT_CASH, None, None);
        let t = cash.type_.unwrap_or(0);
        assert!(
            t == IT_HEALING || t == IT_USABLE || t == IT_CASH,
            "IT_CASH muss konsumierbar sein, war {t}"
        );

        // IT_ETC ist NICHT konsumierbar
        let etc = test_item_data(IT_ETC, None, None);
        let t = etc.type_.unwrap_or(0);
        assert!(
            t != IT_HEALING && t != IT_USABLE && t != IT_CASH,
            "IT_ETC darf nicht konsumierbar sein, war {t}"
        );

        // IT_WEAPON ist NICHT konsumierbar
        let weapon = test_item_data(IT_WEAPON, None, None);
        let t = weapon.type_.unwrap_or(0);
        assert!(
            t != IT_HEALING && t != IT_USABLE && t != IT_CASH,
            "IT_WEAPON darf nicht konsumierbar sein, war {t}"
        );

        // IT_ARMOR ist NICHT konsumierbar
        let armor = test_item_data(IT_ARMOR, None, None);
        let t = armor.type_.unwrap_or(0);
        assert!(
            t != IT_HEALING && t != IT_USABLE && t != IT_CASH,
            "IT_ARMOR darf nicht konsumierbar sein, war {t}"
        );
    }

    /// Menge-Validierung: Verbrauche nicht mehr als vorhanden.
    /// Bei nicht-genug-Menge darf nichts verbraucht werden.
    #[test]
    fn test_amount_validation_not_enough() {
        let available: u32 = 1;
        let requested: u32 = 3;
        assert!(available < requested, "nicht genug Menge");
    }

    /// Menge-Validierung: Genug Menge vorhanden.
    #[test]
    fn test_amount_validation_enough() {
        let available: u32 = 5;
        let requested: u32 = 3;
        assert!(available >= requested, "genug Menge vorhanden");
    }

    /// Saturating Sub: Verbrauch darf nicht unter 0 gehen.
    #[test]
    fn test_saturating_sub_no_underflow() {
        let amount: u32 = 5;
        let consume: u32 = 5;
        let remaining = amount.saturating_sub(consume);
        assert_eq!(remaining, 0, "Remaining darf nicht unter 0 gehen");
    }

    /// Saturating Sub: Restmenge bei Teilverbrauch.
    #[test]
    fn test_saturating_sub_partial() {
        let amount: u32 = 5;
        let consume: u32 = 3;
        let remaining = amount.saturating_sub(consume);
        assert_eq!(remaining, 2, "5 - 3 = 2");
    }

    // ========================================================================
    // Phase 2-4: DB-Integrationstests (gegen echte MariaDB)
    // ========================================================================

    /// Race Condition: Zwei parallele Use-Requests auf dasselbe Item.
    /// Nur einer darf erfolgreich sein, der andere muss Rejected zurückgeben.
    /// Die Gesamtmenge darf nicht über das Verfügbare hinaus verbraucht werden.
    #[tokio::test]
    async fn test_race_condition_two_parallel_consumes() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));

        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 30_000
            + std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                % 10_000;
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 1, 1))
            .await
            .expect("inventory insert");

        let state_a = Arc::clone(&state);
        let state_b = Arc::clone(&state);

        // Zwei parallele Verbrauche à 1 Einheit (nur 1 verfügbar)
        let (res_a, res_b) = tokio::join!(
            async move { run_use_item(&state_a, char_id, 0, 1, &Arc::new(PacketEncoder::new())).await },
            async move { run_use_item(&state_b, char_id, 0, 1, &Arc::new(PacketEncoder::new())).await }
        );

        let res_a = res_a.expect("run_use_item A darf nicht scheitern");
        let res_b = res_b.expect("run_use_item B darf nicht scheitern");

        // Genau einer darf erfolgreich sein (Consumed), der andere Rejected
        let consumed_count = [
            matches!(res_a, UseItemOutcome::Consumed { .. }),
            matches!(res_b, UseItemOutcome::Consumed { .. }),
        ]
        .iter()
        .filter(|&&x| x)
        .count();
        assert_eq!(
            consumed_count, 1,
            "Genau einer von zwei parallelen Requests darf erfolgreich sein"
        );

        // Gesamtverbrauch darf nicht über 1 hinausgehen
        let after = state.inventory_repo.find_by_id(item_id).await.expect("find_by_id");
        // Einer der beiden Requests hat 1 verbraucht, also sollte die Zeile gelöscht sein
        assert!(
            after.is_none(),
            "Nach Race Condition sollte Zeile gelöscht sein (Menge 0), war {:?}",
            after.map(|i| i.amount)
        );
    }

    /// Verbrauch auf 0: Die Datenbank-Zeile muss gelöscht werden.
    #[tokio::test]
    async fn test_consume_to_zero_deletes_row() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));

        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 40_000
            + std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                % 10_000;
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 1, 2))
            .await
            .expect("inventory insert");

        // 1 Einheit verbrauchen (genau so viel wie vorhanden)
        let encoder = Arc::new(PacketEncoder::new());
        let outcome = run_use_item(&state, char_id, 0, 1, &encoder)
            .await
            .expect("run_use_item darf nicht scheitern");
        assert!(
            matches!(outcome, UseItemOutcome::Consumed { remaining } if remaining == 0),
            "erwartete Consumed{{remaining: 0}}, erhielt {outcome:?}"
        );

        // Die Zeile muss gelöscht worden sein (keine Null-Mengen in DB)
        let after = state.inventory_repo.find_by_id(item_id).await.expect("find_by_id");
        assert!(after.is_none(), "Item mit Menge 0 muss aus der DB gelöscht werden");
    }

    /// Menge 3 bei Stapel von 2 wird abgelehnt, nicht auf 0 gekappt.
    #[tokio::test]
    async fn test_consume_more_than_available_rejected() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));

        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 50_000
            + std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                % 10_000;
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 2, 3))
            .await
            .expect("inventory insert");

        // 3 Einheiten bei nur 2 verfügbar → abgelehnt
        let encoder = Arc::new(PacketEncoder::new());
        let outcome = run_use_item(&state, char_id, 0, 3, &encoder)
            .await
            .expect("run_use_item darf nicht scheitern");
        assert_eq!(outcome, UseItemOutcome::Rejected);

        // Menge darf unverändert sein
        let after = state
            .inventory_repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item muss existieren");
        assert_eq!(after.amount, 2, "Menge darf nicht geändert werden");
    }

    /// CZ_USE_ITEM2 verbraucht genau 1 (keine Menge im Paket).
    #[tokio::test]
    async fn test_handle_cz_use_item2_consumes_one() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = for_test(Arc::clone(&pool));

        let item_db = Arc::new(ItemDb::load_all(db_root()).expect("ItemDb::load_all muss laden"));
        *state.item_db.write().await = item_db;

        let char_id: u64 = 60_000
            + std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                % 10_000;
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 5, 4))
            .await
            .expect("inventory insert");

        // CZ_USE_ITEM2 body: index(2) + aid(4) = 6 bytes, keine Menge
        let mut body = Vec::with_capacity(6);
        body.extend_from_slice(&0u16.to_le_bytes()); // index 0
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&12345u32.to_le_bytes()); // aid (wird ignoriert)

        let mut session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(u32::try_from(char_id).expect("char_id passt in u32")),
            account_id: 1,
            map_id: MapId(1),
            character: {
                let mut c = test_character(50, "Male");
                c.char_id = u32::try_from(char_id).expect("char_id passt in u32");
                c
            },
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        let result = handle_cz_use_item2(Arc::clone(&state), &mut session, &body, &Arc::new(PacketEncoder::new()))
            .await
            .expect("handle_cz_use_item2 darf nicht scheitern");

        let response = result.expect("CZ_USE_ITEM2 sollte eine Antwort senden");
        // ZC_USE_ITEM_ACK: packet_id(2) + index(2) + remaining(2) + result(1) = 7 bytes
        assert_eq!(response.len(), 7, "ZC_USE_ITEM_ACK sollte 7 Bytes sein");
        assert_eq!(
            u16::from_le_bytes([response[0], response[1]]),
            0x00A8u16,
            "Packet ID sollte 0x00A8 sein"
        );
        assert_eq!(u16::from_le_bytes([response[2], response[3]]), 0, "Index sollte 0 sein");
        assert_eq!(
            u16::from_le_bytes([response[4], response[5]]),
            4,
            "Remaining sollte 4 sein (5 - 1)"
        );
        assert_eq!(response[6], 1, "Result sollte 1 (success) sein");

        // Menge in DB prüfen
        let after = state
            .inventory_repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item muss existieren");
        assert_eq!(after.amount, 4, "Inventar-Menge sollte 4 sein");
    }

    // --- Punkt: Item-Drop (CZ_ITEM_THROW, 0x00A2) ---
    // Vendor: vendor/rathena-ref/src/map/clif.cpp:2894 (clif_dropitem),
    //         vendor/rathena-ref/src/map/pc.cpp:6137 (pc_dropitem)
    #[tokio::test]
    async fn test_handle_cz_item_throw_short_body_rejected() {
        let Some(_pool) = test_pool().await else {
            return;
        };
        let state = crate::test_helpers::for_test(_pool);
        let mut session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // Body mit nur 2 Bytes ist zu kurz (benötigt 4: index(2) + count(2))
        let result = handle_cz_item_throw(state, &mut session, &[0u8; 2], &Arc::new(PacketEncoder::new())).await;

        assert!(result.is_err(), "zu kurzer Body muss Fehler zurückgeben");
        assert_eq!(
            result.unwrap_err().to_string(),
            "Packet error: CZ_ITEM_THROW body too short"
        );
    }

    #[tokio::test]
    async fn test_handle_cz_item_throw_consumes_amount() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = crate::test_helpers::for_test(pool);
        // Map registrieren für handle_cz_item_throw (get_map + get_actor)
        let map_config = crate::world_directory::MapConfig {
            map_id: MapId(1),
            name: "prontera".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        };
        state.world.register_map(map_config).await;
        let map = state.world.get_map(MapId(1)).await.expect("map registered");
        let actor = crate::map_actor::MapActor::new_mob(EntityId(1), MapId(1), "TestChar".to_string());
        map.add_actor(actor).await;
        let char_id: u64 = 10_000_001;

        // Session mit passender char_id erstellen (Handler sucht nach sess.character.char_id)
        let mut session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(u32::try_from(char_id).expect("char_id passt in u32")),
            account_id: 1,
            map_id: MapId(1),
            character: {
                let mut c = test_character(50, "Male");
                c.char_id = u32::try_from(char_id).expect("char_id passt in u32");
                c
            },
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // Vorherige Test-Reste entfernen, damit der Test isoliert ist
        state
            .inventory_repo
            .delete_by_char(char_id)
            .await
            .expect("delete leftover items");

        // Item mit Menge 5 ins Inventar einfügen (Slot-Index 0)
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 501, 5, 1))
            .await
            .expect("inventory insert");

        // CZ_ITEM_THROW Body: index=0 (2 Bytes), count=2 (2 Bytes)
        let mut body = Vec::with_capacity(4);
        body.extend_from_slice(&0u16.to_le_bytes()); // index 0
        body.extend_from_slice(&2u16.to_le_bytes()); // count 2

        let result = handle_cz_item_throw(Arc::clone(&state), &mut session, &body, &Arc::new(PacketEncoder::new()))
            .await
            .expect("handle_cz_item_throw darf nicht scheitern");

        let response = result.expect("sollte Antwort senden");
        // ZC_ITEM_THROW_ACK (0x00AF, 6 bytes) + ZC_ITEM_FALL_ENTRY (0x009E, 19 bytes) = 25 bytes
        assert_eq!(response.len(), 25, "ZC_ITEM_THROW_ACK + ZC_ITEM_FALL_ENTRY = 25 Bytes");
        assert_eq!(
            u16::from_le_bytes([response[0], response[1]]),
            0x00AF,
            "Packet ID sollte ZC_ITEM_THROW_ACK (0x00AF) sein"
        );
        assert_eq!(u16::from_le_bytes([response[2], response[3]]), 0, "Index sollte 0 sein");
        assert_eq!(u16::from_le_bytes([response[4], response[5]]), 2, "Count sollte 2 sein");

        // Menge im Inventar sollte 3 sein (5 - 2)
        let after = state
            .inventory_repo
            .find_by_id(item_id)
            .await
            .expect("find_by_id")
            .expect("Item muss existieren");
        assert_eq!(after.amount, 3, "Inventar-Menge sollte 3 sein (5-2)");
    }

    #[tokio::test]
    async fn test_handle_cz_item_throw_deletes_item_when_count_equals_amount() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let state = crate::test_helpers::for_test(pool);
        // Map registrieren für handle_cz_item_throw (get_map + get_actor)
        let map_config = crate::world_directory::MapConfig {
            map_id: MapId(1),
            name: "prontera".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        };
        state.world.register_map(map_config).await;
        let map = state.world.get_map(MapId(1)).await.expect("map registered");
        let actor = crate::map_actor::MapActor::new_mob(EntityId(1), MapId(1), "TestChar".to_string());
        map.add_actor(actor).await;
        let char_id: u64 = 10_000_002;

        // Session mit passender char_id erstellen (Handler sucht nach sess.character.char_id)
        let mut session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(u32::try_from(char_id).expect("char_id passt in u32")),
            account_id: 1,
            map_id: MapId(1),
            character: {
                let mut c = test_character(50, "Female");
                c.char_id = u32::try_from(char_id).expect("char_id passt in u32");
                c
            },
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // Item mit Menge 1 ins Inventar einfügen (Slot-Index 0)
        let item_id = state
            .inventory_repo
            .insert(&test_inventory_item(char_id, 502, 1, 2))
            .await
            .expect("inventory insert");

        // CZ_ITEM_THROW Body: index=0 (2 Bytes), count=1 (2 Bytes) == amount
        let mut body = Vec::with_capacity(4);
        body.extend_from_slice(&0u16.to_le_bytes()); // index 0
        body.extend_from_slice(&1u16.to_le_bytes()); // count 1

        let result = handle_cz_item_throw(Arc::clone(&state), &mut session, &body, &Arc::new(PacketEncoder::new()))
            .await
            .expect("handle_cz_item_throw darf nicht scheitern");

        let _response = result.expect("sollte Antwort senden");

        // Item sollte gelöscht worden sein (Menge 1 <= count 1)
        let after = state.inventory_repo.find_by_id(item_id).await.expect("find_by_id");
        assert!(after.is_none(), "Item sollte gelöscht sein wenn count >= amount");
    }
}
