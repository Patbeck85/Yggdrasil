//! Quest System — Quest, Achievement, Reputation, Attendance, RODEX & @atcommands.
//! Mirrors rAthena `quest`, `achievement`, `atcommand` logic and
//! `quest_db.yml`, `achievement_db.yml`, `achievement_level_db.yml`,
//! `attendance.yml`, `reputation.yml`, `reputation_group.yml`.
//! Zero unsafe_code, strict clippy, deterministic by default.
use rathena_db::static_db::item_db::ItemId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ============================================================================
// Quest (quest.hpp / quest.cpp + quest_db.yml)
// ============================================================================

/// Quest response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestResponse {
    AddOk = 0,
    AddFailed,
    DeleteOk,
    DeleteFailed,
    UpdateOk,
    UpdateFailed,
    CheckOk,
    CheckFailed,
    NotFound,
    AlreadyCompleted,
}

/// Quest objective (mirrors `s_quest_objective`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuestObjective {
    /// Unique target index
    pub index: u16,
    /// Monster ID to kill
    pub mob_id: u16,
    /// Amount of monsters to kill
    pub count: u16,
    /// Minimum monster level
    pub min_level: u16,
    /// Maximum monster level
    pub max_level: u16,
    /// Map where kills are counted
    pub map_id: i16,
}

/// Quest drop item (mirrors `s_quest_dropitem`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestDropItem {
    /// Monster to kill (0 = all monsters)
    pub mob_id: u16,
    /// Item to drop
    pub item_id: ItemId,
    /// Amount of items
    pub count: u16,
    /// Drop rate (10000 = 100%)
    pub rate: u16,
}

/// Quest data (mirrors `s_quest_db` core fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestData {
    /// Quest ID
    pub quest_id: u32,
    /// Quest title/name
    pub name: String,
    /// Time limit before quest expires (seconds)
    pub time_limit: u32,
    /// Whether time-based expiry is active
    pub time_at: bool,
    /// Weekly time setting
    pub time_week: i32,
    /// Quest objectives
    pub objectives: Vec<QuestObjective>,
    /// Quest drop items
    pub drop_items: Vec<QuestDropItem>,
}

impl QuestData {
    /// Create a new quest.
    pub fn new(quest_id: u32, name: String) -> Self {
        Self {
            quest_id,
            name,
            time_limit: 0,
            time_at: false,
            time_week: 0,
            objectives: Vec::new(),
            drop_items: Vec::new(),
        }
    }

    /// Add an objective to the quest.
    pub fn add_objective(&mut self, objective: QuestObjective) {
        self.objectives.push(objective);
    }

    /// Add a drop item to the quest.
    pub fn add_drop_item(&mut self, drop_item: QuestDropItem) {
        self.drop_items.push(drop_item);
    }

    /// Get objective count.
    pub fn objective_count(&self) -> usize {
        self.objectives.len()
    }

    /// Get drop item count.
    pub fn drop_item_count(&self) -> usize {
        self.drop_items.len()
    }
}

/// Result of a quest operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Quest response code
    pub response: QuestResponse,
    /// Quest ID
    pub quest_id: u32,
}

/// Quest controller — manages active quests per player.
pub struct QuestController {
    /// Quests, keyed by quest ID
    quests: HashMap<u32, QuestData>,
    /// Next quest ID
    next_quest_id: u32,
}

impl Default for QuestController {
    fn default() -> Self {
        Self::new()
    }
}

impl QuestController {
    /// Create a new empty Quest controller.
    pub fn new() -> Self {
        Self {
            quests: HashMap::new(),
            next_quest_id: 1,
        }
    }

    /// Add a quest.
    pub fn add_quest(&mut self, name: String) -> QuestResult {
        let quest_id = self.next_quest_id;
        let quest = QuestData::new(quest_id, name.clone());
        self.quests.insert(quest_id, quest);
        self.next_quest_id = self.next_quest_id.saturating_add(1);
        debug!("Quest added: {} (id={})", name, quest_id);
        QuestResult {
            success: true,
            response: QuestResponse::AddOk,
            quest_id,
        }
    }

    /// Get a quest by ID.
    pub fn get_quest(&self, quest_id: u32) -> Option<&QuestData> {
        self.quests.get(&quest_id)
    }

    /// Get a mutable quest by ID.
    pub fn get_quest_mut(&mut self, quest_id: u32) -> Option<&mut QuestData> {
        self.quests.get_mut(&quest_id)
    }

    /// Delete a quest.
    pub fn delete_quest(&mut self, quest_id: u32) -> bool {
        self.quests.remove(&quest_id).is_some()
    }

    /// Update a quest objective.
    pub fn update_objective(&mut self, quest_id: u32, objective_index: u16, new_count: u16) -> bool {
        let quest = match self.quests.get_mut(&quest_id) {
            Some(q) => q,
            None => return false,
        };
        let objective = quest.objectives.iter_mut().find(|o| o.index == objective_index);
        if let Some(obj) = objective {
            obj.count = new_count;
            true
        } else {
            false
        }
    }

    /// Number of quests.
    pub fn quest_count(&self) -> usize {
        self.quests.len()
    }

    /// Clear all quests (e.g. on player logout / map unload).
    pub fn clear_all(&mut self) {
        self.quests.clear();
        self.next_quest_id = 1;
        debug!("Cleared all quests");
    }
}

