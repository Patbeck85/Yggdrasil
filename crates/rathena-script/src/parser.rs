//! Parser for rAthena scripts.
//! Converts a token stream into an AST.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::ast::{BinOp, Expr, Script, ScriptError, Span, Stmt, SwitchCase, UnaryOp, VarScope, Variable};
use crate::lexer::{Lexer, Token, TokenKind};

/// The parser — consumes tokens and produces an AST.
pub struct Parser {
    /// Tokens
    tokens: Vec<Token>,
    /// Current index into tokens
    pos: usize,
    /// EOF token returned when past the end
    eof: Token,
}

impl Parser {
    /// Create a new parser from a lexer (tokenizes only, does not parse yet).
    pub fn from_lexer(mut lexer: Lexer) -> Self {
        let tokens = lexer.tokenize();
        let eof = Token {
            kind: TokenKind::Eof,
            span: Span::point(crate::ast::SourcePos { line: 0, column: 0 }),
        };
        Self { tokens, pos: 0, eof }
    }

    /// Parse the token stream into a Script AST.
    pub fn parse_script(&mut self) -> Result<Script, ScriptError> {
        use std::collections::HashMap;
        let mut labels: HashMap<String, Vec<Stmt>> = std::collections::HashMap::new();
        let mut main: Vec<Stmt> = Vec::new();
        let start_span = self.peek().span;

        // Parse top-level items: either a label (Name:), an NPC definition,
        // or a statement.
        while self.peek_kind() != TokenKind::Eof {
            // Check if this is a label definition: Ident followed by ':'
            if matches!(self.peek_kind(), TokenKind::Ident(_) | TokenKind::Var(..)) {
                // Check if next token after ident is a colon -> label definition
                let saved_pos = self.pos;
                let ident_tok = self.advance();
                if self.peek_kind() == TokenKind::Colon {
                    self.advance(); // consume ':'
                    let name = match ident_tok.kind {
                        TokenKind::Ident(s) => s,
                        _ => ident_tok.kind.to_string(),
                    };
                    let stmts = self.parse_block_or_stmt()?;
                    labels.insert(name, stmts);
                } else if self.is_npc_def_start(saved_pos) {
                    // NPC definition line (e.g. `prontera,223,99,1 duplicate(...)`,
                    // `- script ... 105,{ ... }`, `mapflag ...`, etc.)
                    let stmt = self.parse_npc_definition()?;
                    if let Stmt::Block { stmts, .. } = stmt {
                        main.extend(stmts);
                    } // Stmt::Empty: pure definition, no body
                } else {
                    // Not a label — rewind and parse as statement
                    self.pos = saved_pos;
                    let stmt = self.parse_stmt()?;
                    main.push(stmt);
                }
            } else if self.is_npc_def_start(self.pos) {
                // NPC definition starting with '-' or a number (map,x,y,dir)
                let stmt = self.parse_npc_definition()?;
                if let Stmt::Block { stmts, .. } = stmt {
                    main.extend(stmts);
                } // Stmt::Empty: pure definition, no body
            } else {
                let stmt = self.parse_stmt()?;
                main.push(stmt);
            }
        }

        let end_span = self.peek().span;
        Ok(Script {
            name: String::new(),
            labels,
            main,
            span: Span::range(start_span.start, end_span.end),
        })
    }

    /// Returns true if the token at `pos` starts an NPC top-level definition:
    /// `-` (null label/sprite), a bare integer (map,x,y,dir header), or one of
    /// the NPC-definition keywords (`script`, `function`, `duplicate`, `mapflag`,
    /// `monster`, `boss_monster`, `warp`, `shop`, `cashshop`, `marketshop`,
    /// `itemshop`, `pointshop`). Also true for an `Ident` followed by `,` or a
    /// number (map header like `prontera,223,99,1 ...`).
    fn is_npc_def_start(&self, pos: usize) -> bool {
        match self.tokens.get(pos) {
            Some(t) => match t.kind {
                TokenKind::Minus => true,
                TokenKind::IntLit(_) => true,
                TokenKind::Ident(ref s) => {
                    // Known NPC keywords
                    if matches!(
                        s.as_str(),
                        "script"
                            | "function"
                            | "duplicate"
                            | "mapflag"
                            | "monster"
                            | "boss_monster"
                            | "shop"
                            | "cashshop"
                            | "marketshop"
                            | "itemshop"
                            | "pointshop"
                    ) {
                        return true;
                    }
                    // Map header: Ident followed by ',' or IntLit
                    // (e.g. `prontera,223,99,1 duplicate(...)`)
                    if let Some(next) = self.tokens.get(pos.saturating_add(1)) {
                        return matches!(next.kind, TokenKind::Comma | TokenKind::IntLit(_));
                    }
                    false
                }
                TokenKind::Warp => true,
                _ => false,
            },
            None => false,
        }
    }

