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
    #[error("query is not read-only (only SELECT allowed): {0}")]
    QueryNotReadOnly(String),
    #[error("query timed out: {0}")]
    QueryTimeout(String),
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

// ============================================================================
// Parameter structs for host operations with more than 7 arguments.
// They replace the former allow suppressions for too_many_arguments.
// ============================================================================

/// Parameters for `spawn_monster` (`monster` / `areamonster`).
#[derive(Debug, Clone)]
pub struct SpawnMonsterParams {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub mob_id: i32,
    pub amount: i32,
    pub event_label: Option<String>,
    pub size: i32,
    pub ai: i32,
}

/// Parameters for `clone`.
#[derive(Debug, Clone)]
pub struct CloneParams {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub event: String,
    pub char_id: u32,
    pub master_id: Option<u32>,
    pub mode: Option<i32>,
    pub flag: Option<i32>,
    pub duration: Option<i32>,
}

/// Parameters for `map_announce`.
#[derive(Debug, Clone)]
pub struct MapAnnounceParams {
    pub map: String,
    pub text: String,
    pub flag: i32,
    pub font_color: Option<i32>,
    pub font_type: Option<i32>,
    pub font_size: Option<i32>,
    pub font_align: Option<i32>,
    pub font_y: Option<i32>,
}

/// Parameters for `area_warp`.
#[derive(Debug, Clone)]
pub struct AreaWarpParams {
    pub from_map: String,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
    pub to_map: String,
    pub x3: i32,
    pub y3: i32,
    pub x4: Option<i32>,
    pub y4: Option<i32>,
}

/// Parameters for `instance_enter`.
#[derive(Debug, Clone)]
pub struct InstanceEnterParams {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub char_id: u32,
    pub instance_id: i32,
}

/// Parameters for `instance_announce`.
#[derive(Debug, Clone)]
pub struct InstanceAnnounceParams {
    pub instance_id: i32,
    pub text: String,
    pub flag: i32,
    pub font_color: Option<i32>,
    pub font_type: Option<i32>,
    pub font_size: Option<i32>,
    pub font_align: Option<i32>,
    pub font_y: Option<i32>,
}

/// Parameters for `count_item_2` (`countitem2`).
#[derive(Debug, Clone)]
pub struct CountItem2Params {
    pub item_id: i32,
    pub identify: i32,
    pub refine: i32,
    pub attr: i32,
    pub card1: i32,
    pub card2: i32,
    pub card3: i32,
    pub card4: i32,
}

// ============================================================================
// Parameter structs for REM-5.2d host operations.
// ============================================================================

/// Parameters for `bg_get_data`.
#[derive(Debug, Clone)]
pub struct BgGetDataParams {
    pub bg_id: i32,
    pub data_type: i32,
}

/// Parameters for `bg_monster`.
#[derive(Debug, Clone)]
pub struct BgMonsterParams {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub mob_id: i32,
    pub amount: i32,
}

/// Parameters for `bg_reserve`.
#[derive(Debug, Clone)]
pub struct BgReserveParams {
    pub bg_id: i32,
    pub player_count: i32,
}

/// Parameters for `bg_unbook`.
#[derive(Debug, Clone)]
pub struct BgUnbookParams {
    pub bg_id: i32,
}

/// Parameters for `bg_update_score`.
#[derive(Debug, Clone)]
pub struct BgUpdateScoreParams {
    pub bg_id: i32,
    pub score: i32,
}

/// Parameters for `clan_join`.
#[derive(Debug, Clone)]
pub struct ClanJoinParams {
    pub clan_id: i32,
    pub char_id: u32,
}

/// Parameters for `clan_leave`.
#[derive(Debug, Clone)]
pub struct ClanLeaveParams {
    pub clan_id: i32,
    pub char_id: u32,
}

/// Parameters for `get_castle_data`.
#[derive(Debug, Clone)]
pub struct GetCastleDataParams {
    pub castle_id: i32,
    pub data_type: i32,
}

/// Parameters for `set_castle_data`.
#[derive(Debug, Clone)]
pub struct SetCastleDataParams {
    pub castle_id: i32,
    pub data_type: i32,
    pub value: i32,
}

/// Parameters for `guardian`.
#[derive(Debug, Clone)]
pub struct GuardianParams {
    pub castle_id: i32,
    pub guardian_id: i32,
    pub hp: i32,
    pub max_hp: i32,
}

/// Parameters for `map_warp`.
#[derive(Debug, Clone)]
pub struct MapWarpParams {
    pub map: String,
    pub x: i32,
    pub y: i32,
}

/// Parameters for `woe_timer`.
#[derive(Debug, Clone)]
pub struct WoeTimerParams {
    pub type_: i32,
    pub time: i32,
}

/// Parameters for `complete_quest`.
#[derive(Debug, Clone)]
pub struct CompleteQuestParams {
    pub quest_id: i32,
}

/// Parameters for `achievement_complete`.
#[derive(Debug, Clone)]
pub struct AchievementCompleteParams {
    pub achievement_id: i32,
}

/// Parameters for `achievement_exists`.
#[derive(Debug, Clone)]
pub struct AchievementExistsParams {
    pub achievement_id: i32,
}

/// Parameters for `navigate_to`.
#[derive(Debug, Clone)]
pub struct NavigateToParams {
    pub x: i32,
    pub y: i32,
}

/// Parameters for `open_quest_ui`.
#[derive(Debug, Clone)]
pub struct OpenQuestUIParams {
    pub quest_id: i32,
}

/// Parameters for `open_stylist`.
#[derive(Debug, Clone)]
pub struct OpenStylistParams {
    pub type_: i32,
}

/// Parameters for `read_book`.
#[derive(Debug, Clone)]
pub struct ReadBookParams {
    pub book_id: i32,
}

/// Parameters for `save_point`.
#[derive(Debug, Clone)]
pub struct SavePointParams {
    pub type_: i32,
}

/// Parameters for `waiting_room_to_bg`.
#[derive(Debug, Clone)]
pub struct WaitingRoomToBgParams {
    pub waiting_room_id: i32,
    pub bg_id: i32,
}

/// Parameters for `vip_status`.
#[derive(Debug, Clone)]
pub struct VipStatusParams {
    pub type_: i32,
}

/// Parameters for `class_change`.
#[derive(Debug, Clone)]
pub struct ClassChangeParams {
    pub char_id: u32,
    pub class_: i32,
}

/// Parameters for `cloak_off_npc`.
#[derive(Debug, Clone)]
pub struct CloakOffNpcParams {
    pub npc_name: String,
}

/// Parameters for `cloak_off_npc_self`.
#[derive(Debug, Clone)]
pub struct CloakOffNpcSelfParams {
    pub char_id: u32,
}

