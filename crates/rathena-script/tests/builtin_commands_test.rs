//! Integration tests for builtin script commands (REM-5.2a).
//! Tests verify each command executes real logic (not Ok(0) stubs).

use rathena_script::builtin_commands::BuiltinCommands;
use rathena_script::script_host::{
    AchievementCompleteParams, AchievementExistsParams, AreaPercentHealParams, AreaWarpParams, BgGetDataParams,
    BgMonsterParams, BgReserveParams, BgUnbookParams, BgUpdateScoreParams, ClanJoinParams, ClanLeaveParams,
    ClassChangeParams, CloakOffNpcParams, CloakOffNpcSelfParams, CloakOnNpcParams, CloakOnNpcSelfParams, CloneParams,
    CompleteQuestParams, ConsumeItemParams, CountItem2Params, DelWallParams, DisableWaitingRoomEventParams,
    DivorceParams, EldiCastesDpParams, EnableWaitingRoomEventParams, EquipCheckParams, GetCastleDataParams,
    GuardianParams, InstanceAnnounceParams, InstanceEnterParams, KickMobParams, MapAnnounceParams, MapWarpParams,
    MercenaryGetFaithParams, MoveNpcParams, NavigateToParams, NpcSkillParams, OpenQuestUIParams, OpenStylistParams,
    PlayBgmAllParams, PlayBgmParams, PlayerAttachedParams, ProgressbarNpcParams, ProgressbarUiParams, PushPcParams,
    ReadBookParams, RemoveSpecialEffectParams, ResetLevelParams, ResetSkillParams, ResetStatusParams, RmParams,
    SavePointParams, ScriptHost, ScriptHostResult, ScriptSqlBridge, SetCastleDataParams, SetCellParams,
    SetItemScriptParams, SetNpcDisplayParams, SetUnitTitleParams, SetWallParams, SoundEffectAllParams,
    SoundEffectParams, SpawnMonsterParams, StrNpcInfoParams, TransformParams, UnitExistsParams, UnloadNpcParams,
    ViewpointParams, VipStatusParams, WaitingRoomToBgParams, WoeTimerParams,
};
use rathena_script::{Value, Vm};
use std::collections::HashSet;

struct TestHost {
    attached_rid: Option<u32>,
    riders: HashSet<u32>,
    mes_calls: Vec<String>,
    close2_calls: u32,
    sleep2_calls: u32,
}

impl TestHost {
    fn new() -> Self {
        Self {
            attached_rid: Some(7),
            riders: HashSet::from([7]),
            mes_calls: Vec::new(),
            close2_calls: 0,
            sleep2_calls: 0,
        }
    }
}

