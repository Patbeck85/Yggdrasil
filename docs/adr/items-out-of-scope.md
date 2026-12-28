# Out of Scope — Items-Arbeit (Phase 1–4)

Dieser ADR dokumentiert Bereiche, die im Rahmen der Items-Implementierung
beruehrt werden koennten, aber bewusst NICHT Teil dieser Aufgabe sind.

## Außerhalb des Scopes

Die folgenden Bereiche werden von der Items-Implementierung nicht
abgedeckt und wurden nicht modified:

- **Skills** (Skill-System, Skill-Factory, Cast, Mob-Skills)
- **Mob-AI** (Mob-Verhalten, Pathfinding, Aggro, Drops von Mobs)
- **Status-Effekte** (SC_*-Status-Changed, DoT, Freeze, Stun, Stone, Poison, Hide, Kyrie, …)
- **Shop** (NPC-Shops, Kafra-Storage, CashShop, BuyingStore, Stylist, Barter)
- **Pets / Mercenaries / Homunculi / Elementals**

Sollte während der Items-Implementierung auf Probleme in diesen Bereichen
gestoßen werden, werden sie hier notiert und die Arbeit an den Items
fortgesetzt.

## Belegte Abweichungen / Design-Entscheidungen (Items)

1. **Slot-Auflösung**: Der Client-Index wird als Position in der durch
   `id` sortierten Inventar-Liste aufgelöst. Das `inventory`-Tabellen-Schema
   besitzt keine explizite Slot-Spalte; eine 1:1 rAthena-feste-Slot-Array-
   Semantik wuerde eine Schema-Aenderung erfordern (ausserhalb dieses Scops).
   Ungueltiger Index -> ACK mit result=0, kein Seiteneffekt.

2. **Konsumierbarkeit**: Wird ausschliesslich aus `item_db` Typ
   (`IT_HEALING`=0, `IT_USABLE`=2, `IT_CASH`=18) bestimmt. Die alte
   `HEAL_ITEMS`-Hartkodierung (501=fälschlich Apple, in Wahrheit Red_Potion)
   wurde entfernt. Heilwerte kommen ausschliesslich aus dem Item-Skript
   (`itemheal`, Phase 2).

3. **Menge**: Aus dem Paket respektiert; `ZC_USE_ITEM_ACK.amount` meldet die
   *verbleibende* Menge (Client rechnet `verbraucht = quantity - amount`),
   entsprechend `clif_useitemack` (vendor/rathena-ref clif.cpp).

4. **Transaktion**: Verbrauch erfolgt in einer DB-Transaktion, sodass nichts
   teilweise passiert.

5. **ItemDb-Ladung**: `db/item_db.yml` enthaelt nur Header + Footer-Imports.
   Nutzbare Items stehen in `db/re/item_db_usable.yml` (und Ausruestung in
   `_equip.yml` / `_etc.yml`). `ItemDb::load_all` laedt und merged alle
   vier Dateien; auch `@reload itemdb` verwendet dies.

## Nicht im Repo vorhandene Referenzen (Blocker, geklaert)

- `vendor/rathena-ref/` und `vendor/rodecomp-ref/` existieren und wurden
  zur Paket-/Verhaltens-Pruefung herangezogen (rodecomp-ref hat bei
  Paket-Unterschieden Vorrang).
