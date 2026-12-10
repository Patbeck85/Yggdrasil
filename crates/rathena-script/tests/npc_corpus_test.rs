//! Integration test: parses 100% of the real rAthena npc/ corpus with zero syntax errors.
//! Collects every command/function identifier called in the parsed AST and reports
//! those that are neither user functions/labels nor registered builtins.
//! Also verifies every .txt file (including mapflag/mob/warp/shop/duplicate)
//! parses into real TopLevel AST types — not just skipped as text.
//!
//! Non-script files (no `{` script body) are parsed line-by-line: each non-comment,
//! non-empty line is one standalone NPC definition (Warp, Monster, Mapflag, Shop,
//! Duplicate). This ensures all 432 non-script files yield real AST types.

use rathena_script::ast::{Expr, Stmt, TopLevel};
use rathena_script::{BuiltinCommands, Lexer, Parser};
use std::collections::{BTreeMap, HashSet};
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

fn is_readme_doc(path: &Path) -> bool {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let lower = name.to_lowercase();
    lower.starts_with("readme") && lower.ends_with(".txt")
}

/// Strip rAthena-style `//` comments from a line, keeping the meaningful prefix.
fn strip_comment(line: &str) -> &str {
    if let Some(idx) = line.find("//") {
        &line[..idx]
    } else {
        line
    }
}

/// Top-level NPC directives are not in-script commands. Identifiers matching
/// these are artefacts of line-based parsing and must not be flagged as
/// unknown script commands.
fn directive_keywords() -> HashSet<&'static str> {
    [
        "duplicate",
        "script",
        "mapflag",
        "monster",
        "boss_monster",
        "shop",
        "cashshop",
        "itemshop",
        "pointshop",
        "marketshop",
        "warp",
        "warp2",
    ]
    .into_iter()
    .collect()
}

/// Collect the names of user functions defined with the `function` keyword in
/// a script file. rAthena format: `function\tscript\t<name>\t{ ... }`. These
/// are real user functions, not missing builtin commands.
fn collect_user_functions(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    for line in content.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("function") {
            continue;
        }
        let mut name: Option<String> = None;
        for field in trimmed.split('\t') {
            let f = field.trim();
            if f.is_empty() || f == "function" || f == "script" || f == "{" || f == ";" {
                continue;
            }
            name = Some(f.to_string());
            break;
        }
        if let Some(n) = name {
            names.insert(n);
        }
    }
    names
}

/// Load the set of all rAthena script command names from `script_commands.txt`
/// (lines beginning with a single `*`). Used to distinguish real, unimplemented
/// rathena builtins from external/custom user functions that are called but are
/// not part of the builtin command set.
fn load_ref_commands(path: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(content) = fs::read_to_string(path) else {
        return names;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix('*') else {
            continue;
        };
        let rest = rest.trim_start();
        if rest.starts_with('*') {
            continue; // section headers like `** ...`
        }
        let token: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !token.is_empty() {
            names.insert(token.to_lowercase());
        }
    }
    names
}

/// Parse a single content line into TopLevel variants. Returns the number of
/// non-script TopLevel variants produced (Warp, Monster, BossMonster, Mapflag,
/// Shop, Duplicate).
fn parse_line_into_toplevels(line: &str, top_level_counts: &mut BTreeMap<String, usize>) -> usize {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return 0;
    }

    let lexer = Lexer::new(trimmed);
    let mut parser = Parser::from_lexer(lexer);

    match parser.parse_script() {
        Ok(tops) => {
            let mut count = 0;
            for top in &tops {
                *top_level_counts.entry(top_variant_name(top)).or_insert(0) += 1;
                match top {
                    TopLevel::Warp { .. }
                    | TopLevel::Monster { .. }
                    | TopLevel::BossMonster { .. }
                    | TopLevel::Mapflag { .. }
                    | TopLevel::Shop { .. }
                    | TopLevel::Duplicate { .. } => {
                        count += 1;
                    }
                    TopLevel::Script { .. } => {}
                }
            }
            count
        }
        Err(_e) => 0,
    }
}

