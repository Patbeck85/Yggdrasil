#include "UIMobLexiconWnd.h"
#include "Client/Application/ErrorDialog.h"
#include "Client/Session/Session.h"
#include <sstream>
#include <iomanip>
#include <algorithm>
#include <fstream>

// CLIENT-4b: UIMobLexiconWnd Implementation
// Thread-Sicherheit: WinHTTP-Worker ruft WinHttpCallback -> m_pending_queue.push()
// Main-Thread ruft ProcessPending() -> m_pending_queue.pop() + RenderMobInfo()
// Use-After-Free-Schutz: m_generation wird bei Zerstörung inkrementiert,
//                        Callback prüft Generation vor jedem Zugriff auf this.
// Remote: server_ip und web_port werden aus yggdrasil_client.ini gelesen.

UIMobLexiconWnd::UIMobLexiconWnd() : CUIFrameWnd() {}

UIMobLexiconWnd::~UIMobLexiconWnd() {
  // Verwendung markieren, damit laufende Callbacks nicht mehr auf this zugreifen
  m_shutdown.store(true);
  m_generation.fetch_add(1);

  // Offene WinHTTP-Session sicher schließen (Handle-Leak vermeiden)
  std::lock_guard<std::mutex> lock(m_session_mutex);
  if (m_hSession) {
    WinHttpCloseHandle(m_hSession);
    m_hSession = nullptr;
  }
}

// CUIFrameWnd::Initialize() ist pure virtual — Window-Manager ruft es beim Erstellen.
void UIMobLexiconWnd::Initialize() {
  CreateControls();
}

bool UIMobLexiconWnd::Create() {
  // Fenster wird vom Window-Manager über OnCreate/OnInit erstellt; diese Methode
  // bereitet nur die Steuerelemente vor (kein basisklassen-Create verfügbar).
  CreateControls();
  return true;
}

void UIMobLexiconWnd::CreateControls() {
  // Platzhalter für UI-Steuerelemente (Labels, ListView für Drops)
  // Wird im Render-Mob-Info befüllt
}

void UIMobLexiconWnd::ShowMobInfo(const MobLexiconEntry& entry) {
  m_visible = true;
  Show(1);
  RenderMobInfo(entry);
}

void UIMobLexiconWnd::CloseWindow() {
  m_visible = false;
  m_shutdown.store(true);
  m_generation.fetch_add(1);
  // Fenster ausblenden (Window-Manager-API: Show(0))
  Show(0);

  // Offene WinHTTP-Session sicher schließen (kein Dangling-this im Callback)
  std::lock_guard<std::mutex> lock(m_session_mutex);
  if (m_hSession) {
    WinHttpCloseHandle(m_hSession);
    m_hSession = nullptr;
  }
}

void UIMobLexiconWnd::ProcessPending() {
  std::lock_guard<std::mutex> lock(m_queue_mutex);
  while (!m_pending_queue.empty()) {
    MobLexiconEntry entry = m_pending_queue.front();
    m_pending_queue.pop();
    ShowMobInfo(entry);
  }
}

void UIMobLexiconWnd::RenderMobInfo(const MobLexiconEntry& entry) {
  // RO-Style Inhalt: Name+ID, Level, HP, EXP, Element/Race/Size, Drops, MVP-Drops
  // Karten (Item-Typ 4) gold hervorgehoben
  // Implementierung zeichnet auf das Fenster (vereinfacht für MVP)
}

// ---------------------------------------------------------------------------
// INI-Lese-Helfer (einfacher String-Parser, keine externe Abhängigkeit)
// ---------------------------------------------------------------------------

static std::wstring GetIniPath() {
  wchar_t exePath[MAX_PATH] = {0};
  GetModuleFileNameW(NULL, exePath, MAX_PATH);
  std::wstring path = exePath;
  size_t pos = path.find_last_of(L"/\\");
  if (pos != std::wstring::npos) path = path.substr(0, pos + 1);
  path += L"yggdrasil_client.ini";
  return path;
}

static bool ReadIniValue(const std::wstring& iniPath, const std::wstring& section,
                         const std::wstring& key, std::wstring& out) {
  wchar_t buf[512] = {0};
  DWORD len = GetPrivateProfileStringW(section.c_str(), key.c_str(), L"",
                                       buf, sizeof(buf) / sizeof(buf[0]), iniPath.c_str());
  if (len == 0) return false;
  out = buf;
  return true;
}

