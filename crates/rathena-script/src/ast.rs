//! Abstract Syntax Tree for rAthena scripts.
//! Mirrors rAthena `script.hpp` / `script.cpp` AST nodes.
//! Zero unsafe_code, strict clippy, deterministic by default.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// Source Position
// ============================================================================

/// Position in the source file (line, column) for error reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct SourcePos {
    /// 1-based line number
    pub line: u32,
    /// 1-based column number
    pub column: u32,
}

/// A span covering a range of source positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Span {
    /// Start position (inclusive)
    pub start: SourcePos,
    /// End position (exclusive)
    pub end: SourcePos,
}

impl Span {
    /// Create a zero-length span at the given position.
    pub fn point(pos: SourcePos) -> Self {
        Self { start: pos, end: pos }
    }

    /// Create a span from start to end.
    pub fn range(start: SourcePos, end: SourcePos) -> Self {
        Self { start, end }
    }
}

// ============================================================================
// Variable Types
// ============================================================================

/// Variable scope prefix (mirrors rAthena variable types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VarScope {
    /// Temporary variable (`@temp`) — reset on logout
    Temp,
    /// Permanent variable (`#perm`) — account-bound
    Permanent,
    /// Global variable (`$global`) — server-wide
    Global,
    /// Account-global variable (`$@account`)
    AccountGlobal,
    /// Special variable (`Zeny`, etc.)
    Special,
}

/// A script variable reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Variable {
    /// Scope of the variable
    pub scope: VarScope,
    /// Variable name
    pub name: String,
    /// Source span
    pub span: Span,
}

// ============================================================================
// Expressions
// ============================================================================

/// Script expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expr {
    /// Integer literal
    IntLit { value: i64, span: Span },
    /// String literal
    StrLit { value: String, span: Span },
    /// Variable reference
    Var { variable: Variable, span: Span },
    /// Binary operation
    BinOp {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
        span: Span,
    },
    /// Unary operation
    UnaryOp {
        op: UnaryOp,
        operand: Box<Expr>,
        span: Span,
    },
    /// Function call
    Call { name: String, args: Vec<Expr>, span: Span },
    /// Parenthesized expression
    Grouped { inner: Box<Expr>, span: Span },
}

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    Assign,
}

/// Unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Not,
}

// ============================================================================
// Statements
// ============================================================================

/// Script statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stmt {
    /// Expression statement (e.g. `mes "Hello";`)
    Expr { expr: Expr, span: Span },
    /// Block statement `{ ... }`
    Block { stmts: Vec<Stmt>, span: Span },
    /// If/else statement
    If {
        cond: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
        span: Span,
    },
    /// Switch statement
    Switch {
        cond: Expr,
        cases: Vec<SwitchCase>,
        span: Span,
    },
    /// While loop
    While { cond: Expr, body: Box<Stmt>, span: Span },
    /// For loop (C-style)
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        post: Option<Box<Stmt>>,
        body: Box<Stmt>,
        span: Span,
    },
    /// Goto statement
    Goto { label: String, span: Span },
    /// Label definition (`Label:`)
    LabelDef { name: String, span: Span },
    /// Return statement
    Return { expr: Option<Expr>, span: Span },
    /// End script execution
    End { span: Span },
    /// Close NPC interaction
    Close { span: Span },
    /// Next (show next page)
    Next { span: Span },
    /// Fallthrough in switch
    Fallthrough { span: Span },
    /// Variable declaration/assignment via `set`
    Set { target: Variable, value: Expr, span: Span },
    /// Empty statement
    Empty { span: Span },
}

/// A single case in a switch statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchCase {
    /// Case value (None = default)
    pub value: Option<Expr>,
    /// Statements in this case
    pub body: Vec<Stmt>,
    /// Whether this case ends with fallthrough
    pub fallthrough: bool,
    /// Source span
    pub span: Span,
}

// ============================================================================
// Script / Function
// ============================================================================

/// A complete rAthena script (function body).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Script {
    /// Script name (from NPC definition)
    pub name: String,
    /// Labels defined in the script
    pub labels: HashMap<String, Vec<Stmt>>,
    /// Statements outside labels (main body)
    pub main: Vec<Stmt>,
    /// Source span
    pub span: Span,
}

// ============================================================================
// Top-Level NPC File Definitions
// ============================================================================

/// A top-level definition found in an rAthena `.txt` NPC file.
/// Mirrors rAthena's `npc_parse_*` / `txt` line handling: every non-comment
/// line in an npc file is one of these variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopLevel {
    /// A full NPC with a script body (`... script Name 123,{ ... }`)
    Script { name: String, script: Script },
    /// A warp portal (`... warp <name> <flag>,<type>,<dest_map>,<dx>,<dy>`)
    Warp {
        map: String,
        x: i16,
        y: i16,
        dir: u8,
        name: String,
        flag: u8,
        r#type: u8,
        dest_map: String,
        dx: i16,
        dy: i16,
    },
    /// A normal monster spawn (`... monster <name> <id>,<amount>`)
    Monster {
        map: String,
        x: i16,
        y: i16,
        min: i16,
        max: i16,
        name: String,
        id: u32,
        amount: u32,
    },
    /// A boss monster spawn (`... boss_monster <name> <id>,<amount>,<delay>,<hp>,<target>`)
    BossMonster {
        map: String,
        x: i16,
        y: i16,
        min: i16,
        max: i16,
        name: String,
        id: u32,
        amount: u32,
        delay: u32,
        hp: u32,
        target: u8,
    },
    /// A mapflag (`... mapflag <flag>[,<param>]`)
    Mapflag {
        map: String,
        flag: String,
        param: Option<i32>,
    },
    /// A shop (`... shop <name> <sprite>,<id>:<price>,...`)
    Shop {
        map: String,
        x: i16,
        y: i16,
        dir: u8,
        name: String,
        sprite: u16,
        items: Vec<(u32, i32)>,
    },
    /// A duplicate NPC (`... duplicate(<original>) <name> <sprite[,x,y]>`)
    Duplicate {
        map: String,
        x: i16,
        y: i16,
        dir: u8,
        original: String,
        name: String,
        sprite: u16,
    },
}

/// NPC definition line parsed from an NPC file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcDef {
    /// Map name
    pub map: String,
    /// X coordinate
    pub x: i16,
    /// Y coordinate
    pub y: i16,
    /// Direction
    pub dir: u8,
    /// Script name
    pub name: String,
    /// Label name
    pub label: String,
    /// Function name
    pub function: String,
    /// Vendor ID
    pub vendor_id: u16,
    /// Type
    pub r#type: u8,
    /// Flag
    pub flag: u8,
    /// The script body
    pub script: Script,
}

// ============================================================================
// Error
// ============================================================================

/// Script parse/lex error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptError {
    /// Error message
    pub message: String,
    /// Source span where the error occurred
    pub span: Span,
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "script error at {}:{}: {}",
            self.span.start.line, self.span.start.column, self.message
        )
    }
}

impl std::error::Error for ScriptError {}
