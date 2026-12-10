# WP-8.4 — Unit Controller (Movement, Attack, Cast)

**Datum:** 2026-11-21
**Work Package:** WP-8.4 — Unit Controller (Movement, Attack, Cast-State-Machine, Interrupts)
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/unit.hpp, unit.cpp, battle.hpp)

Die C++ `unit_data` (embedded in `block_list` für PC/MOB/PET/NPC/HOM/MER/ELEM) hält:

| Feld | Bedeutung |
|------|-----------|
| `walkpath` | Gehpfad (Zielzellen) mit `path_pos`/`path_len` |
| `to_x`, `to_y` | Laufziel-Zelle |
| `sx`, `sy` | Subtile-Position (0-15, 8 = Zellmitte) |
| `skill_id`, `skill_lv`, `skilltarget`, `skilltimer` | Aktiver Skill-Cast |
| `target`, `target_to` | Angriffsziel / Chase-Ziel (EntityId) |
| `attacktimer`, `walktimer` | Timer für Angriff / Gehen |
| `chaserange` | Reichweite für Chase |
| `canact_tick`, `canmove_tick` | earliest tick für Aktion / Bewegung |
| `endure_tick` | bis wann nicht stoppbar |
| `dmg_tick` | letzter Schaden-Zeitpunkt |
| `dir` | Richtung (0-7, dirx/diry Lookup) |
| `state` | Bitflags: change_walk_target, skillcastcancel, attack_continue, step_attack, walk_easy, running, walk_script, blockedmove, blockedskill, ignore_cell_stack_limit, force_walk |

Delay-Events (e_delay_event):
- `DELAY_EVENT_ATTACK` (1) — normaler Angriff ausgeführt
- `DELAY_EVENT_CASTBEGIN_ID` — Cast-Beginn auf Ziel
- `DELAY_EVENT_CASTBEGIN_POS` — Cast-Beginn auf Position (Ground Skill)
- `DELAY_EVENT_CASTEND` — Cast beendet
- `DELAY_EVENT_CASTCANCEL` — Cast abgebrochen
- `DELAY_EVENT_DAMAGED` — Schaden erhalten
- `DELAY_EVENT_PARRY` — Parry aktiviert

Funktionen (C++):
- `unit_walktoxy(bl, x, y, flag)` — Lauf zu Koordinate
- `unit_walktobl(bl, target, range, flag)` — Lauf zu Ziel in Reichweite
- `unit_stop_walking(bl, type, canmove_delay)` — Stop Gehen
- `unit_can_move(bl)` — darf sich bewegen? (canmove_tick <= now)
- `unit_is_walking(bl)` — läuft gerade?
- `unit_setdir` / `unit_getdir` — Richtung setzen/lesen
- `unit_attack(src, target_id, continuous)` — Angriff starten
- `unit_stopattack` / `unit_stop_attack` — Angriff stoppen
- `unit_can_attack(bl, target_id)` — darf angreifen?
- `unit_skilluse_id` / `unit_skilluse_pos` — Skill auf Ziel/Pos
- `unit_skillcastcancel(bl, type)` — Cast abbrechen

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (map crate denies `clippy::float_arithmetic`).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i)` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Position bleibt bei MapActor** (hat `position: GridCoord`). UnitData hält nur walkpath/target/timer-Zustand; die UnitController-Methoden nehmen `current_pos` als Parameter, wo Position benötigt wird (keine zyklische Abhängigkeit zu MapActor).
- **`walk_to_xy`/`walk_to_bl`** speichern Intent (WalkPath + to_x/to_y bzw. target_to + chaserange). Die tatsächliche Zell-für-Zell-Bewegung mit Hindernis-Vermeidung macht der Map-Server mittels `Pathfinder` + `spatial_grid` und ruft dann `set_walkpath` auf. Damit bleibt UnitController eigenständig testbar.
- **Delay-Events** setzen `canmove_tick`/`canact_tick` auf `now_ms + delay_ms`.
- **Cast-State-Machine**: `Idle` → `Casting{...}` → (nach `cast_duration_ms`) `Idle`; unterbrechbar via `skill_cast_cancel` / `on_damaged`.
- **Angriff-State**: `Idle` → `Attacking{target_id, attack_timer}`; `stop_attack` bricht ab.
- **`tick(now_ms)`** wertet abgelaufene Casts/Tick ab und gibt expired Ereignisse zurück (oder setzt zustand). Für Einfachheit: `tick` setzt `cast_state` auf `Idle` wenn `cast_start_tick + cast_duration_ms <= now_ms`.

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::unit_controller` hängt nur von `rathena-common` (EntityId, GridCoord, MapId) ab. Keine Abhängigkeit zu `rathena-script` oder `rathena-db` (azyklischer DAG gewahrt).
- Wird von `rathena-map` (MapActor/MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- 8-Richtungs-Lookup (dirx/diry) exakt übernommen.
- `can_move` / `can_act` respektieren `canmove_tick` / `canact_tick` (kein UAF, kein Race).
- `stop_walking` mit `canmove_delay` verzögert nächste Bewegung (wie C++ `unit_stop_walking(bl, type, delay)`).
- Cast-Cancel bei Schaden (`DELAY_EVENT_DAMAGED`) bricht laufenden Cast ab (C++ `unit_skillcastcancel`).
- Chase: bei Erreichen des Ziels in `chaserange` → Angriff statt Weiterlaufen (C++ `unit_update_chase`).
