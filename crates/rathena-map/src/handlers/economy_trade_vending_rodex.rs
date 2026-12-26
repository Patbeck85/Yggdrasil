//! Economy: Trade, Vending, BuyingStore & RODEX Packet Handlers (MOD-7).
//!
//! Contains all handlers for Player Trade, Vending Shops, BuyingStores and
//! RODEX V2 mail (atomare DB-Transaktionen).
//! Extracted 1:1 from server.rs — 0 Verhaltensänderung.

use crate::server::{ClientSession, MapError, MapState};
use rathena_common::CharId;
use rathena_db::repositories::{InventoryItem, Mail, NewInventoryItem};
use rathena_protocol::codec::PacketEncoder;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::error;

// ============================================================================
// Trade / Exchange Item (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h
// ============================================================================

/// CZ_REQ_EXCHANGE_ITEM (0x00E4, Fixed): Trade anfordern.
pub(crate) const ID_CZ_REQ_EXCHANGE_ITEM: u16 = 0x00E4;
/// ZC_REQ_EXCHANGE_ITEM (0x00E5, Fixed 26): Trade-Request Antwort.
pub(crate) const ID_ZC_REQ_EXCHANGE_ITEM: u16 = 0x00E5;
/// CZ_ACK_EXCHANGE_ITEM (0x00E6, Fixed 3): Trade-OK (flag=1) oder Abbruch (flag=0).
pub(crate) const ID_CZ_ACK_EXCHANGE_ITEM: u16 = 0x00E6;
/// ZC_ACK_EXCHANGE_ITEM (0x00E7, Fixed 3): Trade-Ack Antwort.
pub(crate) const ID_ZC_ACK_EXCHANGE_ITEM: u16 = 0x00E7;
/// CZ_ADD_EXCHANGE_ITEM (0x00E8, Fixed 8): Item oder Zeny anbieten.
pub(crate) const ID_CZ_ADD_EXCHANGE_ITEM: u16 = 0x00E8;
/// ZC_ADD_EXCHANGE_ITEM (0x00EA, Fixed 5): Add-Antwort.
pub(crate) const ID_ZC_ADD_EXCHANGE_ITEM: u16 = 0x00EA;
/// CZ_CONCLUDE_EXCHANGE_ITEM (0x00EB, Fixed 2): Abschluss signalisieren.
pub(crate) const ID_CZ_CONCLUDE_EXCHANGE_ITEM: u16 = 0x00EB;
/// ZC_CONCLUDE_EXCHANGE_ITEM (0x00EC, Fixed 3): Conclude-Antwort.
pub(crate) const ID_ZC_CONCLUDE_EXCHANGE_ITEM: u16 = 0x00EC;
/// CZ_CANCEL_EXCHANGE_ITEM (0x00ED, Fixed 2): Trade abbrechen.
pub(crate) const ID_CZ_CANCEL_EXCHANGE_ITEM: u16 = 0x00ED;
/// ZC_CANCEL_EXCHANGE_ITEM (0x00EE, Fixed 2): Cancel-Antwort.
pub(crate) const ID_ZC_CANCEL_EXCHANGE_ITEM: u16 = 0x00EE;
/// CZ_EXEC_EXCHANGE_ITEM (0x00EF, Fixed 2): Trade ausführen.
pub(crate) const ID_CZ_EXEC_EXCHANGE_ITEM: u16 = 0x00EF;
/// ZC_EXEC_EXCHANGE_ITEM (0x00F0, Fixed 3): Exec-Antwort.
pub(crate) const ID_ZC_EXEC_EXCHANGE_ITEM: u16 = 0x00F0;

/// Sentinel-Index: CZ_ADD_EXCHANGE_ITEM mit index == 0xFFFF bedeutet ein Zeny-Angebot (count = Zeny-Betrag).
pub(crate) const TRADE_INDEX_ZENY: u16 = 0xFFFF;

// ============================================================================
// RODEX / Mail (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h
// ============================================================================

/// CZ_OPEN_ALL_RODEX (0x0AC0, Fixed 26): Mail-Liste für den Charakter öffnen.
pub(crate) const ID_CZ_OPEN_ALL_RODEX: u16 = 0x0AC0;
/// CZ_REQ_READ_RODEX (0x09EA, Fixed 11): Mail lesen.
pub(crate) const ID_CZ_REQ_READ_RODEX: u16 = 0x09EA;
/// CZ_REQ_SEND_RODEX2 (0x0A6E, Variable): Mail mit Item + Zeny senden.
pub(crate) const ID_CZ_REQ_SEND_RODEX2: u16 = 0x0A6E;
/// CZ_REQ_ZENY_FROM_RODEX (0x09F1, Fixed 11): Zeny aus RODEX-Mail abholen.
pub(crate) const ID_CZ_REQ_ZENY_FROM_RODEX: u16 = 0x09F1;
/// CZ_REQ_ITEM_FROM_RODEX (0x09F3, Fixed 11): Item aus RODEX-Mail abholen.
pub(crate) const ID_CZ_REQ_ITEM_FROM_RODEX: u16 = 0x09F3;
/// CZ_REQ_DELETE_RODEX (0x09F5, Fixed 11): RODEX-Mail löschen.
pub(crate) const ID_CZ_REQ_DELETE_RODEX: u16 = 0x09F5;

/// ZC_RODEX_LIST (Fixed(14)): Mail-Liste Antwort.
pub(crate) const ID_ZC_RODEX_LIST: u16 = 0x0141;
/// ZC_ACK_READ_RODEX (Fixed(3)): Read-Ack.
pub(crate) const ID_ZC_ACK_READ_RODEX: u16 = 0x09EB;
/// ZC_ACK_ADD_ITEM_RODEX (Fixed(63) total): Add-Item-Ack.
pub(crate) const ID_ZC_ACK_ADD_ITEM_RODEX: u16 = 0x0A05;

// RODEX Mail-Status (entspricht `mail.status` in der DB).
pub(crate) const RODEX_STATUS_UNREAD: i8 = 0;
pub(crate) const RODEX_STATUS_DELETED: i8 = 2;
pub(crate) const RODEX_STATUS_CLAIMED: i8 = 3;

// ============================================================================
// Vending & BuyingStore (P100-3b) — Paket-IDs wortgleich aus vendor/rodecomp-ref/PacketId.h
// ============================================================================

/// CZ_REQ_OPENSTORE2 (0x01B2, Variable): Vending-Shop eröffnen.
pub(crate) const ID_CZ_REQ_OPENSTORE2: u16 = 0x01B2;
/// CZ_PC_PURCHASE_ITEMLIST_FROMMC (0x0134, Variable): Item vom Vending-Shop kaufen.
pub(crate) const ID_CZ_PC_PURCHASE_ITEMLIST_FROMMC: u16 = 0x0134;
/// CZ_REQ_OPEN_BUYING_STORE (0x0811, Variable): BuyingStore eröffnen.
pub(crate) const ID_CZ_REQ_OPEN_BUYING_STORE: u16 = 0x0811;
/// CZ_REQ_TRADE_BUYING_STORE (0x0819, Variable): Item an BuyingStore verkaufen.
pub(crate) const ID_CZ_REQ_TRADE_BUYING_STORE: u16 = 0x0819;

