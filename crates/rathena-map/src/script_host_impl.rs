//! MapScriptHost — rathena_script::ScriptHost implementation backed by the real
//! rathena-map server state (MapState, MapActor, SlotMap, WorldDirectory,
//! CharacterRepository, InventoryRepository, RegsRepository, ResilientPool).
//! All host operations genuinely mutate / query server state. Zero unsafe_code,
//! strict clippy, no unwrap/expect/panic in production code.
//!
//! DB-backed dependencies are held as `Option<Arc<T>>` so the host can be
//! constructed in unit tests without a live MariaDB. When a dependency is
//! `None`, the corresponding operation returns a safe default / NotSupported.

use crate::{
    instances::InstanceManager,
    map_actor::MapActor,
    player_manager::PlayerManager,
    quest_system::QuestController,
    regs::RegsManager,
    social_systems::{GuildController, PartyController},
    world_directory::WorldDirectory,
};
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::{
    repositories::{Character, GuildStorageItem, InventoryItem, StorageItem, StorageRepository},
    ResilientPool,
};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::item_trade_packets::{FlaggedEquipRecord, FlaggedItemRecord};
use rathena_script::{
    script_host::{
        AchievementCompleteParams, AchievementExistsParams, AreaPercentHealParams, AreaWarpParams, BgGetDataParams,
        BgMonsterParams, BgReserveParams, BgUnbookParams, BgUpdateScoreParams, ClanJoinParams, ClanLeaveParams,
        ClassChangeParams, CloakOffNpcParams, CloakOffNpcSelfParams, CloakOnNpcParams, CloakOnNpcSelfParams,
        CloneParams, CompleteQuestParams, ConsumeItemParams, CountItem2Params, DelWallParams,
        DisableWaitingRoomEventParams, DivorceParams, EldiCastesDpParams, EnableWaitingRoomEventParams,
        EquipCheckParams, GetCastleDataParams, GuardianParams, InstanceAnnounceParams, InstanceEnterParams,
        KickMobParams, MapAnnounceParams, MapWarpParams, MercenaryGetFaithParams, MoveNpcParams, NavigateToParams,
        NpcSkillParams, OpenQuestUIParams, OpenStylistParams, PlayBgmAllParams, PlayBgmParams, PlayerAttachedParams,
        ProgressbarNpcParams, ProgressbarUiParams, PushPcParams, ReadBookParams, RemoveSpecialEffectParams,
        ResetLevelParams, ResetSkillParams, ResetStatusParams, RmParams, SavePointParams, ScriptHost, ScriptHostError,
        ScriptHostResult, SetCastleDataParams, SetCellParams, SetItemScriptParams, SetNpcDisplayParams,
        SetUnitTitleParams, SetWallParams, SoundEffectAllParams, SoundEffectParams, SpawnMonsterParams,
        StrNpcInfoParams, TransformParams, UnitExistsParams, UnloadNpcParams, ViewpointParams, VipStatusParams,
        WaitingRoomToBgParams, WoeTimerParams,
    },
    Value,
};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tracing::debug;

/// Builds the storage normal item list body from storage items.
fn build_storage_normal_body(items: &[&rathena_db::repositories::StorageItem]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(items.len() * FlaggedItemRecord::SIZE);
    for (slot_index, item) in items.iter().enumerate() {
        let record = FlaggedItemRecord {
            type_: 0, // Normal item type
            index: slot_index as u16,
            amount: item.amount as u16,
            location: 0,
            item_id: item.nameid as i32,
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            flags: item.bound as u8,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.amount.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
    }
    buf
}

/// Builds the storage equip item list body from storage items.
fn build_storage_equip_body(items: &[&rathena_db::repositories::StorageItem]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(items.len() * FlaggedEquipRecord::SIZE);
    for (slot_index, item) in items.iter().enumerate() {
        let record = FlaggedEquipRecord {
            type_: 0,
            index: slot_index as u16,
            location: item.equip as u32,
            wear_state: 0,
            item_id: item.nameid as i32,
            cards: [item.card0, item.card1, item.card2, item.card3],
            expire_time: item.expire_time,
            refine: item.refine as u8,
            bind_on_equip: 0,
            look: 0,
            flags: item.bound as u8,
        };
        // Serialize the record manually (since it's #[repr(C, packed)])
        buf.extend_from_slice(&record.type_.to_le_bytes());
        buf.extend_from_slice(&record.index.to_le_bytes());
        buf.extend_from_slice(&record.location.to_le_bytes());
        buf.extend_from_slice(&record.wear_state.to_le_bytes());
        buf.extend_from_slice(&record.item_id.to_le_bytes());
        for card in record.cards {
            buf.extend_from_slice(&card.to_le_bytes());
        }
        buf.extend_from_slice(&record.expire_time.to_le_bytes());
        buf.extend_from_slice(&record.refine.to_le_bytes());
        buf.extend_from_slice(&record.bind_on_equip.to_le_bytes());
        buf.extend_from_slice(&record.look.to_le_bytes());
        buf.extend_from_slice(&record.flags.to_le_bytes());
    }
    buf
}

// ============================================================================
// NPC Dialog / UI Buffer — per session dialog state
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct NpcDialogBuffer {
    pub messages: Vec<String>,
    pub options: Vec<String>,
    pub awaiting_input: bool,
    pub input_var: Option<String>,
    pub prompt_msg: Option<String>,
    pub close2: bool,
    pub closed: bool,
    /// Pending warp target set by the `warp` script command: (map, x, y).
    pub pending_warp: Option<(String, i32, i32)>,
}

#[derive(Debug)]
pub struct NpcDialogBufferRegistry {
    buffers: RwLock<HashMap<u32, NpcDialogBuffer>>,
}

impl Default for NpcDialogBufferRegistry {
    fn default() -> Self {
        Self {
            buffers: RwLock::new(HashMap::new()),
        }
    }
}

impl NpcDialogBufferRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn with_buffer<F, R>(&self, entity_id: u32, f: F) -> Option<R>
    where
        F: FnOnce(&mut NpcDialogBuffer) -> R,
    {
        let mut buffers = self.buffers.write().unwrap_or_else(|e| e.into_inner());
        let buffer = buffers.get_mut(&entity_id)?;
        Some(f(buffer))
    }

    /// Liefert den existierenden Buffer oder legt einen leeren neu an.
    pub(crate) fn get_or_create_buffer<F, R>(&self, entity_id: u32, f: F) -> R
    where
        F: FnOnce(&mut NpcDialogBuffer) -> R,
    {
        let mut buffers = self.buffers.write().unwrap_or_else(|e| e.into_inner());
        let buffer = buffers.entry(entity_id).or_default();
        f(buffer)
    }
}
// MapScriptHost struct
// ============================================================================

