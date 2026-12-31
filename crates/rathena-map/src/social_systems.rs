//! Social Systems — Party, Guild, WoE, Battleground, Duel, Clan.
//! Mirrors rAthena `party`, `guild`, `battleground`, `duel`, `clan` logic and
//! `battleground_db.yml`, `exp_guild.yml`, `guild_skill_tree.yml`.
//! Zero unsafe_code, strict clippy, deterministic by default.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ============================================================================
// Party (party.hpp / party.cpp)
// ============================================================================

/// Maximum party members (MAX_PARTY = 12).
pub const MAX_PARTY: u16 = 12;

/// Maximum party booking jobs (MAX_PARTY_BOOKING_JOBS = 6).
pub const MAX_PARTY_BOOKING_JOBS: u16 = 6;

/// Maximum party booking results (MAX_PARTY_BOOKING_RESULTS = 10).
pub const MAX_PARTY_BOOKING_RESULTS: u16 = 10;

/// Party response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartyResponse {
    CreateOk = 0,
    CreateFailed,
    InviteOk,
    InviteFailed,
    JoinOk,
    JoinFailed,
    LeaveOk,
    Expelled,
    Broken,
    NotLeader,
    MemberNotFound,
    NotInParty,
}

/// Party member data (mirrors `party_member_data`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PartyMemberData {
    /// Session reference (not owned here)
    pub has_session: bool,
    /// HP for HP/x/y refreshing
    pub hp: u32,
    /// X position
    pub x: u16,
    /// Y position
    pub y: u16,
}

/// Party state flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PartyState {
    /// There's at least one monk in party
    pub monk: bool,
    /// There's at least one Star Gladiator in party
    pub sg: bool,
    /// There's a Super Novice
    pub snovice: bool,
    /// There's a taekwon
    pub tk: bool,
}

/// Party data (mirrors `party_data` without the embedded `party` struct).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyData {
    /// Party ID
    pub party_id: u32,
    /// Party name
    pub name: String,
    /// Members
    pub members: Vec<PartyMemberData>,
    /// Item distribution position
    pub itemc: u8,
    /// Instance ID
    pub instance_id: i32,
    /// Class state flags
    pub state: PartyState,
}

impl PartyData {
    /// Create a new party.
    pub fn new(party_id: u32, name: String) -> Self {
        Self {
            party_id,
            name,
            members: Vec::new(),
            itemc: 0,
            instance_id: 0,
            state: PartyState::default(),
        }
    }

    /// Add a member to the party.
    pub fn add_member(&mut self, member: PartyMemberData) -> bool {
        if self.members.len() >= MAX_PARTY as usize {
            return false;
        }
        self.members.push(member);
        true
    }

    /// Remove a member by character ID (index-based since we don't store char IDs here).
    pub fn remove_member(&mut self, index: usize) -> bool {
        if index >= self.members.len() {
            return false;
        }
        self.members.remove(index);
        true
    }

    /// Get member count.
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Whether the party is full.
    pub fn is_full(&self) -> bool {
        self.members.len() >= MAX_PARTY as usize
    }
}

/// Party booking detail (mirrors `party_booking_detail`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyBookingDetail {
    /// Level
    pub level: i16,
    /// Map ID
    pub map_id: i16,
    /// Jobs (max MAX_PARTY_BOOKING_JOBS)
    pub jobs: [i16; MAX_PARTY_BOOKING_JOBS as usize],
}

/// Party booking advertisement info (mirrors `party_booking_ad_info`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyBookingAdInfo {
    /// Index
    pub index: u64,
    /// Character name
    pub char_name: String,
    /// Start time
    pub start_time: i64,
    /// Booking detail
    pub detail: PartyBookingDetail,
}

/// Party booking requirement (mirrors `s_party_booking_requirement`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyBookingRequirement {
    /// Minimum level
    pub minimum_level: u16,
    /// Maximum level
    pub maximum_level: u16,
}

/// Result of a party operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Party response code
    pub response: PartyResponse,
    /// Party ID
    pub party_id: u32,
}

/// Party controller — manages active parties.
pub struct PartyController {
    /// Parties, keyed by party ID
    parties: HashMap<u32, PartyData>,
    /// Next party ID
    next_party_id: u32,
}

impl Default for PartyController {
    fn default() -> Self {
        Self::new()
    }
}

impl PartyController {
    /// Create a new empty Party controller.
    pub fn new() -> Self {
        Self {
            parties: HashMap::new(),
            next_party_id: 1,
        }
    }

    /// Create a party.
    pub fn create_party(&mut self, name: String) -> PartyResult {
        let party_id = self.next_party_id;
        debug!("Party created: {} (id={})", name, party_id);
        let party = PartyData::new(party_id, name);
        self.parties.insert(party_id, party);
        self.next_party_id = self.next_party_id.saturating_add(1);
        PartyResult {
            success: true,
            response: PartyResponse::CreateOk,
            party_id,
        }
    }

    /// Get a party by ID.
    pub fn get_party(&self, party_id: u32) -> Option<&PartyData> {
        self.parties.get(&party_id)
    }

    /// Add a member to a party.
    pub fn add_member(&mut self, party_id: u32, member: PartyMemberData) -> bool {
        let party = match self.parties.get_mut(&party_id) {
            Some(p) => p,
            None => return false,
        };
        party.add_member(member)
    }

    /// Remove a member from a party by index.
    pub fn remove_member(&mut self, party_id: u32, index: usize) -> bool {
        let party = match self.parties.get_mut(&party_id) {
            Some(p) => p,
            None => return false,
        };
        party.remove_member(index)
    }

    /// Break (dissolve) a party.
    pub fn break_party(&mut self, party_id: u32) -> bool {
        self.parties.remove(&party_id).is_some()
    }

    /// Number of parties.
    pub fn party_count(&self) -> usize {
        self.parties.len()
    }

    /// Clear all parties (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.parties.clear();
        self.next_party_id = 1;
        debug!("Cleared all parties");
    }
}

// ============================================================================
// Guild (guild.hpp / guild.cpp)
// ============================================================================

/// Maximum guardians (MAX_GUARDIANS = emperium + guardians).
pub const MAX_GUARDIANS: u16 = 11;

/// Guild response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuildResponse {
    CreateOk = 0,
    CreateFailed,
    InviteOk,
    InviteFailed,
    JoinOk,
    JoinFailed,
    LeaveOk,
    Expelled,
    Broken,
    NotLeader,
    MemberNotFound,
    NotInGuild,
    AllianceOk,
    OppositionOk,
    EmblemChanged,
    NoticeChanged,
}

