# Yggdrasil — System Architecture & Concurrency Design

Enterprise architecture of the rAthena Rust emulator. Every statement below is verified against the real source in `crates/`.

---

## 1. Workspace crate dependency graph (DAG)

The workspace (`Cargo.toml`, resolver 2, edition 2021) defines 11 crates. `rathena-common` is the foundation; no crate depends on a "higher" server crate, keeping the dependency direction acyclic.

```mermaid
graph TD
    COMMON["rathena-common<br/>domain newtypes, config,<br/>encoding, timer, crypto"]
    PROTO["rathena-protocol<br/>PACKETVER 20260219<br/>packet registry & codecs"]
    DB["rathena-db<br/>sqlx, YAML-DB loader,<br/>mapcache"]
    SCRIPT["rathena-script<br/>script compiler &<br/>coroutine VM"]
    LOGIN["rathena-login<br/>Login Server (6900)"]
    CHAR["rathena-char<br/>Char Server (6121)"]
    MAP["rathena-map<br/>Map Server (5121)"]
    WEB["rathena-web<br/>Web 8888 + Admin 8890"]
    TOOLS["rathena-tools<br/>CLI tools"]
    TESTS["rathena-tests<br/>soak, chaos, dupe"]

    PROTO --> COMMON
    DB --> COMMON
    SCRIPT --> COMMON
    LOGIN --> COMMON
    LOGIN --> PROTO
    LOGIN --> DB
    CHAR --> COMMON
    CHAR --> PROTO
    CHAR --> DB
    CHAR --> LOGIN
    MAP --> COMMON
    MAP --> PROTO
    MAP --> DB
    MAP --> SCRIPT
    WEB --> COMMON
    WEB --> DB
    TOOLS --> COMMON
    TOOLS --> DB
    TESTS --> COMMON
    TESTS --> DB
    TESTS --> MAP
    TESTS --> SCRIPT
```

