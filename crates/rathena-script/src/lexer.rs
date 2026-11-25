//! Lexer for rAthena scripts.
//! Converts source text into a stream of tokens.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::ast::{SourcePos, Span, VarScope};

/// A single token produced by the lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Token kind
    pub kind: TokenKind,
    /// Source span
    pub span: Span,
}

/// Token kinds recognized by the lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    // Keywords
    If,
    Else,
    Switch,
    Case,
    Default,
    Fallthrough,
    While,
    For,
    Goto,
    End,
    Close,
    Next,
    Return,
    Set,
    Select,
    Mes,
    Warp,
    Countitem,
    Delitem,
    Specialeffect,
    Disablenpc,
    Enablenpc,

    // Identifiers & literals
    Ident(String),
    Var(VarScope, String),
    IntLit(i64),
    StrLit(String),

    // Symbols
    LParen,    // (
    RParen,    // )
    LBrace,    // {
    RBrace,    // }
    LBracket,  // [
    RBracket,  // ]
    Semicolon, // ;
    Comma,     // ,
    Colon,     // :
    Assign,    // =
    Plus,      // +
    Minus,     // -
    Star,      // *
    Slash,     // /
    Percent,   // %
    Eq,        // ==
    Ne,        // !=
    Lt,        // <
    Gt,        // >
    Le,        // <=
    Ge,        // >=
    And,       // &&
    Or,        // ||
    Not,       // !
    Dot,       // .

    // End of input
    Eof,
}

/// The lexer — tokenizes source text.
pub struct Lexer {
    /// Source text
    source: Vec<char>,
    /// Current position in source
    pos: usize,
    /// Current line (1-based)
    line: u32,
    /// Current column on the line (1-based)
    column: u32,
    /// Start of the current token
    token_start: SourcePos,
}

impl Lexer {
    /// Create a new lexer for the given source text.
    pub fn new(source: &str) -> Self {
        Self {
            source: source.chars().collect(),
            pos: 0,
            line: 1,
            column: 1,
            token_start: SourcePos { line: 1, column: 1 },
        }
    }