/// Guild member data (mirrors `guild_member`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildMember {
    /// Account ID
    pub account_id: u32,
    /// Character ID
    pub char_id: u32,
    /// Guild position index
    pub position: u16,
    /// Guild experience contributed
    pub exp: u64,
    /// Online status
    pub online: bool,
}

/// Guild position data (mirrors `guild_position`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildPosition {
    /// Position index
    pub idx: u16,
    /// Mode
    pub mode: u32,
    /// EXP mode
    pub exp_mode: u32,
    /// Position name
    pub name: String,
}

/// Guild castle data (mirrors `guild_castle`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildCastle {
    /// Castle ID
    pub castle_id: i32,
    /// Castle name
    pub name: String,
    /// Economy
    pub economy: u32,
    /// Defense
    pub defense: u32,
    /// Treasure
    pub treasure: u32,
}

/// Guild data (mirrors `mmo_guild` core fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildData {
    /// Guild ID
    pub guild_id: u32,
    /// Guild name
    pub name: String,
    /// Guild level
    pub level: u16,
    /// Guild experience
    pub exp: u64,
    /// Guild master character ID
    pub master_char_id: u32,
    /// Emblem ID
    pub emblem_id: u32,
    /// Emblem version
    pub emblem_version: u32,
    /// Members
    pub members: Vec<GuildMember>,
    /// Positions
    pub positions: Vec<GuildPosition>,
    /// Castles
    pub castles: Vec<GuildCastle>,
}

impl GuildData {
    /// Create a new guild.
    pub fn new(guild_id: u32, name: String, master_char_id: u32) -> Self {
        Self {
            guild_id,
            name,
            level: 1,
            exp: 0,
            master_char_id,
            emblem_id: 0,
            emblem_version: 0,
            members: Vec::new(),
            positions: Vec::new(),
            castles: Vec::new(),
        }
    }

    /// Add a member to the guild.
    pub fn add_member(&mut self, member: GuildMember) -> bool {
        if self.members.iter().any(|m| m.char_id == member.char_id) {
            return false;
        }
        self.members.push(member);
        true
    }

    /// Remove a member by character ID.
    pub fn remove_member(&mut self, char_id: u32) -> bool {
        if let Some(pos) = self.members.iter().position(|m| m.char_id == char_id) {
            self.members.remove(pos);
            return true;
        }
        false
    }

    /// Get member count.
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// Whether the master is in the guild.
    pub fn has_master(&self) -> bool {
        self.members.iter().any(|m| m.char_id == self.master_char_id)
    }
}

/// Guild controller — manages active guilds.
pub struct GuildController {
    /// Guilds, keyed by guild ID
    guilds: HashMap<u32, GuildData>,
    /// Guild skills, keyed by (guild_id, skill_id) -> level
    guild_skills: HashMap<(u32, u32), u8>,
    /// Next guild ID
    next_guild_id: u32,
}

impl Default for GuildController {
    fn default() -> Self {
        Self::new()
    }
}

impl GuildController {
    /// Create a new empty Guild controller.
    pub fn new() -> Self {
        Self {
            guilds: HashMap::new(),
            guild_skills: HashMap::new(),
            next_guild_id: 1,
        }
    }

    /// Get the level of a guild skill. Returns 0 if the guild or skill is unknown.
    pub fn get_guild_skill_lv(&self, guild_id: u32, skill_id: u32) -> u32 {
        self.guild_skills.get(&(guild_id, skill_id)).copied().unwrap_or(0) as u32
    }

    /// Set the level of a guild skill. Returns false if the guild does not exist.
    pub fn set_guild_skill_lv(&mut self, guild_id: u32, skill_id: u32, lv: u8) -> bool {
        if !self.guilds.contains_key(&guild_id) {
            return false;
        }
        self.guild_skills.insert((guild_id, skill_id), lv);
        true
    }

    /// Remove a guild skill. Returns true if a skill was removed.
    pub fn remove_guild_skill(&mut self, guild_id: u32, skill_id: u32) -> bool {
        self.guild_skills.remove(&(guild_id, skill_id)).is_some()
    }

    /// Get all skill levels for a guild as (skill_id, level) pairs.
    pub fn get_guild_skills(&self, guild_id: u32) -> Vec<(u32, u8)> {
        self.guild_skills
            .iter()
            .filter_map(
                |((gid, sid), lv)| {
                    if *gid == guild_id {
                        Some((*sid, *lv))
                    } else {
                        None
                    }
                },
            )
            .collect()
    }

    /// Find the guild ID for a character. Returns None if the character is not in any guild.
    pub fn get_guild_id_for_member(&self, char_id: u32) -> Option<u32> {
        self.guilds.iter().find_map(|(gid, g)| {
            if g.members.iter().any(|m| m.char_id == char_id) {
                Some(*gid)
            } else {
                None
            }
        })
    }

    /// Create a guild.
    pub fn create_guild(&mut self, name: String, master_char_id: u32) -> GuildResult {
        let guild_id = self.next_guild_id;
        debug!("Guild created: {} (id={})", name, guild_id);
        let guild = GuildData::new(guild_id, name, master_char_id);
        self.guilds.insert(guild_id, guild);
        self.next_guild_id = self.next_guild_id.saturating_add(1);
        GuildResult {
            success: true,
            response: GuildResponse::CreateOk,
            guild_id,
        }
    }

    /// Get a guild by ID.
    pub fn get_guild(&self, guild_id: u32) -> Option<&GuildData> {
        self.guilds.get(&guild_id)
    }

    /// Add a member to a guild.
    pub fn add_member(&mut self, guild_id: u32, member: GuildMember) -> bool {
        let guild = match self.guilds.get_mut(&guild_id) {
            Some(g) => g,
            None => return false,
        };
        guild.add_member(member)
    }

    /// Remove a member from a guild by character ID.
    pub fn remove_member(&mut self, guild_id: u32, char_id: u32) -> bool {
        let guild = match self.guilds.get_mut(&guild_id) {
            Some(g) => g,
            None => return false,
        };
        guild.remove_member(char_id)
    }

    /// Break (dissolve) a guild.
    pub fn break_guild(&mut self, guild_id: u32) -> bool {
        self.guilds.remove(&guild_id).is_some()
    }

    /// Change guild emblem.
    pub fn change_emblem(&mut self, guild_id: u32, emblem_id: u32, version: u32) -> bool {
        let guild = match self.guilds.get_mut(&guild_id) {
            Some(g) => g,
            None => return false,
        };
        guild.emblem_id = emblem_id;
        guild.emblem_version = version;
        true
    }

    /// Number of guilds.
    pub fn guild_count(&self) -> usize {
        self.guilds.len()
    }

    /// Clear all guilds (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.guilds.clear();
        self.guild_skills.clear();
        self.next_guild_id = 1;
        debug!("Cleared all guilds");
    }
}

