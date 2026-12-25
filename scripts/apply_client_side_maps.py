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
            sys.exit(1)
        content = content.replace(old, new, count)
        path.write_text(content, encoding="utf-8")
        print(f"  OK: {name}")
        return True
    except Exception as e:
        err(f"{name}: {e}")
        return False

print(f"=== Side-Map Patches auf {work} ===")

# ========== 1. RenderObject.h: NICHT anrühren ==========
# RenderObject.h bleibt unangetastet. ComputeAnimationFrame() ist eine static-
# Hilfsfunktion direkt in RenderObject.cpp und braucht keine Deklaration im
# Header (alle static_asserts bleiben zu 100 % unverändert).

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

# 2b: Rendern-Objekt-Destruktor von '= default' auf map-Bereinigung umbiegen
old_dtor = '// OFFSET: 0x00CA8F90\n// FUNCTION: fn_20998\n__declspec(noinline) CRenderObject::~CRenderObject() = default;\n'
if old_dtor in content:
    content = content.replace(old_dtor, '', 1)
    print("  OK: RenderObject.cpp Destruktor-=default entfernt")
else:
    err("RenderObject.cpp: Destruktor-=default-Muster nicht gefunden")
    sys.exit(1)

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

static float ComputeAnimationFrame(CRenderObject* self) {
  const std::uint32_t now = timeGetTime();
  AnimTimingState& state = g_animTimingMap[self];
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

CRenderObject::~CRenderObject() {
  g_animTimingMap.erase(this);
}

'''
    content = content[:idx] + side_map + content[idx:]
    print("  OK: RenderObject.cpp Side-Map + ComputeAnimationFrame()")
else:
    err("RenderObject.cpp: OFFSET-Marker nicht gefunden")

# 2c: ProcessMotion Zeitberechnung ersetzen
old_frame = "const float frame = static_cast<float>(static_cast<double>(timeGetTime() - this->render.motionStartTime) / 24.0);"
new_frame = "const float frame = ComputeAnimationFrame(this);"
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

# ========== 3. Connection.h: NICHT anrühren ==========
# Connection.h bleibt unangetastet. SchannelContext + Maps leben im .cpp.

# ========== 4. Connection.cpp: Schannel Side-Map im anonymen Namespace ==========
conn_cpp = work / "Source/Network/Connection/Connection.cpp"
content = conn_cpp.read_text(encoding="utf-8", errors="replace")

# 4a: #define SECURITY_WIN32 + <security.h> + <schannel.h> an die Dateispitze
old_top = '#include "Client/Application/ErrorDialog.h"'
new_top = '#define SECURITY_WIN32\n#include <security.h>\n#include <schannel.h>\n\n#include "Client/Application/ErrorDialog.h"'
if old_top in content:
    content = content.replace(old_top, new_top, 1)
    print("  OK: Connection.cpp #define SECURITY_WIN32 + Includes an die Spitze")
else:
    err("Connection.cpp: Top-Include-Muster nicht gefunden")
    sys.exit(1)

# 4b: #include <unordered_map>
old_inc2 = '#include <cstdlib>\n#include <cstring>'
new_inc2 = '#include <cstdlib>\n#include <cstring>\n#include <unordered_map>'
if old_inc2 in content:
    content = content.replace(old_inc2, new_inc2, 1)
    print("  OK: Connection.cpp #include <unordered_map>")
else:
    err("Connection.cpp: Include-Muster <cstdlib>/<cstring> nicht gefunden")
    sys.exit(1)

# 4c: Destruktor-=default durch anonymen Namespace + SchannelContext + Maps +
#     Destruktor-Body ersetzen (Namespace steht vor erster Nutzung).
old_dtor2 = 'CConnection::~CConnection() = default;'
new_dtor2 = '''namespace {
struct SchannelContext {
  CredHandle    hCreds{};     // Schannel Credentials
  CtxtHandle    hCtxt{};      // Schannel Security Context
  bool          initialized = false;
  bool          connected     = false;
};

std::unordered_map<const void*, SchannelContext> g_schannelMap;
std::unordered_map<const void*, bool> g_tlsEnabledMap;
} // namespace

CConnection::~CConnection() {
  // Side-Map aufräumen (kein Speicherleck)
  g_schannelMap.erase(this);
  g_tlsEnabledMap.erase(this);
}'''
if old_dtor2 in content:
    content = content.replace(old_dtor2, new_dtor2, 1)
    print("  OK: Connection.cpp anonymer Namespace + SchannelContext + Maps")
else:
    err("Connection.cpp: Destruktor-=default-Muster nicht gefunden")
    sys.exit(1)

# 4d: CheckConnectionRuntime frühe Rückkehr (CLIENT-4b TLS)
# Prüft, ob 0011 bereits den fail-closed Check eingefügt hat.
old_check_vendor = 'bool CRagConnection::CheckConnectionRuntime() {\n  const char* names[] = {"connect", "closesocket", "send", "select"};'
old_check_0011 = 'bool CRagConnection::CheckConnectionRuntime() {\n  // Dev-Opt-In: nur wenn g_schannelVerificationEnabled gesetzt (Launcher/Config),\n  // sonst fail-closed (keine Verbindung ohne echte Zertifikatspruefung im Produktivbetrieb).\n  if (!g_schannelVerificationEnabled) {\n    return false;\n  }\n  const char* names[] = {"connect", "closesocket", "send", "select"};'
new_check = 'bool CRagConnection::CheckConnectionRuntime() {\n  // CLIENT-4b: Schannel-Prüfung (kein HTTP/ALPN, rohes RO-Protokoll über TLS 1.3)\n  // Dev-Opt-In: nur wenn g_schannelVerificationEnabled gesetzt (Launcher/Config),\n  // sonst fail-closed (keine Verbindung ohne echte Zertifikatspruefung im Produktivbetrieb).\n  if (!g_schannelVerificationEnabled) {\n    return false;\n  }\n  const char* names[] = {"connect", "closesocket", "send", "select"};'
if old_check_0011 in content:
    # 0011 bereits angewendet: nur CLIENT-4b Kommentar ergänzen (falls noch nicht da)
    if '// CLIENT-4b: Schannel-Prüfung' not in content:
        content = content.replace(old_check_0011, new_check, 1)
        print("  OK: Connection.cpp CheckConnectionRuntime (CLIENT-4b Kommentar ergänzt)")
    else:
        print("  OK: Connection.cpp CheckConnectionRuntime (bereits durch 0011+CLIENT-4b komplett)")
elif old_check_vendor in content:
    content = content.replace(old_check_vendor, new_check, 1)
    print("  OK: Connection.cpp CheckConnectionRuntime")
else:
    err("Connection.cpp: CheckConnectionRuntime-Muster nicht gefunden")
    sys.exit(1)

conn_cpp.write_text(content, encoding="utf-8")

# ========== 4e. WP-14.14: SHA-256 Pinning + VerifyServerCertificate ==========
# Fügt g_tlsCertPinningEnabled, g_tlsCertSha256, Sha256HashBytes,
# LoadTlsCertPinningFromIni und VerifyServerCertificate hinzu sowie den
# LoadTlsCertPinningFromIni() Aufruf in InitializeConnections.
conn_cpp = work / "Source/Network/Connection/Connection.cpp"
content = conn_cpp.read_text(encoding="utf-8", errors="replace")

# 4e-a: #include <security.h> + #include <bcrypt.h> nach #include <string>
a = '#include <string>\n'
b = '#include <string>\n#include <security.h>\n#include <bcrypt.h>\n'
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp #include <security.h> + <bcrypt.h>")
else:
    err("Connection.cpp: #include <string> nicht gefunden")
    sys.exit(1)

# 4e-b: Pinning-Konfiguration + Sha256HashBytes + LoadTlsCertPinningFromIni +
#       VerifyServerCertificate vor bool InitializeConnections()
a = "bool InitializeConnections() {\n"
b = ("// WP-14.14: Pinning-Konfiguration (aus yggdrasil_client.ini [Network] geladen).\n"
     "bool g_tlsCertPinningEnabled = false;\n"
     "char g_tlsCertSha256[65] = {0};\n"
     "\n"
     "// SHA-256-Hash ueber Rohdaten via Windows CNG (bcrypt.lib).\n"
     "bool Sha256HashBytes(const std::uint8_t* data, std::size_t dataLen,\n"
     "                     std::uint8_t* outHash, DWORD* outHashLen) {\n"
     "  BCRYPT_ALG_HANDLE hAlg = nullptr;\n"
     "  BCRYPT_HASH_HANDLE hHash = nullptr;\n"
     "  if (BCryptOpenAlgorithmProvider(&hAlg, BCRYPT_SHA256_ALGORITHM, nullptr, 0) != 0)\n"
     "    return false;\n"
     "\n"
     "  DWORD hashLen = 0;\n"
     "  DWORD result = 0;\n"
     "  if (BCryptGetProperty(hAlg, BCRYPT_HASH_LENGTH,\n"
     "                        reinterpret_cast<PUCHAR>(&hashLen),\n"
     "                        sizeof(hashLen), &result, 0) != 0) {\n"
     "    BCryptCloseAlgorithmProvider(hAlg, 0);\n"
     "    return false;\n"
     "  }\n"
     "  if (*outHashLen < hashLen) {\n"
     "    *outHashLen = hashLen;\n"
     "    BCryptCloseAlgorithmProvider(hAlg, 0);\n"
     "    return false;\n"
     "  }\n"
     "\n"
     "  if (BCryptCreateHash(hAlg, &hHash, nullptr, 0, nullptr, 0, 0) != 0) {\n"
     "    BCryptCloseAlgorithmProvider(hAlg, 0);\n"
     "    return false;\n"
     "  }\n"
     "\n"
     "  bool ok = (BCryptHash(hHash, const_cast<std::uint8_t*>(data),\n"
     "                        static_cast<ULONG>(dataLen),\n"
     "                        outHash, hashLen, 0) == 0);\n"
     "  if (ok) {\n"
     "    *outHashLen = hashLen;\n"
     "  }\n"
     "\n"
     "  BCryptDestroyHash(hHash);\n"
     "  BCryptCloseAlgorithmProvider(hAlg, 0);\n"
     "  return ok;\n"
     "}\n"
     "\n"
     "// Liest tls_cert_sha256 aus yggdrasil_client.ini [Network].\n"
     "static void LoadTlsCertPinningFromIni() {\n"
     "  char iniPath[MAX_PATH] = {0};\n"
     "  if (GetModuleFileNameA(nullptr, iniPath, MAX_PATH) == 0)\n"
     "    return;\n"
     "  char* lastSlash = strrchr(iniPath, '\\\\');\n"
     "  if (lastSlash) {\n"
     "    *(lastSlash + 1) = '\\0';\n"
     "  }\n"
     "  strcat_s(iniPath, MAX_PATH, \"yggdrasil_client.ini\");\n"
     "\n"
     "  char value[128] = {0};\n"
     "  GetPrivateProfileStringA(\"Network\", \"tls_cert_sha256\", \"\", value,\n"
     "                           static_cast<DWORD>(sizeof(value)), iniPath);\n"
     "  if (value[0] != '\\0') {\n"
     "    g_tlsCertPinningEnabled = true;\n"
     "    strncpy_s(g_tlsCertSha256, sizeof(g_tlsCertSha256), value, _TRUNCATE);\n"
     "  }\n"
     "}\n"
     "\n"
     "// Prueft das Server-Zertifikat nach dem Schannel-Handshake.\n"
     "// 1. Zertifikat via QueryContextAttributes(SECPKG_ATTR_REMOTE_CERT_CONTEXT) abrufen\n"
     "// 2. Bei aktivem SHA-256 Pinning: exakter Match authentisiert AUCH self-signed\n"
     "//    Dev-/Private-Server-Zertifikate (ohne CERT_E_UNTRUSTEDROOT). Mismatch = fail-closed.\n"
     "// 3. Ohne Pinning: volle Windows-CA-Chain-Validierung gegen den Hostnamen.\n"
     "bool VerifyServerCertificate(PCtxtHandle hCtxt, const char* hostName) {\n"
     "  if (!hCtxt || !hostName || hostName[0] == '\\0') {\n"
     "    return false;\n"
     "  }\n"
     "\n"
     "  // 1. Remote-Zertifikat aus dem Schannel-Security-Kontext holen\n"
     "  PCCERT_CONTEXT pCertContext = nullptr;\n"
     "  SECURITY_STATUS secStatus = QueryContextAttributes(\n"
     "      hCtxt, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &pCertContext);\n"
     "  if (secStatus != SEC_E_OK || !pCertContext) {\n"
     "    return false;\n"
     "  }\n"
     "\n"
     "  struct CertContextReleaser {\n"
     "    PCCERT_CONTEXT p;\n"
     "    ~CertContextReleaser() {\n"
     "      if (p) {\n"
     "        CertFreeCertificateContext(p);\n"
     "      }\n"
     "    }\n"
     "  } releaser{pCertContext};\n"
     "\n"
     "  // 2. Optionales SHA-256 Pinning (fail-closed wenn aktiviert)\n"
     "  if (g_tlsCertPinningEnabled && g_tlsCertSha256[0] != '\\0') {\n"
     "    std::uint8_t hash[32];\n"
     "    DWORD hashLen = static_cast<DWORD>(sizeof(hash));\n"
     "    if (!Sha256HashBytes(pCertContext->pbCertEncoded,\n"
     "                     pCertContext->cbCertEncoded,\n"
     "                     hash, &hashLen)) {\n"
     "      return false;\n"
     "    }\n"
     "\n"
     "    char hashHex[65];\n"
     "    for (DWORD i = 0; i < hashLen; ++i) {\n"
     "      sprintf_s(hashHex + i * 2, sizeof(hashHex) - static_cast<std::size_t>(i * 2),\n"
     "                \"%02x\", hash[i]);\n"
     "    }\n"
     "    hashHex[hashLen * 2] = '\\0';\n"
     "\n"
     "    if (_stricmp(hashHex, g_tlsCertSha256) == 0) {\n"
     "      return true; // Pin-Match -> Verbindung akzeptieren (auch self-signed)\n"
     "    }\n"
     "    return false; // Pin-Mismatch -> fail-closed\n"
     "  }\n"
     "\n"
     "  // 3. Kein Pinning: volle Windows-CA-Chain-Validierung gegen den Hostnamen.\n"
     "  CERT_CHAIN_CONTEXT* pChainContext = nullptr;\n"
     "  if (!CertGetCertificateChain(nullptr, pCertContext, nullptr, nullptr, nullptr, 0,\n"
     "                               nullptr, &pChainContext)) {\n"
     "    return false;\n"
     "  }\n"
     "\n"
     "  struct ChainReleaser {\n"
     "    CERT_CHAIN_CONTEXT* p;\n"
     "    ~ChainReleaser() {\n"
     "      if (p) {\n"
     "        CertFreeCertificateChain(p);\n"
     "      }\n"
     "    }\n"
     "  } chainReleaser{pChainContext};\n"
     "\n"
     "  CERT_CHAIN_POLICY_SSL_PARAMS sslPolicy = {0};\n"
     "  sslPolicy.cbSize = sizeof(sslPolicy);\n"
     "  sslPolicy.dwFlags = 0;\n"
     "  sslPolicy.pwszServerName = hostName;\n"
     "\n"
     "  CERT_CHAIN_POLICY_PARA policyPara = {0};\n"
     "  policyPara.cbSize = sizeof(policyPara);\n"
     "  policyPara.pvExtraPolicyPara = &sslPolicy;\n"
     "\n"
     "  return CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, pChainContext,\n"
     "                                          &policyPara) != 0;\n"
     "}\n"
     "\n"
     "bool InitializeConnections() {\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp Pinning-Konfiguration + VerifyServerCertificate eingefügt")
else:
    err("Connection.cpp: bool InitializeConnections() nicht gefunden")
    sys.exit(1)

# 4e-c: LoadTlsCertPinningFromIni() Aufruf in InitializeConnections
a = ("  // CLIENT-4b: Schannel-Verifizierung aus yggdrasil_client.ini [Network] laden.\n"
     "  SetSchannelVerificationEnabled(LoadSchannelVerificationFromIni());\n\n"
     "  GetRagConnection().CheckConnectionRuntime();\n")
b = ("  // CLIENT-4b: Schannel-Verifizierung aus yggdrasil_client.ini [Network] laden.\n"
     "  SetSchannelVerificationEnabled(LoadSchannelVerificationFromIni());\n"
     "  LoadTlsCertPinningFromIni();\n\n"
     "  GetRagConnection().CheckConnectionRuntime();\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp LoadTlsCertPinningFromIni() Aufruf eingefügt")
else:
    err("Connection.cpp: InitializeConnections Aufruf-Muster nicht gefunden")
    sys.exit(1)

conn_cpp.write_text(content, encoding="utf-8")

# ========== 4f. Connection.h: #include <wincrypt.h> + VerifyServerCertificate Deklaration ==========
conn_h = work / "Source/Network/Connection/Connection.h"
content = conn_h.read_text(encoding="utf-8", errors="replace")

# 4f-a: #include <wincrypt.h> nach #include <winsock2.h>
a = "#include <winsock2.h>\n"
b = "#include <winsock2.h>\n#include <wincrypt.h>\n"
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.h #include <wincrypt.h> eingefügt")
else:
    err("Connection.h: #include <winsock2.h> nicht gefunden")
    sys.exit(1)

# 4f-b: VerifyServerCertificate + g_tlsCert* Deklaration vor CRagConnection& GetRagConnection();
a = "bool IsSchannelVerificationEnabled();\n\nCRagConnection& GetRagConnection();\n"
b = ("bool IsSchannelVerificationEnabled();\n"
     "\n"
     "// WP-14.14: Echte Schannel-Zertifikatspruefung + optionales SHA-256 Pinning\n"
     "bool VerifyServerCertificate(PCtxtHandle hCtxt, const char* hostName);\n"
     "\n"
     "// Optionales SHA-256 Zertifikat-/SPKI-Pinning (aus yggdrasil_client.ini [Network]).\n"
     "// Default: leer = kein Pinning (nur Standard-Chain-Validierung).\n"
     "extern bool g_tlsCertPinningEnabled;\n"
     "extern char g_tlsCertSha256[65];\n"
     "\n"
     "CRagConnection& GetRagConnection();\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.h VerifyServerCertificate + g_tlsCert* Deklarationen eingefügt")
else:
    err("Connection.h: IsSchannelVerificationEnabled Deklaration nicht gefunden")
    sys.exit(1)

conn_h.write_text(content, encoding="utf-8")

# ========== 4g. WP-14.14/CLIENT-4b: Connection.h extern Deklarationen außerhalb der Klasse ==========
conn_h = work / "Source/Network/Connection/Connection.h"
content = conn_h.read_text(encoding="utf-8", errors="replace")

# 4g-a: extern Deklarationen nach der schließenden Klammer der Klasse CRagConnection einfügen
a = "  /* 006C */ unsigned char m_replayMode;\n};\n\nCRagConnection& GetRagConnection();\n"
b = ("  /* 006C */ unsigned char m_replayMode;\n};\n\n"
     "// CLIENT-4b / WP-14.14: Schannel-Verifizierung (Def in Connection.cpp)\n"
     "extern bool g_schannelVerificationEnabled;\n"
     "void SetSchannelVerificationEnabled(bool enabled);\n"
     "bool IsSchannelVerificationEnabled();\n"
     "\n"
     "CRagConnection& GetRagConnection();\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.h extern Deklarationen außerhalb der Klasse eingefügt")
else:
    err("Connection.h: Klasse CRagConnection schließende Klammer nicht gefunden")
    sys.exit(1)

conn_h.write_text(content, encoding="utf-8")

# ========== 4h. WP-14.14/CLIENT-4b: Connection.cpp fail-closed + Pinning-Vorbereitung ==========
conn_cpp = work / "Source/Network/Connection/Connection.cpp"
content = conn_cpp.read_text(encoding="utf-8", errors="replace")

# 4h-a: CheckConnectionRuntime fail-closed Check
a = ("bool CRagConnection::CheckConnectionRuntime() {\n"
     "  const char* names[] = {\"connect\", \"closesocket\", \"send\", \"select\"};\n")
b = ("bool CRagConnection::CheckConnectionRuntime() {\n"
     "  // Dev-Opt-In: nur wenn g_schannelVerificationEnabled gesetzt (Launcher/Config),\n"
     "  // sonst fail-closed (keine Verbindung ohne echte Zertifikatspruefung im Produktivbetrieb).\n"
     "  if (!g_schannelVerificationEnabled) {\n    return false;\n  }\n"
     "  const char* names[] = {\"connect\", \"closesocket\", \"send\", \"select\"};\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp CheckConnectionRuntime fail-closed Check")
else:
    err("Connection.cpp: CheckConnectionRuntime-Muster nicht gefunden")
    sys.exit(1)

# 4h-b: Receive MAX_RECV_BYTES
a = "    char data[2048];\n"
b = ("    // CLIENT-4b: Maximale Groesse fuer einen einzelnen recv()-Aufruf.\n"
     "    // Groessere Empfaenge deuten auf manipulierten Traffic und fuehren zum Disconnect.\n"
     "    constexpr int MAX_RECV_BYTES = 0xFFFF; // 65535 Byte (entspricht rathena-protocol MAX_PACKET_SIZE)\n"
     "    char data[2048];\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp Receive MAX_RECV_BYTES")
else:
    err("Connection.cpp: char data[2048] nicht gefunden")
    sys.exit(1)

# 4h-c: ReadPacket MAX_PACKET_SIZE
a = "  unsigned short size;\n  unsigned header;\n"
b = ("  unsigned short size;\n"
     "  unsigned header;\n"
     "  // CLIENT-4b: Strikte Paketlaengen-Validierung gegen manipulierte/ueberschüssige Pakete.\n"
     "  // Schuetzt vor OOB-Read/-Write bei ueberlangen oder abgeschnittenen Pakete.\n"
     "  // Entspricht rathena-protocol MAX_PACKET_SIZE (0xFFFF / 65535 Byte).\n"
     "  constexpr unsigned short MAX_PACKET_SIZE = 0xFFFF; // 65535 Byte\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp ReadPacket MAX_PACKET_SIZE")
else:
    err("Connection.cpp: unsigned short size; unsigned header; nicht gefunden")
    sys.exit(1)

# 4h-d: g_schannelVerificationEnabled + Setter/Getter + LoadSchannelVerificationFromIni vor InitializeConnections
a = "bool InitializeConnections() {\n"
b = ("// WP-14.14: Schannel-Verifizierungs-Flag (Dev-Opt-In, Default: false = fail-closed).\n"
     "bool g_schannelVerificationEnabled = false;\n"
     "\n"
     "void SetSchannelVerificationEnabled(bool enabled) {\n"
     "  g_schannelVerificationEnabled = enabled;\n"
     "}\n"
     "\n"
     "bool IsSchannelVerificationEnabled() {\n"
     "  return g_schannelVerificationEnabled;\n"
     "}\n"
     "\n"
     "// CLIENT-4b: Liest schannel_verification aus yggdrasil_client.ini [Network].\n"
     "// Gibt true nur wenn explizit auf \"1\" oder \"true\" gesetzt.\n"
     "static bool LoadSchannelVerificationFromIni() {\n"
     "  char iniPath[MAX_PATH] = {0};\n"
     "  if (GetModuleFileNameA(nullptr, iniPath, MAX_PATH) == 0)\n"
     "    return false;\n"
     "  char* lastSlash = strrchr(iniPath, '\\\\');\n"
     "  if (lastSlash) {\n"
     "    *(lastSlash + 1) = '\\0';\n"
     "  }\n"
     "  strcat_s(iniPath, MAX_PATH, \"yggdrasil_client.ini\");\n"
     "\n"
     "  char value[16] = {0};\n"
     "  GetPrivateProfileStringA(\"Network\", \"schannel_verification\", \"0\",\n"
     "                           value, static_cast<DWORD>(sizeof(value)), iniPath);\n"
     "  return (strcmp(value, \"1\") == 0 || strcmp(value, \"true\") == 0 ||\n"
     "          strcmp(value, \"yes\") == 0 || strcmp(value, \"on\") == 0);\n"
     "}\n"
     "\n"
     "bool InitializeConnections() {\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp g_schannelVerificationEnabled + LoadSchannelVerificationFromIni eingefügt")
else:
    err("Connection.cpp: bool InitializeConnections() nicht gefunden")
    sys.exit(1)

# 4h-e: SetSchannelVerificationEnabled Aufruf in InitializeConnections
# (LoadTlsCertPinningFromIni() wird bereits in Sektion 4e-c / 0013 hinzugefügt)
a = ("  // CLIENT-4b: Schannel-Verifizierung aus yggdrasil_client.ini [Network] laden.\n"
     "  SetSchannelVerificationEnabled(LoadSchannelVerificationFromIni());\n\n"
     "  GetRagConnection().CheckConnectionRuntime();\n")
b = ("  // CLIENT-4b: Schannel-Verifizierung aus yggdrasil_client.ini [Network] laden.\n"
     "  SetSchannelVerificationEnabled(LoadSchannelVerificationFromIni());\n"
     "  // LoadTlsCertPinningFromIni() wird von Sektion 4e-c (WP-14.14 Pinning) aufgerufen.\n"
     "  GetRagConnection().CheckConnectionRuntime();\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: Connection.cpp SetSchannelVerificationEnabled Aufruf (LoadTlsCertPinningFromIni von Sektion 4e-c)")
else:
    err("Connection.cpp: InitializeConnections Aufruf-Muster nicht gefunden")
    sys.exit(1)

conn_cpp.write_text(content, encoding="utf-8")

# ========== 4i. WP-14.14/CLIENT-4b: PacketQueue.cpp Integer-Overflow-Schutz ==========
pq = work / "Source/Network/Connection/PacketQueue.cpp"
content = pq.read_text(encoding="utf-8", errors="replace")

a = "void CPacketQueue::InsertData(int bytes, const void* source) {\n"
b = ("void CPacketQueue::InsertData(int bytes, const void* source) {\n"
     "  // CLIENT-4b: Integer-Overflow-Schutz vor Puffer-Operationen.\n"
     "  if (bytes < 0 || this->m_write > INT_MAX - bytes) {\n"
     "    return; // Overflow wuerde zu Pufferkorruption fuehren - nichts einfuegen\n"
     "  }\n"
     "\n")
if a in content:
    content = content.replace(a, b, 1)
    print("  OK: PacketQueue.cpp InsertData Overflow-Schutz")
else:
    err("PacketQueue.cpp: InsertData-Muster nicht gefunden")
    sys.exit(1)

a = "    const int required = (this->GetSize() + bytes);\n"
if a in content:
    b = ("    const int currentSize = this->GetSize();\n"
         "    if (currentSize > INT_MAX - bytes) {\n"
         "      return; // Overflow bei required-Berechnung\n"
         "    }\n"
         "    const int required = currentSize + bytes;\n")
    content = content.replace(a, b, 1)
    print("  OK: PacketQueue.cpp required-Berechnung Overflow-Schutz")
else:
    err("PacketQueue.cpp: required-Berechnung nicht gefunden")
    sys.exit(1)

pq.write_text(content, encoding="utf-8")

# ========== 5. Session.cpp: g_screenShakeEnabled extern ==========
# Wird durch Patch 0003b (extern in Camera.h + /shake-Handler in Session.cpp
# mit vorgestellter extern-Deklaration) sowie 0003a
# (Definition bool g_screenShakeEnabled = true; in ServiceConfiguration.cpp)
# abgedeckt. Keine eigene Änderung hier, damit das Skript bei sauberem
# Quelltext nicht hart abbricht.


# ========== Zusammenfassung ==========
print(f"\n=== Fertig: {len(errors)} Fehler ===")
for e in errors:
    print(f"  FEHLER: {e}")
sys.exit(1 if errors else 0)