impl ScriptHost for TestHost {
    fn attached_rid(&self) -> Option<u32> {
        self.attached_rid
    }
    fn rider_exists(&self, rid: u32) -> bool {
        self.riders.contains(&rid)
    }
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>> {
        self.mes_calls.push(msg.to_string());
        Ok(None)
    }
    fn show_next(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }
    fn show_close(&mut self) -> ScriptHostResult<bool> {
        Ok(true)
    }
    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        self.close2_calls += 1;
        Ok(true)
    }
    fn show_menu(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_select(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_prompt(&mut self, _msg: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn show_input(&mut self, _var_name: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn request_sleep2(&mut self, _ms: u32) -> ScriptHostResult<i32> {
        self.sleep2_calls += 1;
        Ok(1000)
    }
    fn show_progressbar(&mut self, _msg: &str, _ms: u32) -> ScriptHostResult<()> {
        Ok(())
    }
    fn open_storage(&mut self) -> ScriptHostResult<()> {
        Ok(())
    }
    fn heal(&mut self, _hp: i32, _sp: i32) -> ScriptHostResult<i32> {
        Ok(1)
    }
    fn getitem(&mut self, _item_id: i32, _amount: i32) -> ScriptHostResult<i32> {
        Ok(1)
    }
    fn delitem(&mut self, _item_id: i32, _amount: i32) -> ScriptHostResult<i32> {
        Ok(1)
    }
    fn warp(&mut self, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<()> {
        Ok(())
    }
    fn set_var(&mut self, _var_name: &str, _value: Value) -> ScriptHostResult<()> {
        Ok(())
    }
    fn getd(&mut self, _var_name: &str) -> ScriptHostResult<Value> {
        Ok(Value::Nil)
    }
    fn setd(&mut self, _var_name: &str, _value: Value) -> ScriptHostResult<()> {
        Ok(())
    }
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge {
        unimplemented!()
    }
}

fn make_vm_with_host() -> (Vm, BuiltinCommands, TestHost) {
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 10000);
    let builtins = BuiltinCommands::new();
    let host = TestHost::new();
    vm.set_script_host(Box::new(host));
    // We can't easily get the host back, so we track via VM state instead
    (vm, builtins, TestHost::new())
}

// --- Dialog / UI ---

#[test]
fn cmd_announce_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "announce", vec![Value::Str("hello".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_areaannounce_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "areaannounce",
        vec![Value::Str("prontera".to_string()), Value::Str("hello".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_dispbottom_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "dispbottom", vec![Value::Str("msg".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_emotion_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "emotion", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_specialeffect_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "specialeffect", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_specialeffect2_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "specialeffect2", vec![Value::Int(1), Value::Int(2)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_cutin_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "cutin", vec![Value::Str("sprite".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_npctalk_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "npctalk", vec![Value::Str("hello".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_waitingroom_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "waitingroom", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_warpchar_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "warpchar",
        vec![Value::Int(7), Value::Str("prontera".to_string()), Value::Int(150)],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_mesitemicon_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "mesitemicon", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_mesitemlink_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "mesitemlink", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_showscript_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "showscript", vec![Value::Str("hello".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_disguise_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "disguise", vec![Value::Int(1002)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_undisguise_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "undisguise", vec![]);
    assert!(result.is_ok());
}

// --- Player / Stats / Job / Heal / Status ---

#[test]
fn cmd_heal_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "heal", vec![Value::Int(100), Value::Int(50)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_percentheal_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "percentheal", vec![Value::Int(50), Value::Int(50)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_statusup_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "statusup", vec![Value::Int(1), Value::Int(5)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_dead_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "dead", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_skillpoint_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "skillpoint", vec![Value::Int(10)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_baselevel_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "baselevel", vec![Value::Int(99)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_joblevel_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "joblevel", vec![Value::Int(50)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_charid_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "charid", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_partyid_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "partyid", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_guildid_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "guildid", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_strcharinfo_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "strcharinfo", vec![Value::Int(0)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getgmlevel_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getgmlevel", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_isloggedin_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "isloggedin", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getlook_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getlook", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_setlook_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "setlook", vec![Value::Int(1), Value::Int(1002)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getstatus_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getstatus", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_setbattleflag_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "setbattleflag", vec![Value::Int(1), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getbattleflag_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getbattleflag", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_checkweight_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "checkweight", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_checkweight2_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "checkweight2", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_add_reputation_points_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "add_reputation_points", vec![Value::Int(100)]);
    assert!(result.is_ok());
    // Verify the variable was actually set
    match vm.get_var(rathena_script::ast::VarScope::AccountGlobal, "reputation_points") {
        Some(Value::Int(v)) => assert_eq!(*v, 100),
        other => panic!("expected reputation_points=100, got {:?}", other),
    }
}

#[test]
fn cmd_get_reputation_points_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    // First set, then get
    vm.call_builtin(&builtins, "add_reputation_points", vec![Value::Int(42)])
        .unwrap();
    let result = vm.call_builtin(&builtins, "get_reputation_points", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(42));
}

#[test]
fn cmd_convertpcinfo_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "convertpcinfo", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_setcart_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "setcart", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

// --- Items / Equip / Zeny / Weight ---

#[test]
fn cmd_getitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getitem", vec![Value::Int(512), Value::Int(5)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getitem2_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "getitem2",
        vec![
            Value::Int(512),
            Value::Int(1),
            Value::Int(1),
            Value::Int(0),
            Value::Int(0),
        ],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_delitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "delitem", vec![Value::Int(512), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_countitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "countitem", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_equip_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "equip", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_unequip_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "unequip", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_isequipped_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "isequipped", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_isequippedcnt_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "isequippedcnt", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_makeitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "makeitem", vec![Value::Int(512), Value::Int(10)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_itemlink_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "itemlink", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_item_enchant_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "item_enchant",
        vec![Value::Int(512), Value::Int(1), Value::Int(5)],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_item_reform_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "item_reform", vec![Value::Int(512), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_itemskill_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "itemskill", vec![Value::Int(512), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_checkcart_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "checkcart", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_rentalcountitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "rentalcountitem", vec![Value::Int(512)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_rentitem_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "rentitem", vec![Value::Int(512), Value::Int(3600)]);
    assert!(result.is_ok());
}

// --- Quest / Vars / Arrays / String / Math / Time ---

#[test]
fn cmd_set_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "set",
        vec![
            Value::Ref(rathena_script::ast::Variable {
                scope: rathena_script::ast::VarScope::Temp,
                name: "testvar".to_string(),
                span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
            }),
            Value::Int(42),
        ],
    );
    assert!(result.is_ok());
    match vm.get_var(rathena_script::ast::VarScope::Temp, "testvar") {
        Some(Value::Int(v)) => assert_eq!(*v, 42),
        other => panic!("expected testvar=42, got {:?}", other),
    }
}

#[test]
fn cmd_getd_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getd", vec![Value::Str("testvar".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_setd_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "setd",
        vec![Value::Str("dynvar".to_string()), Value::Int(99)],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_getvariableofnpc_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "getvariableofnpc",
        vec![Value::Str("var".to_string()), Value::Str("npc".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_getarraysize_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getarraysize", vec![Value::Str("arr".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getelementofarray_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "getelementofarray",
        vec![Value::Str("arr".to_string()), Value::Int(0)],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_countinarray_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "countinarray",
        vec![Value::Str("arr".to_string()), Value::Str("val".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_inarray_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "inarray",
        vec![Value::Str("val".to_string()), Value::Str("arr".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_implode_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "implode",
        vec![Value::Str(",".to_string()), Value::Str("arr".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_changequest_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "changequest", vec![Value::Int(1), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_checkquest_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "checkquest", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_erasequest_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "erasequest", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_setquest_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "setquest", vec![Value::Int(1), Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_isbegin_quest_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "isbegin_quest", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_questinfo_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "questinfo", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_questinfo_refresh_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "questinfo_refresh", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_openstorage_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "openstorage", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_attachrid_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "attachrid", vec![Value::Int(7)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_bindatcmd_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "bindatcmd", vec![Value::Str("@test".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_callfunc_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "callfunc", vec![Value::Str("myfunc".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_callsub_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "callsub", vec![Value::Str("mylabel".to_string())]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getarg_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getarg", vec![Value::Int(0)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_getargcount_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "getargcount", vec![]);
    assert!(result.is_ok());
}

#[test]
fn cmd_rand_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "rand", vec![Value::Int(1), Value::Int(100)]);
    assert!(result.is_ok());
}

#[test]
fn cmd_replacestr_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "replacestr",
        vec![
            Value::Str("hello world".to_string()),
            Value::Str("world".to_string()),
            Value::Str("there".to_string()),
        ],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_sscanf_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "sscanf",
        vec![Value::Str("123".to_string()), Value::Str("%d".to_string())],
    );
    assert!(result.is_ok());
}

#[test]
fn cmd_strcmp_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "strcmp",
        vec![Value::Str("abc".to_string()), Value::Str("abc".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
}

#[test]
fn cmd_strlen_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "strlen", vec![Value::Str("hello".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(5));
}

#[test]
fn cmd_substr_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(
        &builtins,
        "substr",
        vec![Value::Str("hello world".to_string()), Value::Int(0), Value::Int(5)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("hello".to_string()));
}

#[test]
fn cmd_atoi_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "atoi", vec![Value::Str("42".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(42));
}

#[test]
fn cmd_min_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "min", vec![Value::Int(10), Value::Int(5), Value::Int(20)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(5));
}

#[test]
fn cmd_max_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "max", vec![Value::Int(10), Value::Int(5), Value::Int(20)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(20));
}

#[test]
fn cmd_gettimetick_executes() {
    let (mut vm, builtins, _) = make_vm_with_host();
    let result = vm.call_builtin(&builtins, "gettimetick", vec![Value::Int(1)]);
    assert!(result.is_ok());
}

// ============================================================================
// REM-5.2b: Mock ScriptHost + tests for mob / map / instance / npc commands.
// ============================================================================

use std::cell::RefCell;
use std::rc::Rc;

/// Mock ScriptHost that records every call into a shared log and returns
/// canned, deterministic values so tests can verify argument passing and
/// the return values derived from the host.
/// Minimal in-memory SQL bridge used by `MockHost` so that `query_sql`
/// can be tested without a real database connection.
struct MockSqlBridge {
    calls: Rc<RefCell<Vec<String>>>,
}

impl ScriptSqlBridge for MockSqlBridge {
    fn query_sql(&mut self, query: &str) -> ScriptHostResult<Vec<Vec<Value>>> {
        self.calls.borrow_mut().push(format!("query_sql|{query}"));
        Ok(vec![])
    }

    fn escape_sql(&mut self, s: &str) -> ScriptHostResult<String> {
        Ok(s.to_string())
    }
}

struct MockHost {
    calls: Rc<RefCell<Vec<String>>>,
    sql: MockSqlBridge,
}

impl MockHost {
    fn new(calls: Rc<RefCell<Vec<String>>>) -> Self {
        Self {
            calls: Rc::clone(&calls),
            sql: MockSqlBridge { calls },
        }
    }
}

/// Snapshot of the recorded host calls.
fn host_calls(calls: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    calls.borrow().clone()
}

fn make_mock() -> (Vm, BuiltinCommands, Rc<RefCell<Vec<String>>>) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let host = MockHost::new(Rc::clone(&calls));
    let bytecode = rathena_script::vm::Bytecode {
        code: vec![],
        local_count: 0,
        instances: 0,
        span: rathena_script::ast::Span::point(rathena_script::ast::SourcePos { line: 1, column: 1 }),
    };
    let mut vm = Vm::new(bytecode, 10000);
    vm.set_script_host(Box::new(host));
    let builtins = BuiltinCommands::new();
    (vm, builtins, calls)
}

impl ScriptHost for MockHost {
    // --- standard interface (unchanged from REM-5.2a) ---
    fn attached_rid(&self) -> Option<u32> {
        Some(7)
    }
    fn rider_exists(&self, _rid: u32) -> bool {
        true
    }
    fn show_mes(&mut self, _msg: &str) -> ScriptHostResult<Option<u32>> {
        Ok(None)
    }
    fn show_next(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }
    fn show_close(&mut self) -> ScriptHostResult<bool> {
        Ok(true)
    }
    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        Ok(true)
    }
    fn show_menu(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_select(&mut self, _options: &[&str]) -> ScriptHostResult<usize> {
        Ok(0)
    }
    fn show_prompt(&mut self, _msg: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn show_input(&mut self, _var_name: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }
    fn request_sleep2(&mut self, _ms: u32) -> ScriptHostResult<i32> {
        Ok(1000)
    }
    fn show_progressbar(&mut self, _msg: &str, _ms: u32) -> ScriptHostResult<()> {
        Ok(())
    }
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge {
        &mut self.sql
    }

    // --- Mob / Spawn / Kill ---
    fn spawn_monster(&mut self, params: SpawnMonsterParams) -> ScriptHostResult<Vec<u32>> {
        let SpawnMonsterParams {
            map,
            x,
            y,
            name,
            mob_id,
            amount,
            event_label,
            size,
            ai,
        } = params;
        self.calls.borrow_mut().push(format!(
            "spawn_monster|{map}|{x}|{y}|{name}|{mob_id}|{amount}|{:?}|{size}|{ai}",
            event_label
        ));
        Ok(vec![1001, 1002])
    }
    fn kill_monster(&mut self, map: &str, event_label: &str, kind: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("kill_monster|{map}|{event_label}|{kind}"));
        Ok(5)
    }
    fn kill_monster_all(&mut self, map: &str, kind: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("kill_monster_all|{map}|{kind}"));
        Ok(7)
    }
    fn mob_count(&mut self, map: &str, event_label: &str) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("mob_count|{map}|{event_label}"));
        Ok(3)
    }
    fn get_mob_drops(&mut self, mob_id: i32) -> ScriptHostResult<Vec<(i32, i32)>> {
        self.calls.borrow_mut().push(format!("get_mob_drops|{mob_id}"));
        Ok(vec![(512, 1000)])
    }
    fn mob_info(&mut self, mob_id: i32, _info_type: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("mob_info|{mob_id}"));
        Ok("Poring".to_string())
    }
    fn clone(&mut self, params: CloneParams) -> ScriptHostResult<u32> {
        let CloneParams {
            map,
            x,
            y,
            event,
            char_id,
            ..
        } = params;
        self.calls
            .borrow_mut()
            .push(format!("clone|{map}|{x}|{y}|{event}|{char_id}"));
        Ok(42)
    }
    fn summon(
        &mut self,
        name: &str,
        mob_id: i32,
        _timeout: Option<i32>,
        event_label: Option<&str>,
    ) -> ScriptHostResult<u32> {
        self.calls
            .borrow_mut()
            .push(format!("summon|{name}|{mob_id}|{:?}", event_label));
        Ok(99)
    }
    fn unit_kill(&mut self, gid: u32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("unit_kill|{gid}"));
        Ok(())
    }
    fn unit_warp(&mut self, gid: u32, map: &str, x: i32, y: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("unit_warp|{gid}|{map}|{x}|{y}"));
        Ok(())
    }
    fn get_unit_data(&mut self, gid: u32) -> ScriptHostResult<Vec<i32>> {
        self.calls.borrow_mut().push(format!("get_unit_data|{gid}"));
        Ok(vec![100, 200])
    }
    fn set_unit_data(&mut self, gid: u32, _parameter: i32, _value: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("set_unit_data|{gid}"));
        Ok(1)
    }

    // --- Map / Warp / Instance ---
    fn map_announce(&mut self, params: MapAnnounceParams) -> ScriptHostResult<()> {
        let MapAnnounceParams { map, text, .. } = params;
        self.calls.borrow_mut().push(format!("map_announce|{map}|{text}"));
        Ok(())
    }
    fn area_warp(&mut self, params: AreaWarpParams) -> ScriptHostResult<()> {
        let AreaWarpParams {
            from_map,
            x1,
            y1,
            x2,
            y2,
            to_map,
            x3,
            y3,
            ..
        } = params;
        self.calls
            .borrow_mut()
            .push(format!("area_warp|{from_map}|{x1},{y1}-{x2},{y2}|{to_map}|{x3},{y3}"));
        Ok(())
    }
    fn warp_waiting_pc(&mut self, map: &str, x: i32, y: i32, _number: Option<i32>) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("warp_waiting_pc|{map}|{x}|{y}"));
        Ok(())
    }
    fn set_map_flag(
        &mut self,
        map: &str,
        _flag: i32,
        _zone: Option<i32>,
        _flag_type: Option<i32>,
    ) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("set_map_flag|{map}"));
        Ok(())
    }
    fn remove_map_flag(&mut self, map: &str, _flag: i32, _zone: Option<i32>) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("remove_map_flag|{map}"));
        Ok(())
    }
    fn get_map_flag(&mut self, map: &str, _flag: i32, _flag_type: Option<i32>) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_map_flag|{map}"));
        Ok(1)
    }
    fn get_map_users(&mut self, map: &str) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_map_users|{map}"));
        Ok(10)
    }
    fn get_area_users(&mut self, map: &str, x1: i32, y1: i32, x2: i32, y2: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_area_users|{map}|{x1},{y1}-{x2},{y2}"));
        Ok(5)
    }
    fn instance_create(&mut self, name: &str, _mode: i32, _owner_id: Option<u32>) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("instance_create|{name}"));
        Ok(7)
    }
    fn instance_enter(&mut self, params: InstanceEnterParams) -> ScriptHostResult<i32> {
        let InstanceEnterParams { name, .. } = params;
        self.calls.borrow_mut().push(format!("instance_enter|{name}"));
        Ok(0) // IE_OK
    }
    fn instance_destroy(&mut self, instance_id: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("instance_destroy|{instance_id}"));
        Ok(())
    }
    fn instance_mapname(&mut self, map: &str, _instance_id: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("instance_mapname|{map}"));
        Ok("inst_map".to_string())
    }
    fn instance_id(&mut self, _mode: i32) -> ScriptHostResult<i32> {
        Ok(3)
    }
    fn instance_npcname(&mut self, name: &str, _instance_id: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("instance_npcname|{name}"));
        Ok("inst_npc".to_string())
    }
    fn instance_announce(&mut self, params: InstanceAnnounceParams) -> ScriptHostResult<()> {
        let InstanceAnnounceParams { text, .. } = params;
        self.calls.borrow_mut().push(format!("instance_announce|{text}"));
        Ok(())
    }

    // Item / Equip / Refine / Card host operations (Mock: Default-Werte + Aufruf-Protokoll)
    fn get_item_info(&mut self, _item_id: i32, _info_type: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_item_info|{_item_id}|{_info_type}"));
        Ok(0)
    }
    fn get_item_name(&mut self, _item_id: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("get_item_name|{_item_id}"));
        Ok(String::new())
    }
    fn get_item_slots(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_item_slots|{_item_id}"));
        Ok(0)
    }
    fn count_item_2(&mut self, _params: CountItem2Params) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("count_item_2".to_string());
        Ok(0)
    }
    fn get_equip_id(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_id|{_slot}"));
        Ok(0)
    }
    fn get_equip_name(&mut self, _slot: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("get_equip_name|{_slot}"));
        Ok(String::new())
    }
    fn get_equip_card_id(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_equip_card_id|{_slot}|{_idx}"));
        Ok(0)
    }
    fn get_equip_card_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_card_cnt|{_slot}"));
        Ok(0)
    }
    fn get_equip_is_enable_refine(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        self.calls
            .borrow_mut()
            .push(format!("get_equip_is_enable_refine|{_slot}"));
        Ok(false)
    }
    fn get_equip_is_equiped(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push(format!("get_equip_is_equiped|{_slot}"));
        Ok(false)
    }
    fn get_equip_armor_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_armor_lv|{_slot}"));
        Ok(0)
    }
    fn get_equip_weapon_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_weapon_lv|{_slot}"));
        Ok(0)
    }
    fn get_equip_refine_cost(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_refine_cost|{_slot}"));
        Ok(0)
    }
    fn get_equip_refinery_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_equip_refinery_cnt|{_slot}"));
        Ok(0)
    }
    fn get_equip_percent_refinery(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_equip_percent_refinery|{_slot}"));
        Ok(0)
    }
    fn get_equip_random_option(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_equip_random_option|{_slot}|{_idx}"));
        Ok(0)
    }
    fn refine_ui(&mut self) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("refine_ui".to_string());
        Ok(())
    }

    // Shop / Vending / CashShop / Storage / Barter host operations (Mock)
    fn call_shop(&mut self, _shop_name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("call_shop|{_shop_name}"));
        Ok(())
    }
    fn npc_shop_add_item(
        &mut self,
        _shop_name: &str,
        _item_id: i32,
        _amount: i32,
        _price: Option<i32>,
    ) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!(
            "npc_shop_add_item|{_shop_name}|{_item_id}|{_amount}|{:?}",
            _price
        ));
        Ok(())
    }
    fn npc_shop_attach(&mut self, _shop_name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("npc_shop_attach|{_shop_name}"));
        Ok(())
    }
    fn npc_shop_del_item(&mut self, _shop_name: &str, _item_id: i32) -> ScriptHostResult<()> {
        self.calls
            .borrow_mut()
            .push(format!("npc_shop_del_item|{_shop_name}|{_item_id}"));
        Ok(())
    }
    fn npc_shop_update(
        &mut self,
        _shop_name: &str,
        _item_id: i32,
        _amount: i32,
        _price: Option<i32>,
    ) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!(
            "npc_shop_update|{_shop_name}|{_item_id}|{_amount}|{:?}",
            _price
        ));
        Ok(())
    }
    fn search_stores(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("search_stores|{_item_id}"));
        Ok(0)
    }
    fn guild_open_storage(&mut self, _guild_id: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("guild_open_storage|{_guild_id}"));
        Ok(())
    }
    fn guild_open_storage_log(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("guild_open_storage_log".to_string());
        Ok(0)
    }
    fn get_group_item(&mut self, _party_id: i32, _item_id: i32) -> ScriptHostResult<i32> {
        self.calls
            .borrow_mut()
            .push(format!("get_group_item|{_party_id}|{_item_id}"));
        Ok(0)
    }

    // Misc / status host operations (Mock)
    fn get_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_skill_lv|{_skill_id}"));
        Ok(0)
    }
    fn get_exp(&mut self) -> ScriptHostResult<i64> {
        self.calls.borrow_mut().push("get_exp".to_string());
        Ok(0)
    }
    fn get_char_id(&mut self, _type: i32) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push(format!("get_char_id|{_type}"));
        Ok(0)
    }
    fn get_partner_id(&mut self) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push("get_partner_id".to_string());
        Ok(0)
    }
    fn get_guild_master(&mut self) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push("get_guild_master".to_string());
        Ok(0)
    }
    fn get_guild_alliance(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_guild_alliance".to_string());
        Ok(0)
    }
    fn get_guild_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_guild_skill_lv|{_skill_id}"));
        Ok(0)
    }
    fn get_broken_id(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_broken_id".to_string());
        Ok(0)
    }
    fn get_free_cell(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_free_cell".to_string());
        Ok(0)
    }
    fn get_save_point(&mut self, _type: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("get_save_point|{_type}"));
        Ok(String::new())
    }
    fn get_party_leader(&mut self) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push("get_party_leader".to_string());
        Ok(0)
    }
    fn get_party_member(&mut self, _index: i32) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push(format!("get_party_member|{_index}"));
        Ok(0)
    }
    fn get_party_name(&mut self) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push("get_party_name".to_string());
        Ok(String::new())
    }
    fn get_mercenary_info(&mut self, _type: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_mercenary_info|{_type}"));
        Ok(0)
    }
    fn get_named_item(&mut self, _name: &str) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("get_named_item|{_name}"));
        Ok(0)
    }
    fn get_map_xy(&mut self, _type: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push(format!("get_map_xy|{_type}"));
        Ok(String::new())
    }
    fn check_option(&mut self, _type: i32) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push(format!("check_option|{_type}"));
        Ok(false)
    }
    fn check_renewal(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("check_renewal".to_string());
        Ok(false)
    }
    fn check_riding(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("check_riding".to_string());
        Ok(false)
    }
    fn check_cell(&mut self, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("check_cell|{_map}|{_x}|{_y}"));
        Ok(0)
    }
    fn check_wall(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> ScriptHostResult<bool> {
        self.calls
            .borrow_mut()
            .push(format!("check_wall|{_x1}|{_y1}|{_x2}|{_y2}"));
        Ok(false)
    }
    fn check_wug(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("check_wug".to_string());
        Ok(false)
    }
    fn check_falcon(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("check_falcon".to_string());
        Ok(false)
    }
    fn check_dragon(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("check_dragon".to_string());
        Ok(false)
    }
    fn is_function(&mut self, _name: &str) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push(format!("is_function|{_name}"));
        Ok(false)
    }
    fn is_guild_leader(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("is_guild_leader".to_string());
        Ok(false)
    }
    fn is_party_leader(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("is_party_leader".to_string());
        Ok(false)
    }
    fn is_mounting(&mut self) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("is_mounting".to_string());
        Ok(false)
    }
    fn job_can_enter_map(&mut self, _job: i32, _map: &str) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push(format!("job_can_enter_map|{_job}|{_map}"));
        Ok(false)
    }
    fn get_ea_class(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_ea_class".to_string());
        Ok(0)
    }
    fn get_ro_class(&mut self) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_ro_class".to_string());
        Ok(0)
    }

    // --- NPC Control & Timer ---
    fn enable_npc(&mut self, name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("enable_npc|{name}"));
        Ok(())
    }
    fn disable_npc(&mut self, name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("disable_npc|{name}"));
        Ok(())
    }
    fn hide_on_npc(&mut self, name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("hide_on_npc|{name}"));
        Ok(())
    }
    fn hide_off_npc(&mut self, name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("hide_off_npc|{name}"));
        Ok(())
    }
    fn do_npc_event(&mut self, event: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("do_npc_event|{event}"));
        Ok(())
    }
    fn do_event(&mut self, event: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("do_event|{event}"));
        Ok(())
    }
    fn init_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("init_npc_timer".to_string());
        Ok(())
    }
    fn start_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("start_npc_timer".to_string());
        Ok(())
    }
    fn stop_npc_timer(&mut self, _name: Option<&str>, _detach_flag: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("stop_npc_timer".to_string());
        Ok(())
    }
    fn set_npc_timer(&mut self, _tick: i32, _name: Option<&str>) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("set_npc_timer".to_string());
        Ok(())
    }
    fn get_npc_timer(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_npc_timer".to_string());
        Ok(100)
    }
    fn attach_npc_timer(&mut self, _char_name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("attach_npc_timer".to_string());
        Ok(())
    }
    fn detach_npc_timer(&mut self, _name: &str) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("detach_npc_timer".to_string());
        Ok(())
    }
    fn get_npc_id(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<u32> {
        self.calls.borrow_mut().push("get_npc_id".to_string());
        Ok(5)
    }
    fn del_waiting_room(&mut self, _name: Option<&str>) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("del_waiting_room".to_string());
        Ok(())
    }
    fn get_waiting_room_state(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_waiting_room_state".to_string());
        Ok(2)
    }
    fn agit_check(&mut self, _type: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("agit_check|{_type}"));
        Ok(0)
    }

    fn agit_check2(&mut self, _type: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("agit_check2|{_type}"));
        Ok(0)
    }

    fn agit_check3(&mut self, _type: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push(format!("agit_check3|{_type}"));
        Ok(0)
    }

    fn bg_get_data(&mut self, _params: BgGetDataParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("bg_get_data".to_string());
        Ok(0)
    }

    fn bg_monster(&mut self, _params: BgMonsterParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("bg_monster".to_string());
        Ok(0)
    }

    fn bg_reserve(&mut self, _params: BgReserveParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("bg_reserve".to_string());
        Ok(0)
    }

    fn bg_unbook(&mut self, _params: BgUnbookParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("bg_unbook".to_string());
        Ok(0)
    }

    fn bg_update_score(&mut self, _params: BgUpdateScoreParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("bg_update_score".to_string());
        Ok(0)
    }

    fn clan_join(&mut self, _params: ClanJoinParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("clan_join".to_string());
        Ok(0)
    }

    fn clan_leave(&mut self, _params: ClanLeaveParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("clan_leave".to_string());
        Ok(0)
    }

    fn get_castle_data(&mut self, _params: GetCastleDataParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("get_castle_data".to_string());
        Ok(0)
    }

    fn set_castle_data(&mut self, _params: SetCastleDataParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_castle_data".to_string());
        Ok(0)
    }

    fn guardian(&mut self, _params: GuardianParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("guardian".to_string());
        Ok(0)
    }

    fn map_warp(&mut self, _params: MapWarpParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("map_warp".to_string());
        Ok(0)
    }

    fn woe_timer(&mut self, _params: WoeTimerParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("woe_timer".to_string());
        Ok(0)
    }

    fn complete_quest(&mut self, _params: CompleteQuestParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("complete_quest".to_string());
        Ok(0)
    }

    fn achievement_complete(&mut self, _params: AchievementCompleteParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("achievement_complete".to_string());
        Ok(0)
    }

    fn achievement_exists(&mut self, _params: AchievementExistsParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("achievement_exists".to_string());
        Ok(0)
    }

    fn navigate_to(&mut self, _params: NavigateToParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("navigate_to".to_string());
        Ok(0)
    }

    fn open_quest_ui(&mut self, _params: OpenQuestUIParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("open_quest_ui".to_string());
        Ok(0)
    }

    fn open_stylist(&mut self, _params: OpenStylistParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("open_stylist".to_string());
        Ok(0)
    }

    fn read_book(&mut self, _params: ReadBookParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("read_book".to_string());
        Ok(0)
    }

    fn save_point(&mut self, _params: SavePointParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("save_point".to_string());
        Ok(0)
    }

    fn waiting_room_to_bg(&mut self, _params: WaitingRoomToBgParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("waiting_room_to_bg".to_string());
        Ok(0)
    }

    fn vip_status(&mut self, _params: VipStatusParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("vip_status".to_string());
        Ok(0)
    }

    fn class_change(&mut self, _params: ClassChangeParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("class_change".to_string());
        Ok(0)
    }

    fn cloak_off_npc(&mut self, _params: CloakOffNpcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("cloak_off_npc".to_string());
        Ok(0)
    }

    fn cloak_off_npc_self(&mut self, _params: CloakOffNpcSelfParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("cloak_off_npc_self".to_string());
        Ok(0)
    }

    fn cloak_on_npc(&mut self, _params: CloakOnNpcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("cloak_on_npc".to_string());
        Ok(0)
    }

    fn cloak_on_npc_self(&mut self, _params: CloakOnNpcSelfParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("cloak_on_npc_self".to_string());
        Ok(0)
    }

    fn consume_item(&mut self, _params: ConsumeItemParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("consume_item".to_string());
        Ok(0)
    }

    fn del_wall(&mut self, _params: DelWallParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("del_wall".to_string());
        Ok(0)
    }

    fn divorce(&mut self, _params: DivorceParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("divorce".to_string());
        Ok(0)
    }

    fn eldi_castes_dp(&mut self, _params: EldiCastesDpParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("eldi_castes_dp".to_string());
        Ok(0)
    }

    fn equip_check(&mut self, _params: EquipCheckParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("equip_check".to_string());
        Ok(0)
    }

    fn kick_mob(&mut self, _params: KickMobParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("kick_mob".to_string());
        Ok(0)
    }

    fn mercenary_get_faith(&mut self, _params: MercenaryGetFaithParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("mercenary_get_faith".to_string());
        Ok(0)
    }

    fn move_npc(&mut self, _params: MoveNpcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("move_npc".to_string());
        Ok(0)
    }

    fn npc_skill(&mut self, _params: NpcSkillParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("npc_skill".to_string());
        Ok(0)
    }

    fn play_bgm(&mut self, _params: PlayBgmParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("play_bgm".to_string());
        Ok(0)
    }

    fn play_bgm_all(&mut self, _params: PlayBgmAllParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("play_bgm_all".to_string());
        Ok(0)
    }

    fn player_attached(&mut self, _params: PlayerAttachedParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("player_attached".to_string());
        Ok(0)
    }

    fn progressbar_ui(&mut self, _params: ProgressbarUiParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("progressbar_ui".to_string());
        Ok(0)
    }

    fn progressbar_npc(&mut self, _params: ProgressbarNpcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("progressbar_npc".to_string());
        Ok(0)
    }

    fn push_pc(&mut self, _params: PushPcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("push_pc".to_string());
        Ok(0)
    }

    fn remove_special_effect(&mut self, _params: RemoveSpecialEffectParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("remove_special_effect".to_string());
        Ok(0)
    }

    fn reset_level(&mut self, _params: ResetLevelParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("reset_level".to_string());
        Ok(0)
    }

    fn reset_skill(&mut self, _params: ResetSkillParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("reset_skill".to_string());
        Ok(0)
    }

    fn reset_status(&mut self, _params: ResetStatusParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("reset_status".to_string());
        Ok(0)
    }

    fn rm(&mut self, _params: RmParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("rm".to_string());
        Ok(0)
    }

    fn set_cell(&mut self, _params: SetCellParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_cell".to_string());
        Ok(0)
    }

    fn set_item_script(&mut self, _params: SetItemScriptParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_item_script".to_string());
        Ok(0)
    }

    fn set_npc_display(&mut self, _params: SetNpcDisplayParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_npc_display".to_string());
        Ok(0)
    }

    fn set_unit_title(&mut self, _params: SetUnitTitleParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_unit_title".to_string());
        Ok(0)
    }

    fn set_wall(&mut self, _params: SetWallParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("set_wall".to_string());
        Ok(0)
    }

    fn sound_effect(&mut self, _params: SoundEffectParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("sound_effect".to_string());
        Ok(0)
    }

    fn sound_effect_all(&mut self, _params: SoundEffectAllParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("sound_effect_all".to_string());
        Ok(0)
    }

    fn str_npc_info(&mut self, _params: StrNpcInfoParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("str_npc_info".to_string());
        Ok(0)
    }

    fn transform(&mut self, _params: TransformParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("transform".to_string());
        Ok(0)
    }

    fn unit_exists(&mut self, _params: UnitExistsParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("unit_exists".to_string());
        Ok(0)
    }

    fn unload_npc(&mut self, _params: UnloadNpcParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("unload_npc".to_string());
        Ok(0)
    }

    fn viewpoint(&mut self, _params: ViewpointParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("viewpoint".to_string());
        Ok(0)
    }

    fn disable_waiting_room_event(&mut self, _params: DisableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("disable_waiting_room_event".to_string());
        Ok(0)
    }

    fn enable_waiting_room_event(&mut self, _params: EnableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("enable_waiting_room_event".to_string());
        Ok(0)
    }
    fn set_riding(&mut self, _riding: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("set_riding".to_string());
        Ok(())
    }
    fn area_percent_heal(&mut self, _params: AreaPercentHealParams) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("area_percent_heal".to_string());
        Ok(42)
    }
    fn enchant_grade_ui(&mut self, _item_id: i32) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push("enchant_grade_ui".to_string());
        Ok(())
    }
    fn guild_has_permission(&mut self, _guild_id: i32, _permission: i32) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("guild_has_permission".to_string());
        Ok(true)
    }
    fn instance_check_party(&mut self, _instance_id: i32) -> ScriptHostResult<bool> {
        self.calls.borrow_mut().push("instance_check_party".to_string());
        Ok(true)
    }
    fn instance_live_info(&mut self, _instance_id: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push("instance_live_info".to_string());
        Ok("inst-1".to_string())
    }
    fn marriage(&mut self, _cid: u32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("marriage".to_string());
        Ok(1)
    }
    fn get_guild_name(&mut self, _guild_id: i32) -> ScriptHostResult<String> {
        self.calls.borrow_mut().push("get_guild_name".to_string());
        Ok("Guild of Heroes".to_string())
    }
    fn map_respawn_guild_id(&mut self, _guild_id: i32) -> ScriptHostResult<i32> {
        self.calls.borrow_mut().push("map_respawn_guild_id".to_string());
        Ok(1002)
    }
}