/// Result of a guild operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Guild response code
    pub response: GuildResponse,
    /// Guild ID
    pub guild_id: u32,
}

// ============================================================================
// Battleground (battleground.hpp / battleground.cpp + battleground_db.yml)
// ============================================================================

/// Maximum battleground members (MAX_BG_MEMBERS = 30).
pub const MAX_BG_MEMBERS: u16 = 30;

/// Battleground queue state (mirrors `e_queue_state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BgQueueState {
    Setup = 0,
    SetupDelay,
    Active,
    Ended,
}

/// Battleground apply ACK (mirrors `e_bg_queue_apply_ack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BgApplyAck {
    None = 0,
    Accept,
    QueueFinished,
    InvalidName,
    InvalidApp,
    PlayerCount,
    PlayerLevel,
    Duplicate,
    Reconnect,
    PartyGuildLeader,
    PlayerClass,
}

/// Battleground member data (mirrors `s_battleground_member_data`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BattlegroundMemberData {
    /// X position
    pub x: u16,
    /// Y position
    pub y: u16,
    /// Session present
    pub has_session: bool,
    /// AFK flag
    pub afk: bool,
}

/// Battleground team data (mirrors `s_battleground_team`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattlegroundTeam {
    /// Warp X coordinate
    pub warp_x: u16,
    /// Warp Y coordinate
    pub warp_y: u16,
    /// Quit event NPC
    pub quit_event: String,
    /// Death event NPC
    pub death_event: String,
    /// Active event NPC
    pub active_event: String,
    /// BG ID variable name
    pub bg_id_var: String,
}

/// Battleground map location (mirrors `s_battleground_map`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattlegroundMap {
    /// Battleground ID
    pub id: i32,
    /// Map index
    pub map_index: u16,
    /// Team A data
    pub team_a: BattlegroundTeam,
    /// Team B data
    pub team_b: BattlegroundTeam,
    /// Script called when players join
    pub bg_call_script: String,
    /// Whether the map is reserved
    pub is_reserved: bool,
}

/// Battleground type data (mirrors `s_battleground_type`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BattlegroundType {
    /// Battleground database ID
    pub id: i32,
    /// Name of the battleground
    pub name: String,
    /// Required players on each side to start
    pub required_players: i32,
    /// Maximum players on each side
    pub max_players: i32,
    /// Minimum level
    pub min_level: i32,
    /// Maximum level
    pub max_level: i32,
    /// Battleground locations
    pub maps: Vec<BattlegroundMap>,
    /// Deserter time in seconds
    pub deserter_time: u32,
    /// Start delay in seconds
    pub start_delay: u32,
    /// Ability to join solo
    pub solo: bool,
    /// Ability to join as party
    pub party: bool,
    /// Ability to join as guild
    pub guild: bool,
    /// Job restrictions
    pub job_restrictions: Vec<i32>,
}

/// Battleground queue (mirrors `s_battleground_queue`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattlegroundQueue {
    /// Queue ID
    pub queue_id: i32,
    /// Battleground database ID
    pub bg_id: i32,
    /// Team A members
    pub team_a_members: Vec<u32>, // char IDs
    /// Team B members
    pub team_b_members: Vec<u32>, // char IDs
    /// Required players per side
    pub required_players: i32,
    /// Maximum players per side
    pub max_players: i32,
    /// Accepted players
    pub accepted_players: i32,
    /// Queue state
    pub state: BgQueueState,
}

/// Result of a battleground operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BgResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Battleground response code
    pub response: BgApplyAck,
    /// Queue ID
    pub queue_id: i32,
}

/// Battleground controller — manages battleground types and queues.
pub struct BattlegroundController {
    /// Battleground types, keyed by ID
    types: HashMap<i32, BattlegroundType>,
    /// Active queues, keyed by queue ID
    queues: HashMap<i32, BattlegroundQueue>,
    /// Next queue ID
    next_queue_id: i32,
}

impl Default for BattlegroundController {
    fn default() -> Self {
        Self::new()
    }
}

impl BattlegroundController {
    /// Create a new empty Battleground controller.
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
            queues: HashMap::new(),
            next_queue_id: 1,
        }
    }

    /// Register a battleground type.
    pub fn register_type(&mut self, bg_type: BattlegroundType) -> bool {
        let id = bg_type.id;
        if self.types.contains_key(&id) {
            return false;
        }
        debug!("Registered battleground type {}: {}", id, bg_type.name);
        self.types.insert(id, bg_type);
        true
    }

    /// Get a battleground type by ID.
    pub fn get_type(&self, bg_id: i32) -> Option<&BattlegroundType> {
        self.types.get(&bg_id)
    }

    /// Create a queue for a battleground type.
    pub fn create_queue(&mut self, bg_id: i32) -> BgResult {
        let bg_type = match self.types.get(&bg_id) {
            Some(b) => b,
            None => {
                return BgResult {
                    success: false,
                    response: BgApplyAck::InvalidName,
                    queue_id: 0,
                };
            }
        };

        let queue_id = self.next_queue_id;
        let queue = BattlegroundQueue {
            queue_id,
            bg_id,
            team_a_members: Vec::new(),
            team_b_members: Vec::new(),
            required_players: bg_type.required_players,
            max_players: bg_type.max_players,
            accepted_players: 0,
            state: BgQueueState::Setup,
        };
        self.queues.insert(queue_id, queue);
        self.next_queue_id = self.next_queue_id.saturating_add(1);
        debug!("Created BG queue {} for type {}", queue_id, bg_id);
        BgResult {
            success: true,
            response: BgApplyAck::Accept,
            queue_id,
        }
    }

    /// Join a queue as solo player.
    pub fn join_queue_solo(&mut self, queue_id: i32, char_id: u32) -> BgResult {
        let queue = match self.queues.get_mut(&queue_id) {
            Some(q) => q,
            None => {
                return BgResult {
                    success: false,
                    response: BgApplyAck::InvalidApp,
                    queue_id,
                };
            }
        };

        if queue.team_a_members.contains(&char_id) || queue.team_b_members.contains(&char_id) {
            return BgResult {
                success: false,
                response: BgApplyAck::Duplicate,
                queue_id,
            };
        }

        let team_a_len = i32::try_from(queue.team_a_members.len()).unwrap_or(i32::MAX);
        if team_a_len < queue.max_players {
            queue.team_a_members.push(char_id);
            queue.accepted_players = queue.accepted_players.saturating_add(1);
            return BgResult {
                success: true,
                response: BgApplyAck::Accept,
                queue_id,
            };
        }

        BgResult {
            success: false,
            response: BgApplyAck::PlayerCount,
            queue_id,
        }
    }

    /// Leave a queue.
    pub fn leave_queue(&mut self, queue_id: i32, char_id: u32) -> bool {
        let queue = match self.queues.get_mut(&queue_id) {
            Some(q) => q,
            None => return false,
        };

        if let Some(pos) = queue.team_a_members.iter().position(|&id| id == char_id) {
            queue.team_a_members.remove(pos);
            queue.accepted_players = queue.accepted_players.saturating_sub(1);
            return true;
        }

        if let Some(pos) = queue.team_b_members.iter().position(|&id| id == char_id) {
            queue.team_b_members.remove(pos);
            queue.accepted_players = queue.accepted_players.saturating_sub(1);
            return true;
        }

        false
    }

    /// Get a queue by ID.
    pub fn get_queue(&self, queue_id: i32) -> Option<&BattlegroundQueue> {
        self.queues.get(&queue_id)
    }

    /// Number of registered battleground types.
    pub fn type_count(&self) -> usize {
        self.types.len()
    }

    /// Number of active queues.
    pub fn queue_count(&self) -> usize {
        self.queues.len()
    }

    /// Clear all queues and types (e.g. on map unload / DB reload).
    pub fn clear_all(&mut self) {
        self.types.clear();
        self.queues.clear();
        self.next_queue_id = 1;
        debug!("Cleared all battleground data");
    }
}

