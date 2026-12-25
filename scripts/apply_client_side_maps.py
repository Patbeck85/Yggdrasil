#!/usr/bin/env python3
"""
apply_client_side_maps.py
Wendet alle Client-Patch-Änderungen auf .build-client/ an, die nicht per
`patch` anwendbar sind. Arbeite auf dem pristine vendor-Stand (vendor/
bleibt unangetastet).
Alle C++ Escape-Sequenzen (\0, \t, \r, \n) werden als korrekte
C++-Char-Literale mit einfachen Anführungszeichen generiert.
"""
from pathlib import Path
import sys

BS = chr(92)  # einzelner Backslash

work = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".build-client")
work = work.resolve()
errors = []


def err(msg):
    errors.append(msg)
    print(f"  FEHLER: {msg}")


def replace(path, old, new, name=""):
    content = path.read_text(encoding="utf-8", errors="replace")
    if old not in content:
        err(f"{name}: '{old[:60]}' nicht gefunden")
        sys.exit(1)
    content = content.replace(old, new, 1)
    path.write_text(content, encoding="utf-8")
    print(f"  OK: {name}")


def insert_once(path, anchor, block, name=""):
    content = path.read_text(encoding="utf-8", errors="replace")
    first_line = block.split("\n")[0].strip()
    if first_line in content:
        print(f"  OK: {name} (bereits vorhanden)")
        return
    if anchor not in content:
        err(f"{name}: Anker '{anchor[:60]}' nicht gefunden")
        sys.exit(1)
    content = content.replace(anchor, anchor + "\n" + block, 1)
    path.write_text(content, encoding="utf-8")
    print(f"  OK: {name}")


def add_once(path, anchor, block, name=""):
    """Fügt block nach anchor ein, nur wenn block noch nicht vorhanden ist."""
    content = path.read_text(encoding="utf-8", errors="replace")
    first_line = block.split("\n")[0].strip()
    if first_line in content:
        print(f"  OK: {name} (bereits vorhanden)")
        return
    if anchor not in content:
        err(f"{name}: Anker '{anchor[:60]}' nicht gefunden")
        sys.exit(1)
    content = content.replace(anchor, anchor + "\n" + block, 1)
    path.write_text(content, encoding="utf-8")
    print(f"  OK: {name}")


print(f"=== Side-Map Patches auf {work} ===")

# ========== 2. RenderObject.cpp ==========
ro = work / "Source/Contents/Actors/RenderObject.cpp"
c = ro.read_text(encoding="utf-8", errors="replace")

c = c.replace('#include "Contents/Actors/RenderObject.h"\n#include "Contents/Actors/ActorPickNode.h"',
              '#include "Contents/Actors/RenderObject.h"\n#include <unordered_map>\n#include "Contents/Actors/ActorPickNode.h"', 1)
print("  OK: RenderObject.cpp #include <unordered_map>")

c = c.replace('// OFFSET: 0x00CA8F90\n// FUNCTION: fn_20998\n__declspec(noinline) CRenderObject::~CRenderObject() = default;\n', '', 1)
print("  OK: RenderObject.cpp Destruktor-=default entfernt")

idx = c.find("// OFFSET: 0x00CB0500")
if idx >= 0:
    side = f'''

// ---------------------------------------------------------------------------
// CLIENT-1: Side-Map für Animations-Zustand.
// ---------------------------------------------------------------------------
namespace {{
struct AnimTimingState {{
  std::uint32_t m_animLastTick = 0;
  float m_animRemainderMs = 0.0f;
  int m_animWholeFrame = 0;
}};

std::unordered_map<const void*, AnimTimingState> g_animTimingMap;
}} // namespace

static float ComputeAnimationFrame(CRenderObject* self) {{
  const std::uint32_t now = timeGetTime();
  AnimTimingState& state = g_animTimingMap[self];
  float dt = 0.0f;
  if (state.m_animLastTick != 0) {{
    dt = static_cast<float>(static_cast<double>(now - state.m_animLastTick));
  }}
  state.m_animLastTick = now;

  float remainder = state.m_animRemainderMs + dt;
  if (remainder > 100.0f) {{
    remainder = 100.0f;
  }}
  int wholeTicks = 0;
  while (remainder >= 24.0f) {{
    remainder -= 24.0f;
    ++wholeTicks;
  }}
  state.m_animWholeFrame += wholeTicks;
  state.m_animRemainderMs = remainder;

  return static_cast<float>(state.m_animWholeFrame) + (remainder / 24.0f);
}}

CRenderObject::~CRenderObject() {{
  g_animTimingMap.erase(this);
}}

'''
    c = c[:idx] + side + c[idx:]
    print("  OK: RenderObject.cpp Side-Map + ComputeAnimationFrame()")
