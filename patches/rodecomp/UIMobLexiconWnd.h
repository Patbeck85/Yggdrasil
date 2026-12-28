#ifndef UIMOBLEXICONWND_H
#define UIMOBLEXICONWND_H

#include "UI/Window/FrameSkin.h"
#include <string>
#include <unordered_map>
#include <set>
#include <mutex>
#include <queue>
#include <atomic>
#include <winhttp.h>

// CLIENT-4b: Mob/Drop Lexikon Fenster (RO-UI Look, schließbar)
// Wird ausgelöst per Alt+Rechtsklick auf Mob oder /mi <id>
// Thread-Sicherheit: WinHTTP-Worker schreibt in m_pending_queue, Main-Thread zeichnet.
// Remote: liest server_ip / web_port aus yggdrasil_client.ini (Fallback 127.0.0.1:8888).
// Use-After-Free-Schutz: Generation-Counter + m_shutdown Flag.

struct MobLexiconEntry {
  uint32_t mob_id = 0;
  std::string name;
  uint32_t level = 0;
  uint32_t hp = 0;
  uint32_t base_exp = 0;
  uint32_t job_exp = 0;
  std::string element;
  uint8_t element_level = 0;
  std::string race;
  std::string size;
  struct Drop {
    std::string item_id;
    std::string name;
    double rate_percent = 0.0;
    bool is_card = false;
  };
  std::vector<Drop> drops;
  std::vector<Drop> mvp_drops;
};

class UIMobLexiconWnd : public CUIFrameWnd {
public:
  UIMobLexiconWnd();
  virtual ~UIMobLexiconWnd();

  // CUIFrameWndPureVirtual-Impl (Window-Manager-Lifecycle)
  void Initialize() override;

  // Fenster erstellen (Main-Thread)
  bool Create();

  // Mob-Daten setzen und Fenster anzeigen (Main-Thread)
  void ShowMobInfo(const MobLexiconEntry& entry);

  // Fenster schließen
  void CloseWindow();

  // Pending-Queue verarbeiten (wird im Main/Render-Thread aufgerufen)
  void ProcessPending();

  // WinHTTP Async Callback: legt Ergebnis in Pending-Queue (Worker-Thread)
  static void WINAPI WinHttpCallback(
    HINTERNET hInternet,
    DWORD_PTR dwContext,
    DWORD dwInternetStatus,
    LPVOID lpvStatusInformation,
    DWORD dwStatusInformationLength);

  // WinHTTP asynchrone Anfrage starten (greift auf Cache/Dedup-Member zu)
  void StartMobLookup(uint32_t mob_id);

private:
  // UI-Elemente erstellen
  void CreateControls();

  // Inhalt zeichnen
  void RenderMobInfo(const MobLexiconEntry& entry);

  // Parsing der JSON-Antwort (vereinfacht)
  static bool ParseMobJson(const std::string& json, MobLexiconEntry& out);

  // Hinweis: INI-Lesung (GetIniPath/LoadIniNetworkSettings/BuildMobUrl) sind
  // file-lokale statische Freifunktionen in der .cpp — keine Member.

  std::mutex m_queue_mutex;
  std::queue<MobLexiconEntry> m_pending_queue;

  bool m_visible = false;
  int m_window_x = 100;
  int m_window_y = 100;
  int m_window_w = 320;
  int m_window_h = 420;

  // CLIENT-4b: WinHTTP-Session-Handle für sauberes Schließen im Callback
  HINTERNET m_hSession = nullptr;
  std::mutex m_session_mutex;        // schützt m_hSession
  std::atomic<uint64_t> m_generation{0};   // Use-After-Free Schutz
  std::atomic<bool> m_shutdown{false};     // gesetzt bei CloseWindow/Destruktor

  // In-Memory Cache & Request-Deduplizierung
  std::mutex m_cache_mutex;
  std::unordered_map<uint32_t, MobLexiconEntry> m_cache;   // max 256 Einträge
  // std::set statt std::unordered_set: identische API (count/insert/erase),
  // aber _Tree- statt _Hash_vec-Internals -> vermeidet LNK2005-Konflikt mit
  // GameMode.cpp (std::unordered_set<std::uint32_t> in UpdateNoticeIds).
  std::set<uint32_t> m_inflight;                 // In-Flight Requests
  static constexpr size_t kMaxCacheSize = 256;
};

#endif // UIMOBLEXICONWND_H
