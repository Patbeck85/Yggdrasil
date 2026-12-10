# ADR CLIENT-3: Komfort & Alltag für Yggdrasil.exe (Start, Borderless, Audio-Hotplug, UTF-8, Kamera/Shake)

## Status
Proposed

## Kontext
Der Open-C++-Client (Yggdrasil.exe, gebaut aus `vendor/rodecomp-ref/Source/`, Matching-Decompilation von Ragexe 2026-02-19, PACKETVER 20260219) startet nur mit Instanz-Mutex (kein bequemer Doppelklick / kein Multiclient), hat keinen Borderless-Windowed-Modus, stürzt bei fehlendem oder gewechseltem Audiogerät ab, nutzt den Fenstertitel "Ragnarok" statt "Yggdrasil", lädt nur `data.grf` (nicht `yggdrasil.grf`), verwendet system-abhängige ANSI-Codepages statt durchgängigem UTF-8 (inkompatibel zum Rust-Server), und hat eine starre Kamera-Pitch-Begrenzung sowie erzwungenes Screen-Shake.

`vendor/` ist in `.gitignore` und bleibt sauber. Alle C++-Änderungen leben als Patch unter `patches/rodecomp/` und werden durch `scripts/build_client.ps1` auf eine temporäre Build-Kopie (`.build-client/`) angewendet.

## Root Cause (wortwörtlich analysiert in `vendor/rodecomp-ref/Source/`)

### 1. Start, Fenster & Multiclient

**Datei:** `Source/Client/Application/Launcher.cpp`
- **Zeile 719-722 (`AcquireInstanceMutex`):** `*mutex = CreateMutexA(nullptr, TRUE, "MutexInit");` — Mutex ist immer aktiv; bei `ERROR_ALREADY_EXISTS` bricht WinMain ab (kein Multiclient).
- **Zeile 1234 (`WinMain`):** `int WINAPI WinMain(HINSTANCE instance, HINSTANCE previous, LPSTR commandLine, int showCommand)` — Einstiegspunkt.
- **Zeile 1237-1240:** Mutex wird unbeding acquired; bei Fehlschlag `return 0` (Client startet nicht).
- **Zeile 834:** `DWORD style = g_configuredFullscreen ? WS_POPUP : WS_CLIPCHILDREN | WS_CAPTION | WS_MINIMIZEBOX;` — kein Borderless-Windowed (keine Rahmenlose Fenstered-Option).
- **Zeile 896:** `CreateWindowExA(0, windowClass.lpszClassName, g_windowName, style, ...)` — Fenstertitel und Stil werden hier festgelegt.
- **Zeile 1581-1582:** `ReleaseMutex(mutex); CloseHandle(mutex);` — wird unbeding aufgerufen (Null-Pointer-Risiko wenn Mutex nie acquired wurde).

**Datei:** `Source/Render/DX9/DeviceOwnerDX9.cpp`
- **Zeile 127:** `this->presentation.Windowed = g_configuredFullscreen == 0;` — Windowed-Modus hängt nur von Fullscreen-Flag ab, kein Borderless.

**Datei:** `Source/Render/DX9/DeviceRecoveryDX9.cpp`
- **Zeile 30-37:** `CheckState()` behandelt `S_PRESENT_MODE_CHANGED` mit `ResetEx`, aber `WM_SIZE` / `WM_ACTIVATE` in `WindowProc` (ApplicationWindow.cpp) triggert keinen Device-Reset → Alt-Tab/Resize kann zu D3D-Device-Crash führen.

**Datei:** `Source/Client/Application/ApplicationWindow.cpp`
- **Zeile 52-283 (`WindowProc`):** Kein `WM_SIZE`-Handler für D3D-Device-Reset bei Fenster-Größtenänderung.

### 2. Audio

**Datei:** `Source/Resource/Audio/MilesRuntime.h`
- **Zeile 93-96:** `MilesRuntime() : m_module(LoadLibraryA("Mss32.dll")) { if (!this->m_module) { throw std::system_error(...); } }` — bei fehlendem Mss32.dll wird eine Ausnahme geworfen (Crash, kein graceful Degrading).
- **Zeile 164-166:** Destruktor ruft `FreeLibrary` auf — sicher, aber nur wenn Konstruktor durchgelaufen ist.

**Datei:** `Source/Client/Application/Launcher.cpp`
- **Zeile 1484-1489:** `if (!CSoundMgr::Create()) { ShowErrorDialog("Audio System Init Failed"); return 0; }` — Client startet gar nicht ohne Audio.

### 3. Encoding & GRF

**Datei:** `Source/Contents/Configuration/ServiceConfiguration.cpp`
- **Zeile 68:** `const char* g_windowName = "";` — globale Variable für Fenstertitel.
- **Zeile 205:** `g_windowName = OBFUSCATE_BYTES_TEXT("Ragnarok", 0xE50B2935073DD3E9ULL);` — Fenstertitel ist "Ragnarok", nicht "Yggdrasil".
- **Zeile 331-406 (`InitializeLanguage`):** `g_textCodePage` wird pro Service-Typ gesetzt (Korea=949, Japan=932, China=936, Taiwan=950, Thai=874, Germany/India=0, Brazil/France=1252, Russland=1251, Vietnam=1258, Chile=1145, UAE=1256, Default=0). `0` bedeutet `CP_ACP` (system-abhängige ANSI), nicht UTF-8.

