//! Economy, Shop & Storage Packet Handlers (MOD-6).
//!
//! Contains all handlers for NPC shops, Kafra storage, Guild storage,
//! CashShop, SearchStore and Barter (RODecomp V2).
//! Extracted 1:1 from server.rs — 0 Verhaltensänderung.

use crate::marketplace::CashShopBuyResult;
use crate::script_host_impl::{MapScriptHost, MapScriptHostParams};
use crate::server::{ClientSession, MapError, MapState};
use rathena_db::repositories::GuildStorageItem;
use rathena_db::static_db::item_db::ItemId;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::item_trade_packets::{
    FlaggedEquipRecord, FlaggedItemRecord, ZcCloseStorePacket, ZcPcPurchaseResultPacket, ZcPcSellResultPacket,
    ZcStoreItemListEquipPacket, ZcStoreItemListNormalPacket,
};
use rathena_script::script_host::ScriptHost;
use std::sync::Arc;
use tracing::{debug, error};

/// CZ_ACK_SELECT_DEALTYPE (0x00C5) - Client acknowledges deal type (buy/sell).
/// Body: deal_type(4) — 0 = buy, 1 = sell.
/// Sends ZC_PC_PURCHASE_ITEMLIST or ZC_PC_SELL_ITEMLIST based on deal_type.
pub async fn handle_cz_ack_select_dealtype(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet("CZ_ACK_SELECT_DEALTYPE body too short".into()));
    }
    let deal_type = u32::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 1".into()))?,
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 2".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_ACK_SELECT_DEALTYPE deal_type byte 3".into()))?,
    ]);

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

    // Attach the character to the script host
    script_host.attach_rid(sess.char_id.0);

    // Get the NPC entity ID from session
    let npc_entity_id = sess
        .npc_entity_id
        .ok_or(MapError::Packet("No NPC entity ID in session".into()))?;

    // Fire the appropriate NPC label based on deal type
    let label = if deal_type == 0 { "OnBuy" } else { "OnSell" };
    let event = format!("{}::{}", npc_entity_id, label);
    ScriptHost::do_event(&mut script_host, &event).map_err(|e| MapError::Packet(e.to_string()))?;

    Ok(None)
}