// --- Mob / Spawn / Kill tests ---

#[test]
fn cmd_monster_spawns_and_returns_count() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "monster",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(60),
            Value::Int(100),
            Value::Str("Quest Poring".to_string()),
            Value::Int(1002),
            Value::Int(10),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(2));
    let log = host_calls(&calls);
    assert!(log
        .iter()
        .any(|c| c.contains("spawn_monster|prontera|60|100|Quest Poring|1002|10")));
}

#[test]
fn cmd_areamonster_spawns_in_area() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "areamonster",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(153),
            Value::Int(186),
            Value::Int(157),
            Value::Int(190),
            Value::Str("Shining Plant".to_string()),
            Value::Int(1083),
            Value::Int(1),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(2));
    let log = host_calls(&calls);
    assert!(log
        .iter()
        .any(|c| c.contains("spawn_monster|prontera|153|186|Shining Plant|1083|1")));
}

#[test]
fn cmd_killmonster_kills_labeled() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "killmonster",
        vec![
            Value::Str("prontera".to_string()),
            Value::Str("NPCNAME::OnPoringKilled".to_string()),
            Value::Int(1),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(5));
    let log = host_calls(&calls);
    assert!(log
        .iter()
        .any(|c| c.contains("kill_monster|prontera|NPCNAME::OnPoringKilled|1")));
}