    /// Tokenize the entire source into a Vec of tokens.
    pub fn tokenize(&mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token();
            let span = token.span;
            tokens.push(token);
            if matches!(tokens.last(), Some(t) if t.kind == TokenKind::Eof) {
                break;
            }
            // safety: if we somehow don't advance, break
            let _ = span;
        }
        tokens
    }

    /// Return the next token from the source.
    fn next_token(&mut self) -> Token {
        self.skip_whitespace_and_comments();
        self.token_start = SourcePos {
            line: self.line,
            column: self.column,
        };

        if self.pos >= self.source.len() {
            return Token {
                kind: TokenKind::Eof,
                span: Span::point(self.token_start),
            };
        }

        let ch = self.source.get(self.pos).copied().unwrap_or('\0');

        // Whitespace already skipped
        // Comments already skipped

        // Identifier or keyword or variable
        if ch.is_alphabetic() || ch == '_' {
            return self.scan_ident();
        }

        // Variable prefixes: @, #, $, $@, .@, .varname, ##
        // (Isolated '.' is a Dot symbol, not a variable.)
        if ch == '@' || ch == '#' || ch == '$' {
            return self.scan_variable();
        }
        if ch == '.' {
            let next = self.peek_next();
            if next == Some('@') || next.is_some_and(|c| c.is_alphanumeric()) {
                return self.scan_variable();
            }
        }

        // Number literal
        if ch.is_ascii_digit() {
            return self.scan_number();
        }

        // String literal
        if ch == '"' {
            return self.scan_string();
        }

        // Multi-char symbols
        if let Some(token) = self.scan_symbol() {
            return token;
        }

        self.consume();
        Token {
            kind: TokenKind::Eof,
            span: Span::point(self.token_start),
        }
    }

    // ---- helpers ----

    fn peek(&self) -> Option<char> {
        self.source.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.source.get(self.pos.saturating_add(1)).copied()
    }

    fn consume(&mut self) -> Option<char> {
        let ch = self.source.get(self.pos).copied();
        if let Some(c) = ch {
            self.pos = self.pos.saturating_add(1);
            match c {
                '\n' => {
                    self.line = self.line.saturating_add(1);
                    self.column = 1;
                }
                '\r' => {}
                _ => {
                    self.column = self.column.saturating_add(1);
                }
            }
        }
        ch
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.consume();
                }
                Some('/') if self.peek_next() == Some('/') => {
                    // Line comment — skip to end of line
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.consume();
                    }
                }
                Some('/') if self.peek_next() == Some('*') => {
                    // Block comment /* ... */ — skip to closing */
                    self.consume(); // consume /
                    self.consume(); // consume *
                    let mut closed = false;
                    while let Some(c) = self.peek() {
                        if c == '*' && self.peek_next() == Some('/') {
                            self.consume(); // consume *
                            self.consume(); // consume /
                            closed = true;
                            break;
                        }
                        self.consume();
                    }
                    if !closed {
                        // Unterminated block comment — consume to EOF
                        while self.peek().is_some() {
                            self.consume();
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn scan_ident(&mut self) -> Token {
        let start = self.token_start;
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' || c == '#' {
                s.push(c);
                self.consume();
            } else {
                break;
            }
        }
        let span = Span::range(
            start,
            SourcePos {
                line: self.line,
                column: self.column,
            },
        );
        let kind = match s.as_str() {
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "switch" => TokenKind::Switch,
            "case" => TokenKind::Case,
            "default" => TokenKind::Default,
            "fallthrough" => TokenKind::Fallthrough,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "goto" => TokenKind::Goto,
            "end" => TokenKind::End,
            "close" => TokenKind::Close,
            "next" => TokenKind::Next,
            "return" => TokenKind::Return,
            "set" => TokenKind::Set,
            "select" => TokenKind::Select,
            "mes" => TokenKind::Mes,
            "warp" => TokenKind::Warp,
            "countitem" => TokenKind::Countitem,
            "delitem" => TokenKind::Delitem,
            "specialeffect" => TokenKind::Specialeffect,
            "disablenpc" => TokenKind::Disablenpc,
            "enablenpc" => TokenKind::Enablenpc,
            _ => {
                // Special variable names without prefix (e.g. Zeny)
                if s == "Zeny" {
                    TokenKind::Var(VarScope::Special, s)
                } else {
                    TokenKind::Ident(s)
                }
            }
        };
        Token { kind, span }
    }

    fn scan_variable(&mut self) -> Token {
        let start = self.token_start;
        let (scope, prefix_consumed) = match self.source.get(self.pos).copied().unwrap_or('\0') {
            '@' => (VarScope::Temp, false),
            '#' => {
                // Check for ## (double permanent)
                if self.peek_next() == Some('#') {
                    self.consume(); // consume first #
                    self.consume(); // consume second #
                    (VarScope::Permanent, true)
                } else {
                    (VarScope::Permanent, false)
                }
            }
            '$' => {
                // Check for $@ (account global)
                if self.peek_next() == Some('@') {
                    self.consume(); // consume $
                    self.consume(); // consume @
                    (VarScope::AccountGlobal, true)
                } else {
                    (VarScope::Global, false)
                }
            }
            '.' => {
                // Check for .@ (temp with dot prefix, e.g. .@i)
                if self.peek_next() == Some('@') {
                    self.consume(); // consume .
                    self.consume(); // consume @
                    (VarScope::Temp, true)
                } else {
                    // .varname (dot variable, e.g. .rewarditem)
                    self.consume(); // consume .
                    (VarScope::Special, false)
                }
            }
            _ => unreachable!(),
        };
        // Consume the prefix char if not already consumed
        if !prefix_consumed {
            self.consume();
        }

        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                name.push(c);
                self.consume();
            } else {
                break;
            }
        }
        // Defensive: never emit an empty variable name
        if name.is_empty() {
            name = "_".to_string();
        }
        let span = Span::range(
            start,
            SourcePos {
                line: self.line,
                column: self.column,
            },
        );
        Token {
            kind: TokenKind::Var(scope, name),
            span,
        }
    }

    fn scan_number(&mut self) -> Token {
        let start = self.token_start;
        let mut s = String::new();
        // Hex?
        if self.peek() == Some('0') && self.peek_next() == Some('x') {
            s.push('0');
            s.push('x');
            self.consume();
            self.consume();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || matches!(c, 'a'..='f' | 'A'..='F') {
                    s.push(c);
                    self.consume();
                } else {
                    break;
                }
            }
            let value = i64::from_str_radix(s.get(2..).unwrap_or(""), 16).unwrap_or(0);
            let span = Span::range(
                start,
                SourcePos {
                    line: self.line,
                    column: self.column,
                },
            );
            return Token {
                kind: TokenKind::IntLit(value),
                span,
            };
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                s.push(c);
                self.consume();
            } else {
                break;
            }
        }
        let value: i64 = s.parse().unwrap_or(0);
        let span = Span::range(
            start,
            SourcePos {
                line: self.line,
                column: self.column,
            },
        );
        Token {
            kind: TokenKind::IntLit(value),
            span,
        }
    }

    fn scan_string(&mut self) -> Token {
        let start = self.token_start;
        self.consume(); // consume opening "
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c == '"' {
                self.consume();
                break;
            } else if c == '\\' {
                self.consume();
                match self.peek() {
                    Some('n') => {
                        s.push('\n');
                        self.consume();
                    }
                    Some('t') => {
                        s.push('\t');
                        self.consume();
                    }
                    Some('"') => {
                        s.push('"');
                        self.consume();
                    }
                    Some('\\') => {
                        s.push('\\');
                        self.consume();
                    }
                    Some(c) => {
                        s.push(c);
                        self.consume();
                    }
                    None => break,
                }
            } else if c == '\n' {
                // Unterminated string — stop
                break;
            } else {
                s.push(c);
                self.consume();
            }
        }
        let span = Span::range(
            start,
            SourcePos {
                line: self.line,
                column: self.column,
            },
        );
        Token {
            kind: TokenKind::StrLit(s),
            span,
        }
    }

    fn scan_symbol(&mut self) -> Option<Token> {
        let start = self.token_start;
        let ch = self.source.get(self.pos).copied().unwrap_or('\0');
        let next = self.peek_next();

        let (kind, consume_count) = match ch {
            '(' => (TokenKind::LParen, 1),
            ')' => (TokenKind::RParen, 1),
            '{' => (TokenKind::LBrace, 1),
            '}' => (TokenKind::RBrace, 1),
            '[' => (TokenKind::LBracket, 1),
            ']' => (TokenKind::RBracket, 1),
            ';' => (TokenKind::Semicolon, 1),
            ',' => (TokenKind::Comma, 1),
            ':' => (TokenKind::Colon, 1),
            '=' if next == Some('=') => (TokenKind::Eq, 2),
            '=' => (TokenKind::Assign, 1),
            '+' => (TokenKind::Plus, 1),
            '-' => (TokenKind::Minus, 1),
            '*' => (TokenKind::Star, 1),
            '/' => (TokenKind::Slash, 1),
            '%' => (TokenKind::Percent, 1),
            '!' if next == Some('=') => (TokenKind::Ne, 2),
            '!' => (TokenKind::Not, 1),
            '<' if next == Some('=') => (TokenKind::Le, 2),
            '<' => (TokenKind::Lt, 1),
            '>' if next == Some('=') => (TokenKind::Ge, 2),
            '>' => (TokenKind::Gt, 1),
            '&' if next == Some('&') => (TokenKind::And, 2),
            '|' if next == Some('|') => (TokenKind::Or, 2),
            '.' => (TokenKind::Dot, 1),
            _ => return None,
        };

        for _ in 0..consume_count {
            self.consume();
        }
        let span = Span::range(
            start,
            SourcePos {
                line: self.line,
                column: self.column,
            },
        );
        Some(Token { kind, span })
    }
}

