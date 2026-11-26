//! rAthena script compiler & coroutine VM.
//! Zero unsafe_code, gas-limited execution, no UAF.

#![forbid(unsafe_code)]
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
pub mod builtin_commands;
pub mod lexer;
pub mod parser;
pub mod script_coroutine;
pub mod script_host;
pub mod vm;

// Re-export key types for convenience
pub use ast::{
    BinOp, Expr, Script, ScriptError, SourcePos, Span, Stmt, SwitchCase, TopLevel, UnaryOp, VarScope, Variable,
};
pub use builtin_commands::{ArgCount, BuiltinCommand, BuiltinCommands};
pub use lexer::{Lexer, Token, TokenKind};
pub use parser::Parser;
pub use vm::{
    Bytecode, ExecResult, Instruction, Opcode, ScriptState, ScriptStateEnum, SleepData, Value, VariableScope, Vm,
    VmError, VmStack,
};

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
        let vm = Vm::new(
            Bytecode {
                code: vec![],
                local_count: 0,
                instances: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            1000,
        );
        assert_eq!(vm.gas(), 1000);
        assert_eq!(vm.gas_limit(), 1000);
        assert!(!vm.halted());
    }
}
