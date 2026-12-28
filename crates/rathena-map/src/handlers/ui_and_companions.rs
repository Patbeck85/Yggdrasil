//! UI- und Begleiter-Packet-Handler für den Map-Server.
//!
//! Enthält die Handler für:
//! - Stylist UI (CZ_REQ_STYLE_CHANGE_V3 0x0BF7, CZ_CLOSE_UI_STYLINGSHOP 0x0A48)
//! - Refine / Enchant UI (CZ_REQ_REFINE 0x0AA1, CZ_REQ_REFINE_TRY 0x0AA3, CZ_REQ_RANDOM_ENCHANT 0x0B9B)
//! - Pet / Mercenary / Homunculus (0x01A1, 0x022D, 0x02A0, 0x0388, 0x07FA, 0x07FB, 0x09A1, 0x09A2)
//!
//! Extrahiert aus `server.rs` im Rahmen von MOD-9 (0 Verhaltensänderung).

use crate::handlers::{ClientSession, MapState};
use crate::script_host_impl::{MapScriptHost, MapScriptHostParams};
use crate::server::MapError;
use rathena_db::Character;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::stylist_packets::{ZcAckBuyStylingShopPacket, ZcNotifySpriteChangePacket};
use std::sync::Arc;

/// CZ_REQ_STYLE_CHANGE_V3 (0x0BF7) - Client requests style change (LOOK_BODY2 support).
/// Variable: [2B count][count * StyleChangeItem]
/// StyleChangeItem: kind(4) + value(4)
/// Kinds: 1=head_style, 2=head_color, 3=body_style, 4=body_color, 5=body2_style, 6=body2_color
pub(crate) async fn handle_cz_req_style_change_v3(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(8)); // StyleChangeItem = 8 bytes
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_REQ_STYLE_CHANGE_V3 body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut script_host = MapScriptHost::new(MapScriptHostParams {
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
        player_manager: Some(Arc::clone(&state.player_manager)),
        regs: Some(Arc::clone(&state.regs)),
        regs_repo: Some(Arc::clone(&state.regs_repo)),
        guild_controller: None,
        party_controller: None,
        instance_manager: Some(Arc::clone(&state.instance_manager)),
        quest_controller: Some(Arc::clone(&state.quest_controller)),
        encoder: Arc::clone(encoder),
        rng: None,
    });
    script_host.attach_rid(sess.char_id.0);

    let mut total_cost: u32 = 0;
    let mut look_changes: Vec<(i32, i32)> = Vec::new(); // (kind, value)

    // Parse style change items
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(8));
        let kind = i32::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 1".into()))?,
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 2".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 kind byte 3".into()))?,
        ]);
        let value = i32::from_le_bytes([
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 0".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 1".into()))?,
            body.get(offset.saturating_add(6))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 2".into()))?,
            body.get(offset.saturating_add(7))
                .copied()
                .ok_or(MapError::Packet("CZ_REQ_STYLE_CHANGE_V3 value byte 3".into()))?,
        ]);

        // Validate kind (1-6 for LOOK_BODY2 support)
        if !(1..=6).contains(&kind) {
            return Err(MapError::Packet(format!("Invalid style change kind: {}", kind)));
        }

        // Calculate cost based on kind and value
        let cost = calculate_style_change_cost(kind, value).await;
        total_cost = total_cost.saturating_add(cost);
        look_changes.push((kind, value));
    }

    // Check zeny
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    if char.zeny < total_cost {
        let ack_pkt = ZcAckBuyStylingShopPacket::new(1); // 1 = fail (insufficient zeny)
        return Ok(Some(
            (*encoder).encode_s2c(ZcAckBuyStylingShopPacket::PACKET_ID, &ack_pkt.to_body_bytes())?,
        ));
    }

    // Deduct zeny
    script_host
        .set_zeny(sess.char_id.0, char.zeny.saturating_sub(total_cost))
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Apply look changes
    for (kind, value) in look_changes {
        let look_type = match kind {
            1 => 0,        // LOOK_HAIR
            2 => 1,        // LOOK_HAIR_COLOR
            3 => 2,        // LOOK_BODY
            4 => 3,        // LOOK_BODY_COLOR
            5 => continue, // LOOK_BODY2 — reiner Client-Look, keine DB-Spalte in rAthena Classic
            6 => 3,        // LOOK_BODY2_COLOR -> clothes_color (LOOK_CLOTHES_COLOR)
            _ => continue,
        };
        script_host
            .change_look(sess.char_id.0, look_type, value)
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // Send success ack
    let ack_pkt = ZcAckBuyStylingShopPacket::new(0);

    // Also send sprite change notification to all clients in view
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let sprite_pkt = ZcNotifySpriteChangePacket::new(char.char_id, get_look_sprite(char));
    // Broadcast to nearby clients (simplified: just return both packets)
    // In production, this would be sent via broadcast to all clients in range

    let ack_bytes = (*encoder).encode_s2c(ZcAckBuyStylingShopPacket::PACKET_ID, &ack_pkt.to_body_bytes())?;
    let sprite_bytes = (*encoder).encode_s2c(ZcNotifySpriteChangePacket::PACKET_ID, &sprite_pkt.to_body_bytes())?;
    let mut combined = ack_bytes;
    combined.extend_from_slice(&sprite_bytes);
    Ok(Some(combined))
}