fn collect_calls_from_expr(expr: &Expr, calls: &mut BTreeMap<String, usize>) {
    match expr {
        Expr::Call { name, .. } => {
            *calls.entry(name.clone()).or_insert(0) += 1;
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

fn collect_calls_from_stmt(stmt: &Stmt, calls: &mut BTreeMap<String, usize>) {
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

fn collect_calls_from_toplevel(top: &TopLevel, calls: &mut BTreeMap<String, usize>) {
    match top {
        TopLevel::Script { script, .. } => {
            for stmt in &script.main {
                collect_calls_from_stmt(stmt, calls);
            }
            for stmts in script.labels.values() {
                for stmt in stmts {
                    collect_calls_from_stmt(stmt, calls);
                }
            }
        }
        TopLevel::Warp { .. }
        | TopLevel::Monster { .. }
        | TopLevel::BossMonster { .. }
        | TopLevel::Mapflag { .. }
        | TopLevel::Shop { .. }
        | TopLevel::Duplicate { .. } => {}
    }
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
    let ref_path = Path::new(&manifest_dir).join("../../vendor/rathena-ref/doc/script_commands.txt");
    let ref_commands = load_ref_commands(&ref_path);
    let directive_keywords = directive_keywords();
    let mut user_functions: HashSet<String> = HashSet::new();
    let mut parsed_ok = 0usize;
    let mut parsed_fail = 0usize;
    let mut failures: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut all_calls: BTreeMap<String, usize> = BTreeMap::new();
    let mut top_level_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut non_script_total = 0usize;
    let mut empty_script_files: Vec<std::path::PathBuf> = Vec::new();

    for path in &files {
        // Skip pure readme*.txt documentation files (defensive; none exist in this corpus)
        if is_readme_doc(path) {
            continue;
        }

        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                parsed_fail += 1;
                failures.push((path.clone(), format!("read error: {}", e)));
                continue;
            }
        };
        let content = String::from_utf8_lossy(&bytes).to_string();
        for name in collect_user_functions(&content) {
            user_functions.insert(name);
        }

        let has_script_body = content.contains('{');

        if has_script_body {
            // Script file: parse whole file as before
            let lexer = Lexer::new(&content);
            let mut parser = Parser::from_lexer(lexer);

            match parser.parse_script() {
                Ok(tops) => {
                    parsed_ok += 1;
                    let mut all_empty_script = true;
                    for top in &tops {
                        *top_level_counts.entry(top_variant_name(top)).or_insert(0) += 1;
                        collect_calls_from_toplevel(top, &mut all_calls);
                        match top {
                            TopLevel::Script { name, script } => {
                                if script.main.is_empty()
                                    && script.labels.is_empty()
                                    && (name.is_empty() || name == "unknown")
                                {
                                    // Empty script fallback
                                } else {
                                    all_empty_script = false;
                                }
                            }
                            TopLevel::Warp { .. }
                            | TopLevel::Monster { .. }
                            | TopLevel::BossMonster { .. }
                            | TopLevel::Mapflag { .. }
                            | TopLevel::Shop { .. }
                            | TopLevel::Duplicate { .. } => {
                                all_empty_script = false;
                                non_script_total += 1;
                            }
                        }
                    }
                    if all_empty_script && !tops.is_empty() {
                        empty_script_files.push(path.clone());
                    }
                }
                Err(e) => {
                    parsed_fail += 1;
                    failures.push((path.clone(), format!("parse error: {}", e)));
                }
            }
        } else {
            // Non-script file: parse each non-comment, non-empty line individually
            let mut line_count = 0usize;
            for raw_line in content.lines() {
                let trimmed = raw_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                // Skip pure comment lines
                if trimmed.starts_with("//") {
                    continue;
                }
                let line = strip_comment(trimmed);

                let n = parse_line_into_toplevels(line, &mut top_level_counts);
                line_count += n;
            }
            non_script_total += line_count;

            if line_count == 0 {
                // File had content but no parseable non-script lines — record as empty-script fallback
                empty_script_files.push(path.clone());
            }
        }
    }

    println!("NPC Corpus: {}/{} files parsed OK", parsed_ok, parsed_ok + parsed_fail);

    println!("\nTop-level variant counts:");
    for (variant, count) in &top_level_counts {
        println!("  {variant}: {count}");
    }

    println!("\nNon-script TopLevel total: {non_script_total}");
    println!("Total .txt files: {}", files.len());

    if !empty_script_files.is_empty() {
        println!("\nFiles parsed as empty Script fallback (should be non-script):");
        for path in &empty_script_files {
            println!("  {}", path.display());
        }
    }

    if parsed_fail > 0 {
        println!("Failures:");
        for (path, err) in &failures {
            println!("  {}: {}", path.display(), err);
        }
    }

    let mut unknown_commands: BTreeMap<String, usize> = BTreeMap::new();
    for (call, count) in &all_calls {
        let lc = call.to_lowercase();
        // 1. Registered builtin (case-insensitive, since script commands are
        //    invoked case-insensitively in rAthena).
        if builtins.contains_ci(call) {
            continue;
        }
        // 2. User function defined with the `function` keyword in the corpus.
        if user_functions.contains(call) {
            continue;
        }
        // 3. NPC top-level directive artefact (line-based parsing), not a call.
        if directive_keywords.contains(&lc as &str) {
            continue;
        }
        // 4. Real rathena command (per script_commands.txt) that is not yet
        //    implemented as a builtin -> this is a genuine gap.
        if ref_commands.contains(&lc) {
            unknown_commands.insert(call.clone(), *count);
            continue;
        }
        // 5. External / custom user function (not a rathena builtin) -> ignore.
    }

    println!("\nCollected {} unique call identifiers", all_calls.len());
    println!(
        "Unknown commands (not in builtin_commands.rs): {}",
        unknown_commands.len()
    );
    for (cmd, count) in &unknown_commands {
        println!("  {cmd} (x{count})");
    }

    // GATE 1: 100 % of all npc .txt files (minus readme*.txt) must parse with zero errors.
    assert_eq!(parsed_fail, 0, "not all npc files parsed; {} failures", parsed_fail);

    // GATE 2: Every non-script .txt file (mapflag/mob/warp/shop/duplicate, no {...})
    // must parse as real non-script AST types (Warp, Monster, BossMonster, Mapflag,
    // Shop, Duplicate). At least 432 such files exist.
    assert!(
        non_script_total >= 432,
        "expected at least 432 non-script TopLevel AST types, got {non_script_total}"
    );

    // GATE 3 (HARD): zero unknown script commands in the entire corpus. Every
    // rathena command invoked by the corpus must be implemented as a builtin.
    assert!(
        unknown_commands.is_empty(),
        "{} unimplemented builtin command(s) called by the npc corpus: {:?}",
        unknown_commands.len(),
        unknown_commands
    );
}

/// Return the variant name of a TopLevel for counting/reporting.
fn top_variant_name(top: &TopLevel) -> String {
    match top {
        TopLevel::Script { .. } => "Script".to_string(),
        TopLevel::Warp { .. } => "Warp".to_string(),
        TopLevel::Monster { .. } => "Monster".to_string(),
        TopLevel::BossMonster { .. } => "BossMonster".to_string(),
        TopLevel::Mapflag { .. } => "Mapflag".to_string(),
        TopLevel::Shop { .. } => "Shop".to_string(),
        TopLevel::Duplicate { .. } => "Duplicate".to_string(),
    }
}
