# RODecomp Build-Anleitung (Yggdrasil Release)

Dieses Dokument beschreibt den exakten Build-Weg für RODecomp (`vendor/rodecomp-ref/`), damit das nächste Mal direkt gebaut werden kann.

---

## 1. Voraussetzungen (auf dem Build-Host)

| Komponente | Version | Pfad |
|------------|---------|------|
| Visual Studio | 2022 v18 Community | `C:/Program Files/Microsoft Visual Studio/18/Community/` |
| MSVC Toolset | 14.29.30133 (v142) | `VC/Tools/MSVC/14.29.30133/` |
| Windows SDK | 10.0.19041.0 | `C:/Program Files (x86)/Windows Kits/10/` |
| Python | 3.11+ | im PATH (`python` oder `python3`) |

> **Wichtig:** Das Build-Skript `build_exe.py` ist hardcodiert auf **MSVC v142 14.29.30133**. MSVC 14.52 ist zwar installiert, wird aber nicht verwendet.

---

## 2. Bekannte Probleme & Workarounds

### Problem A: ATL-Header fehlen (`atlconv.h`, `atlbase.h`)
MSVC 14.29.30133 liefert **keine** ATL-Header. Sie sind nur in MSVC 14.52.37025 vorhanden.

**Workaround:** Den `atlmfc`-Ordner von MSVC 14.52 in das Custom-Toolchain-Verzeichnis kopieren (siehe Schritt 3).

### Problem B: `clui.dll` fehlt
`cl.exe` sucht seine Satellite-DLL `clui.dll` im `1031/` (German) Unterverzeichnis. Ohne sie schlägt jede Kompilierung mit `C1510: Cannot load language resource clui.dll` fehl.

**Workaround:** `clui.dll` aus dem Original-VS-Pfad in das Custom-Toolchain-Verzeichnis kopieren (siehe Schritt 3).

### Problem C: Toolchain-Pfad muss absolut sein
MSYS-Pfade wie `/tmp/...` werden von `cl.exe` nicht als Windows-Pfade erkannt.

**Workaround:** Immer den **Windows-absoluten** Pfad verwenden:
```
C:/Users/patbe/AppData/Local/Temp/rodecomp-tc2/
```

### Problem D: Linker-Fehler `lcCSAuthToken` Destruktor
Die Prelude-Header erklären `extern template std::vector<...>::~vector();`, aber es gibt keine Instanziierung. Das führt zu LNK2019.

**Fix:** Einzeilige Ergänzung in `Source/Security/NProtectGameGuardMgr.cpp`:
```cpp
template std::vector<CNProtectGameGuardMgr::lcCSAuthToken>::~vector();
```

---

## 3. Custom-Toolchain erstellen (einmalig)

Das Toolchain-Verzeichnis liegt außerhalb von `Program Files` (Schreibrechte) und wird mit `--toolchain` übergeben:

```bash
# Verzeichnis anlegen
mkdir -p "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133"
mkdir -p "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10"

# MSVC 14.29 Binaries (inkl. Hostx64/x86 Struktur)
cp -r "/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.29.30133/bin/Hostx64/x86" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/bin"

# MSVC 14.29 Include
cp -r "/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.29.30133/include" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/include"

# MSVC 14.29 Lib (nur x86)
cp -r "/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.29.30133/lib/x86" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/lib"

# ATL-Header von MSVC 14.52 (Problem A)
cp -r "/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.52.37025/atlmfc" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/atlmfc"

# clui.dll Satellite (Problem B)
mkdir -p "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/bin/Hostx64/x86/1031"
cp "/c/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.29.30133/bin/Hostx64/x86/1031/clui.dll" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/VC/Tools/MSVC/14.29.30133/bin/Hostx64/x86/1031/clui.dll"

# Windows SDK 10.0.19041.0 Include + Lib
cp -r "/c/Program Files (x86)/Windows Kits/10/Include/10.0.19041.0" \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10/Include"
mkdir -p "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10/Lib/10.0.19041.0/um/x86"
mkdir -p "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10/Lib/10.0.19041.0/ucrt/x86"
cp -r "/c/Program Files (x86)/Windows Kits/10/Lib/10.0.19041.0/um/x86/"* \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10/Lib/10.0.19041.0/um/x86/"
cp -r "/c/Program Files (x86)/Windows Kits/10/Lib/10.0.19041.0/ucrt/x86/"* \
  "/c/Users/patbe/AppData/Local/Temp/rodecomp-tc2/Program Files/Windows Kits/10/Lib/10.0.19041.0/ucrt/x86/"
```

