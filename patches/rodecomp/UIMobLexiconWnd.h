#ifndef UIMOBLEXICONWND_H
#define UIMOBLEXICONWND_H

#include "Client/UI/UIFrameWnd.h"
#include <string>
#include <unordered_map>
#include <mutex>
#include <queue>
#include <winhttp.h>

// CLIENT-4b: Mob/Drop Lexikon Fenster (RO-UI Look, schließbar)
// Wird ausgelöst per Alt+Rechtsklick auf Mob oder /mi <id>
// Thread-Sicherheit: WinHTTP-Worker schreibt in m_pending_queue, Main-Thread zeichnet.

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
    uint32_t item_id = 0;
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

private:
  // UI-Elemente erstellen
  void CreateControls();

  // Inhalt zeichnen
  void RenderMobInfo(const MobLexiconEntry& entry);

  // Parsing der JSON-Antwort (vereinfacht)
  static bool ParseMobJson(const std::string& json, MobLexiconEntry& out);

  // WinHTTP asynchrone Anfrage starten (Worker-Thread)
  static void StartMobLookup(uint32_t mob_id);

  std::mutex m_queue_mutex;
  std::queue<MobLexiconEntry> m_pending_queue;

  bool m_visible = false;
  int m_window_x = 100;
  int m_window_y = 100;
  int m_window_w = 320;
  int m_window_h = 420;

  // CLIENT-4b: WinHTTP-Session-Handle für sauberes Schließen im Callback
  HINTERNET m_hSession = nullptr;
};

#endif // UIMOBLEXICONWND_H