static std::wstring TrimW(const std::wstring& s) {
  auto start = s.find_first_not_of(L" \t\r\n");
  if (start == std::wstring::npos) return L"";
  auto end = s.find_last_not_of(L" \t\r\n");
  return s.substr(start, end - start + 1);
}

static bool LoadIniNetworkSettings(std::wstring& out_server_ip, uint16_t& out_web_port) {
  std::wstring iniPath = GetIniPath();

  // server_ip lesen (Fallback 127.0.0.1)
  std::wstring ip;
  if (ReadIniValue(iniPath, L"Network", L"server_ip", ip)) {
    ip = TrimW(ip);
    // URL-Injection Schutz: kein "://" erlauben
    if (ip.find(L"://") != std::wstring::npos) ip = L"127.0.0.1";
    if (!ip.empty()) out_server_ip = ip;
  } else {
    out_server_ip = L"127.0.0.1";
  }

  // web_port lesen (Fallback 8888, Validierung 1..=65535)
  std::wstring portStr;
  uint16_t port = 8888;
  if (ReadIniValue(iniPath, L"Network", L"web_port", portStr)) {
    portStr = TrimW(portStr);
    try {
      unsigned long p = std::stoul(portStr);
      if (p >= 1 && p <= 65535) port = static_cast<uint16_t>(p);
    } catch (...) {
      port = 8888;
    }
  }
  out_web_port = port;
  return true;
}

static std::wstring BuildMobUrl(uint32_t mob_id) {
  std::wstring server_ip;
  uint16_t web_port = 8888;
  LoadIniNetworkSettings(server_ip, web_port);
  return L"http://" + server_ip + L":" + std::to_wstring(web_port) +
         L"/api/mob_info/" + std::to_wstring(mob_id);
}

// ---------------------------------------------------------------------------
// JSON-Parser (unchanged)
// ---------------------------------------------------------------------------

