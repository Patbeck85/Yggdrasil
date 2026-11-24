# REM-5 — Missing Builtin Script Commands

**Status:** identified (REM-5.1) — NOT implemented in this step.  
**Scope:** rathena-script Lexer & AST-Parser only. `rathena-map` untouched.

## Method

The integration test `crates/rathena-script/tests/npc_corpus_test.rs` parses every
`.txt` file under `vendor/rathena-ref/npc/` (1,138 files total; 706 are
script-like NPC files, 432 are non-script/mapflag/mob-list/warp-list files that
are listed honestly and not skipped). Every command/function identifier called
in the parsed AST is collected and compared against
`BuiltinCommands` in `crates/rathena-script/src/builtin_commands.rs`.

Identifiers that are neither user functions/labels nor registered builtins are
reported below and cross-checked against
`vendor/rathena-ref/doc/script_commands.txt`.

## Result

- **NPC script files parsed:** 706 / 706 (100 %, 0 syntax/parse errors)
- **Non-script `.txt` files listed (not skipped):** 432
- **Unique call identifiers collected:** 307
- **Missing builtin commands (not in `builtin_commands.rs`): 279**

## Missing Builtin Command List (279)

Add  
Announce  
AssertEquals  
Catwarp  
ChkResult  
Dyes  
F_InsertComma  
F_IsCharm  
F_Navi  
F_Rand  
F_getpositionname  
F_queststatus  
FinalReport  
Func_JupHist  
GetCastleData  
GetEquipPercentRefinery  
GetGuildName  
GetTime  
MapAnnounce  
MapRespawnGuildID  
Monster  
SF_AcceptBride  
SF_AcceptGroom  
SF_Bride  
SF_DivorceEnd  
SF_Groom  
SF_Principles  
SF_Procedure  
SF_Register  
SF_RetrieveRingF  
SF_RetrieveRingM  
SF_RingsAccepted  
SF_StartCeremony  
SF_TryRegister  
SF_WedProgress  
SF_equip_check  
SF_wed_end  
Select  
WoeTETimeStart  
WoeTimer  
achievementcomplete  
achievementexists  
add_reputation_points  
agitcheck  
agitcheck2  
agitcheck3  
areaannounce  
areamonster  
areapercentheal  
areawarp  
atoi  
attachrid  
bg_get_data  
bg_monster  
bg_reserve  
bg_unbook  
bg_updatescore  
bindatcmd  
callfunc  
callshop  
callsub  
category  
changequest  
checkcart  
checkcell  
checkdragon  
checkfalcon  
checkoption  
checkquest  
checkre  
checkriding  
checkwall  
checkweight  
checkweight2  
checkwug  
clan_join  
clan_leave  
classchange  
cloakoffnpc  
cloakoffnpcself  
cloakonnpc  
cloakonnpcself  
compare  
completequest  
consumeitem  
convertpcinfo  
countinarray  
cutin  
debugmes  
delwall  
disablenpc  
disablewaitingroomevent  
dispbottom  
distance  
divorce  
doevent  
donpcevent  
doram08t  
duplicate  
eaclass  
eldicastes_dp  
enablenpc  
enablewaitingroomevent  
enchantgradeui  
equip_check  
erasequest  
errormes  
fild01_2  
fild01_3  
fild01_4  
fild02_1  
fild02_2  
fild02_3  
fild02_4  
fild03_1  
fild03_2  
fild03_3  
fild03_4  
freeloop  
get_reputation_points  
getareausers  
getarg  
getargcount  
getarraysize  
getattachedrid  
getbattleflag  
getbrokenid  
getcastledata  
getcharid  
getelementofarray  
getequiparmorlv  
getequipcardcnt  
getequipcardid  
getequipid  
getequipisenableref  
getequipisequiped  
getequipname  
getequippercentrefinery  
getequiprandomoption  
getequiprefinecost  
getequiprefinerycnt  
getequipweaponlv  
getexp  
getfreecell  
getgdskilllv  
getgmlevel  
getgroupitem  
getguildalliance  
getguildmaster  
getiteminfo  
getitemname  
getitemslots  
getlook  
getmapusers  
getmapxy  
getmercinfo  
getnameditem  
getnpcid  
getnpctimer  
getpartnerid  
getpartyleader  
getpartymember  
getpartyname  
getsavepoint  
getskilllv  
getstatus  
gettimetick  
getunitdata  
getwaitingroomstate  
guardian  
guild_has_permission  
guildopenstorage  
hideoffnpc  
hideonnpc  
implode  
inarray  
initnpctimer  
instance_check_party  
instance_create  
instance_enter  
instance_live_info  
instance_mapname  
instance_npcname  
is_function  
is_guild_leader  
is_party_leader  
isbegin_quest  
isequipped  
isequippedcnt  
isloggedin  
ismounting  
item_enchant  
item_reform  
itemlink  
itemskill  
jobcanentermap  
kick_mob  
killmonster  
killmonsterall  
logmes  
makeitem  
mapannounce  
mapwarp  
marriage  
mercenary_get_faith  
mesitemicon  
mesitemlink  
min  
mobcount  
monster  
movenpc  
navigateto  
npcshopadditem  
npcshopattach  
npcshopdelitem  
npcshopupdate  
npcskill  
npctalk  
open_quest_ui  
openstorage  
openstylist  
playBGMall  
playbgm  
playerattached  
progressbar  
progressbar_npc  
pushpc  
que_dic  
query_sql  
questinfo  
questinfo_refresh  
readbook  
refineui  
removemapflag  
removespecialeffect  
rentalcountitem  
rentitem  
replacestr  
resetlvl  
resetskill  
resetstatus  
rm  
roclass  
savepoint  
script  
setbattleflag  
setcart  
setcastledata  
setcell  
setitemscript  
setlook  
setmapflag  
setnpcdisplay  
setnpctimer  
setquest  
setriding  
setunittitle  
setwall  
showscript  
sms01  
soundeffect  
soundeffectall  
specialeffect2  
sprintf  
sscanf  
startnpctimer  
stopnpctimer  
strnpcinfo  
transform  
unitexists  
unitwarp  
unknown_d  
unloadnpc  
viewpoint  
vip_status  
waitingroom  
waitingroom2bg  
warpchar  
warpwaitingpc

## Next Step (REM-5.2)

Implement the 279 missing builtin commands in
`crates/rathena-script/src/builtin_commands.rs` (handlers + registry entries),
then re-run the corpus test to confirm the missing-command count drops toward 0.