/// Parameters for `cloak_on_npc`.
#[derive(Debug, Clone)]
pub struct CloakOnNpcParams {
    pub npc_name: String,
}

/// Parameters for `cloak_on_npc_self`.
#[derive(Debug, Clone)]
pub struct CloakOnNpcSelfParams {
    pub char_id: u32,
}

/// Parameters for `consume_item`.
#[derive(Debug, Clone)]
pub struct ConsumeItemParams {
    pub item_id: i32,
    pub amount: i32,
}

/// Parameters for `del_wall`.
#[derive(Debug, Clone)]
pub struct DelWallParams {
    pub map: String,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

/// Parameters for `divorce`.
#[derive(Debug, Clone)]
pub struct DivorceParams {
    pub char_id: u32,
}

/// Parameters for `eldi_castes_dp`.
#[derive(Debug, Clone)]
pub struct EldiCastesDpParams {
    pub type_: i32,
}

/// Parameters for `equip_check`.
#[derive(Debug, Clone)]
pub struct EquipCheckParams {
    pub item_id: i32,
}

/// Parameters for `kick_mob`.
#[derive(Debug, Clone)]
pub struct KickMobParams {
    pub mob_id: i32,
}

/// Parameters for `mercenary_get_faith`.
#[derive(Debug, Clone)]
pub struct MercenaryGetFaithParams {
    pub mercenary_id: i32,
}

/// Parameters for `move_npc`.
#[derive(Debug, Clone)]
pub struct MoveNpcParams {
    pub npc_name: String,
    pub x: i32,
    pub y: i32,
}

/// Parameters for `npc_skill`.
#[derive(Debug, Clone)]
pub struct NpcSkillParams {
    pub npc_id: u32,
    pub skill_id: i32,
    pub skill_level: i32,
}

/// Parameters for `play_bgm`.
#[derive(Debug, Clone)]
pub struct PlayBgmParams {
    pub bgm_name: String,
}

/// Parameters for `play_bgm_all`.
#[derive(Debug, Clone)]
pub struct PlayBgmAllParams {
    pub bgm_name: String,
}

/// Parameters for `player_attached`.
#[derive(Debug, Clone)]
pub struct PlayerAttachedParams {
    pub char_id: u32,
}

/// Parameters for `progressbar_ui`.
#[derive(Debug, Clone)]
pub struct ProgressbarUiParams {
    pub msg: String,
    pub ms: u32,
}

/// Parameters for `progressbar_npc`.
#[derive(Debug, Clone)]
pub struct ProgressbarNpcParams {
    pub npc_id: u32,
    pub msg: String,
    pub ms: u32,
}

/// Parameters for `push_pc`.
#[derive(Debug, Clone)]
pub struct PushPcParams {
    pub char_id: u32,
    pub map: String,
    pub x: i32,
    pub y: i32,
}

/// Parameters for `remove_special_effect`.
#[derive(Debug, Clone)]
pub struct RemoveSpecialEffectParams {
    pub char_id: u32,
    pub effect_type: i32,
}

/// Parameters for `reset_level`.
#[derive(Debug, Clone)]
pub struct ResetLevelParams {
    pub char_id: u32,
}

/// Parameters for `reset_skill`.
#[derive(Debug, Clone)]
pub struct ResetSkillParams {
    pub char_id: u32,
}

/// Parameters for `reset_status`.
#[derive(Debug, Clone)]
pub struct ResetStatusParams {
    pub char_id: u32,
}

/// Parameters for `rm`.
#[derive(Debug, Clone)]
pub struct RmParams {
    pub file: String,
}

/// Parameters for `set_cell`.
#[derive(Debug, Clone)]
pub struct SetCellParams {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub cell: i32,
}

/// Parameters for `set_item_script`.
#[derive(Debug, Clone)]
pub struct SetItemScriptParams {
    pub item_id: i32,
    pub script_name: String,
}

/// Parameters for `set_npc_display`.
#[derive(Debug, Clone)]
pub struct SetNpcDisplayParams {
    pub npc_name: String,
    pub display_name: String,
}

/// Parameters for `set_unit_title`.
#[derive(Debug, Clone)]
pub struct SetUnitTitleParams {
    pub unit_id: u32,
    pub title: String,
}

/// Parameters for `set_wall`.
#[derive(Debug, Clone)]
pub struct SetWallParams {
    pub map: String,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

/// Parameters for `sound_effect`.
#[derive(Debug, Clone)]
pub struct SoundEffectParams {
    pub effect_id: i32,
}

/// Parameters for `sound_effect_all`.
#[derive(Debug, Clone)]
pub struct SoundEffectAllParams {
    pub effect_id: i32,
}

/// Parameters for `str_npc_info`.
#[derive(Debug, Clone)]
pub struct StrNpcInfoParams {
    pub npc_name: String,
    pub info_type: i32,
}

/// Parameters for `transform`.
#[derive(Debug, Clone)]
pub struct TransformParams {
    pub char_id: u32,
    pub mob_id: i32,
}

/// Parameters for `unit_exists`.
#[derive(Debug, Clone)]
pub struct UnitExistsParams {
    pub unit_id: u32,
}

/// Parameters for `unload_npc`.
#[derive(Debug, Clone)]
pub struct UnloadNpcParams {
    pub npc_name: String,
}

/// Parameters for `viewpoint`.
#[derive(Debug, Clone)]
pub struct ViewpointParams {
    pub char_id: u32,
    pub type_: i32,
    pub val1: i32,
    pub val2: i32,
    pub val3: i32,
    pub val4: i32,
}

/// Parameters for `disable_waiting_room_event`.
#[derive(Debug, Clone)]
pub struct DisableWaitingRoomEventParams {
    pub waiting_room_id: i32,
}

/// Parameters for `enable_waiting_room_event`.
#[derive(Debug, Clone)]
pub struct EnableWaitingRoomEventParams {
    pub waiting_room_id: i32,
}

/// Parameters for `areapercentheal`.
#[derive(Debug, Clone)]
pub struct AreaPercentHealParams {
    pub map: String,
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
    pub percent: i32,
    pub hp_or_sp: i32,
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
    fn spawn_monster(&mut self, _params: SpawnMonsterParams) -> ScriptHostResult<Vec<u32>> {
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
    fn clone(&mut self, _params: CloneParams) -> ScriptHostResult<u32> {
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
    fn map_announce(&mut self, _params: MapAnnounceParams) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("map_announce".to_string()))
    }

    /// Warp everyone in an area to another map (`areawarp`).
    fn area_warp(&mut self, _params: AreaWarpParams) -> ScriptHostResult<()> {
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

    // -----------------------------------------------------------------------
    // NPC Dialog / Variable / Heal / Warp host operations (REM-5.3b)
    // -----------------------------------------------------------------------

    /// Heal the attached player (`heal <hp>,<sp>`). Returns the amount healed.
    fn heal(&mut self, _hp: i32, _sp: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("heal".to_string()))
    }

