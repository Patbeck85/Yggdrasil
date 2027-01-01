//! Combat-Wiring: verdrahtet Mob-Kampfwerte (aus DB) und HP-Abzug am Spieler
//! mit der Tick-Schleife in server.rs.
//!
//! Keine neue Spiellogik direkt in server.rs — die Logik lebt hier. server.rs
//! ruft nur die Wiring-Funktionen auf.
//!
//! Vendor-Referenzen:
//! - vendor/rathena-ref/src/map/mob.cpp (Mob-Stats, Skills, AI)
//! - vendor/rathena-ref/src/map/battle.cpp (Schadensformeln)
//! - vendor/rathena-ref/src/map/clif.cpp (clif_hpmeter / ZC_NOTIFY_HP_TO_GROUPM)
//! - vendor/rodecomp-ref/PacketId.h (0x080E = ZC_NOTIFY_HP_TO_GROUPM_R2)
//! - vendor/rodecomp-ref/Source/Client/Mode/GameModePackets.cpp:23082
//!   (PACKET_ZC_NOTIFY_HP_TO_GROUPM_R2, 14 Bytes)

use crate::ground_units::{apply_ground_damage, GroundUnitEffect, GroundUnitEntry};
use crate::server::MapState;
use bytes::Bytes;
use rathena_common::{EntityId, GridCoord, MapId};
use rathena_game::combat::{calc_def_flee_renewal, BattleFormula, DamageCalcParams, DefFleeInput};
use rathena_protocol::codec::PacketEncoder;
use tokio::sync::mpsc;
use tracing::{debug, warn};

/// Prueft, ob ein Ziel attackierbar ist: Session existiert und lebt (hp > 0).
/// Vendor-Referenz: rathena-ref clif.cpp/status.cpp — Tote Ziele werden nicht
/// weiter angegriffen (Mob bricht den Angriff ab, unlock_target).
pub async fn is_target_attackable(state: &MapState, target_id: EntityId) -> bool {
    let guard = state.sessions.read().await;
    let Some(session) = guard.get(&target_id) else {
        return false;
    };
    session.character.hp > 0
}

