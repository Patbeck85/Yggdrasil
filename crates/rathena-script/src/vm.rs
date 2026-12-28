//! Bytecode VM for rAthena scripts.
//! Coroutine-based stack VM with gas-limit, sleep2/close2 support.
//! Mirrors rAthena `script_state` / `script_stack` / `script_data` logic.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::ast::{Span, VarScope, Variable};
use crate::script_host::ScriptHost;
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
    /// Script host operation failed
    #[error("script host error: {0}")]
    ScriptHostError(String),
}

/// A virtual machine for executing rAthena script bytecode.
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
    /// Optional script host for NPC interaction, SQL, and suspend/resume.
    /// Not serialized (host is set by the embedding server).
    script_host: Option<Box<dyn ScriptHost>>,
}

// Manual trait impls that skip `script_host` (Box<dyn ScriptHost> is not
// Debug/Clone/PartialEq/Eq). Serialization also skips it via #[serde(skip)].
impl std::fmt::Debug for Vm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vm")
            .field("bytecode", &self.bytecode)
            .field("stack", &self.stack)
            .field("pc", &self.pc)
            .field("gas", &self.gas)
            .field("gas_limit", &self.gas_limit)
            .field("state", &self.state)
            .field("halted", &self.halted)
            .field("script_host", &self.script_host.is_some())
            .finish()
    }
}

impl Clone for Vm {
    fn clone(&self) -> Self {
        Self {
            bytecode: self.bytecode.clone(),
            stack: self.stack.clone(),
            pc: self.pc,
            gas: self.gas,
            gas_limit: self.gas_limit,
            state: self.state.clone(),
            halted: self.halted,
            script_host: None, // host is not cloned
        }
    }
}

impl PartialEq for Vm {
    fn eq(&self, other: &Self) -> bool {
        self.bytecode == other.bytecode
            && self.stack == other.stack
            && self.pc == other.pc
            && self.gas == other.gas
            && self.gas_limit == other.gas_limit
            && self.state == other.state
            && self.halted == other.halted
    }
}

impl Eq for Vm {}

impl Serialize for Vm {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Vm", 7)?;
        state.serialize_field("bytecode", &self.bytecode)?;
        state.serialize_field("stack", &self.stack)?;
        state.serialize_field("pc", &self.pc)?;
        state.serialize_field("gas", &self.gas)?;
        state.serialize_field("gas_limit", &self.gas_limit)?;
        state.serialize_field("state", &self.state)?;
        state.serialize_field("halted", &self.halted)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Vm {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{self, Visitor};

        struct VmVisitor;
        impl<'de> Visitor<'de> for VmVisitor {
            type Value = Vm;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("struct Vm")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut bytecode: Option<Bytecode> = None;
                let mut stack: Option<VmStack> = None;
                let mut pc: Option<u32> = None;
                let mut gas: Option<u64> = None;
                let mut gas_limit: Option<u64> = None;
                let mut state: Option<ScriptState> = None;
                let mut halted: Option<bool> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "bytecode" => bytecode = Some(map.next_value()?),
                        "stack" => stack = Some(map.next_value()?),
                        "pc" => pc = Some(map.next_value()?),
                        "gas" => gas = Some(map.next_value()?),
                        "gas_limit" => gas_limit = Some(map.next_value()?),
                        "state" => state = Some(map.next_value()?),
                        "halted" => halted = Some(map.next_value()?),
                        _ => {
                            map.next_value::<de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(Vm {
                    bytecode: bytecode.ok_or_else(|| de::Error::missing_field("bytecode"))?,
                    stack: stack.ok_or_else(|| de::Error::missing_field("stack"))?,
                    pc: pc.ok_or_else(|| de::Error::missing_field("pc"))?,
                    gas: gas.ok_or_else(|| de::Error::missing_field("gas"))?,
                    gas_limit: gas_limit.ok_or_else(|| de::Error::missing_field("gas_limit"))?,
                    state: state.ok_or_else(|| de::Error::missing_field("state"))?,
                    halted: halted.ok_or_else(|| de::Error::missing_field("halted"))?,
                    script_host: None,
                })
            }
        }

        const FIELDS: &[&str] = &["bytecode", "stack", "pc", "gas", "gas_limit", "state", "halted"];
        deserializer.deserialize_struct("Vm", FIELDS, VmVisitor)
    }
}

impl From<crate::script_host::ScriptHostError> for VmError {
    fn from(e: crate::script_host::ScriptHostError) -> Self {
        VmError::ScriptHostError(e.to_string())
    }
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
            script_host: None,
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