**Datei:** `Source/Network/TextEncoding.cpp`
- **Zeile 17:** `UINT g_textCodePage;` — globale Codepage, genutzt von `MultiByteToWideChar`/`WideCharToMultiByte` in `DecodeText`/`EncodeText`/`ToUtf8`/`FromUtf8`.
- **Zeile 23, 27, 28, 32:** `CCURLMgr::ToUtf8` wandelt `g_textCodePage` → `CP_UTF8` (nur für URL-Mgr).
- **Zeile 48, 51:** `CCURLMgr::FromUtf8` wandelt `CP_UTF8` → `g_textCodePage`.

**Datei:** `Source/Client/Application/Launcher.cpp`
- **Zeile 1248-1251:** `update.Open("data.grf ")` — nur `data.grf` wird geprüft/geupdated.
- **Zeile 1430-1432:** `g_pakRegistry.Add(dataGrf.Text())` — nur `data.grf` wird zur Paket-Registry hinzugefügt. `yggdrasil.grf` wird **nicht** geladen.

**Datei:** `Source/Contents/Configuration/ServiceConfiguration.cpp`
- **Zeile 298:** `g_pakRegistry.Add("event.grf");` — `event.grf` wird bedingt geladen, aber nie `yggdrasil.grf`.

### 4. Kamera & Shake

**Datei:** `Source/Contents/Camera/CameraState.h`
- **Zeile 9:** `/* 002C */ float pitch;` — Kamera-Pitch.
- **Zeile 21:** `this->desiredPitch = this->pitch = -45;` — harter Default-Wert -45°.

**Datei:** `Source/Contents/Camera/Camera.h`
- **Zeile 18-21:** `extern float g_indoorCameraPitch;`, `g_outdoorCameraPitch;` — globale Pitch-Variablen.

**Datei:** `Source/Contents/Camera/CameraSmoothing.cpp`
- **Zeile 60:** `this->camera.pitch = (this->camera.desiredPitch - this->camera.pitch) / 10.0f + this->camera.pitch;` — Pitch-Glättung.

**Datei:** `Source/Contents/Camera/CameraShake.cpp`
- **Zeile 22-40 (`CView::Start`):** Shake wird unbeding aktiviert (`this->shake.enabled = enabled`).
- **Zeile 52-87 (`CView::Apply`):** Shake wird auf `camera.pitch`/`camera.target`/`camera.distance` angewendet, wenn `shake.enabled != 0`. Es gibt **keine** Möglichkeit, Shake zu deaktivieren.

**Datei:** `Source/Contents/Configuration/ServiceOptions.cpp`
- **Zeile 1400-1402:** `g_outdoorCameraPitch = GetOptionFloat("Outdoor_ViewLatitude", -45.0f);`, `g_indoorCameraPitch = ...` — Default -45°.
- **Zeile 1406-1410:** Indoor-Pitch auf -55 … -35 begrenzt.
- **Zeile 1424-1428:** Outdoor-Pitch auf -65 … -25 begrenzt.
- **Zeile 1566-1569:** Pitch-Optionen werden gespeichert.

**Datei:** `Source/Client/Session/Session.cpp`
- **Zeile 1346-1348:** `/quake` Befehl existiert (`TT_QUAKE_ON_OFF`), aber kein `/shake` für generisches Screen-Shake.

**Datei:** `Source/Client/Session/Session.h`
- **Zeile 807:** `bool IsScreenShakeActive();` — Deklaration vorhanden.

**Datei:** `Source/Contents/Jobs/JobInheritance.cpp`
- **Zeile 1633:** `bool CSession::IsScreenShakeActive()` — Implementierung.

## Fix

### Patch 0003a — Start, Borderless, Audio-Hotplug, Branding, UTF-8-Codepage

#### 1.1 Direktstart ohne Mutex-Zwang + konfigurierbarer Multiclient (`Launcher.cpp`)
- WinMain prüft Commandline auf `-multiclient`. Wenn gesetzt: Mutex wird **nicht** acquired → Multiclient erlaubt. Wenn nicht gesetzt: gewohntes Einzeln-Instanz-Verhalten.
- `ReleaseMutex`/`CloseHandle` werden nur aufgerufen, wenn `mutex != nullptr`.

#### 1.2 Echtes Borderless Windowed + stabiles Alt-Tab/Resize (`Launcher.cpp`, `ApplicationWindow.cpp`, `DeviceRecoveryDX9.cpp`)
- Neuer Commandline-Flag `-borderless`: Fensterstil `WS_POPUP | WS_CLIPCHILDREN` (kein Titelbild, kein Rahmen), `g_configuredFullscreen` bleibt 0 (D3D `presentation.Windowed = 1`).
- `WindowProc` bekommt einen `WM_SIZE`-Handler, der den D3D-Device via `ResetEx` zurücksetzt (verhindert Device-Crash bei Fenster-Größtenänderung / Alt-Tab).
- `CheckState` in `DeviceRecoveryDX9.cpp` behandelt `S_PRESENT_MODE_CHANGED` und `D3DERR_DEVICELOST` robuster (kein Error-Dialog bei temporärem Device-Verlust).