// ============================================================================
// Achievement (achievement.hpp / achievement.cpp + achievement_db.yml)
// ============================================================================

/// Achievement group (mirrors `e_achievement_group`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AchievementGroup {
    None = 0,
    AddFriend,
    Adventure,
    Baby,
    Battle,
    Chatting,
    ChattingCount,
    ChattingCreate,
    ChattingDying,
    Eat,
    GetItem,
    GetZeny,
    GoalAchieve,
    GoalLevel,
    GoalStatus,
    JobChange,
    Marry,
    Party,
    EnchantFail,
    EnchantSuccess,
    SpendZeny,
    Taming,
    Max,
}

/// Achievement response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AchievementResponse {
    AddOk = 0,
    AddFailed,
    RemoveOk,
    RemoveFailed,
    UpdateOk,
    UpdateFailed,
    CheckOk,
    CheckFailed,
    NotFound,
    AlreadyComplete,
    NotComplete,
}

/// Achievement target (mirrors `achievement_target`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementTarget {
    /// Target mob ID
    pub mob: i32,
    /// Target count
    pub count: i32,
}

/// Achievement reward (mirrors `ach_reward`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementReward {
    /// Item ID
    pub item_id: ItemId,
    /// Item amount
    pub amount: u16,
    /// Title ID
    pub title_id: u32,
    /// Score points
    pub score: i32,
}

/// Achievement data (mirrors `s_achievement_db` core fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementData {
    /// Achievement ID
    pub achievement_id: u32,
    /// Achievement name
    pub name: String,
    /// Achievement group
    pub group: AchievementGroup,
    /// Achievement targets
    pub targets: HashMap<u16, AchievementTarget>,
    /// Dependent achievement IDs
    pub dependent_ids: Vec<u32>,
    /// Achievement score
    pub score: i32,
    /// Reward
    pub reward: Option<AchievementReward>,
    /// Whether the achievement is complete
    pub complete: bool,
    /// Whether the reward has been claimed
    pub reward_claimed: bool,
}

impl AchievementData {
    /// Create a new achievement.
    pub fn new(achievement_id: u32, name: String, group: AchievementGroup) -> Self {
        Self {
            achievement_id,
            name,
            group,
            targets: HashMap::new(),
            dependent_ids: Vec::new(),
            score: 0,
            reward: None,
            complete: false,
            reward_claimed: false,
        }
    }

    /// Add a target to the achievement.
    pub fn add_target(&mut self, index: u16, target: AchievementTarget) {
        self.targets.insert(index, target);
    }

    /// Set the reward.
    pub fn set_reward(&mut self, reward: AchievementReward) {
        self.reward = Some(reward);
    }

    /// Mark as complete.
    pub fn complete(&mut self) {
        self.complete = true;
    }

    /// Claim the reward.
    pub fn claim_reward(&mut self) -> bool {
        if self.complete && !self.reward_claimed {
            self.reward_claimed = true;
            true
        } else {
            false
        }
    }
}

/// Achievement level (mirrors `s_achievement_level`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementLevel {
    /// Achievement level
    pub level: u16,
    /// Required total scoring points
    pub points: u16,
}

/// Result of an achievement operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Achievement response code
    pub response: AchievementResponse,
    /// Achievement ID
    pub achievement_id: u32,
}

/// Achievement controller — manages active achievements per player.
pub struct AchievementController {
    /// Achievements, keyed by achievement ID
    achievements: HashMap<u32, AchievementData>,
    /// Achievement levels, keyed by level
    levels: HashMap<u16, AchievementLevel>,
    /// Next achievement ID
    next_achievement_id: u32,
}

impl Default for AchievementController {
    fn default() -> Self {
        Self::new()
    }
}

impl AchievementController {
    /// Create a new empty Achievement controller.
    pub fn new() -> Self {
        Self {
            achievements: HashMap::new(),
            levels: HashMap::new(),
            next_achievement_id: 1,
        }
    }

    /// Add an achievement.
    pub fn add_achievement(&mut self, achievement_id: u32, name: String, group: AchievementGroup) -> AchievementResult {
        if self.achievements.contains_key(&achievement_id) {
            return AchievementResult {
                success: false,
                response: AchievementResponse::AddFailed,
                achievement_id,
            };
        }
        debug!("Achievement added: {} (id={})", name, achievement_id);
        let achievement = AchievementData::new(achievement_id, name, group);
        self.achievements.insert(achievement_id, achievement);
        AchievementResult {
            success: true,
            response: AchievementResponse::AddOk,
            achievement_id,
        }
    }

    /// Get an achievement by ID.
    pub fn get_achievement(&self, achievement_id: u32) -> Option<&AchievementData> {
        self.achievements.get(&achievement_id)
    }

    /// Get a mutable achievement by ID.
    pub fn get_achievement_mut(&mut self, achievement_id: u32) -> Option<&mut AchievementData> {
        self.achievements.get_mut(&achievement_id)
    }

    /// Remove an achievement.
    pub fn remove_achievement(&mut self, achievement_id: u32) -> bool {
        self.achievements.remove(&achievement_id).is_some()
    }

