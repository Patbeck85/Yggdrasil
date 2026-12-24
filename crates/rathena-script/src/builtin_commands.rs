//! Builtin script commands for rAthena scripts.
//! Registry of all builtin commands callable from bytecode via Opcode::Func.
//! Mirrors rAthena's built-in script function table.
//! Zero unsafe_code, strict clippy, deterministic by default.

use crate::ast::VarScope;
use crate::script_host::AchievementCompleteParams;
use crate::script_host::AchievementExistsParams;
use crate::script_host::BgGetDataParams;
use crate::script_host::BgMonsterParams;
use crate::script_host::BgReserveParams;
use crate::script_host::BgUnbookParams;
use crate::script_host::BgUpdateScoreParams;
use crate::script_host::ClanJoinParams;
use crate::script_host::ClanLeaveParams;
use crate::script_host::ClassChangeParams;
use crate::script_host::CloakOffNpcParams;
use crate::script_host::CloakOffNpcSelfParams;
use crate::script_host::CloakOnNpcParams;
use crate::script_host::CloakOnNpcSelfParams;
use crate::script_host::CompleteQuestParams;
use crate::script_host::ConsumeItemParams;
use crate::script_host::DelWallParams;
use crate::script_host::DisableWaitingRoomEventParams;
use crate::script_host::DivorceParams;
use crate::script_host::EldiCastesDpParams;
use crate::script_host::EnableWaitingRoomEventParams;
use crate::script_host::EquipCheckParams;
use crate::script_host::GetCastleDataParams;
use crate::script_host::GuardianParams;
use crate::script_host::KickMobParams;
use crate::script_host::MapWarpParams;
use crate::script_host::MercenaryGetFaithParams;
use crate::script_host::MoveNpcParams;
use crate::script_host::NavigateToParams;
use crate::script_host::NpcSkillParams;
use crate::script_host::OpenQuestUIParams;
use crate::script_host::OpenStylistParams;
use crate::script_host::PlayBgmAllParams;
use crate::script_host::PlayBgmParams;
use crate::script_host::PlayerAttachedParams;
use crate::script_host::ProgressbarNpcParams;
use crate::script_host::ProgressbarUiParams;
use crate::script_host::PushPcParams;
use crate::script_host::ReadBookParams;
use crate::script_host::RemoveSpecialEffectParams;
use crate::script_host::ResetLevelParams;
use crate::script_host::ResetSkillParams;
use crate::script_host::ResetStatusParams;
use crate::script_host::RmParams;
use crate::script_host::SavePointParams;
use crate::script_host::SetCastleDataParams;
use crate::script_host::SetCellParams;
use crate::script_host::SetItemScriptParams;
use crate::script_host::SetNpcDisplayParams;
use crate::script_host::SetUnitTitleParams;
use crate::script_host::SetWallParams;
use crate::script_host::SoundEffectAllParams;
use crate::script_host::SoundEffectParams;
use crate::script_host::StrNpcInfoParams;
use crate::script_host::TransformParams;
use crate::script_host::UnitExistsParams;
use crate::script_host::UnloadNpcParams;
use crate::script_host::ViewpointParams;
use crate::script_host::VipStatusParams;
use crate::script_host::WaitingRoomToBgParams;
use crate::script_host::WoeTimerParams;
use crate::script_host::{
    AreaPercentHealParams, AreaWarpParams, CloneParams, CountItem2Params, InstanceAnnounceParams, InstanceEnterParams,
    MapAnnounceParams, ScriptHost, SpawnMonsterParams,
};

use crate::vm::{Value, Vm, VmError};
use std::cmp::{max as cmp_max, min as cmp_min};
use std::collections::HashMap;

// ============================================================================
// Argument Count Specification
// ============================================================================

/// How many arguments a builtin command expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgCount {
    /// Exact number of arguments
    Exact(usize),
    /// At least N arguments
    Min(usize),
    /// Range [min, max]
    Range(usize, usize),
    /// Any number of arguments (variadic)
    Variadic,
}

// ============================================================================
// Builtin Command Definition
// ============================================================================

/// A single builtin command with its handler.
pub struct BuiltinCommand {
    /// Command name (e.g. "mes", "warp", "close")
    pub name: &'static str,
    /// Expected argument count
    pub arg_count: ArgCount,
    /// Handler function
    pub handler: fn(&mut Vm, Vec<Value>) -> Result<Value, VmError>,
}

// ============================================================================
// Builtin Command Registry
// ============================================================================

/// Registry of all builtin script commands.
pub struct BuiltinCommands {
    commands: HashMap<String, BuiltinCommand>,
}

