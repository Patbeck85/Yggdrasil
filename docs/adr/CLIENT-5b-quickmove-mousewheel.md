# ADR: CLIENT-5b — Quick-Move & Universal Mouse Wheel Scrolling

**Projekt:** Yggdrasil (rodecomp Ragexe Client)  
**PacketVer:** 20260219  
**Status:** In Implementation  
**Abhängigkeiten:** vendor/rodecomp-ref/ (pristine), patches/rodecomp/0008-*, scripts/apply_client_side_maps.py, scripts/build_client.ps1

---

## 1. Ziel

Client-seitige Quality-of-Life-Erweiterungen für Yggdrasil.exe:

1. **Quick-Move (Alt/Strg + Rechtsklick):** In allen Inventar-bezogenen Fenstern (Inventar, Kafra/Guild Storage, Cart, Trade) wird per gedrückter **Alt-** oder **Strg-Taste + Rechtsklick** auf ein Item der volle Stack direkt verschoben/eingetauscht — 100 % kompatibel mit bestehendem Rust-Server ohne neue Opcodes.
2. **Universelles Mausrad-Scrollen:** Alle Listen-Fenster (Kafra/Guild Storage, NPC-Shop, Skill-Tree, RODEX, Quest, Party/Guild, Cart) leiten `OnWheel` sauber an ihre `UIScrollBar` weiter.

---

## 2. C++-Fundstellen in vendor/rodecomp-ref/Source/ (WÖRTLICH)

### 2.1 Quick-Move: OnRBtnDown-Implementierungen

| Fenster | Datei | Zeile | Aktueller Alt+RightClick-Handler | Ziel-Packet (Opcode) |
|---------|-------|-------|----------------------------------|----------------------|
| **UIItemWnd** (Inventar) | `Source/UI/Edit/UIEditCtrl.cpp` | 1233 | Prüft `VK_MENU` → `MM_ADD_ITEM_TO_STORE` (0x00F3), `MM_ADD_EXCHANGE_ITEM` (0x00E8), `MM_MOVE_ITEM_FROM_BODY_TO_CART` (0x0126) | ✅ Bereits implementiert |
| **UIItemStoreWnd** (Kafra/Guild Storage) | `Source/UI/Edit/UIEditCtrl.cpp` | 1207 | Prüft `VK_MENU` → `MM_MOVE_ITEM_FROM_STORE_TO_BODY` (0x00F5), `MM_MOVE_ITEM_FROM_STORE_TO_CART` | ✅ Bereits implementiert |
| **UIItemStoreFindWnd** (Storage Search) | `Source/UI/Edit/UIEditCtrl.cpp` | 1151 | Prüft `VK_MENU` → `MM_MOVE_ITEM_FROM_STORE_TO_BODY` (0x00F5), `MM_MOVE_ITEM_FROM_STORE_TO_CART` | ✅ Bereits implementiert |
| **UIItemStoreSubWnd** (Storage Sub) | `Source/UI/Edit/UIEditCtrl.cpp` | 1179 | Prüft `VK_MENU` → `MM_MOVE_ITEM_FROM_STORE_TO_BODY` (0x00F5), `MM_MOVE_ITEM_FROM_STORE_TO_CART` | ✅ Bereits implementiert |
| **UIMerchantItemWnd** (Cart) | `Source/UI/Edit/UIEditCtrl.cpp` | 1347 | Prüft `VK_MENU` → `MM_MOVE_ITEM_FROM_CART_TO_STORE`, `MM_MOVE_ITEM_FROM_CART_TO_BODY` (0x0127) | ✅ Bereits implementiert |
| **UIExchangeWnd** (Trade) | `Source/UI/Acceptance/UIChooseSellBuyWnd.cpp` | 7146 | **KEIN Alt+RightClick** — nur Tooltip! | ❌ **Fehlt** — `MM_ADD_EXCHANGE_ITEM` (0x00E8) |

**Wichtig:** In `UIItemWnd::OnRBtnDown` (Zeile 1240) wird explizit geprüft:
```cpp
if (g_windowMgr.sayDialogWnd || g_windowMgr.choose3Wnd) { return; }
```
→ Keine Kollision mit Alt+RightClick auf World-Mobs für Lexikon (nur im Welt-Modus, nicht in UI-Fenstern).

### 2.2 Strg+RightClick (VK_CONTROL) — Bereits vorhanden in UIItemWnd

In `UIItemWnd::OnRBtnDown` (Zeile 1268) gibt es bereits einen `VK_CONTROL`-Branch für **One-Click-Identify** (Lupe). Dieser darf **nicht** für Quick-Move überschrieben werden.

