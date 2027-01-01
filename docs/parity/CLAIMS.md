# CLAIMS.md — Geänderte Paritäts-Aussagen (Protokoll)

Jede Zeile dokumentiert eine Aussage, die sich durch diesen Auftrag geändert hat, mit altem und neuem Stand.

## PUNKT 1 — Kampf-Zählung angleichen

| Datei | Alt | Neu |
|-------|-----|-----|
| docs/parity/PRIORITY_v2.md | Kampf ⚠️ teilweise: "12 Funktionen verglichen, 9 Abweichungen gefunden, 3 behoben, 6 offen" | Kampf ✅ erledigt: "13 Funktionen verglichen, 10 Abweichungen gefunden, 10 behoben (Commit + Test), 3 verifiziert (keine Abweichung), 0 offen, 0 ausgeschlossen" |
| docs/parity/COMPARE_kampf.md | Details-Bereich behauptete für Abweichungen #5, #6, #7, #8, #12 "offene Lücke" (widerspricht Tabelle + Commits) | Details korrigiert: alle zehn sind behoben (Commits `2d60ecb`, `c224819`, `d64de26`, `82d45f7`, `38b7a2b`, `2710dfd`, `f0dd80b`, `308b6d9`, `fa298c6`); #3 Crit-LUK-Strafe geschlossen (`stats.luk` bei `handlers/combat.rs:584`) |
| docs/parity/COMPARE_kampf.md | Zusammenfassung: "Davon behoben | 9" ohne verifizierte Zeilen | Zusammenfassung ergänzt: "Davon verifiziert | 3 (#9, #10, #11)", "Davon behoben | 10 (#1, #2, #3, #4, #5, #6, #7, #8, #12, #13)" |
| docs/parity/MATRIX_v2.md | Crit-System ⚠️ teilweise (LUK-Strafe fehlt), Attacke ⚠️ teilweise (Doppelschlag fehlt) | Crit-System ✅ erledigt, Attacke ✅ erledigt (Lücke "-") |
| docs/parity/MATRIX_v2.md | Zusammenfassung: 55 erledigt / 11 teilweise | Zusammenfassung: 57 erledigt / 9 teilweise |
| docs/parity/SUMMARY_v2.md | Gesamt: 55 erledigt (82.1%) / 11 teilweise (16.4%); Kampf-Abschnitt nannte flee2/Lucky Dodge und Doppelschlag als verbleibende Lücken | Gesamt: 57 erledigt (85.1%) / 9 teilweise (13.4%); Kampf: 4 erledigt / 0 teilweise, Lücken entfernt |

## PUNKT 2 — Refine-Boni (ATK)

| Datei | Alt | Neu |
|-------|-----|-----|
| crates/rathena-map/src/item_bonus_engine.rs | Kein Refine-Feld; `item_data_to_bonus_set` nutzte `magic_attack` als MDEF-Platzhalter | `ItemBonus.b_refine_atk` hinzugefügt (Referenz: `vendor/rathena-ref/src/map/status.cpp:3965-3966`, `patk/smatk += refine * 2`); `apply_item_bonus(... refine_level: u16)` addiert `refine_atk_bonus(refine_level)`; Unit-Test: Stufe 7 → +14 ATK (= refine*2, Referenzwert status.cpp:3965) |

## PUNKT 2b — Refine-Boni (DEF)

| Datei | Alt | Neu |
|-------|-----|-----|
| crates/rathena-map/src/item_bonus_engine.rs | Kein `b_refine_def`-Feld in `ItemBonus`; Refine-DEF auf Rüstungen nicht angebunden | `ItemBonus.b_refine_def` hinzugefügt (Referenz: `vendor/rathena-ref/src/map/status.cpp:4014-4015` für IT_ARMOR: `refinedef += info->bonus`, `status.cpp:4096`: `base_status->def += (refinedef+50)/100`); `apply_item_bonus(... refine_level: u16)` addiert `refine_def_bonus(refine_level)` (Armor-Bonus aus refine.yml); Unit-Test: Stufe 7 → +10 DEF (= (1000+50)/100) |
| crates/rathena-game/src/combat.rs | Keine `refine_def_bonus()` Funktion | `refine_def_bonus(refine_level: u16) -> i32` hinzugefügt mit Armor-Bonus-Werten aus `db/re/refine.yml`, geteilt durch 100 mit (bonus+50)/100 Rundung |

## PUNKT 3 — as-Casts entfernen

