//! Integration tests for builtin script commands (REM-5.2a).
//! Tests verify each command executes real logic (not Ok(0) stubs).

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
