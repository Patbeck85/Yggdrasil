# 02 — Cargo Workspace & 1:1 Crate-Topologie (Target: RODecomp 20260219 — v2)

## 1. Repository-Layout & Strikt Azyklischer Dependency-DAG
rust-athena/
├── Cargo.toml                  # Workspace Root
├── deny.toml                   # cargo-deny (CVEs, Lizenzen)
├── .gitattributes              # * text=auto eol=lf
├── .sqlx/                      # Offline Query Cache (`cargo sqlx prepare`)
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
│   ├── rathena-common/         # Basis: Newtypes, Config/BattleConfig-Daten, TimerWheel, Crypto, Encoding
│   ├── rathena-protocol/       # Ausschließlich PACKETVER 20260219 (RODecomp) + Inter-RPC (dep: common)
│   ├── rathena-db/             # SQLx-Layer, YAML-DB-Loader, Mapcache (dep: common)
│   ├── rathena-script/         # Script Lexer, AST, Bytecode-VM + Host-Trait (dep: common)
│   ├── rathena-login/          # src/login/ (Port 6900)
│   ├── rathena-char/           # src/char/ (Port 6121)
│   ├── rathena-web/            # src/web/ (Port 8888)
│   ├── rathena-map/            # src/map/ (Port 5121) — implementiert ScriptHost-Trait
│   └── rathena-tools/          # src/tool/ (yaml2sql, csv2yaml, mapcache, adduser)
└── tests/
    ├── differential/           # Orakel gegen rathena-ref & rodecomp-ref
    └── integration/            # E2E-Tests (Login -> Char -> Map -> Web)
## 2. Architektur-Regel zur Zirkelvermeidung
- rathena-common darf niemals von rathena-db, rathena-protocol, rathena-script oder rathena-map abhängen. BattleConfig enthält dort nur reine primitive Config-Werte/Flags.
- rathena-script definiert einen abstrakten ScriptHost-Trait (für getitem, warp, query_sql, attachrid, mes, menu, unitwarp, etc.), den rathena-map implementiert. Dadurch ist die Script-VM komplett isoliert testbar.
- rathena-protocol enthält jedes Paket genau 1x für PACKETVER = 20260219 (direkt gegen vendor/rodecomp-ref/ verifiziert).