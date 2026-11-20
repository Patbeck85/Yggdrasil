02 — Cargo Workspace & 1:1 Crate-Topology (Target: RODecomp 20260219)

1. Repository-Layout

rust-athena/
├── Cargo.toml                  # Workspace Root
├── deny.toml                   # cargo-deny (CVEs, Lizenzen)
├── .gitattributes              # * text=auto eol=lf (wichtig für Windows + WSL2/Docker!)
├── .github/workflows/ci.yml    # fmt, clippy, test, fuzz-smoke, sqlx-check
├── vendor/
│   ├── rathena-ref/            # Gepinnter rAthena-Referenz-Commit (Server-Orakel)
│   └── rodecomp-ref/           # Gepinnter RODecomp-Commit (Client 2026-02-19 Source-of-Truth)
├── conf/                       # 1:1 kompatibel mit rAthena conf/ & conf/import/
├── db/                         # 1:1 kompatibel mit rAthena db/ (re/, pre-re/, import/)
├── npc/                        # Original rAthena NPC-Scripts
├── sql-files/                  # Versionierte SQLx-Migrations + rAthena Schema
├── docs/
│   ├── ai-roadmap/             # Diese Roadmap-Dateien
│   └── adr/                    # Architecture Decision Records
├── crates/
│   ├── rathena-common/         # src/common/, src/config/
│   ├── rathena-protocol/       # Ausschließlich PACKETVER 20260219 (RODecomp) + Inter-RPC
│   ├── rathena-db/             # SQLx-Layer, YAML-DB-Loader, Mapcache
│   ├── rathena-script/         # Script Lexer, AST, Bytecode-VM
│   ├── rathena-login/          # src/login/ (Port 6900)
│   ├── rathena-char/           # src/char/ (Port 6121)
│   ├── rathena-map/            # src/map/ (Port 5121)
│   ├── rathena-web/            # src/web/ (Port 8888)
│   └── rathena-tools/          # src/tool/ (yaml2sql, csv2yaml, mapcache, adduser)
└── tests/
    ├── differential/           # Orakel gegen rathena-ref & rodecomp-ref
    └── integration/            # E2E-Tests (Login -> Char -> Map -> Web)

2. Besonderheit rathena-protocol (RODecomp-Spezialisierung)

  - Alle C2S- und S2C-Pakete werden exakt 1x als stark typisierte Rust-Structs
    für PACKETVER = 20260219 definiert (kein #ifdef- oder
    Versions-Dispatch-Overhead).
  - Die Obfuscation-Keys (3-Key LCG) und exakten Struct-Offsets werden in WP-0.2
    direkt aus vendor/rodecomp-ref/ extrahiert und per Test festgeschrieben.
  - Alle weiteren Crates (rathena-common, rathena-db, rathena-login,
    rathena-char, rathena-web, rathena-map, rathena-script, rathena-tools)
    bilden rAthena 1:1 ab.