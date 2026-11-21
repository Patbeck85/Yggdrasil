//! Emblem Controller — Guild & Player Emblem Management
//! Endpoints: GET /emblem/{guild_id}, GET /emblem/{player_id}, POST /emblem

use axum::extract::{Path, State};
use axum::response::Json;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::server::WebServerState;

/// Emblem data structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Emblem {
    pub emblem_id: u32,
    pub guild_id: Option<u32>,
    pub player_id: Option<u32>,
    pub width: u16,
    pub height: u16,
    pub data: Vec<u8>, // Raw emblem pixel data (RGBA)
}

/// Request to create/update an emblem
#[derive(Debug, Deserialize)]
pub struct EmblemRequest {
    pub guild_id: Option<u32>,
    pub player_id: Option<u32>,
    pub width: u16,
    pub height: u16,
    pub data: Vec<u8>,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct EmblemErrorResponse {
    pub error: String,
    pub code: u16,
}

/// GET /emblem/{guild_id} — Retrieve guild emblem
pub async fn get_guild_emblem(
    State(_state): State<WebServerState>,
    Path(guild_id): Path<u32>,
) -> Result<Json<Emblem>, (StatusCode, Json<EmblemErrorResponse>)> {
    debug!("Fetching emblem for guild {}", guild_id);

    // TODO: in production this would query the DB
    let _ = guild_id;

    Err((
        StatusCode::NOT_FOUND,
        Json(EmblemErrorResponse {
            error: format!("Emblem for guild {guild_id} not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// GET /emblem/player/{player_id} — Retrieve player emblem
pub async fn get_player_emblem(
    State(_state): State<WebServerState>,
    Path(player_id): Path<u32>,
) -> Result<Json<Emblem>, (StatusCode, Json<EmblemErrorResponse>)> {
    debug!("Fetching emblem for player {}", player_id);

    let _ = player_id;

    Err((
        StatusCode::NOT_FOUND,
        Json(EmblemErrorResponse {
            error: format!("Emblem for player {player_id} not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// POST /emblem — Create or update an emblem
pub async fn create_emblem(
    State(_state): State<WebServerState>,
    Json(_payload): Json<EmblemRequest>,
) -> Result<Json<Emblem>, (StatusCode, Json<EmblemErrorResponse>)> {
    info!("Creating new emblem");

    Err((
        StatusCode::NOT_IMPLEMENTED,
        Json(EmblemErrorResponse {
            error: "Emblem creation not yet implemented".to_string(),
            code: StatusCode::NOT_IMPLEMENTED.as_u16(),
        }),
    ))
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_emblem_serialization() {
        let emblem = Emblem {
            emblem_id: 1,
            guild_id: Some(42),
            player_id: None,
            width: 24,
            height: 24,
            data: vec![0; 24 * 24 * 4],
        };
        let json = serde_json::to_string(&emblem).expect("operation failed");
        assert!(json.contains("42"));
        assert!(json.contains("\"width\":24"));
    }

    #[test]
    fn test_emblem_error_response_serialization() {
        let err = EmblemErrorResponse {
            error: "Not found".to_string(),
            code: 404,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Not found"));
        assert!(json.contains("404"));
    }
}