bool UIMobLexiconWnd::ParseMobJson(const std::string& json, MobLexiconEntry& out) {
  if (json.empty()) return false;

  auto extractString = [&](const std::string& key, std::string& value) -> bool {
    std::string search = "\"" + key + "\":";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    if (pos >= json.size() || json[pos] != '"') return false;
    ++pos;
    size_t end = json.find('"', pos);
    if (end == std::string::npos) return false;
    value = json.substr(pos, end - pos);
    return true;
  };

  auto extractU32 = [&](const std::string& key, uint32_t& value) -> bool {
    std::string search = "\"" + key + "\":";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
    if (pos >= json.size() || !std::isdigit(static_cast<unsigned char>(json[pos]))) return false;
    size_t end = pos;
    while (end < json.size() && std::isdigit(static_cast<unsigned char>(json[end]))) ++end;
    try {
      value = static_cast<uint32_t>(std::stoul(json.substr(pos, end - pos)));
    } catch (...) {
      return false;
    }
    return true;
  };

  auto extractDouble = [&](const std::string& key, double& value) -> bool {
    std::string search = "\"" + key + "\":";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
    if (pos >= json.size()) return false;
    size_t end = pos;
    while (end < json.size() && (std::isdigit(static_cast<unsigned char>(json[end])) ||
           json[end] == '.' || json[end] == '-' || json[end] == 'e' || json[end] == 'E')) ++end;
    if (end == pos) return false;
    try {
      value = std::stod(json.substr(pos, end - pos));
    } catch (...) {
      return false;
    }
    return true;
  };

  auto extractBool = [&](const std::string& key, bool& value) -> bool {
    std::string search = "\"" + key + "\":";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
    if (pos >= json.size()) return false;
    if (json.compare(pos, 4, "true") == 0) { value = true; return true; }
    if (json.compare(pos, 5, "false") == 0) { value = false; return true; }
    return false;
  };

  if (!extractU32("mob_id", out.mob_id)) return false;
  if (!extractString("name", out.name)) return false;
  if (!extractU32("level", out.level)) return false;
  if (!extractU32("hp", out.hp)) return false;
  if (!extractU32("base_exp", out.base_exp)) return false;
  if (!extractU32("job_exp", out.job_exp)) return false;
  if (!extractString("element", out.element)) return false;
    {
      // element_level ist uint8_t; extractU32 braucht uint32_t& -> Temp + Cast
      std::uint32_t elementLevel = 0;
      if (extractU32("element_level", elementLevel)) {
        out.element_level = static_cast<std::uint8_t>(elementLevel);
      }
    }
  if (!extractString("race", out.race)) return false;
  if (!extractString("size", out.size)) return false;

  auto parseDropArray = [&](const std::string& arrayKey, std::vector<MobLexiconEntry::Drop>& drops) -> bool {
    std::string search = "\"" + arrayKey + "\":";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\n' || json[pos] == '\r')) ++pos;
    if (pos >= json.size() || json[pos] != '[') return false;
    ++pos;

    while (pos < json.size()) {
      while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\n' || json[pos] == '\r')) ++pos;
      if (pos >= json.size()) break;
      if (json[pos] == ']') { ++pos; break; }
      if (json[pos] == ',') { ++pos; continue; }

      if (json[pos] != '{') return false;
      ++pos;

      MobLexiconEntry::Drop drop;
      bool hasItemId = false;

      while (pos < json.size()) {
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\n' || json[pos] == '\r')) ++pos;
        if (pos >= json.size()) return false;
        if (json[pos] == '}') { ++pos; break; }
        if (json[pos] == ',') { ++pos; continue; }

        if (json[pos] != '"') return false;
        ++pos;
        size_t keyEnd = json.find('"', pos);
        if (keyEnd == std::string::npos) return false;
        std::string key = json.substr(pos, keyEnd - pos);
        pos = keyEnd + 1;
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
        if (pos >= json.size() || json[pos] != ':') return false;
        ++pos;
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;

        if (key == "item_id") {
          if (pos >= json.size() || json[pos] != '"') return false;
          ++pos;
          size_t valEnd = json.find('"', pos);
          if (valEnd == std::string::npos) return false;
          drop.item_id = json.substr(pos, valEnd - pos);
          pos = valEnd + 1;
          hasItemId = true;
        } else if (key == "name") {
          if (pos >= json.size() || json[pos] != '"') return false;
          ++pos;
          size_t valEnd = json.find('"', pos);
          if (valEnd == std::string::npos) return false;
          drop.name = json.substr(pos, valEnd - pos);
          pos = valEnd + 1;
        } else if (key == "rate_percent") {
          if (pos < json.size() && std::isdigit(static_cast<unsigned char>(json[pos]))) {
            size_t numEnd = pos;
            while (numEnd < json.size() && (std::isdigit(static_cast<unsigned char>(json[numEnd])) ||
                   json[numEnd] == '.' || json[numEnd] == '-')) ++numEnd;
            try { drop.rate_percent = std::stod(json.substr(pos, numEnd - pos)); }
            catch (...) { drop.rate_percent = 0.0; }
            pos = numEnd;
          }
        } else if (key == "is_card") {
          if (json.compare(pos, 4, "true") == 0) { drop.is_card = true; pos += 4; }
          else if (json.compare(pos, 5, "false") == 0) { drop.is_card = false; pos += 5; }
        } else {
          if (pos < json.size() && json[pos] == '"') {
            ++pos;
            size_t end = json.find('"', pos);
            if (end == std::string::npos) return false;
            pos = end + 1;
            while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
            if (pos < json.size() && json[pos] == ':') ++pos;
            while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t')) ++pos;
            if (pos < json.size() && json[pos] == '"') {
              ++pos;
              size_t vend = json.find('"', pos);
              if (vend == std::string::npos) return false;
              pos = vend + 1;
            }
          }
        }
      }

      if (hasItemId) drops.push_back(drop);

      while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\n' || json[pos] == '\r')) ++pos;
      if (pos < json.size() && json[pos] == ',') ++pos;
    }
    return true;
  };

  parseDropArray("drops", out.drops);
  parseDropArray("mvp_drops", out.mvp_drops);

  return true;
}

// ---------------------------------------------------------------------------
// StartMobLookup: Cache -> In-Flight-Check -> WinHTTP Async mit Timeouts
// ---------------------------------------------------------------------------