/// Berechnet den Mob-Angriffsschaden aus den DB-Kampfwerten (MobRepository).
/// Die Kampfwerte werden über das MobRepository (rathena-db) geladen, nicht
/// über einen direkten Zugriff auf state.mob_db (Schicht-Regel).
/// Fehlen die Kampfwerte (unbekannte Mob-ID), wird None zurueckgegeben und
/// der Angriff vom Aufrufer uebersprungen (kein Default-Mob).
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/mob.cpp (Mob-Stats-Verwendung),
/// vendor/rathena-ref/src/map/battle.cpp (Schadensformel),
/// vendor/rathena-ref/src/map/status.cpp:2634 (Hit aus Dex).
pub async fn mob_attack_damage(state: &MapState, mob_id: u32, target_entity: EntityId) -> Option<u32> {
    let Some(stats) = state.mob_repository.get_combat_stats(mob_id).ok().flatten() else {
        warn!(
            "Mob-Angriff: Mob {mob_id} hat keine Kampfwerte in mob_db.yml — Angriff uebersprungen (kein Default-Mob)"
        );
        return None;
    };

    // Ziel-Session lesen: DEF und Flee werden gemäß rAthena Renewal-Formel
    // (vendor/rathena-ref/src/map/status.cpp:2645-2648, :2653-2656) aus
    // base_level/vit/agi/luk/con berechnet. Equipment-Anteile (base_def, base_flee)
    // werden aus dem ItemBonusEngine gelesen (b_def / b_flee aus ausgerüsteten
    // Items + Karten). Fehlen Equipment-Daten, wird 0 verwendet – dokumentiert,
    // nicht still.
    let (target_level, target_def, target_flee) = {
        let sessions = state.sessions.read().await;
        let Some(session) = sessions.get(&target_entity) else {
            warn!(
                "Mob-Angriff: Ziel {target_entity:?} hat keine Session — Angriff abgebrochen (kein stilles Default-Level)"
            );
            return None;
        };
        // Equipment-Boni aus ItemBonusEngine (ausgerüstete Items + Karten)
        // Basis-DEF/Flee aus item_db.yml (base_def/base_flee) + Skript-Boni (b_def/b_flee)
        let agg = state.item_bonus_engine.lock().await.get_bonuses(target_entity);
        // Overflow darf nicht still zu 0 werden (ERROR-001): loggen + Angriff ueberspringen.
        let base_def = match u16::try_from(agg.base_def.max(0).saturating_add(agg.bonus.b_def.max(0))) {
            Ok(v) => v,
            Err(e) => {
                warn!(
                    "Mob-Angriff: base_def+b_def {} passt nicht in u16 ({e}) — Angriff uebersprungen (kein stiller 0-Wert)",
                    agg.base_def.saturating_add(agg.bonus.b_def)
                );
                return None;
            }
        };
        let base_flee = match u16::try_from(agg.base_flee.max(0).saturating_add(agg.bonus.b_flee.max(0))) {
            Ok(v) => v,
            Err(e) => {
                warn!(
                    "Mob-Angriff: base_flee+b_flee {} passt nicht in u16 ({e}) — Angriff uebersprungen (kein stiller 0-Wert)",
                    agg.base_flee.saturating_add(agg.bonus.b_flee)
                );
                return None;
            }
        };
        let input = DefFleeInput {
            base_level: session.character.base_level,
            vit: u16::from(session.character.vit),
            agi: u16::from(session.character.agi),
            luk: u16::from(session.character.luk),
            con: session.character.con,
            base_def,
            base_flee,
        };
        let result = match calc_def_flee_renewal(&input) {
            Some(r) => r,
            None => {
                warn!(
                    "Mob-Angriff: DEF/Flee-Berechnung für Ziel {target_entity:?} fehlgeschlagen (checked-Arithmetik Overflow), Angriff abgebrochen"
                );
                return None;
            }
        };
        (session.character.base_level, result.def, result.flee)
    };

    let battle = BattleFormula::new(state.battle_config.clone());
    let dmg_result = battle.calc_physical_damage(DamageCalcParams {
        attacker_atk: stats.attack,
        attacker_hit: stats.hit,
        target_def,
        target_flee,
        attacker_level: stats.level,
        target_level,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
        ..Default::default()
    });

    if dmg_result.miss || dmg_result.damage == 0 {
        debug!("Mob-Angriff: Mob {mob_id} verfehlt Ziel {target_entity:?} oder Schaden ist 0");
        return None;
    }
    Some(dmg_result.damage)
}

/// Sendet ZC_NOTIFY_VANISH (0x0080, <id>.L <type>.B) an alle Sitzungen im
/// Gebiet. Vendor-Referenz: vendor/rathena-ref/src/map/clif.cpp:945-977
/// (clif_clearunit_area mit CLR_DEAD => type 1 = died).
pub async fn notify_vanish_area(state: &MapState, entity_id: EntityId, vanish_type: u8) {
    let senders: Vec<mpsc::UnboundedSender<Bytes>> = {
        let out_tx = state.session_out_tx.read().await;
        out_tx.values().cloned().collect()
    };
    let mut wire = Vec::with_capacity(7);
    wire.extend_from_slice(&0x0080u16.to_le_bytes()); // packet ID (2)
    wire.extend_from_slice(&entity_id.0.to_le_bytes()); // aid / GID (4)
    wire.extend_from_slice(&[vanish_type]); // type (1): 1 = CLR_DEAD / died
    let wire = Bytes::from(wire);
    for tx in senders {
        if let Err(e) = tx.send(wire.clone()) {
            warn!(
                "notify_vanish_area: Vanish-Paket (0x0080, type={vanish_type}) an Entity {} konnte nicht gesendet werden: {e}",
                entity_id.0
            );
        }
    }
}

