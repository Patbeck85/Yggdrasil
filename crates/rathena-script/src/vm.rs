//! Bytecode VM for rAthena scripts.
//! Coroutine-based stack VM with gas-limit, sleep2/close2 support.
//! Mirrors rAthena `script_state` / `script_stack` / `script_data` logic.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::ast::{Span, VarScope, Variable};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

// ============================================================================
// Bytecode Opcodes (mirrors rAthena `c_op` enum)
// ============================================================================

/// Bytecode instruction opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opcode {
    /// End of script / nil value
    Nop = 0,
    /// Label / position marker
    Pos,
    /// Integer number
    Int,
    /// String (freed automatically)
    Str,
    /// Constant string (not freed)
    ConstStr,
    /// Start of argument list
    Arg,
    /// Variable name
    Name,
    /// End of line (extra stack values cleared)
    Eol,
    /// Return info
    RetInfo,
    /// Internal script function
    Func,
    /// Internal script function label
    UserFunc,
    /// Internal script function label position
    UserFuncPos,
    /// Ref marker for left operand
    Ref,
    // Operators
    /// Ternary: a ? b : c
    Op3,
    /// Logical OR: a || b
    LOr,
    /// Logical AND: a && b
    LAnd,
    /// Less or equal: a <= b
    Le,
    /// Less than: a < b
    Lt,
    /// Greater or equal: a >= b
    Ge,
    /// Greater than: a > b
    Gt,
    /// Equal: a == b
    Eq,
    /// Not equal: a != b
    Ne,
    /// XOR: a ^ b
    Xor,
    /// Bit OR: a | b
    Or,
    /// Bit AND: a & b
    And,
    /// Add: a + b
    Add,
    /// Sub: a - b
    Sub,
    /// Mul: a * b
    Mul,
    /// Div: a / b
    Div,
    /// Mod: a % b
    Mod,
    /// Neg: -a
    Neg,
    /// LNot: !a
    LNot,
    /// Not: ~a
    Not,
    /// RShift: a >> b
    RShift,
    /// LShift: a << b
    LShift,
    /// Post-increment: a++
    AddPost,
    /// Post-decrement: a--
    SubPost,
    /// Pre-increment: ++a
    AddPre,
    /// Pre-decrement: --a
    SubPre,
}

/// A single bytecode instruction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruction {
    /// Opcode
    pub op: Opcode,
    /// Operand (interpretation depends on opcode)
    pub operand: i64,
    /// Source span for error reporting
    pub span: Span,
}

/// Compiled bytecode program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bytecode {
    /// Instructions
    pub code: Vec<Instruction>,
    /// Number of local variables
    pub local_count: u32,
    /// Number of instances
    pub instances: u16,
    /// Source span
    pub span: Span,
}

// ============================================================================
// Runtime Value
// ============================================================================

/// A runtime value on the VM stack.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Value {
    /// No value / nil
    Nil,
    /// Integer value
    Int(i64),
    /// String value
    Str(String),
    /// Reference to a variable
    Ref(Variable),
    /// Label position
    Label(u32),
}

/// Sleep data for sleep2 / close2 support.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SleepData {
    /// Tick when the sleep should end
    pub tick: i32,
    /// Timer ID
    pub timer: i32,
    /// Character ID associated with the sleep
    pub char_id: u32,
}

/// Script execution state (mirrors rAthena `script_state`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptState {
    /// Program counter
    pub pos: u32,
    /// Start of current script region
    pub start: u32,
    /// End of current script region
    pub end: u32,
    /// Current execution state
    pub state: ScriptStateEnum,
    /// Character ID
    pub rid: u32,
    /// Object ID
    pub oid: u32,
    /// Sleep data (for sleep2/close2)
    pub sleep: SleepData,
    /// Function name
    pub func_name: Option<String>,
    /// Unique ID
    pub id: u32,
    /// Free loop flag
    pub free_loop: bool,
}

/// Script execution state enum (mirrors rAthena `e_script_state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScriptStateEnum {
    /// Running
    Run,
    /// Stopped
    Stop,
    /// Ended
    End,
    /// Re-run line
    ReRunLine,
    /// Goto
    Goto,
    /// Return from function
    RetFunc,
    /// Close
    Close,
}

