# ADR: CLIENT-5 — QoL & Rendering (Client-Paket 5a)

**Projekt:** Yggdrasil (RathenaRust / rodecomp Ragexe Client)  
**PacketVer:** 20260219  
**Status:** Implementiert (CLIENT-5a)  
**Abhängigkeiten:** vendor/rodecomp-ref/ (pristine, unverändert), patches/rodecomp/0007-*, scripts/apply_client_side_maps.py, scripts/build_client.ps1

---

## 1. Ziel

Client-seitige Qualität-of-Life- und Rendering-Verbesserungen für Yggdrasil.exe:

1. `/LARGEADDRESSAWARE` — 4 GB RAM-Adressraum für Yggdrasil.exe
2. 16× Anisotropes Filtering (D3DTEXF_ANISOTROPIC + MAXANISOTROPY=16) für scharfe Boden/3D-Texturen auf 4K
3. Alt-Tab / Win+L-Hardening (TestCooperativeLevel / Reset-sicher)
4. 144Hz Walk- & Kamera-Smoothing via QueryPerformanceCounter (QPC) Delta-Time
5. `/effect_alpha <0..100>` Chat-Command — Fremde Skill-/AoE-Effekte halbtransparent, eigene Effekte & taktische Bodenfelder (Safety Wall, Pneuma, Land Protector) bleiben klar sichtbar

---

## 2. C++-Fundstellen in vendor/rodecomp-ref/Source/

### 2.1 Direct3D9 / D3D9Ex & Linker

| Fundstelle | Datei | Zeile | Bedeutung |
|---|---|---|---|
| `Direct3DCreate9Ex(D3D_SDK_VERSION, ...)` | `Source/Render/DX9/DeviceOwnerDX9.cpp` | 101 | D3D9Ex-Device-Erstellung (bereits aktiv) |
| `Direct3DCreate9Ex(D3D_SDK_VERSION, ...)` | `Source/Render/Device/RenderAdapter.cpp` | 75 | Zweiter D3D9Ex-Aufruf |
| `Direct3DCreate9Ex(D3D_SDK_VERSION, ...)` | `Source/Render/Device/DisplayMode.cpp` | 35 | Display-Modus-Enum via D3D9Ex |
| `D3DPRESENT_PARAMETERS presentation` | `Source/Render/DX9/DeviceOwnerDX9.h` | 60 | Present-Parameter-Struct |
| `SetSamplerState(..., D3DTEXF_LINEAR)` | `Source/Render/DX9/DeviceOwnerDX9.cpp` | 235–240 | Sampler-Filter (MIN/MAG/MIP), Stufe 0 & 1 |
| `/LARGEADDRESSAWARE` | `scripts/exe/build_exe.py` | 690 | Linker-Argument (bereits aktiv) |
| `D3DPOOL_MANAGED` | — | — | **Nicht gefunden** → kein Blackscreen-Risiko bei D3D9Ex |

**Entscheidung:** D3D9Ex ist bereits aktiv und `D3DPOOL_MANAGED` kommt nicht vor → klassisches D3D9-Hardening nicht erforderlich. D3D9Ex bleibt erhalten.

### 2.2 Kamera, Yaw/Pitch, CView, CRenderObject

| Fundstelle | Datei | Zeile | Bedeutung |
|---|---|---|---|
| `class CView` | `Source/Contents/Camera/Camera.h` | 24 | Kamera-Klasse mit `Smooth()`, `Update()`, `Apply()`, `Refresh()` |
| `cameraYaw / cameraPitch` | `Source/Contents/Actors/CharacterRender.cpp` | 52–53 | Init-Werte: pitch=-45°, yaw=0° |
| `g_cameraPitch = -45.0f` | `Source/Client/Mode/GameMode.cpp` | 6118 | Globaler Kamera-Pitch |
| `CView::Smooth()` | `Source/Contents/Camera/CameraSmoothing.cpp` | 31–86 | Yaw/Pitch/Distance/Target-Glättung mit festem `/ 10.0f` Divisor (framerate-abhängig!) |
| `CView::Update()` | `Source/Contents/Camera/CameraFrame.cpp` | 48–54 | Ruft `Smooth()` → `Apply()` → `Refresh()` auf; `desiredTarget = player->render.position` |
| `CGameMode::Update()` | `Source/Client/Mode/GameMode.cpp` | 9433 | Hauptspiel-Schleife; ruft `this->camera->Update()` (Zeile 9532/9536) |
| `CView::Refresh()` | `Source/Contents/Camera/CameraFrame.cpp` | 25–44 | View-Matrix via LookAt, Kamera an Renderer übergeben |