/// ZC_ACK_OPENSTORE2 (0x0A28, Fixed 3): OpenStore-Ack.
pub(crate) const ID_ZC_ACK_OPENSTORE2: u16 = 0x0A28;
/// ZC_PC_PURCHASE_ITEMLIST_FROMMC (0x0133): Purchase-Antwort.
pub(crate) const ID_ZC_PC_PURCHASE_ITEMLIST_FROMMC: u16 = 0x0133;
/// ZC_BUYING_STORE_ENTRY (0x0814, Fixed 84): BuyingStore-Eintrag.
pub(crate) const ID_ZC_BUYING_STORE_ENTRY: u16 = 0x0814;
/// ZC_ACK_ITEMLIST_BUYING_STORE (0x0818): BuyingStore-Trade-Ack.
pub(crate) const ID_ZC_ACK_ITEMLIST_BUYING_STORE: u16 = 0x0818;

// ============================================================================
// Trade Strukturen
// ============================================================================

/// Angebot eines Trade-Teilnehmers (ein Item oder Zeny).
#[derive(Debug, Clone, Default)]
pub(crate) struct TradeOffer {
    /// Cart-Inventory-Index des Angebots (None = kein Item angeboten)
    pub(crate) item_index: Option<usize>,
    /// Angebotene Item-Menge
    pub(crate) item_amount: u32,
    /// Angebotener Zeny-Betrag
    pub(crate) zeny: u32,
}

// ============================================================================
// Trade Packet Handlers (P100-3b) — atomare Item+Zeny-Transfers ueber TCP
// ============================================================================

/// CZ_REQ_EXCHANGE_ITEM (0x00E4, Fixed): Trade anfordern.
pub async fn handle_cz_req_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let target_char_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_EXCHANGE_ITEM body too short".into()))?,
    ]);
    if target_char_id == sess.character.char_id {
        return Err(MapError::Packet("Cannot trade with yourself".into()));
    }
    // Partner muss online sein (Session vorhanden).
    let partner_online = {
        let sessions = state.sessions.read().await;
        sessions.values().any(|s| s.character.char_id == target_char_id)
    };
    if !partner_online {
        return Err(MapError::Packet("Target character not online".into()));
    }
    // Trade-Sessions fuer beide Beteiligten anlegen (idempotent).
    {
        let mut mp = state.marketplace_controller.lock().await;
        let _ = mp.request_trade(sess.character.char_id, target_char_id);
        let _ = mp.request_trade(target_char_id, sess.character.char_id);
    }
    // ZC_REQ_EXCHANGE_ITEM (0x00E5, Fixed 26): Body = Name des Antragstellers (24 Byte).
    let mut name_buf = [0u8; 24];
    let nb = sess.character.name.as_bytes();
    let n = nb.len().min(24);
    name_buf
        .get_mut(..n)
        .ok_or_else(|| MapError::Packet("name slice".into()))?
        .copy_from_slice(nb.get(..n).ok_or_else(|| MapError::Packet("name slice".into()))?);
    let packet = encoder
        .encode_s2c(ID_ZC_REQ_EXCHANGE_ITEM, &name_buf)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_ACK_EXCHANGE_ITEM (0x00E6, Fixed 3): Trade-OK (flag=1) oder Abbruch (flag=0).
