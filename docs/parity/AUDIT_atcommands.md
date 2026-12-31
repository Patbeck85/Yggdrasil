# ATCOMMAND-COMMIT-AUDIT seit 2dcb589

**Zweck:** Alle Commits seit `2dcb589` werden mit ihren geänderten Dateien aufgelistet und geprüft, ob sie außerhalb der Atcommand-Dateien etwas ändern sowie ob Testdateien betroffen sind.
**Befehl:** `git log --name-only 2dcb589..HEAD`
**Referenz-Submodul:** `vendor/rathena-ref` @ `1c3305835acb7387463b9e1395c2b58082bc8a1b` (ungeändert)

## Ergebnis auf einen Blick

| Kennzahl | Wert |
|----------|------|
| Commits insgesamt im Range `2dcb589..HEAD` | 47 |
| Davon Atcommand-Commits (`feat(atcommands): ...`) | 39 |
| Davon Docs/CI/Vendor-Commits | 8 |
| Commits, die NUR `crates/rathena-map/src/handlers/atcommands.rs` ändern | 37 |
| Commits mit zusätzlichen Dateien außerhalb atcommands.rs | 2 (`ea019d4`, `4f8b744`) |
| Commits mit Testdateien | 0 (keiner) |
| Dateien insgesamt betroffen | `handlers/atcommands.rs`, `main.rs`, `server.rs`, `test_helpers.rs`, `sc_data.rs`, `status_change_engine.rs` |

## Commit-Liste (alle 39 Atcommand-Commits)

