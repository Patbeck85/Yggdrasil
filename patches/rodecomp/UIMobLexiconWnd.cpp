#include "UIMobLexiconWnd.h"
#include "Client/Application/ErrorDialog.h"
#include "Client/Session/Session.h"
#include <sstream>
#include <iomanip>
#include <algorithm>

// CLIENT-4b: UIMobLexiconWnd Implementation
// Thread-Sicherheit: WinHTTP-Worker ruft WinHttpCallback -> m_pending_queue.push()
// Main-Thread ruft ProcessPending() -> m_pending_queue.pop() + RenderMobInfo()

UIMobLexiconWnd::UIMobLexiconWnd() : CUIFrameWnd() {}

UIMobLexiconWnd::~UIMobLexiconWnd() {
  // CLIENT-4b: Offene WinHTTP-Session sicher schließen (Handle-Leak vermeiden)
  if (m_hSession) {
    WinHttpCloseHandle(m_hSession);
    m_hSession = nullptr;
  }
}

bool UIMobLexiconWnd::Create() {
  // RO-Style Fenster: Titelleiste, Schließen-Button, Content-Bereich
  if (!CUIFrameWnd::Create("Mob Lexikon", m_window_x, m_window_y, m_window_w, m_window_h,
                           WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_VISIBLE)) {
    return false;
  }
  CreateControls();
  return true;
}

void UIMobLexiconWnd::CreateControls() {
  // Platzhalter für UI-Steuerelemente (Labels, ListView für Drops)
  // Wird im Render-Mob-Info befüllt
}

void UIMobLexiconWnd::ShowMobInfo(const MobLexiconEntry& entry) {
  m_visible = true;
  RenderMobInfo(entry);
}