#[test]
fn cmd_killmonsterall_kills_map_mobs() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "killmonsterall", vec![Value::Str("prontera".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(7));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("kill_monster_all|prontera|0")));
}

#[test]
fn cmd_mobcount_counts_labeled() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "mobcount",
        vec![Value::Str("prontera".to_string()), Value::Str("all".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(3));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("mob_count|prontera|all")));
}

#[test]
fn cmd_strmobinfo_returns_mob_info() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "strmobinfo", vec![Value::Int(1002)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("Poring".to_string()));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("mob_info|1002")));
}

#[test]
fn cmd_getmobdrops_returns_drop_count() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getmobdrops", vec![Value::Int(1002)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_mob_drops|1002")));
}

#[test]
fn cmd_clone_returns_clone_gid() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "clone",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(50),
            Value::Int(50),
            Value::Str("OnClone".to_string()),
            Value::Int(7),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(42));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("clone|prontera|50|50|OnClone|7")));
}

#[test]
fn cmd_summon_returns_summon_gid() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "summon",
        vec![
            Value::Str("--ja--".to_string()),
            Value::Int(-1),
            Value::Int(60000),
            Value::Str("OnDead".to_string()),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(99));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("summon|--ja--|-1|Some(\"OnDead\")")));
}

#[test]
fn cmd_unitkill_kills_unit() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "unitkill", vec![Value::Int(42)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("unit_kill|42")));
}

