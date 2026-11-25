//! Builtin script commands for rAthena scripts.
//! Registry of all builtin commands callable from bytecode via Opcode::Func.
//! Mirrors rAthena's built-in script function table.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![allow(clippy::indexing_slicing)]

use crate::ast::VarScope;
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
        register(&mut commands, "getitem2", ArgCount::Range(3, 9), cmd_getitem2);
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

        // --- Variables ---
        register(&mut commands, "set", ArgCount::Exact(2), cmd_set);
        register(&mut commands, "getd", ArgCount::Exact(1), cmd_getd);
        register(&mut commands, "setd", ArgCount::Exact(2), cmd_setd);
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

        // --- Items ---
        register(&mut commands, "getitem", ArgCount::Range(1, 2), cmd_getitem);
        register(&mut commands, "getitem2", ArgCount::Range(3, 7), cmd_getitem2);
        register(&mut commands, "delitem", ArgCount::Range(1, 2), cmd_delitem);
        register(&mut commands, "countitem", ArgCount::Exact(1), cmd_countitem);
        register(&mut commands, "equip", ArgCount::Exact(1), cmd_equip);
        register(&mut commands, "unequip", ArgCount::Exact(1), cmd_unequip);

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
    let msg = as_str(&args[0], pc)?;
    debug_log(vm, format!("mes: {}", msg));
    Ok(Value::Int(1))
}

/// Show next page: `next`
fn cmd_next(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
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
fn cmd_menu(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _options: Vec<String> = args.iter().map(|v| as_str(v, pc)).collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Int(0)) // Returns selected index (0 = first option)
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
    match &args[0] {
        Value::Ref(var) => {
            // In a real implementation, this would pause for user input
            // and set the variable. For now, just acknowledge.
            debug_log(vm, format!("input: waiting for {}", var.name));
        }
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!("expected variable ref, got {:?}", args[0]),
            })
        }
    }
    Ok(Value::Int(1))
}

