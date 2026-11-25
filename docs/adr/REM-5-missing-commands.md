# REM-5 — Missing Builtin Script Commands

**Status:** REM-5.2e implemented — alle restlichen Corpus-Builtins implementiert, Corpus-Gate auf 0 Unbekannte geschärft. `rathena-map` unberührt. REM-5.3 (Verdrahtung in `rathena-map`) steht als Nächstes an.
**Scope:** rathena-script Lexer & AST-Parser + builtin command handlers. `rathena-map` untouched.

## REM-5.2a — Completed

Implemented ~80 builtin commands with real logic (no `Ok(0)` stubs), each with unit tests:

**Dialog/UI (17):** announce, areaannounce, cutin, dispbottom, emotion, mesitemicon, mesitemlink, npctalk, showscript, specialeffect, specialeffect2, disguise, undisguise, waitingroom, warpchar, + close2 (ScriptHost-aware)

**Player/Stats/Job/Heal/Status (22):** heal, percentheal, statusup, dead, skillpoint, baselevel, joblevel, getstatus, setlook, getlook, setcart, setbattleflag, getbattleflag, getgmlevel, isloggedin, charid, partyid, guildid, strcharinfo, convertpcinfo, checkweight, checkweight2, add_reputation_points, get_reputation_points

**Items/Equip/Zeny/Weight (15):** getitem, getitem2, delitem, countitem, equip, unequip, isequipped, isequippedcnt, makeitem, itemlink, item_enchant, item_reform, itemskill, rentitem, rentalcountitem, + checkcart

**Quest/Vars/Arrays/String/Math/Time (26):** set, getd, setd, getvariableofnpc, getarraysize, getelementofarray, countinarray, inarray, implode, sprintf, sscanf, replacestr, atoi, getarg, getargcount, gettime, gettimetick, min, max, strcmp, strlen, substr, questinfo, questinfo_refresh, changequest, erasequest, setquest, checkquest, isbegin_quest, openstorage, attachrid, bindatcmd, callfunc, callsub

**VM hardening (tested):** while(1){} gas-limit exhaustion, close2 (client dialog closes, server-side script continues), sleep2 + rider_exists disconnect detection after wakeup.

## REM-5.2b — Completed (this step)

Implemented **44** builtin commands across the mob/map/instance/npc categories with real ScriptHost-trait logic (no `Ok(0)` stubs), each verified by unit tests using a `MockScriptHost` that records argument passing and asserts return values.

**Mob / Spawn / Kill (13):** monster, areamonster, killmonster, killmonsterall, mobcount, strmobinfo, getmobdrops, clone, summon, unitkill, unitwarp, getunitdata, setunitdata

**Map / Warp / Instance (15):** mapannounce, areawarp, warpwaitingpc, setmapflag, removemapflag, getmapflag, getmapusers, getareausers, instance_create, instance_enter, instance_destroy, instance_mapname, instance_id, instance_npcname, instance_announce
*(warp, warpparty, warpguild were already registered in REM-5.2a)*

**NPC Control & Timer (16):** enablenpc, disablenpc, hideonnpc, hideoffnpc, donpcevent, doevent, initnpctimer, startnpctimer, stopnpctimer, setnpctimer, getnpctimer, attachnpctimer, detachnpctimer, getnpcid, delwaitingroom, getwaitingroomstate
*(waitingroom was already registered in REM-5.2a)*

**ScriptHost extension:** 42 new host operations added to `crate::script_host::ScriptHost` (default `NotSupported`, dependency-free from `rathena-map`), e.g. `spawn_monster`, `kill_monster`, `mob_count`, `map_announce`, `area_warp`, `instance_create`, `instance_enter`, `instance_mapname`, `enable_npc`, `do_event`, `init_npc_timer`, `get_npc_id`, `warp_waiting_pc`, …

## REM-5.2c — Completed

Implemented **65** builtin commands with real `ScriptHost`/VM logic (no `Ok(0)` stubs), each verified by unit tests using the shared `MockScriptHost` call log:

**Items / Equip / Refine / Cards (17):** getiteminfo, getitemname, getitemslots, countitem2, getequipid, getequipname, getequipcardid, getequipcardcnt, getequipisenableref, getequipisequiped, getequiparmorlv, getequipweaponlv, getequiprefinecost, getequiprefinerycnt, getequippercentrefinery, getequiprandomoption, refineui

**Shop / Vending / CashShop / Storage / Barter (9):** callshop, npcshopadditem, npcshopattach, npcshopdelitem, npcshopupdate, searchstores, guildopenstorage, guildopenstorage_log, getgroupitem

**String / Array / Math / Bitwise / Time / Misc-Helper (39):** sprintf, compare, getmapxy, getskilllv, getexp, getcharid, getpartnerid, getguildmaster, getguildalliance, getgdskilllv, getattachedrid, getbrokenid, getfreecell, getsavepoint, getpartyleader, getpartymember, getpartyname, getmercinfo, getnameditem, distance, checkoption, checkre, checkriding, checkcell, checkwall, checkwug, checkfalcon, checkdragon, is_function, is_guild_leader, is_party_leader, ismounting, jobcanentermap, eaclass, roclass, debugmes, logmes, errormes, freeloop

