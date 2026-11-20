//! rAthena script compiler & coroutine VM.
//! Zero unsafe_code, gas-limited execution, no UAF.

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

/// Placeholder for the script VM.
#[derive(Default)]
pub struct ScriptVm;

impl ScriptVm {
    pub fn new() -> Self {
        Self
    }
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
    fn script_vm_new() {
        let _vm = ScriptVm::new();
    }
}