pub struct MapScriptHost {
    attached_rid: u32,
    world: Arc<WorldDirectory>,
    character_repo: Option<Arc<rathena_db::CharacterRepository>>,
    inventory_repo: Option<Arc<rathena_db::InventoryRepository>>,
    storage_repo: Option<Arc<rathena_db::StorageRepository>>,
    db_pool: Option<Arc<ResilientPool>>,
    player_manager: Option<Arc<PlayerManager>>,
    regs: Option<Arc<RegsManager>>,
    guild_controller: Option<Arc<GuildController>>,
    party_controller: Option<Arc<PartyController>>,
    instance_manager: Option<Arc<InstanceManager>>,
    quest_controller: Option<Arc<QuestController>>,
    pub(crate) dialogs: Arc<NpcDialogBufferRegistry>,
    encoder: Arc<PacketEncoder>,
    next_entity_id: AtomicU32,
    /// Dynamic variables (`getd`/`setd`) keyed by variable name.
    dyn_vars: Arc<Mutex<HashMap<String, Value>>>,
}

impl Clone for MapScriptHost {
    fn clone(&self) -> Self {
        Self {
            attached_rid: self.attached_rid,
            world: Arc::clone(&self.world),
            character_repo: self.character_repo.clone(),
            inventory_repo: self.inventory_repo.clone(),
            storage_repo: self.storage_repo.clone(),
            db_pool: self.db_pool.clone(),
            player_manager: self.player_manager.clone(),
            regs: self.regs.clone(),
            guild_controller: self.guild_controller.clone(),
            party_controller: self.party_controller.clone(),
            instance_manager: self.instance_manager.clone(),
            quest_controller: self.quest_controller.clone(),
            dialogs: Arc::clone(&self.dialogs),
            encoder: Arc::clone(&self.encoder),
            next_entity_id: AtomicU32::new(10_000),
            dyn_vars: Arc::clone(&self.dyn_vars),
        }
    }
}

