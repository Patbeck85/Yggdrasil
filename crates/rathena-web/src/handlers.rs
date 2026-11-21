//! HTTP request handlers for the web service.

use axum::extract::{ConnectInfo, Extension, Query};
use axum::response::Json;
use axum::response::Response;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tracing::{debug, info};

/// Health check response
#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub timestamp: i64,
}

/// Readiness check response
#[derive(Debug, Serialize)]
pub struct ReadinessResponse {
    pub status: String,
    pub database: String,
}

/// Token verification response
#[derive(Debug, Serialize)]
pub struct VerifyTokenResponse {
    pub valid: bool,
    pub account_id: Option<u32>,
    pub username: Option<String>,
}

/// Query parameters for token verification
#[derive(Debug, Deserialize)]
pub struct VerifyTokenQuery {
    pub token: Option<String>,
}

/// Health check endpoint
#[allow(clippy::cast_possible_wrap)]
pub async fn health_check() -> Json<HealthResponse> {
    info!("Health check requested");
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    })
}

/// Readiness check endpoint - verifies database connectivity
#[allow(clippy::result_large_err)]
pub async fn readiness_check(
    Extension(state): Extension<crate::server::WebServerState>,
) -> Result<Json<ReadinessResponse>, Response> {
    // Try a simple query to verify database connectivity
    let db_status = sqlx::query("SELECT 1")
        .fetch_one(state.pool.pool())
        .await
        .map(|_| "ok".to_string())
        .unwrap_or_else(|e| format!("error: {e}"));

    let status = if db_status == "ok" {
        "ok".to_string()
    } else {
        "degraded".to_string()
    };

    Ok(Json(ReadinessResponse {
        status,
        database: db_status,
    }))
}

/// Verify token endpoint
#[allow(clippy::result_large_err)]
pub async fn verify_token(
    Extension(state): Extension<crate::server::WebServerState>,
    Query(query): Query<VerifyTokenQuery>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Result<Json<VerifyTokenResponse>, Response> {
    debug!("Token verification requested from {}", addr);

    let token = match query.token {
        Some(t) if !t.is_empty() => t,
        _ => {
            return Err(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body("Missing token parameter".into())
                .unwrap_or_else(|_| {
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body("Internal error".into())
                        .unwrap_or_default()
                }));
        }
    };

    // Validate token against database
    let row: Option<(u32, String)> =
        sqlx::query_as("SELECT account_id, userid FROM `accounts` WHERE `web_auth_token` = ? LIMIT 1")
            .bind(&token)
            .fetch_optional(state.pool.pool())
            .await
            .map_err(|e| {
                Response::builder()
                    .status(StatusCode::INTERNAL_SERVER_ERROR)
                    .body(format!("Database error: {e}").into())
                    .unwrap_or_else(|_| {
                        Response::builder()
                            .status(StatusCode::INTERNAL_SERVER_ERROR)
                            .body("Internal error".into())
                            .unwrap_or_default()
                    })
            })?;

    match row {
        Some((account_id, username)) => Ok(Json(VerifyTokenResponse {
            valid: true,
            account_id: Some(account_id),
            username: Some(username),
        })),
        None => Ok(Json(VerifyTokenResponse {
            valid: false,
            account_id: None,
            username: None,
        })),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_health_response_serialization() {
        let response = HealthResponse {
            status: "ok".to_string(),
            version: "0.1.0".to_string(),
            timestamp: 1234567890,
        };
        let json = serde_json::to_string(&response).expect("operation failed");
        assert!(json.contains("ok"));
        assert!(json.contains("0.1.0"));
        assert!(json.contains("1234567890"));
    }

    #[test]
    fn test_readiness_response_serialization() {
        let response = ReadinessResponse {
            status: "ok".to_string(),
            database: "ok".to_string(),
        };
        let json = serde_json::to_string(&response).expect("operation failed");
        assert!(json.contains("ok"));
        assert!(json.contains("ok"));
    }

    #[test]
    fn test_verify_token_response_serialization() {
        let response = VerifyTokenResponse {
            valid: true,
            account_id: Some(42),
            username: Some("testuser".to_string()),
        };
        let json = serde_json::to_string(&response).expect("operation failed");
        assert!(json.contains("true"));
        assert!(json.contains("42"));
        assert!(json.contains("testuser"));

        let invalid = VerifyTokenResponse {
            valid: false,
            account_id: None,
            username: None,
        };
        let json = serde_json::to_string(&invalid).expect("operation failed");
        assert!(json.contains("false"));
        assert!(!json.contains("42"));
    }

    #[test]
    fn test_verify_token_response_invalid() {
        let invalid = VerifyTokenResponse {
            valid: false,
            account_id: None,
            username: None,
        };
        let json = serde_json::to_string(&invalid).expect("operation failed");
        assert!(json.contains("false"));
        assert!(!json.contains("42"));
    }
}