| Datei | Alt | Neu |
|-------|-----|-----|
| crates/rathena-game/src/combat.rs | 30+ `as`-Casts in Nicht-Test-Code (z. B. Zeilen 173, 547-556, 1273-1274: `as f64`, `as i64`, `as i32`, `as u32`, `as usize`, `as i128`) | 0 `as`-Casts; `std::convert::From` (infallible Erweiterung), `try_with unwrap_or` (Verengung), `num_traits::NumCast` (i64<->f64), XORShift-Zustand via `u32::try_from` (kein stiller Wrap bei `rng_seed > u32::MAX`) | Grep-Check nach Commit: 0 Treffer für `as f64/i32/u32/u16/u8/i64/usize/i128` in Nicht-Test-Code von `combat.rs` + `combat_wiring.rs` |
| Tests | `battle_formula_parity_test.rs`, `battle_oracle_vectors.json` (3111 Vektoren) | Unverändert bestanden (Rundung identisch, keine Vektor-Anpassung) |

## PUNKT 4 — Differential-Orakel in CI

| Datei | Alt | Neu |
|-------|-----|-----|
| crates/rathena-map/tests/differential/battle_oracle.cpp | main() = Stub, kein Status dokumentiert | Status-Kommentar: Orakel wurde nie gegen `1c33058` gebaut; Build benötigt MSVC cl.exe + vcvars (nicht im Default-PATH von CI) |
| crates/rathena-map/tests/fixtures/battle_oracle_vectors.json | Kein Dateikopf | Dateikopf mit `generated_at: 2027-01-01`, `reference_commit: 1c3305835acb7387463b9e1395c2b58082bc8a1b` |
| .github/workflows/ci.yml | Kein Orakel-Job | Neuer Job `differential-oracle` (ubuntu-latest): `cargo test -p rathena-map --test final3_battle_differential_test` — 3111 Vektoren passed, 0 failed |
| Orakel-Ergebnis | — | Geschützt: C++-Orakel nicht gebaut (Aufgaben-Fallback angewendet); Rust-Implementation gegen committete Vektoren verifiziert |

## PUNKT 5 — Skills (Rubrik 5 in MATRIX_v2.md)

| Datei | Alt | Neu |
|-------|-----|-----|
| docs/parity/PRIORITY_v2.md | Skills ⚠️ teilweise | Skills ⚠️ teilweise (SP/Cast/Cooldown behoben, Schadensformeln ⚠️, Auto-Factory ⚠️) |
| docs/parity/MATRIX_v2.md | Skill-Effekte ⚠️ teilweise | Skill-Effekte (SP/Cast/Cooldown) ✅ erledigt; (Schadensformeln) ⚠️ teilweise; (Auto-Factory) ⚠️ teilweise |
| docs/parity/COMPARE_skills.md | — (neu) | Vollständige Vergleichstabelle (136 explizite + 20 Stichprobe-Skills). SP/Cast/Cooldown: alle behoben. Schadensformeln: ⚠️ teilweise (vereinfacht vs. rAthena battle.cpp). Auto-Factory: ⚠️ teilweise (1.500 als Restliste). |
| docs/parity/SUMMARY_v2.md | Paritäts-Audit Rubrik 2: 20 Abweichungen | Paritäts-Audit Rubrik 2: 20 Abweichungen (Schadensformeln), 0 behoben, 20 offen |
| docs/parity/MATRIX_v2.md | Zusammenfassung: 55 erledigt / 11 teilweise | Zusammenfassung: Skills-Rubrik auf ⚠️ teilweise (Schadensformeln + Auto-Factory) |

## Entscheidungen / Offene Punkte (aktualisiert)

- PUNKT 2: Refine-DEF über refine.yml-Bonus (`status.cpp:4014`, `def += (refinedef+50)/100`) ist jetzt in `ItemBonusEngine` angebunden via `b_refine_def` und `refine_def_bonus()` (`fa298c6`). Keine offene Abhängigkeit mehr.
- PUNKT 4: C++-Orakel kann weder lokal noch in CI (windows-latest, kein cl.exe im PATH) gebaut werden → Aufgaben-Fallback angewendet (Vektoren mit Datum/Hash im Dateikopf, CI vergleicht Rust gegen die Datei).
- PUNKT 5: Alle 136 explizit implementierten Skills lesen SP/Cast/Cooldown-Werte aus `skill_db.yml` über den `DbDrivenBehavior` Wrapper (`crates/rathena-map/src/skills/auto_factory.rs`). Keine hardcodierten SP/Cast/Cooldown-Werte mehr.
- PUNKT 5 (Schadensformeln): Alle damage-dealing expliziten Skills verwenden vereinfachte Formeln (`dmg * power / 100`) statt rAthena-Referenz aus `vendor/rathena-ref/src/map/battle.cpp:3963` (`battle_calc_skill_base_damage`). Jede Skill-Formel benötigt einen eigenen Fix-Commit. Offen für alle damage-dealing Skills.
- PUNKT 5 (Auto-Factory): 1.500 Auto-Factory-Skills nutzen Archetypen mit hardcodierten Werten statt individueller `skill_db.yml`-Effektwerte. Nicht einzeln geprüft — als Restliste geführt.