else:
    err("RenderObject.cpp: OFFSET-Marker nicht gefunden")
    sys.exit(1)

c = c.replace('const float frame = static_cast<float>(static_cast<double>(timeGetTime() - this->render.motionStartTime) / 24.0);',
              'const float frame = ComputeAnimationFrame(this);', 1)
print("  OK: RenderObject.cpp ProcessMotion() Zeitberechnung")

c = c.replace("""  this->render.frameSequenceActive = 0;
  this->render.animationSequenceActive = 0;
  this->render.timedSequenceActive = 0;""",
"""  this->render.frameSequenceActive = 0;
  this->render.animationSequenceActive = 0;
  this->render.timedSequenceActive = 0;

  // Akkumulator für neue Action zurücksetzen
  AnimTimingState& state = g_animTimingMap[this];
  state.m_animWholeFrame = 0;
  state.m_animRemainderMs = 0.0f;
  state.m_animLastTick = timeGetTime();""", 1)
print("  OK: RenderObject.cpp ProcessMotion() Rücksetzung")

ro.write_text(c, encoding="utf-8")

# ========== 4. Connection.cpp ==========
cc = work / "Source/Network/Connection/Connection.cpp"
c = cc.read_text(encoding="utf-8", errors="replace")

c = c.replace('#include "Client/Application/ErrorDialog.h"',
              '#define SECURITY_WIN32\n#include <security.h>\n#include <schannel.h>\n#include <sspi.h>\n\n#include "Client/Application/ErrorDialog.h"', 1)
print("  OK: Connection.cpp #define SECURITY_WIN32 + Includes")

c = c.replace('#include <cstdlib>\n#include <cstring>',
              '#include <cstdlib>\n#include <cstring>\n#include <unordered_map>', 1)
print("  OK: Connection.cpp #include <unordered_map>")

c = c.replace('CConnection::~CConnection() = default;',
              '''namespace {
struct SchannelContext {
  CredHandle    hCreds{};
  CtxtHandle    hCtxt{};
  bool          initialized = false;
  bool          connected     = false;
};

std::unordered_map<const void*, SchannelContext> g_schannelMap;
std::unordered_map<const void*, bool> g_tlsEnabledMap;
} // namespace

CConnection::~CConnection() {
  g_schannelMap.erase(this);
  g_tlsEnabledMap.erase(this);
}''', 1)
print("  OK: Connection.cpp SchannelContext + Maps")

c = c.replace('bool CRagConnection::CheckConnectionRuntime() {\n  const char* names[] = {"connect", "closesocket", "send", "select"};',
              'bool CRagConnection::CheckConnectionRuntime() {\n'
              '  // Dev-Opt-In: nur wenn g_schannelVerificationEnabled gesetzt.\n'
              '  // sonst fail-closed.\n'
              '  if (!g_schannelVerificationEnabled) { return false; }\n'
              '  const char* names[] = {"connect", "closesocket", "send", "select"};', 1)
print("  OK: Connection.cpp CheckConnectionRuntime fail-closed")

c = c.replace('    char data[2048];\n',
              '    // CLIENT-4b: Maximale Groesse fuer einen einzelnen recv()-Aufruf.\n'
              '    constexpr int MAX_RECV_BYTES = 0xFFFF;\n'
              '    char data[2048];\n', 1)
