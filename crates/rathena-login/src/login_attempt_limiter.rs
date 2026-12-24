//! Account-based login attempt rate limiter.
//! Protects against distributed brute-force attacks where multiple IPs
//! target the same account (bypassing per-IP bans).
//! Zero unsafe_code, strict clippy.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::{debug, warn};

/// Configuration for account-based login attempt rate limiting.
#[derive(Debug, Clone, Copy)]
pub struct LoginAttemptConfig {
    /// Maximum failed login attempts per window before temporary ban.
    pub max_attempts: u32,
    /// Time window in seconds for counting attempts.
    pub window_secs: u64,
    /// Ban duration in seconds after exceeding max_attempts.
    pub ban_duration_secs: u64,
    /// Maximum number of tracked accounts (Memory-DoS-Schutz). 0 = unbegrenzt.
    pub max_entries: usize,
}

impl Default for LoginAttemptConfig {
    fn default() -> Self {
        // Realistische Limits: 10 fehlgeschlagene Versuche pro 10 Minuten,
        // dann 10 Minuten Account-Sperre. Ein normaler Spieler loggt sich
        // einmal ein – 10 Fehlversuche in 10 Minuten sind bereits sehr großzügig.
        Self {
            max_attempts: 10,
            window_secs: 600,
            ban_duration_secs: 600,
            max_entries: 10_000,
        }
    }
}

/// Per-account attempt state.
#[derive(Debug, Clone)]
struct AccountAttempt {
    /// Number of failed attempts in the current window.
    failed_count: u32,
    /// When the current window started.
    window_start: Instant,
    /// Ban expiry time (None if not banned).
    banned_until: Option<Instant>,
}

impl Default for AccountAttempt {
    fn default() -> Self {
        Self {
            failed_count: 0,
            window_start: Instant::now(),
            banned_until: None,
        }
    }
}

/// Account-based rate limiter for login attempts.
/// Tracks failed logins per account name (not IP) to prevent
/// distributed brute-force attacks across many IPs.
#[derive(Debug, Default)]
pub struct LoginAttemptLimiter {
    config: LoginAttemptConfig,
    attempts: Mutex<HashMap<String, AccountAttempt>>,
}

impl LoginAttemptLimiter {
    /// Creates a new limiter with default configuration.
    pub fn new() -> Self {
        Self::with_config(LoginAttemptConfig::default())
    }

    /// Creates with custom configuration.
    pub fn with_config(config: LoginAttemptConfig) -> Self {
        Self {
            config,
            attempts: Mutex::new(HashMap::new()),
        }
    }

    /// Checks if the account is currently banned or rate-limited.
    /// Returns `Ok(())` if the account can attempt login, `Err(LoginLimitError)` otherwise.
    pub fn check(&self, account: &str) -> Result<(), LoginLimitError> {
        // Case-insensitive Normalisierung gegen Bypass via Gross-/Kleinschreibung
        let account = account.to_ascii_lowercase();
        let mut attempts = match self.attempts.lock() {
            Ok(g) => g,
            Err(e) => return Err(LoginLimitError::LockPoisoned(e.to_string())),
        };

        // Memory-DoS-Schutz: wenn Map voll und Account neu, ablehnen
        if self.config.max_entries > 0 && attempts.len() >= self.config.max_entries && !attempts.contains_key(&account)
        {
            return Err(LoginLimitError::AccountBanned {
                remaining_secs: self.config.window_secs,
            });
        }

        let attempt = attempts.entry(account).or_default();

        let now = Instant::now();

        // Reset window if expired
        if now.duration_since(attempt.window_start) >= Duration::from_secs(self.config.window_secs) {
            attempt.failed_count = 0;
            attempt.window_start = now;
            attempt.banned_until = None;
        }

        // Check if banned
        if let Some(until) = attempt.banned_until {
            if now < until {
                return Err(LoginLimitError::AccountBanned {
                    remaining_secs: until.duration_since(now).as_secs(),
                });
            }
            // Ban expired
            attempt.banned_until = None;
            attempt.failed_count = 0;
        }

        Ok(())
    }