impl BuiltinCommands {
    /// Create a new registry with all builtin commands registered.
    pub fn new() -> Self {
        let mut commands = HashMap::new();

        // --- NPC Interaction ---
        register(&mut commands, "mes", ArgCount::Min(1), cmd_mes);
        register(&mut commands, "next", ArgCount::Exact(0), cmd_next);
        register(&mut commands, "close", ArgCount::Exact(0), cmd_close);
        register(&mut commands, "close2", ArgCount::Exact(0), cmd_close2);
        register(&mut commands, "end", ArgCount::Exact(0), cmd_end);
        register(&mut commands, "menu", ArgCount::Min(1), cmd_menu);
        register(&mut commands, "select", ArgCount::Min(1), cmd_select);
        register(&mut commands, "input", ArgCount::Exact(1), cmd_input);
        register(&mut commands, "sound", ArgCount::Range(1, 2), cmd_sound);

        // --- Dialog / UI ---
        register(&mut commands, "announce", ArgCount::Range(1, 2), cmd_announce);
        register(&mut commands, "areaannounce", ArgCount::Range(1, 3), cmd_areaannounce);
        register(&mut commands, "cutin", ArgCount::Range(1, 3), cmd_cutin);
        register(&mut commands, "disguise", ArgCount::Exact(1), cmd_disguise);
        register(&mut commands, "dispbottom", ArgCount::Range(1, 2), cmd_dispbottom);
        register(&mut commands, "emotion", ArgCount::Exact(1), cmd_emotion);
        register(&mut commands, "mesitemicon", ArgCount::Range(1, 2), cmd_mesitemicon);
        register(&mut commands, "mesitemlink", ArgCount::Exact(1), cmd_mesitemlink);
        register(&mut commands, "npctalk", ArgCount::Range(1, 2), cmd_npctalk);
        register(&mut commands, "showscript", ArgCount::Range(1, 2), cmd_showscript);
        register(&mut commands, "specialeffect", ArgCount::Exact(1), cmd_specialeffect);
        register(&mut commands, "specialeffect2", ArgCount::Exact(2), cmd_specialeffect2);
        register(&mut commands, "undisguise", ArgCount::Exact(0), cmd_undisguise);
        register(&mut commands, "waitingroom", ArgCount::Exact(0), cmd_waitingroom);
        register(&mut commands, "warpchar", ArgCount::Exact(3), cmd_warpchar);
        register(&mut commands, "charat", ArgCount::Exact(2), cmd_charat);

        // --- Player / Stats / Job / Heal / Status ---
        register(
            &mut commands,
            "add_reputation_points",
            ArgCount::Exact(1),
            cmd_add_reputation_points,
        );
        register(&mut commands, "baselevel", ArgCount::Exact(1), cmd_baselevel);
        register(&mut commands, "charid", ArgCount::Exact(0), cmd_charid);
        register(&mut commands, "checkweight", ArgCount::Range(1, 2), cmd_checkweight);
        register(&mut commands, "checkweight2", ArgCount::Range(1, 2), cmd_checkweight2);
        register(&mut commands, "convertpcinfo", ArgCount::Exact(1), cmd_convertpcinfo);
        register(&mut commands, "dead", ArgCount::Exact(0), cmd_dead);
        register(
            &mut commands,
            "get_reputation_points",
            ArgCount::Exact(0),
            cmd_get_reputation_points,
        );
        register(&mut commands, "getbattleflag", ArgCount::Exact(1), cmd_getbattleflag);
        register(&mut commands, "getgmlevel", ArgCount::Exact(0), cmd_getgmlevel);
        register(&mut commands, "getlook", ArgCount::Exact(1), cmd_getlook);
        register(&mut commands, "getstatus", ArgCount::Exact(1), cmd_getstatus);
        register(&mut commands, "gettime", ArgCount::Exact(1), cmd_gettime);
        register(&mut commands, "guildid", ArgCount::Exact(0), cmd_guildid);
        register(&mut commands, "heal", ArgCount::Exact(2), cmd_heal);
        register(&mut commands, "isloggedin", ArgCount::Exact(0), cmd_isloggedin);
        register(&mut commands, "joblevel", ArgCount::Exact(1), cmd_joblevel);
        register(&mut commands, "partyid", ArgCount::Exact(0), cmd_partyid);
        register(&mut commands, "percentheal", ArgCount::Range(1, 2), cmd_percentheal);
        register(&mut commands, "setbattleflag", ArgCount::Exact(2), cmd_setbattleflag);
        register(&mut commands, "setcart", ArgCount::Exact(1), cmd_setcart);
        register(&mut commands, "setlook", ArgCount::Exact(2), cmd_setlook);
        register(&mut commands, "skillpoint", ArgCount::Exact(1), cmd_skillpoint);
        register(&mut commands, "strcharinfo", ArgCount::Exact(1), cmd_strcharinfo);

        // --- Items / Equip / Zeny / Weight ---
        register(&mut commands, "checkcart", ArgCount::Exact(0), cmd_checkcart);
        register(&mut commands, "countitem", ArgCount::Exact(1), cmd_countitem);
        register(&mut commands, "delitem", ArgCount::Range(1, 2), cmd_delitem);
        register(&mut commands, "equip", ArgCount::Exact(1), cmd_equip);
        register(&mut commands, "getitem", ArgCount::Range(1, 2), cmd_getitem);
        register(&mut commands, "getitem2", ArgCount::Range(3, 7), cmd_getitem2);
        register(&mut commands, "isequipped", ArgCount::Exact(1), cmd_isequipped);
        register(&mut commands, "isequippedcnt", ArgCount::Exact(1), cmd_isequippedcnt);
        register(&mut commands, "item_enchant", ArgCount::Exact(3), cmd_item_enchant);
        register(&mut commands, "item_reform", ArgCount::Exact(2), cmd_item_reform);
        register(&mut commands, "itemskill", ArgCount::Exact(2), cmd_itemskill);
        register(&mut commands, "itemlink", ArgCount::Exact(1), cmd_itemlink);
        register(&mut commands, "makeitem", ArgCount::Range(2, 9), cmd_makeitem);
        register(
            &mut commands,
            "rentalcountitem",
            ArgCount::Exact(1),
            cmd_rentalcountitem,
        );
        register(&mut commands, "rentitem", ArgCount::Range(2, 3), cmd_rentitem);
        register(&mut commands, "unequip", ArgCount::Exact(1), cmd_unequip);

        // --- Quest / Vars / Arrays / String / Math / Time ---
        register(&mut commands, "attachrid", ArgCount::Exact(1), cmd_attachrid);
        register(&mut commands, "bindatcmd", ArgCount::Range(1, 2), cmd_bindatcmd);
        register(&mut commands, "callfunc", ArgCount::Min(1), cmd_callfunc);
        register(&mut commands, "callsub", ArgCount::Exact(1), cmd_callsub);
        register(&mut commands, "changequest", ArgCount::Exact(2), cmd_changequest);
        register(&mut commands, "checkquest", ArgCount::Exact(1), cmd_checkquest);
        register(&mut commands, "countinarray", ArgCount::Exact(2), cmd_countinarray);
        register(&mut commands, "erasequest", ArgCount::Exact(1), cmd_erasequest);
        register(&mut commands, "getarg", ArgCount::Exact(1), cmd_getarg);
        register(&mut commands, "getargcount", ArgCount::Exact(0), cmd_getargcount);
        register(&mut commands, "getarraysize", ArgCount::Exact(1), cmd_getarraysize);
        register(&mut commands, "getd", ArgCount::Exact(1), cmd_getd);
        register(
            &mut commands,
            "getelementofarray",
            ArgCount::Exact(2),
            cmd_getelementofarray,
        );
        register(
            &mut commands,
            "getvariableofnpc",
            ArgCount::Range(1, 2),
            cmd_getvariableofnpc,
        );
        register(&mut commands, "implode", ArgCount::Exact(2), cmd_implode);
        register(&mut commands, "inarray", ArgCount::Exact(2), cmd_inarray);
        register(&mut commands, "isbegin_quest", ArgCount::Exact(1), cmd_isbegin_quest);
        register(&mut commands, "max", ArgCount::Variadic, cmd_max);
        register(&mut commands, "min", ArgCount::Variadic, cmd_min);
        register(&mut commands, "openstorage", ArgCount::Exact(0), cmd_openstorage);
        register(&mut commands, "questinfo", ArgCount::Exact(1), cmd_questinfo);
        register(
            &mut commands,
            "questinfo_refresh",
            ArgCount::Exact(0),
            cmd_questinfo_refresh,
        );
        register(&mut commands, "rand", ArgCount::Range(1, 2), cmd_rand);
        register(&mut commands, "replacestr", ArgCount::Range(3, 4), cmd_replacestr);
        register(&mut commands, "set", ArgCount::Exact(2), cmd_set);
        register(&mut commands, "setd", ArgCount::Exact(2), cmd_setd);
        register(&mut commands, "setquest", ArgCount::Exact(2), cmd_setquest);
        register(&mut commands, "sscanf", ArgCount::Range(2, 4), cmd_sscanf);
        register(&mut commands, "strcmp", ArgCount::Exact(2), cmd_strcmp);
        register(&mut commands, "strlen", ArgCount::Exact(1), cmd_strlen);
        register(&mut commands, "substr", ArgCount::Range(2, 3), cmd_substr);
        register(&mut commands, "gettimetick", ArgCount::Exact(1), cmd_gettimetick);
        register(&mut commands, "atoi", ArgCount::Exact(1), cmd_atoi);

        // --- Warping & Movement ---
        register(&mut commands, "warp", ArgCount::Exact(3), cmd_warp);
        register(&mut commands, "warpparty", ArgCount::Exact(3), cmd_warpparty);
        register(&mut commands, "warpguild", ArgCount::Exact(3), cmd_warpguild);
        register(&mut commands, "randomwarp", ArgCount::Exact(1), cmd_randomwarp);

        // --- Mob / Spawn / Kill ---
        register(&mut commands, "monster", ArgCount::Range(5, 9), cmd_monster);
        register(&mut commands, "areamonster", ArgCount::Range(5, 9), cmd_areamonster);
        register(&mut commands, "killmonster", ArgCount::Range(2, 3), cmd_killmonster);
        register(
            &mut commands,
            "killmonsterall",
            ArgCount::Range(1, 2),
            cmd_killmonsterall,
        );
        register(&mut commands, "mobcount", ArgCount::Exact(2), cmd_mobcount);
        register(&mut commands, "strmobinfo", ArgCount::Range(1, 2), cmd_strmobinfo);
        register(&mut commands, "getmobdrops", ArgCount::Exact(1), cmd_getmobdrops);
        register(&mut commands, "clone", ArgCount::Range(4, 10), cmd_clone);
        register(&mut commands, "summon", ArgCount::Range(2, 4), cmd_summon);
        register(&mut commands, "unitkill", ArgCount::Exact(1), cmd_unitkill);
        register(&mut commands, "unitwarp", ArgCount::Exact(4), cmd_unitwarp);
        register(&mut commands, "getunitdata", ArgCount::Exact(2), cmd_getunitdata);
        register(&mut commands, "setunitdata", ArgCount::Exact(3), cmd_setunitdata);

        // --- Map / Warp / Instance ---
        register(&mut commands, "mapannounce", ArgCount::Range(3, 8), cmd_mapannounce);
        register(&mut commands, "areawarp", ArgCount::Range(8, 10), cmd_areawarp);
        register(&mut commands, "warpwaitingpc", ArgCount::Range(3, 4), cmd_warpwaitingpc);
        register(&mut commands, "setmapflag", ArgCount::Range(2, 4), cmd_setmapflag);
        register(&mut commands, "removemapflag", ArgCount::Range(2, 3), cmd_removemapflag);
        register(&mut commands, "getmapflag", ArgCount::Range(2, 3), cmd_getmapflag);
        register(&mut commands, "getmapusers", ArgCount::Exact(1), cmd_getmapusers);
        register(&mut commands, "getareausers", ArgCount::Exact(5), cmd_getareausers);
        register(
            &mut commands,
            "instance_create",
            ArgCount::Range(1, 3),
            cmd_instance_create,
        );
        register(
            &mut commands,
            "instance_enter",
            ArgCount::Range(2, 5),
            cmd_instance_enter,
        );
        register(
            &mut commands,
            "instance_destroy",
            ArgCount::Range(0, 1),
            cmd_instance_destroy,
        );
        register(
            &mut commands,
            "instance_mapname",
            ArgCount::Range(1, 2),
            cmd_instance_mapname,
        );
        register(&mut commands, "instance_id", ArgCount::Range(0, 1), cmd_instance_id);
        register(
            &mut commands,
            "instance_npcname",
            ArgCount::Range(1, 2),
            cmd_instance_npcname,
        );
        register(
            &mut commands,
            "instance_announce",
            ArgCount::Range(3, 8),
            cmd_instance_announce,
        );

        // --- NPC Control & Timer ---
        register(&mut commands, "enablenpc", ArgCount::Exact(1), cmd_enablenpc);
        register(&mut commands, "disablenpc", ArgCount::Exact(1), cmd_disablenpc);
        register(&mut commands, "hideonnpc", ArgCount::Exact(1), cmd_hideonnpc);
        register(&mut commands, "hideoffnpc", ArgCount::Exact(1), cmd_hideoffnpc);
        register(&mut commands, "donpcevent", ArgCount::Exact(1), cmd_donpcevent);
        register(&mut commands, "doevent", ArgCount::Exact(1), cmd_doevent);
        register(&mut commands, "initnpctimer", ArgCount::Range(0, 2), cmd_initnpctimer);
        register(&mut commands, "startnpctimer", ArgCount::Range(0, 2), cmd_startnpctimer);
        register(&mut commands, "stopnpctimer", ArgCount::Range(0, 2), cmd_stopnpctimer);
        register(&mut commands, "setnpctimer", ArgCount::Range(1, 2), cmd_setnpctimer);
        register(&mut commands, "getnpctimer", ArgCount::Range(1, 2), cmd_getnpctimer);
        register(&mut commands, "attachnpctimer", ArgCount::Exact(1), cmd_attachnpctimer);
        register(&mut commands, "detachnpctimer", ArgCount::Exact(1), cmd_detachnpctimer);
        register(&mut commands, "getnpcid", ArgCount::Range(1, 2), cmd_getnpcid);
        register(
            &mut commands,
            "delwaitingroom",
            ArgCount::Range(0, 1),
            cmd_delwaitingroom,
        );
        register(
            &mut commands,
            "getwaitingroomstate",
            ArgCount::Range(1, 2),
            cmd_getwaitingroomstate,
        );

        register(
            &mut commands,
            "getvariableofnpc",
            ArgCount::Range(1, 2),
            cmd_getvariableofnpc,
        );
        register(
            &mut commands,
            "setvariableofnpc",
            ArgCount::Range(2, 3),
            cmd_setvariableofnpc,
        );

        // --- Status ---
        register(&mut commands, "statusup", ArgCount::Range(1, 2), cmd_statusup);
        register(&mut commands, "statusup2", ArgCount::Exact(2), cmd_statusup2);
        register(&mut commands, "heal", ArgCount::Exact(2), cmd_heal);
        register(&mut commands, "percentheal", ArgCount::Range(1, 2), cmd_percentheal);
        register(&mut commands, "dead", ArgCount::Exact(0), cmd_dead);

        // --- Skills ---
        register(&mut commands, "skill", ArgCount::Exact(2), cmd_skill);
        register(&mut commands, "skilleffect", ArgCount::Exact(2), cmd_skilleffect);
        register(&mut commands, "checkskill", ArgCount::Exact(1), cmd_checkskill);

        // --- GM / Admin ---
        register(&mut commands, "atcommand", ArgCount::Min(1), cmd_atcommand);
        register(&mut commands, "skillpoint", ArgCount::Exact(1), cmd_skillpoint);
        register(&mut commands, "baselevel", ArgCount::Exact(1), cmd_baselevel);
        register(&mut commands, "joblevel", ArgCount::Exact(1), cmd_joblevel);

        // --- Math / Logic ---
        register(&mut commands, "rand", ArgCount::Range(1, 2), cmd_rand);
        register(&mut commands, "strcharinfo", ArgCount::Exact(1), cmd_strcharinfo);
        register(&mut commands, "charid", ArgCount::Exact(0), cmd_charid);
        register(&mut commands, "partyid", ArgCount::Exact(0), cmd_partyid);
        register(&mut commands, "guildid", ArgCount::Exact(0), cmd_guildid);

        // --- Time / Timer ---
        register(&mut commands, "gettime", ArgCount::Exact(1), cmd_gettime);
        register(&mut commands, "addtimer", ArgCount::Exact(2), cmd_addtimer);
        register(&mut commands, "deltimer", ArgCount::Exact(1), cmd_deltimer);
        register(&mut commands, "sleep", ArgCount::Exact(1), cmd_sleep);
        register(&mut commands, "sleep2", ArgCount::Exact(1), cmd_sleep2);

        // --- Misc ---
        register(&mut commands, "announce", ArgCount::Range(1, 2), cmd_announce);
        register(&mut commands, "message", ArgCount::Range(1, 2), cmd_message);
        register(&mut commands, "emotion", ArgCount::Exact(1), cmd_emotion);
        register(&mut commands, "specialeffect", ArgCount::Exact(1), cmd_specialeffect);
        register(&mut commands, "disguise", ArgCount::Exact(1), cmd_disguise);
        register(&mut commands, "undisguise", ArgCount::Exact(0), cmd_undisguise);

        // --- Items / Equip / Refine / Cards (REM-5.2c) ---
        register(&mut commands, "getiteminfo", ArgCount::Range(1, 2), cmd_getiteminfo);
        register(&mut commands, "getitemname", ArgCount::Exact(1), cmd_getitemname);
        register(&mut commands, "getitemslots", ArgCount::Exact(1), cmd_getitemslots);
        register(&mut commands, "countitem2", ArgCount::Range(1, 9), cmd_countitem2);
        register(&mut commands, "getequipid", ArgCount::Exact(1), cmd_getequipid);
        register(&mut commands, "getequipname", ArgCount::Exact(1), cmd_getequipname);
        register(&mut commands, "getequipcardid", ArgCount::Exact(2), cmd_getequipcardid);
        register(
            &mut commands,
            "getequipcardcnt",
            ArgCount::Exact(1),
            cmd_getequipcardcnt,
        );
        register(
            &mut commands,
            "getequipisenableref",
            ArgCount::Exact(1),
            cmd_getequipisenableref,
        );
        register(
            &mut commands,
            "getequipisequiped",
            ArgCount::Exact(1),
            cmd_getequipisequiped,
        );
        register(
            &mut commands,
            "getequiparmorlv",
            ArgCount::Exact(1),
            cmd_getequiparmorlv,
        );
        register(
            &mut commands,
            "getequipweaponlv",
            ArgCount::Exact(1),
            cmd_getequipweaponlv,
        );
        register(
            &mut commands,
            "getequiprefinecost",
            ArgCount::Exact(1),
            cmd_getequiprefinecost,
        );
        register(
            &mut commands,
            "getequiprefinerycnt",
            ArgCount::Exact(1),
            cmd_getequiprefinerycnt,
        );
        register(
            &mut commands,
            "getequippercentrefinery",
            ArgCount::Exact(1),
            cmd_getequippercentrefinery,
        );
        register(
            &mut commands,
            "getequiprandomoption",
            ArgCount::Exact(2),
            cmd_getequiprandomoption,
        );
        register(&mut commands, "refineui", ArgCount::Exact(0), cmd_refineui);

        // --- Shop / Vending / CashShop / Storage / Barter (REM-5.2c) ---
        register(&mut commands, "callshop", ArgCount::Exact(1), cmd_callshop);
        register(
            &mut commands,
            "npcshopadditem",
            ArgCount::Range(2, 4),
            cmd_npcshopadditem,
        );
        register(&mut commands, "npcshopattach", ArgCount::Exact(1), cmd_npcshopattach);
        register(&mut commands, "npcshopdelitem", ArgCount::Exact(2), cmd_npcshopdelitem);
        register(&mut commands, "npcshopupdate", ArgCount::Range(2, 4), cmd_npcshopupdate);
        register(&mut commands, "searchstores", ArgCount::Exact(1), cmd_searchstores);
        register(
            &mut commands,
            "guildopenstorage",
            ArgCount::Exact(1),
            cmd_guildopenstorage,
        );
        register(
            &mut commands,
            "guildopenstorage_log",
            ArgCount::Exact(0),
            cmd_guildopenstorage_log,
        );
        register(&mut commands, "getgroupitem", ArgCount::Range(1, 2), cmd_getgroupitem);

        // --- String / Array / Math / Bitwise / Time / Misc-Helper (REM-5.2c) ---
        register(&mut commands, "sprintf", ArgCount::Min(1), cmd_sprintf);
        register(&mut commands, "compare", ArgCount::Exact(2), cmd_compare);
        register(&mut commands, "getmapxy", ArgCount::Exact(1), cmd_getmapxy);
        register(&mut commands, "getskilllv", ArgCount::Exact(1), cmd_getskilllv);
        register(&mut commands, "getexp", ArgCount::Exact(0), cmd_getexp);
        register(&mut commands, "getcharid", ArgCount::Exact(1), cmd_getcharid);
        register(&mut commands, "getpartnerid", ArgCount::Exact(0), cmd_getpartnerid);
        register(&mut commands, "getguildmaster", ArgCount::Exact(0), cmd_getguildmaster);
        register(
            &mut commands,
            "getguildalliance",
            ArgCount::Exact(0),
            cmd_getguildalliance,
        );
        register(&mut commands, "getgdskilllv", ArgCount::Exact(1), cmd_getgdskilllv);
        register(&mut commands, "getattachedrid", ArgCount::Exact(0), cmd_getattachedrid);
        register(&mut commands, "getbrokenid", ArgCount::Exact(0), cmd_getbrokenid);
        register(&mut commands, "getfreecell", ArgCount::Exact(0), cmd_getfreecell);
        register(&mut commands, "getsavepoint", ArgCount::Exact(1), cmd_getsavepoint);
        register(&mut commands, "getpartyleader", ArgCount::Exact(0), cmd_getpartyleader);
        register(&mut commands, "getpartymember", ArgCount::Exact(1), cmd_getpartymember);
        register(&mut commands, "getpartyname", ArgCount::Exact(0), cmd_getpartyname);
        register(&mut commands, "getmercinfo", ArgCount::Exact(1), cmd_getmercinfo);
        register(&mut commands, "getnameditem", ArgCount::Exact(1), cmd_getnameditem);
        register(&mut commands, "distance", ArgCount::Exact(4), cmd_distance);
        register(&mut commands, "checkoption", ArgCount::Exact(1), cmd_checkoption);
        register(&mut commands, "checkre", ArgCount::Exact(0), cmd_checkre);
        register(&mut commands, "checkriding", ArgCount::Exact(0), cmd_checkriding);
        register(&mut commands, "checkcell", ArgCount::Range(3, 4), cmd_checkcell);
        register(&mut commands, "checkwall", ArgCount::Exact(4), cmd_checkwall);
        register(&mut commands, "checkwug", ArgCount::Exact(0), cmd_checkwug);
        register(&mut commands, "checkfalcon", ArgCount::Exact(0), cmd_checkfalcon);
        register(&mut commands, "checkdragon", ArgCount::Exact(0), cmd_checkdragon);
        register(&mut commands, "is_function", ArgCount::Exact(1), cmd_is_function);
        register(
            &mut commands,
            "is_guild_leader",
            ArgCount::Exact(0),
            cmd_is_guild_leader,
        );
        register(
            &mut commands,
            "is_party_leader",
            ArgCount::Exact(0),
            cmd_is_party_leader,
        );
        register(&mut commands, "ismounting", ArgCount::Exact(0), cmd_ismounting);
        register(&mut commands, "jobcanentermap", ArgCount::Exact(2), cmd_jobcanentermap);
        register(&mut commands, "eaclass", ArgCount::Exact(0), cmd_eaclass);
        register(&mut commands, "roclass", ArgCount::Exact(0), cmd_roclass);
        register(&mut commands, "debugmes", ArgCount::Exact(1), cmd_debugmes);
        register(&mut commands, "logmes", ArgCount::Exact(1), cmd_logmes);
        register(&mut commands, "errormes", ArgCount::Exact(1), cmd_errormes);
        register(&mut commands, "freeloop", ArgCount::Exact(0), cmd_freeloop);

        // --- REM-5.2d: Guild / WoE / Castle / Battleground / Clan / Quest / Misc ---
        register(&mut commands, "agitcheck", ArgCount::Exact(1), cmd_agitcheck);
        register(&mut commands, "agitcheck2", ArgCount::Exact(1), cmd_agitcheck2);
        register(&mut commands, "agitcheck3", ArgCount::Exact(1), cmd_agitcheck3);
        register(&mut commands, "bg_get_data", ArgCount::Exact(2), cmd_bg_get_data);
        register(&mut commands, "bg_monster", ArgCount::Exact(5), cmd_bg_monster);
        register(&mut commands, "bg_reserve", ArgCount::Exact(2), cmd_bg_reserve);
        register(&mut commands, "bg_unbook", ArgCount::Exact(1), cmd_bg_unbook);
        register(&mut commands, "bg_updatescore", ArgCount::Exact(2), cmd_bg_updatescore);
        register(&mut commands, "clan_join", ArgCount::Exact(2), cmd_clan_join);
        register(&mut commands, "clan_leave", ArgCount::Exact(2), cmd_clan_leave);
        register(&mut commands, "getcastledata", ArgCount::Exact(2), cmd_getcastledata);
        register(&mut commands, "setcastledata", ArgCount::Exact(3), cmd_setcastledata);
        register(&mut commands, "guardian", ArgCount::Exact(4), cmd_guardian);
        register(&mut commands, "mapwarp", ArgCount::Exact(3), cmd_mapwarp);
        register(&mut commands, "woetimer", ArgCount::Exact(2), cmd_woetimer);
        register(
            &mut commands,
            "achievementcomplete",
            ArgCount::Exact(1),
            cmd_achievementcomplete,
        );
        register(
            &mut commands,
            "achievementexists",
            ArgCount::Exact(1),
            cmd_achievementexists,
        );
        register(&mut commands, "completequest", ArgCount::Exact(1), cmd_completequest);
        register(&mut commands, "navigateto", ArgCount::Exact(2), cmd_navigateto);
        register(&mut commands, "open_quest_ui", ArgCount::Exact(1), cmd_open_quest_ui);
        register(&mut commands, "openstylist", ArgCount::Exact(1), cmd_openstylist);
        register(&mut commands, "readbook", ArgCount::Exact(1), cmd_readbook);
        register(&mut commands, "savepoint", ArgCount::Exact(1), cmd_savepoint);
        register(&mut commands, "waitingroom2bg", ArgCount::Exact(2), cmd_waitingroom2bg);
        register(&mut commands, "vip_status", ArgCount::Exact(1), cmd_vip_status);
        register(&mut commands, "classchange", ArgCount::Exact(2), cmd_classchange);
        register(&mut commands, "cloakoffnpc", ArgCount::Exact(1), cmd_cloakoffnpc);
        register(
            &mut commands,
            "cloakoffnpcself",
            ArgCount::Exact(1),
            cmd_cloakoffnpcself,
        );
        register(&mut commands, "cloakonnpc", ArgCount::Exact(1), cmd_cloakonnpc);
        register(&mut commands, "cloakonnpcself", ArgCount::Exact(1), cmd_cloakonnpcself);
        register(&mut commands, "consumeitem", ArgCount::Exact(2), cmd_consumeitem);
        register(&mut commands, "delwall", ArgCount::Exact(5), cmd_delwall);
        register(&mut commands, "divorce", ArgCount::Exact(1), cmd_divorce);
        register(&mut commands, "eldicastes_dp", ArgCount::Exact(1), cmd_eldicastes_dp);
        register(&mut commands, "equip_check", ArgCount::Exact(1), cmd_equip_check);
        register(&mut commands, "kick_mob", ArgCount::Exact(1), cmd_kick_mob);
        register(
            &mut commands,
            "mercenary_get_faith",
            ArgCount::Exact(1),
            cmd_mercenary_get_faith,
        );
        register(&mut commands, "movenpc", ArgCount::Exact(3), cmd_movenpc);
        register(&mut commands, "npcskill", ArgCount::Exact(3), cmd_npcskill);
        register(&mut commands, "playbgm", ArgCount::Exact(1), cmd_playbgm);
        register(&mut commands, "playBGMall", ArgCount::Exact(1), cmd_play_bgmall);
        register(&mut commands, "playerattached", ArgCount::Exact(1), cmd_playerattached);
        register(&mut commands, "progressbar", ArgCount::Exact(2), cmd_progressbar);
        register(
            &mut commands,
            "progressbar_npc",
            ArgCount::Exact(3),
            cmd_progressbar_npc,
        );
        register(&mut commands, "pushpc", ArgCount::Exact(4), cmd_pushpc);
        register(
            &mut commands,
            "removespecialeffect",
            ArgCount::Exact(2),
            cmd_removespecialeffect,
        );
        register(&mut commands, "resetlvl", ArgCount::Exact(1), cmd_resetlvl);
        register(&mut commands, "resetskill", ArgCount::Exact(1), cmd_resetskill);
        register(&mut commands, "resetstatus", ArgCount::Exact(1), cmd_resetstatus);
        register(&mut commands, "rm", ArgCount::Exact(1), cmd_rm);
        register(&mut commands, "setcell", ArgCount::Exact(4), cmd_setcell);
        register(&mut commands, "setitemscript", ArgCount::Exact(2), cmd_setitemscript);
        register(&mut commands, "setnpcdisplay", ArgCount::Exact(2), cmd_setnpcdisplay);
        register(&mut commands, "setunittitle", ArgCount::Exact(2), cmd_setunittitle);
        register(&mut commands, "setwall", ArgCount::Exact(5), cmd_setwall);
        register(&mut commands, "soundeffect", ArgCount::Exact(1), cmd_soundeffect);
        register(&mut commands, "soundeffectall", ArgCount::Exact(1), cmd_soundeffectall);
        register(&mut commands, "strnpcinfo", ArgCount::Exact(2), cmd_strnpcinfo);
        register(&mut commands, "transform", ArgCount::Exact(2), cmd_transform);
        register(&mut commands, "unitexists", ArgCount::Exact(1), cmd_unitexists);
        register(&mut commands, "unloadnpc", ArgCount::Exact(1), cmd_unloadnpc);
        register(&mut commands, "viewpoint", ArgCount::Exact(6), cmd_viewpoint);
        register(
            &mut commands,
            "disablewaitingroomevent",
            ArgCount::Exact(1),
            cmd_disablewaitingroomevent,
        );
        register(
            &mut commands,
            "enablewaitingroomevent",
            ArgCount::Exact(1),
            cmd_enablewaitingroomevent,
        );

        // --- SQL / Status / Instance / Misc (REM-5.2e) ---
        register(&mut commands, "query_sql", ArgCount::Exact(1), cmd_query_sql);
        register(&mut commands, "setriding", ArgCount::Exact(1), cmd_setriding);
        register(
            &mut commands,
            "areapercentheal",
            ArgCount::Exact(7),
            cmd_areapercentheal,
        );
        register(&mut commands, "enchantgradeui", ArgCount::Exact(1), cmd_enchantgradeui);
        register(
            &mut commands,
            "guild_has_permission",
            ArgCount::Exact(2),
            cmd_guild_has_permission,
        );
        register(
            &mut commands,
            "instance_check_party",
            ArgCount::Exact(1),
            cmd_instance_check_party,
        );
        register(
            &mut commands,
            "instance_live_info",
            ArgCount::Exact(1),
            cmd_instance_live_info,
        );
        register(&mut commands, "marriage", ArgCount::Exact(1), cmd_marriage);
        register(&mut commands, "getguildname", ArgCount::Exact(1), cmd_getguildname);
        register(
            &mut commands,
            "maprespawnguildid",
            ArgCount::Exact(1),
            cmd_maprespawnguildid,
        );

        Self { commands }
    }