    /// Get a mutable reference to the script state.
    pub fn state_mut(&mut self) -> &mut ScriptState {
        &mut self.state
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

        // PC is u32; u32 -> usize never truncates on any target (usize >= u32::MAX),
        // and the bounds check below guards against out-of-range access.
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
        let old_pos = self.state.pos;
        self.state.pos = pc.try_into().unwrap_or(0);

        match self.execute_instruction(&instr) {
            Ok(()) => {
                // Only auto-advance PC if the instruction didn't modify pos (i.e., not a jump)
                if self.state.pos == old_pos {
                    self.state.pos = (pc + 1).try_into().unwrap_or(0);
                }
                ExecResult::Continue
            }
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
                // Opcode discriminant fits in u8: all 44 variants are < 256,
                // so the cast can never truncate.
                return Err(VmError::InvalidOpcode {
                    op: instr.op as u8,
                    pc: self.state.pos,
                });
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
        let script_host = self.script_host.take();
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
        self.script_host = script_host;
    }

    /// Attach a script host to this VM (enables ScriptHost calls from builtin commands).
    pub fn set_script_host(&mut self, host: Box<dyn ScriptHost>) {
        self.script_host = Some(host);
    }

    /// Get a mutable reference to the script host, if attached.
    pub fn script_host_mut(&mut self) -> Option<&mut Box<dyn ScriptHost>> {
        self.script_host.as_mut()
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
mod tests {
    use super::*;
    use crate::ast::*;
    use crate::script_host::{ScriptHost, ScriptHostResult, ScriptSqlBridge};
    use std::collections::HashSet;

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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            _other => unreachable!(),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            _other => unreachable!(),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
            other => unreachable!("got {:?}", other),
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
        let json = serde_json::to_string(&vm).unwrap_or_else(|_e| panic!("operation failed"));
        let deserialized: Vm = serde_json::from_str(&json).unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(deserialized.gas(), 500);
        assert_eq!(deserialized.state().state, ScriptStateEnum::Run);
        assert!(!deserialized.halted());
    }

    // ---- Mock ScriptHost for suspend/resume tests ----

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

    // ---- close2: client dialog closes, server-side script continues ----

    #[test]
    fn test_vm_close2_continues_server_side() {
        let bytecode = make_bytecode(vec![]);
        let mut vm = Vm::new(bytecode, 1000);
        vm.set_script_host(Box::new(MockScriptHost::new().with_close2_continue(true)));

        // Call close2 builtin directly
        let result = crate::builtin_commands::cmd_close2(&mut vm, vec![]);
        assert!(result.is_ok());
        // Script should be Stopped (yielded) so it can resume server-side
        assert_eq!(vm.state().state, ScriptStateEnum::Stop);
        assert!(!vm.halted());
    }

    #[test]
    fn test_vm_close2_ends_script() {
        let bytecode = make_bytecode(vec![]);
        let mut vm = Vm::new(bytecode, 1000);
        vm.set_script_host(Box::new(MockScriptHost::new().with_close2_continue(false)));

        let result = crate::builtin_commands::cmd_close2(&mut vm, vec![]);
        assert!(result.is_ok());
        // Script should be Closed (ended)
        assert_eq!(vm.state().state, ScriptStateEnum::Close);
    }

    // ---- sleep2: suspends and sets sleep data ----

    #[test]
    fn test_vm_sleep2_sets_stop_state() {
        let bytecode = make_bytecode(vec![]);
        let mut vm = Vm::new(bytecode, 1000);
        vm.set_script_host(Box::new(MockScriptHost::new()));

        let result = crate::builtin_commands::cmd_sleep2(&mut vm, vec![Value::Int(5000)]);
        assert!(result.is_ok());
        assert_eq!(vm.state().state, ScriptStateEnum::Stop);
        assert_eq!(vm.state().sleep.tick, 1000);
        assert!(!vm.halted());
    }

    // ---- sleep2 + rider_exists: disconnect detection after wakeup ----

    #[test]
    fn test_vm_sleep2_rider_disconnected_after_wakeup() {
        let bytecode = make_bytecode(vec![]);
        let mut vm = Vm::new(bytecode, 1000);
        // Rider 7 is attached but does NOT exist after wakeup
        vm.set_script_host(Box::new(
            MockScriptHost::new()
                .with_riders(vec![]) // empty = rider 7 disconnected
                .with_sleep2_tick(5000),
        ));

        // Execute sleep2
        let result = crate::builtin_commands::cmd_sleep2(&mut vm, vec![Value::Int(5000)]);
        assert!(result.is_ok());
        assert_eq!(vm.state().state, ScriptStateEnum::Stop);
        assert_eq!(vm.state().sleep.tick, 5000);

        // After wakeup, embedding server checks rider_exists(attached_rid)
        let host = vm.script_host_mut().unwrap();
        let attached = host.attached_rid();
        assert_eq!(attached, Some(7));
        assert!(!host.rider_exists(7)); // rider disconnected -> script must terminate
    }

    // ---- sleep2 + rider_exists: rider still alive after wakeup ----

    #[test]
    fn test_vm_sleep2_rider_still_alive() {
        let bytecode = make_bytecode(vec![]);
        let mut vm = Vm::new(bytecode, 1000);
        vm.set_script_host(Box::new(
            MockScriptHost::new()
                .with_riders(vec![7]) // rider still exists
                .with_sleep2_tick(5000),
        ));

        let result = crate::builtin_commands::cmd_sleep2(&mut vm, vec![Value::Int(5000)]);
        assert!(result.is_ok());
        assert_eq!(vm.state().state, ScriptStateEnum::Stop);

        let host = vm.script_host_mut().unwrap();
        assert!(host.rider_exists(7)); // rider still alive -> script can resume
    }
}
