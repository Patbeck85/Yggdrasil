//! ScriptCoroutine — tree-walking coroutine for NPC dialog scripts.
//! Executes `Stmt` directly, yields on next/menu/close2/sleep2, resumes on client input.
//! Zero unsafe_code, strict clippy.

use crate::ast::BinOp;
use crate::script_host::{ScriptHost, ScriptHostResult};
use crate::{Expr, Script, Stmt, Value};
use std::collections::HashMap;
use tracing::debug;

/// Execution state of a script coroutine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoroutineState {
    /// Running normally
    Running,
    /// Yielded — waiting for client input (next/menu/close2/sleep2)
    Yielded,
    /// Finished — script ended normally (end or close)
    Finished,
    /// Closed — dialog was closed by client
    Closed,
}

/// Control flow returned by statement execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoroutineControl {
    Continue,
    Yield,
    Finish,
    Close,
}

/// A coroutine that executes an rAthena NPC script statement-by-statement.
/// Yields control to the embedding server when user input is required.
#[derive(Debug, Clone)]
pub struct ScriptCoroutine<H: ScriptHost + Clone + std::fmt::Debug> {
    pub(crate) host: H,
    stmts: Vec<Stmt>,
    labels: HashMap<String, usize>,
    pc: usize,
    state: CoroutineState,
    return_value: Option<Value>,
}

impl<H: ScriptHost + Clone + std::fmt::Debug> ScriptCoroutine<H> {
    /// Create a new coroutine from a parsed script's main body.
    pub fn new(host: H, script: &Script) -> Self {
        let mut labels = HashMap::new();
        for (i, stmt) in script.main.iter().enumerate() {
            if let Stmt::LabelDef { name, .. } = stmt {
                labels.insert(name.clone(), i);
            }
        }
        Self {
            host,
            stmts: script.main.clone(),
            labels,
            pc: 0,
            state: CoroutineState::Running,
            return_value: None,
        }
    }

    /// Create from a label's statement list (for OnInit, etc.).
    pub fn from_label(host: H, stmts: Vec<Stmt>) -> Self {
        Self {
            host,
            stmts,
            labels: HashMap::new(),
            pc: 0,
            state: CoroutineState::Running,
            return_value: None,
        }
    }

    /// Current coroutine state.
    pub fn state(&self) -> CoroutineState {
        self.state
    }

    /// Reference to the embedded script host (for dialog buffer access).
    pub fn host(&self) -> &H {
        &self.host
    }

    /// The value returned by the last yield point (e.g. menu selection index).
    pub fn return_value(&self) -> Option<&Value> {
        self.return_value.as_ref()
    }

    /// Resume execution with an optional value (e.g. menu selection).
    pub fn resume(&mut self, value: Option<Value>) {
        self.return_value = value;
        if self.state == CoroutineState::Yielded {
            self.state = CoroutineState::Running;
        }
    }