#### 1.3 Audio-Hotplug-Safe (`MilesRuntime.h`, `Launcher.cpp`)
- `MilesRuntime`-Konstruktor wirft **keine** Ausnahme mehr bei fehlendem `Mss32.dll`; das Modul bleibt `nullptr`, alle Funktionszeiger werden als `nullptr` initialisiert. Aufrufe prüfen auf `nullptr` (No-Op wenn kein Audiogerät).
- `CSoundMgr::Create()`-Fehler zeigt keinen Dialog mehr und bricht den Start nicht ab; der Client läuft ohne Audio weiter.

#### 1.4 Branding & GRF (`ServiceConfiguration.cpp`, `Launcher.cpp`)
- `g_windowName = "Yggdrasil"` (statt "Ragnarok").
- `g_pakRegistry.Add("yggdrasil.grf")` wird **vor** `data.grf` hinzugefügt (falls `yggdrasil.grf` existiert, wird es vorrangig geladen).

#### 1.5 Durchgängiges UTF-8 (`ServiceConfiguration.cpp`, `TextEncoding.cpp`)
- `g_textCodePage` wird in `InitializeLanguage` für **alle** Service-Typen auf `CP_UTF8` (65001) gesetzt (statt 0/`CP_ACP` oder legacy Codepages).
- `TextEncoding.cpp` nutzt durchgängig `CP_UTF8` für `MultiByteToWideChar`/`WideCharToMultiByte` (Chat, Input, Text-Rendering).

### Patch 0003b — UTF-8 Chat/Input + Kamera-Pitch/No-Shake

#### 2.1 UTF-8 Chat & Input (`TextEncoding.cpp`, `Language.cpp`, `ImeInput.cpp`)
- `TextEncoding.cpp`: `DecodeText`/`EncodeText` verwenden `CP_UTF8` als Standard-Codepage (fallback auf `g_textCodePage` nur wenn explizit konfiguriert).
- `Language.cpp` / `ImeInput.cpp`: `this->codePage` wird auf `CP_UTF8` initialisiert, damit Chat- und IME-Eingabe UTF-8-clean ist (äöüß korrekt).

#### 2.2 Kamera-Pitch (`CameraState.h`, `Camera.h`, `ServiceOptions.cpp`, `CameraSmoothing.cpp`)
- `CameraState.h`: Default-Pitch bleibt -45°, aber der zulässige Bereich wird erweitert.
- `ServiceOptions.cpp`: Indoor-Pitch-Bereich auf -85 … -5, Outdoor-Pitch-Bereich auf -85 … -5 erweitert (statt -55…-35 / -65…-25).
- `CameraSmoothing.cpp`: Keine Änderung nötig (Glättung funktioniert mit erweitertem Bereich).

#### 2.3 Konfigurierbares Screen-Shake (`CameraShake.cpp`, `Session.cpp`, `Session.h`, `ServiceOptions.cpp`)
- `CameraShake.cpp::Apply()`: Prüft neues `g_screenShakeEnabled`-Flag; wenn 0, wird kein Shake angewendet (kein Crash, keine Seiteneffekte).
- `ServiceOptions.cpp`: Neue Option `ScreenShake_On_Off` (Default 1 = an), wird geladen und gespeichert.
- `Session.cpp`: Neuer Befehl `/shake` toggelt `g_screenShakeEnabled` (Chat-Nachricht als Feedback).
- `Session.h`: Keine Änderung nötig (`IsScreenShakeActive` existiert bereits).

## Prüfung
- `scripts/build_client.ps1` baut `dist/Yggdrasil/client/Yggdrasil.exe` (Release, Exit 0).
- Doppelklick auf `Yggdrasil.exe` startet direkt (kein `-1rag1` nötig); `-multiclient` erlaubt mehrere Instanzen.
- `-borderless` liefert rahmenloses Fenster; Alt-Tab und Fenster-Resize lösen keinen D3D-Device-Crash aus.
- Start ohne `Mss32.dll` / ohne Audiogerät: kein Crash, Client läuft ohne Audio weiter.
- Fenstertitel ist "Yggdrasil"; `yggdrasil.grf` wird (falls vorhanden) vor `data.grf` geladen.
- Text/Chat/Input nutzt durchgängig UTF-8 (äöüß korrekt dargestellt, kompatibel zum Rust-Server).
- Kamera-Pitch-Bereich erweitert (-85 … -5); `/shake` schaltet Screen-Shake ein/aus.
- `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` -> ALL GATES PASSED.

## Commit
`feat(client): add CLIENT-3 borderless, direct start, audio-hotplug, UTF-8 and camera QoL`