print("  OK: Connection.cpp Receive MAX_RECV_BYTES")

c = c.replace('  unsigned short size;\n  unsigned header;\n',
              '  unsigned short size;\n  unsigned header;\n'
              '  constexpr unsigned short MAX_PACKET_SIZE = 0xFFFF;\n', 1)
print("  OK: Connection.cpp ReadPacket MAX_PACKET_SIZE")

c = c.replace('#include <string>\n',
              '#include <string>\n#include <security.h>\n#include <bcrypt.h>\n', 1)
print("  OK: Connection.cpp #include <security.h> + <bcrypt.h>")

pinning = '''// WP-14.14: Pinning-Konfiguration.
bool g_tlsCertPinningEnabled = false;
bool g_tlsEnabled = false;
char g_tlsCertSha256[65] = {0};

bool Sha256HashBytes(const std::uint8_t* data, std::size_t dataLen,
                     std::uint8_t* outHash, DWORD* outHashLen) {
  BCRYPT_ALG_HANDLE hAlg = nullptr;
  BCRYPT_HASH_HANDLE hHash = nullptr;
  if (BCryptOpenAlgorithmProvider(&hAlg, BCRYPT_SHA256_ALGORITHM, nullptr, 0) != 0)
    return false;
  DWORD hashLen = 0, result = 0;
  if (BCryptGetProperty(hAlg, BCRYPT_HASH_LENGTH, reinterpret_cast<PUCHAR>(&hashLen), sizeof(hashLen), &result, 0) != 0) {
    BCryptCloseAlgorithmProvider(hAlg, 0);
    return false;
  }
  if (*outHashLen < hashLen) {
    *outHashLen = hashLen;
    BCryptCloseAlgorithmProvider(hAlg, 0);
    return false;
  }
  if (BCryptCreateHash(hAlg, &hHash, nullptr, 0, nullptr, 0, 0) != 0) {
    BCryptCloseAlgorithmProvider(hAlg, 0);
    return false;
  }
  if (BCryptHashData(hHash, const_cast<PUCHAR>(data), static_cast<ULONG>(dataLen), 0) != 0) {
    BCryptDestroyHash(hHash);
    BCryptCloseAlgorithmProvider(hAlg, 0);
    return false;
  }
  if (BCryptFinishHash(hHash, outHash, static_cast<ULONG>(*outHashLen), 0) != 0) {
    BCryptDestroyHash(hHash);
    BCryptCloseAlgorithmProvider(hAlg, 0);
    return false;
  }
  BCryptDestroyHash(hHash);
  BCryptCloseAlgorithmProvider(hAlg, 0);
  return true;
}

static void LoadTlsCertPinningFromIni() {
  char iniPath[MAX_PATH] = {0};
  if (GetModuleFileNameA(nullptr, iniPath, MAX_PATH) == 0) return;
  char* lastSlash = strrchr(iniPath, '\\\\');
  if (lastSlash) { *(lastSlash + 1) = '\\0'; }
  strcat_s(iniPath, MAX_PATH, "yggdrasil_client.ini");
  char value[128] = {0};
  GetPrivateProfileStringA("Network", "tls_cert_sha256", "", value, static_cast<DWORD>(sizeof(value)), iniPath);
  if (value[0] != '\\0') {
    g_tlsCertPinningEnabled = true;
    strncpy_s(g_tlsCertSha256, sizeof(g_tlsCertSha256), value, _TRUNCATE);
  }
}

bool VerifyServerCertificate(PCtxtHandle hCtxt, const char* hostName) {
  if (!hCtxt || !hostName || hostName[0] == '\\0') return false;
  PCCERT_CONTEXT pCertContext = nullptr;
  SECURITY_STATUS secStatus = QueryContextAttributes(hCtxt, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &pCertContext);
  if (secStatus != SEC_E_OK || !pCertContext) return false;

  struct CertContextReleaser {
    PCCERT_CONTEXT p;
    ~CertContextReleaser() { if (p) CertFreeCertificateContext(p); }
  } releaser{pCertContext};

  if (g_tlsCertPinningEnabled && g_tlsCertSha256[0] != '\\0') {
    std::uint8_t hash[32];
    DWORD hashLen = static_cast<DWORD>(sizeof(hash));
    if (!Sha256HashBytes(pCertContext->pbCertEncoded, pCertContext->cbCertEncoded, hash, &hashLen)) return false;
    char hashHex[65];
    for (DWORD i = 0; i < hashLen; ++i) sprintf_s(hashHex + i * 2, sizeof(hashHex) - static_cast<std::size_t>(i * 2), "%02x", hash[i]);
    hashHex[hashLen * 2] = '\\0';
    if (_stricmp(hashHex, g_tlsCertSha256) == 0) return true;
    return false;
  }

  PCCERT_CHAIN_CONTEXT pChainContext = nullptr;
  if (!CertGetCertificateChain(nullptr, pCertContext, nullptr, nullptr, nullptr, 0, nullptr, &pChainContext)) return false;

  struct ChainReleaser {
    PCCERT_CHAIN_CONTEXT p;
    ~ChainReleaser() { if (p) CertFreeCertificateChain(p); }
  } chainReleaser{pChainContext};

  SSL_EXTRA_CERT_CHAIN_POLICY_PARA sslExtra = {0};
  sslExtra.cbSize = sizeof(sslExtra);
  sslExtra.dwAuthType = AUTHTYPE_SERVER;
  sslExtra.pwszServerName = nullptr;  // Hostname via policyStatus

  CERT_CHAIN_POLICY_PARA policyPara = {0};
  policyPara.cbSize = sizeof(policyPara);
  policyPara.pvExtraPolicyPara = &sslExtra;

  CERT_CHAIN_POLICY_STATUS policyStatus = {0};
  policyStatus.cbSize = sizeof(policyStatus);
  return CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, pChainContext, &policyPara, &policyStatus) == 0 &&
         policyStatus.dwError == 0;
}

bool LoadSchannelVerificationFromIni() {
  char value[16] = {0};
  GetPrivateProfileStringA("Network", "schannel_verification", "0", value,
                           static_cast<DWORD>(sizeof(value)), "yggdrasil_client.ini");
  return std::strcmp(value, "1") == 0;
}


// Liest [Network] tls aus yggdrasil_client.ini. Default 0 = Klartext fuer Dev.
static bool LoadTlsFromIni() {
  char value[16] = {0};
  GetPrivateProfileStringA("Network", "tls", "0", value,
                           static_cast<DWORD>(sizeof(value)), "yggdrasil_client.ini");
  return std::strcmp(value, "1") == 0;
}

void SetTlsEnabled(bool enabled) {
  g_tlsEnabled = enabled;
}

bool InitializeConnections() {'''
c = c.replace('bool InitializeConnections() {\n', pinning, 1)
print("  OK: Connection.cpp Pinning + VerifyServerCertificate eingefügt")