**ScriptHost extension:** 48 new host operations added to `crate::script_host::ScriptHost` (default `NotSupported`, dependency-free from `rathena-map`), e.g. `get_item_info`, `count_item_2`, `get_equip_id`, `get_equip_name`, `get_equip_card_id`, `refine_ui`, `call_shop`, `npc_shop_add_item`, `search_stores`, `guild_open_storage`, `get_group_item`, `get_skill_lv`, `get_exp`, `get_char_id`, `get_map_xy`, `check_option`, `check_cell`, `check_wall`, `is_function`, `job_can_enter_map`, `get_ea_class` …

**Parameter structs (hygiene):** `SpawnMonsterParams`, `CloneParams`, `MapAnnounceParams`, `AreaWarpParams`, `InstanceEnterParams`, `InstanceAnnounceParams`, `CountItem2Params` replace all `#[allow(clippy::too_many_arguments)]` suppressions in `script_host.rs` — the methods now take a single struct instead of 7+ scalar parameters.

**Registry hygiene:** removed duplicate `register` calls for `set`/`getd`/`setd`/`getitem`/`getitem2`/`delitem` (second insertions silently shadowed the first in the `HashMap`).

**Result:** active builtins 157 → 222; missing builtin commands 194 → 129.

## REM-5.2d — Completed (this step)

Implemented **64** builtin commands with real `ScriptHost`/VM logic (no `Ok(0)` stubs), each verified by unit tests using the shared `MockScriptHost` call log:

**Guild / WoE / Castle / Battleground / Clan (15):** agitcheck, agitcheck2, agitcheck3, bg_get_data, bg_monster, bg_reserve, bg_unbook, bg_updatescore, clan_join, clan_leave, getcastledata, setcastledata, guardian, mapwarp, woetimer

**Quest / Achievement / Navigation / VIP / Misc (11):** achievementcomplete, achievementexists, completequest, navigateto, open_quest_ui, openstylist, readbook, savepoint, waitingroom2bg, vip_status, classchange

**Misc / Status / Skill / Equip / Pet / Homun / Merc / Elemental (38):** cloakoffnpc, cloakoffnpcself, cloakonnpc, cloakonnpcself, consumeitem, delwall, divorce, eldicastes_dp, equip_check, kick_mob, mercenary_get_faith, movenpc, npcskill, playbgm, playBGMall, playerattached, progressbar, progressbar_npc, pushpc, removespecialeffect, resetlvl, resetskill, resetstatus, rm, setcell, setitemscript, setnpcdisplay, setunittitle, setwall, soundeffect, soundeffectall, strnpcinfo, transform, unitexists, unloadnpc, viewpoint, disablewaitingroomevent, enablewaitingroomevent

**ScriptHost extension:** 64 new host operations added to `crate::script_host::ScriptHost` (default `NotSupported`, dependency-free from `rathena-map`), each with a dedicated parameter struct (e.g. `BgGetDataParams`, `ClanJoinParams`, `GetCastleDataParams`, `ViewpointParams`, …) — no `#[allow(clippy::too_many_arguments)]` suppressions.

**Result:** active builtins 222 → 286; missing builtin commands 129 → 65.

## REM-5.2e — Completed (this step)

Implemented the remaining corpus builtin commands so that the npc corpus reports 0 unknown commands, and hardened `crates/rathena-script/tests/npc_corpus_test.rs` GATE 3 to hard-fail on any parse error or unknown script command.

**Real missing rathena builtins implemented (10):** getguildname, maprespawnguildid, marriage, query_sql, setriding, areapercentheal, enchantgradeui, guild_has_permission, instance_check_party, instance_live_info — each with real `ScriptHost`/VM logic (no `Ok(0)` stubs, no `#[allow]`), each covered by unit tests over `MockScriptHost`.

**Corpus gate hard switched:** `npc_corpus_test.rs` now fails hard on any parse error AND on any unimplemented rathena command invoked by the corpus. Matching is case-insensitive; `function`-defined user functions, top-level directive artefacts (`duplicate`, `script`, …) and external user functions not present in `vendor/rathena-ref/doc/script_commands.txt` are excluded.

**Result:** active builtins 286 → 296; missing builtin commands 65 → 55; npc corpus unknown commands 66 → 0 (1138/1138 NPCs: 0 Parse-Errors, 0 Unknown Commands).

Remaining `script_commands.txt` commands that do not occur in the npc corpus are not forced into builtins here (they are either external user functions, top-level directives, or rarely-used reference commands); they are tracked for REM-5.3 / follow-up work.

## Next Step (REM-5.3)
Verdrahtung der Script-Befehle in `rathena-map` (NPC-Interaktion, Warp, Monster, Instance, …) an die reale Map-Server-Logik.

## Method

Same as REM-5.2a / REM-5.2b / REM-5.2c: every new command must call real `ScriptHost` trait methods or perform real VM logic — no empty `Ok(0)` dummies. Every new command requires unit tests over a `MockScriptHost` verifying argument passing and return values. All quality gates (`check_gates.ps1`) must pass (Exit 0) before committing.

