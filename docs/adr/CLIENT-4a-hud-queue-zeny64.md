# ADR CLIENT-4a: Live-Ping/FPS-HUD, Smart-Cast Skill/Item-Queue und 64-Bit-Zeny-Anzeige für Yggdrasil.exe

## Status
Proposed

## Kontext
Der Open-C++-Client (Yggdrasil.exe, gebaut aus `vendor/rodecomp-ref/Source/`, Matching-Decompilation von Ragexe 2026-02-19, PACKETVER 20260219) liefert aktuell:
- keine Echtzeit-Anzeige von Ping (ms) und FPS im Ingame-HUD,
- keine Pufferung von Skill-/Item-Eingaben während Cast-/Aftercast-Delay (jeder Tastendruck während des Delays geht verloren oder wird als Fehlversuch angezeigt),
- eine 32-Bit-`int`-Zeny-Speicherung (`CSession::m_zeny`) mit entsprechender 32-Bit-Formatierung/Truncation in der UI, obwohl der Server Zeny bereits als `int64_t` sendet.

`vendor/` ist in `.gitignore` und bleibt sauber. Alle C++-Änderungen leben als Patch unter `patches/rodecomp/` und werden durch `scripts/build_client.ps1` auf eine temporäre Build-Kopie (`.build-client/`) angewendet.

## Root Cause (wortwörtlich analysiert in `vendor/rodecomp-ref/Source/` / `.build-client/Source/`)

### 1. Paket-IDs (PacketId.h)
**Datei:** `Source/Network/Packets/PacketId.h`
- Zeile 442: `ID_ZC_NOTIFY_TIME = 0x7f,` (Server benachrichtigt Client über Serverzeit)
- Zeile 1045: `ID_CZ_REQUEST_TIME = 0x7e,` (Client erfragt Serverzeit)
- Zeile 675: `ID_CZ_REQUEST_TIME2 = 0x360,` (zweiter TimeSync-Eintrag)
- Zeile 536: `ID_CZ_USE_SKILL = 0x113,` (Skill-Benutzung)
- Zeile 644: `ID_CZ_USE_SKILL2 = 0x438,` (Skill-Benutzung, erweiterte Variante)
- Zeile 510: `ID_CZ_USE_ITEM = 0xa7,` (Item/Trank-Benutzung)
- Zeile 645: `ID_CZ_USE_ITEM2 = 0x439,` (Item/Trank-Benutzung, erweiterte Variante)

### 2. TimeSync & Ping-Glättung
**Datei:** `Source/Client/Mode/GameModePackets.cpp`
- Zeile 21789-21792: `struct PACKET_ZC_NOTIFY_TIME { /* 0000 */ std::int16_t packetType; /* 0002 */ std::uint32_t time; };` — 6 Byte groß (static_assert Zeile 23242: `sizeof(PACKET_ZC_NOTIFY_TIME) == 0x6`).
- Zeile 24703-24724 (`case ID_ZC_NOTIFY_TIME`): `g_session.AddPingSample(timeGetTime() - this->syncRequestTick);` — misst die RTT zwischen `CZ_REQUEST_TIME` und `ZC_NOTIFY_TIME` und speichert ein Ping-Sample.
- Zeile 24715: `const std::uint32_t serverTime = packet->time;`
- Zeile 24723: `g_session.AddPingSample(...)` wird nur aufgerufen, wenn das Paket empfangen wird.

**Datei:** `Source/Client/Mode/GameMode.cpp`
- Zeile 8031: `this->syncRequestTick = timeGetTime();` — Zeitstempel beim Senden der Zeit-Anfrage.

**Datei:** `Source/Contents/Time/ClientTiming.cpp`
- Zeile 461-475 (`CSession::AddPingSample`): Puffer die letzten **3** Samples in `m_pingSamples`, berechnet den Durchschnitt (`sum / size`) und speichert ihn in `m_averagePing` (uint32_t, Millisekunden). Gibt `m_averagePing` zurück.

