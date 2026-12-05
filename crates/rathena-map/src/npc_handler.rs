//! NPC-Dialog-Handler für den Map-Server.
//! Enthält Funktionen für NPC-Interaktionen (Dialogs, Menüs, etc.).

use crate::server::{MapError, MapState};
use rathena_protocol::codec::PacketEncoder;
use std::sync::Arc;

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

/// Baut den Body für ZC_SAY_DIALOG (NPC-Dialog).
pub fn encode_say_dialog(__encoder: &PacketEncoder, _npc_id: i32, _text: &str) -> Result<Vec<u8>, MapError> {
    todo!()
}

/// Baut den Body für ZC_MENU_LIST (NPC-Menü).
pub fn encode_menu_list(__encoder: &PacketEncoder, _npc_id: i32, _opts: &[&str]) -> Result<Vec<u8>, MapError> {
    todo!()
}

/// Baut den Body für ZC_WAIT_DIALOG (NPC-Warte-Dialog).
pub fn encode_wait_dialog(_tick: u8) -> Vec<u8> {
    todo!()
}
