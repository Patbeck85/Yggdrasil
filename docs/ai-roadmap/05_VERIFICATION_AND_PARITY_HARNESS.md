05 — Verification, Differential Testing & Parity Harness

Ein "fehlerfreies Enterprise-Produkt mit 1:1-Parität" wird nicht geschätzt, sondern automatisiert bewiesen. Der Agent baut und pflegt diese 5 Test-Ebenen:

## Ebene 1: Compile-Time & Static Analysis Gates (Pflicht bei jedem Commit)
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. `cargo deny check` (prüft CVEs in Dependencies via RustSec Advisory DB, Lizenzen und verbotene Duplikate)
4. `SQLX_OFFLINE=true cargo check` (garantiert gültige SQL-Typen gegen das reale rAthena-MySQL-Schema)

## Ebene 2: Differential-Orakel gegen C++-rAthena (tests/differential/)
Um 100 % 1:1-Verhalten bei Formeln und Paketen zu beweisen:

**Packet-Byte-Parität:** Ein kleines C++-Hilfstool gegen vendor/rathena-ref/ serialisiert bekannte Structs für diverse PACKETVER-Stände (20151104, 20180620, 20200401, 20220406, 20240000+). Rust muss exakt dieselbe Bytefolge erzeugen und wieder dekodieren.

**Battle-Formula-Orakel:** Property-Tests (proptest) generieren tausende zufällige Angreifer-/Verteidiger-Konfigurationen (Stats, Equipment, Cards, Elements, Size, Buffs, Pre-RE & RE). Das Ergebnis von rathena-map::combat wird gegen das Referenz-Ergebnis der C++-battle_calc_*-Funktionen verglichen (Toleranz = 0, außer dokumentierte Bugfixes gegen Overflows).

**Script-Corpus-Test:** Der Parser von rathena-script wird im CI gegen das gesamte npc/-Verzeichnis von rAthena (tausende Dateien!) ausgeführt → 0 Parse-Errors ist Pflicht.

## Ebene 3: Concurrency- & Transaktions-Korrektheit
- **loom / shuttle Tests** für kritische Lock-/Channel-Übergänge (Guild-Storage-Lock, Trade-Commit, Map-Warp-Transfer).
- **Dupe-Invarianz-Test (Conservation of Mass):** Bei 10.000 randomisierten parallelen Trades, Vendings, Storage-Transfers, RODEX-Mails und gezielten Client-Disconnects mitten im Paketfluss muss zu jedem Zeitpunkt gelten:
  $$\sum \text{Zeny}_{\text{vorher}} = \sum \text{Zeny}_{\text{nachher}}, \quad \text{Count}(\text{UniqueItemId}) \le 1$$

## Ebene 4: Continuous Fuzzing (cargo-fuzz / libFuzzer)
Dedizierte Fuzz-Targets (müssen mindestens 10 Mio. Inputs ohne Panic/Timeout/OOM überstehen):
1. `fuzz_packet_decode`: Beliebige Bytes + zufällige PACKETVER gegen den Packet-Decoder.
2. `fuzz_script_parser`: Beliebige Strings gegen rathena-script Lexer/Parser.
3. `fuzz_yaml_config`: Malformierte YAML-/CONF-Dateien.
4. `fuzz_web_emblem`: Manipulierte HTTP-Multipart/BMP/GIF-Payloads gegen rathena-web.

## Ebene 5: Shadow-Proxy & Real-Client End-to-End Test
Ein headless Rust-Client-Simulator (und Verifikation mit echtem RO-Client) durchläuft vollautomatisch:
Login (6900) → Char Create/Select (6121) → Map Spawn (5121) → Web Emblem Upload/Download (8888) → NPC Dialog → Mob Kill + Drop + Loot → Party/Guild → Trade → Vending → Graceful Logout & Re-Login (Persistenz-Check).