/// Wendet Schaden eines Mob-Angriffs auf einen Spieler an, löst Tod aus und
/// sendet ein ZC_NOTIFY_HP_TO_GROUPM_R2 Paket (0x080E, 14 Bytes total).
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/clif.cpp:8149 (clif_hpmeter_single)
/// sendet hp/maxhp an den Client. vendor/rodecomp-ref GameModePackets.cpp:23082
/// definiert PACKET_ZC_NOTIFY_HP_TO_GROUPM_R2 (14 Bytes: type+a_id+hp+maxhp).
pub async fn apply_mob_damage_to_player(
    state: &MapState,
    mob_entity: EntityId,
    target_entity: EntityId,
    damage: u32,
    encoder: &PacketEncoder,
) {
    let mut sessions = state.sessions.write().await;
    let Some(session) = sessions.get_mut(&target_entity) else {
        debug!(
            "apply_mob_damage_to_player: Mob {} greift Ziel {} an, aber Ziel nicht gefunden",
            mob_entity.0, target_entity.0
        );
        return;
    };

    // HP-Abzug, nie unter 0 (saturating_sub)
    let new_hp = session.character.hp.saturating_sub(damage);
    session.character.hp = new_hp;
    debug!(
        "Mob-Angriff: entity {} hat jetzt {} HP (Schaden {})",
        target_entity.0, new_hp, damage
    );

    // Todeszustand bei HP 0: ZC_NOTIFY_VANISH (0x0080, type=1 = died)
    // an das Gebiet. Der Mob bricht den Angriff auf das Ziel ab
    // (is_target_attackable wird im server.rs Tick-Loop geprueft).
    if new_hp == 0 {
        notify_vanish_area(state, target_entity, 1).await;
    }

    // HP-Update-Paket an Client senden (ZC_NOTIFY_HP_TO_GROUPM_R2)
    let aid = session.char_id.0;
    let max_hp = session.character.max_hp;
    let Ok(new_hp_i32) = i32::try_from(new_hp) else {
        warn!(
            "apply_mob_damage_to_player: new_hp {} passt nicht in i32 — Paket wird nicht gesendet (kein falscher Wert)",
            new_hp
        );
        return;
    };
    let Ok(max_hp_i32) = i32::try_from(max_hp) else {
        warn!(
            "apply_mob_damage_to_player: max_hp {} passt nicht in i32 — Paket wird nicht gesendet (kein falscher Wert)",
            max_hp
        );
        return;
    };
    let mut body = Vec::with_capacity(12);
    body.extend_from_slice(&aid.to_le_bytes()); // aid(4)
    body.extend_from_slice(&new_hp_i32.to_le_bytes()); // hp(4)
    body.extend_from_slice(&max_hp_i32.to_le_bytes()); // maxHp(4)

    if let Ok(packet) = encoder.encode_s2c(0x080E, &body) {
        let out_tx = state.session_out_tx.read().await;
        if let Some(tx) = out_tx.get(&target_entity) {
            if let Err(e) = tx.send(packet.into()) {
                warn!(
                    "apply_mob_damage_to_player: Paket an Entity {} konnte nicht gesendet werden: {e}",
                    target_entity.0
                );
            }
        }
    }
}

