//! Builtin script commands for rAthena scripts.
//! Registry of all builtin commands callable from bytecode via Opcode::Func.
//! Mirrors rAthena's built-in script function table.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![allow(clippy::indexing_slicing)]

use crate::vm::{Value, Vm, VmError};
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
        register(&mut commands, "end", ArgCount::Exact(0), cmd_end);
        register(&mut commands, "menu", ArgCount::Min(1), cmd_menu);
        register(&mut commands, "select", ArgCount::Min(1), cmd_select);
        register(&mut commands, "input", ArgCount::Exact(1), cmd_input);
        register(&mut commands, "sound", ArgCount::Range(1, 2), cmd_sound);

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
fn cmd_close(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, VmError> {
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

/// Sleep2: `sleep2 <ms>`
fn cmd_sleep2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, VmError> {
    let pc = _vm.state().pos;
    validate_arg_count(ArgCount::Exact(1), args.len(), pc)?;
    let _ms = as_int(&args[0], pc)?;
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

#[cfg(test)]
#[allow(clippy::all)]
mod tests {
    use super::*;
    use crate::ast::{SourcePos, Span, VarScope, Variable};

    fn make_bytecode() -> crate::vm::Bytecode {
        crate::vm::Bytecode {
            code: vec![],
            local_count: 0,
            instances: 0,
            span: Span::point(SourcePos { line: 1, column: 1 }),
        }
    }

    #[test]
    fn test_builtin_commands_new() {
        let builtins = BuiltinCommands::new();
        assert!(!builtins.is_empty());
        assert!(builtins.len() > 30);
    }

    #[test]
    fn test_builtin_contains() {
        let builtins = BuiltinCommands::new();
        assert!(builtins.contains("mes"));
        assert!(builtins.contains("warp"));
        assert!(builtins.contains("close"));
        assert!(builtins.contains("end"));
        assert!(!builtins.contains("nonexistent_command"));
    }

    #[test]
    fn test_builtin_get() {
        let builtins = BuiltinCommands::new();
        let cmd = builtins.get("mes").expect("mes should exist");
        assert_eq!(cmd.name, "mes");
        assert!(matches!(cmd.arg_count, ArgCount::Min(1)));
    }

    #[test]
    fn test_cmd_mes() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "mes", vec![Value::Str("Hello".to_string())]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_next() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "next", vec![]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_close() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "close", vec![]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_end() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "end", vec![]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_warp() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(
            &builtins,
            "warp",
            vec![Value::Str("prontera".to_string()), Value::Int(156), Value::Int(191)],
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_set() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let var = Variable {
            scope: VarScope::Temp,
            name: "testvar".to_string(),
            span: Span::point(SourcePos { line: 1, column: 1 }),
        };
        let result = vm.call_builtin(&builtins, "set", vec![Value::Ref(var), Value::Int(42)]);
        assert!(result.is_ok());
        match vm.get_var(VarScope::Temp, "testvar") {
            Some(Value::Int(v)) => assert_eq!(*v, 42),
            other => panic!("expected Int(42), got {:?}", other),
        }
    }

    #[test]
    fn test_cmd_wrong_arg_count() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        // close takes exactly 0 args, passing 1 should fail
        let result = vm.call_builtin(&builtins, "close", vec![Value::Int(1)]);
        assert!(result.is_err());
    }

    #[test]
    fn test_cmd_unknown_command() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "nonexistent", vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn test_cmd_rand() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "rand", vec![Value::Int(10)]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(0));
    }

    #[test]
    fn test_cmd_heal() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "heal", vec![Value::Int(100), Value::Int(50)]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_cmd_getitem() {
        let mut vm = Vm::new(make_bytecode(), 1000);
        let builtins = BuiltinCommands::new();
        let result = vm.call_builtin(&builtins, "getitem", vec![Value::Int(1234)]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Value::Int(1));
    }

    #[test]
    fn test_command_count() {
        let builtins = BuiltinCommands::new();
        // Should have a substantial number of commands
        assert!(
            builtins.len() >= 40,
            "expected at least 40 commands, got {}",
            builtins.len()
        );
    }
}