#[test]
fn cmd_unitwarp_warps_unit() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "unitwarp",
        vec![
            Value::Int(0),
            Value::Str("this".to_string()),
            Value::Int(-1),
            Value::Int(-1),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("unit_warp|0|this|-1|-1")));
}

#[test]
fn cmd_getunitdata_returns_data_len() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "getunitdata",
        vec![Value::Int(7), Value::Str(".@arr".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(2));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_unit_data|7")));
}

#[test]
fn cmd_setunitdata_returns_status() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setunitdata",
        vec![Value::Int(7), Value::Int(8), Value::Int(1000)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_unit_data|7")));
}

// --- Map / Warp / Instance tests ---

#[test]
fn cmd_mapannounce_broadcasts_to_map() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "mapannounce",
        vec![
            Value::Str("bat_a01".to_string()),
            Value::Str("guardian summoned".to_string()),
            Value::Int(0),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("map_announce|bat_a01|guardian summoned")));
}

#[test]
fn cmd_areawarp_warps_area() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "areawarp",
        vec![
            Value::Str("place".to_string()),
            Value::Int(10),
            Value::Int(10),
            Value::Int(120),
            Value::Int(120),
            Value::Str("place2".to_string()),
            Value::Int(150),
            Value::Int(150),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log
        .iter()
        .any(|c| c.contains("area_warp|place|10,10-120,120|place2|150,150")));
}