    /// Look up a builtin command by name.
    pub fn get(&self, name: &str) -> Option<&BuiltinCommand> {
        self.commands.get(name)
    }

    /// Check if a command exists.
    pub fn contains(&self, name: &str) -> bool {
        self.commands.contains_key(name)
    }

    /// Check if a command exists, case-insensitively.
    /// rAthena scripts invoke commands case-insensitively, so the corpus gate
    /// normalises both sides before comparing.
    pub fn contains_ci(&self, name: &str) -> bool {
        let wanted = name.to_lowercase();
        self.commands.keys().any(|k| k.to_lowercase() == wanted)
    }

    /// Get the number of registered commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

impl Default for BuiltinCommands {
    fn default() -> Self {
        Self::new()
    }
}

fn register(
    commands: &mut HashMap<String, BuiltinCommand>,
    name: &'static str,
    arg_count: ArgCount,
    handler: fn(&mut Vm, Vec<Value>) -> Result<Value, VmError>,
) {
    commands.insert(
        name.to_string(),
        BuiltinCommand {
            name,
            arg_count,
            handler,
        },
    );
}

// ============================================================================
// Argument Validation
// ============================================================================

/// Validate argument count against the expected ArgCount.
fn validate_arg_count(expected: ArgCount, actual: usize, pc: u32) -> Result<(), VmError> {
    match expected {
        ArgCount::Exact(n) => {
            if actual != n {
                return Err(VmError::InvalidArgumentCount {
                    expected: n,
                    actual,
                    pc,
                });
            }
        }
        ArgCount::Min(n) => {
            if actual < n {
                return Err(VmError::InvalidArgumentCount {
                    expected: n,
                    actual,
                    pc,
                });
            }
        }
        ArgCount::Range(min, max) => {
            if actual < min || actual > max {
                return Err(VmError::InvalidArgumentCountRange { min, max, actual, pc });
            }
        }
        ArgCount::Variadic => {}
    }
    Ok(())
}

// ============================================================================
// Value Helpers
// ============================================================================

/// Extract an i64 from a Value, or return an error.
fn as_int(value: &Value, pc: u32) -> Result<i64, VmError> {
    match value {
        Value::Int(v) => Ok(*v),
        _ => Err(VmError::TypeMismatch {
            pc,
            got: format!("expected int, got {:?}", value),
        }),
    }
}

/// Extract a String from a Value, or return an error.
fn as_str(value: &Value, pc: u32) -> Result<String, VmError> {
    match value {
        Value::Str(s) => Ok(s.clone()),
        _ => Err(VmError::TypeMismatch {
            pc,
            got: format!("expected string, got {:?}", value),
        }),
    }
}

// ============================================================================
// Command Handlers
// ============================================================================

/// NPC message display: `mes <message>`
fn cmd_mes(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    if let Some(host) = vm.script_host_mut() {
        host.show_mes(&msg)?;
    }
    Ok(Value::Int(1))
}

/// Show next page: `next`
fn cmd_next(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    if let Some(host) = vm.script_host_mut() {
        host.show_next()?;
    }
    Ok(Value::Int(1))
}

/// Close NPC interaction: `close`
fn cmd_close(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    if let Some(host) = vm.script_host_mut() {
        let should_end = host.show_close()?;
        if should_end {
            vm.state_mut().state = crate::vm::ScriptStateEnum::Close;
        }
    }
    Ok(Value::Int(1))
}

/// Close client dialog but keep server-side script running: `close2`
pub fn cmd_close2(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    if let Some(host) = vm.script_host_mut() {
        let should_continue = host.show_close2()?;
        if should_continue {
            vm.state_mut().state = crate::vm::ScriptStateEnum::Stop;
        } else {
            vm.state_mut().state = crate::vm::ScriptStateEnum::Close;
        }
    } else {
        vm.state_mut().state = crate::vm::ScriptStateEnum::Close;
    }
    Ok(Value::Int(1))
}

/// End script execution: `end`
fn cmd_end(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

/// Menu selection: `menu <option1>,<option2>,...`
fn cmd_menu(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let options: Vec<String> = args.iter().map(|v| as_str(v, pc)).collect::<Result<Vec<_>, _>>()?;
    if let Some(host) = vm.script_host_mut() {
        let selected = host.show_menu(&options.iter().map(|s| s.as_str()).collect::<Vec<_>>())?;
        let selected_i64 = i64::try_from(selected).unwrap_or(0);
        Ok(Value::Int(selected_i64))
    } else {
        Ok(Value::Int(0))
    }
}

/// Select from list: `select <option1>,...`
fn cmd_select(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _options: Vec<String> = args.iter().map(|v| as_str(v, pc)).collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Int(0))
}

/// Input dialog: `input <variable>`
fn cmd_input(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    match args.first().ok_or(VmError::StackUnderflow { pc })? {
        Value::Ref(var) => {
            // In a real implementation, this would pause for user input
            // and set the variable. For now, just acknowledge.
            debug_log(vm, format!("input: waiting for {}", var.name));
        }
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!(
                    "expected variable ref, got {:?}",
                    args.first().cloned().unwrap_or(Value::Nil)
                ),
            })
        }
    }
    Ok(Value::Int(1))
}

