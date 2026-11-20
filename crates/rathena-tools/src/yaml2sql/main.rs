//! yaml2sql CLI tool - converts rAthena YAML DB files to SQL INSERT statements.
//! Not yet implemented (WP-11.1).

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    eprintln!("yaml2sql: not yet implemented (WP-11.1)");
    Ok(())
}
