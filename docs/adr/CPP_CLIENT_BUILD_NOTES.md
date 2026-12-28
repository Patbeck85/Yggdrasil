# C++ Client (Ragexe.exe) Build-Erkenntnisse

## Problem
Der C++-Client (RODecomp Ragexe) konnte nicht über Bash/MSYS kompiliert werden, weil `cl.exe` unter `C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.29.30133\bin\HostX64\x86\cl.exe` liegt und Leerzeichen im Pfad Windows `subprocess.CreateProcess` zum Scheitern bringt ("Der Dateiname oder die Erweiterung ist zu lang" / PermissionError).

## Lösung

### 1. Sauberes Toolchain-Verzeichnis ohne Leerzeichen erstellen
```
C:/Hermes/Yggdrasil/.tc2/
├── VC/Tools/MSVC/14.29.30133/
│   ├── bin/HostX64/x86/   (cl.exe, lib.exe, link.exe, nmake.exe, clui.dll, c1.dll, c1xx.dll, c2.dll, alle *.dll)
│   ├── include/
│   ├── lib/x86/
│   └── atlmfc/
│       ├── include/
│       └── lib/x86/
└── Kits/10.0.19041.0/
    ├── Include/10.0.19041.0/
    │   ├── ucrt/
    │   ├── shared/
    │   ├── um/
    │   └── winrt/
    └── Lib/10.0.19041.0/
        ├── ucrt/x86/
        └── um/x86/
```

Quellen:
- MSVC: `C:/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.29.30133/`
- ATL: `C:/Program Files/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.52.37025/atlmfc/`
- Windows SDK: `C:/Program Files (x86)/Windows Kits/10/Include/10.0.19041.0/` und `.../Lib/10.0.19041.0/`

### 2. `build_exe.py` Patches (in `.build-client/scripts/exe/build_exe.py`)

**`run()` Methode** (Zeile ~139): Exe-Pfad in Anführungszeichen setzen bei Leerzeichen:
```python
def run(self, tool, args, env=None, cwd=None):
    exe = str(self.bin / tool)
    if self.kind == "native" and ' ' in exe:
        exe = f'"{exe}"'
    command = [exe, *args] if self.kind == "native" else ["wine", exe, *args]
    return subprocess.run(command, env=env or self.env, cwd=cwd, capture_output=True, text=True, errors="replace")
```

**`path()` Methode** (Zeile ~129): Pfade mit Leerzeichen in Anführungszeichen:
```python
def path(self, p):
    if self.kind == "native":
        s = str(p)
        if ' ' in s and not (s.startswith('"') and s.endswith('"')):
            return f'"{s}"'
        return s
    return subprocess.run(["winepath", "-w", str(p)], capture_output=True, text=True, check=True).stdout.strip()
```

**`_layout()` Funktion** (Zeile ~150): Unterstützung für sauberes `Kits/` Layout:
```python
def _layout(root, kind, origin, env=None):
    root = Path(root)
    kits_candidates = [
        root / "Program Files" / "Windows Kits" / "10",
        root / "Kits" / "10.0.19041.0",
    ]
    kits = next((c for c in kits_candidates if c.exists()), kits_candidates[0])
    return Toolchain(root / "VC", kits, kind, origin, env)
```

### 3. Build ausführen
```bash
python3 .build-client/scripts/exe/build_exe.py --out C:/Hermes/Yggdrasil/build/exe --toolchain C:/Hermes/Yggdrasil/.tc2
```

Ergebnis: `compiled 977/977 units`, `0 unresolved symbols`, `Ragexe.exe` entsteht unter `<out>/Ragexe.exe`.

### 4. Artefakte kopieren
```bash
cp build/exe/Ragexe.exe dist/Yggdrasil/client/Yggdrasil.exe
cp vendor/rodecomp-ref/clientinfo.xml dist/Yggdrasil/client/clientinfo.xml
```

### 5. Patches anwenden
Alle `*.patch` Dateien aus `patches/rodecomp/` werden von `scripts/build_client.ps1` automatisch angewendet (außer 0001, 0005, 0006 die speziell behandelt werden). `0011-client4b-security-hardening.patch` enthält Schannel-TLS und UIMobLexiconWnd-WinHTTP-RAII-Hardening.

### Bekannte Blocker
- `scripts/build_client.ps1` bricht bei bereits angewendeten Patches ab (z.B. 0002 "Reversed patch detected"). Lösung: `.build-client/` neu aufbauen mit `-Force` Flag.
- Nicht über Bash/MSYS aufrufen – PowerShell oder cmd.exe verwenden wegen Leerzeichen in Pfaden.