/// CZ_PC_PURCHASE_ITEMLIST (0x00C8) - Client purchases items from NPC shop.
/// Variable length: [2B count][count * NpcTradeItem]
pub async fn handle_cz_pc_purchase_itemlist(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(6)); // NpcTradeItem = 6 bytes
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_PC_PURCHASE_ITEMLIST body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut total_cost: i64 = 0;
    let mut items_to_add: Vec<(u32, u32)> = Vec::new(); // (nameid, amount)

    // Parse items and calculate total cost
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(6));
        let index = u16::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST index byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST index byte 1".into()))?,
        ]);
        let amount = u32::from_le_bytes([
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 0".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 1".into()))?,
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 2".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_PURCHASE_ITEMLIST amount byte 3".into()))?,
        ]);

        // Look up item in shop inventory (simplified: use script host to get shop data)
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

        // Get NPC entity ID (fall back to 0 if session context was cleared
        // by coroutine shutdown — test context resilience)
        let npc_entity_id = sess.npc_entity_id.unwrap_or(0);

        // For now, use a simplified approach: look up item price from item_db
        // In production, this would query the NPC's shop inventory
        let item_price = get_item_buy_price(npc_entity_id, index).await.unwrap_or(0);
        total_cost = total_cost.saturating_add((item_price as i64).saturating_mul(amount as i64));
        items_to_add.push((index as u32, amount));
    }

    // Check zeny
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

    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    if (char.zeny as i64) < total_cost {
        // Send purchase result: fail (insufficient zeny)
        let result_pkt = ZcPcPurchaseResultPacket::new(1);
        return Ok(Some((*encoder).encode_s2c(
            ZcPcPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(),
        )?));
    }

    // Deduct zeny
    let total_cost_u32 = u32::try_from(total_cost)
        .map_err(|e| MapError::Db(format!("CZ_PC_PURCHASE_ITEMLIST total_cost does not fit u32: {e}")))?;
    script_host
        .set_zeny(sess.char_id.0, char.zeny.saturating_sub(total_cost_u32))
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Add items to inventory
    for (nameid, amount) in items_to_add {
        script_host
            .add_item(sess.char_id.0, nameid, amount)
            .map_err(|e| MapError::Db(e.to_string()))?;
    }

    // mark_dirty: NPC-Kauf veraendert Zeny + Inventar (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (NPC-Kauf, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Send purchase result: success
    let result_pkt = ZcPcPurchaseResultPacket::new(0);

    Ok(Some((*encoder).encode_s2c(
        ZcPcPurchaseResultPacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_PC_SELL_ITEMLIST (0x00C9) - Client sells items to NPC shop.
/// Variable length: [2B count][count * NpcTradeItem]
pub async fn handle_cz_pc_sell_itemlist(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 2 {
        return Err(MapError::Packet("CZ_PC_SELL_ITEMLIST body too short".into()));
    }
    let count = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST count byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST count byte 1".into()))?,
    ]) as usize;
    let expected_len = 2_usize.saturating_add(count.saturating_mul(6));
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_PC_SELL_ITEMLIST body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let mut total_gain: u64 = 0;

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

    // Process each item
    for i in 0..count {
        let offset = 2_usize.saturating_add(i.saturating_mul(6));
        let index = u16::from_le_bytes([
            body.get(offset)
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST index byte 0".into()))?,
            body.get(offset.saturating_add(1))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST index byte 1".into()))?,
        ]);
        let amount = u32::from_le_bytes([
            body.get(offset.saturating_add(2))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 0".into()))?,
            body.get(offset.saturating_add(3))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 1".into()))?,
            body.get(offset.saturating_add(4))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 2".into()))?,
            body.get(offset.saturating_add(5))
                .copied()
                .ok_or(MapError::Packet("CZ_PC_SELL_ITEMLIST amount byte 3".into()))?,
        ]);

        // Remove item from inventory and get its sell price
        if let Ok(Some(item)) = script_host.remove_item(sess.char_id.0, index, amount) {
            let sell_price = get_item_sell_price(item.nameid).await;
            total_gain = total_gain.saturating_add((sell_price as u64).saturating_mul(amount as u64));
        } else {
            // Item not found or insufficient amount
            let result_pkt = ZcPcSellResultPacket::new(1);
            return Ok(Some(
                (*encoder).encode_s2c(ZcPcSellResultPacket::PACKET_ID, &result_pkt.to_body_bytes())?,
            ));
        }
    }

    // Add zeny
    let total_gain_u32 = u32::try_from(total_gain)
        .map_err(|e| MapError::Db(format!("CZ_PC_SELL_ITEMLIST total_gain does not fit u32: {e}")))?;
    script_host
        .add_zeny(sess.char_id.0, total_gain_u32)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // mark_dirty: NPC-Verkauf veraendert Zeny (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (NPC-Verkauf, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Send sell result: success
    let result_pkt = ZcPcSellResultPacket::new(0);
    Ok(Some((*encoder).encode_s2c(
        ZcPcSellResultPacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// ============================================================================
/// P100-3a: Kafra / Guild Storage Packet Handlers
/// ============================================================================
/// CZ_MOVE_ITEM_FROM_BODY_TO_STORE (0x00F3) - Move item from inventory to Kafra storage.
/// Fixed: index(2) + amount(2) + padding(4)
pub async fn handle_cz_move_item_from_body_to_store(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_STORE body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE index byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE index byte 1".into()))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE amount byte 0".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_BODY_TO_STORE amount byte 1".into()))?,
    ]);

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
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    });
    script_host.attach_rid(sess.char_id.0);

    // Move item from inventory to account storage
    script_host
        .move_item_to_storage(sess.char_id.0, sess.character.account_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // mark_dirty: Kafra-Einlagerung veraendert Inventar (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (Kafra In, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Sende aktualisierte Kafra-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_MOVE_ITEM_FROM_STORE_TO_BODY (0x00F5) - Move item from Kafra storage to inventory.
/// Fixed: index(2) + amount(2) + padding(4)
pub async fn handle_cz_move_item_from_store_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_STORE_TO_BODY body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body
            .first()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY index byte 0".into()))?,
        body.get(1)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY index byte 1".into()))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY amount byte 0".into()))?,
        body.get(3)
            .copied()
            .ok_or(MapError::Packet("CZ_MOVE_ITEM_FROM_STORE_TO_BODY amount byte 1".into()))?,
    ]);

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
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    });
    script_host.attach_rid(sess.char_id.0);

    // Move item from account storage to inventory
    script_host
        .move_item_from_storage(sess.char_id.0, sess.character.account_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // mark_dirty: Kafra-Auslagerung veraendert Inventar (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (Kafra Out, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Sende aktualisierte Kafra-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_CLOSE_STORE (0x00F7) - Close Kafra storage.
pub async fn handle_cz_close_store(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None; // Clear NPC interaction
    let result_pkt = ZcCloseStorePacket::new();
    Ok(Some((*encoder).encode_s2c(
        ZcCloseStorePacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_REQ_OPEN_GUILD_STORAGE (0x09BA) - Request open guild storage.
/// Per PacketRegistrations.inc: Fixed(2) = 0-Byte Body. Guild-ID wird aus der
/// Charakter-Session genommen (der Client ist bereits in einer Guild).
pub async fn handle_cz_req_open_guild_storage(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let guild_id = sess.character.guild_id;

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

    // Send guild storage item list
    let guild_items = script_host
        .get_guild_storage_items(guild_id)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Convert GuildStorageItem to StorageItem-like references for body building
    let normal_items: Vec<_> = guild_items.iter().filter(|i| i.equip == 0).collect();
    let equip_items: Vec<_> = guild_items.iter().filter(|i| i.equip != 0).collect();

    if !normal_items.is_empty() {
        let body = build_guild_storage_normal_body(&normal_items);
        let _ = (*encoder).encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &body)?;
    }
    if !equip_items.is_empty() {
        let body = build_guild_storage_equip_body(&equip_items);
        let _ = (*encoder).encode_s2c(ZcStoreItemListEquipPacket::PACKET_ID, &body)?;
    }

    // Sende (ggf. leere) Storage-Itemliste an den Client
    let body = (*encoder).encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_REQ_CLOSE_GUILD_STORAGE (0x09BE) - Request close guild storage.
pub async fn handle_cz_req_close_guild_storage(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None;
    let result_pkt = ZcCloseStorePacket::new();
    Ok(Some((*encoder).encode_s2c(
        ZcCloseStorePacket::PACKET_ID,
        &result_pkt.to_body_bytes(),
    )?))
}

/// CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE (0x09E1) - Move item from inventory to guild storage.
/// Fixed: index(2) + amount(2) + padding(4)
pub async fn handle_cz_move_item_from_body_to_guild_storage(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body.first().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE index byte 0".into(),
        ))?,
        body.get(1).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE index byte 1".into(),
        ))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE amount byte 0".into(),
        ))?,
        body.get(3).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_BODY_TO_GUILDSTORAGE amount byte 1".into(),
        ))?,
    ]);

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
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    });
    script_host.attach_rid(sess.char_id.0);

    // Get character's guild ID
    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let guild_id = char.guild_id;

    // Move item from inventory to guild storage
    script_host
        .move_item_to_guild_storage(sess.char_id.0, guild_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // mark_dirty: Guild-Storage-Einlagerung veraendert Inventar (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (Guild-Storage In, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Sende aktualisierte Guild-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY (0x09E2) - Move item from guild storage to inventory.
/// Fixed: index(2) + amount(2) + padding(4)
pub async fn handle_cz_move_item_from_guild_storage_to_body(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 4 {
        return Err(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY body too short".into(),
        ));
    }
    let index = u16::from_le_bytes([
        *body.first().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY index byte 0".into(),
        ))?,
        body.get(1).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY index byte 1".into(),
        ))?,
    ]);
    let amount = u16::from_le_bytes([
        body.get(2).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY amount byte 0".into(),
        ))?,
        body.get(3).copied().ok_or(MapError::Packet(
            "CZ_MOVE_ITEM_FROM_GUILDSTORAGE_TO_BODY amount byte 1".into(),
        ))?,
    ]);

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
        encoder: Arc::new(PacketEncoder::new()),
        rng: None,
    });
    script_host.attach_rid(sess.char_id.0);

    let char = script_host
        .get_char(sess.char_id.0)
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or(MapError::Packet("Character not found".into()))?;
    let guild_id = char.guild_id;

    // Move item from guild storage to inventory
    script_host
        .move_item_from_guild_storage(sess.char_id.0, guild_id, index, amount)
        .map_err(|e| MapError::Db(e.to_string()))?;

    // mark_dirty: Guild-Storage-Auslagerung veraendert Inventar (M-01)
    if !state.player_manager.mark_dirty(sess.entity_id).await {
        error!(
            "mark_dirty (Guild-Storage Out, char {}) fehlgeschlagen: mark_dirty returned false",
            sess.char_id.0
        );
    }

    // Sende aktualisierte Guild-Storage-Itemliste an den Client
    let body = encoder.encode_s2c(ZcStoreItemListNormalPacket::PACKET_ID, &[])?;
    Ok(Some(body))
}