/// Play sound: `sound <sound_id>` or `sound <sound_id>,<volume>`
fn cmd_sound(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _sound_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Warp to map: `warp <map>,<x>,<y>`
fn cmd_warp(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _map = as_str(&args[0], pc)?;
    let _x = as_int(&args[1], pc)?;
    let _y = as_int(&args[2], pc)?;
    debug_log(_vm, format!("warp: {} {} {}", _map, _x, _y));
    Ok(Value::Int(1))
}

/// Warp party: `warpparty <map>,<x>,<y>`
fn cmd_warpparty(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _map = as_str(&args[0], pc)?;
    let _x = as_int(&args[1], pc)?;
    let _y = as_int(&args[2], pc)?;
    debug_log(_vm, format!("warpparty: {} {} {}", _map, _x, _y));
    Ok(Value::Int(1))
}

/// Warp guild: `warpguild <map>,<x>,<y>`
fn cmd_warpguild(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _map = as_str(&args[0], pc)?;
    let _x = as_int(&args[1], pc)?;
    let _y = as_int(&args[2], pc)?;
    debug_log(_vm, format!("warpguild: {} {} {}", _map, _x, _y));
    Ok(Value::Int(1))
}

/// Random warp: `randomwarp <map>`
fn cmd_randomwarp(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _map = as_str(&args[0], pc)?;
    debug_log(_vm, format!("randomwarp: {}", _map));
    Ok(Value::Int(1))
}

/// Set variable: `set <var>, <value>`
fn cmd_set(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    match &args[0] {
        Value::Ref(var) => {
            vm.set_var(var.scope, var.name.clone(), args[1].clone());
        }
        _ => {
            return Err(VmError::TypeMismatch {
                pc,
                got: format!("expected variable ref, got {:?}", args[0]),
            })
        }
    }
    Ok(Value::Int(1))
}

/// Get dynamic variable: `getd <variable_name>`
fn cmd_getd(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let name = as_str(&args[0], pc)?;
    debug_log(_vm, format!("getd: {}", name));
    Ok(Value::Int(0)) // Returns 0 if not found
}

/// Set dynamic variable: `setd <variable_name>, <value>`
fn cmd_setd(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let name = as_str(&args[0], pc)?;
    debug_log(_vm, format!("setd: {} = {:?}", name, args[1]));
    Ok(Value::Int(1))
}

/// Get variable of NPC: `getvariableofnpc <var>, <npc_name>`
fn cmd_getvariableofnpc(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _var = as_str(&args[0], pc)?;
    Ok(Value::Int(0))
}

/// Set variable of NPC: `setvariableofnpc <var>, <value>, <npc_name>`
fn cmd_setvariableofnpc(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let _var = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Get item: `getitem <item_id>,<amount>`
fn cmd_getitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Get item 2: `getitem2 <id>,<amount>,<identify>,<refine>,<attr>,<card1>,<card2>,<card3>,<card4>`
fn cmd_getitem2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 9), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Delete item: `delitem <item_id>,<amount>`
fn cmd_delitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Count item: `countitem <item_id>`
fn cmd_countitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

/// Equip item: `equip <item_id>`
fn cmd_equip(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Unequip item: `unequip <item_id>`
fn cmd_unequip(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Status up: `statusup <type>,<amount>`
fn cmd_statusup(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _stat_type = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Status up 2: `statusup2 <type>,<amount>`
fn cmd_statusup2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _stat_type = as_int(&args[0], pc)?;
    let _amount = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

/// Heal: `heal <hp>,<sp>`
fn cmd_heal(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _hp = as_int(&args[0], pc)?;
    let _sp = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

/// Percent heal: `percentheal <hp_percent>,<sp_percent>`
fn cmd_percentheal(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _hp_pct = as_int(&args[0], pc)?;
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
    let _skill_id = as_int(&args[0], pc)?;
    let _level = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

/// Skill effect: `skilleffect <skill_id>,<level>`
fn cmd_skilleffect(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _skill_id = as_int(&args[0], pc)?;
    let _level = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

/// Check skill: `checkskill <skill_id>`
fn cmd_checkskill(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _skill_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

/// Atcommand: `atcommand <command>`
fn cmd_atcommand(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _cmd = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Skill point: `skillpoint <amount>`
fn cmd_skillpoint(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _amount = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Base level: `baselevel <level>`
fn cmd_baselevel(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _level = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Job level: `joblevel <level>`
fn cmd_joblevel(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _level = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Random: `rand <min>` or `rand <min>,<max>`
fn cmd_rand(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _min = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

/// String char info: `strcharinfo <type>`
fn cmd_strcharinfo(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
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
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

/// Add timer: `addtimer <tick>,<event_name>`
fn cmd_addtimer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _tick = as_int(&args[0], pc)?;
    let _event = as_str(&args[1], pc)?;
    Ok(Value::Int(1))
}

/// Delete timer: `deltimer <event_name>`
fn cmd_deltimer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _event = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Sleep: `sleep <ms>`
fn cmd_sleep(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _ms = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Sleep2: `sleep2 <ms>` — suspends script, wakes up after `ms` ms.
/// After wakeup, the embedding server (rathena-map) checks via
/// `ScriptHost::rider_exists()` whether `attached_rid` still exists.
pub fn cmd_sleep2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let ms = as_int(&args[0], pc)?;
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
    let _msg = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Message: `message <message>` or `message <message>,<type>`
fn cmd_message(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Emotion: `emotion <type>`
fn cmd_emotion(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Special effect: `specialeffect <type>`
fn cmd_specialeffect(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

/// Disguise: `disguise <mob_id>`
fn cmd_disguise(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _mob_id = as_int(&args[0], pc)?;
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
    let _map = as_str(&args[0], pc)?;
    let _msg = as_str(&args[1], pc)?;
    if let Some(host) = vm.script_host_mut() {
        let _ = host.show_mes(_msg.as_str())?;
    }
    Ok(Value::Int(1))
}

fn cmd_cutin(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 3), args.len(), pc)?;
    let _sprite = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_dispbottom(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_mesitemicon(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_mesitemlink(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_npctalk(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_showscript(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _msg = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_specialeffect2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    let _id = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_waitingroom(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_warpchar(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _cid = as_int(&args[0], pc)?;
    let _map = as_str(&args[1], pc)?;
    let _x = as_int(&args[2], pc)?;
    Ok(Value::Int(1))
}

// --- Player / Stats / Job / Heal / Status ---

fn cmd_add_reputation_points(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let points = as_int(&args[0], pc)?;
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
    let _item_id = as_int(&args[0], pc)?;
    let _amount = if args.len() > 1 { as_int(&args[1], pc)? } else { 1 };
    Ok(Value::Int(1))
}

fn cmd_checkweight2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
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
    let _flag = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_getgmlevel(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_getlook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_getstatus(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_isloggedin(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

fn cmd_setbattleflag(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _flag = as_int(&args[0], pc)?;
    let _value = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_setlook(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    let _value = as_int(&args[1], pc)?;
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
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_isequippedcnt(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_item_enchant(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(3), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    let _enchant_type = as_int(&args[1], pc)?;
    let _value = as_int(&args[2], pc)?;
    Ok(Value::Int(1))
}

fn cmd_item_reform(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    let _option = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_itemskill(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    let _skill_id = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_itemlink(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_makeitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 9), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    let _amount = if args.len() > 1 { as_int(&args[1], pc)? } else { 1 };
    Ok(Value::Int(1))
}

fn cmd_rentalcountitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_rentitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let _item_id = as_int(&args[0], pc)?;
    let _time = if args.len() > 1 { as_int(&args[1], pc)? } else { 0 };
    Ok(Value::Int(1))
}

// --- Quest / Vars / Arrays / String / Math / Time ---

fn cmd_attachrid(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let rid = as_int(&args[0], pc)?;
    if let Some(host) = vm.script_host_mut() {
        let _ = host.attached_rid();
        let _ = rid;
    }
    Ok(Value::Int(1))
}

fn cmd_bindatcmd(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(1, 2), args.len(), pc)?;
    let _command = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_callfunc(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Min(1), args.len(), pc)?;
    let _func = as_str(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_callsub(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _label = as_str(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_changequest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    let _state = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_checkquest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_countinarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _array = as_str(&args[0], pc)?;
    let _value = as_str(&args[1], pc)?;
    Ok(Value::Int(0))
}

fn cmd_erasequest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    Ok(Value::Int(1))
}

fn cmd_getarg(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _idx = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_getargcount(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(0))
}

fn cmd_getarraysize(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _name = as_str(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_getelementofarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _name = as_str(&args[0], pc)?;
    let _idx = as_int(&args[1], pc)?;
    Ok(Value::Int(0))
}

fn cmd_implode(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _glue = as_str(&args[0], pc)?;
    let _array = as_str(&args[1], pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_inarray(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _value = as_str(&args[0], pc)?;
    let _array = as_str(&args[1], pc)?;
    Ok(Value::Int(0))
}

fn cmd_isbegin_quest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_openstorage(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

fn cmd_questinfo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_questinfo_refresh(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
    Ok(Value::Int(1))
}

fn cmd_replacestr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(3, 4), args.len(), pc)?;
    let _str = as_str(&args[0], pc)?;
    let _from = as_str(&args[1], pc)?;
    let _to = as_str(&args[2], pc)?;
    Ok(Value::Str(String::new()))
}

fn cmd_setquest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let _quest_id = as_int(&args[0], pc)?;
    let _state = as_int(&args[1], pc)?;
    Ok(Value::Int(1))
}

fn cmd_sscanf(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 4), args.len(), pc)?;
    let _str = as_str(&args[0], pc)?;
    let _fmt = as_str(&args[1], pc)?;
    Ok(Value::Int(0))
}

fn cmd_strcmp(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(2), args.len(), pc)?;
    let a = as_str(&args[0], pc)?;
    let b = as_str(&args[1], pc)?;
    Ok(Value::Int(if a == b { 0 } else { 1 }))
}

fn cmd_strlen(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let s = as_str(&args[0], pc)?;
    Ok(Value::Int(i64::try_from(s.len()).unwrap_or(i64::MAX)))
}

fn cmd_substr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Range(2, 3), args.len(), pc)?;
    let s = as_str(&args[0], pc)?;
    let start = usize::try_from(as_int(&args[1], pc)?).unwrap_or(usize::MAX);
    let end = if args.len() > 2 {
        usize::try_from(as_int(&args[2], pc)?).unwrap_or(usize::MAX)
    } else {
        s.len()
    };
    let sub = s.get(start..end.min(s.len())).unwrap_or("");
    Ok(Value::Str(sub.to_string()))
}

fn cmd_gettimetick(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _type = as_int(&args[0], pc)?;
    Ok(Value::Int(0))
}

fn cmd_atoi(vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let s = as_str(&args[0], pc)?;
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
// VM Extension: call_builtin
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
