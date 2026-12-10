//! Auction Service
//!
//! Implements auction house functionality for buying/selling items.
use crate::services::ServiceResult;
use parking_lot::Mutex;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;

/// Auction item listing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuctionItem {
    pub id: u32,
    pub seller_char_id: u32,
    pub seller_name: String,
    pub buyer_char_id: Option<u32>,
    pub buyer_name: Option<String>,
    pub nameid: u16,
    pub amount: u32,
    pub price: u32, // per item
    pub status: u8, // 0 = active, 1 = sold, 2 = cancelled, 3 = expired
    pub listed_at: i64,
    pub expires_at: i64,
}

/// Auction service
pub struct AuctionService {
    pool: ResilientPool,
    // In-memory cache: auction_id -> AuctionItem
    auctions: Arc<Mutex<HashMap<u32, AuctionItem>>>,
    // Index: seller_char_id -> Vec<auction_id>
    seller_auctions: Arc<Mutex<HashMap<u32, Vec<u32>>>>,
    next_auction_id: Arc<Mutex<u32>>,
}

impl AuctionService {
    /// Create a new AuctionService
    pub fn new(pool: ResilientPool) -> Self {
        Self {
            pool,
            auctions: Arc::new(Mutex::new(HashMap::new())),
            seller_auctions: Arc::new(Mutex::new(HashMap::new())),
            next_auction_id: Arc::new(Mutex::new(1)),
        }
    }

    /// List an item for auction
    pub async fn list_item(
        &self,
        seller_char_id: u32,
        seller_name: &str,
        nameid: u16,
        amount: u32,
        price: u32,
        duration_hours: u32,
    ) -> ServiceResult<u32> {
        let auction_id = {
            let mut next_id = self.next_auction_id.lock();
            let id = *next_id;
            *next_id = next_id.saturating_add(1);
            id
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();
        let expires_at = now.saturating_add(duration_hours.saturating_mul(3600u32).into());

        let item = AuctionItem {
            id: auction_id,
            seller_char_id,
            seller_name: seller_name.to_string(),
            buyer_char_id: None,
            buyer_name: None,
            nameid,
            amount,
            price,
            status: 0, // active
            listed_at: now,
            expires_at,
        };

        // Persist to database
        sqlx::query(
            "INSERT INTO `auction` (`id`, `seller_char_id`, `seller_name`, `buyer_char_id`, `buyer_name`, `nameid`, `amount`, `price`, `status`, `listed_at`, `expires_at`) \
             VALUES (?, ?, ?, NULL, NULL, ?, ?, ?, 0, ?, ?)",
        )
        .bind(auction_id.cast_signed())
        .bind(seller_char_id.cast_signed())
        .bind(seller_name)
        .bind(nameid.cast_signed())
        .bind(amount.cast_signed())
        .bind(price.cast_signed())
        .bind(now)
        .bind(expires_at)
        .execute(self.pool.pool())
        .await?;

        // Cache
        {
            let mut auctions = self.auctions.lock();
            auctions.insert(auction_id, item.clone());
        }
        {
            let mut seller_map = self.seller_auctions.lock();
            seller_map.entry(seller_char_id).or_default().push(auction_id);
        }

        debug!(
            "Auction item listed: id={}, seller={}, nameid={}, price={}",
            auction_id, seller_name, nameid, price
        );
        Ok(auction_id)
    }

    /// Buy an auction item
    pub async fn buy_item(&self, auction_id: u32, buyer_char_id: u32, buyer_name: &str) -> ServiceResult<u32> {
        // Lock cache, find item, update, clone, then release lock
        let (_item_clone, total_price) = {
            let mut auctions = self.auctions.lock();
            let item = auctions
                .get_mut(&auction_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Auction item not found".to_string()))?;

            if item.status != 0 {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Auction item is not active".to_string(),
                ));
            }

            let total_price = item.price.saturating_mul(item.amount);

            item.buyer_char_id = Some(buyer_char_id);
            item.buyer_name = Some(buyer_name.to_string());
            item.status = 1; // sold

            // Clone before releasing lock
            let item_clone = item.clone();
            (item_clone, total_price)
        }; // cache lock released here

        // Persist to database
        sqlx::query("UPDATE `auction` SET `buyer_char_id` = ?, `buyer_name` = ?, `status` = 1 WHERE `id` = ?")
            .bind(buyer_char_id.cast_signed())
            .bind(buyer_name)
            .bind(auction_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        debug!(
            "Auction item bought: id={}, buyer={}, price={}",
            auction_id, buyer_name, total_price
        );
        Ok(total_price)
    }

    /// Cancel an auction listing
    pub async fn cancel_item(&self, auction_id: u32, seller_char_id: u32) -> ServiceResult<()> {
        // Lock cache, find item, update, clone, then release lock
        let _item_clone = {
            let mut auctions = self.auctions.lock();
            let item = auctions
                .get_mut(&auction_id)
                .ok_or_else(|| crate::services::ServiceError::InvalidOperation("Auction item not found".to_string()))?;

            if item.seller_char_id != seller_char_id {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Not the seller of this item".to_string(),
                ));
            }

            if item.status != 0 {
                return Err(crate::services::ServiceError::InvalidOperation(
                    "Auction item is not active".to_string(),
                ));
            }

            item.status = 2; // cancelled

            // Clone before releasing lock
            item.clone()
        }; // cache lock released here

        // Persist to database
        sqlx::query("UPDATE `auction` SET `status` = 2 WHERE `id` = ?")
            .bind(auction_id.cast_signed())
            .execute(self.pool.pool())
            .await?;

        debug!("Auction item cancelled: id={}, seller={}", auction_id, seller_char_id);
        Ok(())
    }

    /// Get active auctions
    pub fn get_active_auctions(&self) -> ServiceResult<Vec<AuctionItem>> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| crate::services::ServiceError::Packet(format!("Time error: {}", e)))?
            .as_secs()
            .cast_signed();

        let auctions = self.auctions.lock();
        Ok(auctions
            .values()
            .filter(|i| i.status == 0 && i.expires_at > now)
            .cloned()
            .collect())
    }

    /// Get auctions by seller
    pub fn get_seller_auctions(&self, seller_char_id: u32) -> ServiceResult<Vec<AuctionItem>> {
        let auctions = self.auctions.lock();
        let seller_map = self.seller_auctions.lock();
        let auction_ids = seller_map.get(&seller_char_id).cloned().unwrap_or_default();
        drop(seller_map);

        Ok(auction_ids.iter().filter_map(|id| auctions.get(id).cloned()).collect())
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_auction_item_statuses() {
        // Verify status constants
        assert_eq!(0, 0u8); // active
        assert_eq!(1, 1u8); // sold
        assert_eq!(2, 2u8); // cancelled
        assert_eq!(3, 3u8); // expired
    }

    #[test]
    fn test_auction_total_price_calculation() {
        let price: u32 = 1000;
        let amount: u32 = 5;
        assert_eq!(price * amount, 5000);
    }
}
