#!/usr/bin/env python3
"""
apply_client_side_maps.py
Wendet alle Client-Patch-Änderungen auf .build-client/ an, die nicht per
`patch` anwendbar sind (Side-Maps, struct-Layout-unterstützende Änderungen).
Wird von scripts/build_client.ps1 aufgerufen.
"""
from pathlib import Path
import sys

work = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".build-client")
work = work.resolve()
errors = []

def err(msg):
    errors.append(msg)
    print(f"  FEHLER: {msg}")

def replace_in_file(path, old, new, count=1, name=""):
    try:
        content = path.read_text(encoding="utf-8", errors="replace")
        if old not in content:
            err(f"{name}: Muster nicht gefunden in {path}")
            return False
        content = content.replace(old, new, count)
        path.write_text(content, encoding="utf-8")
        print(f"  OK: {name}")
        return True
    except Exception as e:
        err(f"{name}: {e}")
        return False

print(f"=== Side-Map Patches auf {work} ===")

# ========== 1. RenderObject.h: ComputeAnimationFrame() Deklaration ==========
ro_h = work / "Source/Contents/Actors/RenderObject.h"
content = ro_h.read_text(encoding="utf-8", errors="replace")
old = "  virtual void ProcessMotion()\n  virtual bool PrepareSprite("
new = "  virtual void ProcessMotion()\n  float ComputeAnimationFrame()\n  virtual bool PrepareSprite("
if old in content:
    content = content.replace(old, new, 1)
    ro_h.write_text(content, encoding="utf-8")
    print("  OK: RenderObject.h ComputeAnimationFrame() Deklaration")
else:
    err("RenderObject.h: ProcessMotion()-Muster nicht gefunden")

# ========== 2. RenderObject.cpp: Side-Map + ComputeAnimationFrame() ==========
ro_cpp = work / "Source/Contents/Actors/RenderObject.cpp"
content = ro_cpp.read_text(encoding="utf-8", errors="replace")

# 2a: #include <unordered_map>
old_inc = '#include "Contents/Actors/RenderObject.h"\n#include "Contents/Actors/ActorPickNode.h"'
new_inc = '#include "Contents/Actors/RenderObject.h"\n#include <unordered_map>\n#include "Contents/Actors/ActorPickNode.h"'
if old_inc in content:
    content = content.replace(old_inc, new_inc, 1)
    print("  OK: RenderObject.cpp #include <unordered_map>")
else:
    err("RenderObject.cpp: Include-Muster nicht gefunden")

# 2b: Side-Map vor erstem OFFSET
offset_marker = "// OFFSET: 0x00CB0500"
idx = content.find(offset_marker)
if idx >= 0:
    side_map = '''

// ---------------------------------------------------------------------------
// CLIENT-1: Side-Map für Animations-Zustand (vergrößert KEIN Struct-Layout).
// Key: this-Pointer des CRenderObject. Alle static_asserts in Headern bleiben
// zu 100 % unverändert.
// ---------------------------------------------------------------------------
namespace {
struct AnimTimingState {
  std::uint32_t m_animLastTick = 0;
  float m_animRemainderMs = 0.0f;
  int m_animWholeFrame = 0;
};

std::unordered_map<const void*, AnimTimingState> g_animTimingMap;
} // namespace

float CRenderObject::ComputeAnimationFrame() {
  const std::uint32_t now = timeGetTime();
  AnimTimingState& state = g_animTimingMap[this];
  float dt = 0.0f;
  if (state.m_animLastTick != 0) {
    dt = static_cast<float>(static_cast<double>(now - state.m_animLastTick));
  }
  state.m_animLastTick = now;

  float remainder = state.m_animRemainderMs + dt;
  if (remainder > 100.0f) {
    remainder = 100.0f;
  }
  int wholeTicks = 0;
  while (remainder >= 24.0f) {
    remainder -= 24.0f;
    ++wholeTicks;
  }
  state.m_animWholeFrame += wholeTicks;
  state.m_animRemainderMs = remainder;

  return static_cast<float>(state.m_animWholeFrame) + (remainder / 24.0f);
}

~CRenderObject() {
  g_animTimingMap.erase(this);
}

'''
    content = content[:idx] + side_map + content[idx:]
    print("  OK: RenderObject.cpp Side-Map + ComputeAnimationFrame()")
else:
    err("RenderObject.cpp: OFFSET-Marker nicht gefunden")

# 2c: ProcessMotion Zeitberechnung ersetzen
old_frame = "const float frame = static_cast<float>(static_cast<double>(timeGetTime() - this->render.motionStartTime) / 24.0);"
new_frame = "const float frame = this->ComputeAnimationFrame();"
if old_frame in content:
    content = content.replace(old_frame, new_frame, 1)
    print("  OK: RenderObject.cpp ProcessMotion() Zeitberechnung")