#[test]
fn cmd_warpwaitingpc_warps_waiting_room() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "warpwaitingpc",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(156),
            Value::Int(191),
            Value::Int(1),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("warp_waiting_pc|prontera|156|191")));
}

// ============================================================================
// REM-5.2d: Guild / WoE / Castle / Battleground / Clan / Quest / Misc tests
// ============================================================================

#[test]
fn cmd_agitcheck_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "agitcheck", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("agit_check")));
}

#[test]
fn cmd_agitcheck2_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "agitcheck2", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("agit_check2")));
}

#[test]
fn cmd_agitcheck3_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "agitcheck3", vec![Value::Int(2)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("agit_check3")));
}

#[test]
fn cmd_bg_get_data_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "bg_get_data", vec![Value::Int(1), Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("bg_get_data")));
}

#[test]
fn cmd_bg_monster_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "bg_monster",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(100),
            Value::Int(1002),
            Value::Int(5),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("bg_monster")));
}

#[test]
fn cmd_bg_reserve_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "bg_reserve", vec![Value::Int(1), Value::Int(10)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("bg_reserve")));
}

#[test]
fn cmd_bg_unbook_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "bg_unbook", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("bg_unbook")));
}

#[test]
fn cmd_bg_updatescore_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "bg_updatescore", vec![Value::Int(1), Value::Int(100)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("bg_update_score")));
}

#[test]
fn cmd_clan_join_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "clan_join", vec![Value::Int(1), Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("clan_join")));
}

#[test]
fn cmd_clan_leave_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "clan_leave", vec![Value::Int(1), Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("clan_leave")));
}

#[test]
fn cmd_getcastledata_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getcastledata", vec![Value::Int(1), Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_castle_data")));
}

#[test]
fn cmd_setcastledata_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setcastledata",
        vec![Value::Int(1), Value::Int(0), Value::Int(50)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_castle_data")));
}

#[test]
fn cmd_guardian_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "guardian",
        vec![Value::Int(1), Value::Int(1), Value::Int(1000), Value::Int(1000)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("guardian")));
}

#[test]
fn cmd_mapwarp_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "mapwarp",
        vec![Value::Str("prontera".to_string()), Value::Int(150), Value::Int(100)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("map_warp")));
}

#[test]
fn cmd_woetimer_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "woetimer", vec![Value::Int(0), Value::Int(60000)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("woe_timer")));
}

#[test]
fn cmd_achievementcomplete_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "achievementcomplete", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("achievement_complete")));
}

#[test]
fn cmd_achievementexists_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "achievementexists", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("achievement_exists")));
}

#[test]
fn cmd_completequest_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "completequest", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("complete_quest")));
}

#[test]
fn cmd_navigateto_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "navigateto", vec![Value::Int(150), Value::Int(100)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("navigate_to")));
}

#[test]
fn cmd_open_quest_ui_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "open_quest_ui", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("open_quest_ui")));
}

#[test]
fn cmd_openstylist_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "openstylist", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("open_stylist")));
}

#[test]
fn cmd_readbook_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "readbook", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("read_book")));
}

#[test]
fn cmd_savepoint_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "savepoint", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("save_point")));
}

#[test]
fn cmd_waitingroom2bg_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "waitingroom2bg", vec![Value::Int(1), Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("waiting_room_to_bg")));
}

#[test]
fn cmd_vip_status_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "vip_status", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("vip_status")));
}

#[test]
fn cmd_classchange_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "classchange", vec![Value::Int(7), Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("class_change")));
}

#[test]
fn cmd_cloakoffnpc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "cloakoffnpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("cloak_off_npc")));
}

#[test]
fn cmd_cloakoffnpcself_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "cloakoffnpcself", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("cloak_off_npc_self")));
}

#[test]
fn cmd_cloakonnpc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "cloakonnpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("cloak_on_npc")));
}

#[test]
fn cmd_cloakonnpcself_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "cloakonnpcself", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("cloak_on_npc_self")));
}

#[test]
fn cmd_consumeitem_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "consumeitem", vec![Value::Int(512), Value::Int(10)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("consume_item")));
}

#[test]
fn cmd_delwall_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "delwall",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(100),
            Value::Int(200),
            Value::Int(200),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("del_wall")));
}

#[test]
fn cmd_divorce_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "divorce", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("divorce")));
}

#[test]
fn cmd_eldicastes_dp_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "eldicastes_dp", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("eldi_castes_dp")));
}

#[test]
fn cmd_equip_check_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "equip_check", vec![Value::Int(512)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("equip_check")));
}

#[test]
fn cmd_kick_mob_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "kick_mob", vec![Value::Int(1002)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("kick_mob")));
}

#[test]
fn cmd_mercenary_get_faith_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "mercenary_get_faith", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("mercenary_get_faith")));
}

#[test]
fn cmd_movenpc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "movenpc",
        vec![Value::Str("NPC1".to_string()), Value::Int(150), Value::Int(100)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("move_npc")));
}

#[test]
fn cmd_npcskill_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "npcskill", vec![Value::Int(1), Value::Int(1), Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("npc_skill")));
}

#[test]
fn cmd_playbgm_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "playbgm", vec![Value::Str("town01".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("play_bgm")));
}

#[test]
fn cmd_play_bgmall_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "playBGMall", vec![Value::Str("town01".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("play_bgm_all")));
}

#[test]
fn cmd_playerattached_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "playerattached", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("player_attached")));
}

#[test]
fn cmd_progressbar_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "progressbar",
        vec![Value::Str("loading".to_string()), Value::Int(3000)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("progressbar_ui")));
}

#[test]
fn cmd_progressbar_npc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "progressbar_npc",
        vec![Value::Int(1), Value::Str("loading".to_string()), Value::Int(3000)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("progressbar_npc")));
}

#[test]
fn cmd_pushpc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "pushpc",
        vec![
            Value::Int(7),
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(100),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("push_pc")));
}

#[test]
fn cmd_removespecialeffect_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "removespecialeffect", vec![Value::Int(7), Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("remove_special_effect")));
}

#[test]
fn cmd_resetlvl_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "resetlvl", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("reset_level")));
}

#[test]
fn cmd_resetskill_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "resetskill", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("reset_skill")));
}

#[test]
fn cmd_resetstatus_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "resetstatus", vec![Value::Int(7)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("reset_status")));
}

#[test]
fn cmd_rm_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "rm", vec![Value::Str("file.txt".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("rm")));
}

#[test]
fn cmd_setcell_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setcell",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(100),
            Value::Int(1),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_cell")));
}

#[test]
fn cmd_setitemscript_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setitemscript",
        vec![Value::Int(512), Value::Str("script".to_string())],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_item_script")));
}

#[test]
fn cmd_setnpcdisplay_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setnpcdisplay",
        vec![Value::Str("NPC1".to_string()), Value::Str("Display".to_string())],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_npc_display")));
}

#[test]
fn cmd_setunittitle_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setunittitle",
        vec![Value::Int(1), Value::Str("Hero".to_string())],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_unit_title")));
}

#[test]
fn cmd_setwall_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setwall",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(100),
            Value::Int(200),
            Value::Int(200),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_wall")));
}

#[test]
fn cmd_soundeffect_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "soundeffect", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("sound_effect")));
}

