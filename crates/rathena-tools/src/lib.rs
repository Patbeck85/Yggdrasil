//! rAthena CLI tools: yaml2sql, csv2yaml, mapcache, adduser.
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

/// yaml2sql CLI tool.
#[allow(dead_code)]
pub mod yaml2sql {
    pub fn run() -> Result<(), String> {
        Err("yaml2sql not yet implemented (WP-11.1)".to_string())
    }
}

/// csv2yaml CLI tool.
#[allow(dead_code)]
pub mod csv2yaml {
    pub fn run() -> Result<(), String> {
        Err("csv2yaml not yet implemented (WP-11.1)".to_string())
    }
}

/// mapcache CLI tool.
#[allow(dead_code)]
pub mod mapcache {
    pub fn run() -> Result<(), String> {
        Err("mapcache not yet implemented (WP-11.1)".to_string())
    }
}

/// adduser CLI tool.
#[allow(dead_code)]
pub mod adduser {
    pub fn run() -> Result<(), String> {
        Err("adduser not yet implemented (WP-11.1)".to_string())
    }
}

#[allow(dead_code)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    tracing::info!("rathena-tools starting (WP-0.1 skeleton)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use rathena_common::TARGET_PACKETVER;

    #[test]
    fn target_packetver_is_20260219() {
        assert_eq!(TARGET_PACKETVER, 20260219);
    }
}