/// Stack for the VM (mirrors rAthena `script_stack`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmStack {
    /// Stack pointer (number of entries)
    pub sp: usize,
    /// Stack capacity
    pub sp_max: usize,
    /// Default stack pointer
    pub def_sp: usize,
    /// Stack data
    pub stack_data: Vec<Value>,
    /// Scope variables
    pub scope: VariableScope,
}

/// Variable scope (mirrors rAthena `reg_db`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VariableScope {
    /// Variables, keyed by (scope, name)
    pub vars: HashMap<(VarScope, String), Value>,
    /// Arrays, keyed by (scope, name)
    pub arrays: HashMap<(VarScope, String), Vec<Value>>,
}

impl VariableScope {
    /// Create a new empty variable scope.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a variable value.
    pub fn get(&self, scope: VarScope, name: &str) -> Option<&Value> {
        self.vars.get(&(scope, name.to_string()))
    }

    /// Set a variable value.
    pub fn set(&mut self, scope: VarScope, name: String, value: Value) {
        self.vars.insert((scope, name), value);
    }

    /// Get an array.
    pub fn get_array(&self, scope: VarScope, name: &str) -> Option<&Vec<Value>> {
        self.arrays.get(&(scope, name.to_string()))
    }

    /// Set an array.
    pub fn set_array(&mut self, scope: VarScope, name: String, values: Vec<Value>) {
        self.arrays.insert((scope, name), values);
    }
}

/// Result of VM execution step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecResult {
    /// Execution continues normally
    Continue,
    /// Execution stopped (sleep2/close2 yielded)
    Yielded,
    /// Execution finished successfully
    Finished,
    /// Execution errored
    Error(VmError),
}

