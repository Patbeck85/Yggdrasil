# 03 — Legacy Bug Elimination & Security Hardening Matrix (v2)

Der KI-Agent darf keine bekannte Schwachstelle aus C++-rAthena reproduzieren:

| # | rAthena C++ Problemklasse / Konkreter Bug | Auswirkung im Original | Verbindliche Rust-Enterprise-Lösung |
|---|---|---|---|
| B-01 | SQL-Injection (z. B. CVE-2025-58448 in partybooking_controller.cpp) | DB-Kompromittierung | 100 % Parametrisierte Queries (sqlx::query! / QueryBuilder::push_bind) + strikte DTO-Validierung. |
| B-02 | Integer Overflows & Truncation (t_exp -> int, Zeny-/Damage-Overflows) | Dupe-Exploits, falscher Schaden | checked_* / saturating_* Arithmetik, Zwischenwerte in i128/u64, explizites clamp_to_packet(). |
| B-03 | **Use-After-Free (block_list*, delay_damage, Timer-Args)** | Map-Server-Segfaults | SlotMap<EntityKey, Entity> + WorldDirectory (EntityId -> (MapId, EntityKey)). Bei Disconnect/Warp vor delay_damage-Ablauf: sauberer Check & Abbruch statt Crash. |
| B-04 | Fehlender DB-Reconnect bei MySQL-Neustart | Datenverlust, hängender Server | sqlx::MySqlPool Auto-Reconnect, Circuit Breaker, Retry-Queue, /readyz Status. |
| B-05 | Race Conditions & Item/Zeny-Duping | Item-Vervielfachung unter Last | Single-Writer-Ownership + atomare DB-Transaktionen (FOR UPDATE) + Unique-Item-Tracking. |
| B-06 | Packet-Buffer-Overread & Struct-Mismatch | Absturz durch manipulierte Bytes | Bounds-checked Decoding (bytes::Buf) + 100 % Verifikation jedes 20260219-Pakets gegen vendor/rodecomp-ref/. |
| B-07 | **Non-Reentrant Script Engine & while(1)-DoS** | Map-Freeze, verlorene rid, close2-Bugs | Bytecode-VM mit Instruction-Budget (Gas Limit), serialisierbaren Coroutines (EntityId/EntityKey) & sauberem close2 Post-Close-Execution-State. |
| B-08 | Unvalidierte HTTP-Uploads (Web-Embleme) | DoS / Path Traversal | Body-Size-Limits, Magic-Byte/BMP/GIF-Header-Check, Transparenz-Limit, Session-Auth. |
| B-09 | **Stille Parse-Fehler in conf/ & db/** | Halb-geladene DBs im Betrieb | Strikte serde-Deserialisierung (Fail-Fast beim Start mit Datei+Zeile). |
| B-10 | Unsichere Passwörter & Klartext Inter-Server | Account-Leak / Spoofing | Argon2id + Constant-Time-Check (mit Legacy-MD5-Support falls RODecomp MD5 nutzt); mTLS/HMAC intern. |
| B-11 | **PACKETVER 20260219-Lücken in rAthena** (z. B. 0x0BF7 Stylist-Paket -> Disconnect) | Session-Abbruch in neueren UIs | Vollständiger Audit gegen vendor/rodecomp-ref/: 0x0BF7 (LOOK_BODY2-Mapping) und alle 20260219-UIs (Reputation, Rune, Laphine, Attendance) lückenlos unterstützt. |
| B-12 | **Unsicheres query_sql in NPC-Scripts** | DB-Manipulation durch fehlerhafte Custom-Scripts | Isolierte ScriptSqlBridge (eigener DB-User mit minimalen Rechten / Query-Timeout / Audit-Log / optional Read-Only-Mode). |