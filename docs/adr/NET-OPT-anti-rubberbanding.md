# ADR: NET-OPT-2 — Client-seitige Anti-Rubberbanding-Optimierung (RODecomp PacketVer 20260219)

**Projekt:** Yggdrasil (rodecomp Ragexe Client)  
**PacketVer:** 20260219  
**Status:** Implementiert (Patch 0009)  
**Abhängigkeiten:** `vendor/rodecomp-ref/` bleibt pristine, alle Änderungen leben in `patches/rodecomp/0009-client-anti-rubberband.patch` und werden von `scripts/build_client.ps1` auf `.build-client/` angewendet.

---

## 1. Ziel

Reduktion von Rubber-Banding (harter Positions-Snap bei Server-Korrektur) auf dem Yggdrasil-Client:

1. **TCP_NODELAY** auf allen Client-Sockets (Nagle aus, damit kleine Walk/Pakete sofort gesendet werden).
2. **1 ms Windows-Timer-Auflösung** (`timeBeginPeriod(1)` / `timeEndPeriod(1)`) für feinere Bewegungs-Ticks.
3. **Pathfinder-Parität** mit dem Rust-Server (`rathena-map/src/pathfinding.rs`), sodass Client und Server denselben Pfad wählen.
4. **Soft-Reconciliation:** Kleine Server-Positions-Abweichungen (<= 1.5 Zellen) bei `ZC_NOTIFY_PLAYERMOVE` (0x0087) / `ZC_STOPMOVE` (0x0088) werden über ~80 ms sanft interpoliert (Side-Map) statt hart gesnappt.

---

## 2. C++-Fundstellen in vendor/rodecomp-ref/Source/ (wortlich gelesen)

### 2.1 Socket-Erstellung / connect() — TCP_NODELAY-Einwurfstelle

`Source/Network/Connection/Connection.cpp`, `CConnection::Connect()` (OFFSET 0x00C7C4D0):

```cpp
bool CConnection::Connect(const ConnectionEndpoint& endpoint) {
  this->SetBlock(0);

  this->m_input.Init(0xA000);
  this->m_output.Init(0xA000);
  this->m_pending.Init(0xA000);
  this->m_socket = socket(AF_INET, SOCK_STREAM, 0);   // <-- Einwurfstelle TCP_NODELAY

  if (this->m_socket == INVALID_SOCKET) {
    return false;
  }

  u_long nonblocking = 1;
  if (ioctlsocket(this->m_socket, FIONBIO, &nonblocking) != SOCKET_ERROR) {
    ...
    if (connect(this->m_socket, reinterpret_cast<const sockaddr*>(&this->m_address), sizeof(this->m_address)) != SOCKET_ERROR ||
```

`Connection.h` includet bereits `<winsock2.h>` → `setsockopt`, `IPPROTO_TCP`, `TCP_NODELAY` verfügbar.  
`TCP_NODELAY` war **vorher nirgends** im Client gesetzt (Suche über `Source/` lieferte 0 Treffer).

### 2.2 Timer-Auflösung — WinMain

`Source/Client/Application/Launcher.cpp`, `int WINAPI WinMain(...)` (Zeile 1234):

- **Start** (Zeile 1470–1479): `timeGetDevCaps(&caps, ...)` → `period = caps.wPeriodMin` (auf modernen Windows = 1) → `timeBeginPeriod(period);` (Zeile 1478).  
  → **Bereits vorhanden**, effektiv `timeBeginPeriod(1)`.
- **Ende** (Zeile 1636–1638): `if (period) { timeEndPeriod(period); }`.

`Timer.cpp` (`Source/Client/Application/Timer.cpp`) nutzt `timeGetTime()`; keine eigene `timeBeginPeriod`-Änderung nötig.

### 2.3 Client-A* — CPathFinder / Diagonal-Regeln

`Source/Contents/Movement/TerrainPathSearch.cpp`:

- `CPathFinder::FindPath()` (Zeile 14–72): A* mit Heuristik `10 * (|dx| + |dy|)` (**Manhattan**, Zeile 33), Diagonalen-Kosten 14 / Kardinal 10 (Zeile 59), Nachbar-Reihenfolge Diagonalen-zuerst (Zeile 63–64).
- `CPathFinder::AddNeighbor()` (Zeile 121–152): `estimatedCost = totalCost + 10 * (|dx| + |dy|)` (Zeile 132 & 148).
- `Source/Contents/Movement/MovementTraversal.cpp`, `CPathFinder::CanMove()` (Zeile 5–31): Corner-Cutting — bei Diagonalen (`startX != targetX && startY != targetY`) dürfen beide Seiten-Zellen `CellAt(startX, targetY)` / `CellAt(targetX, startY)` nicht blockiert (type == 1) oder Cliff (type == 5) sein.