    /// Update achievement progress.
    pub fn update_progress(&mut self, achievement_id: u32, target_index: u16, new_count: i32) -> bool {
        let achievement = match self.achievements.get_mut(&achievement_id) {
            Some(a) => a,
            None => return false,
        };
        let target = achievement.targets.get_mut(&target_index);
        if let Some(t) = target {
            t.count = new_count;
            true
        } else {
            false
        }
    }

    /// Mark an achievement as complete.
    pub fn mark_complete(&mut self, achievement_id: u32) -> bool {
        let achievement = match self.achievements.get_mut(&achievement_id) {
            Some(a) => a,
            None => return false,
        };
        achievement.complete();
        true
    }

    /// Claim an achievement reward.
    pub fn claim_reward(&mut self, achievement_id: u32) -> bool {
        let achievement = match self.achievements.get_mut(&achievement_id) {
            Some(a) => a,
            None => return false,
        };
        achievement.claim_reward()
    }

    /// Register an achievement level.
    pub fn register_level(&mut self, level: AchievementLevel) -> bool {
        if self.levels.contains_key(&level.level) {
            return false;
        }
        self.levels.insert(level.level, level);
        true
    }

    /// Get an achievement level by level.
    pub fn get_level(&self, level: u16) -> Option<&AchievementLevel> {
        self.levels.get(&level)
    }

    /// Number of achievements.
    pub fn achievement_count(&self) -> usize {
        self.achievements.len()
    }

    /// Number of achievement levels.
    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    /// Clear all achievements and levels (e.g. on player logout / map unload).
    pub fn clear_all(&mut self) {
        self.achievements.clear();
        self.levels.clear();
        self.next_achievement_id = 1;
        debug!("Cleared all achievements");
    }
}

// ============================================================================
// Attendance (attendance.yml)
// ============================================================================

/// Attendance reward for a specific day.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceReward {
    /// Reward day
    pub day: u32,
    /// Item ID for the day
    pub item_id: ItemId,
}

/// Attendance entry (mirrors `attendance.yml` Start/End/Rewards).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceEntry {
    /// Start date
    pub start_date: u32,
    /// End date
    pub end_date: u32,
    /// Rewards per day
    pub rewards: Vec<AttendanceReward>,
}

impl AttendanceEntry {
    /// Create a new attendance entry.
    pub fn new(start_date: u32, end_date: u32) -> Self {
        Self {
            start_date,
            end_date,
            rewards: Vec::new(),
        }
    }

    /// Add a reward for a day.
    pub fn add_reward(&mut self, day: u32, item_id: ItemId) {
        self.rewards.push(AttendanceReward { day, item_id });
    }

    /// Get reward for a specific day.
    pub fn get_reward(&self, day: u32) -> Option<&AttendanceReward> {
        self.rewards.iter().find(|r| r.day == day)
    }
}

/// Result of an attendance operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Reward day
    pub day: u32,
    /// Item ID for the day
    pub item_id: Option<ItemId>,
}

/// Attendance controller — manages attendance periods.
pub struct AttendanceController {
    /// Attendance entries
    entries: Vec<AttendanceEntry>,
}

impl Default for AttendanceController {
    fn default() -> Self {
        Self::new()
    }
}

impl AttendanceController {
    /// Create a new empty Attendance controller.
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Add an attendance entry.
    pub fn add_entry(&mut self, entry: AttendanceEntry) -> bool {
        self.entries.push(entry);
        true
    }

    /// Get attendance reward for a specific day within the entry index.
    pub fn get_reward(&self, entry_index: usize, day: u32) -> AttendanceResult {
        let entry = match self.entries.get(entry_index) {
            Some(e) => e,
            None => {
                return AttendanceResult {
                    success: false,
                    day,
                    item_id: None,
                };
            }
        };
        match entry.get_reward(day) {
            Some(reward) => AttendanceResult {
                success: true,
                day,
                item_id: Some(reward.item_id),
            },
            None => AttendanceResult {
                success: false,
                day,
                item_id: None,
            },
        }
    }

    /// Number of attendance entries.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Clear all attendance entries (e.g. on DB reload).
    pub fn clear_all(&mut self) {
        self.entries.clear();
        debug!("Cleared all attendance entries");
    }
}

// ============================================================================
// Reputation (reputation.yml, reputation_group.yml)
// ============================================================================

/// Reputation entry (mirrors `reputation.yml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReputationEntry {
    /// Client-side index
    pub reputation_id: i32,
    /// Name of the reputation type
    pub name: String,
    /// Variable name that stores the reputation (RepPoints<id>)
    pub variable: String,
    /// Minimum amount of points
    pub minimum: i64,
    /// Maximum amount of points
    pub maximum: i64,
}

/// Reputation group entry (mirrors `reputation_group.yml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReputationGroupEntry {
    /// Client-side group index
    pub group_id: i32,
    /// Script name (unused, used for "ID" in client)
    pub script_name: String,
    /// Visible name in window
    pub name: String,
    /// List of reputations
    pub reputation_ids: Vec<i32>,
}

/// Result of a reputation operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReputationResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// Reputation ID
    pub reputation_id: i32,
    /// Current points
    pub points: i64,
}

