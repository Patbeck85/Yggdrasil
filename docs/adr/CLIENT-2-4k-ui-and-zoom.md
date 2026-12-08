# ADR CLIENT-2: 4K/WQHD UI-Scaling, scharfe Schriften und erweitertes Zoom-Limit (view_area_size = 18)

## Status
Proposed

## Kontext
Der Open-C++-Client (Yggdrasil.exe, gebaut aus `vendor/rodecomp-ref/Source/`, Matching-Decompilation von Ragexe 2026-02-19, PACKETVER 20260219) ist auf 1024x768 (@1.0x) ausgelegt. Auf modernen 4K/WQHD-Monitoren sind die UI-Elemente winzig, Schriften sind unscharf (NONANTIALIASED_QUALITY), und das Zoom-Limit ist auf `g_cameraBaseDistance = 300.0f` festgenagelt. Beim Herauszoomen werden entfernte Boden-Tiles abgeschnitten, weil die Far-Clip/Fog-Ebene bei 1500.0f endet.

`vendor/` ist in `.gitignore` und bleibt sauber. Alle C++-Änderungen leben als Patch unter `patches/rodecomp/` und werden durch `scripts/build_client.ps1` auf eine temporäre Build-Kopie (`.build-client/`) angewendet.

## Root Cause (wortwörtlich analysiert in `vendor/rodecomp-ref/Source/`)

### Kamera & Zoom

**Datei:** `Source/Client/Mode/GameMode.cpp`
- **Zeile 6112:** `float g_cameraMinDistance = 230.0f;`
- **Zeile 6115:** `float g_cameraBaseDistance = 300.0f;` (harter Zoom-Obergrenzwert)
- Es existiert **kein** `g_cameraMaxDistance`.

**Zeile 6167 (`InitializeCamera`):** `float maxDistance = g_cameraBaseDistance;` — initiale Kamera-Distanz limitiert auf 300.

**Zeilen 8247-8266 (Maus-Drag-Zoom mit STRG):** `float maxDistance = g_cameraBaseDistance;` (oder `g_serviceOptionJitterScale` bei `canRotateView`).

**Zeilen 8375-8416 (`ProcessMouseWheel`):**
- Zeile 8375: `const float step = g_mouse.wheel > 0 ? -24.3f : 24.3f;` — harte Sprünge, keine Interpolation.
- Zeile 8377: `float maxDistance = this->canRotateView ? g_serviceOptionJitterScale : g_cameraBaseDistance;` — Zoom-Limit 300 (oder Jitter-Scale).
- Zeile 8401: `if (g_cameraDistance > maxDistance * 3.0f)` — nur für Star-Jobs extendedZoom, sonst hard-capped.

**Datei:** `Source/Contents/Camera/Camera.h`
- Zeilen 13-15: `extern` Deklarationen für `g_cameraDistance`, `g_cameraMinDistance`, `g_cameraBaseDistance` — fehlt `g_cameraMaxDistance`.

### Fog / Far-Clip

**Datei:** `Source/Render/DX7/RendererFogDX7.cpp`
- Zeile 104: `PerspectiveMatrixDX7(projection, 0.26179934f, this->viewport.aspect, 10.0f, 1500.0f);` — FarPlane fest bei 1500.0f.
- Zeilen 96-97: Fog-Start/End berechnet aus `g_depthStart * 1490.0f + 10.0f` / `g_depthEnd * 1490.0f + 10.0f`.

**Datei:** `Source/Render/DX9/RendererFogDX9.cpp`
- Zeile 41: `D3DXMatrixPerspectiveFovLH(&projection, 0.2617994f, inverseAspect, 10.0f, 1500.0f);` — FarPlane fest bei 1500.0f.

**Datei:** `Source/Client/Mode/GameMode.cpp`
- Zeilen 8520-8531: Fog-Parameter werden aus RSW geladen (`g_depthStart`, `g_depthEnd`, `g_fogDensity`, `g_worldOverlayColor`), `g_renderer->SetFog(1)`.

### UI-Scaling & Schriften

**Datei:** `Source/Client/Application/ApplicationWindow.cpp`
- Es gibt **keinen** Aufruf von `SetProcessDPIAware` oder `SetProcessDpiAwarenessContext` — Windows skaliert den Client nicht DPI-aware, UI wird bei 4K klein und unscharf dargestellt.

**Datei:** `Source/UI/Window/UIWindowMgr.h`
- Offset 0x47C: `int screenWidth;` / 0x480: `int screenHeight;` — vorhanden, aber kein DPI-abhängiger Skalierungsfaktor.
- `static int ScaleToViewportWidth(int value)`, `CenterOnViewportX`, `CenterOnViewportY` — existieren, nutzen aber keinen DPI-Faktor.

**Datei:** `Source/Render/Projection/RendererViewport.h`
- `scaleX`, `scaleY`, `uiScaleX`, `uiScaleY`, `width`, `height` — vorhanden, aber nicht DPI-steuerbar.

**Datei:** `Source/Render/Text/FontCache.cpp`
- Zeile 111: `CreateSystemFont()` nutzt `NONANTIALIASED_QUALITY` → Schriften sind unscharf/blockig.
- Zeile 122: `CreateEmbeddedFont()` nutzt `PROOF_QUALITY`.
- Zeilen 210, 218, 226, 234, 242, 250, 258, 266, 274, 282: Verschiedene `CreateFontIndirectA`-Aufrufe nutzen `PROOF_QUALITY`.
- Font-Höhen sind hard-coded (z. B. `MulDiv(13, 72, 72)` = 13px), keine Skalierung nach Auflösung.