    /// Execute one step. Returns `Ok(true)` if more steps may follow, `Ok(false)` if finished/closed.
    pub fn step(&mut self) -> ScriptHostResult<bool> {
        if self.state == CoroutineState::Finished || self.state == CoroutineState::Closed {
            return Ok(false);
        }

        if self.pc >= self.stmts.len() {
            self.state = CoroutineState::Finished;
            return Ok(false);
        }

        let stmt = match self.stmts.get(self.pc) {
            Some(stmt) => stmt.clone(),
            None => {
                self.state = CoroutineState::Finished;
                return Ok(false);
            }
        };
        self.pc = self.pc.saturating_add(1);

        match self.execute_stmt(stmt)? {
            CoroutineControl::Continue => {}
            CoroutineControl::Yield => {
                self.state = CoroutineState::Yielded;
                return Ok(true);
            }
            CoroutineControl::Finish => {
                self.state = CoroutineState::Finished;
                return Ok(false);
            }
            CoroutineControl::Close => {
                self.state = CoroutineState::Closed;
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Run until yield, finish, or error.
    pub fn run(&mut self) -> ScriptHostResult<bool> {
        // Ein beendetes oder geschlossenes Script darf nie wiederbelebt werden.
        if self.state == CoroutineState::Finished || self.state == CoroutineState::Closed {
            return Ok(false);
        }
        // Zustand einmalig auf Running setzen, bevor wir in die loop gehen.
        // Dadurch wird ein alter Yielded-Status aus einem vorherigen run()-Aufruf
        // nicht fälschlicherweise als „sofort stoppen“ interpretiert.
        self.state = CoroutineState::Running;
        loop {
            match self.step()? {
                true => {
                    if self.state == CoroutineState::Yielded {
                        return Ok(true);
                    }
                }
                false => return Ok(false),
            }
        }
    }

    // ---- internal statement execution ----

    fn execute_stmt(&mut self, stmt: Stmt) -> ScriptHostResult<CoroutineControl> {
        match stmt {
            Stmt::Empty { .. } => Ok(CoroutineControl::Continue),
            Stmt::End { .. } => Ok(CoroutineControl::Finish),
            Stmt::Close { .. } => {
                let _ = self.host.show_close()?;
                Ok(CoroutineControl::Close)
            }
            Stmt::Next { .. } => {
                let _should_wait = self.host.show_next()?;
                Ok(CoroutineControl::Yield)
            }
            Stmt::Set { target, value, .. } => {
                let val = self.eval_expr(value)?;
                self.host.set_var(&target.name, val)?;
                Ok(CoroutineControl::Continue)
            }
            Stmt::Expr { expr, .. } => {
                self.eval_expr(expr)?;
                Ok(CoroutineControl::Continue)
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                ..
            } => {
                let truthy = self.eval_truthy(cond)?;
                if truthy {
                    self.execute_stmt(*then_branch)
                } else if let Some(eb) = else_branch {
                    self.execute_stmt(*eb)
                } else {
                    Ok(CoroutineControl::Continue)
                }
            }
            Stmt::LabelDef { .. } => Ok(CoroutineControl::Continue),
            Stmt::Goto { label, .. } => {
                if let Some(&target) = self.labels.get(&label) {
                    self.pc = target;
                }
                Ok(CoroutineControl::Continue)
            }
            Stmt::Block { stmts, .. } => {
                for s in stmts {
                    match self.execute_stmt(s)? {
                        CoroutineControl::Yield => return Ok(CoroutineControl::Yield),
                        CoroutineControl::Finish => return Ok(CoroutineControl::Finish),
                        CoroutineControl::Close => return Ok(CoroutineControl::Close),
                        CoroutineControl::Continue => {}
                    }
                }
                Ok(CoroutineControl::Continue)
            }
            Stmt::Switch { .. } | Stmt::While { .. } | Stmt::For { .. } => Ok(CoroutineControl::Continue),
            Stmt::Return { .. } => Ok(CoroutineControl::Finish),
            Stmt::Fallthrough { .. } => Ok(CoroutineControl::Continue),
        }
    }

    // ---- expression evaluation ----

    fn eval_expr(&mut self, expr: Expr) -> ScriptHostResult<Value> {
        match expr {
            Expr::IntLit { value, .. } => Ok(Value::Int(value)),
            Expr::StrLit { value, .. } => Ok(Value::Str(value)),
            Expr::Var { variable, .. } => {
                let val = self.host.getd(&variable.name)?;
                Ok(val)
            }
            Expr::Call { name, args, .. } => {
                let evaluated_args: ScriptHostResult<Vec<Value>> =
                    args.into_iter().map(|a| self.eval_expr(a)).collect();
                let args = evaluated_args?;
                self.call_builtin(&name, args)
            }
            Expr::BinOp { left, op, right, .. } => {
                let l = self.eval_expr(*left)?;
                let r = self.eval_expr(*right)?;
                Ok(self.apply_binop(op, l, r)?)
            }
            Expr::Grouped { inner, .. } => self.eval_expr(*inner),
            Expr::UnaryOp { .. } => Ok(Value::Int(0)),
        }
    }

    fn eval_truthy(&mut self, expr: Expr) -> ScriptHostResult<bool> {
        let val = self.eval_expr(expr)?;
        match val {
            Value::Int(i) => Ok(i != 0),
            Value::Str(s) => Ok(!s.is_empty()),
            Value::Nil => Ok(false),
            Value::Ref(_) => Ok(false),
            Value::Label(_) => Ok(false),
        }
    }

    fn apply_binop(&self, op: BinOp, l: Value, r: Value) -> ScriptHostResult<Value> {
        match (op, l, r) {
            (BinOp::Eq, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a == b { 1 } else { 0 })),
            (BinOp::Ne, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a != b { 1 } else { 0 })),
            (BinOp::Lt, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a < b { 1 } else { 0 })),
            (BinOp::Gt, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a > b { 1 } else { 0 })),
            (BinOp::Le, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a <= b { 1 } else { 0 })),
            (BinOp::Ge, Value::Int(a), Value::Int(b)) => Ok(Value::Int(if a >= b { 1 } else { 0 })),
            (BinOp::Add, Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.saturating_add(b))),
            (BinOp::Sub, Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.saturating_sub(b))),
            (BinOp::Mul, Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.saturating_mul(b))),
            (BinOp::Div, Value::Int(a), Value::Int(b)) => {
                if b == 0 {
                    Ok(Value::Int(0))
                } else {
                    Ok(Value::Int(a.checked_div(b).unwrap_or(0)))
                }
            }
            _ => Ok(Value::Int(0)),
        }
    }

    // ---- builtin dispatch ----

    fn call_builtin(&mut self, name: &str, args: Vec<Value>) -> ScriptHostResult<Value> {
        match name {
            "mes" => {
                if let Some(Value::Str(msg)) = args.first().cloned() {
                    self.host.show_mes(&msg)?;
                }
                Ok(Value::Int(1))
            }
            "next" => {
                self.host.show_next()?;
                self.state = CoroutineState::Yielded;
                Ok(Value::Int(1))
            }
            "menu" => {
                let options: Vec<&str> = args
                    .iter()
                    .filter_map(|v| match v {
                        Value::Str(s) => Some(s.as_str()),
                        _ => None,
                    })
                    .collect();
                let selected = self.host.show_menu(&options)?;
                self.state = CoroutineState::Yielded;
                let selected_i64 = i64::try_from(selected).unwrap_or(0);
                self.return_value = Some(Value::Int(selected_i64));
                Ok(Value::Int(selected_i64))
            }
            "close" => {
                let _should_end = self.host.show_close()?;
                Ok(Value::Int(1))
            }
            "close2" => {
                let should_continue = self.host.show_close2()?;
                if should_continue {
                    self.state = CoroutineState::Yielded;
                } else {
                    self.state = CoroutineState::Closed;
                }
                Ok(Value::Int(1))
            }
            "sleep2" => {
                let ms = match args.first() {
                    Some(Value::Int(m)) => u32::try_from(*m).unwrap_or(0),
                    _ => 0,
                };
                let _wakeup = self.host.request_sleep2(ms)?;
                self.state = CoroutineState::Yielded;
                Ok(Value::Int(1))
            }
            "heal" => {
                let hp = match args.first() {
                    Some(Value::Int(h)) => i32::try_from(*h).unwrap_or(0),
                    _ => 0,
                };
                let sp = match args.get(1) {
                    Some(Value::Int(s)) => i32::try_from(*s).unwrap_or(0),
                    _ => 0,
                };
                let healed = self.host.heal(hp, sp)?;
                Ok(Value::Int(healed.into()))
            }
            "getitem" => {
                let item_id = match args.first() {
                    Some(Value::Int(i)) => i32::try_from(*i).unwrap_or(0),
                    _ => 0,
                };
                let amount = match args.get(1) {
                    Some(Value::Int(a)) => i32::try_from(*a).unwrap_or(0),
                    _ => 1,
                };
                let given = self.host.getitem(item_id, amount)?;
                Ok(Value::Int(given.into()))
            }
            "delitem" => {
                let item_id = match args.first() {
                    Some(Value::Int(i)) => i32::try_from(*i).unwrap_or(0),
                    _ => 0,
                };
                let amount = match args.get(1) {
                    Some(Value::Int(a)) => i32::try_from(*a).unwrap_or(0),
                    _ => 1,
                };
                let deleted = self.host.delitem(item_id, amount)?;
                Ok(Value::Int(deleted.into()))
            }
            "warp" => {
                let map = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    _ => String::new(),
                };
                let x = match args.get(1) {
                    Some(Value::Int(i)) => i32::try_from(*i).unwrap_or(0),
                    _ => 0,
                };
                let y = match args.get(2) {
                    Some(Value::Int(i)) => i32::try_from(*i).unwrap_or(0),
                    _ => 0,
                };
                self.host.warp(&map, x, y)?;
                Ok(Value::Int(1))
            }
            "rand" => {
                let lo = match args.first() {
                    Some(Value::Int(m)) => i32::try_from(*m).unwrap_or(0),
                    _ => 0,
                };
                let hi = match args.get(1) {
                    Some(Value::Int(x)) => i32::try_from(*x).unwrap_or(0),
                    _ => 0,
                };
                let r = self.host.random(lo, hi)?;
                Ok(Value::Int(r.into()))
            }
            "itemheal" => {
                let hp = match args.first() {
                    Some(Value::Int(h)) => i32::try_from(*h).unwrap_or(0),
                    _ => 0,
                };
                let sp = match args.get(1) {
                    Some(Value::Int(s)) => i32::try_from(*s).unwrap_or(0),
                    _ => 0,
                };
                let healed = self.host.heal(hp, sp)?;
                Ok(Value::Int(healed.into()))
            }
            "setmapflag" => {
                let map = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    _ => String::new(),
                };
                let flag = match args.get(1) {
                    Some(Value::Int(f)) => i32::try_from(*f).unwrap_or(0),
                    _ => 0,
                };
                self.host.set_map_flag(&map, flag, None, None)?;
                Ok(Value::Int(1))
            }
            "charat" => {
                // charat <string>,<index> - returns the character at the given index via s.chars().nth(idx)
                let s = match args.first() {
                    Some(Value::Str(s)) => s.as_str(),
                    _ => return Ok(Value::Str(String::new())),
                };
                let idx = match args.get(1) {
                    Some(Value::Int(i)) => usize::try_from(*i).unwrap_or(0),
                    _ => return Ok(Value::Str(String::new())),
                };
                Ok(Value::Str(s.chars().nth(idx).map_or(String::new(), |c| c.to_string())))
            }
            _ => {
                debug!("Unknown builtin call: {}", name);
                Ok(Value::Int(0))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::*;
    use crate::SourcePos;

    #[derive(Clone, Debug)]
    struct MockHost {
        messages: Vec<String>,
        menu_options: Option<Vec<String>>,
        menu_selected: Option<usize>,
        close2_continue: bool,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                messages: Vec::new(),
                menu_options: None,
                menu_selected: None,
                close2_continue: true,
            }
        }
    }

    impl ScriptHost for MockHost {
        fn attached_rid(&self) -> Option<u32> {
            Some(1)
        }
        fn rider_exists(&self, _rid: u32) -> bool {
            true
        }
        fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>> {
            self.messages.push(msg.to_string());
            Ok(None)
        }
        fn show_next(&mut self) -> ScriptHostResult<bool> {
            Ok(true)
        }
        fn show_close(&mut self) -> ScriptHostResult<bool> {
            Ok(true)
        }
        fn show_close2(&mut self) -> ScriptHostResult<bool> {
            Ok(self.close2_continue)
        }
        fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
            self.menu_options = Some(options.iter().map(|s| s.to_string()).collect());
            self.menu_selected = Some(0);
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
            Ok(1000)
        }
        fn show_progressbar(&mut self, _msg: &str, _ms: u32) -> ScriptHostResult<()> {
            Ok(())
        }
        fn sql(&mut self) -> &mut dyn crate::script_host::ScriptSqlBridge {
            unimplemented!()
        }
    }

    fn span() -> Span {
        Span::point(SourcePos { line: 1, column: 1 })
    }

    #[test]
    fn test_coroutine_mes_next_close() {
        let stmts = vec![
            Stmt::Expr {
                expr: Expr::Call {
                    name: "mes".to_string(),
                    args: vec![Expr::StrLit {
                        value: "Hello".to_string(),
                        span: span(),
                    }],
                    span: span(),
                },
                span: span(),
            },
            Stmt::Next { span: span() },
            Stmt::Close { span: span() },
        ];

        let host = MockHost::new();
        let mut co = ScriptCoroutine::from_label(host, stmts);
        assert_eq!(co.state(), CoroutineState::Running);

        // Run mes -> should yield at next
        let result = co.run().unwrap();
        assert!(result);
        assert_eq!(co.state(), CoroutineState::Yielded);
        assert_eq!(co.host.messages.len(), 1);
        assert_eq!(co.host.messages[0], "Hello");

        // Resume after next -> should run close and finish
        co.resume(None);
        let result = co.run().unwrap();
        assert!(!result);
        assert_eq!(co.state(), CoroutineState::Closed);
    }

    #[test]
    fn test_coroutine_menu_yield() {
        let stmts = vec![Stmt::Expr {
            expr: Expr::Call {
                name: "menu".to_string(),
                args: vec![
                    Expr::StrLit {
                        value: "Option1".to_string(),
                        span: span(),
                    },
                    Expr::StrLit {
                        value: "Option2".to_string(),
                        span: span(),
                    },
                ],
                span: span(),
            },
            span: span(),
        }];

        let host = MockHost::new();
        let mut co = ScriptCoroutine::from_label(host, stmts);
        let result = co.run().unwrap();
        assert!(result);
        assert_eq!(co.state(), CoroutineState::Yielded);
        assert_eq!(co.return_value(), Some(&Value::Int(0)));
    }
}