**Datei:** `Source/Client/Session/Session.h`
- Zeile 289: `/* 07A0 */ std::uint32_t m_averagePing;` — geglätteter Durchschnittsping in ms.
- Zeile 364: `/* 0FE4 */ std::list<std::uint32_t> m_pingSamples;` — letzte 3 Ping-Samples.
- Zeile 811: `std::uint32_t AddPingSample(std::uint32_t sample);`

### 3. Skill-/Item-Queue (Smart Cast) — Eingabe während Cast-Delay
**Datei:** `Source/Client/Session/Session.cpp`
- Zeile 2326-2334 (`CSession::IsRequestReady`): Durchsucht `m_requestTimers` nach `record.id == requestId || record.id == 0x241`; gibt `false` zurück, wenn `it->end - 100 > timeGetTime()` (also noch im Cooldown/Cast-Delay, mit 100ms Puffer). Sonst `true`.
- Das ist der Gate, der entscheidet, ob ein Skill-/Item-Request gesendet werden darf.

**Datei:** `Source/Client/Mode/GameMode.cpp`
- Zeile 3356: `if (this->ignoreSkillInterval == 0 && !g_session.IsRequestReady(argument1))` — Skill-Anfrage wird bei aktivem Delay **abgelehnt** (MSI_SKILLINTERVAL2-Meldung), **nicht gepuffert**.
- Zeile 3401-3410: Erfolglose Skill-Anfragen bauen `ID_CZ_USE_SKILL2` (0x438) und senden via `GetRagConnection().Send(...)`.
- Zeile 4130-4132: Item-Anfrage (`ID_CZ_USE_ITEM2`, 0x439) setzt `this->waitingUseItemAck = 1` und sendet sofort — ebenfalls ohne Pufferung während Delay.

**Datei:** `Source/Contents/Actors/Skill.cpp`, `Source/Contents/Skills/SkillInfo.cpp`
- SkillDelay-Logik (`g_skillDelayFields`, `CSkillActionMgr`, `OnGroundSkillCast`) existiert, aber es gibt **keine** 1-Slot-Eingabe-Queue für den Client.

### 4. HUD-Render / Text-Ausgabe
**Datei:** `Source/Client/Mode/GameMode.cpp`
- Zeile 9551-9576 (Haupt-Ingame-Render-Loop hinter `ShouldRenderFrame()`): `g_renderer->ClearWorld()`, `camera->Render()`, `DrawMiniMap()`, `g_windowMgr.DrawCenteredBackground()`, `g_windowMgr.DrawWindows()`, `DrawDragCursor()`, `DrawCursor()`, `DrawMiniMapNumber()`, `DrawFadeIn()`, `g_renderer->DrawOverlays(...)`, `g_renderer->Present(1)` (Zeile 9575). Hier fehlt jede Echtzeit-HUD-Info.
- Zeile 8502-8505: Ladebildschirm-Render (separater Pfad).

**Datei:** `Source/Render/Renderer.h`
- Zeile 32: `virtual float FPS() const = 0;` — `g_renderer->FPS()` liefert die aktuelle Bilder- pro-Sekunde-Rate.
- Zeile 69: `int DrawBackBufferText(int x, int y, const char* text, COLORREF color);` — zeichnet Text direkt auf das Backbuffer (geeignet für HUD-Overlay über dem D3D-Inhalt).

### 5. Zeny — 32-Bit-Truncation in der UI
**Datei:** `Source/Client/Session/Session.h`
- Zeile 426: `/* 16F0 */ int m_zeny;` — Zeny ist `int` (32-Bit, signed), static_assert Zeile 1520: `offsetof(CSession, m_zeny) == 0x16F0`. Werte >= 2^31 werden hier bereits beim Speichern trunciert.

**Datei:** `Source/Client/Mode/GameModePackets.cpp`
- Zeile 12985-12990 (`case SP_ZENY`): `g_session.m_zeny = p->value;` — `p->value` kommt als 64-Bit-Wert vom Server, wird in `int m_zeny` trunciert.