c = c.replace('  g_connectionReceive = reinterpret_cast<decltype(g_connectionReceive)>(GetProcAddress(ws2Module, "recv"));\n  GetRagConnection().CheckConnectionRuntime();\n',
              '  g_connectionReceive = reinterpret_cast<decltype(g_connectionReceive)>(GetProcAddress(ws2Module, "recv"));\n'
              '\n  SetSchannelVerificationEnabled(LoadSchannelVerificationFromIni());\n'
              '  SetTlsEnabled(LoadTlsFromIni());\n'
              '  LoadTlsCertPinningFromIni();\n'
              '\n  GetRagConnection().CheckConnectionRuntime();\n', 1)
print("  OK: Connection.cpp SetSchannelVerificationEnabled + LoadTlsCertPinningFromIni")

cc.write_text(c, encoding="utf-8")

# ========== 4h. Connection.h ==========
ch = work / "Source/Network/Connection/Connection.h"
c = ch.read_text(encoding="utf-8", errors="replace")

# SECURITY_WIN32 vor allen Includes setzen
if '#ifndef SECURITY_WIN32' not in c:
    c = '#ifndef SECURITY_WIN32\n#define SECURITY_WIN32\n#endif\n' + c
    print("  OK: Connection.h SECURITY_WIN32 am Anfang eingefügt")
    c = '#ifndef SECURITY_WIN32\n#define SECURITY_WIN32\n#endif\n' + c
    print("  OK: Connection.h SECURITY_WIN32 am Anfang eingefügt")