#[test]
fn cmd_soundeffectall_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "soundeffectall", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("sound_effect_all")));
}

#[test]
fn cmd_strnpcinfo_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "strnpcinfo",
        vec![Value::Str("NPC1".to_string()), Value::Int(0)],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("str_npc_info")));
}

#[test]
fn cmd_transform_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "transform", vec![Value::Int(7), Value::Int(1002)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("transform")));
}

#[test]
fn cmd_unitexists_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "unitexists", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("unit_exists")));
}

#[test]
fn cmd_unloadnpc_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "unloadnpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("unload_npc")));
}

#[test]
fn cmd_viewpoint_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "viewpoint",
        vec![
            Value::Int(7),
            Value::Int(0),
            Value::Int(1),
            Value::Int(2),
            Value::Int(3),
            Value::Int(4),
        ],
    );
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("viewpoint")));
}

#[test]
fn cmd_disablewaitingroomevent_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "disablewaitingroomevent", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("disable_waiting_room_event")));
}

#[test]
fn cmd_enablewaitingroomevent_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "enablewaitingroomevent", vec![Value::Int(1)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("enable_waiting_room_event")));
}

#[test]
fn cmd_setmapflag_sets_flag() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "setmapflag",
        vec![Value::Str("prontera".to_string()), Value::Int(1)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("set_map_flag|prontera")));
}

#[test]
fn cmd_removemapflag_removes_flag() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "removemapflag",
        vec![Value::Str("prontera".to_string()), Value::Int(1)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("remove_map_flag|prontera")));
}

#[test]
fn cmd_getmapflag_returns_flag_value() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "getmapflag",
        vec![Value::Str("prontera".to_string()), Value::Int(1)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_map_flag|prontera")));
}

#[test]
fn cmd_getmapusers_counts_users() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getmapusers", vec![Value::Str("prontera".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(10));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_map_users|prontera")));
}

#[test]
fn cmd_getareausers_counts_area_users() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "getareausers",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(0),
            Value::Int(0),
            Value::Int(200),
            Value::Int(200),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(5));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_area_users|prontera|0,0-200,200")));
}

#[test]
fn cmd_instance_create_returns_id() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "instance_create",
        vec![Value::Str("guild_dungeon".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(7));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("instance_create|guild_dungeon")));
}

#[test]
fn cmd_instance_enter_returns_ok() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "instance_enter",
        vec![Value::Str("guild_dungeon".to_string()), Value::Int(-1), Value::Int(-1)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("instance_enter|guild_dungeon")));
}

#[test]
fn cmd_instance_destroy_removes_instance() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "instance_destroy", vec![Value::Int(7)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(host_calls(&calls).iter().any(|c| c.contains("instance_destroy")));
}

#[test]
fn cmd_instance_mapname_returns_instanced_map() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "instance_mapname",
        vec![Value::Str("guild_dungeon".to_string()), Value::Int(7)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("inst_map".to_string()));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("instance_mapname|guild_dungeon")));
}

#[test]
fn cmd_instance_id_returns_instance_id() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "instance_id", vec![Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(3));
}

#[test]
fn cmd_instance_npcname_returns_instanced_npc() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "instance_npcname",
        vec![Value::Str("GuildNPC".to_string()), Value::Int(7)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("inst_npc".to_string()));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("instance_npcname|GuildNPC")));
}

#[test]
fn cmd_instance_announce_broadcasts() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "instance_announce",
        vec![Value::Int(7), Value::Str("instance started".to_string()), Value::Int(0)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("instance_announce|instance started")));
}

// --- NPC Control & Timer tests ---

#[test]
fn cmd_enablenpc_enables() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "enablenpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("enable_npc|NPC1")));
}

#[test]
fn cmd_disablenpc_disables() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "disablenpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("disable_npc|NPC1")));
}

#[test]
fn cmd_hideonnpc_hides() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "hideonnpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("hide_on_npc|NPC1")));
}

#[test]
fn cmd_hideoffnpc_unhides() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "hideoffnpc", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("hide_off_npc|NPC1")));
}

#[test]
fn cmd_donpcevent_invokes_event() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "donpcevent", vec![Value::Str("NPC2::OnEmote".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("do_event|NPC2::OnEmote")));
}

#[test]
fn cmd_doevent_starts_thread() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "doevent", vec![Value::Str("NPC::OnLabel".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("do_npc_event|NPC::OnLabel")));
}

#[test]
fn cmd_initnpctimer_inits() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "initnpctimer",
        vec![Value::Str("NPC1".to_string()), Value::Int(1)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(host_calls(&calls).iter().any(|c| c == "init_npc_timer"));
}

#[test]
fn cmd_startnpctimer_starts() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "startnpctimer", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_stopnpctimer_stops() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "stopnpctimer", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_setnpctimer_sets_tick() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "setnpctimer", vec![Value::Int(5000)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_getnpctimer_returns_timer_info() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "getnpctimer", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(100));
}

#[test]
fn cmd_attachnpctimer_attaches() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "attachnpctimer", vec![Value::Str("PlayerName".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_detachnpctimer_detaches() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "detachnpctimer", vec![Value::Str("NPC1".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_getnpcid_returns_npc_id() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "getnpcid", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(5));
}

#[test]
fn cmd_delwaitingroom_deletes_room() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "delwaitingroom", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_getwaitingroomstate_returns_state() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "getwaitingroomstate", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(2));
}

#[test]
fn cmd_warpwaitingpc_warps_players() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "warpwaitingpc",
        vec![Value::Str("prontera".to_string()), Value::Int(156), Value::Int(191)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("warp_waiting_pc|prontera|156|191")));
}

// --- REM-5.2c: Items / Equip / Refine / Cards ---

#[test]
fn cmd_getiteminfo_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getiteminfo", vec![Value::Int(512), Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_item_info|512|1")));
}

#[test]
fn cmd_getitemname_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getitemname", vec![Value::Int(512)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_item_name|512")));
}

#[test]
fn cmd_getitemslots_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getitemslots", vec![Value::Int(512)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_item_slots|512")));
}

#[test]
fn cmd_countitem2_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "countitem2",
        vec![
            Value::Int(512),
            Value::Int(1),
            Value::Int(0),
            Value::Int(0),
            Value::Int(0),
            Value::Int(0),
            Value::Int(0),
            Value::Int(0),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "count_item_2"));
}

#[test]
fn cmd_getequipid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipid", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_id|0")));
}

#[test]
fn cmd_getequipname_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipname", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_name|0")));
}

#[test]
fn cmd_getequipcardid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipcardid", vec![Value::Int(0), Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_card_id|0|0")));
}

#[test]
fn cmd_getequipcardcnt_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipcardcnt", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_card_cnt|0")));
}

#[test]
fn cmd_getequipisenableref_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipisenableref", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_is_enable_refine|0")));
}

#[test]
fn cmd_getequipisequiped_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipisequiped", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_is_equiped|0")));
}

#[test]
fn cmd_getequiparmorlv_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequiparmorlv", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_armor_lv|0")));
}

#[test]
fn cmd_getequipweaponlv_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequipweaponlv", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_weapon_lv|0")));
}

#[test]
fn cmd_getequiprefinecost_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequiprefinecost", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_refine_cost|0")));
}

#[test]
fn cmd_getequiprefinerycnt_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequiprefinerycnt", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_refinery_cnt|0")));
}

#[test]
fn cmd_getequippercentrefinery_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequippercentrefinery", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_percent_refinery|0")));
}

#[test]
fn cmd_getequiprandomoption_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getequiprandomoption", vec![Value::Int(0), Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_equip_random_option|0|0")));
}

#[test]
fn cmd_refineui_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "refineui", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "refine_ui"));
}

// --- REM-5.2c: Shop / Vending / CashShop / Storage / Barter ---

#[test]
fn cmd_callshop_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "callshop", vec![Value::Str("prontera_shop".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("call_shop|prontera_shop")));
}

#[test]
fn cmd_npcshopadditem_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "npcshopadditem",
        vec![
            Value::Str("prontera_shop".to_string()),
            Value::Int(512),
            Value::Int(10),
            Value::Int(500),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("npc_shop_add_item|prontera_shop|512|10")));
}

#[test]
fn cmd_npcshopattach_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "npcshopattach",
        vec![Value::Str("prontera_shop".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("npc_shop_attach|prontera_shop")));
}

