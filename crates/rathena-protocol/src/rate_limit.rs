//! Rate Limiting & Flood Protection for rAthena servers.
//!
//! Provides per-IP connection tracking, packet rate limiting, and burst handling.
//!
//! # Clippy Allowances
//!
//! - `cast_possible_truncation`: Token refill calculation casts u64 to u32, bounded by capacity.
//! - `arithmetic_side_effects`: Instant arithmetic and token math are bounded by config limits.

#![allow(clippy::cast_possible_truncation, clippy::arithmetic_side_effects)]

use rathena_common::lock_mutex;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Configuration for rate limiting behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// Maximum packets per second per IP (sustained rate).
    pub max_packets_per_second: u32,
    /// Maximum burst packets allowed (token bucket capacity).
    pub burst_capacity: u32,
    /// Maximum connections per IP.
    pub max_connections_per_ip: u32,
    /// Window for connection counting (seconds).
    pub connection_window_secs: u64,
    /// Ban duration for flood violations (seconds).
    pub ban_duration_secs: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            max_packets_per_second: 100,
            burst_capacity: 200,
            max_connections_per_ip: 10,
            connection_window_secs: 60,
            ban_duration_secs: 300,
        }
    }
}

/// Per-IP rate limiter using token bucket algorithm.
#[derive(Debug)]
pub struct IpRateLimiter {
    tokens: AtomicU32,
    last_refill: Mutex<Instant>,
    capacity: u32,
    refill_rate: u32, // tokens per second
    packet_count: AtomicU64,
    violation_count: AtomicU32,
    banned_until: Mutex<Option<Instant>>,
}

impl IpRateLimiter {
    fn new(config: &RateLimitConfig) -> Self {
        Self {
            tokens: AtomicU32::new(config.burst_capacity),
            last_refill: Mutex::new(Instant::now()),
            capacity: config.burst_capacity,
            refill_rate: config.max_packets_per_second,
            packet_count: AtomicU64::new(0),
            violation_count: AtomicU32::new(0),
            banned_until: Mutex::new(None),
        }
    }

    /// Attempts to consume a token for one packet.
    /// Returns true if allowed, false if rate limited.
    fn try_consume(&self) -> bool {
        // Check if banned
        if let Ok(mut banned) = self.banned_until.lock() {
            if let Some(until) = *banned {
                if Instant::now() < until {
                    return false;
                }
                // Ban expired
                *banned = None;
            }
        }

        // Refill tokens based on elapsed time (integer arithmetic)
        let mut last_refill = lock_mutex(&self.last_refill);
        let now = Instant::now();
        let elapsed_secs = now.duration_since(*last_refill).as_secs();
        if elapsed_secs > 0 {
            let tokens_to_add = elapsed_secs
                .saturating_mul(self.refill_rate as u64)
                .min(u64::from(u32::MAX)) as u32;
            let current = self.tokens.load(Ordering::Relaxed);
            let new_tokens = current.saturating_add(tokens_to_add).min(self.capacity);
            self.tokens.store(new_tokens, Ordering::Relaxed);
            *last_refill = now;
        }
        drop(last_refill);

        // Try to consume token
        let current = self.tokens.load(Ordering::Relaxed);
        if current > 0 {
            self.tokens.fetch_sub(1, Ordering::Relaxed);
            self.packet_count.fetch_add(1, Ordering::Relaxed);
            true
        } else {
            self.violation_count.fetch_add(1, Ordering::Relaxed);
            false
        }
    }

    /// Records a violation and potentially bans the IP.
    fn record_violation(&self, ban_duration: Duration) {
        let violations = self.violation_count.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        // Ban after 3 violations
        if violations >= 3 {
            let mut banned = lock_mutex(&self.banned_until);
            *banned = Some(Instant::now() + ban_duration);
            self.violation_count.store(0, Ordering::Relaxed);
        }
    }

    /// Returns current token count.
    fn tokens_available(&self) -> u32 {
        self.tokens.load(Ordering::Relaxed)
    }

    /// Returns total packets processed.
    fn packet_count(&self) -> u64 {
        self.packet_count.load(Ordering::Relaxed)
    }

    /// Returns violation count.
    fn violations(&self) -> u32 {
        self.violation_count.load(Ordering::Relaxed)
    }