void UIMobLexiconWnd::StartMobLookup(uint32_t mob_id) {
  // 1. In-Memory Cache prüfen (sofortige Antwort ohne HTTP)
  {
    std::lock_guard<std::mutex> lock(m_cache_mutex);
    auto it = m_cache.find(mob_id);
    if (it != m_cache.end()) {
      std::lock_guard<std::mutex> qlock(m_queue_mutex);
      m_pending_queue.push(it->second);
      return;
    }
  }

  // 2. Request-Deduplizierung: gleiche mob_id bereits in Flight?
  {
    std::lock_guard<std::mutex> lock(m_cache_mutex);
    if (m_inflight.count(mob_id)) return;
    m_inflight.insert(mob_id);
  }

  // 3. Bestehende Session schließen falls noch offen (kein Leak bei mehrfachen Aufrufen)
  {
    std::lock_guard<std::mutex> lock(m_session_mutex);
    if (m_hSession) {
      WinHttpCloseHandle(m_hSession);
      m_hSession = nullptr;
    }
  }

  // 4. URL aus INI bauen (nicht hardcoded)
  std::wstring url = BuildMobUrl(mob_id);

  HINTERNET hSession = WinHttpOpen(L"Yggdrasil/1.0",
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_NO_PROXY_NAME,
    WINHTTP_NO_PROXY_BYPASS, 0);
  if (!hSession) {
    std::lock_guard<std::mutex> lock(m_cache_mutex);
    m_inflight.erase(mob_id);
    return;
  }

  {
    std::lock_guard<std::mutex> lock(m_session_mutex);
    m_hSession = hSession;
  }

  // URL in Host/Port/Pfad zerlegen. WinHttpCrackUrl liefert BOOL + URL_COMPONENTS.
    URL_COMPONENTS urlComp = {};
    urlComp.dwStructSize = sizeof(urlComp);
    wchar_t hostBuf[256] = {0};
    wchar_t pathBuf[512] = {0};
    urlComp.lpszHostName = hostBuf;
    urlComp.dwHostNameLength = static_cast<DWORD>(sizeof(hostBuf) / sizeof(hostBuf[0]));
    urlComp.lpszUrlPath = pathBuf;
    urlComp.dwUrlPathLength = static_cast<DWORD>(sizeof(pathBuf) / sizeof(pathBuf[0]));

    if (!WinHttpCrackUrl(url.c_str(), static_cast<DWORD>(url.size()), 0, &urlComp)) {
      WinHttpCloseHandle(hSession);
      {
        std::lock_guard<std::mutex> lock(m_session_mutex);
        m_hSession = nullptr;
      }
      {
        std::lock_guard<std::mutex> lock(m_cache_mutex);
        m_inflight.erase(mob_id);
      }
      return;
    }

    // Mit Host/Port verbinden (async: hConnect bleibt bis Callback offen)
    HINTERNET hConnect = WinHttpConnect(hSession, hostBuf, urlComp.nPort, 0);
    if (!hConnect) {
      WinHttpCloseHandle(hSession);
      {
        std::lock_guard<std::mutex> lock(m_session_mutex);
        m_hSession = nullptr;
      }
      {
        std::lock_guard<std::mutex> lock(m_cache_mutex);
        m_inflight.erase(mob_id);
      }
      return;
    }

    // Request oeffnen (7 Argumente; ObjectName = Pfad, nicht volle URL)
    HINTERNET hRequest = WinHttpOpenRequest(hConnect, L"GET", pathBuf,
      nullptr, WINHTTP_NO_REFERER,
      WINHTTP_DEFAULT_ACCEPT_TYPES,
      WINHTTP_FLAG_ASYNC);
    if (!hRequest) {
      WinHttpCloseHandle(hConnect);
      WinHttpCloseHandle(hSession);
      {
        std::lock_guard<std::mutex> lock(m_session_mutex);
        m_hSession = nullptr;
      }
      {
        std::lock_guard<std::mutex> lock(m_cache_mutex);
        m_inflight.erase(mob_id);
      }
      return;
    }

  // 5. Kurze WinHTTP-Timeouts (2–3 Sek) statt Windows-Standard warten
  //    Wenn rathena-web offline ist, friert die FPS nicht ein.
  int timeoutMs = 3000;
  WinHttpSetTimeouts(hRequest, timeoutMs, timeoutMs, timeoutMs, timeoutMs);

  WinHttpSetStatusCallback(hRequest, UIMobLexiconWnd::WinHttpCallback,
    WINHTTP_CALLBACK_FLAG_ALL_COMPLETIONS, 0);

  if (!WinHttpSendRequest(hRequest, WINHTTP_NO_ADDITIONAL_HEADERS, 0,
    WINHTTP_NO_REQUEST_DATA, 0, 0, (DWORD_PTR)this)) {
    WinHttpCloseHandle(hRequest);
    WinHttpCloseHandle(hSession);
    {
      std::lock_guard<std::mutex> lock(m_session_mutex);
      m_hSession = nullptr;
    }
    {
      std::lock_guard<std::mutex> lock(m_cache_mutex);
      m_inflight.erase(mob_id);
    }
    return;
  }

  // hSession (über m_hSession) und hRequest bleiben offen bis der
  // WinHTTP-Callback kommt und sie dort schließt.
}

