---
name: rust-enterprise-zero-cheat-gates
description: "SOUL.md quality gates: check_gates.ps1 Gates 0-4, forbid(unsafe_code), zero unwrap/expect/panic/#[allow]/#[ignore]"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "Any change to Rust production code, tests, or CI must pass all 5 quality gates before commit"
metadata:
  hermes:
    tags: [quality-gates, clippy, fmt, testing, soul-md, check_gates, zero-cheat]
    related_skills: [rodecomp-protocol-parity, mariadb-sqlx-resilience]
platforms:
  - windows
always_on_rules:
  - "GATE 0: MariaDB port 3306 reachable on 127.0.0.1 before any test"
  - "GATE 1A: Zero #[ignore] anywhere under crates/ (tests included)"
  - "GATE 1B: Zero forbidden patterns in crates/*/src/ — unsafe, .expect(, .unwrap(, panic!, todo!, unimplemented!, #[allow(, #![allow("
  - "GATE 2: cargo fmt --all -- --check passes"
  - "GATE 3: cargo clippy --workspace --all-targets --all-features -- -D warnings passes"
  - "GATE 4: cargo test --workspace --all-features passes"
  - "#![forbid(unsafe_code)] in every crate root"
  - "No #[allow]/#![allow]/#[expect suppression in production src/ — remove first, then fix real clippy warnings"
  - "Bis grün und committen: build warning-free, all tests pass, commit before stopping"
---
# Rust Enterprise Zero-Cheat Gates

**Trigger:** Any change to Rust production code, tests, or CI must pass all 5 quality gates before commit. Use as the gatekeeper for all modifications.

## The 5 Gates (check_gates.ps1)

| Gate | Check | Command |
|------|-------|---------|
| GATE 0 | MariaDB port 3306 reachable | `Test-NetConnection 127.0.0.1 -Port 3306` |
| GATE 1A | No `#[ignore]` anywhere under `crates/` | Regex scan of all `*.rs` |
| GATE 1B | No forbidden patterns in `crates/*/src/` | Line-by-line scan before `#[cfg(test)]` |
| GATE 2 | Code formatting | `cargo fmt --all -- --check` |
| GATE 3 | Clippy zero warnings | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| GATE 4 | All tests pass | `cargo test --workspace --all-features` |

**Command:** `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1`

Must exit `0` with `ALL GATES PASSED` before any commit.

## GATE 1B — Forbidden Patterns Detail

Scanned per-file in `crates/*/src/`, only production code **before** the first `#[cfg(test)]` marker:

| Pattern | Regex | Allowed? |
|---------|-------|----------|
| `unsafe` (real, not `forbid(unsafe_code)`) | `\bunsafe\s*(\{|fn\b\|impl\b\|trait\b)` | NO |
| `.expect(` (not `self.expect(`) | `(?<!self)\.expect\(` | NO |
| `.unwrap(` | `\.unwrap\(` | NO |
| `panic!(` | `panic!\(` | NO |
| `todo!(` | `todo!\(` | NO |
| `unimplemented!(` | `unimplemented!\(` | NO |
| `#[allow(` / `#![allow(` | `#!?\[allow\(` | NO |

**Pitfall:** `self.expect()` (parser token method) is excluded via lookbehind `(?<!self)`. Real `.expect(` calls must be removed first — this surfaces real errors.

## Zero Unwrap / Expect / Panic Pattern

Never use `unwrap()`, `expect()`, or `panic!()` in production code. Replace with:

```rust
// Wrong
let x = result.expect("failed");

// Right
let x = result.map_err(|e| MyError::Variant(e.to_string()))?;
```

```rust
// Wrong
let x = option.expect("missing");

// Right
let Some(x) = option else { return false; };
```

## Clippy Cleanup Procedure

1. **Remove ALL `#[allow]` / `#![allow]` / `#[expect` from production code FIRST** — this surfaces real warnings
2. Run `cargo clippy -p <crate> --all-features -- -D warnings` for baseline
3. Fix warnings per crate, then workspace-wide final:
   ```bash
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   ```
4. **Never bypass** — a per-crate pass does NOT guarantee workspace-wide pass (test modules under `--all-targets` may have issues)

## Common Clippy Fixes (Yggdrasil-specific)

| Warning | Fix |
|---------|-----|
| `too_many_arguments` (>7 params) | Create `Params` struct / `Target` enum |
| `float_arithmetic` | Economy modules: `#![deny(clippy::float_arithmetic)]`; combat: allow `f64` |
| `arithmetic_side_effects` | Use `saturating_add/sub/mul`, `checked_div().unwrap_or(0)` |
| `cast_possible_truncation` | Use `u32::try_from(x).unwrap_or(default)` |
| `cast_possible_wrap` | Use `cast_signed()` / `cast_unsigned()` from `num_traits::NumCast` |
| `cast_sign_loss` | Same as above |
| `needless_borrows_for_generic_args` | `format!(...)` without leading `&` |
| `manual_range_contains` | `(500..1000).contains(&x)` |
| `unnecessary_map_or` | `.is_none_or(\|s\| ...)` |
| `wildcard_in_or_patterns` | Remove redundant `SomeVariant(_) | _` arm |
| `type_complexity` | Add `pub type` alias |
| `redundant_closure` | `.unwrap_or_default()` instead of `.unwrap_or_else(|| Default::default())` |
| `unnecessary_lazy_evaluations` | `.unwrap_or(X)` instead of `.unwrap_or_else(\|_\| X)` |
| `get_first` on slice | `.first()?` instead of `.get(0)?` |
| `indexing_slicing` on packets | `.get(offset).copied().unwrap_or(0)` + length check |
| `useless_conversion` | Remove same-type `try_from().unwrap_or()` |
| `empty_line_after_doc_comment` | Remove blank line between `///` and item |
| `dead_code` / `unused_imports` | Remove or prefix with `_`; delete truly dead code |
| `unused_mut` | Remove `mut` if not needed |
| `expect_fun_call` on dynamic messages | Static string in `.expect("...")`, dynamic detail in `assert!` |

## bytemuck Removal Pattern (Protocol Crate)

When removing `bytemuck` from `rathena-protocol` / `rathena-map`:

1. Remove `bytemuck` from Cargo.toml
2. Remove `#[derive(Pod, Zeroable)]` and `#[repr(C, packed)]`
3. Add manual `.to_body_bytes()` to each struct (little-endian, NO packet_id header)
4. **Double-header rule:** `encoder.encode_s2c(PKT_ID, &body)` prepends 2-byte ID — body must NOT contain packet_id
5. Replace `packet_to_bytes(&pkt)` with `encoder.encode_s2c(PKT_ID, &pkt.to_body_bytes())`

## References

- `scripts/check_gates.ps1` — the gate script itself
- `SOUL.md` — enterprise governance framework (7 golden rules)
- `crates/rathena-protocol/src/lib.rs` — `#![forbid(unsafe_code)]` example
- `crates/rathena-common/src/lib.rs` — `#![forbid(unsafe_code)]` example