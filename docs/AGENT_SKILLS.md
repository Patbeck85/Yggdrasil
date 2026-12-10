# Agent Skills Index — Yggdrasil

This index documents the reusable agent skills for Yggdrasil (Rust rAthena emulator). Each skill lives under `.agents/skills/<name>/SKILL.md` and encodes project-specific lessons, pitfalls, and procedures that AI agents and contributors should follow.

## Skills Overview

| Skill | Domain | When to Use |
|-------|--------|-------------|
| [rodecomp-protocol-parity](.agents/skills/rodecomp-protocol-parity/SKILL.md) | Protocol / Packets | Verifying packet opcodes, lengths, and C2S/S2C direction against `vendor/rodecomp-ref/` |
| [rathena-dual-source-gameplay](.agents/skills/rathena-dual-source-gameplay/SKILL.md) | Gameplay | Verifying mobs, spawns, drops, battle, item bonuses, SC_* status effects, NPC scripts against both vendor refs |
| [mariadb-sqlx-resilience](.agents/skills/mariadb-sqlx-resilience/SKILL.md) | Database | MariaDB + sqlx integration tests, ResilientPool, schema mapping, DESCRIBE-driven types |
| [rust-enterprise-zero-cheat-gates](.agents/skills/rust-enterprise-zero-cheat-gates/SKILL.md) | Quality Gates | SOUL.md gates (check_gates.ps1 Gates 0–4), zero unwrap/expect/panic/#[allow]/#[ignore] |
| [yggdrasil-admin-panel-and-ops](.agents/skills/yggdrasil-admin-panel-and-ops/SKILL.md) | Admin + Ops | Admin Panel (8890), Web (8888), AdminSessionStore, battle_conf Hot-Reload, MariaDB Windows service |
| [ai-micro-step-workflow](.agents/skills/ai-micro-step-workflow/SKILL.md) | Workflow | Default AI agent operating procedure: Read-First, Micro-Steps, Raw-Byte-Debugging |

## How to Use a Skill

1. **Read the skill** before starting work in its domain: `skill_view(name='<skill-name>')` or read the SKILL.md file directly.
2. **Follow the Always-On Rules** — these are project invariants, not suggestions.
3. **Apply the procedure** step by step; each skill defines concrete steps for its domain.
4. **Check the pitfalls** section before declaring done — these are real issues encountered during Yggdrasil development.

## Relationship to SOUL.md

All skills operate under the [SOUL.md](SOUL.md) enterprise governance framework:

1. Plane selbstständig. Entwickle selbstständig. Teste selbstständig. Verbessere selbstständig. Dokumentiere vollständig. Erzeuge nur geprüfte Endprodukte.
2. No `panic!`/`unwrap()`/`expect()` in production code.
3. No `#[ignore]` anywhere under `crates/`.
4. All `pub` items documented.
5. Deterministic tests.
6. Conventional Commits.
7. `check_gates.ps1` must exit 0 before any commit.

## Adding a New Skill

1. Create `.agents/skills/<new-skill-name>/SKILL.md` with YAML frontmatter + markdown body.
2. Add an entry to this index table.
3. Reference it from related skills' `related_skills` metadata.
4. Run `cargo fmt --all` and `cargo clippy` — skills are documentation only, but keep the repo clean.

## Sources

These skills were distilled from actual Yggdrasil development sessions, including:

- `docs/adr/WP-0.2-rodecomp-protocol-audit.md` — RODecomp protocol audit
- `docs/adr/REM-5-missing-commands.md` — rathena-script builtin commands
- `scripts/generate_lengths.py` — packet length registry generator
- `scripts/check_gates.ps1` — quality gate script
- `crates/rathena-protocol/src/lengths.rs` — generated packet registry
- `crates/rathena-map/tests/verify_full_rodecomp_parity.rs` — VERIFY-2 tests
- `crates/rathena-map/tests/verify_full_rathena_parity.rs` — VERIFY-1 tests