**Entscheidung:** Quick-Move auf **Strg+Rechtsklick** nur in Fenstern hinzufügen, wo `VK_CONTROL` noch **nicht** belegt ist (Storage, Cart, Trade). In Inventar bleibt Strg+Rechtsklick für Identify.

### 2.3 Mausrad (OnWheel) — Status quo

| Fenster | Datei | Hat OnWheel? | Scrollbar-Member | Status |
|---------|-------|--------------|------------------|--------|
| **UIItemWnd** (Inventar) | via `UIItemBaseWnd` | ✅ (Zeile 5735) | `scrollBar` | OK |
| **UIItemStoreWnd** (Storage) | via `UIItemBaseWnd` | ✅ (Zeile 5735) | `scrollBar` | OK |
| **UIItemStoreFindWnd** | `UIEditCtrl.cpp:6266` | ✅ | `scrollBar` | OK |
| **UIItemStoreSubWnd** | `UIEditCtrl.cpp:6279` | ✅ | `scrollBar` | OK |
| **UIMerchantItemWnd** (Cart) | `UIItemBaseWnd` | ✅ | `scrollBar` | OK |
| **UIExchangeWnd** (Trade) | `UIChooseSellBuyWnd.cpp:2556` | ✅ | `m_scrollBar` | OK |
| **UIEquipWnd** | `UIChooseSellBuyWnd.cpp:2566` | ✅ (horizontal) | `m_scrollBar` | OK |
| **UINewSkillListWnd** (Skill-Tree) | `UINewSkillListWnd.cpp:105` | ✅ | `m_scrollBar` | OK |
| **UIRenewQuestWnd** (Quest) | `UIRenewQuestWnd.cpp:887` | ✅ | `m_scrollBar` | OK |
| **UIGuild*Wnd** (Guild) | `UIGuildWnd.cpp:221-282` | ✅ (5 Varianten) | `m_scrollBar` | OK |
| **UIRodexInboxWnd** | `UIRodexInboxWnd.cpp` | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIRodexContentsWnd** | `UIRodexContentsWnd.cpp` | ❌ **FEHLT** | — (nur `m_contents` EditCtrl) | **Nachrüsten** |
| **UIRodexComposeWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIPartySettingWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIPartyInvitationToWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIPartyInfoWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIPartyBookingHelpWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIQuestDisplay** | — | ❌ **FEHLT** | — | **Nachrüsten** |
| **UIMerchantItemShopWnd** (NPC Shop) | — | ❌ **FEHLT** | `scrollBar` (via `UIItemBaseWnd`) | **Nachrüsten** |
| **UIMerchantItemPurchaseWnd** (NPC Kauf) | — | ❌ **FEHLT** | `scrollBar` (via `UIItemBaseWnd`) | **Nachrüsten** |
| **UIMerchantItemPurchaseMSGWnd** | — | ❌ **FEHLT** | — | **Nachrüsten** |

---

## 3. Architektur-Entscheidungen (CLIENT-5b)

### 3.1 Quick-Move: Strg+Rechtsklick als Alternative

- **Inventar (UIItemWnd):** Strg+Rechtsklick bleibt für **One-Click-Identify** reserviert (Zeile 1268). Quick-Move nur via **Alt+Rechtsklick**.
- **Storage (UIItemStoreWnd/FindWnd/SubWnd):** Strg+Rechtsklick **frei** → Quick-Move hinzufügen (Alt+Rechtsklick bleibt).
- **Cart (UIMerchantItemWnd):** Strg+Rechtsklick **frei** → Quick-Move hinzufügen (Alt+Rechtsklick bleibt).
- **Trade (UIExchangeWnd):** **Weder Alt noch Strg implementiert** → **Beide** hinzufügen (Alt+Rechtsklick + Strg+Rechtsklick → `MM_ADD_EXCHANGE_ITEM`).

### 3.2 Mausrad: OnWheel nachrüsten via UIScrollBar

Pattern (einheitlich in allen Fenstern):
```cpp
void SomeWnd::OnWheel(int delta) {
  if (this->m_scrollable) {  // oder this->scrollOverflow bei UIItemBaseWnd
    const int step = std::min(this->m_visibleRows - 1, 3);
    if (delta < 0) {
      this->SendMsg(this->m_scrollBar, UM_SCROLLVERT, step, 0, 0, 0);
    } else {
      this->SendMsg(this->m_scrollBar, UM_SCROLLVERT, -step, 0, 0, 0);
    }
  }
}
```

**Wichtig:** `UIRodexInboxWnd` hat **keine** `UIScrollBar` (seitliche Pagination via Prev/Next Buttons). Hier **kein** OnWheel — Pagination bleibt per Buttons.