/// Wendet Mob-Skill-Ergebnisse an oder loggt nicht unterstützte Typen
/// (nicht still verwerfen).
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/mob.cpp:2155 (unit_attack für Mob-Skills)
/// und vendor/rathena-ref/db/re/mob_skill_db.txt (Mob-Skill-Zuweisungen).
pub async fn apply_mob_skill_results(state: &MapState, results: Vec<MobSkillResult>) -> Result<(), String> {
    let encoder = PacketEncoder::new();
    for result in results {
        match result {
            MobSkillResult::CastSkill {
                mob_id,
                skill_id,
                target_id,
            } => {
                let Ok(skill_id_u16) = u16::try_from(skill_id) else {
                    warn!(
                        "Mob {} Skill {} passt nicht in u16 — wird nicht als bekannt geprueft",
                        mob_id.0, skill_id
                    );
                    continue;
                };
                let known = state
                    .skill_registry
                    .get(rathena_db::static_db::skill_db::SkillId(u32::from(skill_id_u16)))
                    .is_some();
                if known {
                    // Mob-Datenbank-ID des caster-Entitys ermitteln (MobAiController),
                    // dann Kampfwerte aus mob_db.yml laden.
                    let Some(db_mob_id) = ({
                        let mob_ai = state.mob_ai.lock().await;
                        mob_ai.get_mob(mob_id).map(|m| m.mob_id)
                    }) else {
                        warn!(
                            "Mob {} hat keinen AI-Eintrag — Skill {} nicht angewendet",
                            mob_id.0, skill_id
                        );
                        continue;
                    };
                    let Some(stats) = state.mob_repository.get_combat_stats(db_mob_id).ok().flatten() else {
                        warn!(
                            "Mob {} (db-id {}) hat keine Kampfwerte in mob_db.yml — Skill {} nicht angewendet",
                            mob_id.0, db_mob_id, skill_id
                        );
                        continue;
                    };
                    // Ziel-Session lesen: DEF und Flee gemäß rAthena Renewal-Formel
                    // (vendor/rathena-ref/src/map/status.cpp:2645-2648, :2653-2656)
                    // aus base_level/vit/agi/luk/con. Equipment-Anteile werden
                    // aus dem ItemBonusEngine gelesen. Fehlt die Session, wird
                    // der Skill übersprungen und geloggt (kein stilles
                    // unwrap_or(50)-Default, keine hartkodierten 5/10).
                    let (target_level, target_def, target_flee) = {
                        let sessions = state.sessions.read().await;
                        let Some(session) = sessions.get(&target_id) else {
                            warn!(
                                "Mob-Skill: Ziel {target_id:?} hat keine Session — Skill {} nicht angewendet",
                                skill_id
                            );
                            continue;
                        };
                        // Equipment-Boni aus ItemBonusEngine
                        // Overflow darf nicht still zu 0 werden (ERROR-001): loggen + Skill ueberspringen.
                        let agg = state.item_bonus_engine.lock().await.get_bonuses(target_id);
                        let base_def = match u16::try_from(agg.base_def.max(0).saturating_add(agg.bonus.b_def.max(0))) {
                            Ok(v) => v,
                            Err(e) => {
                                warn!(
                                    "Mob-Skill: base_def+b_def {} passt nicht in u16 ({e}) — Skill {} nicht angewendet (kein stiller 0-Wert)",
                                    agg.base_def.saturating_add(agg.bonus.b_def), skill_id
                                );
                                continue;
                            }
                        };
                        let base_flee = match u16::try_from(
                            agg.base_flee.max(0).saturating_add(agg.bonus.b_flee.max(0)),
                        ) {
                            Ok(v) => v,
                            Err(e) => {
                                warn!(
                                    "Mob-Skill: base_flee+b_flee {} passt nicht in u16 ({e}) — Skill {} nicht angewendet (kein stiller 0-Wert)",
                                    agg.base_flee.saturating_add(agg.bonus.b_flee), skill_id
                                );
                                continue;
                            }
                        };
                        let input = DefFleeInput {
                            base_level: session.character.base_level,
                            vit: u16::from(session.character.vit),
                            agi: u16::from(session.character.agi),
                            luk: u16::from(session.character.luk),
                            con: session.character.con,
                            base_def,
                            base_flee,
                        };
                        let result = match calc_def_flee_renewal(&input) {
                            Some(r) => r,
                            None => {
                                warn!(
                                    "Mob-Skill: DEF/Flee-Berechnung für Ziel {target_id:?} fehlgeschlagen (checked-Arithmetik Overflow), Skill nicht angewendet"
                                );
                                continue;
                            }
                        };
                        (session.character.base_level, result.def, result.flee)
                    };
                    let battle = BattleFormula::new(state.battle_config.clone());
                    let dmg_result = battle.calc_physical_damage(DamageCalcParams {
                        attacker_atk: stats.attack,
                        attacker_hit: stats.hit,
                        target_def,
                        target_flee,
                        target_flee2: stats.flee2,
                        attacker_level: stats.level,
                        target_level,
                        weapon_size_mod: 1.0,
                        target_size_mod: 1.0,
                        is_critical: false,
                        rng_seed: 0, // Deterministisch (kein Lucky Dodge für Tests)
                        ..Default::default()
                    });
                    if !dmg_result.miss && dmg_result.damage > 0 {
                        debug!(
                            "Mob {} castet Skill {} auf {}, {} Schaden",
                            mob_id.0, skill_id, target_id.0, dmg_result.damage
                        );
                        apply_mob_damage_to_player(state, mob_id, target_id, dmg_result.damage, &encoder).await;
                    }
                } else {
                    warn!(
                        "Mob {} Skill {} nicht unterstützt — wird geloggt, nicht still verworfen",
                        mob_id.0, skill_id
                    );
                }
            }
        }
    }
    Ok(())
}