/// Reputation controller — manages reputation types and groups.
pub struct ReputationController {
    /// Reputation entries, keyed by reputation ID
    reputations: HashMap<i32, ReputationEntry>,
    /// Reputation groups, keyed by group ID
    groups: HashMap<i32, ReputationGroupEntry>,
    /// Current reputation points per player, keyed by reputation ID
    player_points: HashMap<i32, i64>,
}

impl Default for ReputationController {
    fn default() -> Self {
        Self::new()
    }
}

impl ReputationController {
    /// Create a new empty Reputation controller.
    pub fn new() -> Self {
        Self {
            reputations: HashMap::new(),
            groups: HashMap::new(),
            player_points: HashMap::new(),
        }
    }

    /// Register a reputation entry.
    pub fn register_reputation(&mut self, entry: ReputationEntry) -> bool {
        let id = entry.reputation_id;
        if self.reputations.contains_key(&id) {
            return false;
        }
        debug!("Registered reputation {}: {}", id, entry.name);
        self.reputations.insert(id, entry);
        true
    }

    /// Register a reputation group.
    pub fn register_group(&mut self, group: ReputationGroupEntry) -> bool {
        let id = group.group_id;
        if self.groups.contains_key(&id) {
            return false;
        }
        self.groups.insert(id, group);
        true
    }

    /// Get a reputation entry by ID.
    pub fn get_reputation(&self, reputation_id: i32) -> Option<&ReputationEntry> {
        self.reputations.get(&reputation_id)
    }

    /// Get a reputation group by ID.
    pub fn get_group(&self, group_id: i32) -> Option<&ReputationGroupEntry> {
        self.groups.get(&group_id)
    }

    /// Add reputation points for a player.
    pub fn add_points(&mut self, reputation_id: i32, points: i64) -> ReputationResult {
        let entry = match self.reputations.get(&reputation_id) {
            Some(e) => e,
            None => {
                return ReputationResult {
                    success: false,
                    reputation_id,
                    points: 0,
                };
            }
        };

        let current = self.player_points.get(&reputation_id).copied().unwrap_or(0);

        let new_points = current.saturating_add(points).clamp(entry.minimum, entry.maximum);
        self.player_points.insert(reputation_id, new_points);

        ReputationResult {
            success: true,
            reputation_id,
            points: new_points,
        }
    }

    /// Get player reputation points.
    pub fn get_points(&self, reputation_id: i32) -> ReputationResult {
        let points = self.player_points.get(&reputation_id).copied().unwrap_or(0);
        ReputationResult {
            success: true,
            reputation_id,
            points,
        }
    }

    /// Number of reputation entries.
    pub fn reputation_count(&self) -> usize {
        self.reputations.len()
    }

    /// Number of reputation groups.
    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    /// Clear all reputation data (e.g. on DB reload).
    pub fn clear_all(&mut self) {
        self.reputations.clear();
        self.groups.clear();
        self.player_points.clear();
        debug!("Cleared all reputation data");
    }
}

// ============================================================================
// RODEX (rod-ex / rod_ex) — Placeholder
// ============================================================================

/// RODEX response codes (placeholder for future implementation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RodexResponse {
    SendOk = 0,
    SendFailed,
    ReadOk,
    ReadFailed,
    DeleteOk,
    DeleteFailed,
    NotFound,
    MailboxFull,
}

/// Result of a RODEX operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RodexResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// RODEX response code
    pub response: RodexResponse,
}

/// RODEX controller (placeholder for future implementation).
pub struct RodexController;

impl Default for RodexController {
    fn default() -> Self {
        Self::new()
    }
}

impl RodexController {
    /// Create a new empty RODEX controller.
    pub fn new() -> Self {
        Self
    }

    /// Send a RODEX message (placeholder — always succeeds).
    pub fn send(&self) -> RodexResult {
        RodexResult {
            success: true,
            response: RodexResponse::SendOk,
        }
    }

    /// Read a RODEX message (placeholder — always succeeds).
    pub fn read(&self) -> RodexResult {
        RodexResult {
            success: true,
            response: RodexResponse::ReadOk,
        }
    }
}

// ============================================================================
// @atcommands (atcommand.hpp / atcommand.cpp)
// ============================================================================

/// @atcommand type (mirrors `AtCommandType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtCommandType {
    AtCommand = 1,
    CharCommand = 2,
}

/// @atcommand binding data (mirrors `atcmd_binding_data`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtCommandBinding {
    /// Command name
    pub command: String,
    /// NPC event
    pub npc_event: String,
    /// Required level
    pub level: i32,
    /// Required level 2
    pub level2: i32,
}

/// @atcommand response codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtCommandResponse {
    Ok = 0,
    NotFound,
    InsufficientLevel,
    Disabled,
}

/// Result of an @atcommand operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtCommandResult {
    /// Whether the operation succeeded
    pub success: bool,
    /// @atcommand response code
    pub response: AtCommandResponse,
}

/// @atcommand controller — manages @command bindings.
pub struct AtCommandController {
    /// Command bindings, keyed by command name
    bindings: HashMap<String, AtCommandBinding>,
}

impl Default for AtCommandController {
    fn default() -> Self {
        Self::new()
    }
}

impl AtCommandController {
    /// Create a new empty AtCommand controller.
    pub fn new() -> Self {
        Self {
            bindings: HashMap::new(),
        }
    }