**UIRodexContentsWnd:** Hat `UIRodexEditCtrl3* m_contents` (Text-Viewer). `UIEditCtrl3` hat eigenes `OnWheel` (Zeile 924 in `UIEditVariants.cpp`) → **kein** separates OnWindow nötig.

**UIRodexComposeWnd:** Kein Scrollbar — **kein** OnWheel.

**Party/Guild/Quest/Shop-Fenster:** Haben `UIScrollBar* m_scrollBar` und `m_scrollable`/`m_visibleRows` → OnWheel nach Pattern nachrüsten.

### 3.3 Keine static_assert-Änderungen

Alle Änderungen sind **Methoden-Implementierungen** in `.cpp`-Dateien. Keine Header-Änderungen, keine neuen Member in `static_assert`-geprüften Structs.

---

## 4. Zu ändernde Dateien (Patch 0008)

| Datei | Änderung |
|-------|----------|
| `Source/UI/Edit/UIEditCtrl.cpp` | `UIItemStoreWnd::OnRBtnDown`, `UIItemStoreFindWnd::OnRBtnDown`, `UIItemStoreSubWnd::OnRBtnDown`: Strg+Rechtsklick hinzufügen (Quick-Move). `UIMerchantItemWnd::OnRBtnDown`: Strg+Rechtsklick hinzufügen. |
| `Source/UI/Acceptance/UIChooseSellBuyWnd.cpp` | `UIExchangeWnd::OnRBtnDown`: Alt+Rechtsklick + Strg+Rechtsklick für `MM_ADD_EXCHANGE_ITEM` hinzufügen. |
| `Source/UI/Rodex/UIRodexInboxWnd.cpp` | **Kein OnWheel** (Pagination via Buttons). |
| `Source/UI/Party/UIPartySettingWnd.cpp` | `OnWheel` nachrüsten (falls Scrollbar vorhanden). |
| `Source/UI/Party/UIPartyInfoWnd.cpp` | `OnWheel` nachrüsten. |
| `Source/UI/Party/UIPartyBookingHelpWnd.cpp` | `OnWheel` nachrüsten. |
| `Source/UI/Quest/UIQuestDisplay.cpp` | `OnWheel` nachrüsten. |
| `Source/UI/Shop/UIMerchantItemShopWnd.cpp` | `OnWheel` nachrüsten (erbt `UIItemBaseWnd::OnWheel` → **bereits vorhanden** via Vererbung!). |
| `Source/UI/Shop/UIMerchantItemPurchaseWnd.cpp` | `OnWheel` nachrüsten (erbt `UIItemBaseWnd::OnWheel` → **bereits vorhanden**!). |

**Korrektur:** `UIMerchantItemShopWnd` und `UIMerchantItemPurchaseWnd` erben von `UIItemBaseWnd`, das `OnWheel` bereits implementiert (Zeile 5735). **Keine Änderung nötig.**

**Fazit — wirklich fehlende OnWheel:**
1. `UIPartySettingWnd` — prüfen ob Scrollbar
2. `UIPartyInfoWnd` — prüfen ob Scrollbar
3. `UIPartyBookingHelpWnd` — prüfen ob Scrollbar
4. `UIQuestDisplay` — prüfen ob Scrollbar

---

## 5. Qualitätssicherung

- [ ] `powershell -ExecutionPolicy Bypass -File scripts/build_client.ps1 -Force` → Exit 0, `dist/Yggdrasil/client/Yggdrasil.exe` gebaut
- [ ] `dumpbin /headers dist/Yggdrasil/client/Yggdrasil.exe` → `LARGEADDRESSAWARE` bestätigt
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1` → **ALL GATES PASSED**
- [ ] Conventional Commit: `feat(client): add CLIENT-5b alt/ctrl quick-move and universal mouse wheel scrolling`
- [ ] `vendor/rodecomp-ref/` bleibt pristine (git status clean)
- [ ] github-clean Branch aktualisiert

---

## 6. Hinweise

- **Packet-Kompatibilität:** Alle verwendeten Opcodes (0x00E8, 0x00F3, 0x00F5, 0x0126, 0x0127) existieren bereits im Rust-Server (`rathena-protocol`, `GameMode.cpp` Message-Handler). Keine Server-Änderung nötig.
- **Keine Kollision mit World-Mobs:** Alt+Rechtsklick auf Mobs im Welt-Modus öffnet Lexikon (andere Code-Pfade, `UIItemWnd` nicht involviert). In UI-Fenstern greift der Quick-Move-Handler.
- **Strg+Rechtsklick in Inventar:** Bleibt für One-Click-Identify (Lupe) reserviert — **keine Änderung** dort.