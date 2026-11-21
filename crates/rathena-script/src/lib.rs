//! rAthena script compiler & coroutine VM.
//! Zero unsafe_code, gas-limited execution, no UAF.

#![cfg_attr(not(test), forbid(unsafe_code))]
#![cfg_attr(
    not(test),
    deny(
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
    )
)]

pub mod ast;
pub mod lexer;
pub mod parser;

// Re-export key types for convenience
pub use ast::{BinOp, Expr, Script, ScriptError, SourcePos, Span, Stmt, SwitchCase, UnaryOp, VarScope, Variable};
pub use lexer::{Lexer, Token, TokenKind};
pub use parser::Parser;

// Placeholder for the script VM (to be implemented in WP-10.2).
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