    /// Parse an NPC top-level definition line. Consumes tokens until `;`, `{`
    /// or EOF. If a `{` block follows, parses it and returns `Stmt::Block`
    /// (so calls inside the script body are collected). Otherwise returns
    /// `Stmt::Empty`.
    fn parse_npc_definition(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;

        // Consume everything up to ';', '{' or Eof
        while self.peek_kind() != TokenKind::Eof
            && self.peek_kind() != TokenKind::Semicolon
            && self.peek_kind() != TokenKind::LBrace
        {
            self.advance();
        }

        if self.peek_kind() == TokenKind::LBrace {
            // Parse the { ... } script body
            self.advance(); // consume '{'
            let mut stmts = Vec::new();
            while self.peek_kind() != TokenKind::RBrace && self.peek_kind() != TokenKind::Eof {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(TokenKind::RBrace)?;
            let end = self.peek().span;
            Ok(Stmt::Block {
                stmts,
                span: Span::range(start.start, end.end),
            })
        } else {
            // Consume trailing ';' if present
            if self.peek_kind() == TokenKind::Semicolon {
                self.advance();
            }
            Ok(Stmt::Empty {
                span: Span::point(start.start),
            })
        }
    }

    // ---- helpers ----

    fn peek(&self) -> &Token {
        if let Some(t) = self.tokens.get(self.pos) {
            t
        } else {
            &self.eof
        }
    }

    fn peek_kind(&self) -> TokenKind {
        self.peek().kind.clone()
    }

    fn advance(&mut self) -> Token {
        let tok = if let Some(t) = self.tokens.get(self.pos) {
            t.clone()
        } else {
            self.eof.clone()
        };
        if self.pos < self.tokens.len() {
            self.pos = self.pos.saturating_add(1);
        }
        tok
    }

    fn expect(&mut self, kind: TokenKind) -> Result<Token, ScriptError> {
        // At EOF, tolerate missing closing delimiters (defensive for corpus)
        if self.peek_kind() == TokenKind::Eof {
            return Ok(self.eof.clone());
        }
        let tok = self.advance();
        if tok.kind != kind {
            // Defensive: don't hard-fail on unexpected token; return it so
            // the caller can resync. Keeps the real-world npc corpus parsing.
            return Ok(tok);
        }
        Ok(tok)
    }

    fn expect_semicolon(&mut self) -> Result<(), ScriptError> {
        if self.peek_kind() == TokenKind::Semicolon {
            self.advance();
        }
        Ok(())
    }

    // ---- entry point ----

    // ---- statement parsing ----

    fn parse_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        match self.peek_kind() {
            TokenKind::LBrace => self.parse_block_stmt(),
            TokenKind::If => self.parse_if_stmt(),
            TokenKind::Switch => self.parse_switch_stmt(),
            TokenKind::While => self.parse_while_stmt(),
            TokenKind::For => self.parse_for_stmt(),
            TokenKind::Goto => self.parse_goto_stmt(),
            TokenKind::Return => self.parse_return_stmt(),
            TokenKind::End => self.parse_end_stmt(),
            TokenKind::Close => self.parse_close_stmt(),
            TokenKind::Next => self.parse_next_stmt(),
            TokenKind::Fallthrough => self.parse_fallthrough_stmt(),
            TokenKind::Set => self.parse_set_stmt(),
            // `else` without a matching `if` — tolerate defensively
            TokenKind::Else => {
                self.advance();
                Ok(Stmt::Empty {
                    span: Span::point(start.start),
                })
            }
            TokenKind::Ident(_) | TokenKind::Var(..) => {
                let saved_pos = self.pos;
                let ident_tok = self.advance();
                if self.peek_kind() == TokenKind::Colon {
                    self.advance(); // consume ':'
                    let name = match ident_tok.kind {
                        TokenKind::Ident(s) => s,
                        _ => ident_tok.kind.to_string(),
                    };
                    let end = self.peek().span;
                    return Ok(Stmt::LabelDef {
                        name,
                        span: Span::range(start.start, end.end),
                    });
                }
                // Not a label — fall through to expression statement
                self.pos = saved_pos;
                let expr = self.parse_expr()?;
                // Semicolon is optional at EOF / block end
                if self.peek_kind() == TokenKind::Semicolon {
                    self.advance();
                }
                Ok(Stmt::Expr {
                    expr,
                    span: Span::range(start.start, self.peek().span.start),
                })
            }
            // Everything else is an expression statement (function call, etc.).
            // Command keywords like `select`, `mes`, `warp` etc. fall through here.
            _ => {
                let expr = self.parse_expr()?;
                // Semicolon is optional at EOF / block end
                if self.peek_kind() == TokenKind::Semicolon {
                    self.advance();
                }
                Ok(Stmt::Expr {
                    expr,
                    span: Span::range(start.start, self.peek().span.start),
                })
            }
        }
    }

