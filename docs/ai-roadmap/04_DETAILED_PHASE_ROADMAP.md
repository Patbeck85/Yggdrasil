# 04 — Granulare Ausführungs-Roadmap (RODecomp Edition — PACKETVER 20260219 — v2)

Jedes Work Package (WP-x.y) ist atomar. Abarbeitung strikt in topologischer Reihenfolge.

## Phase 0 — Foundation, Dual-Reference-Mirror & Protocol-Audit
- WP-0.1: Workspace & CI-Skelett
  - Root Cargo.toml, Workspace-Crates, deny.toml, .gitattributes (eol=lf), .rustfmt.toml, clippy.toml, CI-Pipeline. Gate: cargo clippy --workspace --all-targets -- -D warnings grün.
- **WP-0.2: Dual-Referenz (rathena-ref + rodecomp-ref) & Empirischer RODecomp-Audit**
  - vendor/rathena-ref/ (gepinnt, #define PACKETVER 20260219) & vendor/rodecomp-ref/ (https://github.com/rodecomp/rodecomp, gepinnt).
  - Pflicht-Audit docs/adr/WP-0.2-rodecomp-protocol-audit.md direkt aus rodecomp-Source: (1) Client-Mode (RE/MAIN) & String-Encoding (UTF-8/EUC-KR/CP1252), (2) Packet-Obfuscation-Status & 3-Key LCG Keys, (3) Login-Paket (CA_LOGIN/CA_SSO_LOGIN_REQ/MD5) & Web-Auth-Format, (4) vollständige C2S/S2C-Opcode- & Struct-Größen-Liste inkl. Differenzen zu rathena-ref.
  - Docker-Compose-Stack (MariaDB 11 + Referenz-rAthena).

## Phase 1 — rathena-common: Core, Config, Crypto, Encoding, Timer
- WP-1.1: Domain Newtypes (TARGET_PACKETVER = 20260219, EntityId, Hp, Sp, Ap, Zeny, Exp), String-Transcoder exakt gemäß WP-0.2-Audit.
- WP-1.2: conf/ & conf/import/ Override-Engine, msg_conf, vollständige BattleConfig (~400+ Flags als reine Datenstruktur ohne Map-Dependency + Runtime-Reload).
- WP-1.3: Hierarchical TimerWheel (ohne UAF) & RngSource (ChaCha20Rng + SeededTestRng).
- WP-1.4: Observability (tracing, Prometheus /metrics, /healthz, /readyz) & Graceful-Shutdown-Coordinator.
- WP-1.5: Crypto (Client-kompatibler Auth-Hash gemäß WP-0.2, Argon2id, Blowfish/DES).

## Phase 2 — rathena-db: SQLx-Persistenz, YAML-DB-Layer & Mapcache
- WP-2.1: sqlx Migrations 100 % schema-kompatibel (main.sql, logs.sql, web.sql inkl. sc_data, acc_reg_*, char_reg_*, hotkey, rodex_*, vip), Auto-Reconnect, Deadlock-Retry & cargo sqlx prepare.
- WP-2.2: Generischer YamlDb<T> Loader (Header/Body/Clear/Copy, db/re/ vs db/pre-re/, db/import/).
- WP-2.3: Alle statischen Game-DBs:
  - Items: item_db, item_combos, item_group_*, item_packages, item_randomopt_*, enchantgrade, item_reform, refine (inkl. Blacksmith Blessing), laphine_synthesis, laphine_upgrade, stylist, barter, item_flag, item_nouse, item_trade, item_delay, item_stack, item_avail, item_buyingstore, item_cash, create_arrow_db, abra_db, magicmushroom_db, spellbook_db, skill_changematerial_db, produce_db
  - Mobs: mob_db, mob_avail, mob_chat_db, mob_skill_db, mob_summon, mob_branch, mob_drop, mob_item_ratio, mob_race2_db
  - Skills/Status/Jobs: skill_db, skill_tree, skill_require_db, skill_cast_db, skill_unit_db, guild_skill_tree, homunculus_skill_tree, mercenary_skill_db, status, job_stats, job_exp, statpoint, level_penalty, exp_guild, exp_homun, attr_fix, size_fix
  - World/Meta: castle_db, quest_db, achievement_db, reputation, attendance_db, pet_db, homunculus_db, mercenary_db, elemental_db, instance_db, map_drops, map_zone_db, group_db, clan_db, storage, const, atcommand.
- WP-2.4: map_cache.dat & map_index Loader (Zlib-Decoder -> MapGrid Cell-Bitflags).

## Phase 3 — rathena-protocol: Exklusives PACKETVER 20260219 Protokoll
- WP-3.1: Socket Framing, Per-IP Limits, Flood-Protection & exakte Obfuscation gemäß WP-0.2-Audit.
- WP-3.2: Vollständige PACKETVER 20260219 Packet-Registry (C2S & S2C) — 1x pro Paket ohne #ifdef-Historie, inkl. 0x0BF7 Stylist, Laphine, Reputation, Rune UI, Attendance, RODEX, Barter, Grade/Reform, 4th Jobs. Verifiziert Byte-für-Byte gegen vendor/rodecomp-ref/.
- WP-3.3: Inter-Server Protocol (Login <-> Char <-> Map) mit mTLS/HMAC.

## Phase 4 — rathena-login: Login-Server (Port 6900)
- WP-4.1: Account-Repository, _M/_F (optional), VIP-Account-Status (vip_time/vip_group), Brute-Force-IP-Ban.
- WP-4.2: loginclif & loginchrif (exakte 20260219 Pakete gemäß WP-0.2, Subnet-Routing, loginlog, globale ##var Account-Regs).

## Phase 5 — rathena-char: Character- & Inter-Server (Port 6121)
- WP-5.1: Char-Select, Create (inkl. Doram), Delete-Timer, Rename, Pincode, VIP-Char-Slots & VIP-Storage-Slots (20260219 CHARACTER_INFO exakt nach rodecomp-ref).
- WP-5.2: Inter-Server Services (int_*): Kafra/Multi-Storage (inkl. Storage-Tabs), Guild-Storage (Mutex-gesichert), Party, Guild, RODEX, Auction, Pet, Homunculus, Mercenary, Elemental, Quest, Achievement, Clan, #var / sc_data / hotkey Persistenz.

## Phase 6 — rathena-web: HTTP Web-Service (Port 8888)
- WP-6.1: axum Server, Token-Auth (abgeglichen gegen RODecomp), Rate-Limiting, TLS.
- WP-6.2: Alle Controller (/emblem/* mit BMP/GIF/Transparenz-Check, /userconfig/*, /charconfig/*, /MerchantStore/*, /partybooking/* & adventurer_agency 100 % SQLi-frei).

## Phase 7 — rathena-map: WorldDirectory, Spatial World, Pathfinding & Map-Lifecycle
- WP-7.1: WorldDirectory (EntityId <-> (MapId, EntityKey)), MapActor, SlotMap<EntityKey, Entity>, 8x8 Spatial Hash Grid, strikt azyklischer Cross-Map-Dispatcher.
- WP-7.2: A*-Pathfinding (path_search), Line-of-Sight, Knockback (mit f64 wo nötig).
- WP-7.3: Mapflags, map_zone_db, Instances, mapreg ($var/$@var), date/Events, Channels, Navigation.

## Phase 8 — rathena-map: Entities, Combat, Status & Skills
- WP-8.1: PlayerEntity (pc, pc_groups, VIP-Boni, Stats + 4th-Job Trait-Stats POW..CRT + AP), reaktives recalculate_status(), persistente sc_data + reg.
- WP-8.2: Battle-Formeln (PreRenewal & Renewal 1:1 verifiziert gegen rathena-ref) + **DelayedDamageQueue** (battle_delay_damage_sub mit Map-Wechsel-/Tod-Check ohne UAF).
- WP-8.3: Status-Change Engine (SC_*) & alle bonus*-Effekte (inkl. autobonus & sc_data Persistence).
- WP-8.4: Unit Controller (Movement, Attack, Cast-State-Machine, Interrupts).
- WP-8.5: Mob-AI, MVP/Tombstone/Damage-Log/Loot-Ownership, Pet, Homunculus, Mercenary, Elemental.
- WP-8.6: Skill-System & skill_factory (Novice bis 4th Jobs & Expanded) + Ground Skill Units über SlotMap. Abnahme-Gate: Automatischer Coverage-Test prüft 100 % aller Skill-IDs aus skill_db.yml!

## Phase 9 — rathena-map: Ökonomie, Soziales, UI-Systeme, WoE & GM-System
- WP-9.1: Items (Unique-ID-Tracking), Refine (inkl. Blacksmith Blessing), Enchant Grade, Item Reform, Random Options, Combos, Laphine Synthesis & Laphine Upgrade.
- WP-9.2: Atomarer Trade, Vending (inkl. Extended Vending), BuyingStore, SearchStore, CashShop, Barter, Stylist (inkl. 0x0BF7 + LOOK_BODY2).
- WP-9.3: Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan.
- WP-9.4: Quest, Achievement, Reputation System, Daily Attendance, Mail/RODEX, @atcommand / #charcommand mit Audit-Log.

## Phase 10 — rathena-script: rAthena Script-Compiler & Coroutine-VM
- WP-10.1: Lexer & AST-Parser für alle rAthena-Spezialitäten: Tab-sensitive NPC-Header, duplicate(), - Null-Labels, Call-Syntax mit & ohne (), Switch-Fallthrough ohne break, alle Präfixe (.@, ., @,  , #, ##, $, $@) & Sparse-Arrays. *Abnahme:* 100 % aller Dateien in vendor/rathena-ref/npc/ parsen mit 0 Errors.
- WP-10.2: Bytecode-Compiler & Gas-limitierte Coroutine-VM (mes/next/menu/close2/sleep2 inkl. Post-close2-Execution & EntityId/EntityKey-Validierung nach sleep2).
- WP-10.3: 100 % aller Builtin Script Commands (doc/script_commands.txt Coverage-Check!), Event-Dispatcher (OnInit, OnClock, OnPCLoginEvent, OnInstanceInit, etc.) & sichere ScriptSqlBridge für query_sql.

## Phase 11 — rathena-tools, Chaos-Testing & Enterprise Release
- WP-11.1: CLI-Tools (yaml2sql, csv2yaml, mapcache, adduser, map-server-generator).
- WP-11.2: 24h Soak-, Bot-Swarm-, DB-Failover- & Concurrency-Dupe-Tests.
- WP-11.3: Production Packaging (Windows native .exe & Linux/Docker Release, Runbooks).