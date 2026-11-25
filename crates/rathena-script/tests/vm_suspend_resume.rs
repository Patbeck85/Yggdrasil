//! Integration tests for VM suspend/resume (close2, sleep2) with ScriptHost.

use rathena_script::script_host::{ScriptHost, ScriptHostResult, ScriptSqlBridge};
use rathena_script::{Lexer, Parser, TopLevel, Value, Vm};
use std::collections::HashSet;

struct MockScriptHost {
    attached_rid: Option<u32>,
    riders: HashSet<u32>,
    close2_continue: bool,
    sleep2_tick: i32,
}

impl MockScriptHost {
    fn new() -> Self {
        Self {
            attached_rid: Some(7),
            riders: HashSet::from([7]),
            close2_continue: true,
            sleep2_tick: 1000,
        }
    }
    fn with_riders(mut self, riders: Vec<u32>) -> Self {
        self.riders = riders.into_iter().collect();
        self
    }
    fn with_close2_continue(mut self, cont: bool) -> Self {
        self.close2_continue = cont;
        self
    }
    fn with_sleep2_tick(mut self, tick: i32) -> Self {
        self.sleep2_tick = tick;
        self
    }
}

impl ScriptHost for MockScriptHost {
    fn attached_rid(&self) -> Option<u32> {
        self.attached_rid
    }
    fn rider_exists(&self, rid: u32) -> bool {
        self.riders.contains(&rid)
    }
    fn show_mes(&mut self, _msg: &str) -> ScriptHostResult<Option<u32>> {
        Ok(None)
    }
    fn show_next(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }
    fn show_close(&mut self) -> ScriptHostResult<bool> {
        Ok(true)
    }
    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        Ok(self.close2_continue)
    }
    fn show_menu(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_select(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_prompt(&mut self, _msg: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn show_input(&mut self, _var_name: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn request_sleep2(&mut self, _ms: u32) -> ScriptHostResult<i32> {
        Ok(self.sleep2_tick)
    }
    fn show_progressbar(&mut self, _msg: &str, _ms: u32) -> ScriptHostResult<()> {
        Ok(())
    }
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge {
        unimplemented!()
    }
}

#[test]
fn test_close2_continues_server_side() {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 1000);
    vm.set_script_host(Box::new(MockScriptHost::new().with_close2_continue(true)));

    let builtins = rathena_script::BuiltinCommands::new();
    let result = vm.call_builtin(&builtins, "close2", vec![]);
    assert!(result.is_ok());
    assert_eq!(vm.state().state, rathena_script::vm::ScriptStateEnum::Stop);
    assert!(!vm.halted());
}

#[test]
fn test_close2_ends_script() {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 1000);
    vm.set_script_host(Box::new(MockScriptHost::new().with_close2_continue(false)));

    let builtins = rathena_script::BuiltinCommands::new();
    let result = vm.call_builtin(&builtins, "close2", vec![]);
    assert!(result.is_ok());
    assert_eq!(vm.state().state, rathena_script::vm::ScriptStateEnum::Close);
}

#[test]
fn test_sleep2_sets_stop_state() {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 1000);
    vm.set_script_host(Box::new(MockScriptHost::new()));

    let builtins = rathena_script::BuiltinCommands::new();
    let result = vm.call_builtin(&builtins, "sleep2", vec![Value::Int(5000)]);
    assert!(result.is_ok());
    assert_eq!(vm.state().state, rathena_script::vm::ScriptStateEnum::Stop);
    assert_eq!(vm.state().sleep.tick, 1000);
    assert!(!vm.halted());
}

#[test]
fn test_sleep2_rider_disconnected_after_wakeup() {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 1000);
    vm.set_script_host(Box::new(
        MockScriptHost::new().with_riders(vec![]).with_sleep2_tick(5000),
    ));

    let builtins = rathena_script::BuiltinCommands::new();
    let result = vm.call_builtin(&builtins, "sleep2", vec![Value::Int(5000)]);
    assert!(result.is_ok());
    assert_eq!(vm.state().state, rathena_script::vm::ScriptStateEnum::Stop);
    assert_eq!(vm.state().sleep.tick, 5000);

    let host = vm.script_host_mut().unwrap();
    assert_eq!(host.attached_rid(), Some(7));
    assert!(!host.rider_exists(7));
}

#[test]
fn test_sleep2_rider_still_alive() {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 1000);
    vm.set_script_host(Box::new(
        MockScriptHost::new().with_riders(vec![7]).with_sleep2_tick(5000),
    ));

    let builtins = rathena_script::BuiltinCommands::new();
    let result = vm.call_builtin(&builtins, "sleep2", vec![Value::Int(5000)]);
    assert!(result.is_ok());
    assert_eq!(vm.state().state, rathena_script::vm::ScriptStateEnum::Stop);

    let host = vm.script_host_mut().unwrap();
    assert!(host.rider_exists(7));
}

// ---- Gas limit test: while(1) {} must exhaust gas ----

#[test]
fn test_vm_gas_exhausted_infinite_loop() {
    use rathena_script::vm::{Instruction, Opcode};
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![
            Instruction {
                op: Opcode::Int,
                operand: 1,
                span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 1,
                span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Pos,
                operand: 0,
                span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
            },
        ],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 5);
    let result = vm.run();
    assert!(matches!(
        result,
        rathena_script::vm::ExecResult::Error(rathena_script::vm::VmError::GasExhausted { .. })
    ));
    assert!(vm.halted());
}
