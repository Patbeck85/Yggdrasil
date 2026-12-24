Führe einen sauberen Session-Resume für dieses Projekt (rust-athena, Target: RODecomp PACKETVER 20260219) durch und arbeite exakt dort weiter, wo du zuletzt gestoppt hast:

1. PFLICHT-LEKTÜRE (Vor der ersten Codezeile):
   Lies vollständig:
   - docs/ai-roadmap/TRACKER.yaml
   - docs/ai-roadmap/00_MASTER_EXECUTION_PLAYBOOK.md
   - docs/ai-roadmap/01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md
   - docs/ai-roadmap/03_LEGACY_BUG_ELIMINATION_MATRIX.md
   - docs/ai-roadmap/05_VERIFICATION_AND_PARITY_HARNESS.md
   Prüfe außerdem in docs/ai-roadmap/04_DETAILED_PHASE_ROADMAP.md und docs/ai-roadmap/02_WORKSPACE_AND_CRATE_TOPOLOGY.md die Details zum aktuell aktiven Work Package (current_active_wp).

2. ZUSTANDS- & ABBRUCH-CHECK:
   - Prüfe git status und git log -n 5 --oneline.
   - Prüfe current_active_wp in TRACKER.yaml und ob ein blocked_reason eingetragen ist (wenn ja: stoppe und melde mir den Blocker).
   - Falls uncommittete Änderungen aus einer abgebrochenen Session vorliegen: Prüfe anhand von git diff und docs/adr/, was bereits implementiert wurde, validiere es gegen die Enterprise-Regeln und setze genau dieses Work Package sauber fort (nicht überspringen, nicht blind überschreiben).

3. ARBEITSMODUS (Strikt nach 7-Schritte-Zyklus):
   - Bearbeite in diesem Durchlauf genau EIN Work Package (current_active_wp), außer ich weise ausdrücklich etwas anderes an.
   - Analysiere vorab die zugehörigen C++-Referenzen in vendor/rathena-ref/ (Server-Logik/Formeln) UND vendor/rodecomp-ref/ (Client-Protokoll 20260219). Bei Paket-Unterschieden hat rodecomp-ref Vorrang.
   - Übernimm KEINEN Bug aus C++-rAthena (03_LEGACY_BUG_ELIMINATION_MATRIX.md beachten: kein unsafe, kein unwrap/expect/panic, checked Arithmetik, SlotMap statt Raw Pointer, parametrisiertes sqlx).
   - Schreibe zuerst Tests/Fixtures (Test-First), dann die Implementierung.

4. QUALITY & PARITY GATES (Pflicht vor Abschluss):
   Alle folgenden Befehle müssen mit Exit-Code 0 bestehen:
   - cargo fmt --all -- --check
   - cargo clippy --workspace --all-targets --all-features -- -D warnings
   - cargo test --workspace --all-features
   - cargo deny check (sofern deny.toml existiert)
   Prüfe zusätzlich alle im WP genannten Paritäts-Kriterien (Differential-/Fuzz-/Corpus-Checks).

5. CHECKPOINT & SAUBERER ABSCHLUSS:
   - Dokumentiere wichtige Erkenntnisse/Abweichungen in docs/adr/<WP-ID>-notes.md.
   - Setze in docs/ai-roadmap/TRACKER.yaml das fertige WP auf status: "done", trage commit_sha ein und schalte current_active_wp auf das nächste offene Work Package weiter.
   - Erstelle einen sauberen Conventional Commit und gib mir am Ende eine kurze Status-Zusammenfassung:
     (1) Welches WP abgeschlossen wurde, (2) Testergebnisse aller Gates, (3) Was als nächstes (current_active_wp) dran ist.