**Problem:** `Smooth()` verwendet einen festen Faktor `/ 10.0f` ohne Delta-Time → bei 144Hz läuft die Kamera schneller als bei 60Hz.  
**Lösung:** QPC-basierte `dt` für frame-rate-unabhängige Interpolation (CLIENT-5a).

### 2.3 Walk/Kamera-Timing

| Fundstelle | Datei | Zeile | Bedeutung |
|---|---|---|---|
| `timeGetTime()` | `Source/Contents/Actors/RenderObject.cpp` | (via Patch 0001) | Animationstakt (24 ms, Side-Map) |
| `timeGetTime()` | `Source/Network/Packets/ClientKeepalive.cpp` | 26 | Keepalive-Takt |
| `timeGetTime()` | `Source/Client/Mode/GameMode.cpp` | 9457, 9466, 9467 | Follow-Update, bewegt sich auf timeGetTime-Basis |
| `QueryPerformanceCounter` | — | — | **Nicht verwendet** — wird neu eingeführt für CLIENT-5a |

### 2.4 Effekte, RagEffect, EffectPrim, Alpha-Blending

| Fundstelle | Datei | Zeile | Bedeutung |
|---|---|---|---|
| `class CRagEffect : CRenderObject` | `Source/Contents/Effects/Core/RagEffect.h` | 17 | Effect-Basisklasse (static_assert 0x11CA8) |
| `class CEffectPrim : CRenderObject` | `Source/Contents/Effects/Primitives/EffectPrim.h` | 13 | Effect-Primitive (static_assert 0xFA18) |
| `CEffectPrim::Render(int argument)` | `Source/Contents/Effects/Primitives/EffectPrimitiveRendering.cpp` | 184 | Haupteintrittspunkt für Effekt-Rendering |
| `CEffectPrim::ProcessAlpha()` | `Source/Contents/Effects/Primitives/EffectPrimitiveColor.cpp` | 7 | Alpha-Zyklus/Fade-Logik |
| `EffectPrimitiveState.master` | `Source/Contents/Effects/Primitives/EffectPrimitiveState.h` | 63 | `CRagEffect* master` (Offset 0x140) — zeigt auf spielenden Effekt |
| `RenderObjectState.accountId` | `Source/Contents/Actors/RenderObjectState.h` | 144 | `std::uint32_t accountId` (Offset 0x110) — Eigentümer-ID |
| `D3DRS_SRCBLEND / D3DRS_DESTBLEND` | `Source/Render/DX9/DeviceOwnerDX9.cpp` | 219–220 | `SRCALPHA / INVSRCALPHA` (bereits aktiv) |
| `D3DRS_ALPHATESTENABLE / ALPHAREF` | `Source/Render/DX9/DeviceOwnerDX9.cpp` | 214–216 | Alpha-Test mit Ref 240 |

### 2.5 Chat-Command `/effect`

| Fundstelle | Datei | Zeile | Bedeutung |
|---|---|---|---|
| `"/effect", 8` | `Source/Client/Session/Session.cpp` | 3731 | Command-ID 8 = `TT_EFFECT_ON_OFF` |
| `TT_EFFECT_ON_OFF = 8` | `Source/UI/GameSettings/TalkType.h` | 13 | Enum-Wert 8 |
| `GetCommandId()` | `Source/Client/Session/Session.cpp` | 1021 | Lookup in `m_commandIds` |
| `switch (talkType)` | `Source/Client/Mode/GameMode.cpp` | 9860 | Command-Dispatch-Schalter |
| `g_serviceOptions.Get(TT_EFFECT_ON_OFF)` | verschiedene | — | Effekt-An/Aus-Umschaltung |