---

## 4. Quellcode-Fix anwenden (einmalig)

In `vendor/rodecomp-ref/Source/Security/NProtectGameGuardMgr.cpp` nach `#include <string>` einfügen:

```cpp
// Explicit template instantiation for extern template declared in the prelude header
template std::vector<CNProtectGameGuardMgr::lcCSAuthToken>::~vector();
```

Dies löst den Linker-Fehler `LNK2019: unresolved external symbol ...::~vector()`.

---

## 5. Build ausführen

Im Ordner `vendor/rodecomp-ref/`:

```bash
python scripts/exe/build_exe.py --out build/exe --toolchain "C:/Users/patbe/AppData/Local/Temp/rodecomp-tc2"
```

**Erwartetes Ergebnis:**
```
compiled 975/975 units
linking 975 objects...
unresolved symbols: 0
built build\exe\Ragexe.exe
```

Die EXE liegt dann unter:
```
vendor/rodecomp-ref/build/exe/Ragexe.exe
```

---

## 6. Benötigte DLLs neben der EXE

Die `dumpbin`-Analyse von `Ragexe.exe` zeigt folgende Abhängigkeiten:

**Mitgeliefert (aus VC-Redist x86):**
| Datei | Quelle |
|-------|--------|
| `msvcp140.dll` | `.../VC/Redist/MSVC/14.29.30133/x86/Microsoft.VC142.CRT/` |
| `vcruntime140.dll` | `.../VC/Redist/MSVC/14.29.30133/x86/Microsoft.VC142.CRT/` |

**System-DLLs** (bereits auf Windows vorhanden, nicht beigefügt):
KERNEL32, USER32, GDI32, ADVAPI32, WINMM, WS2_32, ole32, OLEAUT32, SHELL32, IMM32, SHLWAPI, gdiplus, bcrypt, DDRAW, d3d9, IPHLPAPI, `api-ms-win-crt-*.dll`

**Drittanbieter-DLLs (fehlen!)** — müssen aus einer bestehenden RO-Installation kopiert werden:
- `BaseSDK.dll`, `binkw32.dll`, `D3DX9_43.dll`, `granny2.dll`, `IAPSDK.dll`, `ijl15.dll`, `Mss32.dll`

Ohne diese startet der Client nicht.

---

## 7. clientinfo.xml

Bereits im Repository unter `vendor/rodecomp-ref/clientinfo.xml` vorhanden und korrekt konfiguriert:
- Adresse: `127.0.0.1`
- Port: `6900`
- Version: `20260219`
- Langtype: `1`

Kopieren nach `dist/Yggdrasil/client/clientinfo.xml`.

---

## 8. Release-Ordner zusammenstellen

```bash
mkdir -p dist/Yggdrasil/client
mkdir -p dist/Yggdrasil/server

# Client
cp vendor/rodecomp-ref/build/exe/Ragexe.exe dist/Yggdrasil/client/Yggdrasil.exe
cp vendor/rodecomp-ref/clientinfo.xml dist/Yggdrasil/client/clientinfo.xml
cp ".../VC/Redist/MSVC/14.29.30133/x86/Microsoft.VC142.CRT/msvcp140.dll" dist/Yggdrasil/client/
cp ".../VC/Redist/MSVC/14.29.30133/x86/Microsoft.VC142.CRT/vcruntime140.dll" dist/Yggdrasil/client/

# Server
cp target/release/rathena-login.exe dist/Yggdrasil/server/
cp target/release/rathena-char.exe dist/Yggdrasil/server/
cp target/release/rathena-map.exe dist/Yggdrasil/server/
cp target/release/rathena-web.exe dist/Yggdrasil/server/
cp -r conf db npc scripts dist/Yggdrasil/server/
cp .env dist/Yggdrasil/server/
```

---

## 9. Git-Status

- `dist/` ist in `.gitignore` aufgenommen → nicht committed
- `vendor/` ist in `.gitignore` aufgenommen → RODecomp-Quellcode nicht committed
- Der einzeilige Quellcode-Fix in `vendor/rodecomp-ref/` wird daher **nicht** versioniert und muss bei einem frischen Checkout erneut angewendet werden (siehe Schritt 4).

---

**Letzter erfolgreicher Build:** 2026-11-30, 975/975 Units, 0 Linker-Fehler, `build/exe/Ragexe.exe` (11,2 MB).