    /// Records a failed login attempt for the account.
    /// Returns `Ok(())` if still allowed, `Err(LoginLimitError)` if now banned.
    pub fn record_failure(&self, account: &str) -> Result<(), LoginLimitError> {
        // Case-insensitive Normalisierung
        let account = account.to_ascii_lowercase();
        let mut attempts = match self.attempts.lock() {
            Ok(g) => g,
            Err(e) => return Err(LoginLimitError::LockPoisoned(e.to_string())),
        };

        // Memory-DoS-Schutz: wenn Map voll und Account neu, ablehnen
        if self.config.max_entries > 0 && attempts.len() >= self.config.max_entries && !attempts.contains_key(&account)
        {
            return Err(LoginLimitError::AccountBanned {
                remaining_secs: self.config.ban_duration_secs,
            });
        }

        let attempt = attempts.entry(account.clone()).or_default();

        let now = Instant::now();

        // Reset window if expired
        if now.duration_since(attempt.window_start) >= Duration::from_secs(self.config.window_secs) {
            attempt.failed_count = 0;
            attempt.window_start = now;
            attempt.banned_until = None;
        }

        attempt.failed_count = attempt.failed_count.saturating_add(1);

        debug!(
            account = %account,
            failed_count = attempt.failed_count,
            max_attempts = self.config.max_attempts,
            "login attempt failure recorded"
        );

        if attempt.failed_count >= self.config.max_attempts {
            attempt.banned_until = now.checked_add(Duration::from_secs(self.config.ban_duration_secs));
            warn!(
                account = %account,
                failed_count = attempt.failed_count,
                ban_duration_secs = self.config.ban_duration_secs,
                "account temporarily banned after too many failed login attempts"
            );
            return Err(LoginLimitError::AccountBanned {
                remaining_secs: self.config.ban_duration_secs,
            });
        }

        Ok(())
    }

    /// Resets the attempt counter for an account (called on successful login).
    pub fn reset(&self, account: &str) {
        let account = account.to_ascii_lowercase();
        if let Ok(mut attempts) = self.attempts.lock() {
            if let Some(attempt) = attempts.get_mut(&account) {
                attempt.failed_count = 0;
                attempt.window_start = Instant::now();
                attempt.banned_until = None;
            }
        }
    }

    /// Returns the number of failed attempts for an account (for observability).
    pub fn failed_count(&self, account: &str) -> u32 {
        let account = account.to_ascii_lowercase();
        let attempts = match self.attempts.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        match attempts.get(&account) {
            Some(a) => {
                let now = Instant::now();
                // Wenn das Zeitfenster abgelaufen ist, ist der Counter zurückgesetzt
                if now.duration_since(a.window_start) >= Duration::from_secs(self.config.window_secs) {
                    return 0;
                }
                a.failed_count
            }
            None => 0,
        }
    }

    /// Returns whether the account is currently banned.
    pub fn is_banned(&self, account: &str) -> bool {
        let account = account.to_ascii_lowercase();
        let attempts = match self.attempts.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        match attempts.get(&account) {
            Some(a) => {
                let now = Instant::now();
                // Wenn das Zeitfenster abgelaufen ist, ist der Ban auch aufgehoben
                if now.duration_since(a.window_start) >= Duration::from_secs(self.config.window_secs) {
                    return false;
                }
                match a.banned_until {
                    Some(until) => now < until,
                    None => false,
                }
            }
            None => false,
        }
    }

    /// Returns remaining ban seconds for an account, or 0 if not banned.
    pub fn remaining_ban_secs(&self, account: &str) -> u64 {
        let account = account.to_ascii_lowercase();
        let attempts = match self.attempts.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        match attempts.get(&account) {
            Some(a) => {
                let now = Instant::now();
                // Wenn das Zeitfenster abgelaufen ist, kein Rest-Ban
                if now.duration_since(a.window_start) >= Duration::from_secs(self.config.window_secs) {
                    return 0;
                }
                match a.banned_until {
                    Some(until) if now < until => until.duration_since(now).as_secs(),
                    _ => 0,
                }
            }
            None => 0,
        }
    }

    /// Returns the number of tracked accounts.
    pub fn tracked_accounts(&self) -> usize {
        match self.attempts.lock() {
            Ok(g) => g.len(),
            Err(_) => 0,
        }
    }

    /// Cleans up expired entries (call periodically).
    pub fn cleanup(&self) {
        if let Ok(mut attempts) = self.attempts.lock() {
            let now = Instant::now();
            attempts.retain(|_, attempt| {
                // Keep if banned (even if expired, we need to check)
                if attempt.banned_until.is_some() {
                    return true;
                }
                // Keep if recent activity within window
                now.duration_since(attempt.window_start) < Duration::from_secs(self.config.window_secs)
            });
        }
    }
}

