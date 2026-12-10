---
name: ai-micro-step-workflow
description: "AI agent workflow: Read-First, Micro-Steps, Raw-Byte-Debugging instead of excuses"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "Any AI agent task on Yggdrasil — planning, implementing, testing, or debugging"
metadata:
  hermes:
    tags: [workflow, ai-agent, micro-steps, debugging, read-first]
    related_skills: [rust-enterprise-zero-cheat-gates, mariadb-sqlx-resilience]
platforms:
  - windows
always_on_rules:
  - "Read-First: Always read_file existing code before patching — never guess file contents"
  - "Micro-Steps: Break complex goals into atomic tasks; complete one before starting the next"
  - "Raw-Byte-Debugging: Log actual bytes received/sent instead of guessing packet structure"
  - "No conversation check-ins: After a task is CLOSED, immediately start the next task — never ask 'should I continue?'"
  - "Never adapt tests to match bugs — fix production code, not tests (SOUL.md)"
  - "Bis grün und committen: build warning-free, all tests pass, commit before stopping"
---
# AI Micro-Step Workflow

**Trigger:** Any AI agent task on Yggdrasil — planning, implementing, testing, or debugging. This is the default operating procedure for autonomous agents.

## Core Principle

Work in small, verifiable increments. Read before writing. Debug with real bytes, not assumptions. Never ask for permission to continue — just finish the current task and start the next.

## The 6 Rules

### 1. Read-First

Always `read_file` existing code before `patch` or `write_file`. Never guess file contents, function signatures, or field names. If a file is large, read it in pages (offset/limit) or search with `search_files`.

**Wrong:** Patching a function without reading its full signature first.

**Right:** Read the function, read its callers, read the test, then patch.

### 2. Micro-Steps

Break complex goals into atomic, completable tasks:

1. Read existing code
2. Identify the exact change needed
3. Make the smallest possible change
4. Verify with `cargo build` / `cargo test`
5. Commit
6. Start next task

Never try to fix everything in one turn. One file, one change, one verification.

### 3. Raw-Byte-Debugging

When a packet/decode test fails, log the **actual bytes** received and sent. Don't guess at packet structure:

```rust
// Good debug
eprintln!("Raw read {} bytes: {:?}", len, &bytes[..len]);
eprintln!("body[0..4]: {:02X?}", &body[0..4]);
```

**Wrong:** "The packet probably has the wrong length" (no evidence).

**Right:** "Raw read 2 bytes: Some([7D, 00]) — that's packet ID 0x007D" (evidence).

### 4. No Conversation Check-ins

After a task is `CLOSED` in ROADMAP.md or session state, immediately set the next task to `IN_PROGRESS` and execute. Never output:
- "Should I continue?"
- "Would you like me to X?"
- "Wait for your confirmation"

The only valid reasons to stop:
1. A critical S1 error (crash, data loss, security) that fails after 3 self-healing attempts
2. All tasks in ROADMAP.md are `CLOSED`
3. Missing external credentials/resources (report exactly what's needed)

### 5. Never Adapt Tests to Bugs (SOUL.md)

If a test fails, fix the production code. Never:
- Weaken assertions (`>=` instead of `==`)
- Add `#[ignore]` or `#[allow]`
- Use `unwrap()` to silence errors
- Change expected values to match buggy output

### 6. Bis Grün und Committen

Before stopping:
- Build is warning-free
- All tests pass
- Code is committed
- Quality gates pass (`scripts/check_gates.ps1` Exit 0)

## Session Continuity

After every 5 milestones or high context usage, update `SESSION_STATE.md` with:
- Current milestone and phase
- Task matrix (open/in-progress/closed)
- File delta (what changed)
- Test status
- Next actions

On reset, bootstrap order:
1. `SOUL.md` → 2. `WORKFLOW.md` → 3. `ROADMAP.md` → 4. `SESSION_STATE.md` → 5. `.hermes.md` → 6. `SYSTEM_PROMPT.md`

## References

- `SOUL.md` — enterprise governance framework (7 golden rules)
- `scripts/check_gates.ps1` — quality gates
- `docs/DEVELOPER_AND_TESTING_GUIDE.md` — build & test setup
- `.hermes.md` — project-specific configuration