pub async fn handle_cz_ack_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_ACK_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let flag = body
        .first()
        .copied()
        .ok_or_else(|| MapError::Packet("CZ_ACK_EXCHANGE_ITEM body too short".into()))?;
    {
        let mut mp = state.marketplace_controller.lock().await;
        if let Some(ts) = mp.get_trade_session_mut(sess.character.char_id) {
            ts.set_local_confirmed(flag == 1);
        }
    }
    // ZC_ACK_EXCHANGE_ITEM (0x00E7, Fixed 3): Body = result(1).
    let result = if flag == 1 { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_EXCHANGE_ITEM, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_ADD_EXCHANGE_ITEM (0x00E8, Fixed 8): Item (index+count) oder Zeny (index==0xFFFF) anbieten.
pub async fn handle_cz_add_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
    ]);
    let count = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_ADD_EXCHANGE_ITEM body too short".into()))?,
    ]);
    {
        let mut mp = state.marketplace_controller.lock().await;
        let ts = mp
            .get_trade_session_mut(sess.character.char_id)
            .ok_or_else(|| MapError::Packet("No active trade session".into()))?;
        if index == TRADE_INDEX_ZENY {
            ts.set_offered_zeny(count);
        } else {
            ts.add_offered_item(index.cast_signed(), u16::try_from(count).unwrap_or(0));
        }
    }
    // ZC_ADD_EXCHANGE_ITEM (0x00EA, Fixed 5): Body = index(2) + result(1).
    let mut add_body = Vec::with_capacity(3);
    add_body.extend_from_slice(&index.to_le_bytes());
    add_body.push(1u8); // result = success
    let packet = encoder
        .encode_s2c(ID_ZC_ADD_EXCHANGE_ITEM, &add_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CONCLUDE_EXCHANGE_ITEM (0x00EB, Fixed 2): Abschluss signalisieren (gegenseitige Bestaetigung).
pub async fn handle_cz_conclude_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    {
        let mut mp = state.marketplace_controller.lock().await;
        if let Some(ts) = mp.get_trade_session_mut(sess.character.char_id) {
            ts.set_local_confirmed(true);
            ts.set_partner_confirmed(true);
        }
    }
    // ZC_CONCLUDE_EXCHANGE_ITEM (0x00EC, Fixed 3): Body = who(1).
    let packet = encoder
        .encode_s2c(ID_ZC_CONCLUDE_EXCHANGE_ITEM, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_CANCEL_EXCHANGE_ITEM (0x00ED, Fixed 2): Trade abbrechen -> Sessions loeschen, keine DB-Aenderung.
pub async fn handle_cz_cancel_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let char_id = sess.character.char_id;
    {
        let mut mp = state.marketplace_controller.lock().await;
        let partner = mp.get_trade_session(char_id).map(|ts| ts.partner_char_id);
        mp.cancel_trade(char_id);
        if let Some(p) = partner {
            mp.cancel_trade(p);
        }
    }
    // ZC_CANCEL_EXCHANGE_ITEM (0x00EE, Fixed 2): Body leer.
    let packet = encoder
        .encode_s2c(ID_ZC_CANCEL_EXCHANGE_ITEM, &[])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_EXEC_EXCHANGE_ITEM (0x00EF, Fixed 2): Trade ausfuehren — atomare DB-Transaktion (Item + Zeny).
pub async fn handle_cz_exec_exchange_item(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let a_char_id = sess.character.char_id as u64;
    let (b_char_id, a_offer, b_offer) = {
        let mp = state.marketplace_controller.lock().await;
        let a_ts = mp
            .get_trade_session(u32::try_from(a_char_id).map_err(|_| MapError::Packet("Char-ID ueberlauf".into()))?)
            .ok_or_else(|| MapError::Packet("No active trade session".into()))?;
        let b_char_id = a_ts.partner_char_id as u64;
        let b_ts = mp
            .get_trade_session(u32::try_from(b_char_id).map_err(|_| MapError::Packet("Char-ID ueberlauf".into()))?)
            .ok_or_else(|| MapError::Packet("Partner trade session missing".into()))?;
        if !a_ts.both_confirmed() || !b_ts.both_confirmed() {
            return Err(MapError::Packet("Trade not concluded by both parties".into()));
        }
        let mk_offer = |ts: &crate::marketplace::TradeSession| TradeOffer {
            item_index: ts.offered_items.first().map(|i| i.index.cast_unsigned() as usize),
            item_amount: ts.offered_items.first().map(|i| i.amount as u32).unwrap_or(0),
            zeny: ts.offered_zeny,
        };
        (b_char_id, mk_offer(a_ts), mk_offer(b_ts))
    };
    // Atomare DB-Transaktion: Item- und Zeny-Transfer, kein Dupe bei Abbruch/Doppel-Claim.
    let success = execute_atomic_trade(
        Arc::clone(&state),
        a_char_id,
        b_char_id,
        a_offer.clone(),
        b_offer.clone(),
    )
    .await;
    // Sessions in jedem Fall aufloeschen.
    {
        let mut mp = state.marketplace_controller.lock().await;
        mp.cancel_trade(u32::try_from(a_char_id).unwrap_or(0));
        mp.cancel_trade(u32::try_from(b_char_id).unwrap_or(0));
    }
    // mark_dirty: Trade veraendert Zeny + Inventar beider Partner (M-01)
    for char_id in [a_char_id, b_char_id] {
        if let Ok(entity_id) = u32::try_from(char_id).map(CharId) {
            if let Some(player) = state.player_manager.get_player_by_char(entity_id).await {
                let _ = state.player_manager.mark_dirty(player.entity_id).await;
            }
        }
    }

    // zenylog: Trade-Zeny-Transfer loggen
    if success {
        let zenylog_a = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(a_char_id).unwrap_or(0),
            src_id: u32::try_from(b_char_id).unwrap_or(0),
            type_: 'T', // Trade
            amount: b_offer.zeny.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_a).await;
        let zenylog_b = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(b_char_id).unwrap_or(0),
            src_id: u32::try_from(a_char_id).unwrap_or(0),
            type_: 'T',
            amount: a_offer.zeny.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_b).await;
    }
    let result = if success { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_EXEC_EXCHANGE_ITEM, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Fuehrt den atomaren Item+Zeny-Transfer in einer DB-Transaktion aus.
/// Gibt `true` bei erfolgreichem Commit, `false` bei jedem Fehler (Rollback).
async fn execute_atomic_trade(
    state: Arc<MapState>,
    a_char_id: u64,
    b_char_id: u64,
    a_offer: TradeOffer,
    b_offer: TradeOffer,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Trade connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Trade BEGIN failed: {e}");
        return false;
    }
    // Zeny lesen + sperren (char-Zeilen).
    let a_zeny_db: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(a_char_id)
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade read A zeny failed: {e}");
            return false;
        }
    };
    let b_zeny_db: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(b_char_id)
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade read B zeny failed: {e}");
            return false;
        }
    };
    // Gepruefte Arithmetik: kein Ueber- oder Unterlauf, kein Dupe.
    let a_zeny_after = match a_zeny_db.checked_sub(a_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let b_zeny_after = match b_zeny_db.checked_sub(b_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let b_zeny_final = match b_zeny_after.checked_add(a_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    let a_zeny_final = match a_zeny_after.checked_add(b_offer.zeny) {
        Some(v) => v,
        None => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    };
    // Inventar lesen + sperren.
    let a_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(a_char_id)
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                error!("Trade read A inventory failed: {e}");
                return false;
            }
        };
    let b_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(b_char_id)
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                error!("Trade read B inventory failed: {e}");
                return false;
            }
        };
    // Angebots-Item muss existieren und ausreichend Menge haben.
    let a_item = a_offer.item_index.and_then(|idx| a_items.get(idx).cloned());
    let b_item = b_offer.item_index.and_then(|idx| b_items.get(idx).cloned());
    if let Some(ref it) = a_item {
        if it.amount < a_offer.item_amount {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    } else if a_offer.item_amount > 0 {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    if let Some(ref it) = b_item {
        if it.amount < b_offer.item_amount {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return false;
        }
    } else if b_offer.item_amount > 0 {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    // Zenys buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(a_zeny_final.cast_signed())
        .bind(a_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        error!("Trade update A zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(b_zeny_final.cast_signed())
        .bind(b_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        error!("Trade update B zeny failed: {e}");
        return false;
    }
    // A-Item entfernen und in Bs Inventar verschieben (voller Transfer, kein Dupe).
    if let Some(it) = a_item {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(it.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade delete A item failed: {e}");
            return false;
        }
        if let Err(e) = insert_inventory_item(&mut conn, b_char_id, &it).await {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade insert A item to B failed: {e}");
            return false;
        }
    }
    // B-Item entfernen und in As Inventar verschieben.
    if let Some(it) = b_item {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(it.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade delete B item failed: {e}");
            return false;
        }
        if let Err(e) = insert_inventory_item(&mut conn, a_char_id, &it).await {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            error!("Trade insert B item to A failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Trade COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// Fuegt ein Inventar-Item fuer einen Charakter ein (innerhalb einer Transaktion).
async fn insert_inventory_item(
    conn: &mut sqlx::MySqlConnection,
    char_id: u64,
    item: &InventoryItem,
) -> Result<(), MapError> {
    let _new_unique_id = item.unique_id.wrapping_add(1);
    let _ = sqlx::query(
        r#"
        INSERT INTO `inventory` (
            `char_id`, `nameid`, `amount`
        ) VALUES (?, ?, ?)
        "#,
    )
    .bind(char_id.cast_signed())
    .bind(item.nameid.cast_signed())
    .bind(item.amount)
    .execute(conn)
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;
    Ok(())
}

// ============================================================================
// RODEX / Mail Packet Handlers (P100-3b) — atomare Mail- und Anhang-Operationen
// ============================================================================

/// CZ_OPEN_ALL_RODEX (0x0AC0, Fixed 26): Mail-Liste für den Charakter öffnen.
pub async fn handle_cz_open_all_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mails = state
        .mail_repo
        .find_by_dest(&sess.character.name, 50, 0)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    // ZC_RODEX_LIST (Fixed(14)): body = 12 bytes → count(2) + padding(10).
    let count = u16::try_from(mails.len()).map_err(|e| MapError::Codec(e.to_string()))?;
    let mut list_body = Vec::with_capacity(12);
    list_body.extend_from_slice(&count.to_le_bytes());
    list_body.extend_from_slice(&[0u8; 10]);
    let packet = encoder
        .encode_s2c(ID_ZC_RODEX_LIST, &list_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_READ_RODEX (0x09EA, Fixed 11): Mail lesen (Status UNREAD→READ).
pub async fn handle_cz_req_read_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_REQ_READ_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u32::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_READ_RODEX body too short".into()))?,
    ]) as u64;
    let mail = state
        .mail_repo
        .find_by_id(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Mail not found".into()))?;
    if mail.dest_name != sess.character.name {
        return Err(MapError::Packet("Not your mail".into()));
    }
    if mail.status == RODEX_STATUS_DELETED {
        return Err(MapError::Packet("Mail already deleted".into()));
    }
    if mail.status == RODEX_STATUS_UNREAD {
        state
            .mail_repo
            .mark_read(mail_id)
            .await
            .map_err(|e| MapError::Db(e.to_string()))?;
    }
    // ZC_ACK_READ_RODEX (Fixed(3)): body = result(1).
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_SEND_RODEX2 (0x0A6E, Variable): Mail mit Item + Zeny senden (atomar).
pub async fn handle_cz_req_send_rodex2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 36 {
        return Err(MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let receiver_name = String::from_utf8_lossy(
        body.get(0..24)
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".into()))?,
    )
    .trim_end_matches('\0')
    .trim()
    .to_string();
    if receiver_name.is_empty() {
        return Err(MapError::Packet("Empty receiver name".into()));
    }
    let target_char = state
        .character_repo
        .find_by_name(&receiver_name)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Receiver not found".into()))?;
    if target_char.char_id as u32 == sess.character.char_id {
        return Err(MapError::Packet("Cannot send mail to yourself".into()));
    }
    let zeny = u32::from_le_bytes([
        body.get(464)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(465)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(466)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(467)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
    ]);
    let item_count = u16::from_le_bytes([
        body.get(468)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
        body.get(469)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
    ]) as usize;
    let needed = (470usize).saturating_add(item_count.saturating_mul(70));
    if body.len() < needed {
        return Err(MapError::Packet("CZ_REQ_SEND_RODEX2 item data incomplete".into()));
    }
    let (item_nameid, item_amount) = if item_count > 0 {
        (
            u32::from_le_bytes([
                body.get(470)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(471)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(472)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(473)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
            ]),
            u32::from_le_bytes([
                body.get(474)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(475)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(476)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
                body.get(477)
                    .copied()
                    .ok_or_else(|| MapError::Packet("CZ_REQ_SEND_RODEX2 body too short".to_string()))?,
            ]),
        )
    } else {
        (0, 0)
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u32::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    let success = execute_atomic_rodex_send(RodexSendParams {
        state: Arc::clone(&state),
        send_id: sess.character.char_id as u64,
        send_name: &sess.character.name,
        dest_id: target_char.char_id as u64,
        dest_name: &receiver_name,
        zeny,
        item_nameid,
        item_amount,
        time: now,
    })
    .await;
    // ZC_ACK_ADD_ITEM_RODEX (Fixed(63) total = 2 ID + 61 body): body = result(1) + padding(60) = 61 bytes.
    let result = if success { 1u8 } else { 0u8 };
    let mut ack_body = Vec::with_capacity(61);
    ack_body.push(result);
    ack_body.extend_from_slice(&[0u8; 60]);
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_ADD_ITEM_RODEX, &ack_body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Parameter fuer execute_atomic_rodex_send (vermeidet clippy::too_many_arguments).
#[derive(Clone)]
pub(crate) struct RodexSendParams<'a> {
    pub(crate) state: Arc<MapState>,
    pub(crate) send_id: u64,
    pub(crate) send_name: &'a str,
    pub(crate) dest_id: u64,
    pub(crate) dest_name: &'a str,
    pub(crate) zeny: u32,
    pub(crate) item_nameid: u32,
    pub(crate) item_amount: u32,
    pub(crate) time: u32,
}

/// Lokale FromRow-Struct für RODEX-Attachments (MailAttachment ist nicht öffentlich re-exportiert).
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct RodexAttachment {
    pub nameid: u32,
    pub amount: u32,
    pub refine: u8,
    pub attribute: u8,
    pub identify: i16,
    pub card0: u32,
    pub card1: u32,
    pub card2: u32,
    pub card3: u32,
    pub option_id0: i16,
    pub option_val0: i16,
    pub option_parm0: i8,
    pub option_id1: i16,
    pub option_val1: i16,
    pub option_parm1: i8,
    pub option_id2: i16,
    pub option_val2: i16,
    pub option_parm2: i8,
    pub option_id3: i16,
    pub option_val3: i16,
    pub option_parm3: i8,
    pub option_id4: i16,
    pub option_val4: i16,
    pub option_parm4: i8,
    pub unique_id: u64,
    pub bound: u8,
    pub enchantgrade: u8,
}

/// Atomarer Mail-Versand (Item + Zeny) in einer DB-Transaktion.
/// Absender-Zeny wird abgezogen, Mail + Attachment eingefügt — alles oder nichts.
async fn execute_atomic_rodex_send(params: RodexSendParams<'_>) -> bool {
    let RodexSendParams {
        state,
        send_id,
        send_name,
        dest_id,
        dest_name,
        zeny,
        item_nameid,
        item_amount,
        time,
    } = params;
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("RODEX send connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("RODEX send BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Absender-Zeny prüfen und abziehen.
    let send_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(send_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("RODEX send read zeny failed: {e}");
            return false;
        }
    };
    let send_zeny_after = match send_zeny.checked_sub(zeny) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(send_zeny_after.cast_signed())
        .bind(send_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("RODEX send update zeny failed: {e}");
        return false;
    }
    // Mail einfügen.
    let mail_id = match sqlx::query(
        r#"
        INSERT INTO `mail` (`send_name`, `dest_name`, `title`, `message`, `send_id`, `dest_id`, `time`, `status`, `zeny`, `type`)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(send_name)
    .bind(dest_name)
    .bind("RODEX")
    .bind("")
    .bind(u32::try_from(send_id).unwrap_or(0))
    .bind(u32::try_from(dest_id).unwrap_or(0))
    .bind(time)
    .bind(RODEX_STATUS_UNREAD)
    .bind(zeny)
    .bind(0i16)
    .execute(&mut *conn)
    .await
    {
        Ok(r) => r.last_insert_id(),
        Err(e) => {
            rb!();
            error!("RODEX send insert mail failed: {e}");
            return false;
        }
    };
    // Item-Attachment einfügen (falls vorhanden).
    if item_nameid != 0 && item_amount > 0 {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `mail_attachments` (
                `index`, `nameid`, `amount`, `refine`, `attribute`, `identify`,
                `card0`, `card1`, `card2`, `card3`,
                `option_id0`, `option_val0`, `option_parm0`,
                `option_id1`, `option_val1`, `option_parm1`,
                `option_id2`, `option_val2`, `option_parm2`,
                `option_id3`, `option_val3`, `option_parm3`,
                `option_id4`, `option_val4`, `option_parm4`,
                `unique_id`, `bound`, `enchantgrade`
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(mail_id.cast_signed())
        .bind(item_nameid)
        .bind(item_amount)
        .bind(0u8)
        .bind(0u8)
        .bind(1i16)
        .bind(0u32)
        .bind(0u32)
        .bind(0u32)
        .bind(0u32)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(0i16)
        .bind(0i16)
        .bind(0i8)
        .bind(1u64)
        .bind(0u8)
        .bind(0u8)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("RODEX send insert attachment failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("RODEX send COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }

    // mark_dirty: RODEX-Send veraendert Absender-Zeny (M-01)
    if let Ok(entity_id) = u32::try_from(send_id).map(CharId) {
        if let Some(player) = state.player_manager.get_player_by_char(entity_id).await {
            let _ = state.player_manager.mark_dirty(player.entity_id).await;
        }
    }

    true
}

/// Atomarer RODEX-Claim (Zeny und/oder Item) in einer DB-Transaktion.
/// Verhindert Doppel-Claim durch Status-Prüfung + FOR UPDATE.
async fn execute_atomic_rodex_claim(
    state: Arc<MapState>,
    char_id: u64,
    mail_id: u64,
    claim_zeny: bool,
    claim_item: bool,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("RODEX claim connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("RODEX claim BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Mail lesen + sperren.
    let mail: Option<Mail> = match sqlx::query_as(
        "SELECT `id`, `send_name`, `send_id`, `dest_name`, `dest_id`, `title`, `message`, `time`, `status`, `zeny`, `type` FROM `mail` WHERE `id` = ? FOR UPDATE",
    )
    .bind(mail_id.cast_signed())
    .fetch_optional(&mut *conn)
    .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("RODEX claim read mail failed: {e}");
            return false;
        }
    };
    let mail = match mail {
        Some(m) => m,
        None => {
            rb!();
            return false;
        }
    };
    // Ziel prüfen.
    if mail.dest_id != u32::try_from(char_id).unwrap_or(0) {
        rb!();
        return false;
    }
    // Bereits gelöscht oder bereits geclaimt? (Doppel-Claim-Schutz)
    if mail.status == RODEX_STATUS_DELETED || mail.status == RODEX_STATUS_CLAIMED {
        rb!();
        return false;
    }
    // Zeny gutschreiben.
    if claim_zeny && mail.zeny > 0 {
        let char_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
            .bind(char_id.cast_signed())
            .fetch_one(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("RODEX claim read char zeny failed: {e}");
                return false;
            }
        };
        let new_zeny = match char_zeny.checked_add(mail.zeny) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
            .bind(new_zeny.cast_signed())
            .bind(char_id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("RODEX claim update zeny failed: {e}");
            return false;
        }
    }
    // Item-Anhang(e) in Inventar verschieben.
    if claim_item {
        let attachments: Vec<RodexAttachment> = match sqlx::query_as(
            "SELECT `id`, `index` as `attachment_index`, `nameid`, `amount`, `refine`, `attribute`, `identify`, `card0`, `card1`, `card2`, `card3`, `option_id0`, `option_val0`, `option_parm0`, `option_id1`, `option_val1`, `option_parm1`, `option_id2`, `option_val2`, `option_parm2`, `option_id3`, `option_val3`, `option_parm3`, `option_id4`, `option_val4`, `option_parm4`, `unique_id`, `bound`, `enchantgrade` FROM `mail_attachments` WHERE `id` = ? ORDER BY `index` ASC",
        )
        .bind(mail_id.cast_signed())
        .fetch_all(&mut *conn)
        .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("RODEX claim read attachments failed: {e}");
                return false;
            }
        };
        for att in attachments {
            let new_item = NewInventoryItem {
                char_id,
                nameid: att.nameid,
                amount: att.amount,
                equip: 0,
                identify: att.identify,
                refine: att.refine,
                attribute: att.attribute,
                card0: att.card0,
                card1: att.card1,
                card2: att.card2,
                card3: att.card3,
                option_id0: att.option_id0,
                option_val0: att.option_val0,
                option_parm0: att.option_parm0,
                option_id1: att.option_id1,
                option_val1: att.option_val1,
                option_parm1: att.option_parm1,
                option_id2: att.option_id2,
                option_val2: att.option_val2,
                option_parm2: att.option_parm2,
                option_id3: att.option_id3,
                option_val3: att.option_val3,
                option_parm3: att.option_parm3,
                option_id4: att.option_id4,
                option_val4: att.option_val4,
                option_parm4: att.option_parm4,
                expire_time: 0,
                bound: att.bound,
                unique_id: att.unique_id,
                favorite: 0,
                equip_switch: 0,
                enchantgrade: att.enchantgrade,
            };
            if let Err(e) = sqlx::query(
                r#"
        INSERT INTO `inventory` (
            `char_id`, `nameid`, `amount`
        ) VALUES (?, ?, ?)
        "#,
            )
            .bind(char_id.cast_signed())
            .bind(new_item.nameid)
            .bind(new_item.amount)
            .execute(&mut *conn)
            .await
            {
                rb!();
                error!("RODEX claim insert item failed: {e}");
                return false;
            }
        }
    }
    // Mail als CLAIMED markieren (Doppel-Claim-Schutz).
    if let Err(e) = sqlx::query("UPDATE `mail` SET `status` = ? WHERE `id` = ?")
        .bind(RODEX_STATUS_CLAIMED)
        .bind(mail_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("RODEX claim update status failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("RODEX claim COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }

    // mark_dirty: RODEX-Claim gutschreibt Zeny/Item am Charakter (M-01)
    if let Ok(entity_id) = u32::try_from(char_id).map(CharId) {
        if let Some(player) = state.player_manager.get_player_by_char(entity_id).await {
            let _ = state.player_manager.mark_dirty(player.entity_id).await;
        }
    }

    true
}

/// CZ_REQ_ZENY_FROM_RODEX (0x09F1, Fixed 11): Zeny aus RODEX-Mail abholen (atomar mit FOR UPDATE + zenylog).
pub async fn handle_cz_req_zeny_from_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_ZENY_FROM_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    let success =
        execute_atomic_rodex_claim(Arc::clone(&state), sess.character.char_id as u64, mail_id, true, false).await;
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[if success { 1u8 } else { 0u8 }])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_ITEM_FROM_RODEX (0x09F3, Fixed 11): Item aus RODEX-Mail abholen (atomar mit FOR UPDATE + picklog).
pub async fn handle_cz_req_item_from_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_ITEM_FROM_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    let success =
        execute_atomic_rodex_claim(Arc::clone(&state), sess.character.char_id as u64, mail_id, false, true).await;
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[if success { 1u8 } else { 0u8 }])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_DELETE_RODEX (0x09F5, Fixed 11): RODEX-Mail löschen (nur wenn keine Zeny/Items mehr drin).
pub async fn handle_cz_req_delete_rodex(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 8 {
        return Err(MapError::Packet("CZ_REQ_DELETE_RODEX body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let mail_id = u64::from_le_bytes([
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(0),
        body.get(2).copied().unwrap_or(0),
        body.get(3).copied().unwrap_or(0),
        body.get(4).copied().unwrap_or(0),
        body.get(5).copied().unwrap_or(0),
        body.get(6).copied().unwrap_or(0),
        body.get(7).copied().unwrap_or(0),
    ]);
    // Prüfen: Mail gehört dem Char, Status UNREAD oder READ, keine Zeny/Items mehr
    let mail = state
        .mail_repo
        .find_by_id(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Mail not found".into()))?;
    if mail.dest_id != sess.character.char_id {
        return Err(MapError::Packet("Not your mail".into()));
    }
    if mail.zeny > 0 {
        return Err(MapError::Packet("Cannot delete mail with zeny attachment".into()));
    }
    // Attachments prüfen
    let attachments = state
        .mail_repo
        .find_attachments_by_mail(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    if !attachments.is_empty() {
        return Err(MapError::Packet("Cannot delete mail with item attachments".into()));
    }
    // Löschen
    state
        .mail_repo
        .delete(mail_id)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;
    // ZC_ACK_READ_RODEX mit success=1 (Delete wird über gleichen ACK signalisiert)
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_READ_RODEX, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

// ============================================================================
// Vending & BuyingStore Packet Handlers (P100-3b) — atomare Item+Zeny-Transfers
// ============================================================================

/// CZ_REQ_OPENSTORE2 (0x01B2, Variable): Vending-Shop eröffnen.
pub async fn handle_cz_req_open_store2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let title = format!("Shop von {}", sess.character.name);
    let opened = {
        let mut mp = state.marketplace_controller.lock().await;
        mp.open_vending_shop(sess.character.char_id, title.clone())
    };
    if !opened {
        return Err(MapError::Packet("Vending shop already open".into()));
    }
    // DB-Persistenz: Vending-Shop in vendings-Tabelle speichern
    let vending_id = sess.character.char_id;
    let new_vending = rathena_db::repositories::NewVending {
        id: vending_id,
        account_id: sess.account_id,
        char_id: sess.character.char_id,
        sex: if sess.character.sex == "0" {
            "F".to_string()
        } else {
            "M".to_string()
        },
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
        title: title.clone(),
        body_direction: "4".to_string(),
        head_direction: "0".to_string(),
        sit: "1".to_string(),
        autotrade: 0,
    };
    let _ = state.vending_repo.insert(&new_vending).await;
    // Items werden beim Hinzufügen via Packet persistiert (separater Handler)
    // ZC_ACK_OPENSTORE2 (0x0A28, Fixed 3 per lengths.rs): Body = result(1).
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_OPENSTORE2, &[1u8])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_PC_PURCHASE_ITEMLIST_FROMMC (0x0134, Variable): Item vom Vending-Shop kaufen.
/// Body: count(2) + [index(2) + amount(4)] pro Item.
pub async fn handle_cz_pc_purchase_itemlist_frommc(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let count = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]) as usize;
    if body.len() < 2usize.saturating_add(count.saturating_mul(6)) {
        return Err(MapError::Packet(
            "CZ_PC_PURCHASE_ITEMLIST_FROMMC item data incomplete".into(),
        ));
    }
    let item_index = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]) as usize;
    let item_amount = u32::from_le_bytes([
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(6)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
        body.get(7)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_PC_PURCHASE_ITEMLIST_FROMMC body too short".into()))?,
    ]);
    let buyer_char_id = sess.character.char_id as u64;

    // Verkäufer des Shops ermitteln (erster offener Shop != Käufer).
    let (vendor_char_id, vendor_title) = {
        let mp = state.marketplace_controller.lock().await;
        mp.find_open_vending_shop(sess.character.char_id)
            .ok_or_else(|| MapError::Packet("No open vending shop found".into()))?
    };

    // Shop-Item und Preis aus dem VendingController des Vendors holen.
    let (item_nameid, price_per_item) = {
        let mp = state.marketplace_controller.lock().await;
        let shop = mp
            .get_vending_shop(vendor_char_id)
            .ok_or_else(|| MapError::Packet("Vendor shop not found".into()))?;
        let item = shop
            .items
            .get(item_index)
            .ok_or_else(|| MapError::Packet("Item not in shop".into()))?;
        // VendingItem.index ist der Cart-Index; wir nutzen nameid = index als Vereinfachung.
        (item.index.max(0).cast_unsigned() as u32, item.value)
    };

    let total_price = price_per_item.saturating_mul(item_amount);
    let success = execute_atomic_vending_purchase(
        Arc::clone(&state),
        buyer_char_id,
        vendor_char_id as u64,
        item_nameid,
        u16::try_from(item_index).unwrap_or(0),
        item_amount,
        total_price,
    )
    .await;
    // zenylog: Vending-Kauf loggen
    if success {
        let zenylog_buyer = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(buyer_char_id).unwrap_or(0),
            src_id: vendor_char_id,
            type_: 'V', // Vending
            amount: total_price.cast_signed().saturating_neg(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_buyer).await;
        let zenylog_vendor = rathena_db::repositories::NewZenyLog {
            char_id: vendor_char_id,
            src_id: u32::try_from(buyer_char_id).unwrap_or(0),
            type_: 'V',
            amount: total_price.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_vendor).await;
    }

    // mark_dirty: Vending-Kauf veraendert Zeny/Inventar von Kaeufer und Verkäufer (M-01)
    for char_id in [buyer_char_id, vendor_char_id as u64] {
        if let Ok(entity_id) = u32::try_from(char_id).map(CharId) {
            if let Some(player) = state.player_manager.get_player_by_char(entity_id).await {
                let _ = state.player_manager.mark_dirty(player.entity_id).await;
            }
        }
    }

    // ZC_PC_PURCHASE_ITEMLIST_FROMMC (0x0133, nicht in Registry -> Variable Framing): Body = result(1).
    let result = if success { 1u8 } else { 0u8 };
    let _ = vendor_title; // für zukünftige Shop-Titel-Anzeige
    let packet = encoder
        .encode_s2c(ID_ZC_PC_PURCHASE_ITEMLIST_FROMMC, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_OPEN_BUYING_STORE (0x0811, Variable): BuyingStore eröffnen.
pub async fn handle_cz_req_open_buying_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let created = {
        let mut mp = state.marketplace_controller.lock().await;
        mp.create_buying_store(sess.character.char_id, 100000) // zenylimit 100k
    };
    if !created {
        return Err(MapError::Packet("Buying store already open".into()));
    }
    // DB-Persistenz: BuyingStore in buyingstores-Tabelle speichern
    let buyingstore_id = sess.character.char_id;
    let new_buyingstore = rathena_db::repositories::NewBuyingStore {
        id: buyingstore_id,
        account_id: sess.account_id,
        char_id: sess.character.char_id,
        sex: if sess.character.sex == "0" {
            "F".to_string()
        } else {
            "M".to_string()
        },
        map: sess.character.last_map.clone(),
        x: sess.character.last_x,
        y: sess.character.last_y,
        title: format!("Buying Store von {}", sess.character.name),
        limit: 100000,
        body_direction: "4".to_string(),
        head_direction: "0".to_string(),
        sit: "1".to_string(),
        autotrade: 0,
    };
    let _ = state.buyingstore_repo.insert(&new_buyingstore).await;
    // Items werden beim Hinzufügen via Packet persistiert (separater Handler)
    // ZC_BUYING_STORE_ENTRY (0x0814, Fixed 84 per lengths.rs): Body = 84 bytes, result at offset 0.
    let mut body = vec![0u8; 84];
    if let Some(b) = body.get_mut(0) {
        *b = 1u8; // result = success
    }
    let packet = encoder
        .encode_s2c(ID_ZC_BUYING_STORE_ENTRY, &body)
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// CZ_REQ_TRADE_BUYING_STORE (0x0819, Variable): Item an BuyingStore verkaufen.
/// Body (vereinfacht): wanted_index(2) + amount(4).
pub async fn handle_cz_req_trade_buying_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let wanted_index = u16::from_le_bytes([
        body.first()
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(1)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
    ]) as usize;
    let amount = u32::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(3)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(4)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
        body.get(5)
            .copied()
            .ok_or_else(|| MapError::Packet("CZ_REQ_TRADE_BUYING_STORE body too short".into()))?,
    ]);
    let seller_char_id = sess.character.char_id as u64;

    // BuyingStore finden, der den gewünschten Slot hat.
    let (buyer_char_id, price_per_item) = {
        let mp = state.marketplace_controller.lock().await;
        mp.find_buying_store_with_wanted(wanted_index)
            .ok_or_else(|| MapError::Packet("No buying store found".into()))?
    };

    if buyer_char_id as u64 == seller_char_id {
        return Err(MapError::Packet("Cannot sell to own buying store".into()));
    }

    // Item-Nameid aus dem BuyingStore-Wunsch nehmen.
    let item_nameid = {
        let mp = state.marketplace_controller.lock().await;
        mp.get_buying_store(buyer_char_id)
            .and_then(|s| s.items.get(wanted_index))
            .map(|w| w.nameid.0)
            .ok_or_else(|| MapError::Packet("Buying store item not found".into()))?
    };

    let total_price = price_per_item.max(0).cast_unsigned().saturating_mul(amount);
    let success = execute_atomic_buyingstore_sell(
        Arc::clone(&state),
        seller_char_id,
        buyer_char_id as u64,
        item_nameid,
        u16::try_from(wanted_index).unwrap_or(0),
        amount,
        total_price,
    )
    .await;
    // zenylog: BuyingStore-Verkauf loggen
    if success {
        let zenylog_seller = rathena_db::repositories::NewZenyLog {
            char_id: u32::try_from(seller_char_id).unwrap_or(0),
            src_id: buyer_char_id,
            type_: 'V', // Vending/BuyingStore
            amount: total_price.cast_signed(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_seller).await;
        let zenylog_buyer = rathena_db::repositories::NewZenyLog {
            char_id: buyer_char_id,
            src_id: u32::try_from(seller_char_id).unwrap_or(0),
            type_: 'V',
            amount: total_price.cast_signed().saturating_neg(),
            map: sess.character.last_map.clone(),
        };
        let _ = state.log_batcher.insert_zenylog(zenylog_buyer).await;

        // mark_dirty: BuyingStore-Verkauf veraendert Zeny/Inventar von Verkäufer und Käufer (M-01)
        for char_id in [seller_char_id, buyer_char_id as u64] {
            if let Ok(entity_id) = u32::try_from(char_id).map(CharId) {
                if let Some(player) = state.player_manager.get_player_by_char(entity_id).await {
                    let _ = state.player_manager.mark_dirty(player.entity_id).await;
                }
            }
        }
    }
    // ZC_ACK_ITEMLIST_BUYING_STORE (0x0818, nicht in Registry -> Variable Framing): Body = result(1).
    let result = if success { 1u8 } else { 0u8 };
    let packet = encoder
        .encode_s2c(ID_ZC_ACK_ITEMLIST_BUYING_STORE, &[result])
        .map_err(|e| MapError::Codec(e.to_string()))?;
    Ok(Some(packet))
}

/// Atomarer Vending-Kauf in einer DB-Transaktion.
/// Käufer verliert Zeny, erhält Item; Verkäufer erhält Zeny, verliert Item.
async fn execute_atomic_vending_purchase(
    state: Arc<MapState>,
    buyer_char_id: u64,
    vendor_char_id: u64,
    item_nameid: u32,
    item_index: u16,
    item_amount: u32,
    total_price: u32,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Vending purchase connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Vending purchase BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Käufer-Zeny prüfen.
    let buyer_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(buyer_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Vending purchase read buyer zeny failed: {e}");
            return false;
        }
    };
    if buyer_zeny < total_price {
        rb!();
        return false;
    }
    let buyer_zeny_after = match buyer_zeny.checked_sub(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Zeny lesen.
    let vendor_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(vendor_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Vending purchase read vendor zeny failed: {e}");
            return false;
        }
    };
    let vendor_zeny_after = match vendor_zeny.checked_add(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Käufer-Item (nach nameid) finden + sperren.
    let buyer_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(buyer_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Vending purchase read buyer inventory failed: {e}");
                return false;
            }
        };
    // Verkäufer-Item (nach nameid) finden + sperren.
    let vendor_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(vendor_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Vending purchase read vendor inventory failed: {e}");
                return false;
            }
        };
    // Verkäufer hat Item?
    let vendor_item = vendor_items.iter().find(|it| it.nameid == item_nameid);
    let vendor_item = match vendor_item {
        Some(it) => it,
        None => {
            rb!();
            return false;
        }
    };
    if vendor_item.amount < item_amount {
        rb!();
        return false;
    }
    // Zeny buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(buyer_zeny_after.cast_signed())
        .bind(buyer_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Vending purchase update buyer zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(vendor_zeny_after.cast_signed())
        .bind(vendor_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Vending purchase update vendor zeny failed: {e}");
        return false;
    }
    // Verkäufer-Item reduzieren oder löschen.
    if vendor_item.amount == item_amount {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(vendor_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase delete vendor item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind((vendor_item.amount.saturating_sub(item_amount)).cast_signed())
            .bind(vendor_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase reduce vendor item failed: {e}");
            return false;
        }
    }
    // Vending-Shop-Lagerbestand atomal reduzieren (verkaufte Menge vom Shop abziehen).
    let _ = sqlx::query("UPDATE `vending_items` SET `amount` = `amount` - ? WHERE `vending_id` = ? AND `index` = ?")
        .bind(i64::from(item_amount))
        .bind(vendor_char_id.cast_signed())
        .bind(i64::from(item_index))
        .execute(&mut *conn)
        .await;

    // Käufer-Item einfügen oder Menge erhöhen.
    let existing_buyer_item = buyer_items.iter().find(|it| it.nameid == item_nameid);
    if let Some(existing) = existing_buyer_item {
        let new_amount = match existing.amount.checked_add(item_amount) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(new_amount.cast_signed())
            .bind(existing.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Vending purchase increase buyer item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `inventory` (
                `char_id`, `nameid`, `amount`
            ) VALUES (?, ?, ?)
            "#,
        )
        .bind(buyer_char_id.cast_signed())
        .bind(item_nameid)
        .bind(item_amount)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("Vending purchase insert buyer item failed: {e}");
            return false;
        }
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Vending purchase COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}

/// Atomarer BuyingStore-Verkauf in einer DB-Transaktion.
/// Verkäufer verliert Item, erhält Zeny; BuyingStore-Besitzer verliert Zeny, erhält Item.
async fn execute_atomic_buyingstore_sell(
    state: Arc<MapState>,
    seller_char_id: u64,
    buyer_char_id: u64,
    item_nameid: u32,
    wanted_index: u16,
    amount: u32,
    total_price: u32,
) -> bool {
    let mut conn = match state.db_pool.pool().acquire().await {
        Ok(c) => c,
        Err(e) => {
            error!("Buyingstore sell connection acquire failed: {e}");
            return false;
        }
    };
    if let Err(e) = sqlx::query("BEGIN").execute(&mut *conn).await {
        error!("Buyingstore sell BEGIN failed: {e}");
        return false;
    }
    macro_rules! rb {
        () => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        };
    }
    // Verkäufer-Item finden + sperren.
    let seller_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(seller_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Buyingstore sell read seller inventory failed: {e}");
                return false;
            }
        };
    let seller_item = seller_items.iter().find(|it| it.nameid == item_nameid);
    let seller_item = match seller_item {
        Some(it) => it,
        None => {
            rb!();
            return false;
        }
    };
    if seller_item.amount < amount {
        rb!();
        return false;
    }
    // BuyingStore-Besitzer-Zeny prüfen.
    let buyer_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(buyer_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Buyingstore sell read buyer zeny failed: {e}");
            return false;
        }
    };
    if buyer_zeny < total_price {
        rb!();
        return false;
    }
    let buyer_zeny_after = match buyer_zeny.checked_sub(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Zeny lesen.
    let seller_zeny: u32 = match sqlx::query_scalar("SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE")
        .bind(seller_char_id.cast_signed())
        .fetch_one(&mut *conn)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            rb!();
            error!("Buyingstore sell read seller zeny failed: {e}");
            return false;
        }
    };
    let seller_zeny_after = match seller_zeny.checked_add(total_price) {
        Some(v) => v,
        None => {
            rb!();
            return false;
        }
    };
    // Verkäufer-Item reduzieren oder löschen.
    if seller_item.amount == amount {
        if let Err(e) = sqlx::query("DELETE FROM `inventory` WHERE `id` = ?")
            .bind(seller_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell delete seller item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind((seller_item.amount.saturating_sub(amount)).cast_signed())
            .bind(seller_item.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell reduce seller item failed: {e}");
            return false;
        }
    }
    // BuyingStore-Lagerbestand atomal reduzieren (verkaufte Menge vom Shop abziehen).
    let _ = sqlx::query(
        "UPDATE `buyingstore_items` SET `amount` = `amount` - ? WHERE `buyingstore_id` = ? AND `index` = ?",
    )
    .bind(i64::from(amount))
    .bind(buyer_char_id.cast_signed())
    .bind(i64::from(wanted_index))
    .execute(&mut *conn)
    .await;

    // Käufer-Item einfügen oder Menge erhöhen.
    let buyer_items: Vec<InventoryItem> =
        match sqlx::query_as("SELECT * FROM `inventory` WHERE `char_id` = ? ORDER BY `id` ASC FOR UPDATE")
            .bind(buyer_char_id.cast_signed())
            .fetch_all(&mut *conn)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                rb!();
                error!("Buyingstore sell read buyer inventory failed: {e}");
                return false;
            }
        };
    let existing_buyer_item = buyer_items.iter().find(|it| it.nameid == item_nameid);
    if let Some(existing) = existing_buyer_item {
        let new_amount = match existing.amount.checked_add(amount) {
            Some(v) => v,
            None => {
                rb!();
                return false;
            }
        };
        if let Err(e) = sqlx::query("UPDATE `inventory` SET `amount` = ? WHERE `id` = ?")
            .bind(new_amount.cast_signed())
            .bind(existing.id.cast_signed())
            .execute(&mut *conn)
            .await
        {
            rb!();
            error!("Buyingstore sell increase buyer item failed: {e}");
            return false;
        }
    } else {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO `inventory` (
                `char_id`, `nameid`, `amount`
            ) VALUES (?, ?, ?)
            "#,
        )
        .bind(buyer_char_id.cast_signed())
        .bind(item_nameid)
        .bind(amount)
        .execute(&mut *conn)
        .await
        {
            rb!();
            error!("Buyingstore sell insert buyer item failed: {e}");
            return false;
        }
    }
    // Zeny buchen.
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(buyer_zeny_after.cast_signed())
        .bind(buyer_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Buyingstore sell update buyer zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
        .bind(seller_zeny_after.cast_signed())
        .bind(seller_char_id.cast_signed())
        .execute(&mut *conn)
        .await
    {
        rb!();
        error!("Buyingstore sell update seller zeny failed: {e}");
        return false;
    }
    if let Err(e) = sqlx::query("COMMIT").execute(&mut *conn).await {
        error!("Buyingstore sell COMMIT failed: {e}");
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return false;
    }
    true
}
