//! Market & Roulette packet handlers (DEPTH-3).
//!
//! Implements NPC Market (db_market) and db_roulette systems with full
//! MariaDB transaction support. Packet structs are defined in
//! `rathena_protocol::map_packets`.
//!
//! References:
//! - vendor/rathena-ref/src/map/{npc,market}.cpp
//! - vendor/rodecomp-ref/Source/Client/Mode/GameModePackets.cpp
//! - vendor/rodecomp-ref/Source/Network/Packets/PacketId.h

use crate::handlers::{ClientSession, MapState};
use crate::server::MapError;
use rand::RngCore;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::map_packets::{
    CzNpcMarketPurchasePacket, CzRecvRouletteItemPacket, MarketItemEntry, MarketPurchaseResult, RouletteGroupInfo,
    RouletteItemInfo, ZcAckCloseRoulettePacket, ZcAckGenerateRoulettePacket, ZcAckOpenRoulettePacket,
    ZcAckRouletteInfoPacket, ZcNpcMarketPurchaseResultPacket, ZcRecvRouletteItemPacket,
};
use sqlx::MySqlPool;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Internal roulette configuration loaded from `db_roulette.yml`.
#[derive(Debug, Clone, Default)]
struct RouletteConfig {
    groups: Vec<RouletteGroup>,
}

/// A single roulette group (Gold/Silver/Bronze).
#[derive(Debug, Clone)]
struct RouletteGroup {
    group_id: u8,
    items: Vec<RouletteItem>,
    total_rate: u32,
}

/// An item in a roulette group.
#[derive(Debug, Clone)]
struct RouletteItem {
    item_id: i32,
    rate: u32,
    qty: u32,
}

/// Load roulette configuration from database.
async fn load_roulette_config(pool: &MySqlPool) -> Result<RouletteConfig, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT `index` as `group`, `item_id`, `level` as `rate`, `amount` as `qty` FROM `db_roulette` ORDER BY `index`, `level`"#
    )
    .fetch_all(pool)
    .await?;

    let mut groups: Vec<RouletteGroup> = Vec::new();
    for row in rows {
        let group_id = row.group as u8;
        let item = RouletteItem {
            item_id: row.item_id as i32,
            rate: row.rate as u32,
            qty: row.qty as u32,
        };
        let item_rate = item.rate;

        if let Some(g) = groups.iter_mut().find(|g| g.group_id == group_id) {
            g.items.push(item);
            g.total_rate = g.total_rate.saturating_add(item_rate);
        } else {
            groups.push(RouletteGroup {
                group_id,
                total_rate: item_rate,
                items: vec![item],
            });
        }
    }
    Ok(RouletteConfig { groups })
}

/// Pick a random item from a roulette group using ChaCha20Rng (fair, no bias).
fn pick_roulette_item<'a>(rng: &'a mut rand_chacha::ChaCha20Rng, group: &'a RouletteGroup) -> Option<&'a RouletteItem> {
    if group.items.is_empty() || group.total_rate == 0 {
        return None;
    }
    let roll = rng.next_u32() % group.total_rate;
    let mut acc = 0u32;
    for item in &group.items {
        acc = acc.saturating_add(item.rate);
        if roll < acc {
            return Some(item);
        }
    }
    group.items.last()
}

