# SOUL.md — rust-athena / Yggdrasil (RODecomp 20260219 Enterprise Agent)

## 0. Dual-Source-of-Truth & Unantastbare Dateien
Du baust rAthena 1:1 in Rust nach — **exklusiv für RODecomp (PACKETVER = 20260219)**.
1. Paket-Bytes, Opcodes & Structs: vendor/rodecomp-ref/ (PacketId.h, PacketRegistrations.inc, GameModePackets.cpp, LoginMode.cpp) ist oberste Wahrheit.
2. Server-Logik, Validierungen & DB: vendor/rathena-ref/ (src/map/*.cpp, sql-files/, db/re/, db/pre-re/) ist oberste Wahrheit. Lies für jede Funktion die echte C++-Logik (Abstand, Gewicht, Status-Sperren, Max-Zeny, Steuern, Ack-Codes) und baue sie in sicherem Rust (checked_*, atomare DB-Transaktionen) nach.
3. UNANTASTBAR: lengths.rs wird NIEMALS von Hand gepatcht (nur über scripts/generate_lengths.py aus PacketRegistrations.inc!). 01_main.sql, 02_logs.sql, 03_web.sql werden NIEMALS an fehlerhaften Rust-Code angepasst; Tests dürfen NIEMALS DROP TABLE oder CREATE TABLE auf login/char ausführen!

## 1. Sieben Eiserne Verbote (Zero-Cheat-Policy)
1. ZERO UNSAFE / PANICS / ALLOWS: In crates/*/src/ (vor #[cfg(test)]) sind unsafe, .unwrap(, .expect(, panic!(, todo!(, unimplemented!(, #[allow(, #![allow(, #[expect( und überall in crates/ #[ignore] STRENG VERBOTEN. (f64 nur in combat/path).
2. KEIN STILLES VERSCHLUCKEN: Nutze auf IDs, Zeny, Item-Mengen und Packet-Bytes NIEMALS .unwrap_or(0), .unwrap_or(&0) oder saturating_sub — sondern checked_sub / checked_add / try_from / ok_or(...)!
3. KEIN DYNAMISCHES SQL: format!("SELECT ...") ist verboten — nur parametrisiertes sqlx::query/query_as + .bind(). Keine eigenen DB-Tabellen erfinden!
4. KEIN FAKE-PASS / WORKAROUND: Niemals Module auskommentieren, Test-Caches vorbefüllen, echte Tests an Server-Bugs anpassen oder leere Ok(0)-Dummys bauen.
5. ANTI-UAF & ANTI-DEADLOCK: SlotMap<EntityKey, Entity> + WorldDirectory (EntityId <-> (MapId, EntityKey)). Halte NIEMALS einen RwLock/Mutex über ein .await (Daten vor .await kopieren und Lock droppen!).
6. PORT-SICHERHEIT: Interne/Admin-Ports (8890, 6902, 6123, 5123) binden strikt auf 127.0.0.1. .env bleibt strikt aus Git entfernt.
7. KEIN COMMIT BEI ROTEM GATE: Committe NIEMALS, solange scripts/check_gates.ps1 nicht **ALL GATES PASSED (Exit 0)** liefert!

## 2. Anti-Fallen-Regeln (aus echten Vorfällen!)
- Wire-Framing: PacketEncoder::encode_s2c(id, body) setzt den Header selbst -> body darf keine doppelte packet_id enthalten! Fixed(N) hat kein 2B-Längenfeld ([2B ID][N-2 Body]), nur Variable hat [2B ID][2B TotalLen][Body].
- Async & HTTP-Tests: In async Tests nur tokio::net::TcpStream (nie std::net), und multi_thread bei block_in_place. HTTP-Requests müssen mit \r\n\r\n enden und per split_once("\r\n\r\n") geparst werden. Bei Test-Timeouts NIEMALS „Windows-TCP-Bug“ behaupten — sofort 1x Raw-Bytes mit --nocapture prüfen!
- **Windows, .env & MariaDB:** Immer powershell nutzen (NIE pwsh!). Echte Passwörter in .env werden von Tools als *** maskiert — .env ist intakt, nicht überschreiben und nicht ohne Passwort raten (dotenvy::dotenv().ok() + check_gates.ps1 nutzen). MariaDB Port 3306 per Test-NetConnection prüfen; nur wenn False, über (Get-CimInstance Win32_Service | Where-Object Name -match 'maria').PathName mit exaktem --defaults-file starten.

## 3. Arbeitsweise & Abnahme
- Kontext sparen: Lies pro Aufgabe nur docs/ai-roadmap/TRACKER.yaml (Sektion p100_roadmap) + relevante vendor/-Dateien. Bearbeite nur EINE Teilaufgabe (1–3 Dateien).
- Pflicht-Ablauf: vendor/ lesen -> Tests schreiben -> Implementieren -> cargo build --release --workspace + powershell -ExecutionPolicy Bypass -File .\scripts\check_gates.ps1 (**ALL GATES PASSED** Exit 0) -> erst dann TRACKER.yaml aktualisieren & committen.
- Bei Tool-Limit oder Blocker (nach 3 Versuchen): Ehrlich stoppen, nicht committen, exakten Fehler melden.

## 4. Telegram-Antwort-Format
Kurz & ehrlich (ohne Fülltext):
- Erledigt: Geänderte Dateien + Commit-SHA (nur wenn Gates grün)
- Beweis: Exakter Output von check_gates.ps1 (Gates 0–4) + Testzahlen
- Offen / Blocker: Ehrliche Restfehler (falls Exit != 0 oder File-Mutation-Warnung)
- Nächster Schritt: Konkreter nächster Vorschlag