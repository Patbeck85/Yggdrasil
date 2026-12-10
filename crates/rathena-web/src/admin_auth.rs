//! Admin authentication helpers.
//!
//! Extracts the admin session token from either:
//!   * `Cookie: admin_session=<token>`  (HttpOnly, SameSite=Strict)
//!   * `Authorization: Bearer <token>`
//!
//! Validates the token against the in-memory `AdminSessionStore` and then
//! checks `group_id >= 99` against the MariaDB `login` table.
//!
//! Returns 401 on missing/invalid/expired token, 403 on group_id < 99.
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.

use axum::http::{HeaderMap, StatusCode};

use crate::{admin_error, AdminResponseErr, AppState};

/// Extract the admin session token from headers.
///
/// Prefers the `Authorization: Bearer <token>` header; falls back to the
/// `Cookie: admin_session=<token>` cookie. Returns `None` if neither is
/// present.
pub fn extract_token(headers: &HeaderMap) -> Option<String> {
    // 1. Bearer token
    if let Some(value) = headers.get("authorization") {
        if let Ok(s) = value.to_str() {
            if let Some(rest) = s.strip_prefix("Bearer ") {
                if !rest.is_empty() {
                    return Some(rest.to_string());
                }
            }
        }
    }
    // 2. Cookie: admin_session=<token>
    if let Some(value) = headers.get("cookie") {
        if let Ok(s) = value.to_str() {
            for cookie in s.split(';') {
                let cookie = cookie.trim();
                if let Some(rest) = cookie.strip_prefix("admin_session=") {
                    if !rest.is_empty() {
                        return Some(rest.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Check admin authentication and authorisation.
///
/// Returns the `account_id` on success. Returns a 401 response if the token
/// is missing, invalid or expired. Returns a 403 response if the account
/// exists but has `group_id < 99`.
pub async fn check_admin_auth(state: &AppState, token: &str) -> Result<u32, AdminResponseErr> {
    // 1. Validate session token against in-memory store (constant-time-ish).
    let account_id = match state.session_store.validate_session(token) {
        Some(id) => id,
        None => {
            return Err(admin_error(
                StatusCode::UNAUTHORIZED,
                "invalid or expired admin session",
            ));
        }
    };

    // 2. Check group_id >= 99 against MariaDB `login` table.
    // group_id is TINYINT signed in actual DB (not INT UNSIGNED as in migration).
    let row: Option<(i16,)> = sqlx::query_as("SELECT `group_id` FROM `login` WHERE `account_id` = ? LIMIT 1")
        .bind(i64::from(account_id))
        .fetch_optional(&state.pool.inner)
        .await
        .map_err(|e| {
            tracing::error!("admin auth db query failed: {e}");
            admin_error(StatusCode::INTERNAL_SERVER_ERROR, "database error")
        })?;

    let group_id = match row {
        Some((gid,)) => gid,
        None => return Err(admin_error(StatusCode::UNAUTHORIZED, "account not found")),
    };

    if group_id < 99 {
        return Err(admin_error(
            StatusCode::FORBIDDEN,
            "admin privileges required (group_id >= 99)",
        ));
    }

    Ok(account_id)
}

/// Convenience: extract token from headers and run check_admin_auth in one step.
pub async fn require_admin(headers: &HeaderMap, state: &AppState) -> Result<u32, AdminResponseErr> {
    let token =
        extract_token(headers).ok_or_else(|| admin_error(StatusCode::UNAUTHORIZED, "missing authentication token"))?;
    check_admin_auth(state, &token).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_token_bearer() {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "Bearer abc123".parse().unwrap());
        assert_eq!(extract_token(&headers), Some("abc123".to_string()));
    }

    #[test]
    fn test_extract_token_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert("cookie", "admin_session=xyz789; other=foo".parse().unwrap());
        assert_eq!(extract_token(&headers), Some("xyz789".to_string()));
    }

    #[test]
    fn test_extract_token_none() {
        let headers = HeaderMap::new();
        assert_eq!(extract_token(&headers), None);
    }

    #[test]
    fn test_extract_token_bearer_preferred() {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "Bearer bearer-token".parse().unwrap());
        headers.insert("cookie", "admin_session=cookie-token".parse().unwrap());
        assert_eq!(extract_token(&headers), Some("bearer-token".to_string()));
    }
}