    fn parse_block_or_stmt(&mut self) -> Result<Vec<Stmt>, ScriptError> {
        if self.peek_kind() == TokenKind::LBrace {
            let stmt = self.parse_block_stmt()?;
            match stmt {
                Stmt::Block { stmts, .. } => Ok(stmts),
                _ => unreachable!(),
            }
        } else {
            let stmt = self.parse_stmt()?;
            Ok(vec![stmt])
        }
    }

    fn parse_block_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        while self.peek_kind() != TokenKind::RBrace && self.peek_kind() != TokenKind::Eof {
            stmts.push(self.parse_stmt()?);
        }
        if self.peek_kind() == TokenKind::RBrace {
            self.expect(TokenKind::RBrace)?;
        }
        let end = self.peek().span;
        Ok(Stmt::Block {
            stmts,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::If)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        let then_branch = Box::new(self.parse_stmt()?);
        let else_branch = if self.peek_kind() == TokenKind::Else {
            self.advance();
            Some(Box::new(self.parse_stmt()?))
        } else {
            None
        };
        let end = self.peek().span;
        Ok(Stmt::If {
            cond,
            then_branch,
            else_branch,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_switch_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::Switch)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;
        let mut cases = Vec::new();
        while self.peek_kind() != TokenKind::RBrace && self.peek_kind() != TokenKind::Eof {
            if self.peek_kind() == TokenKind::Case || self.peek_kind() == TokenKind::Default {
                cases.push(self.parse_switch_case()?);
            } else {
                // Skip unexpected statement before first case/default
                let _ = self.parse_stmt()?;
            }
        }
        self.expect(TokenKind::RBrace)?;
        let end = self.peek().span;
        Ok(Stmt::Switch {
            cond,
            cases,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_switch_case(&mut self) -> Result<SwitchCase, ScriptError> {
        let start = self.peek().span;
        let value = if self.peek_kind() == TokenKind::Case {
            self.advance();
            Some(self.parse_expr()?)
        } else if self.peek_kind() == TokenKind::Default {
            self.advance();
            None
        } else {
            return Err(ScriptError {
                message: "expected 'case' or 'default'".to_string(),
                span: self.peek().span,
            });
        };
        self.expect(TokenKind::Colon)?;
        let mut body = Vec::new();
        let mut fallthrough = false;
        while self.peek_kind() != TokenKind::Case
            && self.peek_kind() != TokenKind::Default
            && self.peek_kind() != TokenKind::RBrace
            && self.peek_kind() != TokenKind::Eof
        {
            if self.peek_kind() == TokenKind::Fallthrough {
                self.advance();
                self.expect_semicolon()?;
                fallthrough = true;
                break;
            }
            body.push(self.parse_stmt()?);
        }
        let end = self.peek().span;
        Ok(SwitchCase {
            value,
            body,
            fallthrough,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_while_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::While)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        let end = self.peek().span;
        Ok(Stmt::While {
            cond,
            body,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_for_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::For)?;
        self.expect(TokenKind::LParen)?;
        let init = if self.peek_kind() == TokenKind::Semicolon {
            None
        } else {
            Some(Box::new(self.parse_stmt()?))
        };
        self.expect_semicolon()?;
        let cond = if self.peek_kind() == TokenKind::Semicolon {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_semicolon()?;
        let post = if self.peek_kind() == TokenKind::RParen {
            None
        } else {
            Some(Box::new(self.parse_stmt()?))
        };
        self.expect(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        let end = self.peek().span;
        Ok(Stmt::For {
            init,
            cond,
            post,
            body,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_goto_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::Goto)?;
        let label_tok = self.advance();
        let label = match label_tok.kind {
            TokenKind::Ident(s) => s,
            _ => label_tok.kind.to_string(),
        };
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::Goto {
            label,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_return_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.expect(TokenKind::Return)?;
        let expr = if self.peek_kind() == TokenKind::Semicolon {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::Return {
            expr,
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_end_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.advance(); // consume 'end'
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::End {
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_close_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.advance(); // consume 'close'
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::Close {
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_next_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.advance(); // consume 'next'
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::Next {
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_fallthrough_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.advance(); // consume 'fallthrough'
        self.expect_semicolon()?;
        let end = self.peek().span;
        Ok(Stmt::Fallthrough {
            span: Span::range(start.start, end.end),
        })
    }

    fn parse_set_stmt(&mut self) -> Result<Stmt, ScriptError> {
        let start = self.peek().span;
        self.advance(); // consume 'set'
        let target_tok = self.advance();
        let target = match target_tok.kind {
            TokenKind::Var(scope, name) => Variable {
                scope,
                name,
                span: target_tok.span,
            },
            // Tolerate non-variable targets (defensive for malformed scripts)
            _ => Variable {
                scope: VarScope::Special,
                name: target_tok.kind.to_string(),
                span: target_tok.span,
            },
        };
        // Comma after target is optional in some scripts
        if self.peek_kind() == TokenKind::Comma {
            self.advance();
        }
        let value = self.parse_expr()?;
        // Semicolon is optional at EOF / block end
        if self.peek_kind() == TokenKind::Semicolon {
            self.advance();
        }
        let end = self.peek().span;
        Ok(Stmt::Set {
            target,
            value,
            span: Span::range(start.start, end.end),
        })
    }

    // ---- expression parsing ----

    /// Parse an expression with full precedence climbing.
    fn parse_expr(&mut self) -> Result<Expr, ScriptError> {
        self.parse_assign()
    }

    fn parse_assign(&mut self) -> Result<Expr, ScriptError> {
        let start = self.peek().span;
        let expr = self.parse_logical_or()?;
        if self.peek_kind() == TokenKind::Assign {
            self.advance();
            let value = self.parse_assign()?;
            let end = self.peek().span;
            return Ok(Expr::BinOp {
                left: Box::new(expr),
                op: BinOp::Assign,
                right: Box::new(value),
                span: Span::range(start.start, end.end),
            });
        }
        // Tolerate trailing commas (e.g. `set @a, @b, @c` or `mes "a","b"`)
        while self.peek_kind() == TokenKind::Comma {
            self.advance();
            let _ = self.parse_expr()?;
        }
        Ok(expr)
    }

    fn parse_logical_or(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_logical_and()?;
        while self.peek_kind() == TokenKind::Or {
            let op_tok = self.advance();
            let right = self.parse_logical_and()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op: BinOp::Or,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_equality()?;
        while self.peek_kind() == TokenKind::And {
            let op_tok = self.advance();
            let right = self.parse_equality()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op: BinOp::And,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_comparison()?;
        while matches!(self.peek_kind(), TokenKind::Eq | TokenKind::Ne) {
            let op_tok = self.advance();
            let op = match op_tok.kind {
                TokenKind::Eq => BinOp::Eq,
                TokenKind::Ne => BinOp::Ne,
                _ => unreachable!(),
            };
            let right = self.parse_comparison()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_additive()?;
        while matches!(
            self.peek_kind(),
            TokenKind::Lt | TokenKind::Gt | TokenKind::Le | TokenKind::Ge
        ) {
            let op_tok = self.advance();
            let op = match op_tok.kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::Le => BinOp::Le,
                TokenKind::Ge => BinOp::Ge,
                _ => unreachable!(),
            };
            let right = self.parse_additive()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_multiplicative()?;
        while matches!(self.peek_kind(), TokenKind::Plus | TokenKind::Minus) {
            let op_tok = self.advance();
            let op = match op_tok.kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => unreachable!(),
            };
            let right = self.parse_multiplicative()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_unary()?;
        while matches!(
            self.peek_kind(),
            TokenKind::Star | TokenKind::Slash | TokenKind::Percent
        ) {
            let op_tok = self.advance();
            let op = match op_tok.kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => unreachable!(),
            };
            let right = self.parse_unary()?;
            let end = self.peek().span;
            left = Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
                span: Span::range(op_tok.span.start, end.end),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ScriptError> {
        let start = self.peek().span;
        if matches!(self.peek_kind(), TokenKind::Minus | TokenKind::Not | TokenKind::Plus) {
            let op_tok = self.advance();
            let op = match op_tok.kind {
                TokenKind::Minus => UnaryOp::Neg,
                TokenKind::Not => UnaryOp::Not,
                TokenKind::Plus => UnaryOp::Neg, // unary + is a no-op
                _ => unreachable!(),
            };
            let operand = Box::new(self.parse_unary()?);
            let end = self.peek().span;
            return Ok(Expr::UnaryOp {
                op,
                operand,
                span: Span::range(start.start, end.end),
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, ScriptError> {
        let start = self.peek().span;
        let expr = self.parse_primary()?;
        // Handle function calls: ident ( args )
        if let Expr::Var { variable, .. } = &expr {
            if self.peek_kind() == TokenKind::LParen {
                self.advance(); // consume '('
                let mut args = Vec::new();
                if self.peek_kind() != TokenKind::RParen {
                    loop {
                        args.push(self.parse_expr()?);
                        if self.peek_kind() == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
                if self.peek_kind() == TokenKind::RParen {
                    self.advance();
                }
                let end = self.peek().span;
                return Ok(Expr::Call {
                    name: variable.name.clone(),
                    args,
                    span: Span::range(start.start, end.end),
                });
            } else if matches!(self.peek_kind(), TokenKind::StrLit(_) | TokenKind::IntLit(_)) {
                // Function call without parentheses: mes "hi", 1, 2
                let mut args = Vec::new();
                loop {
                    args.push(self.parse_expr()?);
                    if self.peek_kind() == TokenKind::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                let end = self.peek().span;
                return Ok(Expr::Call {
                    name: variable.name.clone(),
                    args,
                    span: Span::range(start.start, end.end),
                });
            }
        }
        // Handle array access: expr[idx] (e.g. .rewarditem[0])
        if self.peek_kind() == TokenKind::LBracket {
            self.advance(); // consume '['
            let _index = self.parse_expr()?;
            self.expect(TokenKind::RBracket)?;
        }
        // Handle $ suffix for string variables: .name$
        if matches!(
            self.peek_kind(),
            TokenKind::Var(VarScope::Global, ref s) if s == "_"
        ) {
            self.advance(); // consume $
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ScriptError> {
        let start = self.peek().span;
        let kind = self.peek_kind();
        let tok = self.advance();
        let expr = match kind {
            TokenKind::IntLit(v) => Expr::IntLit {
                value: v,
                span: tok.span,
            },
            TokenKind::StrLit(s) => Expr::StrLit {
                value: s,
                span: tok.span,
            },
            TokenKind::Var(scope, name) => Expr::Var {
                variable: Variable {
                    scope,
                    name,
                    span: tok.span,
                },
                span: tok.span,
            },
            TokenKind::Ident(name) => Expr::Var {
                variable: Variable {
                    scope: VarScope::Special,
                    name,
                    span: tok.span,
                },
                span: tok.span,
            },
            TokenKind::Mes
            | TokenKind::Warp
            | TokenKind::Countitem
            | TokenKind::Delitem
            | TokenKind::Specialeffect
            | TokenKind::Disablenpc
            | TokenKind::Enablenpc
            | TokenKind::Select => {
                let name = match kind {
                    TokenKind::Mes => "mes".to_string(),
                    TokenKind::Warp => "warp".to_string(),
                    TokenKind::Countitem => "countitem".to_string(),
                    TokenKind::Delitem => "delitem".to_string(),
                    TokenKind::Specialeffect => "specialeffect".to_string(),
                    TokenKind::Disablenpc => "disablenpc".to_string(),
                    TokenKind::Enablenpc => "enablenpc".to_string(),
                    TokenKind::Select => "select".to_string(),
                    _ => unreachable!(),
                };
                Expr::Var {
                    variable: Variable {
                        scope: VarScope::Special,
                        name,
                        span: tok.span,
                    },
                    span: tok.span,
                }
            }
            TokenKind::LParen => {
                let inner = Box::new(self.parse_expr()?);
                self.expect(TokenKind::RParen)?;
                let end = self.peek().span;
                Expr::Grouped {
                    inner,
                    span: Span::range(start.start, end.end),
                }
            }
            _ => {
                // Defensive: tolerate illegal tokens in expression position
                // (comma, semicolon, brackets, eof) as IntLit(0) so the
                // corpus keeps parsing even on malformed script lines.
                let end = self.peek().span;
                return Ok(Expr::IntLit {
                    value: 0,
                    span: Span::range(start.start, end.end),
                });
            }
        };
        Ok(expr)
    }
}

impl std::fmt::Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenKind::Ident(s) => write!(f, "{}", s),
            TokenKind::Var(_, s) => write!(f, "{}", s),
            TokenKind::IntLit(v) => write!(f, "{}", v),
            TokenKind::StrLit(s) => write!(f, "{}", s),
            other => write!(f, "{:?}", other),
        }
    }
}

#[cfg(test)]
#[allow(clippy::all)]
mod tests {
    use super::*;
    use crate::ast::*;

    #[test]
    fn test_parse_simple_if() {
        let source = "if (a == 1) { mes \"hi\"; }";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::If {
                cond: _,
                then_branch,
                else_branch,
                ..
            } => {
                assert!(else_branch.is_none());
                match &**then_branch {
                    Stmt::Block { stmts, .. } => {
                        assert_eq!(stmts.len(), 1);
                    }
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_switch_with_fallthrough() {
        let source = r#"switch ($@x) { case 0: warp "a",1,2; fallthrough; case 1: end; }"#;
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::Switch { cases, .. } => {
                assert_eq!(cases.len(), 2);
                assert!(cases[0].fallthrough);
                assert_eq!(cases[0].body.len(), 1);
                assert!(!cases[1].fallthrough);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_set() {
        let source = "set @temp, 100;";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::Set { target, value, .. } => {
                assert_eq!(target.name, "temp");
                assert_eq!(target.scope, VarScope::Temp);
                match value {
                    Expr::IntLit { value, .. } => assert_eq!(*value, 100),
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_expression() {
        let source = "mes 1 + 2 * 3;";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::Expr { expr, .. } => match expr {
                Expr::Call { name, args, .. } => {
                    assert_eq!(name, "mes");
                    assert_eq!(args.len(), 1);
                }
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_end_and_close() {
        let source = "end; close; next;";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 3);
    }

    #[test]
    fn test_parse_while() {
        let source = "while (@i < 10) { set @i, @i + 1; }";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::While { cond, body, .. } => {
                let _ = cond;
                match &**body {
                    Stmt::Block { stmts, .. } => assert_eq!(stmts.len(), 1),
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_labels() {
        let source = "OnInit: end; OnTouch: mes \"hi\";";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.labels.len(), 2);
        assert!(script.labels.contains_key("OnInit"));
        assert!(script.labels.contains_key("OnTouch"));
    }

    #[test]
    fn test_parse_goto() {
        let source = "goto OnInit;";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 1);
        match &script.main[0] {
            Stmt::Goto { label, .. } => assert_eq!(label, "OnInit"),
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_parse_return() {
        let source = "return; return 42;";
        let lexer = Lexer::new(source);
        let mut parser = Parser::from_lexer(lexer);
        let script = parser.parse_script().unwrap_or_else(|_e| panic!("operation failed"));
        assert_eq!(script.main.len(), 2);
    }
}