**Datei:** `Source/Contents/Configuration/ServiceOptions.cpp`
- Zeile 1368: `int g_viewportWidth = 1024;`
- Zeile 1371: `int g_viewportHeight = 768;`
- Zeilen 1468-1469: Wird auf konfigurierte Bildschirmauflösung gesetzt.

## Fix

### 1. Erweitertes Zoom-Limit (view_area_size = 18)

**`Source/Contents/Camera/Camera.h`**
- `extern float g_cameraMaxDistance;` hinzufügen (nach `g_cameraBaseDistance`).

**`Source/Client/Mode/GameMode.cpp`**
- Nach `g_cameraBaseDistance = 300.0f`: `float g_cameraMaxDistance = 1800.0f;` (entspricht ca. 6x Base, passend zu view_area_size = 18).
- Zeile 6167: `float maxDistance = g_cameraMaxDistance;` (statt `g_cameraBaseDistance`).
- Zeile 8248: `float maxDistance = g_cameraMaxDistance;` (statt `g_cameraBaseDistance`).
- Zeile 8377: `float maxDistance = this->canRotateView ? g_serviceOptionJitterScale : g_cameraMaxDistance;` (statt `g_cameraBaseDistance`).
- Mausrad-Zoom: Sanfte Interpolation — statt direktem `desiredDistance = g_cameraDistance` wird ein Zielwert (`m_zoomTargetDistance`) akkumuliert und pro Frame annähernd angesteuert (keine harten Sprünge mehr).
- `InitializeCamera`: initiale Distanz darf bis `g_cameraMaxDistance` reichen.

### 2. Far-Clip / Fog-Erweiterung

**`Source/Render/DX7/RendererFogDX7.cpp`**
- Zeile 104: FarPlane von `1500.0f` auf `1800.0f` (entspricht `g_cameraMaxDistance`) angehoben, damit entfernte Boden-Tiles beim Herauszoomen nicht abgeschnitten werden.

**`Source/Render/DX9/RendererFogDX9.cpp`**
- Zeile 41: FarPlane von `1500.0f` auf `1800.0f` angehoben.

**`Source/Client/Mode/GameMode.cpp`**
- Fog-End-Distanz (`g_depthEnd * 1490.0f + 10.0f`) wird ggf. an die erweiterte Kameradistanz angepasst, damit Fog und Far-Clip konsistent bleiben.

### 3. 4K/WQHD UI & DPI-Awareness

**`Source/Client/Application/ApplicationWindow.cpp`**
- Aufruf von `SetProcessDPIAware()` (oder `SetProcessDpiAwarenessContext` mit `PROCESS_PER_MONITOR_DPI_AWARE`) bei Applikationsstart, vor Fenster-Erstellung, damit Windows das UI nicht systemweit skaliert und der Client native Auflösung nutzt.

**`Source/UI/Window/UIWindowMgr.h` / `.cpp`**
- `float g_dpiScaleFactor` eingeführt, berechnet aus `screenWidth/screenHeight`:
  - ≤ 1920x1080 → 1.0x
  - ≤ 2560x1440 → 1.25x–1.5x
  - ≥ 3840x2160 → 1.75x–2.0x
- `SetScreenSize` setzt `g_dpiScaleFactor` basierend auf ermittelter Auflösung.
- `ScaleToViewportWidth`, `CenterOnViewportX/Y` nutzen den DPI-Faktor.

**`Source/Render/Text/FontCache.cpp`**
- Zeile 111: `NONANTIALIASED_QUALITY` → `CLEARTYPE_QUALITY` (scharfe Kantenglättung).
- Zeile 122 und alle `CreateFontIndirectA`-Aufrufe: `PROOF_QUALITY` → `CLEARTYPE_QUALITY`.
- Font-Höhe (`this->height`) wird mit `g_dpiScaleFactor` multipliziert (scharfe, auflösungsadaptive Schriften).

### 4. Build-Fix (`scripts/build_client.ps1`)

- td-Junction-basierte Toolchain-Entfernung.
- `vswhere` zur Visual-Studio-Erkennung, `vcvarsall.bat x86` (oder `vcvars32.bat`) für direkte MSVC-Umgebung.
- `python3 scripts/exe/build_exe.py` mit echten MSVC-14.29 + SDK-10.0.19041.0 + ATL-14.52 Pfaden (ohne Junctions).
- Ausgabe: `dist/Yggdrasil/client/Yggdrasil.exe` (Release, Exit 0).

## Prüfung
- `scripts/build_client.ps1` baut `dist/Yggdrasil/client/Yggdrasil.exe` (Release, Exit 0).
- Zoom kann sanft bis `g_cameraMaxDistance = 1800.0f` herausgefahren werden, ohne Tiles-Abschnitt (FarClip/Fog = 1800.0f).
- UI-Elemente und Schriften skalieren DPI-aware (1.0x @1080p, 1.25–1.5x @1440p, 1.75–2.0x @4K).
- Schriften nutzen `CLEARTYPE_QUALITY` (scharfe Kanten).
- `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` -> ALL GATES PASSED.

## Commit
`feat(client): add 4K/WQHD DPI-aware UI scaling, sharp fonts and extended zoom`