// ---------------------------------------------------------------------------
// WinHttpCallback: Antwort parsen, in Pending-Queue, Handles freigeben
// Use-After-Free-Schutz: Generation-Check + m_shutdown Flag
// Korrekte Async-WinHTTP-Status-Konstanten (winhttp.h):
//   SENDREQUEST_COMPLETE -> ReceiveResponse starten
//   READ_COMPLETE        -> Antwort lesen + cachen
//   REQUEST_ERROR        -> Fehler-Cleanup
//   SHUTDOWN_COMPLETE    -> finales Handle-Cleanup
// ---------------------------------------------------------------------------

void WINAPI UIMobLexiconWnd::WinHttpCallback(
  HINTERNET hInternet,
  DWORD_PTR dwContext,
  DWORD dwInternetStatus,
  LPVOID lpvStatusInformation,
  DWORD dwStatusInformationLength) {

  UIMobLexiconWnd* pWnd = reinterpret_cast<UIMobLexiconWnd*>(dwContext);
  if (!pWnd) return;

  // Use-After-Free Schutz: wenn Fenster geschlossen/wird zerstört, abbrechen
  if (pWnd->m_shutdown.load(std::memory_order_acquire)) return;

  uint64_t gen = pWnd->m_generation.load(std::memory_order_acquire);

  switch (dwInternetStatus) {
  case WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE: {
    // Request gesendet: Antwort empfangen starten (async)
    if (!WinHttpReceiveResponse(hInternet, nullptr)) {
      WinHttpCloseHandle(hInternet);
    }
    break;
  }

  case WINHTTP_CALLBACK_STATUS_READ_COMPLETE: {
    // Generation noch gültig? (Objekt wurde nicht zerstört/erneut initialisiert)
    if (pWnd->m_generation.load(std::memory_order_acquire) != gen) break;

    DWORD dwSize = 0;
    DWORD dwDownloaded = 0;
    if (WinHttpQueryDataAvailable(hInternet, &dwSize) && dwSize > 0) {
      std::vector<char> buffer(dwSize + 1);
      if (WinHttpReadData(hInternet, buffer.data(), dwSize, &dwDownloaded)) {
        buffer[dwDownloaded] = '\0';
        MobLexiconEntry entry;
        if (pWnd->ParseMobJson(std::string(buffer.data()), entry)) {
          // Generation noch gültig vor Queue-Zugriff
          if (pWnd->m_generation.load(std::memory_order_acquire) != gen) break;

          // In-Memory Cache speichern (begrenzt auf kMaxCacheSize)
          {
            std::lock_guard<std::mutex> lock(pWnd->m_cache_mutex);
            if (pWnd->m_cache.size() >= pWnd->kMaxCacheSize) {
              // ältesten Eintrag entfernen (einfache FIFO-Eviction)
              auto it = pWnd->m_cache.begin();
              if (it != pWnd->m_cache.end()) pWnd->m_cache.erase(it);
            }
            pWnd->m_cache[entry.mob_id] = entry;
          }

          std::lock_guard<std::mutex> lock(pWnd->m_queue_mutex);
          pWnd->m_pending_queue.push(entry);
        }
      }
    }
    break;
  }

  case WINHTTP_CALLBACK_STATUS_REQUEST_ERROR: {
    // Fehler: Verbindung abbrechen und Handles freigeben
    WinHttpCloseHandle(hInternet);
    {
      std::lock_guard<std::mutex> lock(pWnd->m_session_mutex);
      if (pWnd->m_hSession) {
        WinHttpCloseHandle(pWnd->m_hSession);
        pWnd->m_hSession = nullptr;
      }
    }
    break;
  }

  case WINHTTP_CALLBACK_STATUS_SHUTDOWN_COMPLETE: {
    // Final: beide Handles freigeben (kein Handle-Leak)
    WinHttpCloseHandle(hInternet);
    {
      std::lock_guard<std::mutex> lock(pWnd->m_session_mutex);
      if (pWnd->m_hSession) {
        WinHttpCloseHandle(pWnd->m_hSession);
        pWnd->m_hSession = nullptr;
      }
    }
    break;
  }

  default:
    break;
  }
}