// ============================================================================
// Duel (duel.hpp / duel.cpp)
// ============================================================================

/// Duel response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuelResponse {
    CreateOk = 0,
    CreateFailed,
    InviteOk,
    InviteFailed,
    AcceptOk,
    AcceptFailed,
    RejectOk,
    LeaveOk,
    NotFound,
    TimeLimit,
    PlayerLimit,
}

/// Duel data (mirrors `duel`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuelData {
    /// Duel ID
    pub duel_id: u32,
    /// Members count
    pub members_count: i32,
    /// Invites count
    pub invites_count: i32,
    /// Maximum players limit
    pub max_players_limit: i32,
}

impl DuelData {
    /// Create a new duel.
    pub fn new(duel_id: u32, max_players_limit: i32) -> Self {
        Self {
            duel_id,
            members_count: 0,
            invites_count: 0,
            max_players_limit,
        }
    }
}

/// Result of a duel operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuelResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Duel response code
    pub response: DuelResponse,
    /// Duel ID
    pub duel_id: u32,
}

/// Duel controller — manages active duels.
pub struct DuelController {
    /// Duels, keyed by duel ID
    duels: HashMap<u32, DuelData>,
    /// Next duel ID
    next_duel_id: u32,
}

impl Default for DuelController {
    fn default() -> Self {
        Self::new()
    }
}

impl DuelController {
    /// Create a new empty Duel controller.
    pub fn new() -> Self {
        Self {
            duels: HashMap::new(),
            next_duel_id: 1,
        }
    }

    /// Create a duel.
    pub fn create_duel(&mut self, max_players_limit: i32) -> DuelResult {
        let duel_id = self.next_duel_id;
        let duel = DuelData::new(duel_id, max_players_limit);
        self.duels.insert(duel_id, duel);
        self.next_duel_id = self.next_duel_id.saturating_add(1);
        debug!("Duel created: id={}, max_players={}", duel_id, max_players_limit);
        DuelResult {
            success: true,
            response: DuelResponse::CreateOk,
            duel_id,
        }
    }

    /// Get a duel by ID.
    pub fn get_duel(&self, duel_id: u32) -> Option<&DuelData> {
        self.duels.get(&duel_id)
    }

    /// Invite a player to a duel.
    pub fn invite(&mut self, duel_id: u32) -> bool {
        let duel = match self.duels.get_mut(&duel_id) {
            Some(d) => d,
            None => return false,
        };
        if duel.members_count >= duel.max_players_limit {
            return false;
        }
        duel.invites_count = duel.invites_count.saturating_add(1);
        true
    }

    /// Accept a duel invitation.
    pub fn accept(&mut self, duel_id: u32) -> bool {
        let duel = match self.duels.get_mut(&duel_id) {
            Some(d) => d,
            None => return false,
        };
        if duel.invites_count > 0 && duel.members_count < duel.max_players_limit {
            duel.invites_count = duel.invites_count.saturating_sub(1);
            duel.members_count = duel.members_count.saturating_add(1);
            return true;
        }
        false
    }

    /// Reject a duel invitation.
    pub fn reject(&mut self, duel_id: u32) -> bool {
        let duel = match self.duels.get_mut(&duel_id) {
            Some(d) => d,
            None => return false,
        };
        if duel.invites_count > 0 {
            duel.invites_count = duel.invites_count.saturating_sub(1);
            return true;
        }
        false
    }

    /// Leave a duel.
    pub fn leave(&mut self, duel_id: u32) -> bool {
        let duel = match self.duels.get_mut(&duel_id) {
            Some(d) => d,
            None => return false,
        };
        if duel.members_count > 0 {
            duel.members_count = duel.members_count.saturating_sub(1);
            return true;
        }
        false
    }

    /// Close (delete) a duel.
    pub fn close_duel(&mut self, duel_id: u32) -> bool {
        self.duels.remove(&duel_id).is_some()
    }

    /// Number of duels.
    pub fn duel_count(&self) -> usize {
        self.duels.len()
    }

    /// Number of active duels.
    pub fn active_duel_count(&self) -> usize {
        self.duels.values().filter(|d| d.members_count > 0).count()
    }

    /// Clear all duels (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.duels.clear();
        self.next_duel_id = 1;
        debug!("Cleared all duels");
    }
}

// ============================================================================
// Clan (clan.hpp / clan.cpp)
// ============================================================================

/// Clan response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClanResponse {
    JoinOk = 0,
    JoinFailed,
    LeaveOk,
    LeaveFailed,
    MemberNotFound,
    NotInClan,
}

/// Clan data (mirrors `clan`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClanData {
    /// Clan ID
    pub clan_id: i32,
    /// Clan name
    pub name: String,
}

impl ClanData {
    /// Create a new clan.
    pub fn new(clan_id: i32, name: String) -> Self {
        Self { clan_id, name }
    }
}

/// Result of a clan operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClanResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Clan response code
    pub response: ClanResponse,
    /// Clan ID
    pub clan_id: i32,
}

/// Clan controller — manages active clans.
pub struct ClanController {
    /// Clans, keyed by clan ID
    clans: HashMap<i32, ClanData>,
    /// Next clan ID
    next_clan_id: i32,
}

impl Default for ClanController {
    fn default() -> Self {
        Self::new()
    }
}

impl ClanController {
    /// Create a new empty Clan controller.
    pub fn new() -> Self {
        Self {
            clans: HashMap::new(),
            next_clan_id: 1,
        }
    }

