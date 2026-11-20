//! rAthena login server (port 6900).
//! Zero unsafe_code, strict clippy.

#![forbid(unsafe_code)]
#![deny(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    rust_2018_idioms
)]

/// Placeholder for the login server.
#[derive(Default)]
pub struct LoginServer;

impl LoginServer {
    pub fn new() -> Self {
        Self
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    tracing::info!("rathena-login starting (WP-0.1 skeleton, port 6900)");
    let _server = LoginServer::new();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::TARGET_PACKETVER;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20260219);
    }

    #[test]
    fn login_server_new() {
        let _srv = LoginServer::new();
    }
}
