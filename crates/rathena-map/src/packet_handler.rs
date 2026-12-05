//! Packet-Handler für CZ_* (Client-to-Zserver) Pakete.
//! Dieser Modul enthält alle Paket-Handler für eingehende Client-Pakete.

use crate::server::{MapError, MapState};
use rathena_protocol::codec::PacketEncoder;
use std::sync::Arc;

/// CZ_ENTER2 (0x0436): Spieler tritt in die Map ein.
pub async fn handle_cz_enter2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_NOTIFY_ACTORINIT (0x007D): Spieler markiert sich als aktiv.
pub async fn handle_cz_notify_actor_init(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_MOVE (0x0085): Spieler bewegt sich.
pub async fn handle_cz_request_move(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_CHAT (0x007F): Spieler sendet Chat-Nachricht.
pub async fn handle_cz_request_chat(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_MOVE2 (0x0438): Spieler bewegt sich (V2).
pub async fn handle_cz_request_move2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ITEM_PICKUP2 (0x0362): Spieler hebt Item auf (V2).
pub async fn handle_cz_item_pickup2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_USE_SKILL2 (0x0439): Spieler benutzt Skill (V2).
pub async fn handle_cz_use_skill2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_USE_ITEM2 (0x043A): Spieler benutzt Item (V2).
pub async fn handle_cz_use_item2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_TIME (0x007E): Zeitanfrage.
pub async fn handle_cz_request_time(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_TIME2 (0x0360): Zeitanfrage (V2).
pub async fn handle_cz_request_time2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQUEST_ACT (0x0089): Spieler führt Aktion aus (Sit/Stand/Attack).
pub async fn handle_cz_request_act(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CHANGE_DIRECTION (0x009B): Spieler ändert Richtung.
pub async fn handle_cz_change_direction(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_EMOTION (0x00BF): Spieler benutzt Emotion.
pub async fn handle_cz_req_emotion(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SHORTCUT_KEY_CHANGE (0x02BA): Spieler ändert Shortcut-Taste.
pub async fn handle_cz_shortcut_key_change(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ADD_FRIENDS (0x0097): Spieler fügt Freund hinzu.
pub async fn handle_cz_add_friends(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_DELETE_FRIENDS (0x0098): Spieler löscht Freund.
pub async fn handle_cz_delete_friends(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_STATUS_CHANGE (0x00BB): Spieler ändert Status.
pub async fn handle_cz_status_change(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_UPGRADE_SKILLLEVEL (0x0112): Spieler wertet Skill auf.
pub async fn handle_cz_upgrade_skilllevel(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_USE_ITEM (0x00A7): Spieler benutzt Item.
pub async fn handle_cz_use_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_WEAR_EQUIP (0x00A9): Spieler zieht Ausrüstung an.
pub async fn handle_cz_req_wear_equip(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_TAKEOFF_EQUIP (0x00AB): Spieler zieht Ausrüstung aus.
pub async fn handle_cz_req_takeoff_equip(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ITEM_THROW (0x00A2): Spieler wirft Item weg.
pub async fn handle_cz_item_throw(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_RESTART (0x00B2): Spieler startet neu (Respawn).
pub async fn handle_cz_restart(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_WHISPER (0x0096): Spieler sendet Flüster-Nachricht.
pub async fn handle_cz_whisper(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MAKE_GROUP (0x00A8): Spieler erstellt Gruppe.
pub async fn handle_cz_make_group(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_INVITE (0x00A6): Spieler lädt in Gruppe ein.
pub async fn handle_cz_party_invite(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_INVITE_BY_NAME (0x00A7): Spieler lädt in Gruppe ein (nach Name).
pub async fn handle_cz_party_invite_by_name(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_REPLY_INVITE_2 (0x00A7): Spieler antwortet auf Gruppeneinladung.
pub async fn handle_cz_party_reply_invite_2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_LEAVE (0x00A8): Spieler verlässt Gruppe.
pub async fn handle_cz_party_leave(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_KICK (0x00A9): Spieler kickt Gruppenmitglied.
pub async fn handle_cz_party_kick(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PARTY_CHAT (0x00AA): Spieler sendet Gruppen-Chat.
pub async fn handle_cz_party_chat(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CREATE_GUILD (0x009C): Spieler erstellt Gilde.
pub async fn handle_cz_create_guild(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_INVITE (0x009D): Spieler lädt in Gilde ein.
pub async fn handle_cz_guild_invite(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_INVITE_BY_NAME (0x009D): Spieler lädt in Gilde ein (nach Name).
pub async fn handle_cz_guild_invite_by_name(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_REPLY_INVITE (0x009E): Spieler antwortet auf Gildeinladung.
pub async fn handle_cz_guild_reply_invite(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_LEAVE (0x009F): Spieler verlässt Gilde.
pub async fn handle_cz_guild_leave(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_KICK (0x00A0): Spieler kickt Gildemitglied.
pub async fn handle_cz_guild_kick(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_CHAT (0x00A1): Spieler sendet Gilden-Chat.
pub async fn handle_cz_guild_chat(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_EMBLEM (0x00A2): Spieler ändert Gildenwappen.
pub async fn handle_cz_guild_emblem(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_REQUEST_INFO (0x00A3): Spieler fragt Gilden-Info ab.
pub async fn handle_cz_guild_request_info(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_GUILD_CHECK_MASTER (0x00A4): Spieler prüft Gildenmeister.
pub async fn handle_cz_guild_check_master(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_EXCHANGE_ITEM (0x008B): Spieler fordert Item-Tausch an.
pub async fn handle_cz_req_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ACK_EXCHANGE_ITEM (0x008C): Spieler bestätigt Item-Tausch.
pub async fn handle_cz_ack_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ADD_EXCHANGE_ITEM (0x008D): Spieler fügt Item zum Tausch hinzu.
pub async fn handle_cz_add_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CONCLUDE_EXCHANGE_ITEM (0x008E): Spieler schließt Tausch ab.
pub async fn handle_cz_conclude_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CANCEL_EXCHANGE_ITEM (0x008F): Spieler bricht Tausch ab.
pub async fn handle_cz_cancel_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_EXEC_EXCHANGE_ITEM (0x0090): Spieler führt Tausch aus.
pub async fn handle_cz_exec_exchange_item(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_OPEN_ALL_RODEX (0x0086): Spieler öffnet alle RODEX-Nachrichten.
pub async fn handle_cz_open_all_rodex(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_READ_RODEX (0x0087): Spieler liest RODEX-Nachricht.
pub async fn handle_cz_req_read_rodex(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_SEND_RODEX2 (0x0088): Spieler sendet RODEX-Nachricht.
pub async fn handle_cz_req_send_rodex2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_ZENY_FROM_RODEX (0x008A): Spieler holt Zeny aus RODEX.
pub async fn handle_cz_req_zeny_from_rodex(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_ITEM_FROM_RODEX (0x008B): Spieler holt Item aus RODEX.
pub async fn handle_cz_req_item_from_rodex(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_DELETE_RODEX (0x008C): Spieler löscht RODEX-Nachricht.
pub async fn handle_cz_req_delete_rodex(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_OPEN_STORE2 (0x009C): Spieler öffnet Laden (V2).
pub async fn handle_cz_req_open_store2(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PC_PURCHASE_ITEMLIST_FROMMC (0x009D): Spieler kauft Itemliste vom MC.
pub async fn handle_cz_pc_purchase_itemlist_frommc(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_OPEN_BUYING_STORE (0x009E): Spieler öffnet Buying Store.
pub async fn handle_cz_req_open_buying_store(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_TRADE_BUYING_STORE (0x009F): Spieler handelt im Buying Store.
pub async fn handle_cz_req_trade_buying_store(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MEMO (0x00A0): Spieler nutzt Memo.
pub async fn handle_cz_memo(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_REFINE (0x00A1): Spieler verlangt Refine.
pub async fn handle_cz_req_refine(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_REFINE_TRY (0x00A2): Spieler versucht Refine.
pub async fn handle_cz_req_refine_try(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_RANDOM_ENCHANT (0x00A3): Spieler verlangt Random Enchant.
pub async fn handle_cz_req_random_enchant(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SE_PC_BUY_CASHITEM_LIST (0x00A4): Spieler kauft CashItem-Liste.
pub async fn handle_cz_se_pc_buy_cashitem_list(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SE_PC_CLOSE_CASHSHOP (0x00A5): Spieler schließt CashShop.
pub async fn handle_cz_se_pc_close_cashshop(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SEARCH_STORE_INFO (0x00A6): Spieler fragt Suchstore-Info ab.
pub async fn handle_cz_search_store_info(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SEARCH_STORE_INFO_NEXT (0x00A7): Spieler fragt Suchstore-Info (nächste).
pub async fn handle_cz_search_store_info_next(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_SEARCH_STORE_CLICK (0x00A8): Spieler klickt im Suchstore.
pub async fn handle_cz_search_store_click(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_BARTER (0x00A9): Spieler handelt im Buying Store.
pub async fn handle_cz_barter(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PET_MENU (0x00AA): Spieler öffnet Pet-Menü.
pub async fn handle_cz_pet_menu(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PET_FOOD (0x00AB): Spieler füttert Pet.
pub async fn handle_cz_pet_food(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PET_RETURN_EGG (0x00AC): Spieler gibt Pet-Ei zurück.
pub async fn handle_cz_pet_return_egg(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PET_EGG_SELECT (0x00AD): Spieler wählt Pet-Ei.
pub async fn handle_cz_pet_egg_select(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MERCENARY_CREATE (0x00AE): Spieler erstellt Söldner.
pub async fn handle_cz_mercenary_create(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MERCENARY_DELETE (0x00AF): Spieler löscht Söldner.
pub async fn handle_cz_mercenary_delete(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_HOMUNCULUS_MENU (0x00B0): Spieler öffnet Homunculus-Menü.
pub async fn handle_cz_homunculus_menu(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_HOMUNCULUS_FOOD (0x00B1): Spieler füttert Homunculus.
pub async fn handle_cz_homunculus_food(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_USE_SKILL (0x0113): Spieler benutzt Skill.
pub async fn handle_cz_use_skill(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_USE_SKILL_TOGROUND (0x0116): Spieler benutzt Skill auf Boden.
pub async fn handle_cz_use_skill_to_ground(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ITEM_PICKUP (0x009F): Spieler hebt Item auf.
pub async fn handle_cz_item_pickup(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CONTACTNPC (0x0090): Spieler kontaktiert NPC.
pub async fn handle_cz_contact_npc(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_NEXT_SCRIPT (0x00B9): Spieler verlangt nächstes Script.
pub async fn handle_cz_req_next_script(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CHOOSE_MENU (0x00B8): Spieler wählt Menüpunkt.
pub async fn handle_cz_choose_menu(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CLOSE_DIALOG (0x0146): Spieler schließt Dialog.
pub async fn handle_cz_close_dialog(
    _session: &mut Option<crate::server::ClientSession>,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_INPUT_EDITDLG (0x0143): Spieler gibt Edit-Dialog ein.
pub async fn handle_cz_input_editdlg(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ACK_SELECT_DEALTYPE (0x00C5): Spieler bestätigt Deal-Typ.
pub async fn handle_cz_ack_select_dealtype(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PC_PURCHASE_ITEMLIST (0x00C8): Spieler kauft Itemliste vom PC.
pub async fn handle_cz_pc_purchase_itemlist(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_PC_SELL_ITEMLIST (0x00C9): Spieler verkauft Itemliste vom PC.
pub async fn handle_cz_pc_sell_itemlist(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_STORE (0x00F3): Spieler bewegt Item vom Körper zum Store.
pub async fn handle_cz_move_item_from_body_to_store(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_STORE_TO_BODY (0x00F5): Spieler bewegt Item vom Store zum Körper.
pub async fn handle_cz_move_item_from_store_to_body(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CLOSE_STORE (0x00F7): Spieler schließt Store.
pub async fn handle_cz_close_store(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_OPEN_GUILD_STORAGE (0x09BA): Spieler öffnet Gilden-Speicher.
pub async fn handle_cz_req_open_guild_storage(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_CLOSE_GUILD_STORAGE (0x09BE): Spieler schließt Gilden-Speicher.
pub async fn handle_cz_req_close_guild_storage(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_GUILD_STORAGE (0x09E1): Spieler bewegt Item vom Körper zum Gilden-Speicher.
pub async fn handle_cz_move_item_from_body_to_guild_storage(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_GUILD_STORAGE_TO_BODY (0x09E2): Spieler bewegt Item vom Gilden-Speicher zum Körper.
pub async fn handle_cz_move_item_from_guild_storage_to_body(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_CART (0x0126): Spieler bewegt Item vom Körper zum Cart.
pub async fn handle_cz_move_item_from_body_to_cart(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_MOVE_ITEM_FROM_CART_TO_BODY (0x0127): Spieler bewegt Item vom Cart zum Körper.
pub async fn handle_cz_move_item_from_cart_to_body(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_STYLE_CHANGE_V3 (0x0BF7): Spieler verlangt Style-Änderung (V3).
pub async fn handle_cz_req_style_change_v3(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CLOSE_UI_STYLING_SHOP (0x0A48): Spieler schließt Styling-Shop-UI.
pub async fn handle_cz_close_ui_styling_shop(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_BATTLE_FIELD_LIST (0x0098): Spieler fragt Battle Field Liste ab.
pub async fn handle_cz_battle_field_list(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_JOIN_BATTLE_FIELD (0x0099): Spieler tritt Battle Field bei.
pub async fn handle_cz_join_battle_field(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CANCEL_BATTLE_FIELD (0x009A): Spieler bricht Battle Field ab.
pub async fn handle_cz_cancel_battle_field(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_BATTLE_STATE_MONITOR (0x009B): Spieler verlangt Battle State Monitor.
pub async fn handle_cz_req_battle_state_monitor(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_CHECK_ATTENDANCE (0x0097): Spieler prüft Attendance.
pub async fn handle_cz_check_attendance(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_ACTIVE_QUEST (0x009B): Spieler aktiviert Quest.
pub async fn handle_cz_active_quest(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_QUEST_STATUS_REQ (0x009C): Spieler fragt Quest-Status ab.
pub async fn handle_cz_quest_status_req(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}

/// CZ_REQ_ACH_REWARD (0x009D): Spieler verlangt Achievement-Reward.
pub async fn handle_cz_req_ach_reward(
    _state: Arc<MapState>,
    _session: &mut Option<crate::server::ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    todo!()
}