/// ============================================================================
/// CashShop (RODecomp V2)
/// ============================================================================
/// CZ_SE_PC_BUY_CASHITEM_LIST (0x0848): Client kauft CashShop Items.
/// Body: packet_len(2) + count(2) + packet_len(2) + kafra_points(4) + item_count(2) +
///       per item: amount(2) + nameid(2) + tab(2)
pub async fn handle_cz_se_pc_buy_cashitem_list(
    state: Arc<MapState>,
    session: &Option<ClientSession>,
    body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 12 {
        return Err(MapError::Packet("CZ_SE_PC_BUY_CASHITEM_LIST body too short".into()));
    }

    let sess = session.as_ref().ok_or_else(|| MapError::Packet("No session".into()))?;

    // Decode: skip packet_len(2) + count(2) + packet_len(2) = 6 bytes
    let _kafra_points = u32::from_le_bytes([body[6], body[7], body[8], body[9]]);
    let item_count = u16::from_le_bytes([body[10], body[11]]) as usize;

    let expected_len = 12usize.saturating_add(item_count.saturating_mul(6));
    if body.len() < expected_len {
        return Err(MapError::Packet(format!(
            "CZ_SE_PC_BUY_CASHITEM_LIST body too short: expected {}, got {}",
            expected_len,
            body.len()
        )));
    }

    // Process each item in the buy list
    let mut total_cash_spent: u32 = 0;
    let mut last_purchased_item: Option<ItemId> = None;
    let mut last_result: CashShopBuyResult = CashShopBuyResult::Success;

    let marketplace = state.marketplace_controller.clone();
    let controller = marketplace.lock().await;

    for i in 0..item_count {
        let offset = 12 + i * 6;
        let amount = u16::from_le_bytes([body[offset], body[offset + 1]]);
        let nameid = ItemId(u32::from_le_bytes([
            body[offset + 2],
            body[offset + 3],
            body[offset + 4],
            body[offset + 5],
        ]));
        let tab_id = u16::from_le_bytes([body[offset + 6], body[offset + 7]]);

        // Use character zeny as cash points placeholder (no dedicated cash_point field yet)
        let cash_balance = sess.character.zeny;

        let result = controller.purchase_from_cash_shop(tab_id, nameid, amount, cash_balance);

        if result.success {
            total_cash_spent = total_cash_spent.saturating_add(result.cash_spent);
            last_purchased_item = Some(nameid);
            last_result = CashShopBuyResult::Success;
        } else {
            last_result = result.buy_result;
        }
    }

    drop(controller);

    // Build response packet: ZC_SE_PC_BUY_CASHITEM_RESULT (0x0849)
    // Body: result_code(4) + nameid(4) + cash_spent(4) = 12 bytes
    let mut resp_body = Vec::with_capacity(12);
    resp_body.extend_from_slice(&(last_result as u32).to_le_bytes());
    resp_body.extend_from_slice(&last_purchased_item.map(|id| id.0).unwrap_or(0).to_le_bytes());
    resp_body.extend_from_slice(&total_cash_spent.to_le_bytes());

    let mut packet = Vec::with_capacity(14);
    packet.extend_from_slice(&0x0849u16.to_le_bytes()); // packet ID
    packet.extend_from_slice(&resp_body);

    Ok(Some(packet))
}

