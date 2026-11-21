//! MerchantStore Controller — NPC Merchant Store Items
//! Endpoints: GET /merchant/{npc_id}, GET /merchant/{npc_id}/item/{item_id}

use axum::extract::{Path, State};
use axum::response::Json;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::server::WebServerState;

/// Merchant store item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MerchantItem {
    pub item_id: u16,
    pub name: String,
    pub price: u32,
    pub stock: Option<u32>,
    pub description: Option<String>,
}

/// Merchant store response
#[derive(Debug, Serialize)]
pub struct MerchantStoreResponse {
    pub npc_id: u32,
    pub npc_name: String,
    pub items: Vec<MerchantItem>,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct MerchantErrorResponse {
    pub error: String,
    pub code: u16,
}

/// GET /merchant/{npc_id} — Retrieve merchant store inventory
pub async fn get_merchant_store(
    State(_state): State<WebServerState>,
    Path(npc_id): Path<u32>,
) -> Result<Json<MerchantStoreResponse>, (StatusCode, Json<MerchantErrorResponse>)> {
    debug!("Fetching merchant store for NPC {}", npc_id);

    let _ = npc_id;

    Err((
        StatusCode::NOT_FOUND,
        Json(MerchantErrorResponse {
            error: format!("Merchant NPC {npc_id} not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// GET /merchant/{npc_id}/item/{item_id} — Retrieve a specific item
pub async fn get_merchant_item(
    State(_state): State<WebServerState>,
    Path((npc_id, item_id)): Path<(u32, u16)>,
) -> Result<Json<MerchantItem>, (StatusCode, Json<MerchantErrorResponse>)> {
    debug!("Fetching item {item_id} from merchant NPC {npc_id}");

    let _ = (npc_id, item_id);

    Err((
        StatusCode::NOT_FOUND,
        Json(MerchantErrorResponse {
            error: format!("Item {item_id} not found in merchant {npc_id}"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// POST /merchant/{npc_id}/buy — Buy item from merchant
pub async fn buy_item(
    State(_state): State<WebServerState>,
    Path(npc_id): Path<u32>,
    Json(_payload): Json<MerchantBuyRequest>,
) -> Result<Json<MerchantBuyResponse>, (StatusCode, Json<MerchantErrorResponse>)> {
    info!("Buying item from merchant NPC {}", npc_id);

    let _ = npc_id;

    Err((
        StatusCode::NOT_IMPLEMENTED,
        Json(MerchantErrorResponse {
            error: "Merchant buy not yet implemented".to_string(),
            code: StatusCode::NOT_IMPLEMENTED.as_u16(),
        }),
    ))
}

/// Buy request
#[derive(Debug, Deserialize)]
pub struct MerchantBuyRequest {
    pub item_id: u16,
    pub quantity: u32,
}

/// Buy response
#[derive(Debug, Serialize)]
pub struct MerchantBuyResponse {
    pub success: bool,
    pub total_cost: u32,
    pub remaining_zenny: u32,
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_merchant_item_serialization() {
        let item = MerchantItem {
            item_id: 501,
            name: "Potion".to_string(),
            price: 100,
            stock: Some(50),
            description: Some("Heals 250 HP".to_string()),
        };
        let json = serde_json::to_string(&item).expect("operation failed");
        assert!(json.contains("501"));
        assert!(json.contains("Potion"));
        assert!(json.contains("\"price\":100"));
    }

    #[test]
    fn test_merchant_store_response_serialization() {
        let response = MerchantStoreResponse {
            npc_id: 1001,
            npc_name: "Tool Dealer".to_string(),
            items: vec![],
        };
        let json = serde_json::to_string(&response).expect("operation failed");
        assert!(json.contains("1001"));
        assert!(json.contains("Tool Dealer"));
    }

    #[test]
    fn test_merchant_buy_request_deserialization() {
        let input = r#"{"item_id":501,"quantity":3}"#;
        let req: MerchantBuyRequest = serde_json::from_str(input).expect("operation failed");
        assert_eq!(req.item_id, 501);
        assert_eq!(req.quantity, 3);
    }

    #[test]
    fn test_merchant_buy_response_serialization() {
        let resp = MerchantBuyResponse {
            success: true,
            total_cost: 300,
            remaining_zenny: 4700,
        };
        let json = serde_json::to_string(&resp).expect("operation failed");
        assert!(json.contains("true"));
        assert!(json.contains("300"));
    }

    #[test]
    fn test_merchant_error_response_serialization() {
        let err = MerchantErrorResponse {
            error: "Not found".to_string(),
            code: 404,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Not found"));
        assert!(json.contains("404"));
    }
}