    /// Give an item to the attached player (`getitem <id>,<amount>`).
    fn getitem(&mut self, _item_id: i32, _amount: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("getitem".to_string()))
    }

    /// Delete an item from the attached player (`delitem <id>,<amount>`).
    fn delitem(&mut self, _item_id: i32, _amount: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("delitem".to_string()))
    }

    /// Warp the attached player to a map (`warp <map>,<x>,<y>`).
    fn warp(&mut self, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("warp".to_string()))
    }

    /// Zufallszahl im Bereich [min, max] (inklusive), z. B. für `rand()`.
    /// Die Standard-Implementierung liefert deterministisch `min`;
    /// echte Hosts (MapScriptHost) nutzen einen RNG.
    fn random(&mut self, _min: i32, _max: i32) -> ScriptHostResult<i32> {
        Ok(_min)
    }

    /// Set a script variable (`set <var>,<value>`).
    fn set_var(&mut self, _var_name: &str, _value: Value) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("set_var".to_string()))
    }

    /// Get a dynamic variable (`getd <var>`).
    fn getd(&mut self, _var_name: &str) -> ScriptHostResult<Value> {
        Err(ScriptHostError::NotSupported("getd".to_string()))
    }

    /// Set a dynamic variable (`setd <var>,<value>`).
    fn setd(&mut self, _var_name: &str, _value: Value) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("setd".to_string()))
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
    fn instance_enter(&mut self, _params: InstanceEnterParams) -> ScriptHostResult<i32> {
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
    fn instance_announce(&mut self, _params: InstanceAnnounceParams) -> ScriptHostResult<()> {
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

    // -----------------------------------------------------------------------
    // Item / Equip / Refine / Card host operations
    // -----------------------------------------------------------------------

    /// Get static item info (`getiteminfo`). Returns the requested info value.
    fn get_item_info(&mut self, _item_id: i32, _info_type: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_item_info".to_string()))
    }

    /// Get item name (`getitemname`).
    fn get_item_name(&mut self, _item_id: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_item_name".to_string()))
    }

    /// Get item slots (`getitemslots`).
    fn get_item_slots(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_item_slots".to_string()))
    }

    /// Count items with optional attributes (`countitem2`).
    fn count_item_2(&mut self, _params: CountItem2Params) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("count_item_2".to_string()))
    }

    /// Get equipped item id by slot (`getequipid`).
    fn get_equip_id(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_id".to_string()))
    }

    /// Get equipped item name (`getequipname`).
    fn get_equip_name(&mut self, _slot: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_equip_name".to_string()))
    }

    /// Get equipped card id (`getequipcardid`).
    fn get_equip_card_id(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_card_id".to_string()))
    }

    /// Get equipped card count (`getequipcardcnt`).
    fn get_equip_card_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_card_cnt".to_string()))
    }

    /// Is equipped item refinable (`getequipisenableref`).
    fn get_equip_is_enable_refine(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("get_equip_is_enable_refine".to_string()))
    }

    /// Is equipped item currently equipped (`getequipisequiped`).
    fn get_equip_is_equiped(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("get_equip_is_equiped".to_string()))
    }

    /// Equip armor level (`getequiparmorlv`).
    fn get_equip_armor_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_armor_lv".to_string()))
    }

    /// Equip weapon level (`getequipweaponlv`).
    fn get_equip_weapon_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_weapon_lv".to_string()))
    }

    /// Refine cost (`getequiprefinecost`).
    fn get_equip_refine_cost(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_refine_cost".to_string()))
    }

    /// Refine counter (`getequiprefinerycnt`).
    fn get_equip_refinery_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_refinery_cnt".to_string()))
    }

    /// Percent refine (`getequippercentrefinery`).
    fn get_equip_percent_refinery(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_percent_refinery".to_string()))
    }

    /// Random option (`getequiprandomoption`).
    fn get_equip_random_option(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_equip_random_option".to_string()))
    }

    /// Open refine UI (`refineui`).
    fn refine_ui(&mut self) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("refine_ui".to_string()))
    }

    // -----------------------------------------------------------------------
    // Shop / Vending / CashShop / Storage / Barter host operations
    // -----------------------------------------------------------------------

    /// Call a shop (`callshop`).
    fn call_shop(&mut self, _shop_name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("call_shop".to_string()))
    }

    /// Add an item to an NPC shop (`npcshopadditem`).
    fn npc_shop_add_item(
        &mut self,
        _shop_name: &str,
        _item_id: i32,
        _amount: i32,
        _price: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("npc_shop_add_item".to_string()))
    }

    /// Attach an NPC shop (`npcshopattach`).
    fn npc_shop_attach(&mut self, _shop_name: &str) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("npc_shop_attach".to_string()))
    }

    /// Delete an item from an NPC shop (`npcshopdelitem`).
    fn npc_shop_del_item(&mut self, _shop_name: &str, _item_id: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("npc_shop_del_item".to_string()))
    }

    /// Update an item in an NPC shop (`npcshopupdate`).
    fn npc_shop_update(
        &mut self,
        _shop_name: &str,
        _item_id: i32,
        _amount: i32,
        _price: Option<i32>,
    ) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("npc_shop_update".to_string()))
    }

    /// Search player stores/vending for an item (`searchstores`).
    fn search_stores(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("search_stores".to_string()))
    }

    /// Open a guild storage (`guildopenstorage`).
    fn guild_open_storage(&mut self, _guild_id: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("guild_open_storage".to_string()))
    }

    /// Open Kafra storage (`openstorage`).
    fn open_storage(&mut self) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("open_storage".to_string()))
    }

    /// Guild storage access log (`guildopenstorage_log`).
    fn guild_open_storage_log(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("guild_open_storage_log".to_string()))
    }

    /// Get a group/party item (`getgroupitem`).
    fn get_group_item(&mut self, _party_id: i32, _item_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_group_item".to_string()))
    }

    // -----------------------------------------------------------------------
    // Misc / status host operations
    // -----------------------------------------------------------------------

    /// Get skill level (`getskilllv`).
    fn get_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_skill_lv".to_string()))
    }

    /// Get experience (`getexp`).
    fn get_exp(&mut self) -> ScriptHostResult<i64> {
        Err(ScriptHostError::NotSupported("get_exp".to_string()))
    }

    /// Get character id (`getcharid`).
    fn get_char_id(&mut self, _type: i32) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_char_id".to_string()))
    }

    /// Get partner id (`getpartnerid`).
    fn get_partner_id(&mut self) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_partner_id".to_string()))
    }

    /// Get guild master id (`getguildmaster`).
    fn get_guild_master(&mut self) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_guild_master".to_string()))
    }

    /// Get guild alliance id (`getguildalliance`).
    fn get_guild_alliance(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_guild_alliance".to_string()))
    }

    /// Get guild skill level (`getgdskilllv`).
    fn get_guild_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_guild_skill_lv".to_string()))
    }

    /// Get broken item id (`getbrokenid`).
    fn get_broken_id(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_broken_id".to_string()))
    }

    /// Get free inventory cell (`getfreecell`).
    fn get_free_cell(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_free_cell".to_string()))
    }

    /// Get save point map name (`getsavepoint`).
    fn get_save_point(&mut self, _type: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_save_point".to_string()))
    }

    /// Get party leader id (`getpartyleader`).
    fn get_party_leader(&mut self) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_party_leader".to_string()))
    }

    /// Get party member id by index (`getpartymember`).
    fn get_party_member(&mut self, _index: i32) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("get_party_member".to_string()))
    }

    /// Get party name (`getpartyname`).
    fn get_party_name(&mut self) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_party_name".to_string()))
    }

    /// Get mercenary info (`getmercinfo`).
    fn get_mercenary_info(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_mercenary_info".to_string()))
    }

    /// Get item id by name (`getnameditem`).
    fn get_named_item(&mut self, _name: &str) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_named_item".to_string()))
    }

    /// Get map/x/y of attached rider (`getmapxy`).
    fn get_map_xy(&mut self, _type: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_map_xy".to_string()))
    }

    /// Check player option (`checkoption`).
    fn check_option(&mut self, _type: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_option".to_string()))
    }

    /// Check Renewal (`checkre`).
    fn check_renewal(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_renewal".to_string()))
    }

    /// Check riding (`checkriding`).
    fn check_riding(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_riding".to_string()))
    }

    /// Check cell walkability (`checkcell`).
    fn check_cell(&mut self, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("check_cell".to_string()))
    }

    /// Check wall between two cells (`checkwall`).
    fn check_wall(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_wall".to_string()))
    }

    /// Check wug (`checkwug`).
    fn check_wug(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_wug".to_string()))
    }

    /// Check falcon (`checkfalcon`).
    fn check_falcon(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_falcon".to_string()))
    }

    /// Check dragon (`checkdragon`).
    fn check_dragon(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("check_dragon".to_string()))
    }

    /// Check whether a script function exists (`is_function`).
    fn is_function(&mut self, _name: &str) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("is_function".to_string()))
    }

    /// Is guild leader (`is_guild_leader`).
    fn is_guild_leader(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("is_guild_leader".to_string()))
    }

    /// Is party leader (`is_party_leader`).
    fn is_party_leader(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("is_party_leader".to_string()))
    }

    /// Is mounting (`ismounting`).
    fn is_mounting(&mut self) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("is_mounting".to_string()))
    }

    /// Can job enter map (`jobcanentermap`).
    fn job_can_enter_map(&mut self, _job: i32, _map: &str) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("job_can_enter_map".to_string()))
    }

    /// Get eA class (`eaclass`).
    fn get_ea_class(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_ea_class".to_string()))
    }

    /// Get RO class (`roclass`).
    fn get_ro_class(&mut self) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_ro_class".to_string()))
    }

    // -----------------------------------------------------------------------
    // Guild / WoE / Castle / Battleground / Clan host operations
    // -----------------------------------------------------------------------

    /// Check Agit (WoE) status (`agitcheck` / `agitcheck2` / `agitcheck3`).
    fn agit_check(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("agit_check".to_string()))
    }
    fn agit_check2(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("agit_check2".to_string()))
    }
    fn agit_check3(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("agit_check3".to_string()))
    }

    /// Battleground: get data (`bg_get_data`).
    fn bg_get_data(&mut self, _params: BgGetDataParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("bg_get_data".to_string()))
    }

    /// Battleground: spawn monster (`bg_monster`).
    fn bg_monster(&mut self, _params: BgMonsterParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("bg_monster".to_string()))
    }

    /// Battleground: reserve (`bg_reserve`).
    fn bg_reserve(&mut self, _params: BgReserveParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("bg_reserve".to_string()))
    }

    /// Battleground: unbook (`bg_unbook`).
    fn bg_unbook(&mut self, _params: BgUnbookParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("bg_unbook".to_string()))
    }

    /// Battleground: update score (`bg_updatescore`).
    fn bg_update_score(&mut self, _params: BgUpdateScoreParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("bg_update_score".to_string()))
    }

    /// Clan: join (`clan_join`).
    fn clan_join(&mut self, _params: ClanJoinParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("clan_join".to_string()))
    }

    /// Clan: leave (`clan_leave`).
    fn clan_leave(&mut self, _params: ClanLeaveParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("clan_leave".to_string()))
    }

    /// Get castle data (`getcastledata`).
    fn get_castle_data(&mut self, _params: GetCastleDataParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("get_castle_data".to_string()))
    }

    /// Set castle data (`setcastledata`).
    fn set_castle_data(&mut self, _params: SetCastleDataParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_castle_data".to_string()))
    }

    /// WoE Guardian (`guardian`).
    fn guardian(&mut self, _params: GuardianParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("guardian".to_string()))
    }

    /// Map warp (`mapwarp`).
    fn map_warp(&mut self, _params: MapWarpParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("map_warp".to_string()))
    }

    /// WoE timer (`WoeTimer` / `WoeTETimeStart`).
    fn woe_timer(&mut self, _params: WoeTimerParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("woe_timer".to_string()))
    }

    // -----------------------------------------------------------------------
    // Quest / Achievement / Navigation / Mail / VIP host operations
    // -----------------------------------------------------------------------

    /// Quest complete (`completequest`).
    fn complete_quest(&mut self, _params: CompleteQuestParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("complete_quest".to_string()))
    }

    /// Achievement complete (`achievementcomplete`).
    fn achievement_complete(&mut self, _params: AchievementCompleteParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("achievement_complete".to_string()))
    }

    /// Achievement exists (`achievementexists`).
    fn achievement_exists(&mut self, _params: AchievementExistsParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("achievement_exists".to_string()))
    }

    /// Navigate to (`navigateto`).
    fn navigate_to(&mut self, _params: NavigateToParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("navigate_to".to_string()))
    }

    /// Open quest UI (`open_quest_ui`).
    fn open_quest_ui(&mut self, _params: OpenQuestUIParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("open_quest_ui".to_string()))
    }

    /// Open stylist (`openstylist`).
    fn open_stylist(&mut self, _params: OpenStylistParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("open_stylist".to_string()))
    }

    /// Read book (`readbook`).
    fn read_book(&mut self, _params: ReadBookParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("read_book".to_string()))
    }

    /// Save point (`savepoint`).
    fn save_point(&mut self, _params: SavePointParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("save_point".to_string()))
    }

    /// Waiting room to BG (`waitingroom2bg`).
    fn waiting_room_to_bg(&mut self, _params: WaitingRoomToBgParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("waiting_room_to_bg".to_string()))
    }

    /// VIP status (`vip_status`).
    fn vip_status(&mut self, _params: VipStatusParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("vip_status".to_string()))
    }

    /// Class change (`classchange`).
    fn class_change(&mut self, _params: ClassChangeParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("class_change".to_string()))
    }

    // -----------------------------------------------------------------------
    // Arrays / Math / Status / Skill / Equip / Pet / Homun / Merc / Elemental host operations
    // -----------------------------------------------------------------------

    /// Cloak off NPC (`cloakoffnpc` / `cloakoffnpcself`).
    fn cloak_off_npc(&mut self, _params: CloakOffNpcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("cloak_off_npc".to_string()))
    }
    fn cloak_off_npc_self(&mut self, _params: CloakOffNpcSelfParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("cloak_off_npc_self".to_string()))
    }

    /// Cloak on NPC (`cloakonnpc` / `cloakonnpcself`).
    fn cloak_on_npc(&mut self, _params: CloakOnNpcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("cloak_on_npc".to_string()))
    }
    fn cloak_on_npc_self(&mut self, _params: CloakOnNpcSelfParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("cloak_on_npc_self".to_string()))
    }

    /// Consume item (`consumeitem`).
    fn consume_item(&mut self, _params: ConsumeItemParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("consume_item".to_string()))
    }

    /// Delete wall (`delwall`).
    fn del_wall(&mut self, _params: DelWallParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("del_wall".to_string()))
    }

    /// Divorce (`divorce`).
    fn divorce(&mut self, _params: DivorceParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("divorce".to_string()))
    }

    /// Elder Castes DP (`eldicastes_dp`).
    fn eldi_castes_dp(&mut self, _params: EldiCastesDpParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("eldi_castes_dp".to_string()))
    }

    /// Equip check (`equip_check`).
    fn equip_check(&mut self, _params: EquipCheckParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("equip_check".to_string()))
    }

    /// Kick mob (`kick_mob`).
    fn kick_mob(&mut self, _params: KickMobParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("kick_mob".to_string()))
    }

    /// Mercenary get faith (`mercenary_get_faith`).
    fn mercenary_get_faith(&mut self, _params: MercenaryGetFaithParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("mercenary_get_faith".to_string()))
    }

    /// Move NPC (`movenpc`).
    fn move_npc(&mut self, _params: MoveNpcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("move_npc".to_string()))
    }

    /// NPC skill (`npcskill`).
    fn npc_skill(&mut self, _params: NpcSkillParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("npc_skill".to_string()))
    }

    /// Play BGM (`playbgm`).
    fn play_bgm(&mut self, _params: PlayBgmParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("play_bgm".to_string()))
    }

    /// Play BGM all (`playBGMall`).
    fn play_bgm_all(&mut self, _params: PlayBgmAllParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("play_bgm_all".to_string()))
    }

    /// Player attached (`playerattached`).
    fn player_attached(&mut self, _params: PlayerAttachedParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("player_attached".to_string()))
    }

    /// Progress bar UI (`progressbar`).
    fn progressbar_ui(&mut self, _params: ProgressbarUiParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("progressbar_ui".to_string()))
    }

    /// Progress bar NPC (`progressbar_npc`).
    fn progressbar_npc(&mut self, _params: ProgressbarNpcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("progressbar_npc".to_string()))
    }

    /// Push PC (`pushpc`).
    fn push_pc(&mut self, _params: PushPcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("push_pc".to_string()))
    }

    /// Remove special effect (`removespecialeffect`).
    fn remove_special_effect(&mut self, _params: RemoveSpecialEffectParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("remove_special_effect".to_string()))
    }

    /// Reset level (`resetlvl`).
    fn reset_level(&mut self, _params: ResetLevelParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("reset_level".to_string()))
    }

    /// Reset skill (`resetskill`).
    fn reset_skill(&mut self, _params: ResetSkillParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("reset_skill".to_string()))
    }

    /// Reset status (`resetstatus`).
    fn reset_status(&mut self, _params: ResetStatusParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("reset_status".to_string()))
    }

    /// Remove (`rm`).
    fn rm(&mut self, _params: RmParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("rm".to_string()))
    }

    /// Set cell (`setcell`).
    fn set_cell(&mut self, _params: SetCellParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_cell".to_string()))
    }

    /// Set item script (`setitemscript`).
    fn set_item_script(&mut self, _params: SetItemScriptParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_item_script".to_string()))
    }

    /// Set NPC display (`setnpcdisplay`).
    fn set_npc_display(&mut self, _params: SetNpcDisplayParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_npc_display".to_string()))
    }

    /// Set unit title (`setunittitle`).
    fn set_unit_title(&mut self, _params: SetUnitTitleParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_unit_title".to_string()))
    }

    /// Set wall (`setwall`).
    fn set_wall(&mut self, _params: SetWallParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("set_wall".to_string()))
    }

    /// Sound effect (`soundeffect` / `soundeffectall`).
    fn sound_effect(&mut self, _params: SoundEffectParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("sound_effect".to_string()))
    }
    fn sound_effect_all(&mut self, _params: SoundEffectAllParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("sound_effect_all".to_string()))
    }

    /// String NPC info (`strnpcinfo`).
    fn str_npc_info(&mut self, _params: StrNpcInfoParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("str_npc_info".to_string()))
    }

    /// Transform (`transform`).
    fn transform(&mut self, _params: TransformParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("transform".to_string()))
    }

    /// Unit exists (`unitexists`).
    fn unit_exists(&mut self, _params: UnitExistsParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("unit_exists".to_string()))
    }

    /// Unload NPC (`unloadnpc`).
    fn unload_npc(&mut self, _params: UnloadNpcParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("unload_npc".to_string()))
    }

    /// Viewpoint (`viewpoint`).
    fn viewpoint(&mut self, _params: ViewpointParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("viewpoint".to_string()))
    }

    /// Disable waiting room event (`disablewaitingroomevent`).
    fn disable_waiting_room_event(&mut self, _params: DisableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("disable_waiting_room_event".to_string()))
    }

    /// Enable waiting room event (`enablewaitingroomevent`).
    fn enable_waiting_room_event(&mut self, _params: EnableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("enable_waiting_room_event".to_string()))
    }

    /// Set the riding/mount state of the attached character (`setriding`).
    fn set_riding(&mut self, _riding: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("set_riding".to_string()))
    }

    /// Heal all players on a rectangular map area (`areapercentheal`).
    fn area_percent_heal(&mut self, _params: AreaPercentHealParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("area_percent_heal".to_string()))
    }

    /// Open the enchantment grade UI (`enchantgradeui`).
    fn enchant_grade_ui(&mut self, _item_id: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("enchant_grade_ui".to_string()))
    }

    /// Check whether a guild has a permission (`guild_has_permission`).
    fn guild_has_permission(&mut self, _guild_id: i32, _permission: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("guild_has_permission".to_string()))
    }

    /// Check whether a party is inside an instance (`instance_check_party`).
    fn instance_check_party(&mut self, _instance_id: i32) -> ScriptHostResult<bool> {
        Err(ScriptHostError::NotSupported("instance_check_party".to_string()))
    }

    /// Get live information about an instance (`instance_live_info`).
    fn instance_live_info(&mut self, _instance_id: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("instance_live_info".to_string()))
    }

    /// Marriage-related action (`marriage`).
    fn marriage(&mut self, _cid: u32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("marriage".to_string()))
    }

    /// Get the name of a guild (`getguildname`).
    fn get_guild_name(&mut self, _guild_id: i32) -> ScriptHostResult<String> {
        Err(ScriptHostError::NotSupported("get_guild_name".to_string()))
    }

    /// Get the respawn map of a guild (`maprespawnguildid`).
    fn map_respawn_guild_id(&mut self, _guild_id: i32) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("map_respawn_guild_id".to_string()))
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

    // Item / Equip / Refine / Card
    fn get_item_info(&mut self, item_id: i32, info_type: i32) -> ScriptHostResult<i32> {
        (**self).get_item_info(item_id, info_type)
    }
    fn get_item_name(&mut self, item_id: i32) -> ScriptHostResult<String> {
        (**self).get_item_name(item_id)
    }
    fn get_item_slots(&mut self, item_id: i32) -> ScriptHostResult<i32> {
        (**self).get_item_slots(item_id)
    }
    fn count_item_2(&mut self, params: CountItem2Params) -> ScriptHostResult<i32> {
        (**self).count_item_2(params)
    }
    fn get_equip_id(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_id(slot)
    }
    fn get_equip_name(&mut self, slot: i32) -> ScriptHostResult<String> {
        (**self).get_equip_name(slot)
    }
    fn get_equip_card_id(&mut self, slot: i32, idx: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_card_id(slot, idx)
    }
    fn get_equip_card_cnt(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_card_cnt(slot)
    }
    fn get_equip_is_enable_refine(&mut self, slot: i32) -> ScriptHostResult<bool> {
        (**self).get_equip_is_enable_refine(slot)
    }
    fn get_equip_is_equiped(&mut self, slot: i32) -> ScriptHostResult<bool> {
        (**self).get_equip_is_equiped(slot)
    }
    fn get_equip_armor_lv(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_armor_lv(slot)
    }
    fn get_equip_weapon_lv(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_weapon_lv(slot)
    }
    fn get_equip_refine_cost(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_refine_cost(slot)
    }
    fn get_equip_refinery_cnt(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_refinery_cnt(slot)
    }
    fn get_equip_percent_refinery(&mut self, slot: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_percent_refinery(slot)
    }
    fn get_equip_random_option(&mut self, slot: i32, idx: i32) -> ScriptHostResult<i32> {
        (**self).get_equip_random_option(slot, idx)
    }
    fn refine_ui(&mut self) -> ScriptHostResult<()> {
        (**self).refine_ui()
    }

    // Shop / Vending / CashShop / Storage / Barter
    fn call_shop(&mut self, shop_name: &str) -> ScriptHostResult<()> {
        (**self).call_shop(shop_name)
    }
    fn npc_shop_add_item(
        &mut self,
        shop_name: &str,
        item_id: i32,
        amount: i32,
        price: Option<i32>,
    ) -> ScriptHostResult<()> {
        (**self).npc_shop_add_item(shop_name, item_id, amount, price)
    }
    fn npc_shop_attach(&mut self, shop_name: &str) -> ScriptHostResult<()> {
        (**self).npc_shop_attach(shop_name)
    }
    fn npc_shop_del_item(&mut self, shop_name: &str, item_id: i32) -> ScriptHostResult<()> {
        (**self).npc_shop_del_item(shop_name, item_id)
    }
    fn npc_shop_update(
        &mut self,
        shop_name: &str,
        item_id: i32,
        amount: i32,
        price: Option<i32>,
    ) -> ScriptHostResult<()> {
        (**self).npc_shop_update(shop_name, item_id, amount, price)
    }
    fn search_stores(&mut self, item_id: i32) -> ScriptHostResult<i32> {
        (**self).search_stores(item_id)
    }
    fn guild_open_storage(&mut self, guild_id: i32) -> ScriptHostResult<()> {
        (**self).guild_open_storage(guild_id)
    }
    fn open_storage(&mut self) -> ScriptHostResult<()> {
        (**self).open_storage()
    }
    fn guild_open_storage_log(&mut self) -> ScriptHostResult<i32> {
        (**self).guild_open_storage_log()
    }
    fn get_group_item(&mut self, party_id: i32, item_id: i32) -> ScriptHostResult<i32> {
        (**self).get_group_item(party_id, item_id)
    }

    // Misc / status
    fn get_skill_lv(&mut self, skill_id: i32) -> ScriptHostResult<i32> {
        (**self).get_skill_lv(skill_id)
    }
    fn get_exp(&mut self) -> ScriptHostResult<i64> {
        (**self).get_exp()
    }
    fn get_char_id(&mut self, _type: i32) -> ScriptHostResult<u32> {
        (**self).get_char_id(_type)
    }
    fn get_partner_id(&mut self) -> ScriptHostResult<u32> {
        (**self).get_partner_id()
    }
    fn get_guild_master(&mut self) -> ScriptHostResult<u32> {
        (**self).get_guild_master()
    }
    fn get_guild_alliance(&mut self) -> ScriptHostResult<i32> {
        (**self).get_guild_alliance()
    }
    fn get_guild_skill_lv(&mut self, skill_id: i32) -> ScriptHostResult<i32> {
        (**self).get_guild_skill_lv(skill_id)
    }
    fn get_broken_id(&mut self) -> ScriptHostResult<i32> {
        (**self).get_broken_id()
    }
    fn get_free_cell(&mut self) -> ScriptHostResult<i32> {
        (**self).get_free_cell()
    }
    fn get_save_point(&mut self, _type: i32) -> ScriptHostResult<String> {
        (**self).get_save_point(_type)
    }
    fn get_party_leader(&mut self) -> ScriptHostResult<u32> {
        (**self).get_party_leader()
    }
    fn get_party_member(&mut self, index: i32) -> ScriptHostResult<u32> {
        (**self).get_party_member(index)
    }
    fn get_party_name(&mut self) -> ScriptHostResult<String> {
        (**self).get_party_name()
    }
    fn get_mercenary_info(&mut self, _type: i32) -> ScriptHostResult<i32> {
        (**self).get_mercenary_info(_type)
    }
    fn get_named_item(&mut self, name: &str) -> ScriptHostResult<i32> {
        (**self).get_named_item(name)
    }
    fn get_map_xy(&mut self, _type: i32) -> ScriptHostResult<String> {
        (**self).get_map_xy(_type)
    }
    fn check_option(&mut self, _type: i32) -> ScriptHostResult<bool> {
        (**self).check_option(_type)
    }
    fn check_renewal(&mut self) -> ScriptHostResult<bool> {
        (**self).check_renewal()
    }
    fn check_riding(&mut self) -> ScriptHostResult<bool> {
        (**self).check_riding()
    }
    fn check_cell(&mut self, map: &str, x: i32, y: i32) -> ScriptHostResult<i32> {
        (**self).check_cell(map, x, y)
    }
    fn check_wall(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> ScriptHostResult<bool> {
        (**self).check_wall(x1, y1, x2, y2)
    }
    fn check_wug(&mut self) -> ScriptHostResult<bool> {
        (**self).check_wug()
    }
    fn check_falcon(&mut self) -> ScriptHostResult<bool> {
        (**self).check_falcon()
    }
    fn check_dragon(&mut self) -> ScriptHostResult<bool> {
        (**self).check_dragon()
    }
    fn is_function(&mut self, name: &str) -> ScriptHostResult<bool> {
        (**self).is_function(name)
    }
    fn is_guild_leader(&mut self) -> ScriptHostResult<bool> {
        (**self).is_guild_leader()
    }
    fn is_party_leader(&mut self) -> ScriptHostResult<bool> {
        (**self).is_party_leader()
    }
    fn is_mounting(&mut self) -> ScriptHostResult<bool> {
        (**self).is_mounting()
    }
    fn job_can_enter_map(&mut self, job: i32, map: &str) -> ScriptHostResult<bool> {
        (**self).job_can_enter_map(job, map)
    }
    fn get_ea_class(&mut self) -> ScriptHostResult<i32> {
        (**self).get_ea_class()
    }
    fn get_ro_class(&mut self) -> ScriptHostResult<i32> {
        (**self).get_ro_class()
    }

    // Guild / WoE / Castle / Battleground / Clan
    fn agit_check(&mut self, _type: i32) -> ScriptHostResult<i32> {
        (**self).agit_check(_type)
    }
    fn agit_check2(&mut self, _type: i32) -> ScriptHostResult<i32> {
        (**self).agit_check2(_type)
    }
    fn agit_check3(&mut self, _type: i32) -> ScriptHostResult<i32> {
        (**self).agit_check3(_type)
    }
    fn bg_get_data(&mut self, _params: BgGetDataParams) -> ScriptHostResult<i32> {
        (**self).bg_get_data(_params)
    }
    fn bg_monster(&mut self, _params: BgMonsterParams) -> ScriptHostResult<i32> {
        (**self).bg_monster(_params)
    }
    fn bg_reserve(&mut self, _params: BgReserveParams) -> ScriptHostResult<i32> {
        (**self).bg_reserve(_params)
    }
    fn bg_unbook(&mut self, _params: BgUnbookParams) -> ScriptHostResult<i32> {
        (**self).bg_unbook(_params)
    }
    fn bg_update_score(&mut self, _params: BgUpdateScoreParams) -> ScriptHostResult<i32> {
        (**self).bg_update_score(_params)
    }
    fn clan_join(&mut self, _params: ClanJoinParams) -> ScriptHostResult<i32> {
        (**self).clan_join(_params)
    }
    fn clan_leave(&mut self, _params: ClanLeaveParams) -> ScriptHostResult<i32> {
        (**self).clan_leave(_params)
    }
    fn get_castle_data(&mut self, _params: GetCastleDataParams) -> ScriptHostResult<i32> {
        (**self).get_castle_data(_params)
    }
    fn set_castle_data(&mut self, _params: SetCastleDataParams) -> ScriptHostResult<i32> {
        (**self).set_castle_data(_params)
    }
    fn guardian(&mut self, _params: GuardianParams) -> ScriptHostResult<i32> {
        (**self).guardian(_params)
    }
    fn map_warp(&mut self, _params: MapWarpParams) -> ScriptHostResult<i32> {
        (**self).map_warp(_params)
    }
    fn woe_timer(&mut self, _params: WoeTimerParams) -> ScriptHostResult<i32> {
        (**self).woe_timer(_params)
    }

    // Quest / Achievement / Navigation / Mail / VIP
    fn complete_quest(&mut self, _params: CompleteQuestParams) -> ScriptHostResult<i32> {
        (**self).complete_quest(_params)
    }
    fn achievement_complete(&mut self, _params: AchievementCompleteParams) -> ScriptHostResult<i32> {
        (**self).achievement_complete(_params)
    }
    fn achievement_exists(&mut self, _params: AchievementExistsParams) -> ScriptHostResult<i32> {
        (**self).achievement_exists(_params)
    }
    fn navigate_to(&mut self, _params: NavigateToParams) -> ScriptHostResult<i32> {
        (**self).navigate_to(_params)
    }
    fn open_quest_ui(&mut self, _params: OpenQuestUIParams) -> ScriptHostResult<i32> {
        (**self).open_quest_ui(_params)
    }
    fn open_stylist(&mut self, _params: OpenStylistParams) -> ScriptHostResult<i32> {
        (**self).open_stylist(_params)
    }
    fn read_book(&mut self, _params: ReadBookParams) -> ScriptHostResult<i32> {
        (**self).read_book(_params)
    }
    fn save_point(&mut self, _params: SavePointParams) -> ScriptHostResult<i32> {
        (**self).save_point(_params)
    }
    fn waiting_room_to_bg(&mut self, _params: WaitingRoomToBgParams) -> ScriptHostResult<i32> {
        (**self).waiting_room_to_bg(_params)
    }
    fn vip_status(&mut self, _params: VipStatusParams) -> ScriptHostResult<i32> {
        (**self).vip_status(_params)
    }
    fn class_change(&mut self, _params: ClassChangeParams) -> ScriptHostResult<i32> {
        (**self).class_change(_params)
    }

    // Arrays / Math / Status / Skill / Equip / Pet / Homun / Merc / Elemental
    fn cloak_off_npc(&mut self, _params: CloakOffNpcParams) -> ScriptHostResult<i32> {
        (**self).cloak_off_npc(_params)
    }
    fn cloak_off_npc_self(&mut self, _params: CloakOffNpcSelfParams) -> ScriptHostResult<i32> {
        (**self).cloak_off_npc_self(_params)
    }
    fn cloak_on_npc(&mut self, _params: CloakOnNpcParams) -> ScriptHostResult<i32> {
        (**self).cloak_on_npc(_params)
    }
    fn cloak_on_npc_self(&mut self, _params: CloakOnNpcSelfParams) -> ScriptHostResult<i32> {
        (**self).cloak_on_npc_self(_params)
    }
    fn consume_item(&mut self, _params: ConsumeItemParams) -> ScriptHostResult<i32> {
        (**self).consume_item(_params)
    }
    fn del_wall(&mut self, _params: DelWallParams) -> ScriptHostResult<i32> {
        (**self).del_wall(_params)
    }
    fn divorce(&mut self, _params: DivorceParams) -> ScriptHostResult<i32> {
        (**self).divorce(_params)
    }
    fn eldi_castes_dp(&mut self, _params: EldiCastesDpParams) -> ScriptHostResult<i32> {
        (**self).eldi_castes_dp(_params)
    }
    fn equip_check(&mut self, _params: EquipCheckParams) -> ScriptHostResult<i32> {
        (**self).equip_check(_params)
    }
    fn kick_mob(&mut self, _params: KickMobParams) -> ScriptHostResult<i32> {
        (**self).kick_mob(_params)
    }
    fn mercenary_get_faith(&mut self, _params: MercenaryGetFaithParams) -> ScriptHostResult<i32> {
        (**self).mercenary_get_faith(_params)
    }
    fn move_npc(&mut self, _params: MoveNpcParams) -> ScriptHostResult<i32> {
        (**self).move_npc(_params)
    }
    fn npc_skill(&mut self, _params: NpcSkillParams) -> ScriptHostResult<i32> {
        (**self).npc_skill(_params)
    }
    fn play_bgm(&mut self, _params: PlayBgmParams) -> ScriptHostResult<i32> {
        (**self).play_bgm(_params)
    }
    fn play_bgm_all(&mut self, _params: PlayBgmAllParams) -> ScriptHostResult<i32> {
        (**self).play_bgm_all(_params)
    }
    fn player_attached(&mut self, _params: PlayerAttachedParams) -> ScriptHostResult<i32> {
        (**self).player_attached(_params)
    }
    fn progressbar_ui(&mut self, _params: ProgressbarUiParams) -> ScriptHostResult<i32> {
        (**self).progressbar_ui(_params)
    }
    fn progressbar_npc(&mut self, _params: ProgressbarNpcParams) -> ScriptHostResult<i32> {
        (**self).progressbar_npc(_params)
    }
    fn push_pc(&mut self, _params: PushPcParams) -> ScriptHostResult<i32> {
        (**self).push_pc(_params)
    }
    fn remove_special_effect(&mut self, _params: RemoveSpecialEffectParams) -> ScriptHostResult<i32> {
        (**self).remove_special_effect(_params)
    }
    fn reset_level(&mut self, _params: ResetLevelParams) -> ScriptHostResult<i32> {
        (**self).reset_level(_params)
    }
    fn reset_skill(&mut self, _params: ResetSkillParams) -> ScriptHostResult<i32> {
        (**self).reset_skill(_params)
    }
    fn reset_status(&mut self, _params: ResetStatusParams) -> ScriptHostResult<i32> {
        (**self).reset_status(_params)
    }
    fn rm(&mut self, _params: RmParams) -> ScriptHostResult<i32> {
        (**self).rm(_params)
    }
    fn set_cell(&mut self, _params: SetCellParams) -> ScriptHostResult<i32> {
        (**self).set_cell(_params)
    }
    fn set_item_script(&mut self, _params: SetItemScriptParams) -> ScriptHostResult<i32> {
        (**self).set_item_script(_params)
    }
    fn set_npc_display(&mut self, _params: SetNpcDisplayParams) -> ScriptHostResult<i32> {
        (**self).set_npc_display(_params)
    }
    fn set_unit_title(&mut self, _params: SetUnitTitleParams) -> ScriptHostResult<i32> {
        (**self).set_unit_title(_params)
    }
    fn set_wall(&mut self, _params: SetWallParams) -> ScriptHostResult<i32> {
        (**self).set_wall(_params)
    }
    fn sound_effect(&mut self, _params: SoundEffectParams) -> ScriptHostResult<i32> {
        (**self).sound_effect(_params)
    }
    fn sound_effect_all(&mut self, _params: SoundEffectAllParams) -> ScriptHostResult<i32> {
        (**self).sound_effect_all(_params)
    }
    fn str_npc_info(&mut self, _params: StrNpcInfoParams) -> ScriptHostResult<i32> {
        (**self).str_npc_info(_params)
    }
    fn transform(&mut self, _params: TransformParams) -> ScriptHostResult<i32> {
        (**self).transform(_params)
    }
    fn unit_exists(&mut self, _params: UnitExistsParams) -> ScriptHostResult<i32> {
        (**self).unit_exists(_params)
    }
    fn unload_npc(&mut self, _params: UnloadNpcParams) -> ScriptHostResult<i32> {
        (**self).unload_npc(_params)
    }
    fn viewpoint(&mut self, _params: ViewpointParams) -> ScriptHostResult<i32> {
        (**self).viewpoint(_params)
    }
    fn disable_waiting_room_event(&mut self, _params: DisableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        (**self).disable_waiting_room_event(_params)
    }
    fn enable_waiting_room_event(&mut self, _params: EnableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        (**self).enable_waiting_room_event(_params)
    }
    fn set_riding(&mut self, _riding: i32) -> ScriptHostResult<()> {
        (**self).set_riding(_riding)
    }
    fn area_percent_heal(&mut self, _params: AreaPercentHealParams) -> ScriptHostResult<i32> {
        (**self).area_percent_heal(_params)
    }
    fn enchant_grade_ui(&mut self, _item_id: i32) -> ScriptHostResult<()> {
        (**self).enchant_grade_ui(_item_id)
    }
    fn guild_has_permission(&mut self, _guild_id: i32, _permission: i32) -> ScriptHostResult<bool> {
        (**self).guild_has_permission(_guild_id, _permission)
    }
    fn instance_check_party(&mut self, _instance_id: i32) -> ScriptHostResult<bool> {
        (**self).instance_check_party(_instance_id)
    }
    fn instance_live_info(&mut self, _instance_id: i32) -> ScriptHostResult<String> {
        (**self).instance_live_info(_instance_id)
    }
    fn marriage(&mut self, _cid: u32) -> ScriptHostResult<i32> {
        (**self).marriage(_cid)
    }
    fn get_guild_name(&mut self, _guild_id: i32) -> ScriptHostResult<String> {
        (**self).get_guild_name(_guild_id)
    }
    fn map_respawn_guild_id(&mut self, _guild_id: i32) -> ScriptHostResult<i32> {
        (**self).map_respawn_guild_id(_guild_id)
    }
}