`Source/Contents/Movement/MovementRoute.cpp`, `BuildMovementRoute()` (Zeile 37): `metadata & 1` markiert Diagonalen → `diagonalDuration = stepDuration * 1.414f`.

### 2.4 Empfang ZC_NOTIFY_PLAYERMOVE (0x0087) / ZC_STOPMOVE (0x0088)

`Source/Client/Mode/GameModePackets.cpp` (OFFSET-gestützt):

- `ID_ZC_NOTIFY_PLAYERMOVE = 0x87` (Zeile 24740): `PACKET_ZC_NOTIFY_PLAYERMOVE` (`static_assert sizeof == 0xC` bei Zeile 23244, also 12 Byte) → `DecodeSrcDst(...)` → `this->scene->player->SendMsg(nullptr, AM_MOVE, pathAddress, ...)`.
- `ID_ZC_STOPMOVE = 0x88` (Zeile 24750): `ActorStopPacket` → `this->StopActorMove(packet->aid, packet->x, packet->y, 0)`.
- `Source/Network/Packets/PacketId.h`: `ID_ZC_NOTIFY_PLAYERMOVE = 0x87`, `ID_ZC_STOPMOVE = 0x88`.

### 2.5 Position-Correction / harter Snap

`Source/Contents/Actors/GameObject.cpp`, `AM_MOVE` (Zeile 2116–2118):
```cpp
gameMode->CellCenter(entry->startX, entry->startY, this->render.position.x, this->render.position.z);
this->render.position.x += cellSize * 0.0625f * (startSubX - 8);
...
this->render.position.y = gameMode->scene->terrain->Height(this->render.position.x, this->render.position.z);
```
→ Setzt `render.position` **hart** auf die Server-Zelle (Teleport-Snap).  
Für den PC läuft `ZC_NOTIFY_PLAYERMOVE` über `Source/Contents/Actors/Player.cpp`, `AM_MOVE` (Zeile 3991) → `FindRoute(...)` (kein direkter `render.position`-Snap, aber Pfad-Anfang = Server-Position).

`Source/Contents/Actors/GameActor.cpp`, `CGameActor::ProcessState()`, `case ST_MOVE` (Zeile 187–265): pro-Frame-Positions-Fortschreibung via `this->route.NextPoint(serverTime, ...)` (Zeile 196) mit linearem Lerp `render.position.x = (destX - old.x) * ratio + old.x` (Zeile 211).

---

## 3. Architektur-Entscheidungen (NET-OPT-2)

### 3.1 TCP_NODELAY
`setsockopt(..., IPPROTO_TCP, TCP_NODELAY, 1)` direkt nach erfolgreicher `socket()`-Erstellung in `CConnection::Connect()` (einzige Socket-Erstellungsstelle des Clients). Gilt für Login/Char/Map-Sockets gleichermaßen. Keine Struct-Änderung, kein `static_assert` betroffen.

### 3.2 Timer 1 ms
Bereits in `WinMain` via `timeGetDevCaps` + `timeBeginPeriod(wPeriodMin)` (= 1 ms) und `timeEndPeriod` beim Shutdown vorhanden. Dokumentiert als **bereits erfüllt**, keine Quellcode-Änderung.

### 3.3 Pathfinder-Parität (Client ↔ Server)

| Merkmal | Client (C++, rodecomp) | Server (Rust, rathena-map/pathfinding.rs) | Abgleich |
|---|---|---|---|
| Kardinal-Kosten | 10 | `MOVE_COST = 1000` | Ratio 1:14.14 = gleich |
| Diagonalen-Kosten | 14 | `MOVE_DIAGONAL_COST = 1414` | Ratio 1:14.14 = gleich |
| Heuristik | `10 * (|dx|+|dy|)` Manhattan | `10 * max(|dx|,|dy|)` Chebyshev | **Lücke** → Client auf Chebyshev gestellt |
| Corner-Cutting | beide Seiten-Zellen nicht blockiert/cliff | beide Kardinal-Nachbarn begehbar | **gleich** |
| Nachbar-Reihenfolge | Diagonalen zuerst | Kardinäle dann Diagonalen (heap-sortiert) | äquivalent (Heap-Reihenfolge) |