    /// Checks if currently banned.
    fn is_banned(&self) -> bool {
        if let Ok(banned) = self.banned_until.lock() {
            if let Some(until) = *banned {
                return Instant::now() < until;
            }
        }
        false
    }
}

/// Connection tracker for per-IP connection limits.
#[derive(Debug, Default)]
struct ConnectionTracker {
    /// IP -> (connection_count, window_start)
    connections: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    window_secs: u64,
    max_per_ip: u32,
}

impl ConnectionTracker {
    fn new(config: &RateLimitConfig) -> Self {
        Self {
            connections: Mutex::new(HashMap::new()),
            window_secs: config.connection_window_secs,
            max_per_ip: config.max_connections_per_ip,
        }
    }

    /// Attempts to register a new connection for the IP.
    /// Returns true if allowed, false if limit exceeded.
    fn try_connect(&self, ip: IpAddr) -> bool {
        let mut conns = lock_mutex(&self.connections);
        let now = Instant::now();
        let window = Duration::from_secs(self.window_secs);

        // Clean expired entries
        conns.retain(|_, v| now.duration_since(v.1) < window);

        let entry = conns.entry(ip).or_insert((0, now));
        if entry.0 >= self.max_per_ip {
            false
        } else {
            entry.0 = entry.0.saturating_add(1);
            true
        }
    }

    /// Releases a connection for the IP.
    fn disconnect(&self, ip: IpAddr) {
        let mut conns = lock_mutex(&self.connections);
        if let Some(entry) = conns.get_mut(&ip) {
            entry.0 = entry.0.saturating_sub(1);
            if entry.0 == 0 {
                conns.remove(&ip);
            }
        }
    }

    /// Returns current connection count for IP.
    fn count(&self, ip: IpAddr) -> u32 {
        let conns = lock_mutex(&self.connections);
        conns.get(&ip).map(|(c, _)| *c).unwrap_or(0)
    }
}

/// Global rate limiter managing per-IP limiters.
#[derive(Debug)]
pub struct RateLimiter {
    config: RateLimitConfig,
    limiters: Mutex<HashMap<IpAddr, IpRateLimiter>>,
    connections: ConnectionTracker,
}

impl RateLimiter {
    /// Creates a new rate limiter with default configuration.
    pub fn new(config: RateLimitConfig) -> Self {
        let connections = ConnectionTracker::new(&config);
        Self {
            config,
            limiters: Mutex::new(HashMap::new()),
            connections,
        }
    }

    /// Creates with default config.
    pub fn with_default_config() -> Self {
        Self::new(RateLimitConfig::default())
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::with_default_config()
    }
}

impl RateLimiter {
    /// Checks if a packet from the given IP is allowed.
    /// Returns true if allowed, false if rate limited.
    pub fn check_packet(&self, ip: IpAddr) -> bool {
        let mut limiters = lock_mutex(&self.limiters);
        let limiter = limiters.entry(ip).or_insert_with(|| IpRateLimiter::new(&self.config));

        if limiter.try_consume() {
            true
        } else {
            limiter.record_violation(Duration::from_secs(self.config.ban_duration_secs));
            false
        }
    }

    /// Registers a new connection for the IP.
    /// Returns true if allowed, false if connection limit exceeded.
    pub fn connect(&self, ip: IpAddr) -> bool {
        self.connections.try_connect(ip)
    }

    /// Releases a connection for the IP.
    pub fn disconnect(&self, ip: IpAddr) {
        self.connections.disconnect(ip);
    }

    /// Checks if an IP is currently banned.
    pub fn is_banned(&self, ip: IpAddr) -> bool {
        if let Ok(limiters) = self.limiters.lock() {
            if let Some(limiter) = limiters.get(&ip) {
                return limiter.is_banned();
            }
        }
        false
    }

    /// Returns current connection count for IP.
    pub fn connection_count(&self, ip: IpAddr) -> u32 {
        self.connections.count(ip)
    }

    /// Returns rate limiter stats for an IP.
    pub fn stats(&self, ip: IpAddr) -> Option<RateLimitStats> {
        let limiters = lock_mutex(&self.limiters);
        limiters.get(&ip).map(|limiter| RateLimitStats {
            tokens_available: limiter.tokens_available(),
            packet_count: limiter.packet_count(),
            violations: limiter.violations(),
            is_banned: limiter.is_banned(),
            connection_count: self.connections.count(ip),
        })
    }