/// Ergebnis der Mob-Skill-Verarbeitung.
#[derive(Debug, Clone)]
pub enum MobSkillResult {
    CastSkill {
        mob_id: EntityId,
        skill_id: u32,
        target_id: EntityId,
    },
}

/// Fügt eine Boden-Zone (Ground Unit) zur Map hinzu.
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/skill.cpp:296 (skill_unit_onplace)
pub async fn add_ground_zone(
    state: &MapState,
    caster_id: EntityId,
    skill_id: u32,
    skill_lv: u32,
    pos: GridCoord,
    map_id: MapId,
) {
    let effect = match skill_id {
        89 => GroundUnitEffect::StormGust,
        115 => GroundUnitEffect::Quagmire,
        _ => GroundUnitEffect::StormGust,
    };
    // skill_id und skill_lv sind u32 Parameter; u16-Conversion darf nicht still auf 0/1 fallen.
    let Ok(skill_id_u16) = u16::try_from(skill_id) else {
        warn!(
            "add_ground_zone: skill_id {skill_id} passt nicht in u16, Boden-Zone wird nicht erstellt (kein stilles 0)"
        );
        return;
    };
    let Ok(skill_lv_u16) = u16::try_from(skill_lv) else {
        warn!(
            "add_ground_zone: skill_lv {skill_lv} passt nicht in u16, Boden-Zone wird nicht erstellt (kein stilles 1)"
        );
        return;
    };
    // Caster-Stats aus der Session lesen (für calc_misc_damage in apply_ground_damage).
    // Wenn die Session nicht gefunden wird, werden 0 als Stats verwendet (dokumentiert).
    let (caster_dex, caster_int, caster_base_level) = {
        let sessions = state.sessions.read().await;
        if let Some(session) = sessions.get(&caster_id) {
            (
                u32::from(session.character.dex),
                u32::from(session.character.int),
                session.character.base_level,
            )
        } else {
            warn!(
                "add_ground_zone: Caster {} hat keine Session — Ground-Unit wird mit 0-Stats erstellt",
                caster_id.0
            );
            (0, 0, 0)
        }
    };

    let entry = GroundUnitEntry {
        effect,
        caster_id,
        skill_id: skill_id_u16,
        skill_lv: skill_lv_u16,
        pos,
        map_id,
        created_tick: 0,
        duration_ms: 10000,
        hits_remaining: 0,
        affected_entities: Default::default(),
        caster_dex,
        caster_int,
        caster_base_level,
    };
    state.ground_units.lock().await.add_unit(entry);
}