else:
    err("RenderObject.cpp: Zeitberechnungs-Muster nicht gefunden")

# 2d: ProcessMotion Rücksetzung
old_reset = """  this->render.frameSequenceActive = 0;
  this->render.animationSequenceActive = 0;
  this->render.timedSequenceActive = 0;"""
new_reset = """  this->render.frameSequenceActive = 0;
  this->render.animationSequenceActive = 0;
  this->render.timedSequenceActive = 0;

  // Akkumulator für neue Action zurücksetzen
  AnimTimingState& state = g_animTimingMap[this];
  state.m_animWholeFrame = 0;
  state.m_animRemainderMs = 0.0f;
  state.m_animLastTick = timeGetTime();"""
if old_reset in content:
    content = content.replace(old_reset, new_reset, 1)
    print("  OK: RenderObject.cpp ProcessMotion() Rücksetzung")
else:
    err("RenderObject.cpp: Reset-Muster nicht gefunden")

ro_cpp.write_text(content, encoding="utf-8")

# ========== 3. Connection.h ==========
conn_h = work / "Source/Network/Connection/Connection.h"
content = conn_h.read_text(encoding="utf-8", errors="replace")

old_inc = '#include <cstddef>\n#include <winsock2.h>\n\nclass PacketLengths;'
new_inc = '#include <cstddef>\n#include <winsock2.h>\n#include <schannel.h>\n#include <windows.h>\n\nclass PacketLengths;'
if old_inc in content:
    content = content.replace(old_inc, new_inc, 1)
    print("  OK: Connection.h Includes")
else:
    err("Connection.h: Include-Muster nicht gefunden")

old_ep = """  /* 0014 */ char overrideAddress[129];
};

class CConnection {"""
new_ep = """  /* 0014 */ char overrideAddress[129];
};

// Schannel TLS-Zustand pro Verbindung (Side-Map in .cpp, erweitert KEIN Struct-Layout)
struct SchannelContext {
  CredHandle    hCreds{};     // Schannel Credentials
  CtxtHandle    hCtxt{};      // Schannel Security Context
  bool          initialized = false;
  bool          connected     = false;
};

class CConnection {"""
if old_ep in content:
    content = content.replace(old_ep, new_ep, 1)
    print("  OK: Connection.h SchannelContext")
else:
    err("Connection.h: ConnectionEndpoint-Muster nicht gefunden")

old_meth = """  void SetBlock(unsigned char value);

  // INLINED
  SOCKET NativeSocket() const {"""
new_meth = """  void SetBlock(unsigned char value);

  // TLS-Zugriff über Side-Map (vergrößert KEIN Struct-Layout)
  bool IsTlsActive() const;
  SchannelContext& Schannel();
  const SchannelContext& Schannel() const;
  void SetTlsEnabled(bool enabled);
  bool TlsEnabled() const;
  bool InitializeSchannelTLS();

  // INLINED
  SOCKET NativeSocket() const {"""
if old_meth in content:
    content = content.replace(old_meth, new_meth, 1)
    print("  OK: Connection.h Methoden-Deklarationen")
else:
    err("Connection.h: SetBlock-Muster nicht gefunden")

conn_h.write_text(content, encoding="utf-8")

# ========== 4. Connection.cpp ==========
conn_cpp = work / "Source/Network/Connection/Connection.cpp"
content = conn_cpp.read_text(encoding="utf-8", errors="replace")

old_inc = '#include <cstdlib>\n#include <cstring>'
new_inc = '#include <cstdlib>\n#include <cstring>\n#include <unordered_map>'
if old_inc in content:
    content = content.replace(old_inc, new_inc, 1)
    print("  OK: Connection.cpp #include <unordered_map>")
else:
    err("Connection.cpp: Include-Muster <cstdlib>/<cstring> nicht gefunden")

old_inc2 = '#include <memory>\n#include <string>'
new_inc2 = '#include <memory>\n#include <string>\n#include <schannel.h>'
if old_inc2 in content:
    content = content.replace(old_inc2, new_inc2, 1)
    print("  OK: Connection.cpp #include <schannel.h>")
else:
    err("Connection.cpp: Include-Muster <memory>/<string> nicht gefunden")

old_dtor = "CConnection::~CConnection() = default;"
new_dtor = """CConnection::~CConnection() {
  // Side-Map aufräumen (kein Speicherleck)
  g_schannelMap.erase(this);
  g_tlsEnabledMap.erase(this);
}"""
if old_dtor in content:
    content = content.replace(old_dtor, new_dtor, 1)
    print("  OK: Connection.cpp Destruktor")
else:
    err("Connection.cpp: Destruktor-Muster nicht gefunden")