---

## 3. Architektur-Entscheidungen (CLIENT-5a)

### 3.1 Keine Änderungen an static_assert-geprüften Structs

Gemäß Requirement: **KEINE neuen Member** in Structs mit `static_assert` (z. B. `CameraState`, `CRagEffect`, `CEffectPrim`, `EffectPrimitiveState`, `RenderObjectState`). Stattdessen:
- **Side-Maps** in `.cpp`-Dateien (analog zu Patch 0001 in `apply_client_side_maps.py`)
- **Globale Variablen** in `.cpp` + `extern` in Header für Konfiguration

### 3.2 `/effect_alpha` Command

- Neue Command-ID (nicht 8, da `TT_EFFECT_ON_OFF` belegt)
- Global `int g_effectAlpha` (Default 100 = undurchsichtig), Clamp auf 0..100
- Gespeichert persisten (Konfigurations-Datei oder In-Memory mit Command)
- In `CEffectPrim::Render()`: Alpha-Skalierung für fremde Effekte
- **Ausnahme:** Own Effects (`state.master->render.accountId == g_session.m_aid`) bleiben 100%
- **Ausnahme:** Taktische Bodenfelder (Safety Wall, Pneuma, Land Protector) bleiben 100%

### 3.3 QPC-Smoothing

- `QueryPerformanceCounter` / `QueryPerformanceFrequency` für hochauflösendes `dt`
- `CView::Smooth()` verwendet `dt`-basierten Lerp-Faktor statt fixem `/ 10.0f`
- 144Hz-Ziel: konstante Kamera-Geschwindigkeit unabhängig von Refresh-Rate

---

## 4. Implementierte Änderungen (Patch 0007)

| Datei | Änderung |
|---|---|
| `Source/Render/DX9/DeviceOwnerDX9.cpp` | `D3DTEXF_ANISOTROPIC` + `D3DSAMP_MAXANISOTROPY = 16` für Sampler 0 & 1; `TestCooperativeLevel`/`Reset`-Handling in `Present()` |
| `Source/Contents/Camera/CameraFrame.cpp` | `CView::Smooth()` nutzt QPC-`dt` für frame-rate-unabhängige Interpolation |
| `Source/Client/Session/Session.cpp` | `g_effectAlpha` global, `/effect_alpha` Command-Registrierung |
| `Source/Client/Mode/GameMode.cpp` | `case` für `/effect_alpha` im `switch (talkType)` |
| `Source/Contents/Effects/Primitives/EffectPrimitiveRendering.cpp` | Alpha-Modulation in `CEffectPrim::Render()` basierend auf `g_effectAlpha` |

---

## 5. Qualitätssicherung

- [ ] `cargo fmt --all -- --check` (Rust Workspace, getrennt)
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings` (Rust)
- [ ] `cargo test --workspace --all-features` (Rust)
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/build_client.ps1 -Force` → Exit 0, Yggdrasil.exe gebaut
- [ ] `dumpbin /headers dist/Yggdrasil/client/Yggdrasil.exe` → `LARGEADDRESSAWARE` bestätigt
- [ ] C++ Logik-Test: QPC-Delta-Smoothing & `/effect_alpha`-Clamp (0..100)
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` → ALL GATES PASSED

---

## 6. Hinweise

- `vendor/rodecomp-ref/` bleibt **pristine** — alle Änderungen leben nur im Patch und werden via `apply_client_side_maps.py` + `patch` auf `.build-client/` angewendet.
- `/LARGEADDRESSAWARE` ist bereits in `scripts/exe/build_exe.py:690` enthalten — keine Änderung an der Build-Pipeline erforderlich.
- Keine `unsafe`, `unwrap()`, `expect()`, `panic!` (Rust-Rule, irrelevant für C++-Client).
- Alle `static_asserts` in Headern bleiben zu 100 % unverändert.