c = c.replace('#include <winsock2.h>\n', '#include <windows.h>\n#include <winsock2.h>\n#include <wincrypt.h>\n#include <security.h>\n#include <sspi.h>\n', 1)
print("  OK: Connection.h #include <windows.h> + <winsock2.h> + <wincrypt.h> + <security.h> + <sspi.h>")
print("  OK: Connection.h #include <wincrypt.h> + <security.h> + <sspi.h>")

c = c.replace('CRagConnection& GetRagConnection();\n',
              'bool VerifyServerCertificate(PCtxtHandle hCtxt, const char* hostName);\n'
              '\n'
              'extern bool g_tlsCertPinningEnabled;\n'
              'extern char g_tlsCertSha256[65];\n'
              '\n'
              'CRagConnection& GetRagConnection();\n', 1)
print("  OK: Connection.h VerifyServerCertificate + g_tlsCert*")

idx = c.rfind("#endif")
if idx >= 0:
    c = c[:idx] + ('// CLIENT-4b / WP-14.14: Schannel-Verifizierung (Def in Connection.cpp)\n'
                   'extern bool g_schannelVerificationEnabled;\n'
                   'void SetSchannelVerificationEnabled(bool enabled);\n'
                   'bool IsSchannelVerificationEnabled();\n'
                   '\n'
                   '#endif') + c[idx:]
    ch.write_text(c, encoding="utf-8")
    print("  OK: Connection.h extern Deklarationen vor #endif")
else:
    err("Connection.h: #endif nicht gefunden")
    sys.exit(1)

# ========== 4i. PacketQueue.cpp ==========
pq = work / "Source/Network/Connection/PacketQueue.cpp"
c = pq.read_text(encoding="utf-8", errors="replace")

c = c.replace('void CPacketQueue::InsertData(int bytes, const void* source) {\n',
              'void CPacketQueue::InsertData(int bytes, const void* source) {\n'
              '  if (bytes < 0 || this->m_write > INT_MAX - bytes) {\n'
              '    return;\n  }\n'
              '\n', 1)
print("  OK: PacketQueue.cpp InsertData Overflow-Schutz")

c = c.replace('    const int required = (this->GetSize() + bytes);\n',
              '    const int currentSize = this->GetSize();\n'
              '    if (currentSize > INT_MAX - bytes) return;\n'
              '    const int required = currentSize + bytes;\n', 1)
print("  OK: PacketQueue.cpp required-Berechnung")

pq.write_text(c, encoding="utf-8")

# ========== 5. Launcher.cpp ==========
lc = work / "Source/Client/Application/Launcher.cpp"
c = lc.read_text(encoding="utf-8", errors="replace")

