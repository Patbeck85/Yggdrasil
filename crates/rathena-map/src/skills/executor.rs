//! SkillExecutor — wendet `SkillBehavior`-Effekte auf die Spielwelt an.
//!
//! Integriert `WorldDirectory`/`WorldMap` (SlotMap + Spatial Grid), `MapActor`
//! (für Ground-Skill-Units) und `ScDataManager` (Status-Änderungen).

use crate::{
    map_actor::MapActor,
    sc_data::{ScDataManager, ScEntry},
    skills::behavior::{ExecuteResult, SkillEffect},
    world_directory::ShardedWorldDirectory,
};
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::error::DbError;
use tracing::debug;

/// Wendet die Effekte eines ausgeführten Skills auf die Spielwelt an.
pub struct SkillExecutor<'a> {
    world: &'a ShardedWorldDirectory,
    sc_data: &'a ScDataManager,
    map_id: MapId,
}

impl<'a> SkillExecutor<'a> {
    /// Erstellt einen Executor für eine bestimmte Map.
    pub fn new(world: &'a ShardedWorldDirectory, sc_data: &'a ScDataManager, map_id: MapId) -> Self {
        Self { world, sc_data, map_id }
    }

    /// Wendet alle Effekte eines `ExecuteResult` an.
    ///
    /// `caster` ist die Entität, die den Skill wirkt (für `SelfBuff`).
    pub async fn apply_execute_result(&self, caster: EntityId, result: &ExecuteResult) -> Result<(), DbError> {
        if let ExecuteResult::Success { effects } = result {
            for effect in effects {
                self.apply_effect(caster, effect).await?;
            }
        }
        Ok(())
    }

    async fn apply_effect(&self, caster: EntityId, effect: &SkillEffect) -> Result<(), DbError> {
        match effect {
            SkillEffect::ApplyStatus {
                target,
                sc_type,
                level,
                duration_ms,
                value,
            } => {
                let entry = ScEntry::new(*sc_type, *level, *duration_ms, *value);
                self.sc_data.add_sc(*target, *sc_type, entry).await;
                debug!(
                    "SkillExecutor: ApplyStatus {:?} auf {} (lvl {}, {}ms)",
                    sc_type, target.0, level, duration_ms
                );
            }
            SkillEffect::RemoveStatus { target, sc_type } => {
                self.sc_data.remove_sc(*target, *sc_type).await;
                debug!("SkillExecutor: RemoveStatus {:?} von {}", sc_type, target.0);
            }
            SkillEffect::SelfBuff {
                sc_type,
                level,
                duration_ms,
                value,
            } => {
                let entry = ScEntry::new(*sc_type, *level, *duration_ms, *value);
                self.sc_data.add_sc(caster, *sc_type, entry).await;
                debug!(
                    "SkillExecutor: SelfBuff {:?} auf Caster {} (lvl {}, {}ms)",
                    sc_type, caster.0, level, duration_ms
                );
            }
            SkillEffect::CreateGroundUnit {
                center,
                unit_id,
                skill_level,
                duration_ms,
                radius_cells,
            } => {
                self.spawn_ground_unit(*center, *unit_id, *skill_level, *duration_ms, *radius_cells)
                    .await?;
            }
            SkillEffect::Damage { target, amount, .. } => {
                debug!(
                    "SkillExecutor: Damage {} auf {} (bereits durch BattleFormula berechnet)",
                    amount, target.0
                );
                // Die tatsächliche HP-Mutation erfolgt über das Character-Repository
                // auf Map-Server-Ebene; hier nur Protokollierung.
            }
            SkillEffect::Heal { target, amount } => {
                debug!(
                    "SkillExecutor: Heal {} auf {} (bereits durch BattleFormula berechnet)",
                    amount, target.0
                );
            }
        }
        Ok(())
    }

    /// Spawnt eine Ground-Skill-Unit als `MapActor` auf der aktuellen Map und
    /// registriert sie in `EntitySlotMap` (SlotMap) und dem `SpatialGrid`.
    async fn spawn_ground_unit(
        &self,
        center: GridCoord,
        unit_id: u16,
        _skill_level: u16,
        duration_ms: u32,
        _radius_cells: u16,
    ) -> Result<(), DbError> {
        let map = self
            .world
            .get_map(self.map_id)
            .await
            .ok_or_else(|| DbError::Config(format!("Map {} nicht gefunden", self.map_id.0)))?;

        let entity_id = EntityId(u32::from(unit_id).saturating_mul(1_000_000).saturating_add(duration_ms));
        let mut actor = MapActor::new(entity_id, self.map_id, format!("skill_unit_{}", unit_id));
        actor.set_position(center);
        map.add_actor(actor).await;
        debug!(
            "SkillExecutor: Ground-Unit {} (id {}) an {:?} auf Map {} gespawnt",
            unit_id, entity_id.0, center, self.map_id.0
        );
        Ok(())
    }
}