void UIMobLexiconWnd::CloseWindow() {
  m_visible = false;
  // Fenster ausblenden / zerstören
  CUIFrameWnd::Close();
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

bool UIMobLexiconWnd::ParseMobJson(const std::string& json, MobLexiconEntry& out) {
  // Einfacher, sicherer String-basierter JSON-Parser fuer /api/mob_info/:mob_id
  // Keine externe Abhaengigkeit (kein rapidjson). Bounds-Checks gegen abgeschnittene Antworten.
  if (json.empty()) return false;

  // Hilfsfunktion: Wert eines Schlüssels als String extrahieren
  auto extractString = [&](const std::string& key, std::string& value) -> bool {
    std::string search = \"\" + key + \":\"\";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    if (pos >= json.size() || json[pos] != \"\") return false;
    ++pos; // öffnendes Anführungszeichen überspringen
    size_t end = json.find('\"', pos);
    if (end == std::string::npos) return false;
    value = json.substr(pos, end - pos);
    return true;
  };

  // Hilfsfunktion: Zahl extrahieren (uint32_t)
  auto extractU32 = [&](const std::string& key, uint32_t& value) -> bool {
    std::string search = \"\" + key + \":\"\";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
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

  // Hilfsfunktion: double extrahieren
  auto extractDouble = [&](const std::string& key, double& value) -> bool {
    std::string search = \"\" + key + \":\"\";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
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

  // Hilfsfunktion: bool extrahieren
  auto extractBool = [&](const std::string& key, bool& value) -> bool {
    std::string search = \"\" + key + \":\"\";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
    if (pos >= json.size()) return false;
    if (json.compare(pos, 4, \"true\") == 0) { value = true; return true; }
    if (json.compare(pos, 5, \"false\") == 0) { value = false; return true; }
    return false;
  };

  // Pflichtfelder extrahieren
  if (!extractU32(\"mob_id\", out.mob_id)) return false;
  if (!extractString(\"name\", out.name)) return false;
  if (!extractU32(\"level\", out.level)) return false;
  if (!extractU32(\"hp\", out.hp)) return false;
  if (!extractU32(\"base_exp\", out.base_exp)) return false;
  if (!extractU32(\"job_exp\", out.job_exp)) return false;
  if (!extractString(\"element\", out.element)) return false;
  extractU32(\"element_level\", out.element_level); // optional, Default 0
  if (!extractString(\"race\", out.race)) return false;
  if (!extractString(\"size\", out.size)) return false;

  // Hilfsfunktion: ein Drop-Array parsen
  auto parseDropArray = [&](const std::string& arrayKey, std::vector<MobLexiconEntry::Drop>& drops) -> bool {
    std::string search = \"\" + arrayKey + \":\"\";
    size_t pos = json.find(search);
    if (pos == std::string::npos) return false;
    pos += search.size();
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t' || json[pos] == '\\n' || json[pos] == '\\r')) ++pos;
    if (pos >= json.size() || json[pos] != '[') return false; // erwartet Array-oeffnung
    ++pos;

    while (pos < json.size()) {
      while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t' || json[pos] == '\\n' || json[pos] == '\\r')) ++pos;
      if (pos >= json.size()) break;
      if (json[pos] == ']') { ++pos; break; } // Array-ende
      if (json[pos] == ',') { ++pos; continue; }

      // Objekt-oeffnung erwarten
      if (json[pos] != '{') return false;
      ++pos;

      MobLexiconEntry::Drop drop;
      bool hasItemId = false;

      while (pos < json.size()) {
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t' || json[pos] == '\\n' || json[pos] == '\\r')) ++pos;
        if (pos >= json.size()) return false;
        if (json[pos] == '}') { ++pos; break; }
        if (json[pos] == ',') { ++pos; continue; }

        // Schlüssel lesen
        if (json[pos] != '\"') return false;
        ++pos;
        size_t keyEnd = json.find('\"', pos);
        if (keyEnd == std::string::npos) return false;
        std::string key = json.substr(pos, keyEnd - pos);
        pos = keyEnd + 1;
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
        if (pos >= json.size() || json[pos] != ':') return false;
        ++pos;
        while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;

        if (key == \"item_id\") {
          if (pos >= json.size() || !std::isdigit(static_cast<unsigned char>(json[pos]))) return false;
          size_t numEnd = pos;
          while (numEnd < json.size() && std::isdigit(static_cast<unsigned char>(json[numEnd]))) ++numEnd;
          try { drop.item_id = static_cast<uint32_t>(std::stoul(json.substr(pos, numEnd - pos))); }
          catch (...) { return false; }
          pos = numEnd;
          hasItemId = true;
        } else if (key == \"name\") {
          if (pos >= json.size() || json[pos] != '\"') return false;
          ++pos;
          size_t valEnd = json.find('\"', pos);
          if (valEnd == std::string::npos) return false;
          drop.name = json.substr(pos, valEnd - pos);
          pos = valEnd + 1;
        } else if (key == \"rate_percent\") {
          if (pos < json.size() && std::isdigit(static_cast<unsigned char>(json[pos]))) {
            size_t numEnd = pos;
            while (numEnd < json.size() && (std::isdigit(static_cast<unsigned char>(json[numEnd])) ||
                   json[numEnd] == '.' || json[numEnd] == '-')) ++numEnd;
            try { drop.rate_percent = std::stod(json.substr(pos, numEnd - pos)); }
            catch (...) { drop.rate_percent = 0.0; }
            pos = numEnd;
          }
        } else if (key == \"is_card\") {
          if (json.compare(pos, 4, \"true\") == 0) { drop.is_card = true; pos += 4; }
          else if (json.compare(pos, 5, \"false\") == 0) { drop.is_card = false; pos += 5; }
        } else {
          // Unbekannter Schlüssel überspringen
          if (pos < json.size() && json[pos] == '\"') {
            ++pos;
            size_t end = json.find('\"', pos);
            if (end == std::string::npos) return false;
            pos = end + 1;
            while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
            if (pos < json.size() && json[pos] == ':') ++pos;
            while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t')) ++pos;
            if (pos < json.size() && json[pos] == '\"') {
              ++pos;
              size_t vend = json.find('\"', pos);
              if (vend == std::string::npos) return false;
              pos = vend + 1;
            }
          }
        }
      }

      if (hasItemId) drops.push_back(drop);

      // Nach Objekt: Komma oder schließende Klammer
      while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\\t' || json[pos] == '\\n' || json[pos] == '\\r')) ++pos;
      if (pos < json.size() && json[pos] == ',') ++pos;
    }
    return true;
  };

  parseDropArray(\"drops\", out.drops);
  parseDropArray(\"mvp_drops\", out.mvp_drops);

  return true;
}

void UIMobLexiconWnd::StartMobLookup(uint32_t mob_id) {
  // CLIENT-4b: Vorhandene Session schließen falls noch offen (kein Leak bei mehrfachen Aufrufen)
  if (m_hSession) {
    WinHttpCloseHandle(m_hSession);
    m_hSession = nullptr;
  }

  HINTERNET hSession = WinHttpOpen(L"Yggdrasil/1.0",
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_NO_PROXY_NAME,
    WINHTTP_NO_PROXY_BYPASS, 0);
  if (!hSession) return;
  m_hSession = hSession; // für Callback-Freigabe speichern

  std::wstring url = L"http://127.0.0.1:8888/api/mob_info/" + std::to_wstring(mob_id);
  HINTERNET hConnect = WinHttpCrackUrl(url.c_str(), (DWORD)url.size(), 0, nullptr);
  if (hConnect) WinHttpCloseHandle(hConnect); // sofort freigeben, nicht weiter benötigt

  HINTERNET hRequest = WinHttpOpenRequest(hSession, L"GET", url.c_str(),
    nullptr, WINHTTP_NO_REFERER,
    WINHTTP_DEFAULT_ACCEPT_TYPES,
    WINHTTP_FLAG_ASYNC, 0);
  if (!hRequest) {
    WinHttpCloseHandle(hSession);
    m_hSession = nullptr;
    return;
  }

  WinHttpSetStatusCallback(hRequest, UIMobLexiconWnd::WinHttpCallback,
    WINHTTP_CALLBACK_FLAG_ALL_COMPLETIONS, 0);

  if (!WinHttpSendRequest(hRequest, WINHTTP_NO_ADDITIONAL_HEADERS, 0,
    WINHTTP_NO_REQUEST_DATA, 0, 0, (DWORD_PTR)this)) {
    WinHttpCloseHandle(hRequest);
    WinHttpCloseHandle(hSession);
    m_hSession = nullptr;
    return;
  }

  // hSession (über m_hSession) und hRequest (über hInternet im Callback)
  // bleiben offen bis der WinHTTP-Callback kommt und sie dort schließt.
}

void WINAPI UIMobLexiconWnd::WinHttpCallback(
  HINTERNET hInternet,
  DWORD_PTR dwContext,
  DWORD dwInternetStatus,
  LPVOID lpvStatusInformation,
  DWORD dwStatusInformationLength) {

  UIMobLexiconWnd* pWnd = reinterpret_cast<UIMobLexiconWnd*>(dwContext);
  if (!pWnd) return;

  switch (dwInternetStatus) {
  case WINHTTP_CALLBACK_STATUS_REQUEST_COMPLETE: {
    // Antwort lesen
    DWORD dwSize = 0;
    DWORD dwDownloaded = 0;
    if (WinHttpQueryDataAvailable(hInternet, &dwSize) && dwSize > 0) {
      std::vector<char> buffer(dwSize + 1);
      if (WinHttpReadData(hInternet, buffer.data(), dwSize, &dwDownloaded)) {
        buffer[dwDownloaded] = '\0';
        MobLexiconEntry entry;
        if (pWnd->ParseMobJson(std::string(buffer.data()), entry)) {
          std::lock_guard<std::mutex> lock(pWnd->m_queue_mutex);
          pWnd->m_pending_queue.push(entry);
        }
      }
    }
    WinHttpCloseHandle(hInternet);
    // CLIENT-4b: Session-Handle ebenfalls freigeben (kein Handle-Leak)
    if (pWnd->m_hSession) {
      WinHttpCloseHandle(pWnd->m_hSession);
      pWnd->m_hSession = nullptr;
    }
    break;
  }
  case WINHTTP_CALLBACK_STATUS_ERROR:
    // Fehler: Verbindung abbrechen und Handles freigeben
    WinHttpCloseHandle(hInternet);
    if (pWnd->m_hSession) {
      WinHttpCloseHandle(pWnd->m_hSession);
      pWnd->m_hSession = nullptr;
    }
    break;
  default:
    break;
  }
}
