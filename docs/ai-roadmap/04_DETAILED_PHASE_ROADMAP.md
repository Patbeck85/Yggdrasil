04 — Granulare Ausführungs-Roadmap (RODecomp Edition — PACKETVER 20260219)

Jedes Work Package (WP-x.y) ist atomar. Abarbeitung strikt in topologischer
Reihenfolge.

Phase 0 — Foundation, Dual-Reference-Mirror & Parity-Harness

  - WP-0.1: Workspace & CI-Skelett
      - Output: Root Cargo.toml, Workspace-Crates, deny.toml, .gitattributes
        (eol=lf), .rustfmt.toml, clippy.toml, CI-Pipeline.
      - Done: cargo clippy --workspace --all-targets -- -D warnings grün.
  - WP-0.2: Dual-Referenz (rathena-ref + rodecomp-ref) & Packet/Formula-Oracle
      - Output:
          - vendor/rathena-ref/ (gepinnter Commit, gebaut mit #define
            PACKETVER 20260219).
          - vendor/rodecomp-ref/ (https://github.com/rodecomp/rodecomp,
            gepinnter Commit).
          - Extraktions-Report docs/adr/WP-0.2-rodecomp-protocol-audit.md:
            Exakte Client-Variante (RE/MAIN), Obfuscation-Keys (3-Key LCG oder
            deaktiviert), Login-Packet-Typ, vollständige Liste aller in RODecomp
            registrierten C2S/S2C-Opcodes und Struct-Größen.
          - Docker-Compose-Stack mit MariaDB 11 + Referenz-rAthena.

Phase 1 — rathena-common: Core, Config, Crypto, Encoding, Timer

  - WP-1.1: Domain Newtypes (TARGET_PACKETVER = 20260219), Encoding
    (UTF-8/EUC-KR/CP1252 via encoding_rs).
  - WP-1.2: conf/ & conf/import/ Override-Engine, msg_conf, vollständige
    BattleConfig (~400+ Flags inkl. Runtime-Reload).
  - WP-1.3: Hierarchical TimerWheel (ohne UAF) & RngSource (ChaCha20Rng +
    SeededTestRng).
  - WP-1.4: Observability (tracing, Prometheus /metrics, /healthz, /readyz) &
    Graceful-Shutdown-Coordinator.
  - WP-1.5: Crypto (Client-kompatibler Auth-Hash/MD5, Argon2id, Blowfish/DES für
    GRF).

Phase 2 — rathena-db: SQLx-Persistenz, YAML-DB-Layer & Mapcache

  - WP-2.1: sqlx Migrations 100 % schema-kompatibel (main.sql, logs.sql,
    web.sql), Auto-Reconnect & Deadlock-Retry.
  - WP-2.2: Generischer YamlDb<T> Loader (Header/Body/Clear/Copy, db/re/ vs
    db/pre-re/, db/import/).
  - WP-2.3: Alle statischen Game-DBs (Item, Combos, RandomOpt, EnchantGrade,
    Reform, Stylist, Barter, Mob, Skill, Status, Job, Quest, Achievement, Pet,
    Homunculus, Mercenary, Elemental, Instance, Castle, Zone, Rune Tablet Daten
    falls aktiviert).
  - WP-2.4: map_cache.dat & map_index Loader (Zlib-Decoder -> MapGrid
    Cell-Bitflags).