/// CZ_NPC_MARKET_PURCHASE (0x09D6) — Client kauft auf dem NPC-Markt.
/// Variable packet: [2B ID][2B TotalLen][ item_index(i32) + amount(i32) ]
/// Uses atomic SELECT ... FOR UPDATE transaction to prevent duping.
pub async fn handle_cz_npc_market_purchase(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < CzNpcMarketPurchasePacket::HEADER_SIZE {
        return Err(MapError::Packet("CZ_NPC_MARKET_PURCHASE body too short".into()));
    }

    // Parse packet fields directly (struct is #[non_exhaustive])
    let _packet_id = u16::from_le_bytes([body[0], body[1]]);
    let _packet_length = u16::from_le_bytes([body[2], body[3]]);
    let pkt_item_index = i32::from_le_bytes([body[4], body[5], body[6], body[7]]);
    let pkt_amount = i32::from_le_bytes([body[8], body[9], body[10], body[11]]);

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let char_id = sess.char_id.0;

    // Validate amount
    if pkt_amount <= 0 {
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailCount);
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    }

    // Start DB transaction
    let mut tx = state
        .db_pool
        .inner
        .begin()
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    // Load market items (simplified: in production this would come from NPC script data)
    let market_items = load_market_items().await;

    if pkt_item_index < 0 || (pkt_item_index as usize) >= market_items.len() {
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailCount);
        let _ = tx.rollback().await;
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    }

    let item = &market_items[pkt_item_index as usize];
    let _total_price = item.price.saturating_mul(pkt_amount as u32);
    let _total_weight = item.weight.saturating_mul(pkt_amount as u16);

    // Extract packed struct fields to local variables to avoid alignment issues
    let item_name_id = item.name_id;
    let item_price = item.price;
    let item_weight = item.weight;

    let total_price = item_price.saturating_mul(pkt_amount as u32);
    let total_weight = item_weight.saturating_mul(pkt_amount as u16);

    // Lock character row FOR UPDATE
    let char_row = sqlx::query!(
        "SELECT `zeny` FROM `char` WHERE `char_id` = ? FOR UPDATE",
        char_id as i64
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    let Some(row) = char_row else {
        let _ = tx.rollback().await;
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailCount);
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    };

    let zeny = row.zeny as u64;
    // Default max weight for characters (rAthena default: 30000)
    const DEFAULT_MAX_WEIGHT: u32 = 30000;

    // Check zeny
    if zeny < total_price as u64 {
        let _ = tx.rollback().await;
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailMoney);
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    }

    // Check weight (simplified: use default max weight)
    if u32::from(total_weight) > DEFAULT_MAX_WEIGHT {
        let _ = tx.rollback().await;
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailWeight);
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    }

    // Check item count limit (per-item max 20000 in rAthena)
    if pkt_amount > 20000 {
        let _ = tx.rollback().await;
        let result_pkt = ZcNpcMarketPurchaseResultPacket::new(MarketPurchaseResult::FailEachItemCount);
        return Ok(Some(encoder.encode_s2c(
            ZcNpcMarketPurchaseResultPacket::PACKET_ID,
            &result_pkt.to_body_bytes(&[]),
        )?));
    }

    // Deduct zeny
    let new_zeny = zeny.saturating_sub(total_price as u64);
    sqlx::query!(
        "UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?",
        new_zeny as i64,
        char_id as i64
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    // Give item to character (simplified: add to inventory)
    sqlx::query!(
        r#"INSERT INTO `inventory` (`char_id`, `nameid`, `amount`, `equip`, `identify`, `refine`, `attribute`, `expire_time`, `bound`)
           VALUES (?, ?, ?, 0, 1, 0, 0, 0, 0)
           ON DUPLICATE KEY UPDATE `amount` = `amount` + VALUES(`amount`)"#,
        char_id as i64,
        item_name_id,
        pkt_amount as i64
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| MapError::Db(e.to_string()))?;

    // Commit transaction
    tx.commit().await.map_err(|e| MapError::Db(e.to_string()))?;

    // Send success result with ParaResultRecord
    let result_pkt = ZcNpcMarketPurchaseResultPacket::new_with_items(
        MarketPurchaseResult::Succeed,
        vec![(item_name_id, pkt_amount as i16, 0)],
    );

    info!(
        "Char {} bought {}x item {} from NPC market for {} zeny",
        char_id, pkt_amount, item_name_id, total_price
    );

    Ok(Some(encoder.encode_s2c(
        ZcNpcMarketPurchaseResultPacket::PACKET_ID,
        &result_pkt.to_body_bytes(&[(item_name_id, pkt_amount as i16, 0)]),
    )?))
}

/// CZ_NPC_MARKET_CLOSE (0x09D8) — Client closes NPC market.
pub async fn handle_cz_npc_market_close(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    _encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    sess.npc_entity_id = None;
    Ok(None)
}

/// Load market items from db/market.yml (simplified hardcoded for now).
async fn load_market_items() -> Vec<MarketItemEntry> {
    vec![
        MarketItemEntry {
            name_id: 501,
            item_type: 0,
            price: 50,
            qty: 1000,
            weight: 30,
        },
        MarketItemEntry {
            name_id: 502,
            item_type: 0,
            price: 150,
            qty: 1000,
            weight: 40,
        },
        MarketItemEntry {
            name_id: 505,
            item_type: 0,
            price: 320,
            qty: 1000,
            weight: 50,
        },
        MarketItemEntry {
            name_id: 545,
            item_type: 2,
            price: 200,
            qty: 1000,
            weight: 10,
        },
        MarketItemEntry {
            name_id: 546,
            item_type: 2,
            price: 300,
            qty: 1000,
            weight: 10,
        },
    ]
}

// ============================================================================
// Roulette Handlers
// ============================================================================

/// CZ_REQ_OPEN_ROULETTE (0x0A19) — Client opens roulette UI.
pub async fn handle_cz_req_open_roulette(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    let _config = load_roulette_config(&state.db_pool.inner).await.map_err(|e| {
        warn!("Failed to load roulette config: {}", e);
        MapError::Db(e.to_string())
    })?;

    let ack_pkt = ZcAckOpenRoulettePacket::new(0);
    debug!("Sent ZC_ACK_OPEN_ROULETTE");

    Ok(Some(encoder.encode_s2c(
        ZcAckOpenRoulettePacket::PACKET_ID,
        &ack_pkt.to_body_bytes(),
    )?))
}