    /// Cleans up expired entries (call periodically).
    pub fn cleanup(&self) {
        let mut limiters = lock_mutex(&self.limiters);
        let now = Instant::now();
        limiters.retain(|_, limiter| {
            // Keep if not banned or ban not expired
            if let Ok(banned) = limiter.banned_until.lock() {
                if let Some(until) = *banned {
                    return now < until;
                }
            }
            // Keep if has recent activity (tokens not full or packets processed)
            limiter.tokens_available() < limiter.capacity || limiter.packet_count() > 0
        });
    }
}

/// Statistics for a rate-limited IP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitStats {
    pub tokens_available: u32,
    pub packet_count: u64,
    pub violations: u32,
    pub is_banned: bool,
    pub connection_count: u32,
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::thread;

    #[test]
    fn default_config() {
        let config = RateLimitConfig::default();
        assert_eq!(config.max_packets_per_second, 100);
        assert_eq!(config.burst_capacity, 200);
        assert_eq!(config.max_connections_per_ip, 10);
    }

    #[test]
    fn token_bucket_allows_burst() {
        let limiter = IpRateLimiter::new(&RateLimitConfig::default());
        // Should allow up to burst_capacity packets immediately
        for _ in 0..200 {
            assert!(limiter.try_consume());
        }
        // Next should be denied
        assert!(!limiter.try_consume());
    }

    #[test]
    fn token_bucket_refills_over_time() {
        let config = RateLimitConfig {
            max_packets_per_second: 10,
            burst_capacity: 10,
            ..Default::default()
        };
        let limiter = IpRateLimiter::new(&config);

        // Exhaust tokens
        for _ in 0..10 {
            assert!(limiter.try_consume());
        }
        assert!(!limiter.try_consume());

        // Wait for refill
        thread::sleep(Duration::from_millis(1100));
        assert!(limiter.try_consume()); // Should have ~10 tokens
    }

    #[test]
    fn connection_limit_enforced() {
        let tracker = ConnectionTracker::new(&RateLimitConfig::default());
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));

        for _ in 0..10 {
            assert!(tracker.try_connect(ip));
        }
        assert!(!tracker.try_connect(ip)); // 11th connection denied

        tracker.disconnect(ip);
        assert!(tracker.try_connect(ip)); // Now allowed again
    }

    #[test]
    fn rate_limiter_integration() {
        let limiter = RateLimiter::default();
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1));

        // Connect
        assert!(limiter.connect(ip));
        assert_eq!(limiter.connection_count(ip), 1);

        // Allow burst
        for _ in 0..200 {
            assert!(limiter.check_packet(ip));
        }
        // Rate limited
        assert!(!limiter.check_packet(ip));

        // Disconnect
        limiter.disconnect(ip);
        assert_eq!(limiter.connection_count(ip), 0);
    }

    #[test]
    fn ipv6_support() {
        let limiter = RateLimiter::default();
        let ip = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1)); // ::1

        assert!(limiter.connect(ip));
        assert!(limiter.check_packet(ip));
        assert_eq!(limiter.connection_count(ip), 1);
    }

    #[test]
    fn ban_after_violations() {
        let config = RateLimitConfig {
            max_packets_per_second: 1,
            burst_capacity: 1,
            ban_duration_secs: 1,
            ..Default::default()
        };
        let limiter = RateLimiter::new(config);
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));

        assert!(limiter.connect(ip));

        // Exhaust and cause 3 violations
        assert!(limiter.check_packet(ip)); // 1st OK
        assert!(!limiter.check_packet(ip)); // violation 1
        assert!(!limiter.check_packet(ip)); // violation 2
        assert!(!limiter.check_packet(ip)); // violation 3 -> ban

        assert!(limiter.is_banned(ip));

        // Wait for ban to expire
        thread::sleep(Duration::from_millis(1100));
        assert!(!limiter.is_banned(ip));
        assert!(limiter.check_packet(ip)); // Should work again
    }

    #[test]
    fn cleanup_removes_inactive() {
        let limiter = RateLimiter::default();
        let ip = IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1));

        limiter.connect(ip);
        limiter.check_packet(ip);
        limiter.disconnect(ip);

        // Force cleanup
        limiter.cleanup();
        // Should still be there (recent activity)
        assert!(limiter.stats(ip).is_some());
    }
}
