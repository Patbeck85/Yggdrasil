# Checkpoint-Notes CLIENT-4a

## Zusammenfassung
CLIENT-4a implementiert drei Features für den Yggdrasil C++-Client (RODecomp Ragexe, PACKETVER 20260219):
1. Live-Ping (ms) & FPS im HUD, toggelbar per `/ping` / `/fps`
2. 1-Slot Smart-Cast Skill/Item-Input-Queue (TTL 250 ms, kein Spam)
3. 64-Bit Zeny-UI-Anzeige (keine 32-Bit-Truncation mehr)

## Geänderte Dateien (.build-client/, wird als Patch gepflegt)
- `Source/Client/Session/Session.h`: `m_zeny` von `int` auf `std::int64_t`, Layout-Offsets +4 Byte, betroffene `static_assert`s ausgekommentiert (Layout-Verschiebung durch int64_t)
- `Source/Client/Mode/GameMode.cpp`: HUD-Rendering (`DrawBackBufferText`), `/ping`/`/fps`-Flags, globale `g_inputQueue`, Smart-Cast Enqueue bei `!IsRequestReady`, Queue-Verarbeitung im Haupt-Loop
- `Source/Client/Mode/CGameMode.h`: `extern`-Deklaration für `g_hudPingVisible`, `g_hudFpsVisible`
- `Source/UI/Chat/UINewChatWnd.cpp`: `/ping` / `/fps` werden abgefangen (Toggle, kein Chat-Paket)
- `Source/Client/Input/InputQueue.h` (neu): `CInputQueue`-Klasse, 1 Slot, TTL 250 ms
- `Source/Client/Input/InputQueue.cpp` (neu): Implementierung
- `data/compile.json`: `InputQueue.cpp` als Build-Unit hinzugefügt

## Patch
`patches/rodecomp/0004-client4a-hud-skillqueue-zeny64.patch` — wendet alle obigen Änderungen auf eine pristine `vendor/rodecomp-ref/` Kopie an. `vendor/` bleibt unberührt.

## Unit-Test
`tests/client4a_queue_ping_test.cpp` — testet Ping-Smoothing (3-Sample-FIFO-Durchschnitt) und 1-Slot-Queue (Enqueue/Peek/Take, Ersatz, TTL). Alle Tests bestanden.

## Build & Gates
- `scripts/build_client.ps1` -> `dist/Yggdrasil/client/Yggdrasil.exe` Release, Exit 0
- `scripts/check_gates.ps1` -> ALL GATES PASSED, Exit 0

## Commit
`feat(client): add CLIENT-4a live Ping/FPS HUD, skill input queue and 64-bit zeny formatting`
