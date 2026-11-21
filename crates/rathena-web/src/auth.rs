//! Authentication middleware for the web service.
//! Verifies web_auth_token against the accounts database.

use axum::extract::{Request, State};
use axum::response::Response;
use http::StatusCode;
use rathena_db::ResilientPool;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::server::WebServerState;

/// Auth middleware layer
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct AuthMiddleware {
    require_auth: bool,
    pool: Arc<ResilientPool>,
}

/// Auth middleware wrapper
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct AuthLayer {
    require_auth: bool,
    pool: Arc<ResilientPool>,
}

impl AuthLayer {
    /// Create a new AuthLayer
    pub fn new(require_auth: bool, pool: ResilientPool) -> Self {
        Self {
            require_auth,
            pool: Arc::new(pool),
        }
    }
}

/// Authentication result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResult {
    pub authenticated: bool,
    pub account_id: Option<u32>,
    pub username: Option<String>,
}

/// Error response for auth failures
#[derive(Debug, Serialize)]
pub struct AuthErrorResponse {
    pub error: String,
    pub code: u16,
}

/// Extract token from Authorization header or query parameter
fn extract_token(req: &Request) -> Option<String> {
    // Try Authorization header first
    if let Some(auth_header) = req.headers().get("authorization") {
        if let Ok(auth_str) = auth_header.to_str() {
            if let Some(stripped) = auth_str.strip_prefix("Bearer ") {
                return Some(stripped.to_string());
            }
            if let Some(stripped) = auth_str.strip_prefix("Basic ") {
                return Some(stripped.to_string());
            }
        }
    }

    // Try query parameter
    if let Some(query) = req.uri().query() {
        for param in query.split('&') {
            if let Some((key, value)) = param.split_once('=') {
                if key == "token" || key == "auth_token" || key == "web_auth_token" {
                    return Some(value.to_string());
                }
            }
        }
    }

    None
}

/// Validate web_auth_token against the accounts database
async fn validate_token(pool: &ResilientPool, token: &str) -> Result<AuthResult, AuthErrorResponse> {
    if token.is_empty() {
        return Err(AuthErrorResponse {
            error: "Empty token".to_string(),
            code: StatusCode::BAD_REQUEST.as_u16(),
        });
    }

    // Query the accounts table for the token
    let row: Option<(u32, String)> =
        sqlx::query_as("SELECT account_id, userid FROM `accounts` WHERE `web_auth_token` = ? LIMIT 1")
            .bind(token)
            .fetch_optional(pool.pool())
            .await
            .map_err(|e| AuthErrorResponse {
                error: format!("Database error: {e}"),
                code: StatusCode::INTERNAL_SERVER_ERROR.as_u16(),
            })?;

    match row {
        Some((account_id, username)) => Ok(AuthResult {
            authenticated: true,
            account_id: Some(account_id),
            username: Some(username),
        }),
        None => Err(AuthErrorResponse {
            error: "Invalid or expired token".to_string(),
            code: StatusCode::UNAUTHORIZED.as_u16(),
        }),
    }
}

/// Auth middleware function (axum middleware signature)
pub async fn auth_middleware(
    State(state): State<WebServerState>,
    req: Request,
    next: axum::middleware::Next,
) -> Response {
    let token = match extract_token(&req) {
        Some(t) => t,
        None => {
            let err = AuthErrorResponse {
                error: "Missing authentication token".to_string(),
                code: StatusCode::UNAUTHORIZED.as_u16(),
            };
            let body = serde_json::to_string(&err).unwrap_or_else(|_| "{}".to_string());
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .header("content-type", "application/json")
                .body(body.into())
                .unwrap_or_else(|_| {
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body("Internal error".into())
                        .unwrap_or_default()
                });
        }
    };

    match validate_token(&state.pool, &token).await {
        Ok(auth_result) => {
            let mut req = req;
            req.extensions_mut().insert(auth_result);
            next.run(req).await
        }
        Err(err) => {
            let body = serde_json::to_string(&err).unwrap_or_else(|_| "{}".to_string());
            Response::builder()
                .status(StatusCode::from_u16(err.code).unwrap_or(StatusCode::UNAUTHORIZED))
                .header("content-type", "application/json")
                .body(body.into())
                .unwrap_or_else(|_| {
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body("Internal error".into())
                        .unwrap_or_default()
                })
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_token_bearer() {
        use http::Request;
        let req = Request::builder()
            .header("authorization", "Bearer test_token_123")
            .body(axum::body::Body::empty())
            .expect("operation failed");
        let token = extract_token(&req);
        assert_eq!(token, Some("test_token_123".to_string()));
    }

    #[test]
    fn test_extract_token_basic() {
        use http::Request;
        let req = Request::builder()
            .header("authorization", "Basic dXNlcjpwYXNz")
            .body(axum::body::Body::empty())
            .expect("operation failed");
        let token = extract_token(&req);
        assert_eq!(token, Some("dXNlcjpwYXNz".to_string()));
    }

    #[test]
    fn test_extract_token_query() {
        use http::Request;
        let req = Request::builder()
            .uri("/?token=query_token_456")
            .body(axum::body::Body::empty())
            .expect("operation failed");
        let token = extract_token(&req);
        assert_eq!(token, Some("query_token_456".to_string()));
    }

    #[test]
    fn test_extract_token_none() {
        use http::Request;
        let req = Request::builder()
            .uri("/")
            .body(axum::body::Body::empty())
            .expect("operation failed");
        let token = extract_token(&req);
        assert_eq!(token, None);
    }

    #[test]
    fn test_auth_result_serialization() {
        let result = AuthResult {
            authenticated: true,
            account_id: Some(123),
            username: Some("testuser".to_string()),
        };
        let json = serde_json::to_string(&result).expect("operation failed");
        assert!(json.contains("123"));
        assert!(json.contains("testuser"));
    }

    #[test]
    fn test_auth_error_response_serialization() {
        let err = AuthErrorResponse {
            error: "Invalid token".to_string(),
            code: 401,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Invalid token"));
        assert!(json.contains("401"));
    }
}
