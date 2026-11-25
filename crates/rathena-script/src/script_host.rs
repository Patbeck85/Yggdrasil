//! ScriptHost trait and ScriptSqlBridge for rAthena script execution.
//! Provides the host-side interface the coroutine VM calls into for
//! NPC interaction, SQL access, and suspend/resume points.
//! Zero unsafe_code, no dependency on rathena-map, strict clippy.

use crate::vm::Value;
use thiserror::Error;

/// Result type for ScriptHost operations.
pub type ScriptHostResult<T> = Result<T, ScriptHostError>;

/// Errors raised by the ScriptHost.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScriptHostError {
    #[error("attached rider {0} no longer exists (disconnected)")]
    RiderGone(u32),
    #[error("SQL query failed: {0}")]
    SqlError(String),
    #[error("host operation not supported: {0}")]
    NotSupported(String),
}

/// Bridge for SQL operations exposed to scripts via `query_sql` / `escape_sql`.
/// Implementations are provided by the embedding server (rathena-map) and
/// are intentionally decoupled from the script crate.
pub trait ScriptSqlBridge {
    /// Execute a read/write SQL query and return rows as columns of Values.
    fn query_sql(&mut self, query: &str) -> ScriptHostResult<Vec<Vec<Value>>>;

    /// Escape a string for safe inclusion in SQL literals.
    fn escape_sql(&mut self, s: &str) -> ScriptHostResult<String>;
}

/// Host interface for the coroutine VM.
/// The VM calls into this trait at suspend/resume points (mes, next, close,
/// close2, menu, select, prompt, input, sleep2, progressbar) and for SQL
/// access (query_sql, escape_sql).
///
/// Implementations are supplied by the embedding server (rathena-map) and
/// must NOT depend on rathena-map types — this trait uses only primitive
/// and script-crate types to keep the dependency direction correct.
pub trait ScriptHost {
    /// Return the currently attached rider/character ID, or None if none.
    fn attached_rid(&self) -> Option<u32>;

    /// Check whether the attached rider still exists (used after sleep2
    /// wakeup to detect disconnects).
    fn rider_exists(&self, rid: u32) -> bool;

    /// Show a message to the player (mes). Returns the next page token or
    /// None to continue.
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>>;

    /// Show the next page (next). Returns true if the client should wait
    /// for the next page.
    fn show_next(&mut self) -> ScriptHostResult<bool>;

    /// Close the NPC interaction (close). Returns true if the session ends.
    fn show_close(&mut self) -> ScriptHostResult<bool>;

    /// Close the client dialog but keep the server-side script running
    /// (close2). Returns true if the server-side script should continue.
    fn show_close2(&mut self) -> ScriptHostResult<bool>;

    /// Show a menu and return the selected option index.
    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize>;

    /// Show a select list and return the selected option index.
    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize>;

    /// Show a prompt dialog and return the player's input.
    fn show_prompt(&mut self, msg: &str) -> ScriptHostResult<String>;

    /// Request an input dialog for a variable.
    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String>;

    /// Sleep for the given milliseconds (sleep2). Returns the wakeup tick.
    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32>;

    /// Show a progress bar (progressbar).
    fn show_progressbar(&mut self, msg: &str, ms: u32) -> ScriptHostResult<()>;

    /// SQL bridge accessor.
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge;
    // Mob / Spawn / Kill host operations
    // -----------------------------------------------------------------------

    /// Spawn monsters on a map (`monster` / `areamonster`).
    /// Returns the game IDs of the spawned monsters.
    #[allow(clippy::too_many_arguments)]
    fn spawn_monster(
        &mut self,
        _map: &str,
        _x: i32,
        _y: i32,
        _name: &str,
        _mob_id: i32,
        _amount: i32,
        _event_label: Option<&str>,
        _size: i32,
        _ai: i32,
    ) -> ScriptHostResult<Vec<u32>> {
        Err(ScriptHostError::NotSupported("spawn_monster".to_string()))
    }