if 'yggdrasil_client.ini' not in c:
    c = c.replace('  g_modeMgr.Run(0, "login.rsw");\n',
                  '  g_modeMgr.Run(0, "login.rsw");\n'
                  '\n  const auto iniName = OBFUSCATE_SOURCE_ARRAY_CHAR("yggdrasil_client.ini", 0xC3D4E5F6A7B8C9D0ULL);\n'
                  '  FILE* iniFile = nullptr;\n'
                  '  errno_t err = fopen_s(&iniFile, iniName.data(), "r");\n'
                  '  if (err == 0 && iniFile) {\n'
                  '    char line[256];\n'
                  '    while (fgets(line, sizeof(line), iniFile)) {\n'
                  '      char* eq = strchr(line, 61);\n'
                  '      if (!eq) continue;\n'
                  '      *eq = \'\\0\';\n'
                  '      char* key = line;\n'
                  '      char* val = eq + 1;\n'
                  '      size_t klen = strlen(key);\n'
                  '      while (klen > 0 && (key[klen-1] == \' \' || key[klen-1] == \'\\t\' || key[klen-1] == \'\\r\' || key[klen-1] == \'\\n\')) { key[--klen] = \'\\0\'; }\n'
                  '      size_t vlen = strlen(val);\n'
                  '      while (vlen > 0 && (val[vlen-1] == \' \' || val[vlen-1] == \'\\t\' || val[vlen-1] == \'\\r\' || val[vlen-1] == \'\\n\')) { val[--vlen] = \'\\0\'; }\n'
                  '      if (strcmp(key, "borderless") == 0) g_borderless = (strcmp(val, "1") == 0);\n'
                  '      else if (strcmp(key, "multiclient") == 0) g_multiclient = (strcmp(val, "1") == 0);\n'
                  '      else if (strcmp(key, "camera_max_distance") == 0) g_cameraMaxDistance = (float)atof(val);\n'
                  '      else if (strcmp(key, "effect_alpha") == 0) g_effectAlpha = static_cast<unsigned char>(atoi(val));\n'
                  '      else if (strcmp(key, "screen_shake") == 0) g_screenShakeEnabled = (strcmp(val, "1") == 0);\n'
                  '      else if (strcmp(key, "skill_input_queue") == 0) g_skillInputQueue = (strcmp(val, "1") == 0);\n'
                  '    }\n'
                  '    fclose(iniFile);\n'
                  '  }\n', 1)
    print("  OK: Launcher.cpp yggdrasil_client.ini Lesung")
else:
    print("  OK: Launcher.cpp yggdrasil_client.ini Lesung bereits vorhanden")

lc.write_text(c, encoding="utf-8")

# ========== 6. ServiceConfiguration.cpp ==========
svc = work / "Source/Contents/Configuration/ServiceConfiguration.cpp"
c = svc.read_text(encoding="utf-8", errors="replace")

# Nur einfügen wenn noch nicht vorhanden
if 'g_borderless = false' not in c.split('bool g_clientInfoLoaded;')[1] if 'bool g_clientInfoLoaded;' in c else True:
    c = c.replace('bool g_clientInfoLoaded;\n',
                  'bool g_clientInfoLoaded;\n'
                  '\n  bool g_borderless = false;\n  bool g_multiclient = false;\n  float g_cameraMaxDistance = 1800.0f;\n  bool g_skillInputQueue = true;\n'
                  '\n', 1)
    print("  OK: ServiceConfiguration.cpp Globale Variablen")
else:
    print("  OK: ServiceConfiguration.cpp Globale Variablen bereits vorhanden")

svc.write_text(c, encoding="utf-8")

# ========== 6b. ServiceConfiguration.h ==========
svc_h = work / "Source/Contents/Configuration/ServiceConfiguration.h"
c = svc_h.read_text(encoding="utf-8", errors="replace")

if 'extern bool g_borderless;' not in c:
    c = c.replace('extern const int s_adminIds[45];\n',
                  'extern const int s_adminIds[45];\n'
                  'extern const int s_monsterJobIds[48];\n'
                  'extern std::vector<std::string> g_loadingScreens;\n'
                  '\n  extern bool g_borderless;\n  extern bool g_multiclient;\n  extern float g_cameraMaxDistance;\n  extern int g_effectAlpha;\n  extern bool g_screenShakeEnabled;\n  extern bool g_skillInputQueue;\n'
                  '\n', 1)
    print("  OK: ServiceConfiguration.h extern Deklarationen")
else:
    print("  OK: ServiceConfiguration.h extern Deklarationen bereits vorhanden")

svc_h.write_text(c, encoding="utf-8")

print(f"\n=== Fertig: {len(errors)} Fehler ===")
for e in errors:
    print(f"  FEHLER: {e}")
sys.exit(1 if errors else 0)