/// CZ_CLOSE_UI_STYLINGSHOP (0x0A48) - Client closes styling shop UI.
pub(crate) async fn handle_cz_close_ui_styling_shop(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None;
    Ok(None)
}

/// Calculate style change cost based on kind and value.
pub(crate) async fn calculate_style_change_cost(_kind: i32, _value: i32) -> u32 {
    // In production, this would query the stylist database
    1000
}

/// Get character's current look sprite.
pub(crate) fn get_look_sprite(_char: Character) -> u16 {
    100 // Default sprite
}

/// === Refine / Enchant UI (RODecomp V2) ===
/// CZ_REQ_REFINE (0x0AA1): Client wählt Item zum Schmieden aus.
pub async fn handle_cz_req_refine(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Refine UI not implemented".into()))
}

/// CZ_REQ_REFINE_TRY (0x0AA3): Client startet Schmiede-Versuch.
pub async fn handle_cz_req_refine_try(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Refine try not implemented".into()))
}

/// CZ_REQ_RANDOM_ENCHANT (0x0B9B): Client fordert Random Enchant an.
pub async fn handle_cz_req_random_enchant(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Random enchant not implemented".into()))
}

/// === Pet / Mercenary / Homunculus (RODecomp V2) ===
/// CZ_PET_MENU (0x01A1): Client öffnet Pet Menu.
pub async fn handle_cz_pet_menu(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet menu not implemented".into()))
}

/// CZ_PET_FOOD (0x022D): Client füttert Pet.
pub async fn handle_cz_pet_food(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet food not implemented".into()))
}

/// CZ_PET_RETURN_EGG (0x02A0): Client gibt Pet in Ei zurück.
pub async fn handle_cz_pet_return_egg(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet return egg not implemented".into()))
}

/// CZ_PET_EGG_SELECT (0x0388): Client wählt Pet-Ei zum Schlüpfen.
pub async fn handle_cz_pet_egg_select(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Pet egg select not implemented".into()))
}

/// CZ_MERCENARY_CREATE (0x07FA): Client erstellt Mercenary.
pub async fn handle_cz_mercenary_create(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Mercenary create not implemented".into()))
}

/// CZ_MERCENARY_DELETE (0x07FB): Client löscht Mercenary.
pub async fn handle_cz_mercenary_delete(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Mercenary delete not implemented".into()))
}

/// CZ_HOMUNCULUS_MENU (0x09A1): Client öffnet Homunculus Menu.
pub async fn handle_cz_homunculus_menu(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Homunculus menu not implemented".into()))
}

/// CZ_HOMUNCULUS_FOOD (0x09A2): Client füttert Homunculus.
pub async fn handle_cz_homunculus_food(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Homunculus food not implemented".into()))
}
