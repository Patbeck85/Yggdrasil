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

// ============================================================================
// Phase D: Fuzz-Harness für rathena-script (WP-14.14)
// Zufälliger/manipulierter Bytecode darf die VM nicht zum Panic bringen;
// das Gas-Limit muss Erschöpfung sicher erzwingen (keine Endlosschleife).
// ============================================================================
#[cfg(test)]
mod fuzz_tests {
    use super::*;

    fn make_bytecode(ops: Vec<(Opcode, i64)>) -> Bytecode {
        Bytecode {
            code: ops
                .into_iter()
                .map(|(op, operand)| Instruction {
                    op,
                    operand,
                    span: Span::point(SourcePos { line: 1, column: 1 }),
                })
                .collect(),
            local_count: 0,
            instances: 0,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        }
    }

    /// Deterministischer Fuzz-Test: Verschiedene Bytecode-Muster dürfen die VM nicht zum Panic bringen.
    #[test]
    fn fuzz_vm_edge_cases_no_panic() {
        let opcodes = [
            Opcode::Nop,
            Opcode::Pos,
            Opcode::Int,
            Opcode::Str,
            Opcode::ConstStr,
            Opcode::Arg,
            Opcode::Name,
            Opcode::Eol,
            Opcode::RetInfo,
            Opcode::Func,
            Opcode::UserFunc,
            Opcode::UserFuncPos,
            Opcode::Ref,
            Opcode::Op3,
            Opcode::LOr,
            Opcode::LAnd,
            Opcode::Le,
            Opcode::Lt,
            Opcode::Ge,
            Opcode::Gt,
            Opcode::Eq,
            Opcode::Ne,
            Opcode::Xor,
            Opcode::Or,
            Opcode::And,
            Opcode::Add,
            Opcode::Sub,
            Opcode::Mul,
            Opcode::Div,
            Opcode::Mod,
            Opcode::Neg,
            Opcode::LNot,
            Opcode::Not,
            Opcode::RShift,
            Opcode::LShift,
            Opcode::AddPost,
            Opcode::SubPost,
            Opcode::AddPre,
            Opcode::SubPre,
        ];

        // Muster 1: Alle Opcodes nacheinander
        let all_ops: Vec<(Opcode, i64)> = opcodes
            .iter()
            .copied()
            .enumerate()
            .map(|(i, op)| (op, i as i64))
            .collect();
        let mut vm = Vm::new(make_bytecode(all_ops), 10000);
        let _ = vm.run();

        // Muster 2: Nur Nops (viele)
        let nop_ops: Vec<(Opcode, i64)> = (0..100).map(|_| (Opcode::Nop, 0)).collect();
        let mut vm = Vm::new(make_bytecode(nop_ops), 10000);
        let _ = vm.run();

        // Muster 3: Schleifen-ähnliche Sprünge (Op3, LOr, LAnd)
        let jump_ops: Vec<(Opcode, i64)> = vec![
            (Opcode::Op3, 1),
            (Opcode::LOr, 2),
            (Opcode::LAnd, 3),
            (Opcode::Eq, 0),
            (Opcode::Int, 42),
        ];
        let mut vm = Vm::new(make_bytecode(jump_ops), 10000);
        let _ = vm.run();

        // Muster 4: Division durch Null (Mod/Div mit 0)
        let div_ops: Vec<(Opcode, i64)> = vec![
            (Opcode::Int, 10),
            (Opcode::Int, 0),
            (Opcode::Div, 0),
            (Opcode::Int, 5),
            (Opcode::Int, 0),
            (Opcode::Mod, 0),
        ];
        let mut vm = Vm::new(make_bytecode(div_ops), 10000);
        let _ = vm.run();
    }

    /// Gas-Limit muss Erschöpfung sicher erzwingen (keine Endlosschleife).
    #[test]
    fn fuzz_vm_gas_exhaustion_no_panic() {
        let endless_ops: Vec<(Opcode, i64)> = (0..10).map(|_| (Opcode::Nop, 0)).collect();
        let mut vm = Vm::new(make_bytecode(endless_ops), 5);
        let result = vm.run();
        assert!(
            matches!(result, ExecResult::Error(_)) || vm.halted(),
            "VM must halt due to gas exhaustion, got {:?}, gas={}",
            result,
            vm.gas()
        );
        assert_eq!(vm.gas(), 0, "gas must be fully exhausted");
    }

    /// Leerer Bytecode muss sofort beenden.
    #[test]
    fn fuzz_vm_empty_bytecode() {
        let mut vm = Vm::new(make_bytecode(vec![]), 1000);
        let result = vm.run();
        assert_eq!(result, ExecResult::Finished);
        assert!(vm.halted());
    }
}