    /// Register an @atcommand binding.
    pub fn register(&mut self, binding: AtCommandBinding) -> bool {
        let name = binding.command.clone();
        if self.bindings.contains_key(&name) {
            return false;
        }
        debug!("Registered @command: {}", name);
        self.bindings.insert(name, binding);
        true
    }

    /// Get a binding by command name.
    pub fn get_binding(&self, command: &str) -> Option<&AtCommandBinding> {
        self.bindings.get(command)
    }

    /// Execute an @atcommand (placeholder — checks level).
    pub fn execute(&self, command: &str, player_level: i32) -> AtCommandResult {
        let binding = match self.bindings.get(command) {
            Some(b) => b,
            None => {
                return AtCommandResult {
                    success: false,
                    response: AtCommandResponse::NotFound,
                };
            }
        };

        if player_level < binding.level {
            return AtCommandResult {
                success: false,
                response: AtCommandResponse::InsufficientLevel,
            };
        }

        AtCommandResult {
            success: true,
            response: AtCommandResponse::Ok,
        }
    }

    /// Number of registered bindings.
    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    /// Clear all bindings (e.g. on DB reload).
    pub fn clear_all(&mut self) {
        self.bindings.clear();
        debug!("Cleared all @atcommand bindings");
    }
}

// ============================================================================
// QuestSystemController — aggregates all quest subsystems
// ============================================================================

/// Quest System controller — manages Quest, Achievement, Attendance,
/// Reputation, RODEX and @atcommands subsystems.
pub struct QuestSystemController {
    /// Quest controller
    quest: QuestController,
    /// Achievement controller
    achievement: AchievementController,
    /// Attendance controller
    attendance: AttendanceController,
    /// Reputation controller
    reputation: ReputationController,
    /// RODEX controller
    rodex: RodexController,
    /// AtCommand controller
    atcommand: AtCommandController,
}

impl Default for QuestSystemController {
    fn default() -> Self {
        Self::new()
    }
}

impl QuestSystemController {
    /// Create a new empty QuestSystem controller.
    pub fn new() -> Self {
        Self {
            quest: QuestController::new(),
            achievement: AchievementController::new(),
            attendance: AttendanceController::new(),
            reputation: ReputationController::new(),
            rodex: RodexController::new(),
            atcommand: AtCommandController::new(),
        }
    }

    // --- Quest -----------------------------------------------------------

    /// Add a quest.
    pub fn add_quest(&mut self, name: String) -> QuestResult {
        self.quest.add_quest(name)
    }

    /// Get a quest by ID.
    pub fn get_quest(&self, quest_id: u32) -> Option<&QuestData> {
        self.quest.get_quest(quest_id)
    }

    /// Delete a quest.
    pub fn delete_quest(&mut self, quest_id: u32) -> bool {
        self.quest.delete_quest(quest_id)
    }

    /// Number of quests.
    pub fn quest_count(&self) -> usize {
        self.quest.quest_count()
    }

    // --- Achievement -----------------------------------------------------

    /// Add an achievement.
    pub fn add_achievement(&mut self, achievement_id: u32, name: String, group: AchievementGroup) -> AchievementResult {
        self.achievement.add_achievement(achievement_id, name, group)
    }

    /// Get an achievement by ID.
    pub fn get_achievement(&self, achievement_id: u32) -> Option<&AchievementData> {
        self.achievement.get_achievement(achievement_id)
    }

    /// Mark an achievement as complete.
    pub fn mark_achievement_complete(&mut self, achievement_id: u32) -> bool {
        self.achievement.mark_complete(achievement_id)
    }

    /// Claim an achievement reward.
    pub fn claim_achievement_reward(&mut self, achievement_id: u32) -> bool {
        self.achievement.claim_reward(achievement_id)
    }

    /// Register an achievement level.
    pub fn register_achievement_level(&mut self, level: AchievementLevel) -> bool {
        self.achievement.register_level(level)
    }

    /// Number of achievements.
    pub fn achievement_count(&self) -> usize {
        self.achievement.achievement_count()
    }

    /// Number of achievement levels.
    pub fn achievement_level_count(&self) -> usize {
        self.achievement.level_count()
    }

    // --- Attendance ------------------------------------------------------

    /// Add an attendance entry.
    pub fn add_attendance_entry(&mut self, entry: AttendanceEntry) -> bool {
        self.attendance.add_entry(entry)
    }

    /// Get attendance reward for a day.
    pub fn get_attendance_reward(&self, entry_index: usize, day: u32) -> AttendanceResult {
        self.attendance.get_reward(entry_index, day)
    }

    /// Number of attendance entries.
    pub fn attendance_entry_count(&self) -> usize {
        self.attendance.entry_count()
    }

    // --- Reputation ------------------------------------------------------

    /// Register a reputation entry.
    pub fn register_reputation(&mut self, entry: ReputationEntry) -> bool {
        self.reputation.register_reputation(entry)
    }

    /// Register a reputation group.
    pub fn register_reputation_group(&mut self, group: ReputationGroupEntry) -> bool {
        self.reputation.register_group(group)
    }

    /// Add reputation points.
    pub fn add_reputation_points(&mut self, reputation_id: i32, points: i64) -> ReputationResult {
        self.reputation.add_points(reputation_id, points)
    }

    /// Get reputation points.
    pub fn get_reputation_points(&self, reputation_id: i32) -> ReputationResult {
        self.reputation.get_points(reputation_id)
    }