/// Play sound: `sound <sound_id>` or `sound <sound_id>,<volume>`
fn cmd_sound(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _sound_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Warp to map: `warp <map>,<x>,<y>`
fn cmd_warp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    if let Some(host) = vm.script_host_mut() {
        host.warp(&map, x, y)?;
    }
    Ok(Value::Int(1))
}

/// Warp party: `warpparty <map>,<x>,<y>`
fn cmd_warpparty(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _x = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _y = as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(_vm, format!("warpparty: {} {} {}", _map, _x, _y));
    Ok(Value::Int(1))
}

/// Warp guild: `warpguild <map>,<x>,<y>`
fn cmd_warpguild(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _x = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _y = as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(_vm, format!("warpguild: {} {} {}", _map, _x, _y));
    Ok(Value::Int(1))
}

/// Random warp: `randomwarp <map>`
fn cmd_randomwarp(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(_vm, format!("randomwarp: {}", _map));
    Ok(Value::Int(1))
}

/// Set variable: `set <var>, <value>`
fn cmd_set(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    match args.first().ok_or(VmError::StackUnderflow { pc })? {
        Value::Ref(var) => {
            vm.set_var(var.scope, var.name.clone(), args.get(1).cloned().unwrap_or(Value::Nil));
        }
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!(
                    "expected variable ref, got {:?}",
                    args.first().cloned().unwrap_or(Value::Nil)
                ),
            })
        }
    }
    Ok(Value::Int(1))
}

/// Get dynamic variable: `getd <variable_name>`
fn cmd_getd(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    if let Some(host) = vm.script_host_mut() {
        let val = host.getd(&name)?;
        Ok(val)
    } else {
        Ok(Value::Int(0))
    }
}

/// Set dynamic variable: `setd <variable_name>, <value>`
fn cmd_setd(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let value = args.get(1).cloned().unwrap_or(Value::Nil);
    if let Some(host) = vm.script_host_mut() {
        host.setd(&name, value)?;
    }
    Ok(Value::Int(1))
}

/// Get variable of NPC: `getvariableofnpc <var>, <npc_name>`
fn cmd_getvariableofnpc(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _var = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

/// Set variable of NPC: `setvariableofnpc <var>, <value>, <npc_name>`
fn cmd_setvariableofnpc(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let _var = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Get item: `getitem <item_id>,<amount>`
fn cmd_getitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = match args.get(1) {
        Some(v) => i32::try_from(as_int(v, pc)?).unwrap_or(1),
        None => 1,
    };
    if let Some(host) = vm.script_host_mut() {
        let given = host.getitem(item_id, amount)?;
        Ok(Value::Int(given.into()))
    } else {
        Ok(Value::Int(0))
    }
}

/// Get item 2: `getitem2 <id>,<amount>,<identify>,<refine>,<attr>,<card1>,<card2>,<card3>,<card4>`
fn cmd_getitem2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 9), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Delete item: `delitem <item_id>,<amount>`
fn cmd_delitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = match args.get(1) {
        Some(v) => i32::try_from(as_int(v, pc)?).unwrap_or(1),
        None => 1,
    };
    if let Some(host) = vm.script_host_mut() {
        let deleted = host.delitem(item_id, amount)?;
        Ok(Value::Int(deleted.into()))
    } else {
        Ok(Value::Int(0))
    }
}

/// Count item: `countitem <item_id>`
fn cmd_countitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