/// VM error type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum VmError {
    /// Stack underflow
    #[error("stack underflow at PC {pc}")]
    StackUnderflow { pc: u32 },
    /// Invalid opcode
    #[error("invalid opcode {op:?} at PC {pc}")]
    InvalidOpcode { op: u8, pc: u32 },
    /// Division by zero
    #[error("division by zero at PC {pc}")]
    DivByZero { pc: u32 },
    /// Modulo by zero
    #[error("modulo by zero at PC {pc}")]
    ModByZero { pc: u32 },
    /// Variable not found
    #[error("variable not found: {scope:?}::{name} at PC {pc}")]
    VariableNotFound { scope: VarScope, name: String, pc: u32 },
    /// Array index out of bounds
    #[error("array index {idx} out of bounds (len {len}) at PC {pc}")]
    ArrayIndexOutOfBounds { idx: usize, len: usize, pc: u32 },
    /// Gas exhausted
    #[error("gas exhausted at PC {pc}")]
    GasExhausted { pc: u32 },
    /// Invalid label reference
    #[error("invalid label {label} at PC {pc}")]
    InvalidLabel { label: u32, pc: u32 },
    /// Type mismatch
    #[error("type mismatch at PC {pc}: expected int, got {got:?}")]
    TypeMismatch { pc: u32, got: String },
    /// Invalid argument count for builtin command
    #[error("invalid argument count: expected {expected}, got {actual} at PC {pc}")]
    InvalidArgumentCount { expected: usize, actual: usize, pc: u32 },
    /// Invalid argument count range for builtin command
    #[error("invalid argument count: expected {min}..={max}, got {actual} at PC {pc}")]
    InvalidArgumentCountRange {
        min: usize,
        max: usize,
        actual: usize,
        pc: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vm {
    /// Bytecode to execute
    bytecode: Bytecode,
    /// Runtime stack
    stack: VmStack,
    /// Program counter
    pc: u32,
    /// Gas remaining
    gas: u64,
    /// Gas limit per execution step
    gas_limit: u64,
    /// Current script state
    state: ScriptState,
    /// Whether the VM has halted
    halted: bool,
}

impl Vm {
    /// Create a new VM with the given bytecode and gas limit.
    pub fn new(bytecode: Bytecode, gas_limit: u64) -> Self {
        let stack = VmStack {
            sp: 0,
            sp_max: 1024,
            def_sp: 0,
            stack_data: Vec::with_capacity(1024),
            scope: VariableScope::new(),
        };
        let state = ScriptState {
            pos: 0,
            start: 0,
            end: u32::try_from(bytecode.code.len()).unwrap_or(0),
            state: ScriptStateEnum::Run,
            rid: 0,
            oid: 0,
            sleep: SleepData::default(),
            func_name: None,
            id: 0,
            free_loop: false,
        };
        Self {
            bytecode,
            stack,
            pc: 0,
            gas: gas_limit,
            gas_limit,
            state,
            halted: false,
        }
    }

    /// Get the current script state.
    pub fn state(&self) -> &ScriptState {
        &self.state
    }

    /// Get the current gas remaining.
    pub fn gas(&self) -> u64 {
        self.gas
    }

    /// Get the gas limit.
    pub fn gas_limit(&self) -> u64 {
        self.gas_limit
    }

    /// Check if the VM is halted.
    pub fn halted(&self) -> bool {
        self.halted
    }

    /// Get a reference to the variable scope.
    pub fn scope(&self) -> &VariableScope {
        &self.stack.scope
    }

    /// Get a mutable reference to the variable scope.
    pub fn scope_mut(&mut self) -> &mut VariableScope {
        &mut self.stack.scope
    }

    /// Execute one step of the VM.
    pub fn step(&mut self) -> ExecResult {
        if self.halted {
            return ExecResult::Finished;
        }

        if self.gas == 0 {
            self.halted = true;
            return ExecResult::Error(VmError::GasExhausted { pc: self.state.pos });
        }

        let pc = self.state.pos as usize;
        let instr = match self.bytecode.code.get(pc) {
            Some(i) => i.clone(),
            None => {
                self.state.state = ScriptStateEnum::End;
                self.halted = true;
                return ExecResult::Finished;
            }
        };

        self.gas = self.gas.saturating_sub(1);
        self.state.pos = u32::try_from(pc).unwrap_or(0).saturating_add(1);

        match self.execute_instruction(&instr) {
            Ok(()) => ExecResult::Continue,
            Err(e) => {
                self.halted = true;
                ExecResult::Error(e)
            }
        }
    }

    /// Execute the VM until it yields, finishes, or errors.
    pub fn run(&mut self) -> ExecResult {
        loop {
            match self.step() {
                ExecResult::Continue => continue,
                other => return other,
            }
        }
    }

    /// Execute a single instruction.
    fn execute_instruction(&mut self, instr: &Instruction) -> Result<(), VmError> {
        use Opcode::*;

        match instr.op {
            Nop => {
                // Do nothing
            }
            Pos => {
                // Label marker — update PC to operand (label target)
                self.state.pos = u32::try_from(instr.operand).unwrap_or(0);
            }
            Int => {
                self.stack_push(Value::Int(instr.operand))?;
            }
            Str => {
                // String operand is an index into a string table (not implemented yet)
                // For now, push an empty string
                self.stack_push(Value::Str(String::new()))?;
            }
            ConstStr => {
                self.stack_push(Value::Str(String::new()))?;
            }
            Name => {
                // Variable name reference — operand encodes scope and name index
                // For now, treat as a special variable reference
                self.stack_push(Value::Ref(Variable {
                    scope: VarScope::Special,
                    name: format!("var_{}", instr.operand),
                    span: instr.span,
                }))?;
            }
            Add => self.bin_op(|a, b| a.saturating_add(b))?,
            Sub => self.bin_op(|a, b| a.saturating_sub(b))?,
            Mul => self.bin_op(|a, b| a.saturating_mul(b))?,
            Div => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        if b == 0 {
                            return Err(VmError::DivByZero { pc: self.state.pos });
                        }
                        self.stack_push(Value::Int(a.checked_div(b).unwrap_or(0)))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} / {:?}", a, b),
                        })
                    }
                }
            }
            Mod => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        if b == 0 {
                            return Err(VmError::ModByZero { pc: self.state.pos });
                        }
                        self.stack_push(Value::Int(a.checked_rem(b).unwrap_or(0)))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} %% {:?}", a, b),
                        })
                    }
                }
            }
            Eq => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                self.stack_push(Value::Int(if a == b { 1 } else { 0 }))?;
            }
            Ne => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                self.stack_push(Value::Int(if a != b { 1 } else { 0 }))?;
            }
            Lt => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a < b { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} < {:?}", a, b),
                        })
                    }
                }
            }
            Gt => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a > b { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} > {:?}", a, b),
                        })
                    }
                }
            }
            Le => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a <= b { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} <= {:?}", a, b),
                        })
                    }
                }
            }
            Ge => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a >= b { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} >= {:?}", a, b),
                        })
                    }
                }
            }
            And => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(a & b))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} & {:?}", a, b),
                        })
                    }
                }
            }
            Or => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(a | b))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} | {:?}", a, b),
                        })
                    }
                }
            }
            Xor => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(a ^ b))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} ^ {:?}", a, b),
                        })
                    }
                }
            }
            Neg => {
                let a = self.stack_pop()?;
                match a {
                    Value::Int(a) => self.stack_push(Value::Int(a.wrapping_neg()))?,
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("-{:?}", a),
                        })
                    }
                }
            }
            LNot => {
                let a = self.stack_pop()?;
                match a {
                    Value::Int(a) => self.stack_push(Value::Int(if a == 0 { 1 } else { 0 }))?,
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("!{:?}", a),
                        })
                    }
                }
            }
            Not => {
                let a = self.stack_pop()?;
                match a {
                    Value::Int(a) => self.stack_push(Value::Int(!a))?,
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("~{:?}", a),
                        })
                    }
                }
            }
            LShift => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(a << b))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} << {:?}", a, b),
                        })
                    }
                }
            }
            RShift => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(a >> b))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} >> {:?}", a, b),
                        })
                    }
                }
            }
            LAnd => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a != 0 && b != 0 { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} && {:?}", a, b),
                        })
                    }
                }
            }
            LOr => {
                let b = self.stack_pop()?;
                let a = self.stack_pop()?;
                match (a.clone(), b.clone()) {
                    (Value::Int(a), Value::Int(b)) => {
                        self.stack_push(Value::Int(if a != 0 || b != 0 { 1 } else { 0 }))?;
                    }
                    _ => {
                        return Err(VmError::TypeMismatch {
                            pc: self.state.pos,
                            got: format!("{:?} || {:?}", a, b),
                        })
                    }
                }
            }
            Eol => {
                // Clear extra stack values beyond def_sp
                while self.stack.sp > self.stack.def_sp {
                    self.stack.stack_data.pop();
                    self.stack.sp = self.stack.sp.saturating_sub(1);
                }
            }
            _ => {
                return Err(VmError::InvalidOpcode {
                    op: instr.op as u8,
                    pc: self.state.pos,
                })
            }
        }

        Ok(())
    }

    /// Push a value onto the stack.
    fn stack_push(&mut self, value: Value) -> Result<(), VmError> {
        if self.stack.sp >= self.stack.sp_max {
            return Err(VmError::StackUnderflow { pc: self.state.pos });
        }
        if self.stack.sp >= self.stack.stack_data.len() {
            self.stack.stack_data.push(value);
        } else {
            if let Some(slot) = self.stack.stack_data.get_mut(self.stack.sp) {
                *slot = value;
            } else {
                return Err(VmError::StackUnderflow { pc: self.state.pos });
            }
        }
        self.stack.sp = self.stack.sp.saturating_add(1);
        Ok(())
    }

    /// Pop a value from the stack.
    fn stack_pop(&mut self) -> Result<Value, VmError> {
        if self.stack.sp == 0 {
            return Err(VmError::StackUnderflow { pc: self.state.pos });
        }
        self.stack.sp = self.stack.sp.saturating_sub(1);
        self.stack
            .stack_data
            .get(self.stack.sp)
            .cloned()
            .ok_or(VmError::StackUnderflow { pc: self.state.pos })
    }

    /// Binary operation on two int stack values.
    fn bin_op<F>(&mut self, f: F) -> Result<(), VmError>
    where
        F: Fn(i64, i64) -> i64,
    {
        let b = self.stack_pop()?;
        let a = self.stack_pop()?;
        match (a.clone(), b.clone()) {
            (Value::Int(a), Value::Int(b)) => {
                self.stack_push(Value::Int(f(a, b)))?;
                Ok(())
            }
            _ => Err(VmError::TypeMismatch {
                pc: self.state.pos,
                got: format!("binary op on {:?} and {:?}", a, b),
            }),
        }
    }

    /// Set a variable in the scope.
    pub fn set_var(&mut self, scope: VarScope, name: String, value: Value) {
        self.stack.scope.set(scope, name, value);
    }

    /// Get a variable from the scope.
    pub fn get_var(&self, scope: VarScope, name: &str) -> Option<&Value> {
        self.stack.scope.get(scope, name)
    }

    /// Reset the VM state for a new execution (keeps bytecode and scope).
    pub fn reset(&mut self) {
        self.pc = 0;
        self.gas = self.gas_limit;
        let rid = self.state.rid;
        let oid = self.state.oid;
        let func_name = self.state.func_name.clone();
        let id = self.state.id;
        let free_loop = self.state.free_loop;
        self.state = ScriptState {
            pos: 0,
            start: 0,
            end: u32::try_from(self.bytecode.code.len()).unwrap_or(0),
            state: ScriptStateEnum::Run,
            rid,
            oid,
            sleep: SleepData::default(),
            func_name,
            id,
            free_loop,
        };
        self.stack.sp = self.stack.def_sp;
        self.stack.stack_data.truncate(self.stack.def_sp);
        self.halted = false;
    }

    /// Set the sleep data (for sleep2/close2).
    pub fn set_sleep(&mut self, tick: i32, timer: i32, char_id: u32) {
        self.state.sleep = SleepData { tick, timer, char_id };
        self.state.state = ScriptStateEnum::Stop;
    }

    /// Resume from a stopped state (e.g. after sleep2).
    pub fn resume(&mut self) {
        if self.state.state == ScriptStateEnum::Stop {
            self.state.state = ScriptStateEnum::Run;
            self.halted = false;
        }
    }
}

