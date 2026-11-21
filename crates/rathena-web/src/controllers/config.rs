//! Config Controller — Server Configuration
//! Endpoints: GET /config, GET /config/{key}

use axum::extract::{Path, State};
use axum::response::Json;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::server::WebServerState;

/// Server configuration value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigEntry {
    pub key: String,
    pub value: String,
    pub description: Option<String>,
}

/// Configuration response (list of all entries)
#[derive(Debug, Serialize)]
pub struct ConfigResponse {
    pub entries: Vec<ConfigEntry>,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct ConfigErrorResponse {
    pub error: String,
    pub code: u16,
}

/// GET /config — Retrieve all server configuration
pub async fn get_config(
    State(_state): State<WebServerState>,
) -> Result<Json<ConfigResponse>, (StatusCode, Json<ConfigErrorResponse>)> {
    info!("Fetching server configuration");

    let entries: Vec<ConfigEntry> = vec![]; // TODO

    Ok(Json(ConfigResponse { entries }))
}

/// GET /config/{key} — Retrieve a specific config value
pub async fn get_config_value(
    State(_state): State<WebServerState>,
    Path(key): Path<String>,
) -> Result<Json<ConfigEntry>, (StatusCode, Json<ConfigErrorResponse>)> {
    debug!("Fetching config value for key {}", key);

    let _ = key;

    Err((
        StatusCode::NOT_FOUND,
        Json(ConfigErrorResponse {
            error: format!("Config key '{key}' not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_config_entry_serialization() {
        let entry = ConfigEntry {
            key: "packetver".to_string(),
            value: "20260219".to_string(),
            description: Some("Target client packet version".to_string()),
        };
        let json = serde_json::to_string(&entry).expect("operation failed");
        assert!(json.contains("packetver"));
        assert!(json.contains("20260219"));
    }

    #[test]
    fn test_config_response_serialization() {
        let response = ConfigResponse { entries: vec![] };
        let json = serde_json::to_string(&response).expect("operation failed");
        assert!(json.contains("entries"));
    }

    #[test]
    fn test_config_error_response_serialization() {
        let err = ConfigErrorResponse {
            error: "Key not found".to_string(),
            code: 404,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Key not found"));
        assert!(json.contains("404"));
    }
}