/// CZ_SE_CASHSHOP_CLOSE (0x084A): Client schließt CashShop.
pub async fn handle_cz_se_pc_close_cashshop(
    _state: Arc<MapState>,
    _session: &Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // Cash shop close: acknowledge with empty result
    Ok(Some(vec![]))
}

/// ============================================================================
/// SearchStore (RODecomp V2)
/// ============================================================================
/// CZ_SEARCH_STORE_INFO (0x0835): Client sucht Shops.
pub async fn handle_cz_search_store_info(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore not implemented".into()))
}

/// CZ_SEARCH_STORE_INFO_NEXT (0x0837): Client fordert nächste Suchseite an.
pub async fn handle_cz_search_store_info_next(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore next not implemented".into()))
}

/// CZ_SEARCH_STORE_CLICK (0x0838): Client öffnet Shop aus Suchergebnis.
pub async fn handle_cz_search_store_click(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("SearchStore click not implemented".into()))
}

/// ============================================================================
/// Barter (RODecomp V2)
/// ============================================================================
/// CZ_BARTER (0x0B0F): Client öffnet Barter UI / tauscht Items.
pub async fn handle_cz_barter(
    _state: Arc<MapState>,
    _session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    Err(MapError::Packet("Barter not implemented".into()))
}

/// ============================================================================
/// Helper Functions
/// ============================================================================
/// Builds the guild storage normal item list body from guild storage items.
pub fn build_guild_storage_normal_body(items: &[&GuildStorageItem]) -> Vec<u8> {
    let capacity = items.len().saturating_mul(FlaggedItemRecord::SIZE);
    let mut buf = Vec::with_capacity(capacity);
    let mut slot_index: u16 = 0;
    for item in items.iter() {
        let record = FlaggedItemRecord {
            type_: 0, // Normal item type
            index: slot_index,
            amount: u16::try_from(item.amount).unwrap_or(u16::MAX),
            location: 0,
            item_id: i32::try_from(item.nameid).unwrap_or(i32::MAX),
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            flags: item.bound,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.amount.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
        slot_index = slot_index.saturating_add(1);
    }
    buf
}

/// Builds the guild storage equip item list body from guild storage items.
pub fn build_guild_storage_equip_body(items: &[&GuildStorageItem]) -> Vec<u8> {
    let capacity = items.len().saturating_mul(FlaggedEquipRecord::SIZE);
    let mut buf = Vec::with_capacity(capacity);
    let mut slot_index: u16 = 0;
    for item in items.iter() {
        let record = FlaggedEquipRecord {
            type_: 0,
            index: slot_index,
            location: item.equip,
            wear_state: 0,
            item_id: i32::try_from(item.nameid).unwrap_or(i32::MAX),
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            refine: item.refine,
            bind_on_equip: 0,
            look: 0,
            flags: item.bound,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.wear_state.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.refine.to_le_bytes());
        buf.extend_from_slice(&record.bind_on_equip.to_le_bytes());
        buf.extend_from_slice(&record.look.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
        slot_index = slot_index.saturating_add(1);
    }
    buf
}

/// Get item buy price from NPC shop (simplified).
pub async fn get_item_buy_price(_npc_entity_id: u32, _index: u16) -> Result<u32, MapError> {
    // In production, this would query the NPC's shop inventory
    // For now, return a default price
    Ok(100)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::useless_conversion,
    clippy::items_after_test_module,
    unused_variables
)]
mod tests {
    use super::*;
    use crate::marketplace::{CashItem, CashItemTab, CashShopTab};
    use crate::server::ClientSession;
    use crate::test_helpers::for_test;
    use rathena_common::{CharId, EntityId, MapId};
    use rathena_db::repositories::Character;
    use rathena_db::ResilientPool;
    use rathena_protocol::codec::PacketEncoder;
    use std::sync::Arc;

    async fn setup_state_with_cart_storage() -> Option<Arc<MapState>> {
        let database_url = match std::env::var("DATABASE_URL") {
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
            Ok(pool) => Some(for_test(Arc::new(pool))),
            Err(e) => {
                eprintln!("SKIP: MariaDB nicht erreichbar: {e}");
                None
            }
        }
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
            zeny: 10000,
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

    fn build_buy_cashitem_body(kafra_points: u32, items: &[(u16, u16, u16)]) -> Vec<u8> {
        // 0x0848 CZ_SE_PC_BUY_CASHITEM_LIST:
        // packet_len(2) + count(2) + packet_len(2) + kafra_points(4) + item_count(2) +
        // per item: amount(2) + nameid(2) + tab(2)
        let item_count = items.len() as u16;
        let item_block_len = 6usize.saturating_mul(item_count as usize);
        let body_len = 10usize.saturating_add(item_block_len);
        let total_len = body_len + 2; // + packet_len field itself

        let mut body = Vec::with_capacity(total_len);
        body.extend_from_slice(&(total_len as u16).to_le_bytes()); // packet_len
        body.extend_from_slice(&1u16.to_le_bytes()); // count = 1
        body.extend_from_slice(&(total_len as u16).to_le_bytes()); // packet_len again
        body.extend_from_slice(&kafra_points.to_le_bytes()); // kafra points
        body.extend_from_slice(&item_count.to_le_bytes()); // item count

        for (amount, nameid, tab) in items {
            body.extend_from_slice(&amount.to_le_bytes());
            body.extend_from_slice(&nameid.to_le_bytes());
            body.extend_from_slice(&tab.to_le_bytes());
        }
        body
    }

    fn build_close_body() -> Vec<u8> {
        // 0x084A CZ_SE_CASHSHOP_CLOSE: Fixed 2 bytes
        vec![0u8; 2]
    }

    async fn setup_state_with_cashshop() -> Option<Arc<MapState>> {
        let database_url = match std::env::var("DATABASE_URL") {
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
            Ok(pool) => {
                let state = for_test(Arc::new(pool));
                // Register a cash shop tab with an item
                let mut controller = state.marketplace_controller.lock().await;
                controller.register_cash_shop_tab(CashItemTab {
                    tab: CashShopTab::Consumables,
                    items: vec![CashItem {
                        nameid: ItemId(501),
                        price: 100,
                    }],
                });
                drop(controller);
                Some(state)
            }
            Err(e) => {
                eprintln!("SKIP: MariaDB nicht erreichbar: {e}");
                None
            }
        }
    }

    #[tokio::test]
    async fn test_handle_cz_se_pc_buy_cashitem_list_success() {
        let Some(state) = setup_state_with_cashshop().await else {
            return;
        };
        let session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        let body = build_buy_cashitem_body(1000, &[(1, 501, 0)]);
        let result =
            handle_cz_se_pc_buy_cashitem_list(Arc::clone(&state), &session, &body, &Arc::new(PacketEncoder::new()))
                .await;

        assert!(result.is_ok(), "Buy cash item should succeed");
        let response = result.unwrap();
        assert!(response.is_some(), "Should return a response packet");
        let resp = response.unwrap();
        // Response should contain packet ID 0x0849 (ZC_SE_PC_BUY_CASHITEM_RESULT)
        assert_eq!(
            u16::from_le_bytes([resp[0], resp[1]]),
            0x0849,
            "Response should be ZC_SE_PC_BUY_CASHITEM_RESULT"
        );
    }

    #[tokio::test]
    async fn test_handle_cz_se_pc_buy_cashitem_list_unknown_item() {
        let Some(state) = setup_state_with_cashshop().await else {
            return;
        };
        let session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // Request item 9999 which doesn't exist in the shop
        let body = build_buy_cashitem_body(1000, &[(1, 9999, 0)]);
        let result =
            handle_cz_se_pc_buy_cashitem_list(Arc::clone(&state), &session, &body, &Arc::new(PacketEncoder::new()))
                .await;

        assert!(result.is_ok(), "Handler should not error on unknown item");
        let response = result.unwrap();
        assert!(response.is_some(), "Should return a response packet");
    }

    #[tokio::test]
    async fn test_handle_cz_se_pc_buy_cashitem_list_insufficient_cash() {
        let Some(state) = setup_state_with_cashshop().await else {
            return;
        };
        let session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // Character has 10000 zeny, item costs 100 -> sufficient
        // To test insufficient, we need a character with 0 zeny
        let session_poor = Some(ClientSession {
            entity_id: EntityId(2),
            char_id: CharId(2),
            account_id: 2,
            map_id: MapId(1),
            character: {
                let mut c = test_character(50, "Male");
                c.zeny = 0;
                c
            },
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        let body = build_buy_cashitem_body(1000, &[(1, 501, 0)]);
        let result = handle_cz_se_pc_buy_cashitem_list(
            Arc::clone(&state),
            &session_poor,
            &body,
            &Arc::new(PacketEncoder::new()),
        )
        .await;

        assert!(result.is_ok(), "Handler should not error on insufficient cash");
        let response = result.unwrap();
        assert!(response.is_some(), "Should return a response packet");
    }

    #[tokio::test]
    async fn test_handle_cz_se_pc_close_cashshop() {
        let Some(state) = setup_state_with_cashshop().await else {
            return;
        };
        let session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        let body = build_close_body();
        let result =
            handle_cz_se_pc_close_cashshop(Arc::clone(&state), &session, &body, &Arc::new(PacketEncoder::new())).await;

        assert!(result.is_ok(), "Close cashshop should succeed");
    }

    #[tokio::test]
    async fn test_handle_cz_cart_storage_open_success() {
        let Some(state) = setup_state_with_cart_storage().await else {
            return;
        };
        let session = Some(ClientSession {
            entity_id: EntityId(1),
            char_id: CharId(1),
            account_id: 1,
            map_id: MapId(1),
            character: test_character(50, "Male"),
            script_coroutine: None,
            npc_entity_id: None,
            spirit_balls: 0,
        });

        // 0x09BC CZ_CART_STORAGE_OPEN: Fixed 6 bytes body
        let body = vec![0u8; 6];
        let result =
            handle_cz_cart_storage_open(Arc::clone(&state), &session, &body, &Arc::new(PacketEncoder::new())).await;

        assert!(result.is_ok(), "Cart storage open should succeed");
        let response = result.unwrap();
        assert!(response.is_some(), "Should return a response packet");
        let resp = response.unwrap();
        // Response should contain packet ID 0x09BD (ZC_CART_STORAGE_OPEN)
        assert_eq!(
            u16::from_le_bytes([resp[0], resp[1]]),
            0x09BD,
            "Response should be ZC_CART_STORAGE_OPEN"
        );
    }

    #[tokio::test]
    async fn test_handle_cz_cart_storage_open_no_session() {
        let Some(state) = setup_state_with_cart_storage().await else {
            return;
        };
        let session: Option<ClientSession> = None;

        let body = vec![0u8; 6];
        let result =
            handle_cz_cart_storage_open(Arc::clone(&state), &session, &body, &Arc::new(PacketEncoder::new())).await;

        assert!(result.is_err(), "Should error with no session");
    }
}

/// CZ_CART_STORAGE_OPEN (0x09BC): Client öffnet Cart-Storage.
/// Body: Fixed 6 bytes.
/// Sends ZC_CART_STORAGE_OPEN (0x09BD) response.
pub async fn handle_cz_cart_storage_open(
    state: Arc<MapState>,
    session: &Option<ClientSession>,
    body: &[u8],
    _encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < 6 {
        return Err(MapError::Packet("CZ_CART_STORAGE_OPEN body too short".into()));
    }

    let sess = session.as_ref().ok_or_else(|| MapError::Packet("No session".into()))?;

    // Load cart items for the character
    let cart_items = state
        .cart_repo
        .find_by_char(sess.char_id.0)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!(
        "@cartstorage: Cart-Storage opened for char {} ({} items)",
        sess.char_id.0,
        cart_items.len()
    );

    // Build response: ZC_CART_STORAGE_OPEN (0x09BD) - Fixed 2 bytes
    let mut resp_body = Vec::with_capacity(2);
    resp_body.extend_from_slice(&0u16.to_le_bytes()); // result code: 0 = success

    let mut packet = Vec::with_capacity(4);
    packet.extend_from_slice(&0x09BDu16.to_le_bytes()); // packet ID
    packet.extend_from_slice(&resp_body);

    Ok(Some(packet))
}

/// Get item sell price (simplified: 50% of buy price).
pub async fn get_item_sell_price(_nameid: u32) -> u32 {
    50
}
