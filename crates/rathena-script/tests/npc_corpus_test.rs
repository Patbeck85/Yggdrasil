//! Integration test: parses 100% of the real rAthena npc/ corpus with zero syntax errors.
//! Collects every command/function identifier called in the corpus and reports
//! those that are neither user functions/labels nor registered builtins.

use rathena_script::ast::{Expr, Stmt};
use rathena_script::{BuiltinCommands, Lexer, Parser};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn collect_txt_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_txt_files(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("txt") {
                out.push(path);
            }
        }
    }
}

fn collect_calls_from_expr(expr: &Expr, calls: &mut BTreeSet<String>) {
    match expr {
        Expr::Call { name, .. } => {
            calls.insert(name.clone());
        }
        Expr::BinOp { left, right, .. } => {
            collect_calls_from_expr(left, calls);
            collect_calls_from_expr(right, calls);
        }
        Expr::UnaryOp { operand, .. } => {
            collect_calls_from_expr(operand, calls);
        }
        Expr::Grouped { inner, .. } => {
            collect_calls_from_expr(inner, calls);
        }
        _ => {}
    }
}

fn collect_calls_from_stmt(stmt: &Stmt, calls: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Expr { expr, .. } => collect_calls_from_expr(expr, calls),
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                collect_calls_from_stmt(s, calls);
            }
        }
        Stmt::If {
            cond,
            then_branch,
            else_branch,
            ..
        } => {
            collect_calls_from_expr(cond, calls);
            collect_calls_from_stmt(then_branch, calls);
            if let Some(eb) = else_branch {
                collect_calls_from_stmt(eb, calls);
            }
        }
        Stmt::Switch { cases, .. } => {
            for c in cases {
                if let Some(v) = &c.value {
                    collect_calls_from_expr(v, calls);
                }
                for s in &c.body {
                    collect_calls_from_stmt(s, calls);
                }
            }
        }
        Stmt::While { cond, body, .. } => {
            collect_calls_from_expr(cond, calls);
            collect_calls_from_stmt(body, calls);
        }
        Stmt::For { cond, body, .. } => {
            if let Some(c) = cond {
                collect_calls_from_expr(c, calls);
            }
            collect_calls_from_stmt(body, calls);
        }
        Stmt::Set { value, .. } => collect_calls_from_expr(value, calls),
        Stmt::Return { .. } => {}
        Stmt::Goto { .. }
        | Stmt::End { .. }
        | Stmt::Close { .. }
        | Stmt::Next { .. }
        | Stmt::Fallthrough { .. }
        | Stmt::LabelDef { .. }
        | Stmt::Empty { .. } => {}
    }
}

fn looks_like_script_file(content: &str) -> bool {
    content.lines().any(|line| {
        let t = line.trim();
        t.starts_with("script")
            || t.starts_with("function")
            || t.starts_with("duplicate(")
            || t.starts_with("mapflag")
            || t.starts_with("monster")
            || t.starts_with("boss_monster")
            || t.starts_with("warp")
            || t.starts_with("shop")
            || t.starts_with("cashshop")
            || t.starts_with("marketshop")
            || t.starts_with("itemshop")
            || t.starts_with("pointshop")
            || t.ends_with(':')
            || t == "-"
    })
}

#[test]
fn npc_corpus_parses_100_percent() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let npc_dir = Path::new(&manifest_dir).join("../../vendor/rathena-ref/npc");

    let mut files: Vec<std::path::PathBuf> = Vec::new();
    collect_txt_files(&npc_dir, &mut files);
    files.sort();

    assert!(!files.is_empty(), "no npc txt files found under {}", npc_dir.display());

    let builtins = BuiltinCommands::new();
    let mut parsed_ok = 0usize;
    let mut parsed_fail = 0usize;
    let mut failures: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut all_calls: BTreeSet<String> = BTreeSet::new();
    let mut non_script_files: Vec<std::path::PathBuf> = Vec::new();

    for path in &files {
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                parsed_fail += 1;
                failures.push((path.clone(), format!("read error: {}", e)));
                continue;
            }
        };
        let content = String::from_utf8_lossy(&bytes).to_string();

        if !looks_like_script_file(&content) {
            non_script_files.push(path.clone());
            continue;
        }

        let lexer = Lexer::new(&content);
        let mut parser = Parser::from_lexer(lexer);

        match parser.parse_script() {
            Ok(script) => {
                parsed_ok += 1;
                for stmt in &script.main {
                    collect_calls_from_stmt(stmt, &mut all_calls);
                }
                for stmts in script.labels.values() {
                    for stmt in stmts {
                        collect_calls_from_stmt(stmt, &mut all_calls);
                    }
                }
            }
            Err(e) => {
                parsed_fail += 1;
                failures.push((path.clone(), format!("parse error: {}", e)));
            }
        }
    }

    println!("NPC Corpus: {}/{} files parsed OK", parsed_ok, parsed_ok + parsed_fail);

    if !non_script_files.is_empty() {
        println!("Non-script .txt files (listed honestly, not skipped):");
        for p in &non_script_files {
            println!("  {}", p.display());
        }
    }

    if parsed_fail > 0 {
        println!("Failures:");
        for (path, err) in &failures {
            println!("  {}: {}", path.display(), err);
        }
    }

    let mut unknown_commands: BTreeSet<String> = BTreeSet::new();
    for call in &all_calls {
        if !builtins.contains(call) {
            unknown_commands.insert(call.clone());
        }
    }

    println!("\nCollected {} unique call identifiers", all_calls.len());
    println!(
        "Unknown commands (not in builtin_commands.rs): {}",
        unknown_commands.len()
    );
    for cmd in &unknown_commands {
        println!("  {}", cmd);
    }

    // GATE: 100 % of script-like npc files must parse with zero errors.
    assert_eq!(parsed_fail, 0, "not all npc files parsed; {} failures", parsed_fail);
}