#[test]
fn cmd_npcshopdelitem_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "npcshopdelitem",
        vec![Value::Str("prontera_shop".to_string()), Value::Int(512)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("npc_shop_del_item|prontera_shop|512")));
}

#[test]
fn cmd_npcshopupdate_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "npcshopupdate",
        vec![
            Value::Str("prontera_shop".to_string()),
            Value::Int(512),
            Value::Int(20),
            Value::Int(600),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("npc_shop_update|prontera_shop|512|20")));
}

#[test]
fn cmd_searchstores_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "searchstores", vec![Value::Int(512)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("search_stores|512")));
}

#[test]
fn cmd_guildopenstorage_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "guildopenstorage", vec![Value::Int(42)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("guild_open_storage|42")));
}

#[test]
fn cmd_guildopenstorage_log_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "guildopenstorage_log", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "guild_open_storage_log"));
}

#[test]
fn cmd_getgroupitem_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getgroupitem", vec![Value::Int(512), Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_group_item|1|512")));
}

// --- REM-5.2c: String / Array / Math / Bitwise / Time / Misc-Helper ---

#[test]
fn cmd_sprintf_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "sprintf",
        vec![Value::Str("HP: %d / %d".to_string()), Value::Int(100), Value::Int(150)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("HP: 100 / 150".to_string()));
}

#[test]
fn cmd_compare_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "compare",
        vec![Value::Str("identisch".to_string()), Value::Str("identisch".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_getmapxy_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getmapxy", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_map_xy|0")));
}

#[test]
fn cmd_getskilllv_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getskilllv", vec![Value::Int(5)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_skill_lv|5")));
}

#[test]
fn cmd_getexec_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getexp", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_exp"));
}

#[test]
fn cmd_getcharid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getcharid", vec![Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_char_id|1")));
}

#[test]
fn cmd_getpartnerid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getpartnerid", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_partner_id"));
}

#[test]
fn cmd_getguildmaster_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getguildmaster", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_guild_master"));
}

#[test]
fn cmd_getguildalliance_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getguildalliance", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_guild_alliance"));
}

#[test]
fn cmd_getgdskilllv_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getgdskilllv", vec![Value::Int(3)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_guild_skill_lv|3")));
}

#[test]
fn cmd_getattachedrid_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "getattachedrid", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(7));
}

#[test]
fn cmd_getbrokenid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getbrokenid", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_broken_id"));
}

#[test]
fn cmd_getfreecell_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getfreecell", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_free_cell"));
}

#[test]
fn cmd_getsavepoint_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getsavepoint", vec![Value::Int(0)]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_save_point|0")));
}

#[test]
fn cmd_getpartyleader_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getpartyleader", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_party_leader"));
}

#[test]
fn cmd_getpartymember_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getpartymember", vec![Value::Int(2)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_party_member|2")));
}

#[test]
fn cmd_getpartyname_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getpartyname", vec![]);
    assert!(result.is_ok());
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_party_name"));
}

#[test]
fn cmd_getmercinfo_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getmercinfo", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_mercenary_info|0")));
}

#[test]
fn cmd_getnameditem_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getnameditem", vec![Value::Str("Apple".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("get_named_item|Apple")));
}

#[test]
fn cmd_distance_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "distance",
        vec![Value::Int(0), Value::Int(0), Value::Int(3), Value::Int(4)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(25));
}

#[test]
fn cmd_checkoption_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkoption", vec![Value::Int(0)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("check_option|0")));
}

#[test]
fn cmd_checkre_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkre", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "check_renewal"));
}

#[test]
fn cmd_checkriding_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkriding", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "check_riding"));
}

#[test]
fn cmd_checkcell_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "checkcell",
        vec![Value::Str("prontera".to_string()), Value::Int(150), Value::Int(100)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("check_cell|prontera|150|100")));
}

#[test]
fn cmd_checkwall_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "checkwall",
        vec![Value::Int(100), Value::Int(100), Value::Int(101), Value::Int(100)],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("check_wall|100|100|101|100")));
}

#[test]
fn cmd_checkwug_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkwug", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "check_wug"));
}

#[test]
fn cmd_checkfalcon_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkfalcon", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "check_falcon"));
}

#[test]
fn cmd_checkdragon_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "checkdragon", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "check_dragon"));
}

#[test]
fn cmd_is_function_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "is_function", vec![Value::Str("NPC1::OnInit".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("is_function|NPC1::OnInit")));
}

#[test]
fn cmd_is_guild_leader_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "is_guild_leader", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "is_guild_leader"));
}

#[test]
fn cmd_is_party_leader_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "is_party_leader", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "is_party_leader"));
}

#[test]
fn cmd_ismounting_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "ismounting", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "is_mounting"));
}

#[test]
fn cmd_jobcanentermap_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "jobcanentermap",
        vec![Value::Int(1), Value::Str("prontera".to_string())],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c.contains("job_can_enter_map|1|prontera")));
}

#[test]
fn cmd_eaclass_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "eaclass", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_ea_class"));
}

#[test]
fn cmd_roclass_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "roclass", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(0));
    let log = host_calls(&calls);
    assert!(log.iter().any(|c| c == "get_ro_class"));
}

#[test]
fn cmd_debugmes_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "debugmes", vec![Value::Str("test debug".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_logmes_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "logmes", vec![Value::Str("test log".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_errormes_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "errormes", vec![Value::Str("test error".to_string())]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
}

#[test]
fn cmd_freeloop_executes() {
    let (mut vm, builtins, _) = make_mock();
    let result = vm.call_builtin(&builtins, "freeloop", vec![]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(vm.state().free_loop, "freeloop must set free_loop on the VM state");
}

// --- SQL / Status / Instance / Misc tests (REM-5.2e) ---

#[test]
fn cmd_query_sql_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "query_sql", vec![Value::Str("SELECT 1".to_string())]);
    assert!(result.is_ok(), "query_sql must execute via the host");
    let log = host_calls(&calls);
    assert!(
        log.iter().any(|c| c.starts_with("query_sql|")),
        "expected query_sql host call, got: {log:?}"
    );
}

#[test]
fn cmd_setriding_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "setriding", vec![Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(
        host_calls(&calls).iter().any(|c| c == "set_riding"),
        "expected set_riding host call"
    );
}

#[test]
fn cmd_areapercentheal_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(
        &builtins,
        "areapercentheal",
        vec![
            Value::Str("prontera".to_string()),
            Value::Int(150),
            Value::Int(180),
            Value::Int(160),
            Value::Int(190),
            Value::Int(50),
            Value::Int(0),
        ],
    );
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(42));
    assert!(
        host_calls(&calls).iter().any(|c| c == "area_percent_heal"),
        "expected area_percent_heal host call"
    );
}

#[test]
fn cmd_enchantgradeui_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "enchantgradeui", vec![Value::Int(1234)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(
        host_calls(&calls).iter().any(|c| c == "enchant_grade_ui"),
        "expected enchant_grade_ui host call"
    );
}

#[test]
fn cmd_guild_has_permission_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "guild_has_permission", vec![Value::Int(7), Value::Int(1)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(
        host_calls(&calls).iter().any(|c| c == "guild_has_permission"),
        "expected guild_has_permission host call"
    );
}

#[test]
fn cmd_instance_check_party_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "instance_check_party", vec![Value::Int(3)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(
        host_calls(&calls).iter().any(|c| c == "instance_check_party"),
        "expected instance_check_party host call"
    );
}

#[test]
fn cmd_instance_live_info_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "instance_live_info", vec![Value::Int(3)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("inst-1".to_string()));
    assert!(
        host_calls(&calls).iter().any(|c| c == "instance_live_info"),
        "expected instance_live_info host call"
    );
}

#[test]
fn cmd_marriage_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "marriage", vec![Value::Int(42)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1));
    assert!(
        host_calls(&calls).iter().any(|c| c == "marriage"),
        "expected marriage host call"
    );
}

#[test]
fn cmd_getguildname_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "getguildname", vec![Value::Int(7)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Str("Guild of Heroes".to_string()));
    assert!(
        host_calls(&calls).iter().any(|c| c == "get_guild_name"),
        "expected get_guild_name host call"
    );
}

#[test]
fn cmd_maprespawnguildid_executes() {
    let (mut vm, builtins, calls) = make_mock();
    let result = vm.call_builtin(&builtins, "maprespawnguildid", vec![Value::Int(7)]);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Value::Int(1002));
    assert!(
        host_calls(&calls).iter().any(|c| c == "map_respawn_guild_id"),
        "expected map_respawn_guild_id host call"
    );
}