    /// Number of reputation entries.
    pub fn reputation_count(&self) -> usize {
        self.reputation.reputation_count()
    }

    /// Number of reputation groups.
    pub fn reputation_group_count(&self) -> usize {
        self.reputation.group_count()
    }

    // --- RODEX -----------------------------------------------------------

    /// Send a RODEX message.
    pub fn rodex_send(&self) -> RodexResult {
        self.rodex.send()
    }

    /// Read a RODEX message.
    pub fn rodex_read(&self) -> RodexResult {
        self.rodex.read()
    }

    // --- @atcommands -----------------------------------------------------

    /// Register an @atcommand binding.
    pub fn register_atcommand(&mut self, binding: AtCommandBinding) -> bool {
        self.atcommand.register(binding)
    }

    /// Get an @atcommand binding.
    pub fn get_atcommand_binding(&self, command: &str) -> Option<&AtCommandBinding> {
        self.atcommand.get_binding(command)
    }

    /// Execute an @atcommand.
    pub fn execute_atcommand(&self, command: &str, player_level: i32) -> AtCommandResult {
        self.atcommand.execute(command, player_level)
    }

    /// Number of @atcommand bindings.
    pub fn atcommand_binding_count(&self) -> usize {
        self.atcommand.binding_count()
    }

    // --- Clear -----------------------------------------------------------