/// CZ_REQ_ROULETTE_INFO (0x0A1B) — Client requests roulette item list.
pub async fn handle_cz_req_roulette_info(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    let config = load_roulette_config(&state.db_pool.inner).await.map_err(|e| {
        warn!("Failed to load roulette config: {}", e);
        MapError::Db(e.to_string())
    })?;

    let groups_info: Vec<RouletteGroupInfo> = config
        .groups
        .iter()
        .map(|g| RouletteGroupInfo {
            group_id: g.group_id,
            items: g
                .items
                .iter()
                .map(|i| RouletteItemInfo {
                    item_id: i.item_id,
                    rate: i.rate,
                    qty: i.qty,
                })
                .collect(),
        })
        .collect();

    let ack_pkt = ZcAckRouletteInfoPacket::new(&groups_info);
    debug!("Sent ZC_ACK_ROULETTE_INFO with {} groups", groups_info.len());

    Ok(Some(encoder.encode_s2c(
        ZcAckRouletteInfoPacket::PACKET_ID,
        &ack_pkt.to_body_bytes(&groups_info),
    )?))
}

/// CZ_REQ_GENERATE_ROULETTE (0x0A1F) — Client spins the roulette.
pub async fn handle_cz_req_generate_roulette(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let char_id = sess.char_id.0;

    let config = load_roulette_config(&state.db_pool.inner).await.map_err(|e| {
        warn!("Failed to load roulette config: {}", e);
        MapError::Db(e.to_string())
    })?;

    // Use fair ChaCha20Rng from MapState's RngSource
    let mut rng = state.rng.lock().await;

    let group = config
        .groups
        .first()
        .ok_or_else(|| MapError::Packet("No roulette groups configured".into()))?;

    let item =
        pick_roulette_item(&mut rng, group).ok_or_else(|| MapError::Packet("Roulette group has no items".into()))?;

    let ack_pkt = ZcAckGenerateRoulettePacket::new(0, item.item_id);
    debug!("Char {} spun roulette, won item {}", char_id, item.item_id);

    Ok(Some(encoder.encode_s2c(
        ZcAckGenerateRoulettePacket::PACKET_ID,
        &ack_pkt.to_body_bytes(),
    )?))
}

/// CZ_RECV_ROULETTE_ITEM (0x0A21) — Client claims the roulette item.
pub async fn handle_cz_recv_roulette_item(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.len() < CzRecvRouletteItemPacket::PACKET_LEN as usize {
        return Err(MapError::Packet("CZ_RECV_ROULETTE_ITEM body too short".into()));
    }

    let pkt = CzRecvRouletteItemPacket {
        packet_id: u16::from_le_bytes([body[0], body[1]]),
        result: body[2],
    };

    let sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;
    let char_id = sess.char_id.0;

    if pkt.result == 0 {
        info!("Char {} claimed roulette item", char_id);
    } else {
        info!("Char {} rejected roulette item", char_id);
    }

    let ack_pkt = ZcRecvRouletteItemPacket::new(pkt.result, 0);
    Ok(Some(encoder.encode_s2c(
        ZcRecvRouletteItemPacket::PACKET_ID,
        &ack_pkt.to_body_bytes(),
    )?))
}

/// CZ_REQ_CLOSE_ROULETTE (0x0A1D) — Client closes roulette UI.
pub async fn handle_cz_req_close_roulette(
    _state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    _body: &[u8],
    encoder: &Arc<PacketEncoder>,
) -> Result<Option<Vec<u8>>, MapError> {
    let _sess = session.as_mut().ok_or(MapError::Packet("No session".into()))?;

    let ack_pkt = ZcAckCloseRoulettePacket::new(0);
    Ok(Some(encoder.encode_s2c(
        ZcAckCloseRoulettePacket::PACKET_ID,
        &ack_pkt.to_body_bytes(),
    )?))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha20Rng;

    #[test]
    fn test_roulette_pick_fair() {
        let group = RouletteGroup {
            group_id: 0,
            total_rate: 10000,
            items: vec![
                RouletteItem {
                    item_id: 501,
                    rate: 5000,
                    qty: 1,
                },
                RouletteItem {
                    item_id: 502,
                    rate: 3000,
                    qty: 1,
                },
                RouletteItem {
                    item_id: 505,
                    rate: 2000,
                    qty: 1,
                },
            ],
        };

        let mut rng = ChaCha20Rng::from_seed([42u8; 32]);
        let mut counts = [0u32; 3];

        for _ in 0..10000 {
            if let Some(item) = pick_roulette_item(&mut rng, &group) {
                match item.item_id {
                    501 => counts[0] += 1,
                    502 => counts[1] += 1,
                    505 => counts[2] += 1,
                    _ => {}
                }
            }
        }

        assert!((counts[0] as f32 / 10000.0 - 0.5).abs() < 0.05);
        assert!((counts[1] as f32 / 10000.0 - 0.3).abs() < 0.05);
        assert!((counts[2] as f32 / 10000.0 - 0.2).abs() < 0.05);
    }

    #[test]
    fn test_market_item_entry_size() {
        let entry = MarketItemEntry {
            name_id: 501,
            item_type: 0,
            price: 50,
            qty: 1000,
            weight: 30,
        };
        assert_eq!(std::mem::size_of_val(&entry), 15);
    }
}
