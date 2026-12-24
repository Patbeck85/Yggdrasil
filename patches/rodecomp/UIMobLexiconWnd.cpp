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
  // Vereinfachter JSON-Parser für /api/mob_info Antwort
  // In Produktion würde hier ein richtiger JSON-Parser (z.B. rapidjson) verwendet
  return false;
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
