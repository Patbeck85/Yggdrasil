# REM-5 — Missing Builtin Script Commands

**Status:** REM-5.2c implemented — 65 commands added across item/equip/refine/card/shop/storage/string/array/math/misc. REM-5.2d next.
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

## REM-5.2c — Completed (this step)

Implemented **65** builtin commands with real `ScriptHost`/VM logic (no `Ok(0)` stubs), each verified by unit tests using the shared `MockScriptHost` call log:

**Items / Equip / Refine / Cards (17):** getiteminfo, getitemname, getitemslots, countitem2, getequipid, getequipname, getequipcardid, getequipcardcnt, getequipisenableref, getequipisequiped, getequiparmorlv, getequipweaponlv, getequiprefinecost, getequiprefinerycnt, getequippercentrefinery, getequiprandomoption, refineui

**Shop / Vending / CashShop / Storage / Barter (9):** callshop, npcshopadditem, npcshopattach, npcshopdelitem, npcshopupdate, searchstores, guildopenstorage, guildopenstorage_log, getgroupitem

**String / Array / Math / Bitwise / Time / Misc-Helper (39):** sprintf, compare, getmapxy, getskilllv, getexp, getcharid, getpartnerid, getguildmaster, getguildalliance, getgdskilllv, getattachedrid, getbrokenid, getfreecell, getsavepoint, getpartyleader, getpartymember, getpartyname, getmercinfo, getnameditem, distance, checkoption, checkre, checkriding, checkcell, checkwall, checkwug, checkfalcon, checkdragon, is_function, is_guild_leader, is_party_leader, ismounting, jobcanentermap, eaclass, roclass, debugmes, logmes, errormes, freeloop

**ScriptHost extension:** 48 new host operations added to `crate::script_host::ScriptHost` (default `NotSupported`, dependency-free from `rathena-map`), e.g. `get_item_info`, `count_item_2`, `get_equip_id`, `get_equip_name`, `get_equip_card_id`, `refine_ui`, `call_shop`, `npc_shop_add_item`, `search_stores`, `guild_open_storage`, `get_group_item`, `get_skill_lv`, `get_exp`, `get_char_id`, `get_map_xy`, `check_option`, `check_cell`, `check_wall`, `is_function`, `job_can_enter_map`, `get_ea_class` …

**Parameter structs (hygiene):** `SpawnMonsterParams`, `CloneParams`, `MapAnnounceParams`, `AreaWarpParams`, `InstanceEnterParams`, `InstanceAnnounceParams`, `CountItem2Params` replace all `#[allow(clippy::too_many_arguments)]` suppressions in `script_host.rs` — the methods now take a single struct instead of 7+ scalar parameters.

**Registry hygiene:** removed duplicate `register` calls for `set`/`getd`/`setd`/`getitem`/`getitem2`/`delitem` (second insertions silently shadowed the first in the `HashMap`).

**Result:** active builtins 157 → 222; missing builtin commands 194 → 129.

## Next Step (REM-5.2d)

Implement the next ~65 of the remaining 129 missing builtin commands (e.g. agitcheck, areapercentheal, consumeitem, getcastledata, mapwarp, savepoint, soundeffect, strnpcinfo, unloadnpc, viewpoint — see the corpus unknown-command list), then re-run the corpus test to confirm the missing-command count drops further.

## Method

Same as REM-5.2a / REM-5.2b: every new command must call real `ScriptHost` trait methods or perform real VM logic — no empty `Ok(0)` dummies. Every new command requires unit tests over a `MockScriptHost` verifying argument passing and return values. All quality gates (`check_gates.ps1`) must pass (Exit 0) before committing.