Phase 3 — rathena-protocol: Exklusives PACKETVER 20260219 Protokoll

  - WP-3.1: Socket Framing, Rate-Limiting & RODecomp-Obfuscation
      - Ref: vendor/rodecomp-ref/ (Socket/Packet-Cipher-Code) &
        vendor/rathena-ref/src/common/socket.*
      - Output: tokio Framed Codec, Per-IP Connection-Limits,
        Packet-Flood-Limiter, exakte LCG-Deobfuscation passend zu RODecomp.
  - WP-3.2: Vollständige PACKETVER 20260219 Packet-Registry (C2S & S2C)
      - Ref: vendor/rodecomp-ref/ (Client Packet Handlers/Senders) &
        vendor/rathena-ref/src/*/packets*.hpp
      - Output: Jedes Paket genau einmal für 20260219 definiert (inkl. variabler
        Längen, wie 0x0BF7 Stylist, RODEX, Barter, Enchant/Reform, Rune Tablet
        UI, Achievement, Navigation, Party-Booking, 4th-Job-Traits).
      - Done: Automatischer Abgleich beweist 100 % Opcode- &
        Längen-Übereinstimmung mit vendor/rodecomp-ref/.
  - WP-3.3: Inter-Server Protocol (Login <-> Char <-> Map)
      - Output: mTLS/HMAC-gesichertes internes Protokoll.

Phase 4 — rathena-login: Login-Server (Port 6900)

  - WP-4.1: Account-Repository, _M/_F (optional), Brute-Force-IP-Ban.
  - WP-4.2: loginclif & loginchrif (exakte 20260219 Login-/Token-/OTP-Pakete aus
    RODecomp, Subnet-Routing, loginlog).

Phase 5 — rathena-char: Character- & Inter-Server (Port 6121)

  - WP-5.1: Char-Select, Create (inkl. Doram), Delete-Timer, Rename, Pincode
    (20260219 CHARACTER_INFO-Struct exakt nach RODecomp!).
  - WP-5.2: Inter-Server Services (int_*): Kafra/Multi-Storage, Guild-Storage
    (Mutex-gesichert), Party, Guild, RODEX, Auction, Pet, Homunculus, Mercenary,
    Elemental, Quest, Achievement, Clan.
Phase 6 — rathena-web: HTTP Web-Service (Port 8888)

  - WP-6.1: axum Server, Token-Auth, Rate-Limiting, TLS.
  - WP-6.2: Alle Controller (/emblem/* mit BMP/GIF/Transparenz-Check,
    /userconfig/*, /charconfig/*, /MerchantStore/*, /partybooking/* 100 %
    SQLi-frei).

Phase 7
{ id: "WP-7.1", phase: 7, title: "Map-Actor, SlotMap Entity Registry & Spatial Grid", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-7.2", phase: 7, title: "Pathfinding (A*) & Line-of-Sight", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-7.3", phase: 7, title: "Mapflags, Zones, Instances, Mapreg, Channels", status: "todo", blocked_reason: null, commit_sha: null }
Phase 8
{ id: "WP-8.1", phase: 8, title: "PlayerEntity (pc) & Status Calculation", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-8.2", phase: 8, title: "Battle-Formeln (Pre-RE & Renewal Parity)", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-8.3", phase: 8, title: "Status-Change Engine (SC_*) & Item Bonuses", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-8.4", phase: 8, title: "Unit Controller (Movement, Attack, Cast)", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-8.5", phase: 8, title: "Mob-AI, MVP, Pet, Homunculus, Mercenary, Elemental", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-8.6", phase: 8, title: "Skill-System & Skill-Factory (Alle Klassen)", status: "todo", blocked_reason: null, commit_sha: null }
Phase 9
{ id: "WP-9.1", phase: 9, title: "Item Ops, Refine, Grade, Reform, Random Options", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-9.2", phase: 9, title: "Atomarer Trade, Vending, BuyingStore, CashShop, Barter, Stylist (inkl. 0x0BF7)", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-9.3", phase: 9, title: "Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-9.4", phase: 9, title: "Quest, Achievement, Mail/RODEX & GM @atcommands", status: "todo", blocked_reason: null, commit_sha: null }
Phase 10
{ id: "WP-10.1", phase: 10, title: "rAthena Script Lexer & AST-Parser", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-10.2", phase: 10, title: "Bytecode Compiler & Coroutine-VM (Gas-Limited)", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-10.3", phase: 10, title: "Alle Builtin Script Commands & Event Dispatcher", status: "todo", blocked_reason: null, commit_sha: null }
Phase 11
{ id: "WP-11.1", phase: 11, title: "CLI-Tools (yaml2sql, csv2yaml, mapcache, adduser)", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-11.2", phase: 11, title: "24h Soak-, Chaos- & Concurrency-Dupe-Tests", status: "todo", blocked_reason: null, commit_sha: null }
{ id: "WP-11.3", phase: 11, title: "Enterprise Packaging (Windows + Docker) & Runbooks", status: "todo", blocked_reason: null, commit_sha: null }