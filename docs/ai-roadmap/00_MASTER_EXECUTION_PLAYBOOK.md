# 00 — Master Execution Playbook (RODecomp Edition — PACKETVER 20260219 — v2)

## 1. Mission & Zieldefinition
Baue den rAthena MMORPG Server Emulator (Login-, Char-, Map-, Web-Server sowie CLI-Tools) 1:1 funktions- und protokollparitätisch in Rust nach (rust-athena / Enterprise Edition) — spezialisiert auf genau einen Client:
- Ziel-Client: RODecomp (https://github.com/rodecomp/rodecomp)
- Exakte Protokollversion: PACKETVER = 20260219 (Single-Target, keine Legacy-Client-Kompatibilität für 2003–2025).
- Keine Fehlerübernahme: Alle rAthena-C++-Defekte (Memory Corruption, Use-After-Free, Integer Overflows, SQL-Injections, Race Conditions, fehlende DB-Reconnects, 20260219-Protokoll-Lücken wie 0x0BF7) dürfen niemals portiert werden.

## 2. Verbindliche Context-Loading-Regel
Lies zu Beginn jeder Session zuerst diese Dateien in dieser Reihenfolge:
1. docs/ai-roadmap/TRACKER.yaml
2. docs/ai-roadmap/01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md
3. docs/ai-roadmap/03_LEGACY_BUG_ELIMINATION_MATRIX.md
4. Den relevanten Abschnitt in docs/ai-roadmap/04_DETAILED_PHASE_ROADMAP.md
5. Die zugehörigen Referenzdateien in vendor/rathena-ref/ (Server) und vendor/rodecomp-ref/ (Client).

Verboten: Mehr als ein Work Package (WP-x.y) gleichzeitig zu implementieren.

## 3. Atomarer Ausführungszyklus pro Work Package
1. INTAKE & SPEC-ANALYSIS: Referenzen lesen, Edge-Cases in docs/adr/WP-x.y-notes.md festhalten.
2. CONTRACT-FIRST DESIGN: Traits, Newtypes, Errors, Schemas vor Logik definieren (azyklische Crate-DAG beachten).
3. TEST-FIRST (RED): Unit-Tests, proptest und Differential-Fixtures vorab schreiben.
4. IMPLEMENTATION (GREEN): Kein todo!(), unwrap(), expect(). Bei geänderten sqlx::query!: gegen MariaDB kompilieren + cargo sqlx prepare --workspace.
5. QUALITY & SECURITY GATES (Exit-Code 0):
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace --all-features
   cargo deny check
   *(Unter Linux/WSL2/CI zusätzlich cargo fuzz; unter nativem Windows proptest >= 10.000 randomisierte Inputs).*
6. PARITY AUDIT: Gegen rathena-ref & rodecomp-ref gemäß 05_VERIFICATION_AND_PARITY_HARNESS.md.
7. CHECKPOINT & COMMIT: TRACKER.yaml aktualisieren + Conventional Commit.

## 4. Eskalation & Source-of-Truth
- Bei Paketformaten, Opcodes, String-Encoding und Obfuscation-Keys hat **vendor/rodecomp-ref/ Vorrang** vor vendor/rathena-ref/.
- Nach 3 fehlgeschlagenen Fix-Versuchen: Stopp, blocked_reason in TRACKER.yaml eintragen und melden.