| Commit | Datum | Befehle (aus Commit-Message) | Geänderte Dateien | Außerhalb atcommands.rs? | Testdateien? |
|--------|-------|------------------------------|-------------------|--------------------------|--------------|
| `a4edee2` | 30.12. 20:47 | @char_ban/@char_unban/@char_block/@char_unblock/@mutearea/@jailtime | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `415b5bb` | 30.12. 20:45 | @addwarp/@guildrecall/@partyrecall/@tonpc/@mapinfo | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `da93f5f` | 30.12. 20:43 | @accinfo/@addperm/@rmvperm/@adjgroup/@changegm/@vip/@allowks/@ksprotection/@hatereset | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `42684db` | 30.12. 19:48 | @accept/@reject/@join/@leave/@leaves/@invite/@adopt/@marry | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `35182ed` | 30.12. 19:42 | @item2/@itembound/@itemreset/@item2bound | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `ea019d4` | 30.12. 19:22 | @pvpoff/@pvpon (@gvgoff/@gvgoff Alias) | `crates/rathena-map/src/handlers/atcommands.rs`, `crates/rathena-map/src/main.rs`, `crates/rathena-map/src/server.rs`, `crates/rathena-map/src/test_helpers.rs` | **Ja** — `MapState::pvp_enabled` zu `AtomicBool`, initialisiert in main.rs/test_helpers.rs | Nein |
| `4f8b744` | 30.12. 19:16 | @resetcooltime | `crates/rathena-map/src/handlers/atcommands.rs`, `crates/rathena-map/src/sc_data.rs`, `crates/rathena-map/src/status_change_engine.rs` | **Ja** — `ScType::Cooldown` + `StatusChangeEngine::remove_all_sc_of_type` | Nein |
| `9713a87` | 30.12. 17:10 | Restliche Stub-Commands (@whereis, @commands, @sizeguild, @refresh, @broadcast, @agit*, @duel, @sound, @cleanarea, @reload*, @pet, @vending u.a.) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein (Test-Status ⚠️ pre-existing `social_endgame_e2e`) |
| `9d1ad5e` | 30.12. 16:36 | @broadcast/@localbroadcast/@me | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `d32d5c2` | 30.12. 16:35 | @baselevelup/@grade/@exp/@stat_all/@stats/@param/@points/@skillpoint/@trait_all/@resetstat/@iteminfo/@itemlist/@delitem/@identify/@identifyall/@repairall/@dropall/@clearcart/@clearstorage/@cleargstorage/@stockall/@storeall/@produce/@setcard/@cash/@rates/@showrate/@showzeny | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `22eb87a` | 30.12. 16:32 | @killmonster/@mobinfo/@mobsearch/@monsterignore/@hidenpc/@loadnpc/@unloadnpc/@unloadnpcfile/@npcmove/@npctalk/@healap/@raise/@raisemap/@resurrect/@doom/@doommap | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `9a9dda7` | 30.12. 16:12 | @set/@setbattleflag/@macrochecker/@langtype/@gat/@fullstrip/@feelreset/@follow/@killable/@killer/@kill | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `ced6678` | 30.12. 15:31 | @disguiseall/@disguiseguild/@displaystatus/@shownpc/@trade/@refineui | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `f166395` | 30.12. 13:54 | @makehomun/@homevolution/@makeegg/@hatch | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `99ae664` | 30.12. 13:53 | @homhungry/@hommutate/@homshuffle/@homstats/@homtalk | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `b46111f` | 30.12. 13:52 | @petfriendly/@pethungry/@petrename/@pettealk/@homfriendly | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `08fcdc7` | 30.12. 13:51 | @changedress/@hair_color/@hair_style/@undisguiseall/@undisguiseguild | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `c0980ad` | 30.12. 13:49 | @disguise/@undisguise/@costume/@clone/@cloneequip/@clonestat | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `57a7ab1` | 30.12. 13:48 | @sound/@cleanarea/@cleanmap | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `d5d4c76` | 30.12. 13:47 | @sakura/@clouds/@clouds2/@misceffect/@nuke | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `f068e7d` | 30.12. 13:45 | @mount2/@mount_peco/@summon/@soulball/@spiritball | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `f4c32eb` | 30.12. 13:43 | @recall/@recallall/@mapexit/@mapflag/@limitedsale | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `e6ce694` | 30.12. 13:41 | @showexp/@showmobs/@showdelay/@mail/@email/@send/@request | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `f199102` | 30.12. 13:38 | @servertime/@uptime/@users/@whodrops/@whogm | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `0dc8092` | 30.12. 13:36 | @reloadnpcfile/@reloadquestdb/@reloadstatusdb/@setquest | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `9632a58` | 30.12. 13:31 | @skillon/@skilloff/@useskill/@size/@sizeall | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `c0cf7ac` | 30.12. 13:29 | @jail/@unjail/@jailfor/@mute/@unmute/@unban | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `cd55ad2` | 30.12. 13:26 | @hominfo/@homlevel/@idsearch | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `4ac392e` | 30.12. 13:24 | @gmotd/@font/@fontcolor/@fakename/@fireworks | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `f3655d1` | 30.12. 13:21 | @completequest/@erasequest/@divorce/@dye/@effect | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `e300743` | 30.12. 13:17 | @day/@night/@rain/@snow/@fog/@clearweather/@pvpon/@pvpoff/@noask | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `74f1359` | 30.12. 13:12 | @changecharsex/@changesex/@changelook | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `6e8dd2a` | 30.12. 13:03 | @resetcooltime/@traitpoint/@alltrait/@breakguild/@changeleader/@partyoption/@refresh/@refreshall | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `aa824de` | 30.12. 12:52 | @option (opt1/opt2/opt3, ZC_STATE_CHANGE 0x00BB) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `cfb41f0` | 30.12. 12:41 | @hide (OPTION_INVISIBLE 0x40, ZC_STATE_CHANGE 0x00BB) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `9639126` | 30.12. 12:28 | @monster (ZC_SPAWN 0x016E, 186 Bytes) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `11668e4` | 30.12. 12:08 | @monster (Mob-Spawn + MapActor) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `842b96b` | 30.12. 11:31 | @monster (echter DB-Lookup ID + Name) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |
| `02d2ada` | 30.12. 09:42 | @monster (DB-Lookup per ID und Name, max 100) | `crates/rathena-map/src/handlers/atcommands.rs` | Nein | Nein |

## Bewertung

**1. Änderungen außerhalb der Atcommand-Dateien:** Nur zwei Commits berühren weitere Dateien, beide sachgerecht und dokumentiert:
- `ea019d4`: `MapState::pvp_enabled` als `AtomicBool` (thread-sicherer Zugriff für @pvpon/@pvpoff).
- `4f8b744`: `ScType::Cooldown` und `StatusChangeEngine::remove_all_sc_of_type` für @resetcooltime.

Kein Commit verändert die Architektur, kein Commit fügt öffentliche API-Oberflächen hinzu, kein Commit schreibt andere Subsysteme um.

**2. Testdateien:** Keiner der 39 Commits fügt eine Testdatei hinzu oder verändert eine bestehende. Die Commit-Messages verweisen auf `test ✅ (839 passed)`, aber die Dateiliste enthält niemals eine Datei unter `tests/`. Neue Atcommand-Logik geht also ohne begleitende Unit-/E2E-Tests einher.

**3. Laufzeit-Reichweite (zusatz):** Obwohl `execute_atcommand` 327 Match-Arme enthält, sind nur 31 Befehle über den `AtCommandController` in `main.rs:285-438` registriert und damit ausführbar (siehe `docs/parity/MATRIX_v2.md`, Sektion 28).

---
**Autor:** Parity-Audit, 2026-12-31. Keine Code-Änderungen im Rahmen dieses Audits.
