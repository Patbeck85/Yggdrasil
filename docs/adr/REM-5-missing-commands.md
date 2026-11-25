# REM-5 — Missing Builtin Script Commands

**Status:** REM-5.2b implemented — 44 commands added across mob/map/instance/npc (REM-5.2c remaining).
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

## REM-5.2c — Remaining (194 commands)

The corpus test (`npc_corpus_test.rs`) parses all script-like NPC files and collects every command identifier called in the AST, comparing it against `BuiltinCommands` in `crates/rathena-script/src/builtin_commands.rs`.

**Result (after REM-5.2b):**
- **NPC script files parsed:** 100 %, 0 syntax/parse errors
- **Unique call identifiers collected:** 310
- **Active builtins (`BuiltinCommands::len()`):** 157
- **Missing builtin commands:** 194

## Method

Same as REM-5.2a / REM-5.2b: every new command must call real `ScriptHost` trait methods or perform real VM logic — no empty `Ok(0)` dummies. Every new command requires unit tests over a `MockScriptHost` verifying argument passing and return values. All quality gates (`check_gates.ps1`) must pass (Exit 0) before committing.

## Next Step (REM-5.2c)

Implement the remaining 194 missing builtin commands in `crates/rathena-script/src/builtin_commands.rs` (handlers + registry entries), then re-run the corpus test to confirm the missing-command count drops toward 0.