/// Errors returned by the login attempt limiter.
#[derive(Debug, thiserror::Error)]
pub enum LoginLimitError {
    #[error("Account temporarily banned: try again in {remaining_secs} seconds")]
    AccountBanned { remaining_secs: u64 },
    #[error("Mutex lock poisoned: {0}")]
    LockPoisoned(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration as StdDuration;

    #[test]
    fn default_config() {
        let config = LoginAttemptConfig::default();
        assert_eq!(config.max_attempts, 10);
        assert_eq!(config.window_secs, 600);
        assert_eq!(config.ban_duration_secs, 600);
    }

    #[test]
    fn check_allows_login_when_not_banned() {
        let limiter = LoginAttemptLimiter::new();
        assert!(limiter.check("testuser").is_ok());
    }

    #[test]
    fn check_returns_ok_for_unknown_account() {
        let limiter = LoginAttemptLimiter::new();
        assert!(limiter.check("nonexistent_user").is_ok());
    }

    #[test]
    fn record_failure_increments_counter() {
        let limiter = LoginAttemptLimiter::new();
        for i in 1..=5 {
            let result = limiter.record_failure("testuser");
            assert!(result.is_ok(), "attempt {} should be ok", i);
            assert_eq!(limiter.failed_count("testuser"), i);
        }
    }

    #[test]
    fn reset_clears_failed_count() {
        let limiter = LoginAttemptLimiter::new();
        for _ in 0..5 {
            let _ = limiter.record_failure("testuser");
        }
        assert_eq!(limiter.failed_count("testuser"), 5);
        limiter.reset("testuser");
        assert_eq!(limiter.failed_count("testuser"), 0);
        assert!(!limiter.is_banned("testuser"));
    }

    #[test]
    fn max_attempts_triggers_ban() {
        let config = LoginAttemptConfig {
            max_attempts: 3,
            window_secs: 300,
            ban_duration_secs: 60,
            max_entries: 10_000,
        };
        let limiter = LoginAttemptLimiter::with_config(config);

        // 3 failures should trigger ban
        for i in 1..=3 {
            let result = limiter.record_failure("testuser");
            if i < 3 {
                assert!(result.is_ok(), "attempt {} should be ok", i);
            } else {
                assert!(result.is_err(), "attempt {} should be banned", i);
                assert!(matches!(result, Err(LoginLimitError::AccountBanned { .. })));
            }
        }

        assert!(limiter.is_banned("testuser"));
        assert!(limiter.check("testuser").is_err());
    }

    #[test]
    fn ban_expires_after_duration() {
        let config = LoginAttemptConfig {
            max_attempts: 2,
            window_secs: 300,
            ban_duration_secs: 1, // 1 second ban for testing
            max_entries: 10_000,
        };
        let limiter = LoginAttemptLimiter::with_config(config);

        // Trigger ban
        let _ = limiter.record_failure("testuser");
        let _ = limiter.record_failure("testuser");
        assert!(limiter.is_banned("testuser"));

        // Wait for ban to expire
        thread::sleep(StdDuration::from_millis(1100));
        assert!(!limiter.is_banned("testuser"));
        assert!(limiter.check("testuser").is_ok());
        // Counter should be reset after ban expiry
        assert_eq!(limiter.failed_count("testuser"), 0);
    }

    #[test]
    fn different_accounts_independent() {
        let limiter = LoginAttemptLimiter::new();
        for _ in 0..10 {
            let _ = limiter.record_failure("user_a");
        }
        // user_a should be banned
        assert!(limiter.is_banned("user_a"));
        // user_b should not be affected
        assert!(!limiter.is_banned("user_b"));
        assert!(limiter.check("user_b").is_ok());
    }

    #[test]
    fn window_expires_resets_counter() {
        let config = LoginAttemptConfig {
            max_attempts: 2,
            window_secs: 1, // 1 second window
            ban_duration_secs: 60,
            max_entries: 10_000,
        };
        let limiter = LoginAttemptLimiter::with_config(config);

        let _ = limiter.record_failure("testuser");
        let _ = limiter.record_failure("testuser");
        assert!(limiter.is_banned("testuser"));

        // Wait for window to expire
        thread::sleep(StdDuration::from_millis(1100));
        // Window expired, counter reset, no longer banned
        assert!(!limiter.is_banned("testuser"));
        assert_eq!(limiter.failed_count("testuser"), 0);
    }

    #[test]
    fn cleanup_removes_expired() {
        let config = LoginAttemptConfig {
            max_attempts: 10,
            window_secs: 1, // 1 second window
            ban_duration_secs: 60,
            max_entries: 10_000,
        };
        let limiter = LoginAttemptLimiter::with_config(config);

        let _ = limiter.record_failure("testuser");
        assert_eq!(limiter.tracked_accounts(), 1);

        thread::sleep(StdDuration::from_millis(1100));
        limiter.cleanup();
        assert_eq!(limiter.tracked_accounts(), 0);
    }
}
