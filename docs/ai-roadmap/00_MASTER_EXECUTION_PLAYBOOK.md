# 00 — Master Execution Playbook (RODecomp Edition — PACKETVER 20260219)

## 1. Mission & Zieldefinition
Baue den rAthena MMORPG Server Emulator (Login-, Char-, Map-, Web-Server sowie CLI-Tools) 1:1 funktions- und protokollparitätisch in Rust nach (rust-athena / Enterprise Edition) — strikt optimiert und spezialisiert auf genau einen Client:
- Ziel-Client: RODecomp (https://github.com/rodecomp/rodecomp)
- Exakte Protokollversion: PACKETVER = 20260219 (Single-Target, keine Legacy-Client-Kompatibilität für 2003–2025 nötig).
- Keine Fehlerübernahme: Bekannte rAthena-C++-Defekte (Memory Corruption, Use-After-Free, Integer Overflows, SQL-Injections, Race Conditions, fehlende DB-Reconnects, 20260219-Protokoll-Lücken wie 0x0BF7) dürfen niemals portiert werden.

## 2. Verbindliche Context-Loading-Regel
Lies zu Beginn jeder Session zuerst diese Dateien in dieser Reihenfolge:
1. docs/ai-roadmap/TRACKER.yaml (aktuelles aktives Work Package ermitteln)
2. docs/ai-roadmap/01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md
3. docs/ai-roadmap/03_LEGACY_BUG_ELIMINATION_MATRIX.md
4. Den relevanten Abschnitt in docs/ai-roadmap/04_DETAILED_PHASE_ROADMAP.md
5. Die zugehörigen Referenzdateien in vendor/rathena-ref/ (Server-Logik) und bei Netzwerk-/UI-Themen in vendor/rodecomp-ref/ (Client-C++-Source).

Verboten: Mehr als ein Work Package (WP-x.y) gleichzeitig zu implementieren.

## 3. Atomarer Ausführungszyklus pro Work Package (Strict State Machine)
Jedes Work Package durchläuft zwingend diese 7 Schritte ohne Überspringen:
1. INTAKE & SPEC-ANALYSIS
   - Lies das Work Package und die referenzierten Dateien in vendor/rathena-ref/ sowie (bei Paketen/Client-Logik) vendor/rodecomp-ref/.
   - Dokumentiere Abweichungen zwischen rAthena und RODecomp in docs/adr/WP-x.y-notes.md.
2. CONTRACT-FIRST DESIGN
   - Definiere öffentliche Rust-Traits, Newtypes, Error-Enums und Packet-/DB-Schemas vor der Logik.
3. TEST-FIRST (RED)
   - Schreibe zuerst Unit-Tests, Property-Tests (proptest) und Differential-Tests gegen rAthena & RODecomp-Fixtures.
4. IMPLEMENTATION (GREEN)
   - Implementiere strikt nach 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md.
   - Keine todo!(), unimplemented!(), unwrap(), expect() im Produktionspfad.
5. QUALITY & SECURITY GATES
   Alle Befehle müssen mit Exit-Code 0 bestehen:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace --all-features
   cargo deny check
   ```
6. PARITY AUDIT
   - Vergleiche Verhalten (Formeln, 20260219-Paket-Bytes gegen rodecomp,
     YAML-Parsing, SQL-State, Script-Outputs) gemäß
     05_VERIFICATION_AND_PARITY_HARNESS.md.
7. CHECKPOINT & COMMIT
   - Aktualisiere docs/ai-roadmap/TRACKER.yaml (status: done, commit_sha).
   - Erstelle einen atomaren Conventional Commit.

## 4. Eskalations- und Stopp-Regeln

- Source-of-Truth-Hierarchie bei Protokoll-Konflikten: Bei Paketformaten hat
  vendor/rodecomp-ref/ (was der echte Client wirklich sendet/parst) Vorrang
  vor eventuell veralteten packets.hpp-Einträgen in vendor/rathena-ref/.
- Blocker-Regel: Schlägt ein Gate nach 3 gezielten Fix-Versuchen fehl, stoppe,
  dokumentiere Root Cause + Reproduktions-Befehl in TRACKER.yaml unter
  blocked_reason und eskaliere.