**Datei:** `Source/Client/Mode/GameModeNotices.cpp`
- Zeile 2940-2941: `BankDepositAckPacket` hat `/* 0004 */ std::int64_t value;` — der Server sendet Zeny als `int64_t`.
- Zeile 2951: `g_session.m_zeny = packet->zeny;` — wieder Truncation von int64 auf int.
- Zeile 3655: `g_session.m_zeny = static_cast<int>(packet->value);` — explizite int-Truncation.

**Datei:** `Source/Utility/Text/GroupedInteger.cpp`
- Zeile 41: `char* FormatGroupedInteger(std::int64_t value, char* output, int capacity)` — **64-Bit-Overload existiert bereits** (nutzt `%I64d`).
- Zeile 53: `char* FormatGroupedInteger(int value, char* output, int capacity)` — 32-Bit-Overload.

**Datei:** `Source/UI/Status/UIBasicInfoWnd.cpp`
- Zeile 426-431: `FormatGroupedInteger(g_session.m_zeny, zenyBuffer, 64);` — ruft den **int**-Overload auf (da `m_zeny` `int` ist), Zeile 431 zeichnet Zeny rechtsbündig (`DrawRightAlignedText`).
- Zeile 701, 779: weitere `FormatGroupedInteger(g_session.m_zeny, ...)`-Aufrufe (int-Overload).

**Datei:** `Source/UI/Dialogs/UIMessageBox.cpp`
- Zeile 434: `const long long cash = g_session.m_zeny;` (implizite Erweiterung, aber Wert bereits trunciert).
- Zeile 465: `return cash + amount > 0x7FFFFFFF ? ...` — 32-Bit-Cap `0x7FFFFFFF` begrenzt Zeny-Berechnungen.
- Zeile 543: `FormatGroupedInteger(g_session.m_zeny, number, 260);` — int-Overload.

**Datei:** `Source/UI/Edit/UIEditCtrl.cpp`
- Zeile 4384, 11037: `FormatGroupedInteger(g_session.m_zeny, grouped, 32);` — int-Overload.
- Zeile 6841: `if (static_cast<long long>(price * item.quantity) + g_session.m_zeny + pending <= 0x7FFFFFFF)` — 32-Bit-Cap.

**Datei:** `Source/UI/Window/UIFrameWnd.cpp`
- Zeile 627: `if (static_cast<unsigned int>(g_session.m_zeny + static_cast<int>(amount)) > 0x7FFFFFFFu)` — 32-Bit-Cap.

**Datei:** `Source/UI/Rodex/UIRodexComposeWnd.cpp`
- Zeile 497: `FormatGroupedInteger(static_cast<std::int64_t>(g_session.m_zeny), zenyBuf, sizeof(zenyBuf));` — **bestehende Vorlage** für int64_t-Zeny-Formatierung per Cast am Call-Site.

**Datei:** `Source/Client/Replay/Replay.cpp`
- Zeile 1285: `AppendRecord(records, MakeReplayRecord(1051, &this->m_zeny, sizeof(this->m_zeny)));` — `sizeof(m_zeny)` bestimmt Replay-Record-Größe (4 Byte bei `int`).

**Datei:** `Source/Client/Session/ClientState.cpp`
- Zeile 1325: `std::memcpy(&this->m_zeny, data.data() + offset, header.bytes);` — empfängt Zeny aus Server-Daten; `header.bytes` muss zur Zielgröße passen.

## Fix

### Patch 0004 — CLIENT-4a (drei Features in einem Patch)