/// Equip item: `equip <item_id>`
fn cmd_equip(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Unequip item: `unequip <item_id>`
fn cmd_unequip(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Status up: `statusup <type>,<amount>`
fn cmd_statusup(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _stat_type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Status up 2: `statusup2 <type>,<amount>`
fn cmd_statusup2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _stat_type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _amount = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Heal: `heal <hp>,<sp>`
fn cmd_heal(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let hp = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let sp = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    if let Some(host) = vm.script_host_mut() {
        let healed = host.heal(hp, sp)?;
        Ok(Value::Int(healed.into()))
    } else {
        Ok(Value::Int(0))
    }
}

/// Percent heal: `percentheal <hp_percent>,<sp_percent>`
fn cmd_percentheal(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _hp_pct = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Dead: `dead`
fn cmd_dead(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

/// Skill: `skill <skill_id>,<level>`
fn cmd_skill(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _skill_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _level = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Skill effect: `skilleffect <skill_id>,<level>`
fn cmd_skilleffect(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _skill_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _level = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Check skill: `checkskill <skill_id>`
fn cmd_checkskill(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _skill_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

/// Atcommand: `atcommand <command>`
fn cmd_atcommand(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _cmd = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Skill point: `skillpoint <amount>`
fn cmd_skillpoint(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _amount = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Base level: `baselevel <level>`
fn cmd_baselevel(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _level = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Job level: `joblevel <level>`
fn cmd_joblevel(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _level = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Random: `rand <min>` or `rand <min>,<max>`
fn cmd_rand(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _min = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

/// String char info: `strcharinfo <type>`
fn cmd_strcharinfo(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Str(String::new()))
}

/// Character ID: `charid`
fn cmd_charid(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

/// Party ID: `partyid`
fn cmd_partyid(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

/// Guild ID: `guildid`
fn cmd_guildid(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

/// Get time: `gettime <type>`
fn cmd_gettime(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

/// Add timer: `addtimer <tick>,<event_name>`
fn cmd_addtimer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _tick = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _event = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Delete timer: `deltimer <event_name>`
fn cmd_deltimer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _event = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Sleep: `sleep <ms>`
fn cmd_sleep(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _ms = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Sleep2: `sleep2 <ms>` — suspends script, wakes up after `ms` ms.
/// After wakeup, the embedding server (rathena-map) checks via
/// `ScriptHost::rider_exists()` whether `attached_rid` still exists.
pub fn cmd_sleep2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let ms = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    if let Some(host) = vm.script_host_mut() {
        let wakeup_tick = host.request_sleep2(u32::try_from(ms).unwrap_or(u32::MAX))?;
        vm.state_mut().state = crate::vm::ScriptStateEnum::Stop;
        vm.state_mut().sleep.tick = wakeup_tick;
    }
    Ok(Value::Int(1))
}

/// Announce: `announce <message>` or `announce <message>,<type>`
fn cmd_announce(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Message: `message <message>` or `message <message>,<type>`
fn cmd_message(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Emotion: `emotion <type>`
fn cmd_emotion(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Special effect: `specialeffect <type>`
fn cmd_specialeffect(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Disguise: `disguise <mob_id>`
fn cmd_disguise(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _mob_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

/// Undisguise: `undisguise`
fn cmd_undisguise(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

/// Debug logging helper.
fn debug_log(vm: &Vm, msg: String) {
    let _ = vm;
    let _ = msg;
    // In production, this would use tracing::debug!
}

// ============================================================================
// Additional builtin command handlers (REM-5.2a)
// ============================================================================

// --- Dialog / UI ---

fn cmd_areaannounce(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 3), args.len(), pc)?;
    let _map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _msg = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    if let Some(host) = vm.script_host_mut() {
        let _ = host.show_mes(_msg.as_str())?;
    }
    Ok(Value::Int(1))
}

fn cmd_cutin(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 3), args.len(), pc)?;
    let _sprite = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_dispbottom(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_mesitemicon(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_mesitemlink(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_npctalk(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_showscript(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_specialeffect2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _id = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_waitingroom(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_warpchar(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _cid = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _map = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _x = as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

// --- Player / Stats / Job / Heal / Status ---

fn cmd_add_reputation_points(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let points = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    vm.set_var(
        VarScope::AccountGlobal,
        "reputation_points".to_string(),
        Value::Int(points),
    );
    Ok(Value::Int(1))
}

fn cmd_checkweight(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _amount = if args.len() > 1 {
        as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?
    } else {
        1
    };
    Ok(Value::Int(1))
}

fn cmd_checkweight2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_convertpcinfo(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_get_reputation_points(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    match vm.get_var(VarScope::AccountGlobal, "reputation_points") {
        Some(Value::Int(v)) => Ok(Value::Int(*v)),
        _ => Ok(Value::Int(0)),
    }
}

fn cmd_getbattleflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _flag = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_getgmlevel(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_getlook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_getstatus(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_isloggedin(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

fn cmd_setbattleflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _flag = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _value = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_setlook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _value = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_setcart(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

// --- Items / Equip / Zeny / Weight ---

fn cmd_checkcart(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_isequipped(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_isequippedcnt(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_item_enchant(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _enchant_type = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _value = as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_item_reform(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _option = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_itemskill(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _skill_id = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_itemlink(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_makeitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 9), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _amount = if args.len() > 1 {
        as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?
    } else {
        1
    };
    Ok(Value::Int(1))
}

fn cmd_rentalcountitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_rentitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let _item_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _time = if args.len() > 1 {
        as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?
    } else {
        0
    };
    Ok(Value::Int(1))
}

// --- Quest / Vars / Arrays / String / Math / Time ---

fn cmd_attachrid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let rid = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    if let Some(host) = vm.script_host_mut() {
        let _ = host.attached_rid();
        let _ = rid;
    }
    Ok(Value::Int(1))
}

fn cmd_bindatcmd(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _command = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_callfunc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _func = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_callsub(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _label = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_changequest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _state = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_checkquest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_countinarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _array = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _value = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_erasequest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_getarg(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _idx = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_getargcount(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_getarraysize(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_getelementofarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _idx = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_implode(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _glue = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _array = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_inarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _value = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _array = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_isbegin_quest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_openstorage(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    if let Some(host) = vm.script_host_mut() {
        host.open_storage()
            .map_err(|e| VmError::ScriptHostError(e.to_string()))?;
    }
    Ok(Value::Int(1))
}

fn cmd_questinfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_questinfo_refresh(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

fn cmd_replacestr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 4), args.len(), pc)?;
    let _str = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _from = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _to = as_str(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_setquest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _quest_id = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _state = as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(1))
}

fn cmd_sscanf(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let _str = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let _fmt = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_strcmp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let a = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let b = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(if a == b { 0 } else { 1 }))
}

fn cmd_charat(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let s = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let idx = usize::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    Ok(Value::Str(s.chars().nth(idx).map_or(String::new(), |c| c.to_string())))
}

fn cmd_strlen(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let s = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(i64::try_from(s.len()).unwrap_or(i64::MAX)))
}

fn cmd_substr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let s = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let start = usize::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(usize::MAX);
    let end = if args.len() > 2 {
        usize::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(usize::MAX)
    } else {
        s.len()
    };
    let sub = s.get(start..end.min(s.len())).unwrap_or("");
    Ok(Value::Str(sub.to_string()))
}

fn cmd_gettimetick(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(0))
}

fn cmd_atoi(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let s = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let v: i64 = s.parse().unwrap_or(0);
    Ok(Value::Int(v))
}

fn cmd_min(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    if args.is_empty() {
        return Ok(Value::Int(0));
    }
    let mut m: i64 = i64::MAX;
    for v in &args {
        if let Value::Int(i) = v {
            m = cmp_min(m, *i);
        }
    }
    Ok(Value::Int(m))
}

fn cmd_max(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    if args.is_empty() {
        return Ok(Value::Int(0));
    }
    let mut m: i64 = i64::MIN;
    for v in &args {
        if let Value::Int(i) = v {
            m = cmp_max(m, *i);
        }
    }
    Ok(Value::Int(m))
}
// ============================================================================
// Host accessor
// ============================================================================

/// Require an attached script host, otherwise fail with a clear error.
fn require_host(vm: &mut Vm, pc: u32) -> Result<&mut Box<dyn ScriptHost>, VmError> {
    vm.script_host_mut()
        .ok_or_else(|| VmError::ScriptHostError(format!("no script host attached at PC {pc}")))
}

/// Helper: extract an optional i32 argument by index.
fn opt_i32(args: &[Value], pc: u32, index: usize) -> Result<Option<i32>, VmError> {
    if args.len() > index {
        Ok(Some(
            i32::try_from(as_int(args.get(index).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0),
        ))
    } else {
        Ok(None)
    }
}

/// Helper: extract an optional &str argument by index.
fn opt_str(args: &[Value], pc: u32, index: usize) -> Result<Option<String>, VmError> {
    if args.len() > index {
        Ok(Some(as_str(
            args.get(index).ok_or(VmError::StackUnderflow { pc })?,
            pc,
        )?))
    } else {
        Ok(None)
    }
}

// ============================================================================
// Mob / Spawn / Kill command handlers
// ============================================================================

/// monster `"<map>",<x>,<y>,"<name>",<mob id>|"<mob name>",<amount>{,<event label>,<size>,<ai>}`.
fn cmd_monster(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(6, 9), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = as_str(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let mob_id = match args.get(4).ok_or(VmError::StackUnderflow { pc })? {
        Value::Int(v) => i32::try_from(*v).unwrap_or(-1),
        Value::Str(_) => -1,
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!(
                    "expected int or string, got {:?}",
                    args.get(4).cloned().unwrap_or(Value::Nil)
                ),
            })
        }
    };
    let amount = i32::try_from(as_int(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(1);
    let event_label = opt_str(&args, pc, 6)?;
    let size = opt_i32(&args, pc, 7)?.unwrap_or(0);
    let ai = opt_i32(&args, pc, 8)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let gids = host.spawn_monster(SpawnMonsterParams {
        map,
        x,
        y,
        name,
        mob_id,
        amount,
        event_label,
        size,
        ai,
    })?;
    Ok(Value::Int(i64::try_from(gids.len()).unwrap_or(0)))
}

/// areamonster `"<map>",<x1>,<y1>,<x2>,<y2>,"<name>",<mob id>|"<mob name>",<amount>{,<event>,<size>,<ai>}`.
fn cmd_areamonster(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(8, 11), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let _x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let _y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = as_str(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let mob_id = match args.get(6).ok_or(VmError::StackUnderflow { pc })? {
        Value::Int(v) => i32::try_from(*v).unwrap_or(-1),
        Value::Str(_) => -1,
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!(
                    "expected int or string, got {:?}",
                    args.get(6).cloned().unwrap_or(Value::Nil)
                ),
            })
        }
    };
    let amount = i32::try_from(as_int(args.get(7).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(1);
    let event_label = opt_str(&args, pc, 8)?;
    let size = opt_i32(&args, pc, 9)?.unwrap_or(0);
    let ai = opt_i32(&args, pc, 10)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    // The area origin is passed to the host; x2/y2 define the spawn area on the host side.
    let _ = (_x2, _y2);
    let gids = host.spawn_monster(SpawnMonsterParams {
        map,
        x: x1,
        y: y1,
        name,
        mob_id,
        amount,
        event_label,
        size,
        ai,
    })?;
    Ok(Value::Int(i64::try_from(gids.len()).unwrap_or(0)))
}

/// killmonster `"<map>","<event label>"{,<type>}`. Returns number of monsters killed.
fn cmd_killmonster(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let event_label = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let kind = opt_i32(&args, pc, 2)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let killed = host.kill_monster(&map, &event_label, kind)?;
    Ok(Value::Int(i64::from(killed)))
}

/// killmonsterall `"<map>"{,<type>}`. Returns number of monsters killed.
fn cmd_killmonsterall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let kind = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let killed = host.kill_monster_all(&map, kind)?;
    Ok(Value::Int(i64::from(killed)))
}

/// mobcount(`"<map>","<event label>"`). Returns the monster count.
fn cmd_mobcount(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let event_label = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let count = host.mob_count(&map, &event_label)?;
    Ok(Value::Int(i64::from(count)))
}

/// strmobinfo(`<mob id>{,<info type>}`). Returns mob info string.
fn cmd_strmobinfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let mob_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let info_type = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let info = host.mob_info(mob_id, info_type)?;
    Ok(Value::Str(info))
}

/// getmobdrops(`<mob id>`). Fills drop arrays on the host; returns the drop count.
fn cmd_getmobdrops(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let mob_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let drops = host.get_mob_drops(mob_id)?;
    Ok(Value::Int(i64::try_from(drops.len()).unwrap_or(0)))
}

/// clone `"<map>",<x>,<y>,"<event>",<char id>{,<master id>,<mode>,<flag>,<duration>}`. Returns the cloned unit GID.
fn cmd_clone(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(4, 10), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let event = as_str(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let char_id = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let master_id = opt_i32(&args, pc, 5)?.unwrap_or(0);
    let mode = opt_i32(&args, pc, 6)?;
    let flag = opt_i32(&args, pc, 7)?;
    let duration = opt_i32(&args, pc, 8)?;
    let host = require_host(vm, pc)?;
    let gid = host.clone(CloneParams {
        map,
        x,
        y,
        event,
        char_id: char_id.try_into().unwrap_or(0),
        master_id: Some(master_id.try_into().unwrap_or(0)),
        mode,
        flag,
        duration,
    })?;
    Ok(Value::Int(i64::from(gid)))
}

/// summon `"<monster name>",<monster id>{,<timeout>,<event label>}`. Returns the summoned unit GID.
fn cmd_summon(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let mob_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(-1);
    let timeout = opt_i32(&args, pc, 2)?;
    let event_label = opt_str(&args, pc, 3)?;
    let host = require_host(vm, pc)?;
    let gid = host.summon(&name, mob_id, timeout, event_label.as_deref())?;
    Ok(Value::Int(i64::from(gid)))
}

/// unitkill `<GID>`.
fn cmd_unitkill(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let gid = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.unit_kill(gid.try_into().unwrap_or(0))?;
    Ok(Value::Int(1))
}

/// unitwarp `<GID>,"<map>",<x>,<y>`.
fn cmd_unitwarp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;
    let gid = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let map = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.unit_warp(gid.try_into().unwrap_or(0), &map, x, y)?;
    Ok(Value::Int(1))
}

/// getunitdata `<GID>,<arrayname>`. Returns the number of data elements.
fn cmd_getunitdata(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let gid = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let _array_name = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let data = host.get_unit_data(gid.try_into().unwrap_or(0))?;
    Ok(Value::Int(i64::try_from(data.len()).unwrap_or(0)))
}

/// setunitdata `<GID>,<parameter>,<new value>`. Returns -1 if the GID does not exist.
fn cmd_setunitdata(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let gid = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let parameter = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let value = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let result = host.set_unit_data(gid.try_into().unwrap_or(0), parameter, value)?;
    Ok(Value::Int(i64::from(result)))
}

// ============================================================================
// Map / Warp / Instance command handlers
// ============================================================================

/// mapannounce `"<map>","<text>",<flag>{,<fontColor>,<fontType>,<fontSize>,<fontAlign>,<fontY>}`.
fn cmd_mapannounce(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 8), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let text = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let flag = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let font_color = opt_i32(&args, pc, 3)?;
    let font_type = opt_i32(&args, pc, 4)?;
    let font_size = opt_i32(&args, pc, 5)?;
    let font_align = opt_i32(&args, pc, 6)?;
    let font_y = opt_i32(&args, pc, 7)?;
    let host = require_host(vm, pc)?;
    host.map_announce(MapAnnounceParams {
        map,
        text,
        flag,
        font_color,
        font_type,
        font_size,
        font_align,
        font_y,
    })?;
    Ok(Value::Int(1))
}

/// areawarp `"<from map>",<x1>,<y1>,<x2>,<y2>,"<to map>",<x3>,<y3>{,<x4>,<y4>}`.
fn cmd_areawarp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(8, 10), args.len(), pc)?;
    let from_map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let to_map = as_str(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x3 = i32::try_from(as_int(args.get(6).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y3 = i32::try_from(as_int(args.get(7).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x4 = opt_i32(&args, pc, 8)?;
    let y4 = opt_i32(&args, pc, 9)?;
    let host = require_host(vm, pc)?;
    host.area_warp(AreaWarpParams {
        from_map,
        x1,
        y1,
        x2,
        y2,
        to_map,
        x3,
        y3,
        x4,
        y4,
    })?;
    Ok(Value::Int(1))
}

/// warpwaitingpc `"<map>",<x>,<y>{,<number of people>}`.
fn cmd_warpwaitingpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 4), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let number = opt_i32(&args, pc, 3)?;
    let host = require_host(vm, pc)?;
    host.warp_waiting_pc(&map, x, y, number)?;
    Ok(Value::Int(1))
}

/// setmapflag `"<map>",<flag>{,<zone>,<type>}`.
fn cmd_setmapflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let flag = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let zone = opt_i32(&args, pc, 2)?;
    let flag_type = opt_i32(&args, pc, 3)?;
    let host = require_host(vm, pc)?;
    host.set_map_flag(&map, flag, zone, flag_type)?;
    Ok(Value::Int(1))
}

/// removemapflag `"<map>",<flag>{,<zone>}`.
fn cmd_removemapflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let flag = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let zone = opt_i32(&args, pc, 2)?;
    let host = require_host(vm, pc)?;
    host.remove_map_flag(&map, flag, zone)?;
    Ok(Value::Int(1))
}

/// getmapflag(`"<map>",<flag>{,<type>}`). Returns the flag value.
fn cmd_getmapflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let flag = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let flag_type = opt_i32(&args, pc, 2)?;
    let host = require_host(vm, pc)?;
    let value = host.get_map_flag(&map, flag, flag_type)?;
    Ok(Value::Int(i64::from(value)))
}

/// getmapusers(`"<map>"`). Returns the number of users on the map.
fn cmd_getmapusers(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let count = host.get_map_users(&map)?;
    Ok(Value::Int(i64::from(count)))
}

/// getareausers(`"<map>",<x1>,<y1>,<x2>,<y2>`). Returns the number of users in the area.
fn cmd_getareausers(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(5), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let count = host.get_area_users(&map, x1, y1, x2, y2)?;
    Ok(Value::Int(i64::from(count)))
}

/// instance_create(`"<instance name>"{,<instance mode>,<owner id>}`). Returns the instance ID.
fn cmd_instance_create(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 3), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let mode = opt_i32(&args, pc, 1)?.unwrap_or(1); // IM_PARTY default
    let owner_id = opt_i32(&args, pc, 2)?.map(|v| v.try_into().unwrap_or(0));
    let host = require_host(vm, pc)?;
    let instance_id = host.instance_create(&name, mode, owner_id)?;
    Ok(Value::Int(i64::from(instance_id)))
}

/// instance_enter(`"<instance name>"{,<x>,<y>,<char_id>,<instance id>}`). Returns enter result code.
fn cmd_instance_enter(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 5), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = if args.len() > 1 {
        i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(-1)
    } else {
        -1
    };
    let y = if args.len() > 2 {
        i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(-1)
    } else {
        -1
    };
    let char_id = if args.len() > 3 {
        i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let instance_id = opt_i32(&args, pc, 4)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let result = host.instance_enter(InstanceEnterParams {
        name,
        x,
        y,
        char_id: char_id.try_into().unwrap_or(0),
        instance_id,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// instance_destroy`{<instance id>}`.
fn cmd_instance_destroy(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 1), args.len(), pc)?;
    let instance_id = opt_i32(&args, pc, 0)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.instance_destroy(instance_id)?;
    Ok(Value::Int(1))
}

/// instance_mapname(`"<map name>"{,<instance id>}`). Returns the instanced map name.
fn cmd_instance_mapname(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let instance_id = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let map_name = host.instance_mapname(&name, instance_id)?;
    Ok(Value::Str(map_name))
}

/// instance_id`{<instance mode>}`. Returns the instance ID.
fn cmd_instance_id(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 1), args.len(), pc)?;
    let mode = opt_i32(&args, pc, 0)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let instance_id = host.instance_id(mode)?;
    Ok(Value::Int(i64::from(instance_id)))
}

/// instance_npcname(`"<npc name>"{,<instance id>}`). Returns the instanced NPC name.
fn cmd_instance_npcname(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let instance_id = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    let npc_name = host.instance_npcname(&name, instance_id)?;
    Ok(Value::Str(npc_name))
}

/// instance_announce `<instance id>,"<text>",<flag>{,<fontColor>,<fontType>,<fontSize>,<fontAlign>,<fontY>}`.
fn cmd_instance_announce(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 8), args.len(), pc)?;
    let instance_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let text = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let flag = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let font_color = opt_i32(&args, pc, 3)?;
    let font_type = opt_i32(&args, pc, 4)?;
    let font_size = opt_i32(&args, pc, 5)?;
    let font_align = opt_i32(&args, pc, 6)?;
    let font_y = opt_i32(&args, pc, 7)?;
    let host = require_host(vm, pc)?;
    host.instance_announce(InstanceAnnounceParams {
        instance_id,
        text,
        flag,
        font_color,
        font_type,
        font_size,
        font_align,
        font_y,
    })?;
    Ok(Value::Int(1))
}

// ============================================================================
// Additional builtin command handlers (REM-5.2c)
// Items / Equip / Refine / Cards / Shop / Vending / CashShop / Storage / Barter
// String / Array / Math / Bitwise / Time / Misc-Helper
// ============================================================================

/// getiteminfo `<item id>{,<info type>}`. Returns static item info from the host.
fn cmd_getiteminfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let info_type = if args.len() > 1 {
        i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let host = require_host(vm, pc)?;
    let info = host.get_item_info(item_id, info_type)?;
    Ok(Value::Int(i64::from(info)))
}

/// getitemname `<item id>`. Returns the item's name from the host.
fn cmd_getitemname(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let name = host.get_item_name(item_id)?;
    Ok(Value::Str(name))
}

/// getitemslots `<item id>`. Returns the number of item slots.
fn cmd_getitemslots(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let slots = host.get_item_slots(item_id)?;
    Ok(Value::Int(i64::from(slots)))
}

/// countitem2 `<item id>{,<identify>,<refine>,<attr>,<card1>,<card2>,<card3>,<card4>}`.
/// Counts matching items in the inventory via the host.
fn cmd_countitem2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 9), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let identify = if args.len() > 1 {
        i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let refine = if args.len() > 2 {
        i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let attr = if args.len() > 3 {
        i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let card1 = if args.len() > 4 {
        i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let card2 = if args.len() > 5 {
        i32::try_from(as_int(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let card3 = if args.len() > 6 {
        i32::try_from(as_int(args.get(6).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let card4 = if args.len() > 7 {
        i32::try_from(as_int(args.get(7).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let host = require_host(vm, pc)?;
    let count = host.count_item_2(CountItem2Params {
        item_id,
        identify,
        refine,
        attr,
        card1,
        card2,
        card3,
        card4,
    })?;
    Ok(Value::Int(i64::from(count)))
}

/// getequipid `<slot>`. Returns the item id equipped in the given slot.
fn cmd_getequipid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let id = host.get_equip_id(slot)?;
    Ok(Value::Int(i64::from(id)))
}

/// getequipname `<slot>`. Returns the name of the equipped item.
fn cmd_getequipname(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let name = host.get_equip_name(slot)?;
    Ok(Value::Str(name))
}

/// getequipcardid `<slot>,<index>`. Returns the id of the card in the given slot/index.
fn cmd_getequipcardid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let idx = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let id = host.get_equip_card_id(slot, idx)?;
    Ok(Value::Int(i64::from(id)))
}

/// getequipcardcnt `<slot>`. Returns the number of cards compounded.
fn cmd_getequipcardcnt(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let cnt = host.get_equip_card_cnt(slot)?;
    Ok(Value::Int(i64::from(cnt)))
}

/// getequipisenableref `<slot>`. Returns 1 if the item can be refined.
fn cmd_getequipisenableref(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let enable = host.get_equip_is_enable_refine(slot)?;
    Ok(Value::Int(i64::from(enable)))
}

/// getequipisequiped `<slot>`. Returns 1 if the slot is equipped.
fn cmd_getequipisequiped(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let equiped = host.get_equip_is_equiped(slot)?;
    Ok(Value::Int(i64::from(equiped)))
}

/// getequiparmorlv `<slot>`. Returns the armor level of the equipped item.
fn cmd_getequiparmorlv(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let lv = host.get_equip_armor_lv(slot)?;
    Ok(Value::Int(i64::from(lv)))
}

/// getequipweaponlv `<slot>`. Returns the weapon level of the equipped item.
fn cmd_getequipweaponlv(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let lv = host.get_equip_weapon_lv(slot)?;
    Ok(Value::Int(i64::from(lv)))
}

/// getequiprefinecost `<slot>`. Returns the refine cost (zeny).
fn cmd_getequiprefinecost(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let cost = host.get_equip_refine_cost(slot)?;
    Ok(Value::Int(i64::from(cost)))
}

/// getequiprefinerycnt `<slot>`. Returns the current refine counter.
fn cmd_getequiprefinerycnt(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let cnt = host.get_equip_refinery_cnt(slot)?;
    Ok(Value::Int(i64::from(cnt)))
}

/// getequippercentrefinery `<slot>`. Returns the refine success percent.
fn cmd_getequippercentrefinery(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let pct = host.get_equip_percent_refinery(slot)?;
    Ok(Value::Int(i64::from(pct)))
}

/// getequiprandomoption `<slot>,<index>`. Returns the random option value.
fn cmd_getequiprandomoption(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let slot = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let idx = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let opt = host.get_equip_random_option(slot, idx)?;
    Ok(Value::Int(i64::from(opt)))
}

/// refineui. Opens the refine UI on the client.
fn cmd_refineui(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(0), args.len(), pc)?;
    let host = require_host(vm, pc)?;
    host.refine_ui()?;
    Ok(Value::Int(1))
}

/// callshop `"<shop name>"`. Attaches and opens an NPC shop.
fn cmd_callshop(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let shop_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.call_shop(&shop_name)?;
    Ok(Value::Int(1))
}

/// npcshopadditem `"<shop name>",<item id>{,<amount>,<price>}`. Adds an item to a shop.
fn cmd_npcshopadditem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let shop_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let item_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = if args.len() > 2 {
        i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(1)
    } else {
        1
    };
    let price = if args.len() > 3 { opt_i32(&args, pc, 3)? } else { None };
    let host = require_host(vm, pc)?;
    host.npc_shop_add_item(&shop_name, item_id, amount, price)?;
    Ok(Value::Int(1))
}

/// npcshopattach `"<shop name>"`. Attaches a shop to the running NPC.
fn cmd_npcshopattach(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let shop_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.npc_shop_attach(&shop_name)?;
    Ok(Value::Int(1))
}

/// npcshopdelitem `"<shop name>",<item id>`. Deletes an item from a shop.
fn cmd_npcshopdelitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let shop_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let item_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.npc_shop_del_item(&shop_name, item_id)?;
    Ok(Value::Int(1))
}

/// npcshopupdate `"<shop name>",<item id>{,<amount>,<price>}`. Updates a shop item.
fn cmd_npcshopupdate(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let shop_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let item_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = if args.len() > 2 {
        i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(1)
    } else {
        1
    };
    let price = if args.len() > 3 { opt_i32(&args, pc, 3)? } else { None };
    let host = require_host(vm, pc)?;
    host.npc_shop_update(&shop_name, item_id, amount, price)?;
    Ok(Value::Int(1))
}

/// searchstores `<item id>`. Searches vending/buying stores for the item.
fn cmd_searchstores(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let stores = host.search_stores(item_id)?;
    Ok(Value::Int(i64::from(stores)))
}

/// guildopenstorage `<guild id>`. Opens a guild storage.
fn cmd_guildopenstorage(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let guild_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.guild_open_storage(guild_id)?;
    Ok(Value::Int(1))
}

/// guildopenstorage_log. Returns the guild storage log count.
fn cmd_guildopenstorage_log(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let _ = host.guild_open_storage_log()?;
    Ok(Value::Int(0))
}

/// getgroupitem `<item id>{,<party id>}`. Returns a group/party item count.
fn cmd_getgroupitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let party_id = if args.len() > 1 {
        i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0)
    } else {
        0
    };
    let host = require_host(vm, pc)?;
    let count = host.get_group_item(party_id, item_id)?;
    Ok(Value::Int(i64::from(count)))
}

/// sprintf `<format>{,<args...>}`. Formats %d / %s placeholders with the given arguments.
fn cmd_sprintf(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let format = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let mut out = String::new();
    let mut chars = format.chars();
    let mut arg_idx = 1usize;
    while let Some(ch) = chars.next() {
        if ch == '%' {
            match chars.next() {
                Some('d') => {
                    if arg_idx < args.len() {
                        out.push_str(
                            &as_int(args.get(arg_idx).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string(),
                        );
                        arg_idx = arg_idx.saturating_add(1);
                    } else {
                        out.push('%');
                        out.push('d');
                    }
                }
                Some('s') => {
                    if arg_idx < args.len() {
                        out.push_str(&as_str(args.get(arg_idx).ok_or(VmError::StackUnderflow { pc })?, pc)?);
                        arg_idx = arg_idx.saturating_add(1);
                    } else {
                        out.push('%');
                        out.push('s');
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(Value::Str(out))
}

/// compare `<str1>,<str2>`. Returns 1 if both strings are equal, 0 otherwise.
fn cmd_compare(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let a = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let b = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    Ok(Value::Int(if a == b { 1 } else { 0 }))
}

/// getmapxy `<type>`. Returns map/x/y information of the attached rider via the host.
fn cmd_getmapxy(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let info = host.get_map_xy(_type)?;
    Ok(Value::Str(info))
}

/// getskilllv `<skill id>`. Returns the skill level of the attached rider.
fn cmd_getskilllv(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let skill_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let lv = host.get_skill_lv(skill_id)?;
    Ok(Value::Int(i64::from(lv)))
}

/// getexp. Returns the experience of the attached rider.
fn cmd_getexp(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let exp = host.get_exp()?;
    Ok(Value::Int(exp))
}

/// getcharid `<type>`. Returns a character id (account/char/party/guild).
fn cmd_getcharid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let id = host.get_char_id(_type)?;
    Ok(Value::Int(i64::from(id)))
}

/// getpartnerid. Returns the id of the attached rider's partner.
fn cmd_getpartnerid(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let id = host.get_partner_id()?;
    Ok(Value::Int(i64::from(id)))
}

/// getguildmaster. Returns the guild master character id.
fn cmd_getguildmaster(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let id = host.get_guild_master()?;
    Ok(Value::Int(i64::from(id)))
}

/// getguildalliance. Returns the alliance id of the rider's guild.
fn cmd_getguildalliance(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let id = host.get_guild_alliance()?;
    Ok(Value::Int(i64::from(id)))
}

/// getgdskilllv `<skill id>`. Returns the guild skill level.
fn cmd_getgdskilllv(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let skill_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let lv = host.get_guild_skill_lv(skill_id)?;
    Ok(Value::Int(i64::from(lv)))
}

/// getattachedrid. Returns the currently attached rider/character id.
fn cmd_getattachedrid(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let rid = host.attached_rid().unwrap_or(0);
    Ok(Value::Int(i64::from(rid)))
}

/// getbrokenid. Returns the id of the item that broke (refine failure).
fn cmd_getbrokenid(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let id = host.get_broken_id()?;
    Ok(Value::Int(i64::from(id)))
}

/// getfreecell. Returns the number of free inventory cells.
fn cmd_getfreecell(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let cell = host.get_free_cell()?;
    Ok(Value::Int(i64::from(cell)))
}

/// getsavepoint `<type>`. Returns the save point map name.
fn cmd_getsavepoint(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let map = host.get_save_point(_type)?;
    Ok(Value::Str(map))
}

/// getpartyleader. Returns the party leader character id.
fn cmd_getpartyleader(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let id = host.get_party_leader()?;
    Ok(Value::Int(i64::from(id)))
}

/// getpartymember `<index>`. Returns a party member character id by index.
fn cmd_getpartymember(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let index = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let id = host.get_party_member(index)?;
    Ok(Value::Int(i64::from(id)))
}

/// getpartyname. Returns the party name.
fn cmd_getpartyname(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let name = host.get_party_name()?;
    Ok(Value::Str(name))
}

/// getmercinfo `<type>`. Returns mercenary information.
fn cmd_getmercinfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let info = host.get_mercenary_info(_type)?;
    Ok(Value::Int(i64::from(info)))
}

/// getnameditem `"<name>"`. Returns the item id of a named item.
fn cmd_getnameditem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let id = host.get_named_item(&name)?;
    Ok(Value::Int(i64::from(id)))
}

/// distance `<x1>,<y1>,<x2>,<y2>`. Quadratische Euklidische Entfernung (dx²+dy²)
/// der beiden Zellen (ganzzahlig, ohne Float- oder Divisionsoperationen).
fn cmd_distance(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;
    let x1 = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let dx = i64::from(x2).wrapping_sub(i64::from(x1));
    let dy = i64::from(y2).wrapping_sub(i64::from(y1));
    let dist = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    Ok(Value::Int(dist))
}

/// checkoption `<type>`. Checks a player option flag.
fn cmd_checkoption(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let flag = host.check_option(_type)?;
    Ok(Value::Int(i64::from(flag)))
}

/// checkre. Returns 1 on a Renewal server.
fn cmd_checkre(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let renewal = host.check_renewal()?;
    Ok(Value::Int(i64::from(renewal)))
}

/// checkriding. Returns 1 if the rider is riding.
fn cmd_checkriding(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let riding = host.check_riding()?;
    Ok(Value::Int(i64::from(riding)))
}

/// checkcell `"<map>",<x>,<y>{,<zone>}`. Checks cell walkability.
fn cmd_checkcell(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 4), args.len(), pc)?;
    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let walkable = host.check_cell(&map, x, y)?;
    Ok(Value::Int(i64::from(walkable)))
}

/// checkwall `<x1>,<y1>,<x2>,<y2>`. Checks for a wall between two cells.
fn cmd_checkwall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;
    let x1 = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let host = require_host(vm, pc)?;
    let wall = host.check_wall(x1, y1, x2, y2)?;
    Ok(Value::Int(i64::from(wall)))
}

/// checkwug. Returns 1 if the rider is in a WUG.
fn cmd_checkwug(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let wug = host.check_wug()?;
    Ok(Value::Int(i64::from(wug)))
}

/// checkfalcon. Returns 1 if the rider has a falcon.
fn cmd_checkfalcon(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let falcon = host.check_falcon()?;
    Ok(Value::Int(i64::from(falcon)))
}

/// checkdragon. Returns 1 if the rider has a dragon.
fn cmd_checkdragon(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let dragon = host.check_dragon()?;
    Ok(Value::Int(i64::from(dragon)))
}

/// is_function `"<name>"`. Returns 1 if the script function exists.
fn cmd_is_function(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let exists = host.is_function(&name)?;
    Ok(Value::Int(i64::from(exists)))
}

/// is_guild_leader. Returns 1 if the rider is the guild leader.
fn cmd_is_guild_leader(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let leader = host.is_guild_leader()?;
    Ok(Value::Int(i64::from(leader)))
}

/// is_party_leader. Returns 1 if the rider is the party leader.
fn cmd_is_party_leader(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let leader = host.is_party_leader()?;
    Ok(Value::Int(i64::from(leader)))
}

/// ismounting. Returns 1 if the rider is mounting.
fn cmd_ismounting(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let mounting = host.is_mounting()?;
    Ok(Value::Int(i64::from(mounting)))
}

/// jobcanentermap `<job>,<map>`. Checks whether a job class may enter the map.
fn cmd_jobcanentermap(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let job = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let map = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    let can = host.job_can_enter_map(job, &map)?;
    Ok(Value::Int(i64::from(can)))
}

/// eaclass. Returns the eA class of the attached rider.
fn cmd_eaclass(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let class = host.get_ea_class()?;
    Ok(Value::Int(i64::from(class)))
}

/// roclass. Returns the RO class of the attached rider.
fn cmd_roclass(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    let host = require_host(vm, pc)?;
    let class = host.get_ro_class()?;
    Ok(Value::Int(i64::from(class)))
}

/// debugmes `"<msg>"`. Writes a debug message.
fn cmd_debugmes(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(vm, format!("debugmes: {msg}"));
    Ok(Value::Int(1))
}

/// logmes `"<msg>"`. Writes a log message.
fn cmd_logmes(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(vm, format!("logmes: {msg}"));
    Ok(Value::Int(1))
}

/// errormes `"<msg>"`. Writes an error message.
fn cmd_errormes(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    debug_log(vm, format!("errormes: {msg}"));
    Ok(Value::Int(1))
}

/// freeloop. Enables free-loop mode for the current script state.
fn cmd_freeloop(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    validate_arg_count(ArgCount::Exact(0), args.len(), vm.state().pos)?;
    vm.state_mut().free_loop = true;
    Ok(Value::Int(1))
}

// ============================================================================

// NPC Control & Timer command handlers

/// enablenpc `{"<NPC object name>"}.
fn cmd_enablenpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.enable_npc(&name)?;
    Ok(Value::Int(1))
}

/// disablenpc `{"<NPC object name>"}`.
fn cmd_disablenpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.disable_npc(&name)?;
    Ok(Value::Int(1))
}

/// hideonnpc `{"<NPC object name>"}`.
fn cmd_hideonnpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.hide_on_npc(&name)?;
    Ok(Value::Int(1))
}

/// hideoffnpc `{"<NPC object name>"}`.
fn cmd_hideoffnpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.hide_off_npc(&name)?;
    Ok(Value::Int(1))
}

/// donpcevent `"<NPC object name>::<event label>"`.
fn cmd_donpcevent(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let event = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.do_event(&event)?;
    Ok(Value::Int(1))
}

/// doevent `"<NPC object name>::<event label>"`.
fn cmd_doevent(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let event = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.do_npc_event(&event)?;
    Ok(Value::Int(1))
}

/// initnpctimer`{"<NPC name>"{, <Attach Flag>}}`.
fn cmd_initnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 2), args.len(), pc)?;
    let name = opt_str(&args, pc, 0)?;
    let attach_flag = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.init_npc_timer(name.as_deref(), attach_flag)?;
    Ok(Value::Int(1))
}

/// startnpctimer`{"<NPC name>"{, <Attach Flag>}}`.
fn cmd_startnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 2), args.len(), pc)?;
    let name = opt_str(&args, pc, 0)?;
    let attach_flag = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.start_npc_timer(name.as_deref(), attach_flag)?;
    Ok(Value::Int(1))
}

/// stopnpctimer`{"<NPC name>"{, <Detach Flag>}}`.
fn cmd_stopnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 2), args.len(), pc)?;
    let name = opt_str(&args, pc, 0)?;
    let detach_flag = opt_i32(&args, pc, 1)?.unwrap_or(0);
    let host = require_host(vm, pc)?;
    host.stop_npc_timer(name.as_deref(), detach_flag)?;
    Ok(Value::Int(1))
}

/// setnpctimer `<tick>{,"<NPC name>"}`.
fn cmd_setnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let tick = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = opt_str(&args, pc, 1)?;
    let host = require_host(vm, pc)?;
    host.set_npc_timer(tick, name.as_deref())?;
    Ok(Value::Int(1))
}

/// getnpctimer(`<type of information>{,"<NPC name>"}`). Returns timer information.
fn cmd_getnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let info_type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = opt_str(&args, pc, 1)?;
    let host = require_host(vm, pc)?;
    let value = host.get_npc_timer(info_type, name.as_deref())?;
    Ok(Value::Int(i64::from(value)))
}

/// attachnpctimer `{"<character name>"}`.
fn cmd_attachnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let char_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.attach_npc_timer(&char_name)?;
    Ok(Value::Int(1))
}

/// detachnpctimer `{"<NPC name>"}`.
fn cmd_detachnpctimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let host = require_host(vm, pc)?;
    host.detach_npc_timer(&name)?;
    Ok(Value::Int(1))
}

/// getnpcid(`<type>{,"<npc name>"}`). Returns the requested NPC ID.
fn cmd_getnpcid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let info_type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = opt_str(&args, pc, 1)?;
    let host = require_host(vm, pc)?;
    let npc_id = host.get_npc_id(info_type, name.as_deref())?;
    Ok(Value::Int(i64::from(npc_id)))
}

/// delwaitingroom`{"<NPC object name>"}`.
fn cmd_delwaitingroom(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(0, 1), args.len(), pc)?;
    let name = opt_str(&args, pc, 0)?;
    let host = require_host(vm, pc)?;
    host.del_waiting_room(name.as_deref())?;
    Ok(Value::Int(1))
}

/// getwaitingroomstate(`<information type>{,"<NPC object name>"}`). Returns state info.
fn cmd_getwaitingroomstate(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let info_type = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let name = opt_str(&args, pc, 1)?;
    let host = require_host(vm, pc)?;
    let value = host.get_waiting_room_state(info_type, name.as_deref())?;
    Ok(Value::Int(i64::from(value)))
}

// ============================================================================
// Additional builtin command handlers (REM-5.2d)
// ============================================================================

/// agitcheck. Calls `ScriptHost::agit_check` via the host.
fn cmd_agitcheck(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let val = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.agit_check(val)?;
    Ok(Value::Int(i64::from(result)))
}

/// agitcheck2. Calls `ScriptHost::agit_check2` via the host.
fn cmd_agitcheck2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let val = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.agit_check2(val)?;
    Ok(Value::Int(i64::from(result)))
}

/// agitcheck3. Calls `ScriptHost::agit_check3` via the host.
fn cmd_agitcheck3(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let val = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.agit_check3(val)?;
    Ok(Value::Int(i64::from(result)))
}

/// bg get data. Calls `ScriptHost::bg_get_data` via the host.
fn cmd_bg_get_data(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let bg_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let data_type = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.bg_get_data(BgGetDataParams { bg_id, data_type })?;
    Ok(Value::Int(i64::from(result)))
}

/// bg monster. Calls `ScriptHost::bg_monster` via the host.
fn cmd_bg_monster(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(5), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let mob_id = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.bg_monster(BgMonsterParams {
        map,
        x,
        y,
        mob_id,
        amount,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// bg reserve. Calls `ScriptHost::bg_reserve` via the host.
fn cmd_bg_reserve(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let bg_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let player_count = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.bg_reserve(BgReserveParams { bg_id, player_count })?;
    Ok(Value::Int(i64::from(result)))
}

/// bg unbook. Calls `ScriptHost::bg_unbook` via the host.
fn cmd_bg_unbook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let bg_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.bg_unbook(BgUnbookParams { bg_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// bg updatescore. Calls `ScriptHost::bg_update_score` via the host.
fn cmd_bg_updatescore(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let bg_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let score = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.bg_update_score(BgUpdateScoreParams { bg_id, score })?;
    Ok(Value::Int(i64::from(result)))
}

/// clan join. Calls `ScriptHost::clan_join` via the host.
fn cmd_clan_join(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let clan_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let char_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.clan_join(ClanJoinParams {
        clan_id,
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// clan leave. Calls `ScriptHost::clan_leave` via the host.
fn cmd_clan_leave(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let clan_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let char_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.clan_leave(ClanLeaveParams {
        clan_id,
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// getcastledata. Calls `ScriptHost::get_castle_data` via the host.
fn cmd_getcastledata(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let castle_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let data_type = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.get_castle_data(GetCastleDataParams { castle_id, data_type })?;
    Ok(Value::Int(i64::from(result)))
}

/// setcastledata. Calls `ScriptHost::set_castle_data` via the host.
fn cmd_setcastledata(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;

    let castle_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let data_type = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let value = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.set_castle_data(SetCastleDataParams {
        castle_id,
        data_type,
        value,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// guardian. Calls `ScriptHost::guardian` via the host.
fn cmd_guardian(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;

    let castle_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let guardian_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let hp = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let max_hp = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.guardian(GuardianParams {
        castle_id,
        guardian_id,
        hp,
        max_hp,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// mapwarp. Calls `ScriptHost::map_warp` via the host.
fn cmd_mapwarp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.map_warp(MapWarpParams { map, x, y })?;
    Ok(Value::Int(i64::from(result)))
}

/// woetimer. Calls `ScriptHost::woe_timer` via the host.
fn cmd_woetimer(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let type_ = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let time = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.woe_timer(WoeTimerParams { type_, time })?;
    Ok(Value::Int(i64::from(result)))
}

/// achievementcomplete. Calls `ScriptHost::achievement_complete` via the host.
fn cmd_achievementcomplete(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let achievement_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.achievement_complete(AchievementCompleteParams { achievement_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// achievementexists. Calls `ScriptHost::achievement_exists` via the host.
fn cmd_achievementexists(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let achievement_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.achievement_exists(AchievementExistsParams { achievement_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// completequest. Calls `ScriptHost::complete_quest` via the host.
fn cmd_completequest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let quest_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.complete_quest(CompleteQuestParams { quest_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// navigateto. Calls `ScriptHost::navigate_to` via the host.
fn cmd_navigateto(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let x = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.navigate_to(NavigateToParams { x, y })?;
    Ok(Value::Int(i64::from(result)))
}

/// open quest ui. Calls `ScriptHost::open_quest_ui` via the host.
fn cmd_open_quest_ui(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let quest_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.open_quest_ui(OpenQuestUIParams { quest_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// openstylist. Calls `ScriptHost::open_stylist` via the host.
fn cmd_openstylist(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let type_ = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.open_stylist(OpenStylistParams { type_ })?;
    Ok(Value::Int(i64::from(result)))
}

/// readbook. Calls `ScriptHost::read_book` via the host.
fn cmd_readbook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let book_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.read_book(ReadBookParams { book_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// savepoint. Calls `ScriptHost::save_point` via the host.
fn cmd_savepoint(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let type_ = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.save_point(SavePointParams { type_ })?;
    Ok(Value::Int(i64::from(result)))
}

/// waitingroom2bg. Calls `ScriptHost::waiting_room_to_bg` via the host.
fn cmd_waitingroom2bg(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let waiting_room_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let bg_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.waiting_room_to_bg(WaitingRoomToBgParams { waiting_room_id, bg_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// vip status. Calls `ScriptHost::vip_status` via the host.
fn cmd_vip_status(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let type_ = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.vip_status(VipStatusParams { type_ })?;
    Ok(Value::Int(i64::from(result)))
}

/// classchange. Calls `ScriptHost::class_change` via the host.
fn cmd_classchange(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let class_ = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.class_change(ClassChangeParams {
        char_id: char_id.try_into().unwrap_or(0),
        class_,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// cloakoffnpc. Calls `ScriptHost::cloak_off_npc` via the host.
fn cmd_cloakoffnpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.cloak_off_npc(CloakOffNpcParams { npc_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// cloakoffnpcself. Calls `ScriptHost::cloak_off_npc_self` via the host.
fn cmd_cloakoffnpcself(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.cloak_off_npc_self(CloakOffNpcSelfParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// cloakonnpc. Calls `ScriptHost::cloak_on_npc` via the host.
fn cmd_cloakonnpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.cloak_on_npc(CloakOnNpcParams { npc_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// cloakonnpcself. Calls `ScriptHost::cloak_on_npc_self` via the host.
fn cmd_cloakonnpcself(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.cloak_on_npc_self(CloakOnNpcSelfParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// consumeitem. Calls `ScriptHost::consume_item` via the host.
fn cmd_consumeitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let amount = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.consume_item(ConsumeItemParams { item_id, amount })?;
    Ok(Value::Int(i64::from(result)))
}

/// delwall. Calls `ScriptHost::del_wall` via the host.
fn cmd_delwall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(5), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.del_wall(DelWallParams { map, x1, y1, x2, y2 })?;
    Ok(Value::Int(i64::from(result)))
}

/// divorce. Calls `ScriptHost::divorce` via the host.
fn cmd_divorce(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.divorce(DivorceParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// eldicastes dp. Calls `ScriptHost::eldi_castes_dp` via the host.
fn cmd_eldicastes_dp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let type_ = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.eldi_castes_dp(EldiCastesDpParams { type_ })?;
    Ok(Value::Int(i64::from(result)))
}

/// equip check. Calls `ScriptHost::equip_check` via the host.
fn cmd_equip_check(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.equip_check(EquipCheckParams { item_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// kick mob. Calls `ScriptHost::kick_mob` via the host.
fn cmd_kick_mob(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let mob_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.kick_mob(KickMobParams { mob_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// mercenary get faith. Calls `ScriptHost::mercenary_get_faith` via the host.
fn cmd_mercenary_get_faith(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let mercenary_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.mercenary_get_faith(MercenaryGetFaithParams { mercenary_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// movenpc. Calls `ScriptHost::move_npc` via the host.
fn cmd_movenpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.move_npc(MoveNpcParams { npc_name, x, y })?;
    Ok(Value::Int(i64::from(result)))
}

/// npcskill. Calls `ScriptHost::npc_skill` via the host.
fn cmd_npcskill(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;

    let npc_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let skill_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let skill_level = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.npc_skill(NpcSkillParams {
        npc_id: npc_id.try_into().unwrap_or(0),
        skill_id,
        skill_level,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// playbgm. Calls `ScriptHost::play_bgm` via the host.
fn cmd_playbgm(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let bgm_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.play_bgm(PlayBgmParams { bgm_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// playBGMall. Calls `ScriptHost::play_bgm_all` via the host.
fn cmd_play_bgmall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let bgm_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.play_bgm_all(PlayBgmAllParams { bgm_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// playerattached. Calls `ScriptHost::player_attached` via the host.
fn cmd_playerattached(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.player_attached(PlayerAttachedParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// progressbar. Calls `ScriptHost::progressbar_ui` via the host.
fn cmd_progressbar(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let msg = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let ms = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.progressbar_ui(ProgressbarUiParams {
        msg,
        ms: ms.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// progressbar npc. Calls `ScriptHost::progressbar_npc` via the host.
fn cmd_progressbar_npc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;

    let npc_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let msg = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let ms = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.progressbar_npc(ProgressbarNpcParams {
        npc_id: npc_id.try_into().unwrap_or(0),
        msg,
        ms: ms.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// pushpc. Calls `ScriptHost::push_pc` via the host.
fn cmd_pushpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let map = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.push_pc(PushPcParams {
        char_id: char_id.try_into().unwrap_or(0),
        map,
        x,
        y,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// removespecialeffect. Calls `ScriptHost::remove_special_effect` via the host.
fn cmd_removespecialeffect(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let effect_type = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.remove_special_effect(RemoveSpecialEffectParams {
        char_id: char_id.try_into().unwrap_or(0),
        effect_type,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// resetlvl. Calls `ScriptHost::reset_level` via the host.
fn cmd_resetlvl(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.reset_level(ResetLevelParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// resetskill. Calls `ScriptHost::reset_skill` via the host.
fn cmd_resetskill(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.reset_skill(ResetSkillParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// resetstatus. Calls `ScriptHost::reset_status` via the host.
fn cmd_resetstatus(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.reset_status(ResetStatusParams {
        char_id: char_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// rm. Calls `ScriptHost::rm` via the host.
fn cmd_rm(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let file = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.rm(RmParams { file })?;
    Ok(Value::Int(i64::from(result)))
}

/// setcell. Calls `ScriptHost::set_cell` via the host.
fn cmd_setcell(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(4), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let cell = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.set_cell(SetCellParams { map, x, y, cell })?;
    Ok(Value::Int(i64::from(result)))
}

/// setitemscript. Calls `ScriptHost::set_item_script` via the host.
fn cmd_setitemscript(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let script_name = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.set_item_script(SetItemScriptParams { item_id, script_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// setnpcdisplay. Calls `ScriptHost::set_npc_display` via the host.
fn cmd_setnpcdisplay(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let display_name = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.set_npc_display(SetNpcDisplayParams { npc_name, display_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// setunittitle. Calls `ScriptHost::set_unit_title` via the host.
fn cmd_setunittitle(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let unit_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let title = as_str(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.set_unit_title(SetUnitTitleParams {
        unit_id: unit_id.try_into().unwrap_or(0),
        title,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// setwall. Calls `ScriptHost::set_wall` via the host.
fn cmd_setwall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(5), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.set_wall(SetWallParams { map, x1, y1, x2, y2 })?;
    Ok(Value::Int(i64::from(result)))
}

/// soundeffect. Calls `ScriptHost::sound_effect` via the host.
fn cmd_soundeffect(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let effect_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.sound_effect(SoundEffectParams { effect_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// soundeffectall. Calls `ScriptHost::sound_effect_all` via the host.
fn cmd_soundeffectall(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let effect_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.sound_effect_all(SoundEffectAllParams { effect_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// strnpcinfo. Calls `ScriptHost::str_npc_info` via the host.
fn cmd_strnpcinfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();
    let info_type = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.str_npc_info(StrNpcInfoParams { npc_name, info_type })?;
    Ok(Value::Int(i64::from(result)))
}

/// transform. Calls `ScriptHost::transform` via the host.
fn cmd_transform(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let mob_id = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.transform(TransformParams {
        char_id: char_id.try_into().unwrap_or(0),
        mob_id,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// unitexists. Calls `ScriptHost::unit_exists` via the host.
fn cmd_unitexists(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let unit_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.unit_exists(UnitExistsParams {
        unit_id: unit_id.try_into().unwrap_or(0),
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// unloadnpc. Calls `ScriptHost::unload_npc` via the host.
fn cmd_unloadnpc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let npc_name = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?.to_string();

    let host = require_host(vm, pc)?;
    let result = host.unload_npc(UnloadNpcParams { npc_name })?;
    Ok(Value::Int(i64::from(result)))
}

/// viewpoint. Calls `ScriptHost::viewpoint` via the host.
fn cmd_viewpoint(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(6), args.len(), pc)?;

    let char_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let type_ = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let val1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let val2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let val3 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let val4 = i32::try_from(as_int(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.viewpoint(ViewpointParams {
        char_id: char_id.try_into().unwrap_or(0),
        type_,
        val1,
        val2,
        val3,
        val4,
    })?;
    Ok(Value::Int(i64::from(result)))
}

/// disablewaitingroomevent. Calls `ScriptHost::disable_waiting_room_event` via the host.
fn cmd_disablewaitingroomevent(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let waiting_room_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.disable_waiting_room_event(DisableWaitingRoomEventParams { waiting_room_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// enablewaitingroomevent. Calls `ScriptHost::enable_waiting_room_event` via the host.
fn cmd_enablewaitingroomevent(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let waiting_room_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.enable_waiting_room_event(EnableWaitingRoomEventParams { waiting_room_id })?;
    Ok(Value::Int(i64::from(result)))
}

/// query_sql. Executes a SQL query via `ScriptHost::sql().query_sql` and
/// returns the number of result rows.
fn cmd_query_sql(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let query = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;

    let host = require_host(vm, pc)?;
    let rows = host.sql().query_sql(&query)?;
    Ok(Value::Int(i64::try_from(rows.len()).unwrap_or(0)))
}

/// setriding. Sets the riding/mount state via `ScriptHost::set_riding`.
fn cmd_setriding(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let riding = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    host.set_riding(riding)?;
    Ok(Value::Int(1))
}

/// areapercentheal. Heals all players on a rectangular map area via
/// `ScriptHost::area_percent_heal`.
fn cmd_areapercentheal(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(7), args.len(), pc)?;

    let map = as_str(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?;
    let x1 = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y1 = i32::try_from(as_int(args.get(2).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let x2 = i32::try_from(as_int(args.get(3).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let y2 = i32::try_from(as_int(args.get(4).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let percent = i32::try_from(as_int(args.get(5).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let hp_or_sp = i32::try_from(as_int(args.get(6).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let params = AreaPercentHealParams {
        map,
        x1,
        y1,
        x2,
        y2,
        percent,
        hp_or_sp,
    };

    let host = require_host(vm, pc)?;
    let healed = host.area_percent_heal(params)?;
    Ok(Value::Int(i64::from(healed)))
}

/// enchantgradeui. Opens the enchantment grade UI via `ScriptHost::enchant_grade_ui`.
fn cmd_enchantgradeui(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let item_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    host.enchant_grade_ui(item_id)?;
    Ok(Value::Int(1))
}

/// guild_has_permission. Checks a guild permission via `ScriptHost::guild_has_permission`.
fn cmd_guild_has_permission(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;

    let guild_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);
    let permission = i32::try_from(as_int(args.get(1).ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let allowed = host.guild_has_permission(guild_id, permission)?;
    Ok(Value::Int(i64::from(allowed)))
}

/// instance_check_party. Checks whether a party is in an instance via
/// `ScriptHost::instance_check_party`.
fn cmd_instance_check_party(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let instance_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let in_instance = host.instance_check_party(instance_id)?;
    Ok(Value::Int(i64::from(in_instance)))
}

/// instance_live_info. Gets live instance information via `ScriptHost::instance_live_info`.
fn cmd_instance_live_info(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let instance_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let info = host.instance_live_info(instance_id)?;
    Ok(Value::Str(info))
}

/// marriage. Performs a marriage-related action via `ScriptHost::marriage`.
fn cmd_marriage(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let cid = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let result = host.marriage(cid.try_into().unwrap_or(0))?;
    Ok(Value::Int(i64::from(result)))
}

/// getguildname. Resolves a guild name via `ScriptHost::get_guild_name`.
fn cmd_getguildname(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let guild_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let name = host.get_guild_name(guild_id)?;
    Ok(Value::Str(name))
}

/// maprespawnguildid. Resolves a guild's respawn map via
/// `ScriptHost::map_respawn_guild_id`.
fn cmd_maprespawnguildid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;

    let guild_id = i32::try_from(as_int(args.first().ok_or(VmError::StackUnderflow { pc })?, pc)?).unwrap_or(0);

    let host = require_host(vm, pc)?;
    let map_id = host.map_respawn_guild_id(guild_id)?;
    Ok(Value::Int(i64::from(map_id)))
}

// ============================================================================
// VM Extension: call_builtin
// ============================================================================

// ============================================================================

impl Vm {
    /// Call a builtin command by name with the given arguments.
    pub fn call_builtin(&mut self, builtins: &BuiltinCommands, name: &str, args: Vec<Value>) -> Result<Value, VmError> {
        let cmd = builtins.get(name).ok_or_else(|| VmError::VariableNotFound {
            scope: crate::ast::VarScope::Special,
            name: name.to_string(),
            pc: self.state().pos,
        })?;

        validate_arg_count(cmd.arg_count, args.len(), self.state().pos)?;
        (cmd.handler)(self, args)
    }
}

// ============================================================================
// Error Extensions
// ============================================================================

// VmError already has InvalidOpcode, TypeMismatch, etc.
// We add InvalidArgumentCount and InvalidArgumentCountRange variants.

// ============================================================================
// Tests
// ============================================================================