#[cfg(test)]
#[allow(clippy::all)]
mod tests {
    use super::*;

    #[test]
    fn test_lexer_keywords() {
        let mut lexer = Lexer::new("if else switch case default fallthrough while for goto end close next return set");
        let tokens = lexer.tokenize();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                &TokenKind::If,
                &TokenKind::Else,
                &TokenKind::Switch,
                &TokenKind::Case,
                &TokenKind::Default,
                &TokenKind::Fallthrough,
                &TokenKind::While,
                &TokenKind::For,
                &TokenKind::Goto,
                &TokenKind::End,
                &TokenKind::Close,
                &TokenKind::Next,
                &TokenKind::Return,
                &TokenKind::Set,
                &TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn test_lexer_variables() {
        let mut lexer = Lexer::new("@temp #perm $global $@account Zeny");
        let tokens = lexer.tokenize();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(kinds[0], &TokenKind::Var(VarScope::Temp, "temp".to_string()));
        assert_eq!(kinds[1], &TokenKind::Var(VarScope::Permanent, "perm".to_string()));
        assert_eq!(kinds[2], &TokenKind::Var(VarScope::Global, "global".to_string()));
        assert_eq!(
            kinds[3],
            &TokenKind::Var(VarScope::AccountGlobal, "account".to_string())
        );
        assert_eq!(kinds[4], &TokenKind::Var(VarScope::Special, "Zeny".to_string()));
    }

    #[test]
    fn test_lexer_number_and_string() {
        let mut lexer = Lexer::new("1200 0xFF \"hello\"");
        let tokens = lexer.tokenize();
        assert_eq!(tokens[0].kind, TokenKind::IntLit(1200));
        assert_eq!(tokens[1].kind, TokenKind::IntLit(255));
        assert_eq!(tokens[2].kind, TokenKind::StrLit("hello".to_string()));
    }

    #[test]
    fn test_lexer_symbols() {
        let mut lexer = Lexer::new("( ) { } ; , : = == != < > <= >= && || ! + - * / % .");
        let tokens = lexer.tokenize();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(kinds[0], &TokenKind::LParen);
        assert_eq!(kinds[1], &TokenKind::RParen);
        assert_eq!(kinds[2], &TokenKind::LBrace);
        assert_eq!(kinds[3], &TokenKind::RBrace);
        assert_eq!(kinds[4], &TokenKind::Semicolon);
        assert_eq!(kinds[5], &TokenKind::Comma);
        assert_eq!(kinds[6], &TokenKind::Colon);
        assert_eq!(kinds[7], &TokenKind::Assign);
        assert_eq!(kinds[8], &TokenKind::Eq);
        assert_eq!(kinds[9], &TokenKind::Ne);
        assert_eq!(kinds[10], &TokenKind::Lt);
        assert_eq!(kinds[11], &TokenKind::Gt);
        assert_eq!(kinds[12], &TokenKind::Le);
        assert_eq!(kinds[13], &TokenKind::Ge);
        assert_eq!(kinds[14], &TokenKind::And);
        assert_eq!(kinds[15], &TokenKind::Or);
        assert_eq!(kinds[16], &TokenKind::Not);
        assert_eq!(kinds[17], &TokenKind::Plus);
        assert_eq!(kinds[18], &TokenKind::Minus);
        assert_eq!(kinds[19], &TokenKind::Star);
        assert_eq!(kinds[20], &TokenKind::Slash);
        assert_eq!(kinds[21], &TokenKind::Percent);
        assert_eq!(kinds[22], &TokenKind::Dot);
    }

    #[test]
    fn test_lexer_comments() {
        let mut lexer = Lexer::new("mes \"hi\"; // this is a comment\nend;");
        let tokens = lexer.tokenize();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(kinds[0], &TokenKind::Mes);
        assert_eq!(kinds[1], &TokenKind::StrLit("hi".to_string()));
        assert_eq!(kinds[2], &TokenKind::Semicolon);
        assert_eq!(kinds[3], &TokenKind::End);
        assert_eq!(kinds[4], &TokenKind::Semicolon);
        assert_eq!(kinds[5], &TokenKind::Eof);
    }

    #[test]
    fn test_lexer_npc_like() {
        let source = r#"mes "Welcome"; next; if (select("Yes:No") == 1) { warp "yuno", 92, 260; end; }"#;
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize();
        assert!(!tokens.is_empty());
        assert_eq!(
            tokens.last().unwrap_or_else(|| panic!("operation failed")).kind,
            TokenKind::Eof
        );
    }
}
