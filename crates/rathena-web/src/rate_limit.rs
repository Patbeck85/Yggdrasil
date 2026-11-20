//! Rate limiting middleware for the web service.
//! Per-IP rate limiting with configurable burst and per-minute limits.

use axum::extract::Request;
use axum::response::Response;
use http::StatusCode;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tower::Layer;

/// Rate limit configuration
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// Max requests per time window
    pub max_requests: u32,
    /// Time window duration in seconds
    pub window_secs: u64,
    /// Burst allowance (extra requests allowed beyond max)
    pub burst: u32,
}

/// Rate limit middleware
#[derive(Clone, Debug)]
pub struct RateLimitMiddleware {
    config: RateLimitConfig,
    clients: Arc<Mutex<HashMap<SocketAddr, RateLimitClient>>>,
}

/// Per-client rate limit state
#[derive(Debug, Clone)]
struct RateLimitClient {
    requests: Vec<Instant>,
    #[allow(dead_code)]
    last_cleanup: Instant,
}

impl RateLimitClient {
    fn new() -> Self {
        Self {
            requests: Vec::new(),
            last_cleanup: Instant::now(),
        }
    }

    /// Check if a request is allowed and record it
    fn check_and_record(&mut self, config: &RateLimitConfig, now: Instant) -> bool {
        // Clean up old entries outside the window
        let window = Duration::from_secs(config.window_secs);
        self.requests.retain(|t| now.duration_since(*t) < window);

        // Check if we're at the limit
        let limit = config.max_requests.saturating_add(config.burst);
        if self.requests.len() >= limit as usize {
            return false;
        }

        // Record the request
        self.requests.push(now);
        true
    }

    /// Get remaining requests
    fn remaining(&self, config: &RateLimitConfig, now: Instant) -> u32 {
        let window = Duration::from_secs(config.window_secs);
        let valid_count = self
            .requests
            .iter()
            .filter(|t| now.duration_since(**t) < window)
            .count();
        let limit = config.max_requests.saturating_add(config.burst);
        if valid_count >= limit as usize {
            0
        } else {
            limit.saturating_sub(u32::try_from(valid_count).unwrap_or(0))
        }
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            max_requests: 60,
            window_secs: 60,
            burst: 10,
        }
    }
}

impl RateLimitMiddleware {
    /// Create a new RateLimitMiddleware
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            clients: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl<S> Layer<S> for RateLimitMiddleware {
    type Service = RateLimitService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitService {
            inner,
            config: self.config.clone(),
            clients: self.clients.clone(),
        }
    }
}

/// Rate limit service wrapper
#[derive(Clone)]
pub struct RateLimitService<S> {
    inner: S,
    config: RateLimitConfig,
    clients: Arc<Mutex<HashMap<SocketAddr, RateLimitClient>>>,
}

impl<S> tower::Service<Request> for RateLimitService<S>
where
    S: tower::Service<Request, Response = Response> + Clone + Send + 'static,
    S::Future: Send,
{
    type Response = Response;
    type Error = S::Error;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let config = self.config.clone();
        let clients = self.clients.clone();
        let mut inner = self.inner.clone();

        let client_ip = req
            .extensions()
            .get::<SocketAddr>()
            .copied()
            .unwrap_or(SocketAddr::from(([127, 0, 0, 1], 0)));

        Box::pin(async move {
            let mut clients = clients.lock().await;
            let client = clients.entry(client_ip).or_insert_with(RateLimitClient::new);
            let now = Instant::now();

            if !client.check_and_record(&config, now) {
                let remaining = client.remaining(&config, now);
                drop(clients);

                let body = serde_json::to_string(&serde_json::json!({
                    "error": "Rate limit exceeded",
                    "remaining": remaining,
                    "retry_after": config.window_secs
                }))
                .unwrap_or_else(|_| "{}".to_string());
                let response = Response::builder()
                    .status(StatusCode::TOO_MANY_REQUESTS)
                    .header("content-type", "application/json")
                    .header("retry-after", config.window_secs.to_string())
                    .body(body.into())
                    .unwrap_or_else(|_| {
                        Response::builder()
                            .status(StatusCode::INTERNAL_SERVER_ERROR)
                            .body("Internal error".into())
                            .unwrap_or_default()
                    });
                return Ok(response);
            }
            drop(clients);

            inner.call(req).await
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limit_config_default() {
        let config = RateLimitConfig::default();
        assert_eq!(config.max_requests, 60);
        assert_eq!(config.window_secs, 60);
        assert_eq!(config.burst, 10);
    }

    #[test]
    fn test_client_check_and_record() {
        let mut client = RateLimitClient::new();
        let config = RateLimitConfig {
            max_requests: 3,
            window_secs: 60,
            burst: 0,
        };
        let now = Instant::now();

        // First 3 requests should be allowed
        assert!(client.check_and_record(&config, now));
        assert!(client.check_and_record(&config, now));
        assert!(client.check_and_record(&config, now));

        // 4th should be rejected
        assert!(!client.check_and_record(&config, now));
    }

    #[test]
    fn test_client_remaining() {
        let mut client = RateLimitClient::new();
        let config = RateLimitConfig {
            max_requests: 5,
            window_secs: 60,
            burst: 0,
        };
        let now = Instant::now();

        assert_eq!(client.remaining(&config, now), 5);

        client.check_and_record(&config, now);
        assert_eq!(client.remaining(&config, now), 4);

        client.check_and_record(&config, now);
        client.check_and_record(&config, now);
        assert_eq!(client.remaining(&config, now), 2);
    }

    #[test]
    fn test_client_window_expiry() {
        let mut client = RateLimitClient::new();
        let config = RateLimitConfig {
            max_requests: 1,
            window_secs: 1,
            burst: 0,
        };
        let now = Instant::now();

        assert!(client.check_and_record(&config, now));
        assert!(!client.check_and_record(&config, now));

        // Advance time past the window
        let later = now + Duration::from_secs(2);
        assert!(client.check_and_record(&config, later));
    }
}
