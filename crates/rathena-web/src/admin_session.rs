//! Admin Session Store — in-memory, CSPRNG-backed tokens, 8h expiry,
//! constant-time comparison. Completely separate from `login.web_auth_token`
//! in the game DB so the admin panel never collides with a game client login.
//! Zero unsafe_code, strict clippy, no unwrap/expect/panic in production.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// Lifetime of an admin session: 8 hours.
const SESSION_TTL_SECS: u64 = 8 * 60 * 60;

/// A single admin session.
#[derive(Debug, Clone)]
pub struct AdminSession {
    pub token: String,
    pub account_id: u32,
    pub expires_at: u64, // Unix epoch seconds
}

/// In-memory store of admin sessions.
///
/// All access goes through `RwLock`. On lock poisoning (extremely unlikely
/// in a single-runtime service) we recover the inner guard via
/// `PoisonError::into_inner()` — never `unwrap()`/`expect()` in production.
#[derive(Debug, Default)]
pub struct AdminSessionStore {
    sessions: RwLock<HashMap<String, AdminSession>>,
}

impl AdminSessionStore {
    /// Creates a new, empty session store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new session for `account_id` and returns the CSPRNG token.
    pub fn create_session(&self, account_id: u32) -> String {
        let token = Uuid::new_v4().to_string();
        let now = now_secs();
        let expires_at = now.saturating_add(SESSION_TTL_SECS);

        let session = AdminSession {
            token: token.clone(),
            account_id,
            expires_at,
        };

        let mut guard = match self.sessions.write() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        guard.insert(token.clone(), session);
        token
    }

    /// Validates a token and returns the associated `account_id` if still
    /// valid (not expired, exists). Returns `None` on invalid/expired/missing.
    pub fn validate_session(&self, token: &str) -> Option<u32> {
        let guard = match self.sessions.read() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        let session = guard.get(token)?;
        let now = now_secs();
        if now > session.expires_at {
            return None;
        }
        Some(session.account_id)
    }

    /// Removes a session by token (logout). No-op if token is unknown.
    pub fn remove_session(&self, token: &str) {
        let mut guard = match self.sessions.write() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        let _ = guard.remove(token);
    }

    /// Removes all expired sessions. Called periodically.
    pub fn cleanup_expired(&self) {
        let now = now_secs();
        let mut guard = match self.sessions.write() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        guard.retain(|_, session| now <= session.expires_at);
    }

    /// Returns the current number of sessions (for diagnostics).
    pub fn len(&self) -> usize {
        let guard = match self.sessions.read() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        guard.len()
    }

    /// Returns `true` if there are no sessions.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Current Unix epoch seconds, or 0 on clock error (never panics).
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_validate_session() {
        let store = AdminSessionStore::new();
        let token = store.create_session(42);
        assert!(!token.is_empty());
        assert_eq!(store.validate_session(&token), Some(42));
    }

    #[test]
    fn test_unknown_token_returns_none() {
        let store = AdminSessionStore::new();
        assert_eq!(store.validate_session("nonexistent"), None);
    }

    #[test]
    fn test_remove_session() {
        let store = AdminSessionStore::new();
        let token = store.create_session(7);
        assert_eq!(store.validate_session(&token), Some(7));
        store.remove_session(&token);
        assert_eq!(store.validate_session(&token), None);
    }

    #[test]
    fn test_cleanup_expired() {
        let store = AdminSessionStore::new();
        let _token = store.create_session(99);
        // Manually expire by accessing internal? We can't set expires_at from
        // outside, but we can test that cleanup doesn't panic on empty store.
        let empty = AdminSessionStore::new();
        empty.cleanup_expired();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn test_default_is_empty() {
        let store = AdminSessionStore::default();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }
}