#### 3.1 64-Bit-Zeny-UI-Anzeige (`Client/Session/Session.h`, `Client/Session/ClientState.cpp`, `Client/Replay/Replay.cpp`, `UI/Status/UIBasicInfoWnd.cpp`, `UI/Dialogs/UIMessageBox.cpp`, `UI/Edit/UIEditCtrl.cpp`, `UI/Window/UIFrameWnd.cpp`, `UI/Shop/*`, `UI/Rodex/*`, `UI/StylingShop/*`, `UI/Acceptance/*`)
- `CSession::m_zeny` wird von `int` auf `std::int64_t` geändert (Offset 0x16F0 bleibt, da das Feld an gleicher Position verbleibt; alle nachfolgenden Felder rücken um 4 Byte nach, Offset-Kommentare und `static_assert` werden angepasst).
- Server-seitige Zeny-Werte (`p->value`, `packet->zeny`, `packet->value`) kommen bereits als `int64_t` und werden nun verlustfrei gespeichert.
- Alle UI-Formataufrufe nutzen den `FormatGroupedInteger(std::int64_t, …)`-Overload (kein Truncation mehr bei der Anzeige).
- 32-Bit-Caps (`0x7FFFFFFF`, `0x7FFFFFFFu`) an Zeny-relevanten Stellen werden auf 64-Bit-Äquivalente angehoben.
- `sizeof(m_zeny)` in `Replay.cpp` folgt automatisch dem neuen Typ (8 Byte); Schreib- und Lesepfad bleiben konsistent.
- `ClientState.cpp::memcpy` nutzt `header.bytes` (unverändert, muss 8 Byte liefern).

#### 3.2 Live-Ping (ms) & FPS im HUD (`Client/Mode/GameMode.cpp`, `Client/Session/Session.h`, `Client/Session/Session.cpp`)
- Ping: `g_session.m_averagePing` (bereits geglätteter Durchschnitt der letzten 3 Samples, ms) wird im HUD angezeigt.
- FPS: `g_renderer->FPS()` wird im HUD angezeigt.
- Rendering: In der Haupt-Render-Schleife (nach `g_windowMgr.DrawWindows()`, vor `Present`) wird dezent `Ping: XX ms | XXX FPS` in einer Ecke gezeichnet (`DrawBackBufferText`).
- Ein-/Ausblendbar über die Chat-Befehle `/ping` und `/fps` (Toggle-Flags `g_hudPingVisible` / `g_hudFpsVisible`, Default ein).
- Die Befehle werden in der Chat-Command-Erkennung (`GetTalkType` / `m_commandIds`) registriert und toggeln die Flags.

#### 3.3 1-Slot Skill-/Item-Input-Queue ("Smart Cast") (`Client/Mode/GameMode.cpp`, `Client/Session/Session.h`, `Client/Session/Session.cpp`, neue Datei `Client/Input/InputQueue.cpp` + Header)
- Neue Klasse `CInputQueue` mit genau **1 Slot** (max. eine gepufferte Aktion), TTL **250 ms**.
- Wird ein Skill (`ID_CZ_USE_SKILL2`) oder Item (`ID_CZ_USE_ITEM2`) gedrückt, während `IsRequestReady == false` (letzte ~150 ms eines Cast-/Aftercast-Delays), wird die Aktion (Typ, ID, Level, Ziel, Enqueue-Zeit) im Queue-Slot gespeichert (vorheriger Slot-Inhalt wird ersetzt, kein Stapeln/Spam).
- Jeder Frame/Tick: Wenn der Queue-Slot belegt ist und die Cast-Sperre abgelaufen ist (`IsRequestReady == true`) ODER die TTL abgelaufen ist, wird die Aktion einmalig gesendet und der Slot geleert.
- Nach erfolgreichem Send wird der Slot geleert (kein Wiederholen/Spam).
- Maximale TTL 250 ms verhindert, dass veraltete Eingaben nach langer Verzögerung noch ausgeführt werden.

## Prüfung
- `scripts/build_client.ps1` baut `dist/Yggdrasil/client/Yggdrasil.exe` (Release, Exit 0), wendet die Patches 0001..0004 an, `vendor/rodecomp-ref/` bleibt unberührt.
- C++ Unit-Test für `AddPingSample`-Glättung (3-Sample-Durchschnitt) und `CInputQueue` (1 Slot, TTL 250ms, kein Spam, automatischer Versand nach Delay) — Exit 0.
- `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` -> ALL GATES PASSED (Exit 0).
- Zeny-Werte > 2^31 werden in der UI korrekt dargestellt (keine negative/Truncated-Anzeige mehr).
- `/ping` und `/fps` schalten die HUD-Anzeige ein/aus.

## Commit
`feat(client): add CLIENT-4a live Ping/FPS HUD, skill input queue and 64-bit zeny formatting`