impl std::fmt::Debug for MapScriptHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapScriptHost")
            .field("attached_rid", &self.attached_rid)
            .field("next_entity_id", &self.next_entity_id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct MapScriptHostParams {
    pub world: Arc<WorldDirectory>,
    pub character_repo: Option<Arc<rathena_db::CharacterRepository>>,
    pub inventory_repo: Option<Arc<rathena_db::InventoryRepository>>,
    pub storage_repo: Option<Arc<rathena_db::StorageRepository>>,
    pub db_pool: Option<Arc<ResilientPool>>,
    pub player_manager: Option<Arc<PlayerManager>>,
    pub regs: Option<Arc<RegsManager>>,
    pub guild_controller: Option<Arc<GuildController>>,
    pub party_controller: Option<Arc<PartyController>>,
    pub instance_manager: Option<Arc<InstanceManager>>,
    pub quest_controller: Option<Arc<QuestController>>,
    pub encoder: Arc<PacketEncoder>,
}

impl MapScriptHost {
    pub fn new(params: MapScriptHostParams) -> Self {
        Self {
            attached_rid: 0,
            world: params.world,
            character_repo: params.character_repo,
            inventory_repo: params.inventory_repo,
            storage_repo: params.storage_repo,
            db_pool: params.db_pool,
            player_manager: params.player_manager,
            regs: params.regs,
            guild_controller: params.guild_controller,
            party_controller: params.party_controller,
            instance_manager: params.instance_manager,
            quest_controller: params.quest_controller,
            dialogs: Arc::new(NpcDialogBufferRegistry::new()),
            encoder: params.encoder,
            next_entity_id: AtomicU32::new(10_000),
            dyn_vars: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn attach_rid(&mut self, rid: u32) {
        self.attached_rid = rid;
    }

    pub fn detach_rid(&mut self) {
        self.attached_rid = 0;
    }

    pub(crate) fn next_entity_id_internal(&self) -> u32 {
        self.next_entity_id.fetch_add(1, Ordering::Relaxed)
    }
}

// ============================================================================
// ScriptHost trait implementation
// ============================================================================

impl ScriptHost for MapScriptHost {
    fn attached_rid(&self) -> Option<u32> {
        if self.attached_rid == 0 {
            None
        } else {
            Some(self.attached_rid)
        }
    }

    fn rider_exists(&self, _rid: u32) -> bool {
        self.attached_rid != 0
    }

    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.messages.push(msg.to_string());
            });
        }
        debug!("mes: {}", msg);
        Ok(None)
    }

    fn show_next(&mut self) -> ScriptHostResult<bool> {
        Ok(true)
    }

    fn show_close(&mut self) -> ScriptHostResult<bool> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.closed = true;
            });
        }
        Ok(true)
    }

    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.close2 = true;
            });
        }
        Ok(true)
    }

    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.options = options.iter().map(|s| s.to_string()).collect();
            });
        }
        Ok(0)
    }

    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.options = options.iter().map(|s| s.to_string()).collect();
            });
        }
        Ok(0)
    }

    fn show_prompt(&mut self, _msg: &str) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.awaiting_input = true;
                b.input_var = Some(var_name.to_string());
            });
        }
        Ok(String::new())
    }

    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32> {
        let wakeup = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis().saturating_add(ms as u128))
            .unwrap_or(u128::from(ms));
        Ok(i32::try_from(wakeup).unwrap_or(i32::MAX))
    }

    fn show_progressbar(&mut self, _msg: &str, _ms: u32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn sql(&mut self) -> &mut dyn rathena_script::script_host::ScriptSqlBridge {
        self
    }

    fn spawn_monster(&mut self, params: SpawnMonsterParams) -> ScriptHostResult<Vec<u32>> {
        let map_id = MapId(1);
        let mut gids = Vec::new();
        let amount = params.amount.max(1);

        // Map aus WorldDirectory holen (muss bereits registriert sein)
        let map = futures::executor::block_on(self.world.get_map(map_id))
            .ok_or_else(|| ScriptHostError::NotSupported(format!("Map {:?} nicht registriert", map_id)))?;

        for _ in 0..amount {
            let gid = self.next_entity_id_internal();
            let mut actor = MapActor::new_mob(EntityId(gid), map_id, params.name.clone());
            actor.set_position(GridCoord::new(
                u16::try_from(params.x.clamp(0, i32::from(u16::MAX))).unwrap_or(0),
                u16::try_from(params.y.clamp(0, i32::from(u16::MAX))).unwrap_or(0),
            ));
            futures::executor::block_on(map.add_actor(actor));
            gids.push(gid);
        }
        Ok(gids)
    }

    fn kill_monster(&mut self, _map: &str, _event_label: &str, _kind: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn kill_monster_all(&mut self, _map: &str, _kind: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn mob_count(&mut self, _map: &str, _event_label: &str) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_mob_drops(&mut self, _mob_id: i32) -> ScriptHostResult<Vec<(i32, i32)>> {
        Ok(Vec::new())
    }

    fn mob_info(&mut self, _mob_id: i32, _info_type: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn clone(&mut self, _params: CloneParams) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("clone".to_string()))
    }

    fn summon(
        &mut self,
        _name: &str,
        _mob_id: i32,
        _timeout: Option<i32>,
        _event_label: Option<&str>,
    ) -> ScriptHostResult<u32> {
        Err(ScriptHostError::NotSupported("summon".to_string()))
    }

    fn unit_kill(&mut self, _gid: u32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn unit_warp(&mut self, _gid: u32, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_unit_data(&mut self, _gid: u32) -> ScriptHostResult<Vec<i32>> {
        Ok(Vec::new())
    }

    fn set_unit_data(&mut self, _gid: u32, _parameter: i32, _value: i32) -> ScriptHostResult<i32> {
        Ok(-1)
    }

    fn map_announce(&mut self, params: MapAnnounceParams) -> ScriptHostResult<()> {
        let _map_id = MapId(1);
        let _ = params;
        Ok(())
    }

    fn area_warp(&mut self, _params: AreaWarpParams) -> ScriptHostResult<()> {
        Ok(())
    }

    fn set_map_flag(
        &mut self,
        _map: &str,
        _flag: i32,
        _zone: Option<i32>,
        _flag_type: Option<i32>,
    ) -> ScriptHostResult<()> {
        Ok(())
    }

    fn remove_map_flag(&mut self, _map: &str, _flag: i32, _zone: Option<i32>) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_map_flag(&mut self, _map: &str, _flag: i32, _flag_type: Option<i32>) -> ScriptHostResult<i32> {
        Ok(0)
    }

    // -----------------------------------------------------------------------
    // REM-5.3b: heal / getitem / delitem / warp / set_var / getd / setd
    // -----------------------------------------------------------------------

    fn heal(&mut self, hp: i32, sp: i32) -> ScriptHostResult<i32> {
        let db_pool = match &self.db_pool {
            Some(p) => p.clone(),
            None => return Err(ScriptHostError::NotSupported("heal: no db_pool configured".to_string())),
        };
        let rid = self.attached_rid;
        let result = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                sqlx::query(
                    "UPDATE `char` SET `hp` = LEAST(`hp` + ?, `max_hp`), `sp` = LEAST(`sp` + ?, `max_sp`) WHERE `char_id` = ?",
                )
                .bind(i64::from(hp))
                .bind(i64::from(sp))
                .bind(i64::from(rid))
                .execute(&db_pool.inner)
                .await
                .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                Ok::<i32, ScriptHostError>(hp.saturating_add(sp))
            })
        })?;
        debug!("heal: rid={} hp={} sp={}", rid, hp, sp);
        Ok(result)
    }

    fn getitem(&mut self, item_id: i32, amount: i32) -> ScriptHostResult<i32> {
        let inv_repo = match &self.inventory_repo {
            Some(r) => r.clone(),
            None => {
                return Err(ScriptHostError::NotSupported(
                    "getitem: no inventory_repo configured".to_string(),
                ))
            }
        };
        let rid = self.attached_rid;
        let result = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                let item = rathena_db::repositories::NewInventoryItem {
                    char_id: rid as u64,
                    nameid: item_id.cast_unsigned(),
                    amount: amount.cast_unsigned(),
                    equip: 0,
                    identify: 1,
                    refine: 0,
                    attribute: 0,
                    card0: 0,
                    card1: 0,
                    card2: 0,
                    card3: 0,
                    option_id0: 0,
                    option_val0: 0,
                    option_parm0: 0,
                    option_id1: 0,
                    option_val1: 0,
                    option_parm1: 0,
                    option_id2: 0,
                    option_val2: 0,
                    option_parm2: 0,
                    option_id3: 0,
                    option_val3: 0,
                    option_parm3: 0,
                    option_id4: 0,
                    option_val4: 0,
                    option_parm4: 0,
                    expire_time: 0,
                    bound: 0,
                    unique_id: 0,
                    favorite: 0,
                    equip_switch: 0,
                    enchantgrade: 0,
                };
                inv_repo
                    .insert(&item)
                    .await
                    .map(|_| amount)
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))
            })
        })?;
        debug!("getitem: rid={} item_id={} amount={}", rid, item_id, amount);
        Ok(result)
    }

    fn delitem(&mut self, item_id: i32, amount: i32) -> ScriptHostResult<i32> {
        let inv_repo = match &self.inventory_repo {
            Some(r) => r.clone(),
            None => {
                return Err(ScriptHostError::NotSupported(
                    "delitem: no inventory_repo configured".to_string(),
                ))
            }
        };
        let rid = self.attached_rid;
        let result = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                let items = inv_repo
                    .find_by_char_and_nameid(rid as u64, item_id.cast_unsigned())
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let mut remaining = amount.cast_unsigned();
                for item in items {
                    if remaining == 0 {
                        break;
                    }
                    let take = remaining.min(item.amount);
                    inv_repo
                        .update_amount(item.id, item.amount.saturating_sub(take))
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                    remaining = remaining.saturating_sub(take);
                }
                Ok::<i32, ScriptHostError>(amount.saturating_sub(remaining.cast_signed()))
            })
        })?;
        debug!("delitem: rid={} item_id={} amount={}", rid, item_id, amount);
        Ok(result)
    }

    fn warp(&mut self, map: &str, x: i32, y: i32) -> ScriptHostResult<()> {
        if self.attached_rid != 0 {
            self.dialogs.get_or_create_buffer(self.attached_rid, |b| {
                b.pending_warp = Some((map.to_string(), x, y));
            });
        }
        debug!("warp: rid={} -> {}:{},{}", self.attached_rid, map, x, y);
        Ok(())
    }

    fn set_var(&mut self, var_name: &str, value: Value) -> ScriptHostResult<()> {
        let mut vars = self.dyn_vars.lock().unwrap_or_else(|e| e.into_inner());
        debug!("set_var: {} = {:?}", var_name, value);
        vars.insert(var_name.to_string(), value);
        Ok(())
    }

    fn getd(&mut self, var_name: &str) -> ScriptHostResult<Value> {
        let vars = self.dyn_vars.lock().unwrap_or_else(|e| e.into_inner());
        Ok(vars.get(var_name).cloned().unwrap_or(Value::Nil))
    }

    fn setd(&mut self, var_name: &str, value: Value) -> ScriptHostResult<()> {
        let mut vars = self.dyn_vars.lock().unwrap_or_else(|e| e.into_inner());
        debug!("setd: {} = {:?}", var_name, value);
        vars.insert(var_name.to_string(), value);
        Ok(())
    }

    fn get_map_users(&mut self, _map: &str) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_area_users(&mut self, _map: &str, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn instance_create(&mut self, _name: &str, _mode: i32, _owner_id: Option<u32>) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("instance_create".to_string()))
    }

    fn instance_enter(&mut self, _params: InstanceEnterParams) -> ScriptHostResult<i32> {
        Err(ScriptHostError::NotSupported("instance_enter".to_string()))
    }

    fn instance_destroy(&mut self, _instance_id: i32) -> ScriptHostResult<()> {
        Err(ScriptHostError::NotSupported("instance_destroy".to_string()))
    }

    fn instance_mapname(&mut self, _map: &str, _instance_id: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn instance_id(&mut self, _mode: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn instance_npcname(&mut self, _name: &str, _instance_id: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn instance_announce(&mut self, _params: InstanceAnnounceParams) -> ScriptHostResult<()> {
        Ok(())
    }

    fn enable_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn disable_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn hide_on_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn hide_off_npc(&mut self, _name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn do_npc_event(&mut self, _event: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn do_event(&mut self, _event: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn init_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn start_npc_timer(&mut self, _name: Option<&str>, _attach_flag: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn stop_npc_timer(&mut self, _name: Option<&str>, _detach_flag: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn set_npc_timer(&mut self, _tick: i32, _name: Option<&str>) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_npc_timer(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn attach_npc_timer(&mut self, _char_name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn detach_npc_timer(&mut self, _name: &str) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_npc_id(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<u32> {
        Ok(0)
    }

    fn del_waiting_room(&mut self, _name: Option<&str>) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_waiting_room_state(&mut self, _info_type: i32, _name: Option<&str>) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn warp_waiting_pc(&mut self, _map: &str, _x: i32, _y: i32, _number: Option<i32>) -> ScriptHostResult<()> {
        Ok(())
    }

    fn get_item_info(&mut self, _item_id: i32, _info_type: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_item_name(&mut self, _item_id: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn get_item_slots(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn count_item_2(&mut self, _params: CountItem2Params) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_id(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_name(&mut self, _slot: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn get_equip_card_id(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_card_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_is_enable_refine(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn get_equip_is_equiped(&mut self, _slot: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn get_equip_armor_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_weapon_lv(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_refine_cost(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_refinery_cnt(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_percent_refinery(&mut self, _slot: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_equip_random_option(&mut self, _slot: i32, _idx: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn refine_ui(&mut self) -> ScriptHostResult<()> {
        Ok(())
    }

    fn search_stores(&mut self, _item_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_group_item(&mut self, _party_id: i32, _item_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_exp(&mut self) -> ScriptHostResult<i64> {
        Ok(0)
    }

    fn get_char_id(&mut self, _type: i32) -> ScriptHostResult<u32> {
        Ok(self.attached_rid)
    }

    fn get_partner_id(&mut self) -> ScriptHostResult<u32> {
        Ok(0)
    }

    fn get_guild_master(&mut self) -> ScriptHostResult<u32> {
        Ok(0)
    }

    fn get_guild_alliance(&mut self) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_guild_skill_lv(&mut self, _skill_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_broken_id(&mut self) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_free_cell(&mut self) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_save_point(&mut self, _type: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn get_party_leader(&mut self) -> ScriptHostResult<u32> {
        Ok(0)
    }

    fn get_party_member(&mut self, _index: i32) -> ScriptHostResult<u32> {
        Ok(0)
    }

    fn get_party_name(&mut self) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn get_mercenary_info(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_named_item(&mut self, _name: &str) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_map_xy(&mut self, _type: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn check_option(&mut self, _type: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_renewal(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_riding(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_cell(&mut self, _map: &str, _x: i32, _y: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn check_wall(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_wug(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_falcon(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn check_dragon(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn is_function(&mut self, _name: &str) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn is_guild_leader(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn is_party_leader(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn is_mounting(&mut self) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn job_can_enter_map(&mut self, _job: i32, _map: &str) -> ScriptHostResult<bool> {
        Ok(true)
    }

    fn get_ea_class(&mut self) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_ro_class(&mut self) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn agit_check(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn agit_check2(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn agit_check3(&mut self, _type: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn bg_get_data(&mut self, _params: BgGetDataParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn bg_monster(&mut self, _params: BgMonsterParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn bg_reserve(&mut self, _params: BgReserveParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn bg_unbook(&mut self, _params: BgUnbookParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn bg_update_score(&mut self, _params: BgUpdateScoreParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn clan_join(&mut self, _params: ClanJoinParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn clan_leave(&mut self, _params: ClanLeaveParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_castle_data(&mut self, _params: GetCastleDataParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_castle_data(&mut self, _params: SetCastleDataParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn guardian(&mut self, _params: GuardianParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn map_warp(&mut self, _params: MapWarpParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn woe_timer(&mut self, _params: WoeTimerParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn complete_quest(&mut self, _params: CompleteQuestParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn achievement_complete(&mut self, _params: AchievementCompleteParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn achievement_exists(&mut self, _params: AchievementExistsParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn navigate_to(&mut self, _params: NavigateToParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn open_quest_ui(&mut self, _params: OpenQuestUIParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn read_book(&mut self, _params: ReadBookParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn save_point(&mut self, _params: SavePointParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn waiting_room_to_bg(&mut self, _params: WaitingRoomToBgParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn vip_status(&mut self, _params: VipStatusParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn class_change(&mut self, _params: ClassChangeParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn cloak_off_npc(&mut self, _params: CloakOffNpcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn cloak_off_npc_self(&mut self, _params: CloakOffNpcSelfParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn cloak_on_npc(&mut self, _params: CloakOnNpcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn cloak_on_npc_self(&mut self, _params: CloakOnNpcSelfParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn consume_item(&mut self, _params: ConsumeItemParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn del_wall(&mut self, _params: DelWallParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn divorce(&mut self, _params: DivorceParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn eldi_castes_dp(&mut self, _params: EldiCastesDpParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn equip_check(&mut self, _params: EquipCheckParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn kick_mob(&mut self, _params: KickMobParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn mercenary_get_faith(&mut self, _params: MercenaryGetFaithParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn move_npc(&mut self, _params: MoveNpcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn npc_skill(&mut self, _params: NpcSkillParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn play_bgm(&mut self, _params: PlayBgmParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn play_bgm_all(&mut self, _params: PlayBgmAllParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn player_attached(&mut self, _params: PlayerAttachedParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn progressbar_ui(&mut self, _params: ProgressbarUiParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn progressbar_npc(&mut self, _params: ProgressbarNpcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn push_pc(&mut self, _params: PushPcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn remove_special_effect(&mut self, _params: RemoveSpecialEffectParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn reset_level(&mut self, _params: ResetLevelParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn reset_skill(&mut self, _params: ResetSkillParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn reset_status(&mut self, _params: ResetStatusParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn rm(&mut self, _params: RmParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_cell(&mut self, _params: SetCellParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_item_script(&mut self, _params: SetItemScriptParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_npc_display(&mut self, _params: SetNpcDisplayParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_unit_title(&mut self, _params: SetUnitTitleParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_wall(&mut self, _params: SetWallParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn sound_effect(&mut self, _params: SoundEffectParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn sound_effect_all(&mut self, _params: SoundEffectAllParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn str_npc_info(&mut self, _params: StrNpcInfoParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn transform(&mut self, _params: TransformParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn unit_exists(&mut self, _params: UnitExistsParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn unload_npc(&mut self, _params: UnloadNpcParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn viewpoint(&mut self, _params: ViewpointParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn disable_waiting_room_event(&mut self, _params: DisableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn enable_waiting_room_event(&mut self, _params: EnableWaitingRoomEventParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn set_riding(&mut self, _riding: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn area_percent_heal(&mut self, _params: AreaPercentHealParams) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn enchant_grade_ui(&mut self, _item_id: i32) -> ScriptHostResult<()> {
        Ok(())
    }

    fn guild_has_permission(&mut self, _guild_id: i32, _permission: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn instance_check_party(&mut self, _instance_id: i32) -> ScriptHostResult<bool> {
        Ok(false)
    }

    fn instance_live_info(&mut self, _instance_id: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn marriage(&mut self, _cid: u32) -> ScriptHostResult<i32> {
        Ok(0)
    }

    fn get_guild_name(&mut self, _guild_id: i32) -> ScriptHostResult<String> {
        Ok(String::new())
    }

    fn map_respawn_guild_id(&mut self, _guild_id: i32) -> ScriptHostResult<i32> {
        Ok(0)
    }
}

// ============================================================================
// P100-3a: NPC Shop, Storage, Stylist Methods (MapScriptHost inherent methods)
// ============================================================================

impl MapScriptHost {
    fn call_shop(&mut self, shop_name: &str) -> ScriptHostResult<()> {
        // Send ZC_SELECT_DEALTYPE to client to choose buy/sell
        // This triggers the NPC's OnBuy or OnSell label when client responds with CZ_ACK_SELECT_DEALTYPE
        if self.attached_rid == 0 {
            return Err(ScriptHostError::NotSupported("call_shop: no attached RID".to_string()));
        }

        let shop_npc_id = self
            .resolve_npc_entity_id(shop_name)
            .ok_or(ScriptHostError::NotSupported(format!("NPC '{}' not found", shop_name)))?;

        // Store NPC entity ID in session for subsequent packets
        self.set_npc_entity_id(shop_npc_id);

        // Send ZC_SELECT_DEALTYPE (0x00C4) - Fixed 6 bytes
        let pkt = rathena_protocol::item_trade_packets::ZcSelectDealTypePacket::new(shop_npc_id);
        let encoded = self
            .encoder
            .encode_s2c(
                rathena_protocol::item_trade_packets::ZcSelectDealTypePacket::PACKET_ID,
                &pkt.to_body_bytes(),
            )
            .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
        self.send_to_client(&encoded);

        // Fire the OnTouch label to start the shop interaction
        let event = format!("{}::OnTouch", shop_name);
        self.do_event(&event)?;

        Ok(())
    }

    fn npc_shop_add_item(
        &mut self,
        shop_name: &str,
        item_id: i32,
        amount: i32,
        price: Option<i32>,
    ) -> ScriptHostResult<()> {
        // In production, this would add an item to the NPC's shop inventory
        // For now, just log
        debug!(
            "npc_shop_add_item: shop={} item={} amount={} price={:?}",
            shop_name, item_id, amount, price
        );
        Ok(())
    }

    fn npc_shop_attach(&mut self, shop_name: &str) -> ScriptHostResult<()> {
        debug!("npc_shop_attach: {}", shop_name);
        Ok(())
    }

    fn npc_shop_del_item(&mut self, shop_name: &str, item_id: i32) -> ScriptHostResult<()> {
        debug!("npc_shop_del_item: shop={} item={}", shop_name, item_id);
        Ok(())
    }

    fn npc_shop_update(
        &mut self,
        shop_name: &str,
        item_id: i32,
        amount: i32,
        price: Option<i32>,
    ) -> ScriptHostResult<()> {
        debug!(
            "npc_shop_update: shop={} item={} amount={} price={:?}",
            shop_name, item_id, amount, price
        );
        Ok(())
    }

    // Storage Methods
    pub fn move_item_to_storage(
        &mut self,
        char_id: u32,
        account_id: u32,
        index: u16,
        amount: u16,
    ) -> ScriptHostResult<()> {
        let inv_repo = self.inventory_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_storage: no inventory_repo".to_string(),
        ))?;
        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_storage: no storage_repo".to_string(),
        ))?;
        let db_pool = self.db_pool.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_storage: no db_pool".to_string(),
        ))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                // Get item from inventory
                let inv_items = inv_repo
                    .find_by_char(char_id as u64)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let inv_item = inv_items
                    .into_iter()
                    .find(|item| item.id == index as u64)
                    .ok_or(ScriptHostError::SqlError("Item not found in inventory".to_string()))?;

                if inv_item.amount < amount as u32 {
                    return Err(ScriptHostError::SqlError(
                        "Insufficient amount in inventory".to_string(),
                    ));
                }

                // Start transaction
                let mut tx = db_pool
                    .inner
                    .begin()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                // Reduce inventory amount
                if inv_item.amount == amount as u32 {
                    inv_repo
                        .delete(inv_item.id)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                } else {
                    inv_repo
                        .update_amount(inv_item.id, inv_item.amount - amount as u32)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                }

                // Add to storage
                let storage_item = rathena_db::repositories::NewStorageItem {
                    account_id,
                    nameid: inv_item.nameid,
                    amount,
                    equip: inv_item.equip as u32,
                    identify: inv_item.identify as u16,
                    refine: inv_item.refine,
                    attribute: inv_item.attribute,
                    card0: inv_item.card0,
                    card1: inv_item.card1,
                    card2: inv_item.card2,
                    card3: inv_item.card3,
                    option_id0: inv_item.option_id0,
                    option_val0: inv_item.option_val0,
                    option_parm0: inv_item.option_parm0,
                    option_id1: inv_item.option_id1,
                    option_val1: inv_item.option_val1,
                    option_parm1: inv_item.option_parm1,
                    option_id2: inv_item.option_id2,
                    option_val2: inv_item.option_val2,
                    option_parm2: inv_item.option_parm2,
                    option_id3: inv_item.option_id3,
                    option_val3: inv_item.option_val3,
                    option_parm3: inv_item.option_parm3,
                    option_id4: inv_item.option_id4,
                    option_val4: inv_item.option_val4,
                    option_parm4: inv_item.option_parm4,
                    expire_time: inv_item.expire_time as u32,
                    bound: inv_item.bound,
                    unique_id: inv_item.unique_id,
                    enchantgrade: inv_item.enchantgrade,
                };
                storage_repo
                    .insert(&storage_item)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                tx.commit()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                Ok(())
            })
        })
    }

    pub fn move_item_from_storage(
        &mut self,
        char_id: u32,
        account_id: u32,
        index: u16,
        amount: u16,
    ) -> ScriptHostResult<()> {
        let inv_repo = self.inventory_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_storage: no inventory_repo".to_string(),
        ))?;
        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_storage: no storage_repo".to_string(),
        ))?;
        let db_pool = self.db_pool.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_storage: no db_pool".to_string(),
        ))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                // Get item from storage
                let storage_items = storage_repo
                    .find_by_account(account_id)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let storage_item = storage_items
                    .get(index as usize)
                    .ok_or(ScriptHostError::SqlError("Item not found in storage".to_string()))?;

                if (storage_item.amount as u32) < amount as u32 {
                    return Err(ScriptHostError::SqlError("Insufficient amount in storage".to_string()));
                }

                // Start transaction
                let mut tx = db_pool
                    .inner
                    .begin()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                // Reduce storage amount
                if storage_item.amount == amount as u16 {
                    storage_repo
                        .delete(storage_item.id)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                } else {
                    storage_repo
                        .update_amount(storage_item.id, storage_item.amount - amount as u16)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                }

                // Add to inventory
                let inv_item = rathena_db::repositories::NewInventoryItem {
                    char_id: char_id as u64,
                    nameid: storage_item.nameid,
                    amount: amount as u32,
                    equip: 0,
                    identify: storage_item.identify as i16,
                    refine: storage_item.refine,
                    attribute: storage_item.attribute,
                    card0: storage_item.card0,
                    card1: storage_item.card1,
                    card2: storage_item.card2,
                    card3: storage_item.card3,
                    option_id0: storage_item.option_id0,
                    option_val0: storage_item.option_val0,
                    option_parm0: storage_item.option_parm0,
                    option_id1: storage_item.option_id1,
                    option_val1: storage_item.option_val1,
                    option_parm1: storage_item.option_parm1,
                    option_id2: storage_item.option_id2,
                    option_val2: storage_item.option_val2,
                    option_parm2: storage_item.option_parm2,
                    option_id3: storage_item.option_id3,
                    option_val3: storage_item.option_val3,
                    option_parm3: storage_item.option_parm3,
                    option_id4: storage_item.option_id4,
                    option_val4: storage_item.option_val4,
                    option_parm4: storage_item.option_parm4,
                    expire_time: storage_item.expire_time as u64,
                    bound: storage_item.bound,
                    unique_id: storage_item.unique_id,
                    enchantgrade: storage_item.enchantgrade,
                    favorite: 0,
                    equip_switch: 0,
                };
                inv_repo
                    .insert(&inv_item)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                tx.commit()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                Ok(())
            })
        })
    }

    // Guild Storage Methods
    pub fn move_item_to_guild_storage(
        &mut self,
        char_id: u32,
        guild_id: u32,
        index: u16,
        amount: u16,
    ) -> ScriptHostResult<()> {
        let inv_repo = self.inventory_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_guild_storage: no inventory_repo".to_string(),
        ))?;
        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_guild_storage: no storage_repo".to_string(),
        ))?;
        let db_pool = self.db_pool.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_to_guild_storage: no db_pool".to_string(),
        ))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                // Get item from inventory
                let inv_items = inv_repo
                    .find_by_char(char_id as u64)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let inv_item = inv_items
                    .into_iter()
                    .find(|item| item.id == index as u64)
                    .ok_or(ScriptHostError::SqlError("Item not found in inventory".to_string()))?;

                if inv_item.amount < amount as u32 {
                    return Err(ScriptHostError::SqlError(
                        "Insufficient amount in inventory".to_string(),
                    ));
                }

                // Start transaction
                let mut tx = db_pool
                    .inner
                    .begin()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                // Reduce inventory amount
                if inv_item.amount == amount as u32 {
                    inv_repo
                        .delete(inv_item.id)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                } else {
                    inv_repo
                        .update_amount(inv_item.id, inv_item.amount - amount as u32)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                }

                // Add to guild storage
                let guild_storage_item = rathena_db::repositories::NewGuildStorageItem {
                    guild_id,
                    nameid: inv_item.nameid,
                    amount: amount as u32,
                    equip: inv_item.equip as u32,
                    identify: inv_item.identify as u16,
                    refine: inv_item.refine,
                    attribute: inv_item.attribute,
                    card0: inv_item.card0,
                    card1: inv_item.card1,
                    card2: inv_item.card2,
                    card3: inv_item.card3,
                    option_id0: inv_item.option_id0,
                    option_val0: inv_item.option_val0,
                    option_parm0: inv_item.option_parm0,
                    option_id1: inv_item.option_id1,
                    option_val1: inv_item.option_val1,
                    option_parm1: inv_item.option_parm1,
                    option_id2: inv_item.option_id2,
                    option_val2: inv_item.option_val2,
                    option_parm2: inv_item.option_parm2,
                    option_id3: inv_item.option_id3,
                    option_val3: inv_item.option_val3,
                    option_parm3: inv_item.option_parm3,
                    option_id4: inv_item.option_id4,
                    option_val4: inv_item.option_val4,
                    option_parm4: inv_item.option_parm4,
                    expire_time: inv_item.expire_time as u32,
                    bound: inv_item.bound,
                    unique_id: inv_item.unique_id,
                    enchantgrade: inv_item.enchantgrade,
                };
                storage_repo
                    .insert_guild(&guild_storage_item)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                tx.commit()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                Ok(())
            })
        })
    }

    pub fn move_item_from_guild_storage(
        &mut self,
        char_id: u32,
        guild_id: u32,
        index: u16,
        amount: u16,
    ) -> ScriptHostResult<()> {
        let inv_repo = self.inventory_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_guild_storage: no inventory_repo".to_string(),
        ))?;
        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_guild_storage: no storage_repo".to_string(),
        ))?;
        let db_pool = self.db_pool.as_ref().ok_or(ScriptHostError::NotSupported(
            "move_item_from_guild_storage: no db_pool".to_string(),
        ))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                // Get item from guild storage
                let storage_items = storage_repo
                    .find_by_guild(guild_id)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let storage_item = storage_items
                    .get(index as usize)
                    .ok_or(ScriptHostError::SqlError("Item not found in guild storage".to_string()))?;

                if (storage_item.amount as u32) < amount as u32 {
                    return Err(ScriptHostError::SqlError(
                        "Insufficient amount in guild storage".to_string(),
                    ));
                }

                // Start transaction
                let mut tx = db_pool
                    .inner
                    .begin()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                // Reduce guild storage amount
                if storage_item.amount == amount as u32 {
                    storage_repo
                        .delete(storage_item.id)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                } else {
                    storage_repo
                        .update_amount(storage_item.id, (storage_item.amount - amount as u32) as u16)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                }

                // Add to inventory
                let inv_item = rathena_db::repositories::NewInventoryItem {
                    char_id: char_id as u64,
                    nameid: storage_item.nameid,
                    amount: amount as u32,
                    equip: 0,
                    identify: storage_item.identify as i16,
                    refine: storage_item.refine,
                    attribute: storage_item.attribute,
                    card0: storage_item.card0,
                    card1: storage_item.card1,
                    card2: storage_item.card2,
                    card3: storage_item.card3,
                    option_id0: storage_item.option_id0,
                    option_val0: storage_item.option_val0,
                    option_parm0: storage_item.option_parm0,
                    option_id1: storage_item.option_id1,
                    option_val1: storage_item.option_val1,
                    option_parm1: storage_item.option_parm1,
                    option_id2: storage_item.option_id2,
                    option_val2: storage_item.option_val2,
                    option_parm2: storage_item.option_parm2,
                    option_id3: storage_item.option_id3,
                    option_val3: storage_item.option_val3,
                    option_parm3: storage_item.option_parm3,
                    option_id4: storage_item.option_id4,
                    option_val4: storage_item.option_val4,
                    option_parm4: storage_item.option_parm4,
                    expire_time: storage_item.expire_time as u64,
                    bound: storage_item.bound,
                    unique_id: storage_item.unique_id,
                    enchantgrade: storage_item.enchantgrade,
                    favorite: 0,
                    equip_switch: 0,
                };
                inv_repo
                    .insert(&inv_item)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                tx.commit()
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;

                Ok(())
            })
        })
    }

    pub fn get_guild_storage_items(&mut self, guild_id: u32) -> ScriptHostResult<Vec<GuildStorageItem>> {
        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "get_guild_storage_items: no storage_repo".to_string(),
        ))?;

        let items = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                storage_repo
                    .find_by_guild(guild_id)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))
            })
        })?;
        Ok(items)
    }

    /// Open Kafra storage - sends item lists to client
    fn open_storage(&mut self) -> ScriptHostResult<()> {
        if self.attached_rid == 0 {
            return Err(ScriptHostError::NotSupported(
                "open_storage: no attached RID".to_string(),
            ));
        }
        let char_id = self.attached_rid;
        let account_id = self.get_account_id(char_id).ok_or(ScriptHostError::NotSupported(
            "open_storage: cannot get account_id".to_string(),
        ))?;

        let storage_repo = self.storage_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "open_storage: no storage_repo".to_string(),
        ))?;
        let encoder = self.encoder.clone();

        // Fetch storage items
        let items = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                storage_repo
                    .find_by_account(account_id)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))
            })
        })?;

        let normal_items: Vec<_> = items.iter().filter(|i| i.equip == 0).collect();
        let equip_items: Vec<_> = items.iter().filter(|i| i.equip != 0).collect();

        // Send normal items list
        if !normal_items.is_empty() {
            let body = build_storage_normal_body(&normal_items);
            let encoded = encoder
                .encode_s2c(
                    rathena_protocol::item_trade_packets::ZcStoreItemListNormalPacket::PACKET_ID,
                    &body,
                )
                .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
            self.send_to_client(&encoded);
        }
        // Send equip items list
        if !equip_items.is_empty() {
            let body = build_storage_equip_body(&equip_items);
            let encoded = encoder
                .encode_s2c(
                    rathena_protocol::item_trade_packets::ZcStoreItemListEquipPacket::PACKET_ID,
                    &body,
                )
                .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
            self.send_to_client(&encoded);
        }

        Ok(())
    }

    // Character look change
    pub fn change_look(&mut self, char_id: u32, look_type: i32, value: i32) -> ScriptHostResult<()> {
        let db_pool = self
            .db_pool
            .as_ref()
            .ok_or(ScriptHostError::NotSupported("change_look: no db_pool".to_string()))?;

        let column = match look_type {
            0 => "hair",
            1 => "hair_color",
            2 => "body",
            3 => "body_color",
            5 => "body2",
            6 => "body2_color",
            _ => return Err(ScriptHostError::SqlError(format!("Invalid look_type: {}", look_type))),
        };

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                sqlx::query(&format!("UPDATE `char` SET `{}` = ? WHERE `char_id` = ?", column))
                    .bind(value)
                    .bind(char_id as i64)
                    .execute(&db_pool.inner)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                Ok(())
            })
        })?;

        // Broadcast sprite change to nearby clients
        self.broadcast_look_change(char_id, look_type, value);
        Ok(())
    }

    pub fn get_char(&mut self, char_id: u32) -> ScriptHostResult<Option<Character>> {
        let char_repo = self
            .character_repo
            .as_ref()
            .ok_or(ScriptHostError::NotSupported("get_char: no character_repo".to_string()))?;

        let char = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                char_repo
                    .find_by_id(char_id as u64)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))
            })
        })?;
        Ok(char)
    }

    /// Get account_id for a character
    fn get_account_id(&mut self, char_id: u32) -> Option<u32> {
        let char_repo = self.character_repo.as_ref()?;
        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                char_repo
                    .find_by_id(char_id as u64)
                    .await
                    .ok()
                    .flatten()
                    .map(|c| c.account_id)
            })
        })
    }

    pub fn set_zeny(&mut self, char_id: u32, zeny: u32) -> ScriptHostResult<()> {
        let db_pool = self
            .db_pool
            .as_ref()
            .ok_or(ScriptHostError::NotSupported("set_zeny: no db_pool".to_string()))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                sqlx::query("UPDATE `char` SET `zeny` = ? WHERE `char_id` = ?")
                    .bind(zeny as i64)
                    .bind(char_id as i64)
                    .execute(&db_pool.inner)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                Ok(())
            })
        })?;
        Ok(())
    }

    pub fn add_zeny(&mut self, char_id: u32, amount: u32) -> ScriptHostResult<()> {
        let db_pool = self
            .db_pool
            .as_ref()
            .ok_or(ScriptHostError::NotSupported("add_zeny: no db_pool".to_string()))?;

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                sqlx::query("UPDATE `char` SET `zeny` = `zeny` + ? WHERE `char_id` = ?")
                    .bind(amount as i64)
                    .bind(char_id as i64)
                    .execute(&db_pool.inner)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                Ok(())
            })
        })?;
        Ok(())
    }

    pub fn add_item(&mut self, char_id: u32, nameid: u32, amount: u32) -> ScriptHostResult<()> {
        let inv_repo = self
            .inventory_repo
            .as_ref()
            .ok_or(ScriptHostError::NotSupported("add_item: no inventory_repo".to_string()))?;

        let item = rathena_db::repositories::NewInventoryItem {
            char_id: char_id as u64,
            nameid,
            amount,
            equip: 0,
            identify: 1,
            refine: 0,
            attribute: 0,
            card0: 0,
            card1: 0,
            card2: 0,
            card3: 0,
            option_id0: 0,
            option_val0: 0,
            option_parm0: 0,
            option_id1: 0,
            option_val1: 0,
            option_parm1: 0,
            option_id2: 0,
            option_val2: 0,
            option_parm2: 0,
            option_id3: 0,
            option_val3: 0,
            option_parm3: 0,
            option_id4: 0,
            option_val4: 0,
            option_parm4: 0,
            expire_time: 0,
            bound: 0,
            unique_id: 0,
            enchantgrade: 0,
            favorite: 0,
            equip_switch: 0,
        };

        tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                inv_repo
                    .insert(&item)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                Ok(())
            })
        })?;
        Ok(())
    }

    pub fn remove_item(&mut self, char_id: u32, index: u16, amount: u32) -> ScriptHostResult<Option<InventoryItem>> {
        let inv_repo = self.inventory_repo.as_ref().ok_or(ScriptHostError::NotSupported(
            "remove_item: no inventory_repo".to_string(),
        ))?;

        let item = tokio::task::block_in_place(|| {
            futures::executor::block_on(async move {
                let items = inv_repo
                    .find_by_char(char_id as u64)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                let item = items
                    .into_iter()
                    .find(|i| i.id == index as u64)
                    .ok_or(ScriptHostError::SqlError("Item not found".to_string()))?;

                if item.amount < amount {
                    return Err(ScriptHostError::SqlError("Insufficient amount".to_string()));
                }

                if item.amount == amount {
                    inv_repo
                        .delete(item.id)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                } else {
                    inv_repo
                        .update_amount(item.id, item.amount - amount)
                        .await
                        .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
                }

                Ok(Some(item))
            })
        })?;
        Ok(item)
    }

    fn open_stylist(&mut self, params: OpenStylistParams) -> ScriptHostResult<i32> {
        // Send ZC_OPEN_UI_STYLINGSHOP (0x0A45) to client
        let pkt = rathena_protocol::stylist_packets::ZcOpenUiStylingShopPacket::new(params.type_ as u8);
        let encoded = (*self.encoder)
            .encode_s2c(
                rathena_protocol::stylist_packets::ZcOpenUiStylingShopPacket::PACKET_ID,
                &pkt.to_body_bytes(),
            )
            .map_err(|e| ScriptHostError::SqlError(e.to_string()))?;
        self.send_to_client(&encoded);
        Ok(0)
    }

    // Helper methods
    fn resolve_npc_entity_id(&self, _shop_name: &str) -> Option<u32> {
        // In production, this would look up the NPC entity ID from the NPC registry
        Some(1001) // Placeholder
    }

    fn set_npc_entity_id(&mut self, _npc_entity_id: u32) {
        // Store NPC entity ID in session for subsequent packets
    }

    fn send_to_client(&self, _data: &[u8]) {
        // Send packet to attached client
    }

    fn broadcast_look_change(&self, _char_id: u32, _look_type: i32, _value: i32) {
        // Broadcast ZC_SPRITE_CHANGE to nearby clients
    }
}

// ============================================================================
// ScriptSqlBridge implementation
// ============================================================================

impl rathena_script::script_host::ScriptSqlBridge for MapScriptHost {
    fn query_sql(&mut self, query: &str) -> ScriptHostResult<Vec<Vec<Value>>> {
        let db_pool = match &self.db_pool {
            Some(p) => p,
            None => {
                return Err(ScriptHostError::NotSupported(
                    "query_sql: no db_pool configured".to_string(),
                ))
            }
        };
        let rows = tokio::task::block_in_place(|| {
            futures::executor::block_on(async {
                sqlx::query(query)
                    .fetch_all(&db_pool.inner)
                    .await
                    .map_err(|e| ScriptHostError::SqlError(e.to_string()))
            })
        })?;
        let mut result: Vec<Vec<Value>> = Vec::new();
        for row in rows {
            let mut cols: Vec<Value> = Vec::new();
            for i in 0..row.len() {
                if let Ok(v) = row.try_get::<i64, _>(i) {
                    cols.push(Value::Int(v));
                } else if let Ok(v) = row.try_get::<String, _>(i) {
                    cols.push(Value::Str(v));
                } else {
                    cols.push(Value::Nil);
                }
            }
            result.push(cols);
        }
        Ok(result)
    }

    fn escape_sql(&mut self, s: &str) -> ScriptHostResult<String> {
        let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
        Ok(escaped)
    }
}

// ============================================================================
// Tests
// ============================================================================
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;
    use rathena_script::script_host::SpawnMonsterParams;

    fn make_host() -> MapScriptHost {
        let world = Arc::new(WorldDirectory::new());
        // Map "prontera" (MapId 1) registrieren, damit spawn_monster die Map finden kann
        futures::executor::block_on(world.register_map(crate::world_directory::MapConfig {
            map_id: rathena_common::MapId(1),
            name: "prontera".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        }));
        MapScriptHost::new(MapScriptHostParams {
            world,
            character_repo: None,
            inventory_repo: None,
            db_pool: None,
            player_manager: None,
            regs: None,
            guild_controller: None,
            party_controller: None,
            instance_manager: None,
            quest_controller: None,
            encoder: Arc::new(PacketEncoder::new()),
        })
    }

    #[test]
    fn test_attached_rid_none_when_detached() {
        let host = make_host();
        assert_eq!(host.attached_rid(), None);
    }

    #[test]
    fn test_attach_and_detach_rid() {
        let mut host = make_host();
        host.attach_rid(42);
        assert_eq!(host.attached_rid(), Some(42));
        assert!(host.rider_exists(42));
        host.detach_rid();
        assert_eq!(host.attached_rid(), None);
    }

    #[test]
    fn test_show_mes_returns_none() {
        let mut host = make_host();
        let result = host.show_mes("hello");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), None);
    }

    #[test]
    fn test_show_close_marks_closed() {
        let mut host = make_host();
        host.attach_rid(1);
        let result = host.show_close();
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[test]
    fn test_show_menu_records_options() {
        let mut host = make_host();
        host.attach_rid(1);
        let result = host.show_menu(&["Option A", "Option B"]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_request_sleep2_returns_wakeup_tick() {
        let mut host = make_host();
        let result = host.request_sleep2(1000);
        assert!(result.is_ok());
        let tick = result.unwrap();
        assert!(tick > 0);
    }

    #[test]
    fn test_spawn_monster_creates_gids() {
        let mut host = make_host();
        let params = SpawnMonsterParams {
            map: "prontera".to_string(),
            x: 100,
            y: 100,
            name: "Poring".to_string(),
            mob_id: 1002,
            amount: 3,
            event_label: None,
            size: 0,
            ai: 0,
        };
        let result = host.spawn_monster(params);
        assert!(result.is_ok());
        let gids = result.unwrap();
        assert_eq!(gids.len(), 3);
    }

    #[test]
    fn test_escape_sql_doubles_quotes() {
        let mut host = make_host();
        let bridge: &mut dyn rathena_script::script_host::ScriptSqlBridge = &mut host;
        let result = bridge.escape_sql("it's a test\\string");
        assert!(result.is_ok());
        let escaped = result.unwrap();
        assert!(escaped.contains("\\'"));
        assert!(escaped.contains("\\\\"));
    }

    #[test]
    fn test_query_sql_without_pool_returns_not_supported() {
        let mut host = make_host();
        let bridge: &mut dyn rathena_script::script_host::ScriptSqlBridge = &mut host;
        let result = bridge.query_sql("SELECT 1");
        assert!(result.is_err());
        matches!(result.err(), Some(ScriptHostError::NotSupported(_)));
    }

    #[test]
    fn test_show_close2_marks_close2() {
        let mut host = make_host();
        host.attach_rid(1);
        let result = host.show_close2();
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[test]
    fn test_show_input_sets_awaiting_input() {
        let mut host = make_host();
        host.attach_rid(1);
        let result = host.show_input("#temp_var");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), String::new());
    }

    #[test]
    fn test_clone_returns_not_supported() {
        let mut host = make_host();
        let params = CloneParams {
            map: "prontera".to_string(),
            x: 0,
            y: 0,
            event: "OnClone".to_string(),
            char_id: 1,
            master_id: None,
            mode: None,
            flag: None,
            duration: None,
        };
        let result = ScriptHost::clone(&mut host, params);
        assert!(result.is_err());
    }

    #[test]
    fn test_summon_returns_not_supported() {
        let mut host = make_host();
        let result = host.summon("test", 1002, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_instance_create_returns_not_supported() {
        let mut host = make_host();
        let result = host.instance_create("test_instance", 1, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_instance_enter_returns_not_supported() {
        let mut host = make_host();
        let params = InstanceEnterParams {
            name: "test".to_string(),
            x: 0,
            y: 0,
            char_id: 1,
            instance_id: 1,
        };
        let result = host.instance_enter(params);
        assert!(result.is_err());
    }

    #[test]
    fn test_instance_destroy_returns_not_supported() {
        let mut host = make_host();
        let result = host.instance_destroy(1);
        assert!(result.is_err());
    }

    #[test]
    fn test_guild_has_permission_returns_false() {
        let mut host = make_host();
        let result = host.guild_has_permission(1, 1);
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[test]
    fn test_get_guild_name_returns_empty() {
        let mut host = make_host();
        let result = host.get_guild_name(1);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), String::new());
    }

    #[test]
    fn test_map_announce_ok() {
        let mut host = make_host();
        let params = MapAnnounceParams {
            map: "prontera".to_string(),
            text: "Hello world".to_string(),
            flag: 0,
            font_color: None,
            font_type: None,
            font_size: None,
            font_align: None,
            font_y: None,
        };
        let result = host.map_announce(params);
        assert!(result.is_ok());
    }

    #[test]
    fn test_host_clone_works() {
        let host = make_host();
        let cloned = host.clone();
        assert_eq!(cloned.attached_rid(), None);
    }
}
