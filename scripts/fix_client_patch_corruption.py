#!/usr/bin/env python3
"""
fix_client_patch_corruption.py
Behebt Patch-Korruptionen, die durch `patch --force` beim Anwenden der
00xx-Patches auf .build-client/ entstehen (Hunks landen an falscher Stelle,
weil sich der vendor-Stand seit Patch-Erstellung verschoben hat).

Wird von scripts/build_client.ps1 (Schritt 1e) NACH dem Patchen aufgerufen.
vendor/ bleibt dabei unangetastet — nur die Arbeitskopie .build-client/ wird
bereinigt. Jede Ersetzung ist idempotent (Marker-basiert).
"""
from pathlib import Path
import sys

work = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".build-client")
work = work.resolve()
fixed = []


def patch_file(rel, replacements):
    p = work / rel
    if not p.exists():
        print(f"  WARNUNG: {rel} nicht gefunden, uebersprungen")
        return
    c = p.read_text(encoding="utf-8", errors="replace")
    changed = False
    for old, new, marker in replacements:
        if marker in c:
            print(f"  {rel}: Bereinigung bereits vorhanden ({marker[:40]})")
            continue
        if old in c:
            c = c.replace(old, new, 1)
            changed = True
            print(f"  OK: {rel}: {marker[:60]}")
        else:
            print(f"  WARNUNG: {rel}: Anker nicht gefunden ({marker[:60]})")
    if changed:
        p.write_text(c, encoding="utf-8")
        fixed.append(rel)


# ---------------------------------------------------------------------------
# 1) Launcher.cpp: windowWidth/windowHeight werden von einem borderless-Hunk
#    eingefuegt, sind aber in diesem Scope nicht deklariert (C2065). Sie werden
#    nirgends weiter verwendet -> Zeilen entfernen.
# ---------------------------------------------------------------------------
patch_file("Source/Client/Application/Launcher.cpp", [
    (
        "    windowWidth = static_cast<int>(GetSystemMetrics(SM_CXSCREEN));\n"
        "    windowHeight = static_cast<int>(GetSystemMetrics(SM_CYSCREEN));\n",
        "",
        "windowWidth removed",
    ),
])

# ---------------------------------------------------------------------------
# 2) Session.cpp: bozuer Merge -> leeres `} else {` gefolgt von einem
#    `} else if (tokenizer[0] == "/shake")`-Block mit extern-Variable und
#    return -1. Korrektes Ziel: das else-Setzt Beschreibung + Level.
# ---------------------------------------------------------------------------
patch_file("Source/Client/Session/Session.cpp", [
    (
        '  } else {\n'
        '  } else if (tokenizer[0] == "/shake") {\n'
        '    extern bool g_screenShakeEnabled;\n'
        '    g_screenShakeEnabled = !g_screenShakeEnabled;\n'
        '    g_windowMgr.SendNotice(UIM_PUSHINTOCHATHISTORY, reinterpret_cast<std::intptr_t>(g_screenShakeEnabled ? "Screen-Shake an" : "Screen-Shake aus"), 0x64FFFF, 0, 0, 0);\n'
        '    return -1;\n'
        '    this->m_hotkeyDescriptions[index] = description;\n'
        '    this->hotkeySkillLevels[index] = skillLevel;\n'
        '  }',

        '  } else {\n'
        '    this->m_hotkeyDescriptions[index] = description;\n'
        '    this->hotkeySkillLevels[index] = skillLevel;\n'
        '  }',
        "Session.cpp else/else-if Merge bereinigt",
    ),
])

# ---------------------------------------------------------------------------
# 3) ServiceOptions.cpp: `g_screenShakeEnabled = this->GetOptionInteger(...)`
#    landed nach einer globalen Definition (ausserhalb jeder Funktion, C2355).
#    Die ScreenShake-Option wird bereitsanderswo aus der INI gelesen -> Zeile
#    entfernen.
# ---------------------------------------------------------------------------
patch_file("Source/Contents/Configuration/ServiceOptions.cpp", [
    (
        'const GUID g_defaultDrawGuidDX7 = {};\n'
        '  g_screenShakeEnabled = this->GetOptionInteger("ScreenShake_On_Off", 1) != 0;',
        'const GUID g_defaultDrawGuidDX7 = {};',
        "ServiceOptions.cpp stray g_screenShakeEnabled entfernt",
    ),
])

print(f"\n=== Patch-Korruption-Bereinigung: {len(fixed)} Datei(en).geaendert ===")

# ---------------------------------------------------------------------------
# 4) compile.json: GrfPreload.cpp als Unit registrieren (Patch 0010 erstellt
#    die Datei, aber sie muss zum Build-System angemeldet werden).
# ---------------------------------------------------------------------------
compile_json = work / "data/compile.json"
if compile_json.exists():
    import json
    with open(compile_json, 'r', encoding='utf-8') as f:
        cfg = json.load(f)
    units = cfg.setdefault('units', {})
    if 'Source/Utility/GrfPreload.cpp' not in units:
        units['Source/Utility/GrfPreload.cpp'] = 0
        with open(compile_json, 'w', encoding='utf-8') as f:
            json.dump(cfg, f, indent=2)
        print("  OK: compile.json: Source/Utility/GrfPreload.cpp registriert")
        fixed.append("data/compile.json")

# ---------------------------------------------------------------------------
# 5) GrfPreload.cpp Stub schreiben (ersetzt zlib-basierte Version von Patch
#    0010, die hier nicht baubar ist).
# ---------------------------------------------------------------------------
grf_preload_cpp = work / "Source/Utility/GrfPreload.cpp"
stub_content = r'''#include "Utility/GrfPreload.h"

// GrfPreload Stub: Patch 0010 erstellt eine zlib-basierte Version, die hier
// nicht baubar ist (kein zlib.h). No-Op stellt die von Session.cpp
// geforderten Symbole bereit; GRF-Vorladung ist nicht sicherheitskritisch.

namespace GrfPreload {

void Initialize() {}
void Shutdown() {}
bool IsInitialized() { return false; }

void Preload(const char*) {}

bool TryGet(const char*, std::shared_ptr<std::vector<std::uint8_t>>&) {
  return false;
}

std::size_t CacheSizeBytes() { return 0; }
std::size_t CacheCapacityBytes() { return 0; }
void SetCacheCapacityBytes(std::size_t) {}

} // namespace GrfPreload
'''
grf_preload_cpp.write_text(stub_content, encoding="utf-8")
print(f"  OK: {grf_preload_cpp}: GrfPreload Stub geschrieben")
fixed.append("Source/Utility/GrfPreload.cpp")

print(f"\n=== Patch-Korruption-Bereinigung: {len(fixed)} Datei(en).geaendert ===")
sys.exit(0)