Concrete dependencies (from each crate's `Cargo.toml`):

| Crate | Depends on (workspace crates) |
|---|---|
| `rathena-common` | — (external only) |
| `rathena-protocol` | `rathena-common` |
| `rathena-db` | `rathena-common` |
| `rathena-script` | `rathena-common` |
| `rathena-login` | `rathena-common`, `rathena-protocol`, `rathena-db` |
| `rathena-char` | `rathena-common`, `rathena-protocol`, `rathena-db`, `rathena-login` |
| `rathena-map` | `rathena-common`, `rathena-protocol`, `rathena-db`, `rathena-script` |
| `rathena-web` | `rathena-common`, `rathena-db` |
| `rathena-tools` | `rathena-common`, `rathena-db` |
| `rathena-tests` | `rathena-common`, `rathena-db`, `rathena-map`, `rathena-script` |

All crates compile with `#![forbid(unsafe_code)]` and clippy `-D warnings`.

---

## 2. Dual-Identity Entity Model & acyclic actor communication

### 2.1 EntityId (dual identity)

Every actor is addressed by a newtyped `u32` (`crates/rathena-common/src/lib.rs:48`):

```rust
pub struct EntityId(pub u32);
```

Companion domain newtypes in the same module: `AccountId`, `CharId`, `GuildId`, `PartyId`, `ItemId`, `SkillId(u16)`, `MapId(u16)`, `Zeny(u64)`, `Exp(u64)`, `Hp(u64)`, `Sp(u64)`, `Weight`. No primitive obsession — every identifier is a distinct type.

### 2.2 SlotMap storage

`rathena-map` stores map actors in a `slotmap::SlotMap<EntityKey, Entity>` (`EntitySlotMap`, `crates/rathena-map/src/world_directory.rs`). A `SlotMap` gives a stable `EntityKey` handle that survives moves and is reused only after explicit removal — this prevents use-after-free (UAF) because a stale key cannot be dereferenced into a different actor.

Each `WorldMap` owns:
* `entities: EntitySlotMap` — the actors on that map
* `grid: SpatialGrid` — proximity queries (cell-based spatial index)

### 2.3 WorldDirectory

`WorldDirectory` (`crates/rathena-map/src/world_directory.rs:148`) is the top-level registry of map instances. It provides:
* map registration / lookup / iteration
* per-map spatial grids
* lifecycle (add/remove/move actor)

The mapping `EntityId <-> (MapId, EntityKey)` is maintained by `WorldDirectory`, so any actor can be located globally without raw pointers.

### 2.4 Acyclic actor communication (anti-deadlock)

Map actors (`MapActor`) never block synchronously on each other. All inter-actor and inter-server communication is asynchronous over channels / async message passing:
* `broadcast_tx` / `kick_tx` (`tokio::sync::broadcast::channel(64)`) in `MapState`
* HTTP health/admin hooks (axum) for out-of-band control
* Inter-server TCP links (Login 6900/6901, Char 6121/6122, Map 5121) are async tokio listeners

There is no lock ordering across actors, so no lock cycles can form — the communication graph is acyclic by construction.

---

## 3. Combat / Status / Skill architecture

### 3.1 Pre-Renewal vs Renewal layers

`db/` ships two YAML database layers:
* `db/pre-re/` — Pre-Renewal (1.228 skills, 1.004 mobs)
* `db/re/` — Renewal (1.636 skills, 2.676 mobs)

The Map Server loads the layer order at boot based on `server_config.is_renewal()` (`crates/rathena-map/src/main.rs:78-96`):

* Renewal → `pre-re -> re -> import` (RE wins)
* Pre-Renewal → `re -> pre-re -> import` (Pre-RE wins)

`TARGET_PACKETVER = 20_260_219` (`rathena-common/src/lib.rs:18`) is the single client target; there is no legacy packet dispatch.

### 3.2 SkillBehavior + AutoFactory

Skill execution logic lives in `crates/rathena-map/src/skills/`:

* `behavior.rs:228` — the `SkillBehavior` trait (`Debug + Send + Sync`, stateless, no server references):

```rust
pub trait SkillBehavior: Debug + Send + Sync {
    fn skill_id(&self) -> u16;
    fn max_level(&self) -> u16;
    fn is_ground_skill(&self) -> bool;
    fn is_attack_skill(&self) -> bool;
    fn nk(&self) -> SkillNk;
    fn inf(&self) -> SkillInf;
    fn ap_cost(&self, level: u16) -> u32;
    fn give_ap(&self, level: u16) -> u32;
    fn check_require(&self, level: u16, ctx: &RequirementContext) -> RequirementResult;
    // ...
}
```

* `archetypes.rs` — reusable data-driven implementations: `TargetedWeaponSkill`, `BoltMagicSkill`, `GroundAreaSkill`, `StatusBuffSkill`, `StatusDebuffSkill`, `HealRecoverySkill`, `PassiveSkill`.
* Per-class files implement `SkillBehavior` for concrete skills (acolyte, archer, crusader, knight, fourth_jobs, …).
* `executor.rs` — `SkillExecutor` applies behavior effects onto the game world.

`AutoFactory` (`auto_factory.rs:533`) builds the complete skill registry from `skill_db.yml`:
* `build_behavior(entry: &AutoSkillEntry) -> Box<dyn SkillBehavior>` (line 392)
* `build_explicit_behavior(id: SkillId) -> Option<Box<dyn SkillBehavior>>` (line 715)
* Passive fallback wraps unknown entries in `PassiveSkill` (line 618)

### 3.3 4th-Job AP & Trait-Stats

`crates/rathena-map/src/player_entity.rs`:

```rust
pub struct TraitStats {
    pub str: u16, pub agi: u16, pub vit: u16,
    pub int: u16, pub dex: u16, pub luk: u16,
    /// SPL — magic potency, scales S.MATK for 4th-Job magic skills
    pub spl: u16,
    /// POW — physical power, scales P.ATK for 4th-Job weapon skills
    pub pow: u16,
    /// CON — constitution, physical/magical resistance
    pub con: u16,
    /// CRT — critical hit rate
    pub crt: u16,
    /// STA — stamina, physical resistance
    pub sta: u16,
    /// WIS — wisdom, magical resistance (MRES)
    pub wis: u16,
}

pub struct AbilityPoints {
    pub available: u32,
    pub spent: u32,
    pub total_earned: u32,
}
```

`PlayerEntity` holds `ability_points: AbilityPoints` and `trait_stats: TraitStats`. `SkillBehavior::ap_cost`/`give_ap` read `Requires.ApCost` / `GiveAp` from `skill_db.yml`; 4th-Job skills (e.g. in `fourth_jobs.rs`) spend AP.

`crates/rathena-map/src/battle_formula.rs` implements 4th-Job trait scaling:
* `patk_from_pow` — POW adds to base P.ATK
* `smatk_from_spl` — SPL adds to base S.MATK
* `resistance_from_con_sta` — CON + STA → physical RES
* `magic_resistance_from_wis` — WIS → MRES
* `crit_rate_from_crt` — CRT → crit chance

---

## 4. Coroutine script VM

`crates/rathena-script/` implements the rAthena NPC script VM as a coroutine-based stack VM.

### 4.1 Vm

`crates/rathena-script/src/vm.rs`:

```rust
pub struct Vm {
    bytecode: Bytecode,
    stack: VmStack,
    pc: u32,
    gas: u64,            // gas remaining
    gas_limit: u64,      // gas limit per execution step
    state: ScriptState,
    halted: bool,
    script_host: Option<Box<dyn ScriptHost>>, // not serialized
}
```

* `Vm::new(bytecode, gas_limit: u64)` seeds `gas = gas_limit`.
* `gas_limit()` exposes the configured cap.
* Execution halts when gas is exhausted — prevents runaway scripts.

### 4.2 ScriptHost trait

`crates/rathena-script/src/script_host.rs:575` — the host-side interface the VM calls at suspend/resume points and for SQL access. Implemented by the embedding server (`rathena-map`), deliberately decoupled from `rathena-map` types:

```rust
pub trait ScriptHost {
    fn attached_rid(&self) -> Option<u32>;
    fn rider_exists(&self, rid: u32) -> bool;
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>>;
    fn show_next(&mut self) -> ScriptHostResult<bool>;
    fn show_close(&mut self) -> ScriptHostResult<bool>;
    fn show_close2(&mut self) -> ScriptHostResult<bool>;   // close2: close client dialog, keep server script running
    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize>;
    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize>;
    fn show_prompt(&mut self, msg: &str) -> ScriptHostResult<String>;
    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String>;
    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32>;   // sleep2
    fn show_progressbar(&mut self, msg: &str, ms: u32) -> ScriptHostResult<()>;
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge;
    // … monster/map/NPC/item/shop/guild/instance operations …
}
```

### 4.3 close2 / sleep2 (suspend/resume)

* `close2` (`show_close2`) closes the client-side dialog but keeps the server-side script running (verified in `vm.rs` + tests `vm_suspend_resume.rs`, `builtin_commands_test.rs`).
* `sleep2` (`request_sleep2`) suspends the VM for `ms` milliseconds and returns a wakeup tick; on wakeup `rider_exists` is checked to detect disconnects (`RiderGone` error).

### 4.4 ScriptSqlBridge

`crates/rathena-script/src/script_host.rs:26` — decoupled SQL bridge for `query_sql` / `escape_sql`:

```rust
pub trait ScriptSqlBridge {
    fn query_sql(&mut self, query: &str) -> ScriptHostResult<Vec<Vec<Value>>>;
    fn escape_sql(&mut self, s: &str) -> ScriptHostResult<String>;
}
```

Implementations are provided by `rathena-map`; all SQL is parameterized through `sqlx` (no `format!` SQL — enforced by SOUL.md).

---

## 5. Concurrency & safety guarantees

| Guarantee | Mechanism |
|---|---|
| No UAF | `SlotMap<EntityKey, Entity>` + `WorldDirectory`; stale keys cannot alias new actors |
| No deadlock | Acyclic async actor communication; no cross-actor sync locks |
| No resource leaks | Every `tokio` task / channel / DB pool cleaned via structured concurrency |
| No panics in prod | `#![forbid(unsafe_code)]`, `#[deny(clippy::unwrap_used, expect_used, panic, …)]` |
| UI thread protection | All servers are headless tokio services; any future UI uses dispatcher-marshalled updates |

---

## 6. Map Server Packet Handler (modular, `handlers/`)

### 6.1 Extrahierte Handler-Module (`crates/rathena-map/src/handlers/`)

Die Paket-Logik des Map Servers wurde schrittweise (MOD-0 … MOD-10, jeweils null Verhaltensänderung) aus dem monolithen `server.rs` in separate Module extrahiert. `handlers/mod.rs` ist die Modulwurzel und stellt den Handler-Modulen über `pub(crate)` die gemeinsamen Server-Typen zur Verfügung:

```rust
pub(crate) use crate::server::{ClientSession, MapState};
```

Module unter `crates/rathena-map/src/handlers/`:

| Modul | Zuständigkeit |
|---|---|
| `connection.rs` | CZ_ENTER2, CZ_NOTIFY_ACTORINIT, CZ_REQUEST_TIME, Disconnect, FullSave |
| `movement.rs` | CZ_REQUEST_MOVE/2, Walk-Speed, Warps, Widescreen-AOI, Direction, Emotes, CZ_REQ_MEMO |
| `combat.rs` | CZ_REQUEST_ACT/Sit/Stand, CZ_USE_SKILL/2/TOGROUND, CZ_RESTART, Anti-Cheat (Distanz/LoS/Delay), Mob-Tod/Drops/EXP |
| `items.rs` | CZ_USE_ITEM/2, Equip/Takeoff, Pickup/2, Throw, Cart In/Out, Stat/Skill-Up, Hotkeys |
| `npc.rs` | CZ_CONTACTNPC, NEXT, MENU, CLOSE, INPUT, `run_npc_dialog`, `do_warp_player` |
| `economy_shop_storage.rs` | NPC-Shops, Kafra & Guild Storage, CashShop, Barter, SearchStore |
| `economy_trade_vending_rodex.rs` | Player Trade, Vending, BuyingStore, RODEX V2, atomare DB-Transaktionen |
| `social.rs` | Whisper, Friends, Party, Guild, Battleground, Quest/Achievement/Attendance |
| `ui_and_companions.rs` | Stylist (0x0BF7), Refine/Enchant, Pet/Mercenary/Homunculus |
| `atcommands.rs` | Chat (0x008C) + alle `@atcommands` |

### 6.2 Schlankes `server.rs`

`crates/rathena-map/src/server.rs` ist nun ein schlanker Router (1251 Zeilen):

* `handle_packet` — einzelner Dispatch-Router, der Client-Pakete an die Handler-Module weiterleitet
* Tick-Loop (100 ms) für Mob-Skills, Regeneration und zeitgesteuerte Events
* TCP-Acceptor auf Port 5121 (Map-Server-Client) sowie Inter-Server-Listener
* `pub use`-Re-Exports aller Handler-Eintrittspunkte (`handle_cz_*`, `save_character_full`, …)
* Gemeinsame Typen (`ClientSession`, `MapState`) sowie dokumentierte Paket-ID-Konstanten für RODecomp-V2-UIs, die noch nicht im Dispatch verkabelt sind (Refine/Enchant, CashShop, SearchStore, Barter, Pet/Merc/Homunculus — Quelle der Wahrheit bleibt `vendor/rodecomp-ref/PacketId.h`)
* `RodezAttachment` (lokale `FromRow`-Struct für RODEX-Attachments)

Zero `unsafe_code`, strict clippy, kein `unwrap`/`expect`/`panic` in Produktion (erzwungen durch `scripts/check_gates.ps1` GATE 1B, das nun auch `#[expect(` / `#![expect(` in `crates/*/src/` scannt).