    /// Kill monsters with an event label on a map (`killmonster`).
    /// Returns the number of monsters killed.
    fn kill_monster(&mut self, _map: &str, _event_label: &str, _kind: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("kill_monster".to_string()))
    }

    /// Kill all monsters on a map (`killmonsterall`).
    fn kill_monster_all(&mut self, _map: &str, _kind: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("kill_monster_all".to_string()))
    }

    /// Count monsters on a map (`mobcount`).
    fn mob_count(&mut self, _map: &str, _event_label: &str) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("mob_count".to_string()))
    }

    /// Get the drop list of a mob (`getmobdrops`).
    /// Returns a vector of `(item_id, rate)` pairs (rate in 1/10000 percent).
    fn get_mob_drops(&mut self, _mob_id: i32) -> ScriptHostResult<Vec<(i32, i32)>> {
        Err(ScriptHostError::NotSupported("get_mob_drops".to_string()))
    }

    /// Get string info about a mob (`strmobinfo`).
    fn mob_info(&mut self, _mob_id: i32, _info_type: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("mob_info".to_string()))
    }

    /// Clone a player into a monster (`clone`). Returns the spawned GID.
    #[allow(clippy::too_many_arguments)]
    fn clone(
        &mut self,
        _map: &str,
        _x: i32,
        _y: i32,
        _event: &str,
        _char_id: u32,
        _master_id: Option<u32>,
        _mode: Option<i32>,
        _flag: Option<i32>,
        _duration: Option<i32>,
    ) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("clone".to_string()))
    }

    /// Summon a monster to protect the invoker (`summon`). Returns the spawned GID.
    fn summon(
        &mut self,
        _name: &str,
        _mob_id: i32,
        _timeout: Option<i32>,
        _event_label: Option<&str>,
    ) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("summon".to_string()))
    }

    /// Kill a unit by GID (`unitkill`).
    fn unit_kill(&mut self, _gid: u32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("unit_kill".to_string()))
    }

    /// Warp a unit by GID (`unitwarp`).
    fn unit_warp(&mut self, _gid: u32, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("unit_warp".to_string()))
    }

    /// Get unit data (`getunitdata`). Returns the unit's data array.
    fn get_unit_data(&mut self, _gid: u32) -> ScriptHostResult<Vec<i32>> {
        Err(ScriptHostError::NotSupported("get_unit_data".to_string()))
    }

    /// Set unit data (`setunitdata`). Returns -1 if the GID does not exist.
    fn set_unit_data(&mut self, _gid: u32, _parameter: i32, _value: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_unit_data".to_string()))
    }

    // -----------------------------------------------------------------------
    // Map / Warp / Instance host operations
    // -----------------------------------------------------------------------

    /// Announce to all players on a map (`mapannounce`).
    #[allow(clippy::too_many_arguments)]
    fn map_announce(
        &mut self,
        _map: &str,
        _text: &str,
        _flag: i32,
        _font_color: Option<i32>,
        _font_type: Option<i32>,
        _font_size: Option<i32>,
        _font_align: Option<i32>,
        _font_y: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("map_announce".to_string()))
    }

    /// Warp everyone in an area to another map (`areawarp`).
    #[allow(clippy::too_many_arguments)]
    fn area_warp(
        &mut self,
        _from_map: &str,
        _x1: i32,
        _y1: i32,
        _x2: i32,
        _y2: i32,
        _to_map: &str,
        _x3: i32,
        _y3: i32,
        _x4: Option<i32>,
        _y4: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("area_warp".to_string()))
    }

    /// Set a map flag (`setmapflag`).
    fn set_map_flag(
        &mut self,
        _map: &str,
        _flag: i32,
        _zone: Option<i32>,
        _flag_type: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("set_map_flag".to_string()))
    }

    /// Remove a map flag (`removemapflag`).
    fn remove_map_flag(&mut self, _map: &str, _flag: i32, _zone: Option<i32>) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("remove_map_flag".to_string()))
    }

    /// Get a map flag (`getmapflag`).
    fn get_map_flag(&mut self, _map: &str, _flag: i32, _flag_type: Option<i32>) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_map_flag".to_string()))
    }

    /// Count users on a map (`getmapusers`).
    fn get_map_users(&mut self, _map: &str) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_map_users".to_string()))
    }

    /// Count users in an area on a map (`getareausers`).
    fn get_area_users(&mut self, _map: &str, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_area_users".to_string()))
    }

    /// Create an instance (`instance_create`). Returns the instance ID.
    fn instance_create(&mut self, _name: &str, _mode: i32, _owner_id: Option<u32>) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("instance_create".to_string()))
    }

    /// Enter an instance (`instance_enter`). Returns an instance-enter result code.
    #[allow(clippy::too_many_arguments)]
    fn instance_enter(
        &mut self,
        _name: &str,
        _x: i32,
        _y: i32,
        _char_id: u32,
        _instance_id: i32,
    ) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("instance_enter".to_string()))
    }

    /// Destroy an instance (`instance_destroy`).
    fn instance_destroy(&mut self, _instance_id: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("instance_destroy".to_string()))
    }

    /// Get the unique name of an instanced map (`instance_mapname`).
    fn instance_mapname(&mut self, _map: &str, _instance_id: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("instance_mapname".to_string()))
    }

    /// Get the instance ID of the attached NPC or player (`instance_id`).
    fn instance_id(&mut self, _mode: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("instance_id".to_string()))
    }

    /// Get the unique name of an instanced NPC (`instance_npcname`).
    fn instance_npcname(&mut self, _name: &str, _instance_id: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("instance_npcname".to_string()))
    }

    /// Announce to all players in an instance (`instance_announce`).
    #[allow(clippy::too_many_arguments)]
    fn instance_announce(
        &mut self,
        _instance_id: i32,
        _text: &str,
        _flag: i32,
        _font_color: Option<i32>,
        _font_type: Option<i32>,
        _font_size: Option<i32>,
        _font_align: Option<i32>,
        _font_y: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("instance_announce".to_string()))
    }

    // -----------------------------------------------------------------------
    // NPC Control & Timer host operations
    // -----------------------------------------------------------------------

    /// Enable an NPC object (`enablenpc`).
    fn enable_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("enable_npc".to_string()))
    }

    /// Disable an NPC object (`disablenpc`).
    fn disable_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("disable_npc".to_string()))
    }

    /// Hide an NPC object (`hideonnpc`).
    fn hide_on_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("hide_on_npc".to_string()))
    }

    /// Unhide an NPC object (`hideoffnpc`).
    fn hide_off_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("hide_off_npc".to_string()))
    }

    /// Start a new thread at an NPC event label (`doevent`).
    fn do_npc_event(&mut self, _event: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("do_npc_event".to_string()))
    }

    /// Invoke an NPC event label in a separate thread (`donpcevent`).
    fn do_event(&mut self, _event: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("do_event".to_string()))
    }

    /// Initialize an NPC timer (`initnpctimer`).
    fn init_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("init_npc_timer".to_string()))
    }

    /// Start a paused NPC timer (`startnpctimer`).
    fn start_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("start_npc_timer".to_string()))
    }

    /// Stop an NPC timer (`stopnpctimer`).
    fn stop_npc_timer(&mut self, _name: Option<&str>, _detach_flag: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("stop_npc_timer".to_string()))
    }

    /// Set an NPC timer tick (`setnpctimer`).
    fn set_npc_timer(&mut self, _tick: i32, _name: Option<&str>) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("set_npc_timer".to_string()))
    }

    /// Get NPC timer information (`getnpctimer`).
    fn get_npc_timer(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_npc_timer".to_string()))
    }

    /// Attach a character RID to an NPC timer (`attachnpctimer`).
    fn attach_npc_timer(&mut self, _char_name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("attach_npc_timer".to_string()))
    }

    /// Detach a RID from an NPC timer (`detachnpctimer`).
    fn detach_npc_timer(&mut self, _name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("detach_npc_timer".to_string()))
    }

    /// Get an NPC ID (`getnpcid`).
    fn get_npc_id(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_npc_id".to_string()))
    }

    /// Delete a waiting room (`delwaitingroom`).
    fn del_waiting_room(&mut self, _name: Option<&str>) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("del_waiting_room".to_string()))
    }

    /// Get waiting room state (`getwaitingroomstate`).
    fn get_waiting_room_state(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_waiting_room_state".to_string()))
    }

    /// Warp waiting-room PCs to a map (`warpwaitingpc`).
    fn warp_waiting_pc(&mut self, _map: &str, _x: i32, _y: i32, _number: Option<i32>) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("warp_waiting_pc".to_string()))
    }
}

/// Blanket implementation so any `T: ScriptHost` can be used where
/// `&dyn ScriptHost` is needed.
impl<T: ScriptHost + ?Sized> ScriptHost for &mut T {
    fn attached_rid(&self) -> Option<u32> {
        (**self).attached_rid()
    }
    fn rider_exists(&self, rid: u32) -> bool {
        (**self).rider_exists(rid)
    }
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>> {
        (**self).show_mes(msg)
    }
    fn show_next(&mut self) -> ScriptHostResult<bool> {
        (**self).show_next()
    }
    fn show_close(&mut self) -> ScriptHostResult<bool> {
        (**self).show_close()
    }
    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        (**self).show_close2()
    }
    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        (**self).show_menu(options)
    }
    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        (**self).show_select(options)
    }
    fn show_prompt(&mut self, msg: &str) -> ScriptHostResult<String> {
        (**self).show_prompt(msg)
    }
    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String> {
        (**self).show_input(var_name)
    }
    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32> {
        (**self).request_sleep2(ms)
    }
    fn show_progressbar(&mut self, msg: &str, ms: u32) -> ScriptHostResult<()> {
        (**self).show_progressbar(msg, ms)
    }
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge {
        (**self).sql()
    }
}