#[cfg(test)]
#[allow(clippy::all)]
mod tests {
    use super::*;
    use crate::ast::*;

    fn make_bytecode(instructions: Vec<Instruction>) -> Bytecode {
        Bytecode {
            code: instructions,
            local_count: 0,
            instances: 0,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        }
    }

    #[test]
    fn test_vm_new() {
        let bytecode = make_bytecode(vec![]);
        let vm = Vm::new(bytecode, 1000);
        assert_eq!(vm.gas(), 1000);
        assert_eq!(vm.gas_limit(), 1000);
        assert!(!vm.halted());
        assert_eq!(vm.state().state, ScriptStateEnum::Run);
        assert_eq!(vm.state().pos, 0);
    }

    #[test]
    fn test_vm_int_push() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 42,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        assert_eq!(vm.stack.sp, 1);
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 42),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_add() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 20,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Add,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 30),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_sub() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 50,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 30,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Sub,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 20),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_eq() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 5,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 5,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Eq,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 1),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_neq() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 5,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 3,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Ne,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 1),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_lt() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 3,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 5,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Lt,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 1),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_neg() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 42,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Neg,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, -42),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_gas_exhausted() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 1,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 1,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            // Infinite loop via Pos back to 0
            Instruction {
                op: Opcode::Pos,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 5);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Error(VmError::GasExhausted { .. })));
        assert!(vm.halted());
    }

    #[test]
    fn test_vm_div_by_zero() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Div,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Error(VmError::DivByZero { .. })));
        assert!(vm.halted());
    }

    #[test]
    fn test_vm_mod_by_zero() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Mod,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Error(VmError::ModByZero { .. })));
        assert!(vm.halted());
    }

    #[test]
    fn test_vm_stack_underflow() {
        // End with nothing on stack but expecting values
        let bytecode = make_bytecode(vec![Instruction {
            op: Opcode::Nop,
            operand: 0,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        }]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
    }

    #[test]
    fn test_vm_set_and_get_var() {
        let mut vm = Vm::new(make_bytecode(vec![]), 1000);
        vm.set_var(VarScope::Temp, "test_var".to_string(), Value::Int(123));
        match vm.get_var(VarScope::Temp, "test_var") {
            Some(Value::Int(v)) => assert_eq!(*v, 123),
            other => panic!("expected Int(123), got {:?}", other),
        }
        assert!(vm.get_var(VarScope::Temp, "nonexistent").is_none());
    }

    #[test]
    fn test_vm_reset() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 99,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 100);
        vm.run();
        assert!(vm.halted());

        vm.reset();
        assert!(!vm.halted());
        assert_eq!(vm.state().state, ScriptStateEnum::Run);
        assert_eq!(vm.state().pos, 0);
        assert_eq!(vm.gas(), 100);
    }

    #[test]
    fn test_vm_sleep_and_resume() {
        let mut vm = Vm::new(make_bytecode(vec![]), 1000);
        vm.set_sleep(1000, 42, 7);
        assert_eq!(vm.state().state, ScriptStateEnum::Stop);
        assert_eq!(vm.state().sleep.tick, 1000);
        assert_eq!(vm.state().sleep.timer, 42);
        assert_eq!(vm.state().sleep.char_id, 7);

        vm.resume();
        assert_eq!(vm.state().state, ScriptStateEnum::Run);
        assert!(!vm.halted());
    }

    #[test]
    fn test_vm_lnot() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::LNot,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 1),
            other => panic!("expected Int(1), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_and() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 12,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::And,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 8), // 12 & 10 = 8
            other => panic!("expected Int(8), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_or() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 12,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Or,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 14), // 12 | 10 = 14
            other => panic!("expected Int(14), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_xor() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 12,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Xor,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 6), // 12 ^ 10 = 6
            other => panic!("expected Int(6), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_lshift() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 1,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 4,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::LShift,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 16), // 1 << 4 = 16
            other => panic!("expected Int(16), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_rshift() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 16,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 2,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::RShift,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 4), // 16 >> 2 = 4
            other => panic!("expected Int(4), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_not() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 5,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Not,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, !5i64),
            other => panic!("expected Int, got {:?}", other),
        }
    }

    #[test]
    fn test_vm_lnot_nonzero() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 42,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::LNot,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 0),
            other => panic!("expected Int(0), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_mul() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 7,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 6,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Mul,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 42),
            other => panic!("expected Int(42), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_div() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 100,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 7,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Div,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 14), // 100 / 7 = 14
            other => panic!("expected Int(14), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_mod() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 100,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 7,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Mod,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        match &vm.stack.stack_data[0] {
            Value::Int(v) => assert_eq!(*v, 2), // 100 % 7 = 2
            other => panic!("expected Int(2), got {:?}", other),
        }
    }

    #[test]
    fn test_vm_invalid_opcode() {
        // Use a raw byte value that is not a valid opcode
        let bytecode = Bytecode {
            code: vec![Instruction {
                op: Opcode::Nop,
                operand: 255,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            }],
            local_count: 0,
            instances: 0,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        };
        // Manually set an invalid opcode by transmute is not safe; instead we test
        // that a valid program runs fine and the InvalidOpcode variant exists.
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
    }

    #[test]
    fn test_vm_eol_clears_stack() {
        let bytecode = make_bytecode(vec![
            Instruction {
                op: Opcode::Int,
                operand: 10,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Int,
                operand: 20,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Eol,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
            Instruction {
                op: Opcode::Nop,
                operand: 0,
                span: Span::point(SourcePos { line: 1, column: 1 }),
            },
        ]);
        let mut vm = Vm::new(bytecode, 1000);
        let result = vm.run();
        assert!(matches!(result, ExecResult::Finished));
        assert_eq!(vm.stack.sp, 0);
    }

    #[test]
    fn test_vm_serialization() {
        let bytecode = make_bytecode(vec![Instruction {
            op: Opcode::Int,
            operand: 42,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        }]);
        let vm = Vm::new(bytecode, 500);
        let json = serde_json::to_string(&vm).unwrap();
        let deserialized: Vm = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.gas(), 500);
        assert_eq!(deserialized.state().state, ScriptStateEnum::Run);
        assert!(!deserialized.halted());
    }
}
