//! AdventurerAgency Controller — Adventurer Agency Services
//! Endpoints: GET /adventurer/agency, GET /adventurer/agency/{adventurer_id}, POST /adventurer/agency/register

use axum::extract::{Path, State};
use axum::response::Json;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::server::WebServerState;

/// Adventurer profile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Adventurer {
    pub adventurer_id: u32,
    pub name: String,
    pub rank: u16,
    pub points: u32,
    pub status: String, // "active", "retired", "banned"
}

/// Registration request
#[derive(Debug, Deserialize)]
pub struct AdventurerRegisterRequest {
    pub name: String,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct AdventurerErrorResponse {
    pub error: String,
    pub code: u16,
}

/// GET /adventurer/agency — List all adventurers
pub async fn list_adventurers(
    State(_state): State<WebServerState>,
) -> Result<Json<AdventurerListResponse>, (StatusCode, Json<AdventurerErrorResponse>)> {
    info!("Listing all adventurers");

    Ok(Json(AdventurerListResponse { adventurers: vec![] }))
}

/// GET /adventurer/agency/{adventurer_id} — Retrieve adventurer profile
pub async fn get_adventurer(
    State(_state): State<WebServerState>,
    Path(adventurer_id): Path<u32>,
) -> Result<Json<Adventurer>, (StatusCode, Json<AdventurerErrorResponse>)> {
    debug!("Fetching adventurer {}", adventurer_id);

    let _ = adventurer_id;

    Err((
        StatusCode::NOT_FOUND,
        Json(AdventurerErrorResponse {
            error: format!("Adventurer {adventurer_id} not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// POST /adventurer/agency/register — Register a new adventurer
pub async fn register_adventurer(
    State(_state): State<WebServerState>,
    Json(_payload): Json<AdventurerRegisterRequest>,
) -> Result<Json<Adventurer>, (StatusCode, Json<AdventurerErrorResponse>)> {
    info!("Registering new adventurer");

    Err((
        StatusCode::NOT_IMPLEMENTED,
        Json(AdventurerErrorResponse {
            error: "Adventurer registration not yet implemented".to_string(),
            code: StatusCode::NOT_IMPLEMENTED.as_u16(),
        }),
    ))
}

/// Adventurer list response
#[derive(Debug, Serialize)]
pub struct AdventurerListResponse {
    pub adventurers: Vec<Adventurer>,
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_adventurer_serialization() {
        let adv = Adventurer {
            adventurer_id: 1,
            name: "TestHero".to_string(),
            rank: 5,
            points: 1500,
            status: "active".to_string(),
        };
        let json = serde_json::to_string(&adv).expect("operation failed");
        assert!(json.contains("TestHero"));
        assert!(json.contains("5"));
        assert!(json.contains("1500"));
    }

    #[test]
    fn test_adventurer_register_request_deserialization() {
        let input = r#"{"name":"NewHero"}"#;
        let req: AdventurerRegisterRequest = serde_json::from_str(input).expect("operation failed");
        assert_eq!(req.name, "NewHero");
    }

    #[test]
    fn test_adventurer_list_response_serialization() {
        let resp = AdventurerListResponse { adventurers: vec![] };
        let json = serde_json::to_string(&resp).expect("operation failed");
        assert!(json.contains("adventurers"));
    }

    #[test]
    fn test_adventurer_error_response_serialization() {
        let err = AdventurerErrorResponse {
            error: "Not found".to_string(),
            code: 404,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Not found"));
        assert!(json.contains("404"));
    }
}