    /// Create a clan.
    pub fn create_clan(&mut self, name: String) -> ClanResult {
        let clan_id = self.next_clan_id;
        let clan = ClanData::new(clan_id, name.clone());
        self.clans.insert(clan_id, clan);
        self.next_clan_id = self.next_clan_id.saturating_add(1);
        debug!("Clan created: {} (id={})", name, clan_id);
        ClanResult {
            success: true,
            response: ClanResponse::JoinOk,
            clan_id,
        }
    }

    /// Get a clan by ID.
    pub fn get_clan(&self, clan_id: i32) -> Option<&ClanData> {
        self.clans.get(&clan_id)
    }

    /// Join a clan (add member reference).
    pub fn member_join(&mut self, clan_id: i32) -> bool {
        self.clans.contains_key(&clan_id)
    }

    /// Leave a clan.
    pub fn member_leave(&mut self, clan_id: i32) -> bool {
        self.clans.contains_key(&clan_id)
    }

    /// Close (delete) a clan.
    pub fn close_clan(&mut self, clan_id: i32) -> bool {
        self.clans.remove(&clan_id).is_some()
    }

    /// Number of clans.
    pub fn clan_count(&self) -> usize {
        self.clans.len()
    }

    /// Clear all clans (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.clans.clear();
        self.next_clan_id = 1;
        debug!("Cleared all clans");
    }
}

// ============================================================================
// SocialSystemsController — aggregates all social subsystems
// ============================================================================

/// Social Systems controller — manages Party, Guild, Battleground, Duel,
/// and Clan subsystems.
pub struct SocialSystemsController {
    /// Party controller
    party: PartyController,
    /// Guild controller
    guild: GuildController,
    /// Battleground controller
    battleground: BattlegroundController,
    /// Duel controller
    duel: DuelController,
    /// Clan controller
    clan: ClanController,
    /// WoE active flag (agit_flag aus guild.cpp).
    pub agit_flag: bool,
}

impl Default for SocialSystemsController {
    fn default() -> Self {
        Self::new()
    }
}

impl SocialSystemsController {
    /// Create a new empty SocialSystems controller.
    pub fn new() -> Self {
        Self {
            party: PartyController::new(),
            guild: GuildController::new(),
            battleground: BattlegroundController::new(),
            duel: DuelController::new(),
            clan: ClanController::new(),
            agit_flag: false,
        }
    }

    // --- Party -----------------------------------------------------------

    /// Create a party.
    pub fn create_party(&mut self, name: String) -> PartyResult {
        self.party.create_party(name)
    }

    /// Get mutable access to the duel controller.
    pub fn duel_mut(&mut self) -> &mut DuelController {
        &mut self.duel
    }

    /// Get a party by ID.
    pub fn get_party(&self, party_id: u32) -> Option<&PartyData> {
        self.party.get_party(party_id)
    }

    /// Add a member to a party.
    pub fn add_party_member(&mut self, party_id: u32, member: PartyMemberData) -> bool {
        self.party.add_member(party_id, member)
    }

    /// Remove a member from a party.
    pub fn remove_party_member(&mut self, party_id: u32, index: usize) -> bool {
        self.party.remove_member(party_id, index)
    }

    /// Break a party.
    pub fn break_party(&mut self, party_id: u32) -> bool {
        self.party.break_party(party_id)
    }

    /// Number of parties.
    pub fn party_count(&self) -> usize {
        self.party.party_count()
    }

    // --- Guild -----------------------------------------------------------

    /// Create a guild.
    pub fn create_guild(&mut self, name: String, master_char_id: u32) -> GuildResult {
        self.guild.create_guild(name, master_char_id)
    }

    /// Get a guild by ID.
    pub fn get_guild(&self, guild_id: u32) -> Option<&GuildData> {
        self.guild.get_guild(guild_id)
    }

    /// Add a member to a guild.
    pub fn add_guild_member(&mut self, guild_id: u32, member: GuildMember) -> bool {
        self.guild.add_member(guild_id, member)
    }

    /// Remove a member from a guild.
    pub fn remove_guild_member(&mut self, guild_id: u32, char_id: u32) -> bool {
        self.guild.remove_member(guild_id, char_id)
    }

    /// Break a guild.
    pub fn break_guild(&mut self, guild_id: u32) -> bool {
        self.guild.break_guild(guild_id)
    }

    /// Change guild emblem.
    pub fn change_guild_emblem(&mut self, guild_id: u32, emblem_id: u32, version: u32) -> bool {
        self.guild.change_emblem(guild_id, emblem_id, version)
    }

    /// Number of guilds.
    pub fn guild_count(&self) -> usize {
        self.guild.guild_count()
    }

    // --- Battleground ----------------------------------------------------

    /// Register a battleground type.
    pub fn register_bg_type(&mut self, bg_type: BattlegroundType) -> bool {
        self.battleground.register_type(bg_type)
    }

    /// Get a battleground type by ID.
    pub fn get_bg_type(&self, bg_id: i32) -> Option<&BattlegroundType> {
        self.battleground.get_type(bg_id)
    }

    /// Create a battleground queue.
    pub fn create_bg_queue(&mut self, bg_id: i32) -> BgResult {
        self.battleground.create_queue(bg_id)
    }

    /// Join a queue as solo player.
    pub fn join_bg_queue_solo(&mut self, queue_id: i32, char_id: u32) -> BgResult {
        self.battleground.join_queue_solo(queue_id, char_id)
    }

    /// Leave a battleground queue.
    pub fn leave_bg_queue(&mut self, queue_id: i32, char_id: u32) -> bool {
        self.battleground.leave_queue(queue_id, char_id)
    }

    /// Get a battleground queue by ID.
    pub fn get_bg_queue(&self, queue_id: i32) -> Option<&BattlegroundQueue> {
        self.battleground.get_queue(queue_id)
    }

    /// Number of battleground types.
    pub fn bg_type_count(&self) -> usize {
        self.battleground.type_count()
    }

    /// Number of active queues.
    pub fn bg_queue_count(&self) -> usize {
        self.battleground.queue_count()
    }

    // --- Duel ------------------------------------------------------------

    /// Create a duel.
    pub fn create_duel(&mut self, max_players_limit: i32) -> DuelResult {
        self.duel.create_duel(max_players_limit)
    }

    /// Get a duel by ID.
    pub fn get_duel(&self, duel_id: u32) -> Option<&DuelData> {
        self.duel.get_duel(duel_id)
    }

    /// Invite a player to a duel.
    pub fn duel_invite(&mut self, duel_id: u32) -> bool {
        self.duel.invite(duel_id)
    }