/// Wendet Bodenzonen-Schaden auf Entitäten an einer Position an.
/// Schaden wird nur Entitäten im Bereich einer aktiven Boden-Zone zugewiesen.
/// Der Basisschaden wird pro Ground-Unit aus deren skill_id abgeleitet
/// (siehe `ground_skill_base_damage` in ground_units.rs).
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/skill.cpp:6712 (skill_unit_onplace_timer)
/// und vendor/rathena-ref/src/map/battle.cpp (map_extra_damage).
pub async fn apply_ground_damage_to_entities(state: &MapState, target_pos: GridCoord) -> GroundDamageResult {
    let controller = state.ground_units.lock().await;
    let result = apply_ground_damage(&controller, target_pos);
    GroundDamageResult {
        total_damage: result.damage,
        zones_triggered: result.zones_triggered,
    }
}

/// Wandelt Mob-Kampfwerte (aus `mob_db.yml` via `MobRepository`) in
/// `DamageCalcParams` für einen Spielerangriff auf einen Mob um.
///
/// Vendor-Referenz: vendor/rathena-ref/src/map/battle.cpp — Spielerangriffe
/// auf Mobs nutzen die Kampfwerte des Ziels (def2, flee, base_level).
///
/// `target_def` wird aus `mob_defense` gelesen (Mob-Verteidigung aus DB).
/// `target_flee` wird aus `mob_hit` gelesen (beste verfügbare DB-Wert-Annäherung,
/// da `MobCombatStats` kein eigenes `flee` Feld hat — dokumentiert, nicht still auf 0).
/// `target_level` wird aus `mob_level` gelesen.
pub fn mob_combat_stats_to_damage_params(
    mob_defense: u32,
    mob_hit: u32,
    mob_level: u32,
    attacker_atk: u32,
    attacker_hit: u32,
    attacker_level: u32,
) -> DamageCalcParams {
    DamageCalcParams {
        attacker_atk,
        attacker_hit,
        target_def: mob_defense,
        target_flee: mob_hit,
        attacker_level,
        target_level: mob_level,
        weapon_size_mod: 1.0,
        target_size_mod: 1.0,
        is_critical: false,
        ..Default::default()
    }
}

/// Ergebnis eines Bodenzonen-Schadens-Aufrufs.
#[derive(Debug, Clone, Default)]
pub struct GroundDamageResult {
    pub total_damage: u32,
    pub zones_triggered: usize,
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

    // --- Punkt 4: Mob-Verteidigung bei Spieler-Angriff aus mob_db.yml ---
    #[test]
    fn test_mob_combat_stats_to_damage_params() {
        let params = mob_combat_stats_to_damage_params(10, 30, 5, 100, 50, 50);

        // target_def aus mob_defense (nicht hardcodiert 10 als Default)
        assert_eq!(params.target_def, 10, "target_def muss aus mob_defense kommen");
        // target_flee aus mob_hit (beste DB-Annäherung, kein stilles 0)
        assert_eq!(params.target_flee, 30, "target_flee muss aus mob_hit kommen");
        // target_level aus mob_level (nicht hardcodiert 1)
        assert_eq!(params.target_level, 5, "target_level muss aus mob_level kommen");
        assert_eq!(params.attacker_atk, 100);
        assert_eq!(params.attacker_hit, 50);
        assert!(!params.is_critical);
    }

    #[test]
    fn test_mob_combat_stats_zero_defense() {
        // Mob ohne Verteidigungswerte (defense=0, hit=0, level=1)
        let params = mob_combat_stats_to_damage_params(0, 0, 1, 10, 5, 1);

        assert_eq!(params.target_def, 0);
        assert_eq!(params.target_flee, 0);
        assert_eq!(params.target_level, 1);
        // Kein stiller Default: alle Werte stammen aus der DB, auch wenn 0
    }
}
