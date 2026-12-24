# ADR CLIENT-1: 120 Hz / 144 Hz / 240 Hz+ Attack-Sprite-Glitch beheben

## Status
Accepted

## Kontext
Der Open-C++-Client (Yggdrasil.exe, gebaut aus `vendor/rodecomp-ref/Source/`, Matching-Decompilation von Ragexe 2026-02-19) zeigt bei Bildwiederholraten über 60 Hz (120 Hz, 144 Hz, 240 Hz+) Defekte an der Angriffs-Animation:
- Angriffs-Animationen wirken "vergrößert" / ruckeln.
- Einzelne Frames "verspringen" (Extra-Frames).

`vendor/` ist in `.gitignore` und bleibt sauber. Alle C++-Änderungen leben als Patch unter `patches/rodecomp/` und werden durch `scripts/build_client.ps1` auf eine temporäre Build-Kopie (`.build-client/`) angewendet.

## Root Cause (wortwörtlich analysiert in vendor/rodecomp-ref/Source/)

Die Animations-Fortschreitung sitzt in `CRenderObject::ProcessMotion()`:

**Datei:** `Source/Contents/Actors/RenderObject.cpp`
**Zeile (ursprünglich):** 187
**Code (ursprünglich):**
```cpp
const float frame = static_cast<float>(static_cast<double>(timeGetTime() - this->render.motionStartTime) / 24.0);
```

**Mathematische Ursache:**
1. `ProcessMotion()` wird einmal pro `CGameMode::Update()` aufgerufen (`Source/Client/Mode/GameMode.cpp:9535`), also exakt mit der **Monitor-Refresh-Rate** (60/120/144/240 Hz).
2. `frame` wird bei jedem Aufruf neu aus der absoluten Wanduhrzeit berechnet und danach mit `static_cast<int>(frame / this->render.speed)` (Zeile 352 / 360) auf einen ganzzahligen Frame verworfen. Der Sub-Frame-Rest geht bei **jedem** Aufruf verloren.
3. Bei 120 Hz+ liegen die Render-Frames unter 16 ms auseinander. Die Kombination aus render-getaktetem Aufruf, `timeGetTime()`-Quantisierung und ganzzahligem `frame / speed` führt zu unregelmäßigem Frame-Voranschreiten: einzelne Frames werden über mehrere Render-Frames gehalten, dann springt die Animation um mehrere Frames ("Extra-Frames verspringen"). Die Attack-Sprites wirken dadurch "vergrößert" / ungleichmäßig.

Da `vendor/rodecomp-ref/` ein Matching-Decompilation-Referenzbaum ist, wird er nicht verändert. Die Korrektur erfolgt isoliert als anwendbarer Patch.

## Fix

**Datei:** `Source/Contents/Actors/RenderObjectState.h`
- Drei neue Member zum `RenderObjectState`-Struct hinzugefügt (monotoner Akkumulator):
  - `std::uint32_t m_animLastTick = 0;` — letzter `ProcessMotion()`-Zeitstempel (`timeGetTime()`).
  - `float m_animRemainderMs = 0.0f;` — Sub-Tick-Restzeit in ms (wird getragen, nie verworfen).
  - `int m_animWholeFrame = 0;` — ganze Animations-Ticks seit Action-Start.
- `static_assert(sizeof(RenderObjectState) == 308);` (vorher 296).

**Datei:** `Source/Contents/Actors/RenderObject.h`
- Deklaration `float ComputeAnimationFrame();` an `CRenderObject` angefügt (Methode, ändert Struct-Größe nicht).

**Datei:** `Source/Contents/Actors/RenderObject.cpp**
- `ProcessMotion()` nutzt nun `this->ComputeAnimationFrame()` statt der direkten `timeGetTime()/24.0`-Berechnung (ursprüngliche Zeile 187).
- `ComputeAnimationFrame()` akkumuliert `dt` seit dem letzten Aufruf, gibt ganze 24-ms-Ticks aus und trägt den Rest (`m_animRemainderMs`) weiter. Maximal 100 ms pro Aufruf werden angerechnet (keine Spiral-of-Death bei Lag/Pause).
- `SetAction()` setzt den Akkumulator zurück (`m_animWholeFrame = 0`, `m_animRemainderMs = 0.0f`, `m_animLastTick = timeGetTime()`), sodass jede neue Action (inkl. Attack) bei Frame 0 startet.

**Wirkung:** Die Animation schreitet in festen 24-ms-Ticks (~41,67 Hz) anhand real vergangener Zeit fort, komplett entkoppelt von der Monitor-Refresh-Rate. Bei 60/120/144/240 Hz ergeben sich über denselben Zeitraum exakt dieselben Attack-Frames und Skalierungen ohne Ausreißer.

## Prüfung
- `scripts/build_client.ps1` baut `dist/Yggdrasil/client/Yggdrasil.exe` (Release, Exit 0).
- Ein C++-Logik-Test simuliert `dt` für 60/120/144/240 Hz über 1 Sekunde und belegt identische Attack-Frame-Folgen.
- `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` -> ALL GATES PASSED.

## Commit
`feat(client): fix 120Hz+ attack sprite glitch via decoupled animation timing`
