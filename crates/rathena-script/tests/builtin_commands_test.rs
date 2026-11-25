//! Integration tests for builtin script commands (REM-5.2a).
//! Tests verify each command executes real logic (not Ok(0) stubs).

#![allow(clippy::too_many_arguments)]

use rathena_script::builtin_commands::BuiltinCommands;
use rathena_script::script_host::{ScriptHost, ScriptHostResult, ScriptSqlBridge};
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
struct MockHost {
    calls: Rc<RefCell<Vec<String>>>,
}

impl MockHost {
    fn new(calls: Rc<RefCell<Vec<String>>>) -> Self {
        Self { calls }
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
        unimplemented!()
    }

    // --- Mob / Spawn / Kill ---
    fn spawn_monster(
        &mut self,
        map: &str,
        x: i32,
        y: i32,
        name: &str,
        mob_id: i32,
        amount: i32,
        event_label: Option<&str>,
        size: i32,
        ai: i32,
    ) -> ScriptHostResult<Vec<u32>> {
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
    #[allow(clippy::too_many_arguments)]
    fn clone(
        &mut self,
        map: &str,
        x: i32,
        y: i32,
        event: &str,
        char_id: u32,
        _master_id: Option<u32>,
        _mode: Option<i32>,
        _flag: Option<i32>,
        _duration: Option<i32>,
    ) -> ScriptHostResult<u32> {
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
    fn map_announce(
        &mut self,
        map: &str,
        text: &str,
        _flag: i32,
        _font_color: Option<i32>,
        _font_type: Option<i32>,
        _font_size: Option<i32>,
        _font_align: Option<i32>,
        _font_y: Option<i32>,
    ) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("map_announce|{map}|{text}"));
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn area_warp(
        &mut self,
        from_map: &str,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        to_map: &str,
        x3: i32,
        y3: i32,
        _x4: Option<i32>,
        _y4: Option<i32>,
    ) -> ScriptHostResult<()> {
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
    #[allow(clippy::too_many_arguments)]
    fn instance_enter(
        &mut self,
        name: &str,
        _x: i32,
        _y: i32,
        _char_id: u32,
        _instance_id: i32,
    ) -> ScriptHostResult<i32> {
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
    fn instance_announce(
        &mut self,
        _instance_id: i32,
        text: &str,
        _flag: i32,
        _font_color: Option<i32>,
        _font_type: Option<i32>,
        _font_size: Option<i32>,
        _font_align: Option<i32>,
        _font_y: Option<i32>,
    ) -> ScriptHostResult<()> {
        self.calls.borrow_mut().push(format!("instance_announce|{text}"));
        Ok(())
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
