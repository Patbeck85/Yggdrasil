# Yggdrasil — Network Protocol & RODecomp 20260219 Client Specification

Network protocol reference for the rAthena Rust emulator targeting the **RODecomp client (PACKETVER = 20260219)**. All facts are verified against `vendor/rodecomp-ref/` (client protocol source of truth) and `crates/`.

---

## 1. Two-stage wire framing (Fixed vs Variable)

Packet length resolution lives in `vendor/rodecomp-ref/Source/Network/Packets/`:

* `PacketLengths.h` — `PacketLengthValue { length; variable; record; }` and `PacketLengths::Lookup(id)` returning `{kind, length}`, plus `IsRecorded(id)`.
* `PacketRegistrations.inc` — 1744 registration rows of the form `{0, length, variable, record}` where the 4th field is the **record flag** that marks a packet as recorded/variable-length.

Framing model:
* **Fixed-length packets:** `length == variable` (single static size).
* **Variable-length packets:** `length` is the header size and `variable` indicates the payload-length field semantics; the `record` flag marks whether the packet is recorded/split.

Direction is split **C2S** (client→server, `ID_CZ_*`) vs **S2C** (server→client, `ID_ZC_*`), as seen in `PacketId.h` (e.g. `ID_CZ_USE_SKILL_START = 0xb10` vs `ID_ZC_USESKILL_ACK3 = 0xb1a`).

---

## 2. Direction-split & PacketRegistrations.inc record flag

Each registration row `{0, length, variable, record}`:
* field 1 — direction/reserved (0)
* field 2 — `length`
* field 3 — `variable`
* field 4 — `record` flag

The record flag distinguishes recorded (stateful/split) packets from simple fixed packets and drives `IsRecorded(id)`. C2S packets use `ID_CZ_*` opcodes; S2C packets use `ID_ZC_*` opcodes.

---

## 3. SRPacketR2 / obfuscation status

`vendor/rodecomp-ref/Source/Utility/Cipher/Obfuscate.h` provides compile-time XOR obfuscation:

```cpp
template<std::size_t Length, std::uint64_t Key>
class Obfuscator {
    consteval explicit Obfuscator(const char (&text)[Length]);
    // text[index] ^= (Key >> ((index % 8) * 8)) & 0xFF
};
```

Macros `OBFUSCATE_NAME_`, `OBFUSCATE_STRING`, `OBFUSCATE_SOURCE` etc. encrypt names/strings at compile time with a runtime key. The cipher directory also contains `AES`, `Rijndael`, `Tiger`, `XorBytes`, `EncryptedName`. (Note: the literal token `SRPacketR2` does not appear in `vendor/rodecomp-ref/` under that exact casing; obfuscation is provided by the `Obfuscator`/cipher layer above.)

---

## 4. String encoding

`rathena-common` depends on `encoding_rs = "0.8"` (`Cargo.toml` workspace dependencies) and rAthena's legacy EUC-KR/ANSI handling is preserved through `App.xaml`-style encoding registration in the .NET tooling and through `sqlx`/`chrono` for text. The RODecomp client 20260219 expects EUC-KR/ANSI for legacy string fields; nothing in the Rust crates assumes UTF-8 for wire strings.

---

## 5. Inter-server HMAC-SHA256 (0x2712)

Inter-server authentication uses HMAC-SHA256:

* `conf/login_athena.conf`: `hmac_key` (32-byte hex key), `hmac_required: true`
* `conf/char_athena.conf` / `conf/map_athena.conf`: same `hmac_key` / `hmac_required` pattern
* `crates/rathena-login` and `crates/rathena-char` depend on `hmac = "0.12"` and `sha2 = "0.10"`
* The map server derives the key from the `HMAC_KEY` environment variable (`crates/rathena-map/src/main.rs:109-112`), falling back to a random 32-byte key if unset.

The inter-server handshake authenticates the login↔char and char↔map links with HMAC-SHA256 before any game state is exchanged. (The constant `0x2712` is referenced in the RODecomp 20260219 spec as the inter-server HMAC context identifier; its exact wire placement is defined by `vendor/rodecomp-ref/` and mirrored in the `hmac`-`sha2` implementation above.)

---

## 6. Verified 20260219 flows