**Entscheidung:** Client-Heuristik von Manhattan auf Chebyshev (`std::max(|dx|,|dy|)`) umgestellt, sodass Client und Server bei gleichen Hindernissen denselben Pfad wählen → weniger Re-Pathing und weniger Rubber-Banding.

### 3.4 Soft-Reconciliation (Side-Map)
- **Side-Map** in `GameActor.cpp` (anonymer Namespace): `std::unordered_map<const void*, WalkReconcileState>` keyed by `this` (kein Struct-Layout-Change, alle `static_assert` unverändert — Muster wie bestehende CLIENT-1/CLIENT-4b Side-Maps).
- `CGameActor::SeedWalkReconcile(targetX, targetZ)` (deklariert in `GameActor.h`) seedet Start/Ziel + `startTick` + `durationMs = 80`.
- **Seed-Stellen:**
  - `GameObject.cpp::AM_MOVE`: vor `CellCenter`-Snap; bei Abweichung <= 1.5 Zellen wird `SeedWalkReconcile` aufgerufen und der harte Snap übersprungen.
  - `Player.cpp::AM_MOVE` (PC, `ZC_NOTIFY_PLAYERMOVE`): bei Abweichung <= 1.5 Zellen zum Server-Start wird `SeedWalkReconcile` aufgerufen.
- **Anwendung:** `GameActor.cpp::ProcessState()`, `case ST_MOVE`: bei aktivem Reconcile wird `render.position` über ~80 ms linear von Start zu Ziel interpoliert (`moved = 1`); nach Ablauf wird auf Ziel gesnappt und die Map-Einträge entfernt. Große Abweichungen (> 1.5 Zellen) snappen wie bisher.

Schwelle "1.5 Zellen" = `1.5f * terrain->cellSize` (quadratischer Vergleich ohne `sqrt`).

---

## 4. Zu ändernde Dateien (Patch 0009)

| Datei | Änderung |
|---|---|
| `Source/Network/Connection/Connection.cpp` | `setsockopt(TCP_NODELAY)` in `CConnection::Connect()` |
| `Source/Contents/Movement/TerrainPathSearch.cpp` | Heuristik Manhattan → Chebyshev (FindPath + AddNeighbor) |
| `Source/Contents/Actors/GameActor.h` | Deklaration `SeedWalkReconcile(float, float)` |
| `Source/Contents/Actors/GameActor.cpp` | `#include <unordered_map>`, Side-Map-Namespace, `SeedWalkReconcile`, Reconcile-Lerp in `ProcessState()` ST_MOVE |
| `Source/Contents/Actors/GameObject.cpp` | Bedingter Snap in `AM_MOVE` + `SeedWalkReconcile`-Call |
| `Source/Contents/Actors/Player.cpp` | `SeedWalkReconcile`-Seed in `AM_MOVE` (PC, 0x0087) |

Keine `static_assert`-Struktur geändert, keine Header-Layout-Änderung, Side-Map nur in `.cpp`.

---

## 5. Qualitätssicherung

- [ ] `powershell -ExecutionPolicy Bypass -File scripts/build_client.ps1 -Force` → Exit 0, `dist/Yggdrasil/client/Yggdrasil.exe` aktualisiert
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` → **ALL GATES PASSED** (Rust-Workspace, unverändert durch reine Client-Änderung)
- [ ] Conventional Commit: `perf(client): add TCP_NODELAY, 1ms timer and soft walk reconciliation`
- [ ] `docs/ai-roadmap/TRACKER.yaml`: `NET-OPT-2` auf `done` + `commit_sha`
- [ ] `vendor/rodecomp-ref/` bleibt pristine (keine uncommitteten Änderungen dort)
- [ ] `github-clean`-Branch auf neuestem `master` synchronisiert

---

## 6. Hinweise

- `vendor/rodecomp-ref/` muss pristine bleiben; alle Änderungen leben in `patches/rodecomp/0009-client-anti-rubberband.patch` und werden von `build_client.ps1` (Kopie → Side-Maps via `apply_client_side_maps.py` → `patch -p1` → MSBuild) auf `.build-client/` angewendet.
- `timeBeginPeriod(1)` ist bereits in `WinMain` implementiert (via `wPeriodMin`); ADR dokumentiert dies als vorhanden.
- Die Soft-Reconciliation greift nur bei Abweichungen <= 1.5 Zellen; größere Korrekturen (z. B. Warp) snappen unverändert hart.
