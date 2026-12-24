# 05 — Verification & Dual-Oracle Parity Harness (v2)

## Ebene 1: Compile-Time & Static Analysis Gates (Pflicht bei jedem Commit)
1. cargo fmt --all -- --check
2. cargo clippy --workspace --all-targets --all-features -- -D warnings
3. cargo deny check
4. SQLX_OFFLINE=true cargo check --workspace --all-targets

## Ebene 2: Dual-Orakel (rathena-ref + rodecomp-ref)
- **Client-Protokoll-Orakel (rodecomp-ref):** Jedes 20260219-Paket in rathena-protocol wird Byte-für-Byte gegen die exakten struct-Definitionen in vendor/rodecomp-ref/ getestet.
- **Server-Formel-Orakel (rathena-ref):** proptest-Suiten vergleichen Battle-Schaden, ASPD, Cast-Time, Drop-Raten und Status-Berechnungen gegen C++-rAthena (Toleranz = 0).
- 100 %-Coverage-Gates:
  - WP-8.6: Jede aktive Skill-ID in skill_db.yml ist in SkillRegistry implementiert (kein stiller Dummy).
  - WP-10.1 / WP-10.3: Das gesamte vendor/rathena-ref/npc/-Verzeichnis parst mit 0 Errors und 0 unbekannten Befehlen.

## Ebene 3: Concurrency- & Dupe-Invarianz
- loom / shuttle Tests für Guild-Storage-Locks, Trade-Commits und Cross-Map-Transfers.
- 10.000 parallele Transaktionen mit erzwungenen Disconnects müssen die Erhaltungssätze einhalten:
  $$\sum \text{Zeny}_{\text{vorher}} = \sum \text{Zeny}_{\text{nachher}}, \quad \text{Count}(\text{UniqueItemId}) \le 1$$

## Ebene 4: Fuzzing (Windows proptest + Linux/WSL2 cargo-fuzz)
- Auf Windows: Verpflichtende proptest-Fuzz-Suites (>= 10.000 randomisierte Payloads) für Packet-Decoder, Script-Parser, YAML-Loader und Web-Uploads.
- In Linux/WSL2/CI: cargo-fuzz Targets (fuzz_packet_decode_20260219, fuzz_script_parser, fuzz_yaml_config, fuzz_web_emblem) mit >= 10 Mio. Inputs ohne Panic/OOM.

## Ebene 5: Echter RODecomp-Client E2E-Test
- Kompilierte RODecomp.exe verbindet sich lokal gegen den Rust-Stack (6900 -> 6121 -> 5121 -> 8888) und durchläuft Login, Char-Create, Spawn, Combat, Stylist (0x0BF7), Laphine, Trade, Vending, Storage, Relog-Persistenz (sc_data) und Logout.