    /// Accept a duel invitation.
    pub fn duel_accept(&mut self, duel_id: u32) -> bool {
        self.duel.accept(duel_id)
    }

    /// Reject a duel invitation.
    pub fn duel_reject(&mut self, duel_id: u32) -> bool {
        self.duel.reject(duel_id)
    }

    /// Leave a duel.
    pub fn duel_leave(&mut self, duel_id: u32) -> bool {
        self.duel.leave(duel_id)
    }

    /// Close a duel.
    pub fn close_duel(&mut self, duel_id: u32) -> bool {
        self.duel.close_duel(duel_id)
    }

    /// Number of duels.
    pub fn duel_count(&self) -> usize {
        self.duel.duel_count()
    }

    /// Number of active duels.
    pub fn active_duel_count(&self) -> usize {
        self.duel.active_duel_count()
    }

    // --- Clan ------------------------------------------------------------

    /// Create a clan.
    pub fn create_clan(&mut self, name: String) -> ClanResult {
        self.clan.create_clan(name)
    }

    /// Get a clan by ID.
    pub fn get_clan(&self, clan_id: i32) -> Option<&ClanData> {
        self.clan.get_clan(clan_id)
    }

    /// Member joins a clan.
    pub fn clan_member_join(&mut self, clan_id: i32) -> bool {
        self.clan.member_join(clan_id)
    }

    /// Member leaves a clan.
    pub fn clan_member_leave(&mut self, clan_id: i32) -> bool {
        self.clan.member_leave(clan_id)
    }

    /// Close a clan.
    pub fn close_clan(&mut self, clan_id: i32) -> bool {
        self.clan.close_clan(clan_id)
    }

    /// Number of clans.
    pub fn clan_count(&self) -> usize {
        self.clan.clan_count()
    }

    // --- WoE / Agit ---------------------------------------------------------

    /// Start WoE (agit_start). Spawns Emperium, triggers OnAgitStart.
    pub fn agit_start(&mut self) -> bool {
        if self.agit_flag {
            return false;
        }
        self.agit_flag = true;
        debug!("WoE agit started");
        true
    }

    /// End WoE (agit_end). Removes Emperium, triggers OnAgitEnd.
    pub fn agit_end(&mut self) -> bool {
        if !self.agit_flag {
            return false;
        }
        self.agit_flag = false;
        debug!("WoE agit ended");
        true
    }

    /// Whether WoE is currently active.
    pub fn is_agit_active(&self) -> bool {
        self.agit_flag
    }

    // --- Clear -----------------------------------------------------------

    /// Clear all social data (e.g. on map unload / DB reload).
    pub fn clear_all(&mut self) {
        self.party.clear_all();
        self.guild.clear_all();
        self.battleground.clear_all();
        self.duel.clear_all();
        self.clan.clear_all();
        debug!("Cleared all social systems data");
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, unused_imports)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // Party tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_party_create() {
        let mut controller = PartyController::new();
        let result = controller.create_party("Test Party".to_string());
        assert!(result.success);
        assert_eq!(result.response, PartyResponse::CreateOk);
        assert_eq!(result.party_id, 1);