    /// Clear all quest system data (e.g. on player logout / map unload / DB reload).
    pub fn clear_all(&mut self) {
        self.quest.clear_all();
        self.achievement.clear_all();
        self.attendance.clear_all();
        self.reputation.clear_all();
        self.atcommand.clear_all();
        debug!("Cleared all quest system data");
    }
}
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

    // -----------------------------------------------------------------------
    // Quest tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_quest_add() {
        let mut controller = QuestController::new();
        let result = controller.add_quest("Test Quest".to_string());
        assert!(result.success);
        assert_eq!(result.response, QuestResponse::AddOk);
        assert_eq!(result.quest_id, 1);

        let quest = controller.get_quest(1).unwrap();
        assert_eq!(quest.name, "Test Quest");
        assert_eq!(quest.objective_count(), 0);
        assert_eq!(quest.drop_item_count(), 0);
    }

    #[test]
    fn test_quest_add_objective_and_drop() {
        let mut controller = QuestController::new();
        controller.add_quest("Test".to_string());

        let quest = controller.get_quest_mut(1).unwrap();
        quest.add_objective(QuestObjective {
            index: 1,
            mob_id: 1002,
            count: 10,
            min_level: 1,
            max_level: 100,
            map_id: 0,
        });
        quest.add_drop_item(QuestDropItem {
            mob_id: 0,
            item_id: ItemId(501),
            count: 1,
            rate: 5000,
        });

        let quest = controller.get_quest(1).unwrap();
        assert_eq!(quest.objective_count(), 1);
        assert_eq!(quest.drop_item_count(), 1);
        assert_eq!(quest.objectives[0].mob_id, 1002);
        assert_eq!(quest.drop_items[0].item_id, ItemId(501));
    }

    #[test]
    fn test_quest_delete() {
        let mut controller = QuestController::new();
        controller.add_quest("Test".to_string());
        assert!(controller.delete_quest(1));
        assert!(controller.get_quest(1).is_none());
        assert!(!controller.delete_quest(1));
    }

    #[test]
    fn test_quest_update_objective() {
        let mut controller = QuestController::new();
        controller.add_quest("Test".to_string());

        let quest = controller.get_quest_mut(1).unwrap();
        quest.add_objective(QuestObjective {
            index: 1,
            mob_id: 1002,
            count: 0,
            min_level: 1,
            max_level: 100,
            map_id: 0,
        });

        assert!(controller.update_objective(1, 1, 5));
        let quest = controller.get_quest(1).unwrap();
        assert_eq!(quest.objectives[0].count, 5);

        // Non-existent objective
        assert!(!controller.update_objective(1, 99, 5));

        // Non-existent quest
        assert!(!controller.update_objective(999, 1, 5));
    }

    #[test]
    fn test_quest_count() {
        let mut controller = QuestController::new();
        assert_eq!(controller.quest_count(), 0);
        controller.add_quest("Quest 1".to_string());
        controller.add_quest("Quest 2".to_string());
        assert_eq!(controller.quest_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Achievement tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_achievement_add() {
        let mut controller = AchievementController::new();
        let result = controller.add_achievement(1, "Test Achievement".to_string(), AchievementGroup::Battle);
        assert!(result.success);
        assert_eq!(result.response, AchievementResponse::AddOk);
        assert_eq!(result.achievement_id, 1);

        let achievement = controller.get_achievement(1).unwrap();
        assert_eq!(achievement.name, "Test Achievement");
        assert_eq!(achievement.group, AchievementGroup::Battle);
        assert!(!achievement.complete);
    }

    #[test]
    fn test_achievement_add_duplicate() {
        let mut controller = AchievementController::new();
        controller.add_achievement(1, "Test".to_string(), AchievementGroup::Battle);
        let result = controller.add_achievement(1, "Test 2".to_string(), AchievementGroup::Adventure);
        assert!(!result.success);
        assert_eq!(result.response, AchievementResponse::AddFailed);
    }

    #[test]
    fn test_achievement_add_target() {
        let mut controller = AchievementController::new();
        controller.add_achievement(1, "Test".to_string(), AchievementGroup::GetItem);

        let achievement = controller.get_achievement_mut(1).unwrap();
        achievement.add_target(1, AchievementTarget { mob: 1002, count: 50 });

        let achievement = controller.get_achievement(1).unwrap();
        assert_eq!(achievement.targets.len(), 1);
        assert_eq!(achievement.targets[&1].mob, 1002);
        assert_eq!(achievement.targets[&1].count, 50);
    }

    #[test]
    fn test_achievement_complete_and_claim() {
        let mut controller = AchievementController::new();
        controller.add_achievement(1, "Test".to_string(), AchievementGroup::Battle);

        let achievement = controller.get_achievement_mut(1).unwrap();
        achievement.set_reward(AchievementReward {
            item_id: ItemId(501),
            amount: 10,
            title_id: 1000,
            score: 100,
        });
        achievement.score = 100;

        assert!(controller.mark_complete(1));
        assert!(controller.claim_reward(1));

        let achievement = controller.get_achievement(1).unwrap();
        assert!(achievement.complete);
        assert!(achievement.reward_claimed);

        // Claim again should fail
        assert!(!controller.claim_reward(1));
    }

    #[test]
    fn test_achievement_register_level() {
        let mut controller = AchievementController::new();
        assert!(controller.register_level(AchievementLevel { level: 1, points: 100 }));
        assert!(!controller.register_level(AchievementLevel { level: 1, points: 200 })); // duplicate level

        let level = controller.get_level(1).unwrap();
        assert_eq!(level.points, 100);
    }

    #[test]
    fn test_achievement_count() {
        let mut controller = AchievementController::new();
        assert_eq!(controller.achievement_count(), 0);
        controller.add_achievement(1, "Ach 1".to_string(), AchievementGroup::None);
        controller.add_achievement(2, "Ach 2".to_string(), AchievementGroup::Party);
        assert_eq!(controller.achievement_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Attendance tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_attendance_add_and_get_reward() {
        let mut controller = AttendanceController::new();
        let entry = AttendanceEntry {
            start_date: 1,
            end_date: 30,
            rewards: vec![AttendanceReward {
                day: 1,
                item_id: ItemId(501),
            }],
        };
        assert!(controller.add_entry(entry));

        let result = controller.get_reward(0, 1);
        assert!(result.success);
        assert_eq!(result.day, 1);
        assert_eq!(result.item_id, Some(ItemId(501)));

        // Non-existent day
        let result = controller.get_reward(0, 2);
        assert!(!result.success);

        // Non-existent entry
        let result = controller.get_reward(99, 1);
        assert!(!result.success);
    }

    #[test]
    fn test_attendance_entry_count() {
        let mut controller = AttendanceController::new();
        assert_eq!(controller.entry_count(), 0);
        controller.add_entry(AttendanceEntry::new(1, 30));
        controller.add_entry(AttendanceEntry::new(31, 60));
        assert_eq!(controller.entry_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Reputation tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_reputation_register_and_add_points() {
        let mut controller = ReputationController::new();
        assert!(controller.register_reputation(ReputationEntry {
            reputation_id: 1,
            name: "Test Rep".to_string(),
            variable: "RepPoints1".to_string(),
            minimum: 0,
            maximum: 1000,
        }));

        let result = controller.add_points(1, 500);
        assert!(result.success);
        assert_eq!(result.points, 500);

        let result = controller.get_points(1);
        assert!(result.success);
        assert_eq!(result.points, 500);

        // Non-existent reputation
        let result = controller.add_points(999, 100);
        assert!(!result.success);
    }

    #[test]
    fn test_reputation_clamp() {
        let mut controller = ReputationController::new();
        assert!(controller.register_reputation(ReputationEntry {
            reputation_id: 1,
            name: "Test Rep".to_string(),
            variable: "RepPoints1".to_string(),
            minimum: 0,
            maximum: 100,
        }));

        // Add more than maximum -> clamped
        let result = controller.add_points(1, 200);
        assert!(result.success);
        assert_eq!(result.points, 100);

        // Add negative -> clamped to minimum
        let result = controller.add_points(1, -200);
        assert!(result.success);
        assert_eq!(result.points, 0);
    }

    #[test]
    fn test_reputation_register_group() {
        let mut controller = ReputationController::new();
        assert!(controller.register_group(ReputationGroupEntry {
            group_id: 1,
            script_name: "rep_group_1".to_string(),
            name: "Test Group".to_string(),
            reputation_ids: vec![1, 2, 3],
        }));

        let group = controller.get_group(1).unwrap();
        assert_eq!(group.name, "Test Group");
        assert_eq!(group.reputation_ids.len(), 3);
    }

    #[test]
    fn test_reputation_count() {
        let mut controller = ReputationController::new();
        assert_eq!(controller.reputation_count(), 0);
        assert_eq!(controller.group_count(), 0);

        controller.register_reputation(ReputationEntry {
            reputation_id: 1,
            name: "Rep 1".to_string(),
            variable: "RepPoints1".to_string(),
            minimum: 0,
            maximum: 100,
        });
        controller.register_group(ReputationGroupEntry {
            group_id: 1,
            script_name: "g1".to_string(),
            name: "Group 1".to_string(),
            reputation_ids: vec![],
        });
        assert_eq!(controller.reputation_count(), 1);
        assert_eq!(controller.group_count(), 1);
    }

    // -----------------------------------------------------------------------
    // RODEX tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_rodex_send_read() {
        let controller = RodexController::new();
        let send_result = controller.send();
        assert!(send_result.success);
        assert_eq!(send_result.response, RodexResponse::SendOk);

        let read_result = controller.read();
        assert!(read_result.success);
        assert_eq!(read_result.response, RodexResponse::ReadOk);
    }

    // -----------------------------------------------------------------------
    // AtCommand tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_atcommand_register_and_execute() {
        let mut controller = AtCommandController::new();
        assert!(controller.register(AtCommandBinding {
            command: "@heal".to_string(),
            npc_event: "heal::OnHeal".to_string(),
            level: 1,
            level2: 0,
        }));

        // Player has sufficient level
        let result = controller.execute("@heal", 99);
        assert!(result.success);
        assert_eq!(result.response, AtCommandResponse::Ok);

        // Player has insufficient level
        let result = controller.execute("@heal", 0);
        assert!(!result.success);
        assert_eq!(result.response, AtCommandResponse::InsufficientLevel);

        // Non-existent command
        let result = controller.execute("@unknown", 99);
        assert!(!result.success);
        assert_eq!(result.response, AtCommandResponse::NotFound);
    }

    #[test]
    fn test_atcommand_register_duplicate() {
        let mut controller = AtCommandController::new();
        assert!(controller.register(AtCommandBinding {
            command: "@heal".to_string(),
            npc_event: "heal::OnHeal".to_string(),
            level: 1,
            level2: 0,
        }));
        assert!(!controller.register(AtCommandBinding {
            command: "@heal".to_string(),
            npc_event: "heal::OnHeal2".to_string(),
            level: 1,
            level2: 0,
        })); // duplicate command
    }

    #[test]
    fn test_atcommand_count() {
        let mut controller = AtCommandController::new();
        assert_eq!(controller.binding_count(), 0);
        controller.register(AtCommandBinding {
            command: "@heal".to_string(),
            npc_event: "heal::OnHeal".to_string(),
            level: 1,
            level2: 0,
        });
        assert_eq!(controller.binding_count(), 1);
    }

    // -----------------------------------------------------------------------
    // QuestSystemController integration tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_quest_system_clear_all() {
        let mut controller = QuestSystemController::new();

        controller.add_quest("Quest".to_string());
        controller.add_achievement(1, "Ach".to_string(), AchievementGroup::Battle);
        controller.add_attendance_entry(AttendanceEntry::new(1, 30));
        controller.register_reputation(ReputationEntry {
            reputation_id: 1,
            name: "Rep".to_string(),
            variable: "RepPoints1".to_string(),
            minimum: 0,
            maximum: 100,
        });
        controller.register_atcommand(AtCommandBinding {
            command: "@heal".to_string(),
            npc_event: "heal::OnHeal".to_string(),
            level: 1,
            level2: 0,
        });

        assert_eq!(controller.quest_count(), 1);
        assert_eq!(controller.achievement_count(), 1);
        assert_eq!(controller.attendance_entry_count(), 1);
        assert_eq!(controller.reputation_count(), 1);
        assert_eq!(controller.atcommand_binding_count(), 1);

        controller.clear_all();

        assert_eq!(controller.quest_count(), 0);
        assert_eq!(controller.achievement_count(), 0);
        assert_eq!(controller.attendance_entry_count(), 0);
        assert_eq!(controller.reputation_count(), 0);
        assert_eq!(controller.atcommand_binding_count(), 0);
    }

    #[test]
    fn test_quest_system_default_is_empty() {
        let controller = QuestSystemController::default();
        assert_eq!(controller.quest_count(), 0);
        assert_eq!(controller.achievement_count(), 0);
        assert_eq!(controller.attendance_entry_count(), 0);
        assert_eq!(controller.reputation_count(), 0);
        assert_eq!(controller.atcommand_binding_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Serialization tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_quest_result_serialization() {
        let result = QuestResult {
            success: true,
            response: QuestResponse::AddOk,
            quest_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: QuestResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.quest_id, 1);
    }

    #[test]
    fn test_achievement_result_serialization() {
        let result = AchievementResult {
            success: true,
            response: AchievementResponse::AddOk,
            achievement_id: 1,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: AchievementResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.achievement_id, 1);
    }

    #[test]
    fn test_attendance_result_serialization() {
        let result = AttendanceResult {
            success: true,
            day: 5,
            item_id: Some(ItemId(501)),
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: AttendanceResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.day, 5);
        assert_eq!(deserialized.item_id, Some(ItemId(501)));
    }

    #[test]
    fn test_reputation_result_serialization() {
        let result = ReputationResult {
            success: true,
            reputation_id: 1,
            points: 500,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: ReputationResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.reputation_id, 1);
        assert_eq!(deserialized.points, 500);
    }

    #[test]
    fn test_atcommand_result_serialization() {
        let result = AtCommandResult {
            success: true,
            response: AtCommandResponse::Ok,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: AtCommandResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.response, AtCommandResponse::Ok);
    }
}