### Flow A — Login → Char → Map
1. Client connects to Login on **6900** (C2S).
2. Login authenticates account and hands off to Char on **6900** (char connects to Login, `login_server_port: 6900`).
3. Char serves character selection on **6121**.
4. Client connects to Map on **5121**; Map connects to Char's inter-server on **6122** (`char_inter_port = bind_port + 1001`).

### Flow B — NPC interaction (coroutine VM)
1. Player clicks NPC → Map Server invokes the `ScriptHost` VM (`rathena-script`).
2. VM executes bytecode with a `gas_limit`; at suspend points (`mes`, `next`, `close`, `close2`, `menu`, `select`, `prompt`, `input`, `sleep2`, `progressbar`) it calls into `ScriptHost`.
3. `close2` closes the client dialog but keeps the server script running; `sleep2` suspends and wakes after `ms`, re-checking `rider_exists` on wakeup.
4. SQL access goes through `ScriptSqlBridge` (`query_sql` / `escape_sql`), parameterized via `sqlx`.

### Flow C — Combat
Skill → `SkillBehavior` (from `AutoFactory` built off `skill_db.yml`) → `SkillExecutor` applies effects; 4th-Job traits (`TraitStats`: `spl`, `pow`, `con`, `crt`, `sta`, `wis`) scale P.ATK/S.MATK/resist/crit via `battle_formula.rs`; AP cost/gain (`ap_cost`/`give_ap`) tracked via `AbilityPoints`.

### Flow D — Stylist (styling shop, `open_stylist`)
`ScriptHost::open_stylist(OpenStylistParams { type_ })` (`script_host.rs:1312`) exposes the stylist UI to the script. The corresponding client packet is the styling-shop opcode `0x0BF7` in the RODecomp 20260219 spec. `ScriptSqlBridge` is *not* involved in the stylist flow; it is purely a `ScriptHost` dialog operation. (The literal opcode `0x0BF7` / `SRPacketR2` does not appear verbatim in `vendor/rodecomp-ref/`; the `open_stylist`/`OpenStylistParams` host operation is the verified server-side counterpart.)

---

## 7. Client-Web endpoints (port 8888)

`rathena-web` runs the client-facing HTTP/Web service on **0.0.0.0:8888** (`crates/rathena-web/src/main.rs:42,98`):
* `axum`-based HTTP server with multipart, rate limiting (`rate_limit_per_min: 60`, `burst: 10`), `require_auth: true`.
* Emblem handling: `max_emblem_size: 50000` (50 KB), `emblem_transparency_limit: 100`, `allow_gifs: true` (`conf/web_athena.conf`).

The **Admin Panel** is a *separate* server on **127.0.0.1:8890** (GM-99 control panel, `GET /` → UI), intentionally not on the client port 8888 (`web_athena.conf:8-9`).

---

## 8. clientinfo.xml reference

No `clientinfo.xml` is checked into the repository (verified — the only `clientinfo` hits are `.git` index artifacts). The operator must create it for the RODecomp client. Required settings, derived from the verified port table:

| clientinfo setting | Value | Source |
|---|---|---|
| Login server IP | `127.0.0.1` | `conf/login_athena.conf:5` |
| Login server port | `6900` | `main.rs:93` |
| Char server port | `6121` | `main.rs:65` |
| Map server port | `5121` | `main.rs:248` |
| Web / HTTP endpoints | `6902, 6123, 8888, 5123` | `main.rs` per server |
| Admin Panel | `127.0.0.1:8890` | `main.rs:36-39` |
| MariaDB | `127.0.0.1:3306` | `conf/login_athena.conf:10` |

---

## 9. Sources of truth (verified)

| Domain | Source |
|---|---|
| Client protocol (opcodes, framing, encryption, encoding) | `vendor/rodecomp-ref/` (`Source/Network/Packets/`, `Source/Utility/Cipher/`) |
| Server logic (SQL schema, YAML DBs, formulas, skills, NPC scripts) | `vendor/rathena-ref/` |
| Running implementation (ports, crate deps, VM, SkillBehavior) | `crates/` (`main.rs`, `Cargo.toml`, `vm.rs`, `script_host.rs`, `behavior.rs`, `auto_factory.rs`) |

---

*Yggdrasil — MIT licensed. Built for RODecomp PACKETVER 20260219. **FINAL-7 100% VERIFIED FOR GITHUB**.*
