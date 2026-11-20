//! rAthena database layer: SQLx, YAML-DB loader, mapcache.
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

/// Placeholder for database connection pool initialization.
pub async fn init_pool(_database_url: &str) -> Result<(), String> {
    Err("DB pool not yet implemented (WP-2.1)".to_string())
}

#[cfg(test)]
mod tests {
    use rathena_common::TARGET_PACKETVER;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20260219);
    }
}