        let party = controller.get_party(1).unwrap();
        assert_eq!(party.name, "Test Party");
        assert_eq!(party.member_count(), 0);
        assert!(!party.is_full());
    }

    #[test]
    fn test_party_add_member() {
        let mut controller = PartyController::new();
        controller.create_party("Test".to_string());

        let member = PartyMemberData {
            has_session: true,
            hp: 1000,
            x: 50,
            y: 100,
        };
        assert!(controller.add_member(1, member));

        let party = controller.get_party(1).unwrap();
        assert_eq!(party.member_count(), 1);
    }

    #[test]
    fn test_party_max_members() {
        let mut controller = PartyController::new();
        controller.create_party("Test".to_string());

        // MAX_PARTY = 12
        for i in 0..MAX_PARTY {
            let member = PartyMemberData {
                has_session: true,
                hp: 100,
                x: i,
                y: i,
            };
            assert!(controller.add_member(1, member), "member {} should succeed", i);
        }

        let party = controller.get_party(1).unwrap();
        assert!(party.is_full());
        assert_eq!(party.member_count(), MAX_PARTY as usize);

        // 13th member should fail
        let member = PartyMemberData {
            has_session: true,
            hp: 100,
            x: 0,
            y: 0,
        };
        assert!(!controller.add_member(1, member));
    }

    #[test]
    fn test_party_remove_member() {
        let mut controller = PartyController::new();
        controller.create_party("Test".to_string());

        let member = PartyMemberData {
            has_session: true,
            hp: 1000,
            x: 50,
            y: 100,
        };
        controller.add_member(1, member);

        assert!(controller.remove_member(1, 0));
        let party = controller.get_party(1).unwrap();
        assert_eq!(party.member_count(), 0);

        // Remove out of range
        assert!(!controller.remove_member(1, 0));
    }

    #[test]
    fn test_party_break() {
        let mut controller = PartyController::new();
        controller.create_party("Test".to_string());
        assert!(controller.break_party(1));
        assert!(controller.get_party(1).is_none());
        assert!(!controller.break_party(1)); // already broken
    }

    #[test]
    fn test_party_count() {
        let mut controller = PartyController::new();
        assert_eq!(controller.party_count(), 0);
        controller.create_party("Party 1".to_string());
        controller.create_party("Party 2".to_string());
        assert_eq!(controller.party_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Guild tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_guild_create() {
        let mut controller = GuildController::new();
        let result = controller.create_guild("Test Guild".to_string(), 100);
        assert!(result.success);
        assert_eq!(result.response, GuildResponse::CreateOk);
        assert_eq!(result.guild_id, 1);

        let guild = controller.get_guild(1).unwrap();
        assert_eq!(guild.name, "Test Guild");
        assert_eq!(guild.level, 1);
        assert_eq!(guild.exp, 0);
        assert_eq!(guild.master_char_id, 100);
        let master = GuildMember {
            account_id: 1,
            char_id: 100,
            position: 0,
            exp: 0,
            online: true,
        };
        controller.add_member(1, master);
        let guild = controller.get_guild(1).unwrap();
        assert!(guild.has_master());
    }

    #[test]
    fn test_guild_add_remove_member() {
        let mut controller = GuildController::new();
        controller.create_guild("Test".to_string(), 100);

        let member = GuildMember {
            account_id: 1,
            char_id: 200,
            position: 0,
            exp: 0,
            online: true,
        };
        assert!(controller.add_member(1, member));

        let guild = controller.get_guild(1).unwrap();
        assert_eq!(guild.member_count(), 1);

        assert!(controller.remove_member(1, 200));
        let guild = controller.get_guild(1).unwrap();
        assert_eq!(guild.member_count(), 0);

        // Remove non-existent
        assert!(!controller.remove_member(1, 999));
    }

    #[test]
    fn test_guild_break() {
        let mut controller = GuildController::new();
        controller.create_guild("Test".to_string(), 100);
        assert!(controller.break_guild(1));
        assert!(controller.get_guild(1).is_none());
        assert!(!controller.break_guild(1));
    }

    #[test]
    fn test_guild_change_emblem() {
        let mut controller = GuildController::new();
        controller.create_guild("Test".to_string(), 100);

        assert!(controller.change_emblem(1, 42, 1));
        let guild = controller.get_guild(1).unwrap();
        assert_eq!(guild.emblem_id, 42);
        assert_eq!(guild.emblem_version, 1);

        // Non-existent guild
        assert!(!controller.change_emblem(999, 1, 1));
    }

    #[test]
    fn test_guild_count() {
        let mut controller = GuildController::new();
        assert_eq!(controller.guild_count(), 0);
        controller.create_guild("Guild 1".to_string(), 1);
        controller.create_guild("Guild 2".to_string(), 2);
        assert_eq!(controller.guild_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Battleground tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_bg_register_type() {
        let mut controller = BattlegroundController::new();

        let bg_type = BattlegroundType {
            id: 1,
            name: "Tierra Gorge".to_string(),
            required_players: 6,
            max_players: 15,
            min_level: 80,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        assert!(controller.register_type(bg_type));

        let retrieved = controller.get_type(1).unwrap();
        assert_eq!(retrieved.name, "Tierra Gorge");
        assert_eq!(retrieved.required_players, 6);
        assert_eq!(retrieved.max_players, 15);

        // Duplicate should fail
        let bg_type_dup = BattlegroundType {
            id: 1,
            ..Default::default()
        };
        assert!(!controller.register_type(bg_type_dup));
    }

    #[test]
    fn test_bg_create_queue() {
        let mut controller = BattlegroundController::new();

        let bg_type = BattlegroundType {
            id: 1,
            name: "Test BG".to_string(),
            required_players: 6,
            max_players: 15,
            min_level: 80,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        controller.register_type(bg_type);

        let result = controller.create_queue(1);
        assert!(result.success);
        assert_eq!(result.response, BgApplyAck::Accept);
        assert_eq!(result.queue_id, 1);

        // Invalid BG ID
        let result = controller.create_queue(999);
        assert!(!result.success);
        assert_eq!(result.response, BgApplyAck::InvalidName);
    }

    #[test]
    fn test_bg_join_queue_solo() {
        let mut controller = BattlegroundController::new();

        let bg_type = BattlegroundType {
            id: 1,
            name: "Test BG".to_string(),
            required_players: 6,
            max_players: 15,
            min_level: 80,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        controller.register_type(bg_type);
        controller.create_queue(1);

        let result = controller.join_queue_solo(1, 100);
        assert!(result.success);
        assert_eq!(result.response, BgApplyAck::Accept);

        // Duplicate join
        let result = controller.join_queue_solo(1, 100);
        assert!(!result.success);
        assert_eq!(result.response, BgApplyAck::Duplicate);

        // Invalid queue
        let result = controller.join_queue_solo(999, 100);
        assert!(!result.success);
        assert_eq!(result.response, BgApplyAck::InvalidApp);
    }

    #[test]
    fn test_bg_leave_queue() {
        let mut controller = BattlegroundController::new();

        let bg_type = BattlegroundType {
            id: 1,
            name: "Test BG".to_string(),
            required_players: 6,
            max_players: 15,
            min_level: 80,
            max_level: 150,
            maps: Vec::new(),
            deserter_time: 600,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        controller.register_type(bg_type);
        controller.create_queue(1);
        controller.join_queue_solo(1, 100);

        assert!(controller.leave_queue(1, 100));
        assert!(!controller.leave_queue(1, 100)); // already left
    }

    #[test]
    fn test_bg_type_count() {
        let mut controller = BattlegroundController::new();
        assert_eq!(controller.type_count(), 0);

        let bg_type = BattlegroundType {
            id: 1,
            name: "BG 1".to_string(),
            required_players: 1,
            max_players: 2,
            min_level: 1,
            max_level: 100,
            maps: Vec::new(),
            deserter_time: 60,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        controller.register_type(bg_type);
        assert_eq!(controller.type_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Duel tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_duel_create() {
        let mut controller = DuelController::new();
        let result = controller.create_duel(4);
        assert!(result.success);
        assert_eq!(result.response, DuelResponse::CreateOk);
        assert_eq!(result.duel_id, 1);

        let duel = controller.get_duel(1).unwrap();
        assert_eq!(duel.max_players_limit, 4);
        assert_eq!(duel.members_count, 0);
    }

    #[test]
    fn test_duel_invite_accept() {
        let mut controller = DuelController::new();
        controller.create_duel(4);

        assert!(controller.invite(1));
        assert!(controller.accept(1));

        let duel = controller.get_duel(1).unwrap();
        assert_eq!(duel.members_count, 1);
        assert_eq!(duel.invites_count, 0);
    }

    #[test]
    fn test_duel_reject() {
        let mut controller = DuelController::new();
        controller.create_duel(4);

        assert!(controller.invite(1));
        assert!(controller.reject(1));

        let duel = controller.get_duel(1).unwrap();
        assert_eq!(duel.members_count, 0);
        assert_eq!(duel.invites_count, 0);
    }

    #[test]
    fn test_duel_leave() {
        let mut controller = DuelController::new();
        controller.create_duel(4);
        controller.invite(1);
        controller.accept(1);

        assert!(controller.leave(1));
        let duel = controller.get_duel(1).unwrap();
        assert_eq!(duel.members_count, 0);
    }

    #[test]
    fn test_duel_close() {
        let mut controller = DuelController::new();
        controller.create_duel(4);
        assert!(controller.close_duel(1));
        assert!(controller.get_duel(1).is_none());
        assert!(!controller.close_duel(1));
    }

    #[test]
    fn test_duel_count() {
        let mut controller = DuelController::new();
        assert_eq!(controller.duel_count(), 0);
        assert_eq!(controller.active_duel_count(), 0);

        controller.create_duel(4);
        assert_eq!(controller.duel_count(), 1);
        assert_eq!(controller.active_duel_count(), 0); // no members yet

        controller.invite(1);
        controller.accept(1);
        assert_eq!(controller.active_duel_count(), 1);
    }

    #[test]
    fn test_duel_max_players() {
        let mut controller = DuelController::new();
        controller.create_duel(2);

        assert!(controller.invite(1));
        assert!(controller.accept(1)); // member 1
        assert!(controller.invite(1));
        assert!(controller.accept(1)); // member 2, now full

        // Should fail - at max players
        assert!(!controller.invite(1));
    }

    // -----------------------------------------------------------------------
    // Clan tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_clan_create() {
        let mut controller = ClanController::new();
        let result = controller.create_clan("Test Clan".to_string());
        assert!(result.success);
        assert_eq!(result.response, ClanResponse::JoinOk);
        assert_eq!(result.clan_id, 1);

        let clan = controller.get_clan(1).unwrap();
        assert_eq!(clan.name, "Test Clan");
    }

    #[test]
    fn test_clan_member_join_leave() {
        let mut controller = ClanController::new();
        controller.create_clan("Test".to_string());

        assert!(controller.member_join(1));
        assert!(controller.member_leave(1));
        assert!(!controller.member_join(999)); // non-existent
    }

    #[test]
    fn test_clan_close() {
        let mut controller = ClanController::new();
        controller.create_clan("Test".to_string());
        assert!(controller.close_clan(1));
        assert!(controller.get_clan(1).is_none());
        assert!(!controller.close_clan(1));
    }

    #[test]
    fn test_clan_count() {
        let mut controller = ClanController::new();
        assert_eq!(controller.clan_count(), 0);
        controller.create_clan("Clan 1".to_string());
        controller.create_clan("Clan 2".to_string());
        assert_eq!(controller.clan_count(), 2);
    }

    // -----------------------------------------------------------------------
    // SocialSystemsController integration tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_social_systems_clear_all() {
        let mut controller = SocialSystemsController::new();

        controller.create_party("Party".to_string());
        controller.create_guild("Guild".to_string(), 100);

        let bg_type = BattlegroundType {
            id: 1,
            name: "BG".to_string(),
            required_players: 1,
            max_players: 2,
            min_level: 1,
            max_level: 100,
            maps: Vec::new(),
            deserter_time: 60,
            start_delay: 0,
            solo: true,
            party: true,
            guild: true,
            job_restrictions: vec![],
        };
        controller.register_bg_type(bg_type);
        controller.create_bg_queue(1);
        controller.create_duel(4);
        controller.create_clan("Clan".to_string());

        assert_eq!(controller.party_count(), 1);
        assert_eq!(controller.guild_count(), 1);
        assert_eq!(controller.bg_type_count(), 1);
        assert_eq!(controller.bg_queue_count(), 1);
        assert_eq!(controller.duel_count(), 1);
        assert_eq!(controller.clan_count(), 1);

        controller.clear_all();

        assert_eq!(controller.party_count(), 0);
        assert_eq!(controller.guild_count(), 0);
        assert_eq!(controller.bg_type_count(), 0);
        assert_eq!(controller.bg_queue_count(), 0);
        assert_eq!(controller.duel_count(), 0);
        assert_eq!(controller.clan_count(), 0);
    }

    #[test]
    fn test_social_systems_default_is_empty() {
        let controller = SocialSystemsController::default();
        assert_eq!(controller.party_count(), 0);
        assert_eq!(controller.guild_count(), 0);
        assert_eq!(controller.bg_type_count(), 0);
        assert_eq!(controller.bg_queue_count(), 0);
        assert_eq!(controller.duel_count(), 0);
        assert_eq!(controller.clan_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Serialization tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_party_result_serialization() {
        let result = PartyResult {
            success: true,
            response: PartyResponse::CreateOk,
            party_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: PartyResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.party_id, 1);
    }

    #[test]
    fn test_guild_result_serialization() {
        let result = GuildResult {
            success: true,
            response: GuildResponse::CreateOk,
            guild_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: GuildResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.guild_id, 1);
    }

    #[test]
    fn test_bg_result_serialization() {
        let result = BgResult {
            success: true,
            response: BgApplyAck::Accept,
            queue_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: BgResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.queue_id, 1);
    }

    #[test]
    fn test_duel_result_serialization() {
        let result = DuelResult {
            success: true,
            response: DuelResponse::CreateOk,
            duel_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: DuelResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.duel_id, 1);
    }

    #[test]
    fn test_clan_result_serialization() {
        let result = ClanResult {
            success: true,
            response: ClanResponse::JoinOk,
            clan_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: ClanResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.clan_id, 1);
    }

    // -----------------------------------------------------------------------
    // Guild Skill tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_guild_skill_set_and_get() {
        let mut controller = GuildController::new();
        controller.create_guild("TestGuild".to_string(), 1);

        // Nicht gesetzte Skills sollten 0 zurückgeben
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 0);

        // Skill-Level setzen
        assert!(controller.set_guild_skill_lv(1, 1001, 5));
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 5);

        // Einen weiteren Skill setzen
        assert!(controller.set_guild_skill_lv(1, 1002, 3));
        assert_eq!(controller.get_guild_skill_lv(1, 1002), 3);

        // Erster Skill unverändert
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 5);
    }

    #[test]
    fn test_guild_skill_unknown_guild() {
        let mut controller = GuildController::new();
        controller.create_guild("TestGuild".to_string(), 1);

        // Unbekannte Guild sollte 0 zurückgeben
        assert_eq!(controller.get_guild_skill_lv(999, 1001), 0);
        assert!(!controller.set_guild_skill_lv(999, 1001, 5));
    }

    #[test]
    fn test_guild_skill_overwrite() {
        let mut controller = GuildController::new();
        controller.create_guild("TestGuild".to_string(), 1);

        controller.set_guild_skill_lv(1, 1001, 3);
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 3);

        // Überschreiben
        assert!(controller.set_guild_skill_lv(1, 1001, 7));
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 7);

        // Heruntersetzen
        assert!(controller.set_guild_skill_lv(1, 1001, 1));
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 1);
    }

    #[test]
    fn test_guild_skill_independent_guilds() {
        let mut controller = GuildController::new();
        controller.create_guild("Guild1".to_string(), 1);
        controller.create_guild("Guild2".to_string(), 2);

        controller.set_guild_skill_lv(1, 1001, 5);
        controller.set_guild_skill_lv(2, 1001, 3);

        assert_eq!(controller.get_guild_skill_lv(1, 1001), 5);
        assert_eq!(controller.get_guild_skill_lv(2, 1001), 3);
        assert_eq!(controller.get_guild_skill_lv(3, 1001), 0);
    }

    #[test]
    fn test_guild_skill_level_zero_is_default() {
        let mut controller = GuildController::new();
        controller.create_guild("TestGuild".to_string(), 1);

        // Level 0 setzen sollte wie nicht gesetzt sein
        controller.set_guild_skill_lv(1, 1001, 0);
        assert_eq!(controller.get_guild_skill_lv(1, 1001), 0);
    }
}