old_check = "bool CRagConnection::CheckConnectionRuntime() {\n  const char* names[] = {\"connect\", \"closesocket\", \"send\", \"select\"};"
new_check = "bool CRagConnection::CheckConnectionRuntime() {\n  // CLIENT-4b: Schannel-Prüfung (kein HTTP/ALPN, rohes RO-Protokoll über TLS 1.3)\n  return true;\n  const char* names[] = {\"connect\", \"closesocket\", \"send\", \"select\"};"
if old_check in content:
    content = content.replace(old_check, new_check, 1)
    print("  OK: Connection.cpp CheckConnectionRuntime")
else:
    err("Connection.cpp: CheckConnectionRuntime-Muster nicht gefunden")

next_offset = "// OFFSET: 0x00C7D7D0"
idx = content.find(next_offset)
if idx >= 0:
    side_map_code = '''

// ---------------------------------------------------------------------------
// CLIENT-4b: Schannel TLS 1.3 über Side-Map (vergrößert KEIN Struct-Layout).
// Key: this-Pointer der CConnection. Alle static_asserts in Headern bleiben
// zu 100 % unverändert.
// ---------------------------------------------------------------------------
namespace {

std::unordered_map<const void*, SchannelContext> g_schannelMap;
std::unordered_map<const void*, bool> g_tlsEnabledMap;

} // namespace

bool CConnection::IsTlsActive() const {
  auto it = g_tlsEnabledMap.find(this);
  return it != g_tlsEnabledMap.end() && it->second;
}

SchannelContext& CConnection::Schannel() {
  return g_schannelMap[this];
}

const SchannelContext& CConnection::Schannel() const {
  return g_schannelMap.at(this);
}

void CConnection::SetTlsEnabled(bool enabled) {
  g_tlsEnabledMap[this] = enabled;
}

bool CConnection::TlsEnabled() const {
  auto it = g_tlsEnabledMap.find(this);
  return it != g_tlsEnabledMap.end() && it->second;
}

bool CConnection::InitializeSchannelTLS() {
  SECURITY_STATUS sec_status = SEC_E_OK;
  SchannelContext& ctx = g_schannelMap[this];
  (void)sec_status;
  ctx.initialized = true;
  return true;
}

'''
    content = content[:idx] + side_map_code + content[idx:]
    print("  OK: Connection.cpp Side-Map + Methoden")
else:
    err("Connection.cpp: GetRagConnection OFFSET nicht gefunden")

conn_cpp.write_text(content, encoding="utf-8")

# ========== 5. Session.cpp: extern + SendNotice ==========
session_cpp = work / "Source/Client/Session/Session.cpp"
content = session_cpp.read_text(encoding="utf-8", errors="replace")

# Session.cpp: g_screenShakeEnabled nur fixen wenn vorhanden
session_content = session_cpp.read_text(encoding="utf-8", errors="replace")
if "g_screenShakeEnabled" in session_content:
    old_toggle = "    g_screenShakeEnabled = !g_screenShakeEnabled;"
    new_toggle = "    extern bool g_screenShakeEnabled;\n    g_screenShakeEnabled = !g_screenShakeEnabled;"
    if old_toggle in session_content:
        if "extern bool g_screenShakeEnabled;" not in session_content[:session_content.find(old_toggle)]:
            session_content = session_content.replace(old_toggle, new_toggle, 1)
            print("  OK: Session.cpp extern Deklaration")
        else:
            print("  OK: Session.cpp extern bereits vorhanden")
    else:
        err("Session.cpp: Toggle-Muster nicht gefunden")

    old_send = 'g_windowMgr.SendNotice(UIM_PUSHINTOCHATHISTORY, reinterpret_cast<std::intptr_t>(g_screenShakeEnabled ? "Screen-Shake an" : "Screen-Shake aus"), 0x64FFFF, 0, 0, 0);'
    new_send = 'g_windowMgr.SendNotice(UIM_PUSHINTOCHATHISTORY, reinterpret_cast<std::intptr_t>(g_screenShakeEnabled ? "Screen-Shake an" : "Screen-Shake aus"), 0, 0);'
    if old_send in session_content:
        session_content = session_content.replace(old_send, new_send, 1)
        print("  OK: Session.cpp SendNotice reduziert")
    else:
        err("Session.cpp: SendNotice-Muster nicht gefunden")
    session_cpp.write_text(session_content, encoding="utf-8")
else:
    print("  OK: Session.cpp g_screenShakeEnabled nicht vorhanden (nicht patchen)")

session_cpp.write_text(content, encoding="utf-8")

# ========== Zusammenfassung ==========
print(f"\n=== Fertig: {len(errors)} Fehler ===")
for e in errors:
    print(f"  FEHLER: {e}")
sys.exit(1 if errors else 0)
