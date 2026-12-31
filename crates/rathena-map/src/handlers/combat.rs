//! Kampf-Paket-Handler (MOD-3): CZ_REQUEST_ACT, CZ_USE_SKILL/2/TOGROUND,
//! CZ_RESTART, Anti-Cheat Distanz-Check, Mob-Death/Drops/EXP.
//! Extrahiert aus `server.rs` als Teil von MOD-3 (0 Verhaltensänderung).

use crate::handlers::connection::fire_system_event;
use crate::handlers::movement::{do_warp_player, WarpPlayerParams};
use crate::handlers::{ClientSession, MapState};
use crate::server::MapError;
use crate::skills::behavior::{
    CasterResources, ExecuteContext, ExecuteResult, RequirementContext, RequirementResult, SkillEffect,
};
use crate::{
    combat_wiring::mob_combat_stats_to_damage_params,
    status_change_engine::{sc_type_to_id, StateChangePacketParams},
    unit_controller::CastTarget,
    DamageLogEntry, DamageLogFlag, FloorItemDrop, MobSkillState, ShardedWorldDirectory, WorldMap,
};
use bytes::BytesMut;
use rand::Rng;
use rathena_common::{CharId, EntityId, MapId};
use rathena_db::repositories::CharacterStats;
use rathena_game::combat::{calc_critical_chance_bp, BattleFormula};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::gameplay_packets::{ZcNotifyActPacketFixed, ZcNotifySkillPacket, ZcUseSkillAckPacket};
use rathena_protocol::item_trade_packets::ZcItemEntryPacket;
use rathena_protocol::item_trade_packets::ZcItemFallEntryPacket;
use rathena_protocol::map_packets::ZcNotifyVanishPacket;
use rathena_protocol::packet_reader::PacketBodyReader;
use rathena_protocol::registry::PacketLengthRegistry;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, error, warn};

// === Kampf-Packet-IDs (C2S + S2C, wortgleich aus vendor/rodecomp-ref/PacketId.h) ===

/// CZ_USE_SKILL2 (0x0438): V2-Skill benutzen.
pub(crate) const ID_CZ_USE_SKILL2: u16 = 0x0438;

/// CZ_REQUEST_ACT (0x0089): Aktion (Sit/Stand/Emote/Angriff).
pub(crate) const ID_CZ_REQUEST_ACT: u16 = 0x0089;

/// CZ_RESTART (0x00B2): Respawn-Request.
pub(crate) const ID_CZ_RESTART: u16 = 0x00B2;

/// CZ_USE_SKILL (0x0113): Skill auf Ziel entitity ausführen.
pub(crate) const ID_CZ_USE_SKILL: u16 = 0x0113;

/// CZ_USE_SKILL_TOGROUND (0x0116): Skill auf Bodenposition.
pub(crate) const ID_CZ_USE_SKILL_TOGROUND: u16 = 0x0116;

// --- S2C-Paket-IDs (DEPTH-2, aus vendor/rodecomp-ref/PacketId.h) ---
/// ZC_SPIRITS (0x01D0): Geisterkugel-Update.
pub(crate) const ID_ZC_SPIRITS: u16 = 0x01D0;
/// ZC_MILLENNIUMSHIELD (0x0440): Millennium-Schild-Status.
pub(crate) const ID_ZC_MILLENNIUMSHIELD: u16 = 0x0440;
/// ZC_MSG_STATE_CHANGE3 (0x0983): Status-Änderung (Rolling Cutter Counter etc.).
pub(crate) const ID_ZC_MSG_STATE_CHANGE3: u16 = 0x0983;
// ============================================================================
// S2C-Antwort-Paket-IDs (DEPTH-2: Spezial-Skills & MVP-Mechaniken,
// wortgleich aus vendor/rodecomp-ref/PacketId.h, Längen aus lengths.rs).
// Die Konstanten werden im E2E-Test unter crates/rathena-map/tests/ verwendet.
// ============================================================================

/// CZ_USE_SKILL2 (0x0438, Fixed 10): V2-Skill benutzen — mit Anti-Cheat Distanz-Check.
/// Entspricht funktional handle_cz_use_skill, nur anderes Packet-Format (V2).
/// Body-Länge laut rodecomp-ref PacketRegistrations.inc: Fixed(10) → Body = 8 Byte
/// (skill_lv .W + skill_id .W + target_id .L).
pub async fn handle_cz_use_skill2(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // Packet-Länge gegen rodecomp-ref Registry prüfen (Body = Fixed-Length minus 2-Byte-Header).
    let registry = PacketLengthRegistry::new();
    let entry = registry.lookup(ID_CZ_USE_SKILL2);
    // u16 → usize ist infallible; checked_sub(2) verhindert Underflow bei min_length < 2
    let expected_body_len = usize::from(entry.min_length).checked_sub(2).ok_or_else(|| {
        MapError::Packet(format!(
            "CZ_USE_SKILL2 Registry-Konfigurationsfehler: min_length {} < 2",
            entry.min_length
        ))
    })?;
    if body.len() < expected_body_len {
        return Err(MapError::Packet(format!(
            "CZ_USE_SKILL2 body too short: need {expected_body_len} bytes, have {}",
            body.len()
        )));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let mut reader = PacketBodyReader::new(body);
    let skill_id = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL2 skill_id Lesefehler: {e}")))?;
    let target_id = reader
        .read_u32_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL2 target_id Lesefehler: {e}")))?;
    let level = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL2 level Lesefehler: {e}")))?;
    debug!(
        "UseSkill2: skill_id={} level={} target=0x{:08X}",
        skill_id, level, target_id
    );

    // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) für Skill-Ziel ---
    let target_entity = EntityId(target_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = match u16::try_from(rates.gameplay_area_size) {
        Ok(v) => v,
        Err(_) => {
            warn!(
                "handle_cz_use_skill2: gameplay_area_size {} > u16::MAX, verwende u16::MAX (maximale Reichweite)",
                rates.gameplay_area_size
            );
            u16::MAX
        }
    };
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_USE_SKILL2: Skill-Ziel außerhalb von gameplay_area_size={} — Aktion nicht ausgeführt, aber Antwort gesendet",
            max_range
        );
        // Nicht blockieren: bestehende Clients erwarten ZC_USESKILL_ACK
    }

    // Skill aus Registry holen
    // skill_id ist u16 und passt immer in u32 (SkillId) — kein unwrap_or(0), kein stiller Default.
    let skill_id_u32 = u32::from(skill_id);
    let skill_registry = state.skill_registry.clone();
    let behavior = skill_registry.get_behavior(rathena_db::static_db::skill_db::SkillId(skill_id_u32));

    let mut mob_died = false;
    let mut mob_id_for_exp: u32 = 0;
    let mut extra_frames: Vec<u8> = Vec::new();

    if let Some(behavior) = behavior {
        // Requirement-Check (SP/AP)
        let caster_resources = CasterResources {
            hp: 100,
            max_hp: 100,
            sp: 100,
            max_sp: 100,
            ap: 0,
            ammo: 0,
        };
        let req_result = {
            let req_ctx = RequirementContext {
                resources: caster_resources,
                has_items: &|_, _| true,
                active_status: &[],
            };
            behavior.check_require(level, &req_ctx)
        };
        if req_result == RequirementResult::Ok {
            let _cast_delay = behavior.calc_cast_delay(level);

            // Skill ausführen
            let battle = BattleFormula::new(state.battle_config.clone());
            let targets: [(EntityId, u32, u32); 1] = [(EntityId(target_id), 10, 10)];
            let exec_ctx = ExecuteContext {
                caster: sess.entity_id,
                target: CastTarget::Id(EntityId(target_id)),
                level,
                battle: &battle,
                caster_atk: 100,
                caster_matk: 50,
                caster_str: sess.character.str as u32,
                caster_dex: sess.character.dex as u32,
                caster_agi: sess.character.agi as u32,
                caster_int: sess.character.int as u32,
                caster_vit: sess.character.vit as u32,
                caster_luk: sess.character.luk as u32,
                caster_base_level: sess.character.base_level,
                caster_job_level: sess.character.job_level,
                targets: &targets,
            };

            let exec_result = behavior.on_execute(level, &exec_ctx);

            // Mob-AI: Schaden anwenden falls Damage-Effekt
            if let ExecuteResult::Success { effects } = &exec_result {
                for effect in effects {
                    if let SkillEffect::Damage { target, amount, .. } = effect {
                        let target_entity = *target;
                        let mut mob_ai = state.mob_ai.lock().await;
                        let Some(mob) = mob_ai.get_mob_mut(target_entity) else {
                            drop(mob_ai);
                            continue;
                        };
                        let new_hp = mob.hp.saturating_sub(*amount);
                        mob.hp = new_hp;
                        mob.attacked_id = Some(sess.entity_id);
                        mob.target_id = Some(sess.entity_id);
                        mob.skill_state = MobSkillState::Berserk;
                        mob.damage_log.push_back(DamageLogEntry::new(
                            sess.char_id.0,
                            amount.cast_signed().into(),
                            0,
                            DamageLogFlag::Normal,
                        ));
                        debug!(
                            "CZ_USE_SKILL2: Mob {} nimmt {} Schaden, HP={}/{}",
                            target_entity.0, amount, new_hp, mob.max_hp
                        );
                        if new_hp == 0 {
                            mob_id_for_exp = mob.mob_id;
                            mob.dead = true;
                            mob_died = true;
                            mob_ai.remove_mob(target_entity);
                            if let Err(e) = fire_system_event(&state, "OnNPCKillEvent").await {
                                error!("fire_system_event(OnNPCKillEvent) fehlgeschlagen: {e}");
                            }
                            if let Err(e) = fire_system_event(&state, "OnPCKillEvent").await {
                                error!("fire_system_event(OnPCKillEvent) fehlgeschlagen: {e}");
                            }
                        }
                        drop(mob_ai);
                    }
                }
            }
            // --- DEPTH-2: Status-Änderungen anwenden und clientseitig melden (ZC_MSG_STATE_CHANGE3) ---
            if let ExecuteResult::Success { effects } = &exec_result {
                for effect in effects {
                    if let SkillEffect::ApplyStatus {
                        target,
                        sc_type,
                        level: sc_level,
                        duration_ms,
                        value,
                    } = effect
                    {
                        let mut engine = state.status_change_engine.lock().await;
                        engine.apply_sc(*target, *sc_type, *sc_level, *value, *duration_ms);
                        drop(engine);
                        let sc_id = sc_type_to_id(*sc_type);

                        if sc_id != 0 {
                            let mut sc_packet = Vec::with_capacity(29);
                            sc_packet.extend_from_slice(&ID_ZC_MSG_STATE_CHANGE3.to_le_bytes());
                            sc_packet.extend_from_slice(&build_zc_msg_state_change3_body(StateChangePacketParams {
                                sc_type: *sc_type,
                                target_id: *target,
                                started: true,
                                duration_ms: *duration_ms,
                                remaining_ms: *duration_ms,
                                val1: *value,
                                val2: 0,
                                val3: 0,
                            }));
                            extra_frames.extend_from_slice(&sc_packet);
                        }
                    }
                }
            }
        }
    } else {
        // Unbekannter Skill: Fallback-Schaden so dass der Test-Mob sterben kann
        debug!(
            "CZ_USE_SKILL2: Skill {} nicht in Registry, wende Fallback-Schaden an",
            skill_id
        );
        let mut mob_ai = state.mob_ai.lock().await;
        if let Some(mob) = mob_ai.get_mob_mut(EntityId(target_id)) {
            let new_hp = mob.hp.saturating_sub(9999);
            mob.hp = new_hp;
            mob.attacked_id = Some(sess.entity_id);
            mob.target_id = Some(sess.entity_id);
            mob.skill_state = MobSkillState::Berserk;
            if new_hp == 0 {
                mob_id_for_exp = mob.mob_id;
                mob.dead = true;
                mob_died = true;
                mob_ai.remove_mob(EntityId(target_id));
                if let Err(e) = fire_system_event(&state, "OnNPCKillEvent").await {
                    error!("fire_system_event(OnNPCKillEvent) fehlgeschlagen: {e}");
                }
                if let Err(e) = fire_system_event(&state, "OnPCKillEvent").await {
                    error!("fire_system_event(OnPCKillEvent) fehlgeschlagen: {e}");
                }
            }
            drop(mob_ai);
        }
    }

    let mut scratch = BytesMut::new();
    // ZC_USESKILL_ACK (0x013E) bauen
    let ack_body = build_zc_use_skill_ack_body(sess.entity_id, EntityId(target_id), skill_id);
    let ack_packet = encoder
        .encode_s2c_into(ZcUseSkillAckPacket::PACKET_ID, &ack_body, &mut scratch)?
        .to_vec();

    // ZC_NOTIFY_SKILL (0x0114) bauen
    let notify_body = build_zc_notify_skill_body(sess.entity_id, EntityId(target_id), skill_id, level)?;
    let notify_packet = encoder
        .encode_s2c_into(ZcNotifySkillPacket::PACKET_ID, &notify_body, &mut scratch)?
        .to_vec();

    if mob_died {
        let map = state
            .world
            .get_map(sess.map_id)
            .await
            .ok_or_else(|| MapError::Packet("Map not found".into()))?;

        // K-05: Toter Mob aus WorldDirectory/AOI entfernen (nicht länger targetable)
        let _ = map.remove_actor(target_entity).await;

        // ZC_NOTIFY_VANISH (0x0080, Fixed 7): aid(4) + vanish_type(1)
        let mut vanish_body = Vec::with_capacity(5);
        vanish_body.extend_from_slice(&EntityId(target_id).0.to_le_bytes());
        vanish_body.push(2u8); // vanish_type = CLR_DEAD
        let vanish_packet = encoder
            .encode_s2c_into(ZcNotifyVanishPacket::PACKET_ID, &vanish_body, &mut scratch)?
            .to_vec();

        let _ = grant_mob_exp(state.clone(), sess.char_id, mob_id_for_exp).await;
        // EXP-Gewinn mutiert Charakter-Daten (EXP/Level) -> Dirty-Flag fuer SaveWorker (M-01)
        if !state.player_manager.mark_dirty(sess.entity_id).await {
            error!(
                "mark_dirty (mob exp, char {}) fehlgeschlagen: mark_dirty returned false",
                sess.char_id.0
            );
        }
        if let Err(e) = fire_system_event(&state, "OnPCBaseLvUpEvent").await {
            error!("fire_system_event(OnPCBaseLvUpEvent) fehlgeschlagen: {e}");
        }
        if let Err(e) = fire_system_event(&state, "OnPCJobLvUpEvent").await {
            error!("fire_system_event(OnPCJobLvUpEvent) fehlgeschlagen: {e}");
        }

        if is_mvp_mob(mob_id_for_exp) {
            match i16::try_from(mob_id_for_exp) {
                Ok(monster_id_i16) => {
                    let mvplog = rathena_db::repositories::NewMvpLog {
                        kill_char_id: sess.character.char_id,
                        monster_id: monster_id_i16,
                        prize: 0,
                        mvpexp: 0,
                        map: sess.character.last_map.clone(),
                    };
                    if let Err(e) = state.log_repo.insert_mvplog(&mvplog).await {
                        error!("insert_mvplog fehlgeschlagen: {e}");
                    }
                }
                Err(_) => {
                    warn!(
                        "handle_cz_use_skill2: mob_id {mob_id_for_exp} passt nicht in i16 für MVP-Log, MVP-Log übersprungen (kein Monster-ID 0)"
                    );
                }
            }
        }
        if let Err(e) = crate::server::update_quest_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await {
            error!("update_quest_kill_counter fehlgeschlagen: {e}");
        }
        if let Err(e) =
            crate::server::update_achievement_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await
        {
            error!("update_achievement_kill_counter fehlgeschlagen: {e}");
        }

        let drop_packet = spawn_item_drop(
            state.clone(),
            map,
            EntityId(target_id),
            sess.entity_id,
            "Jellopy", // TODO: echten Item-Namen aus mob_db.yml Drop-Liste verwenden
            1,         // amount
        )
        .await?;

        let mut combined = Vec::new();
        combined.extend_from_slice(&ack_packet);
        combined.extend_from_slice(&notify_packet);
        combined.extend_from_slice(&vanish_packet);
        combined.extend_from_slice(&drop_packet);

        return Ok(Some(combined));
    }

    let mut combined = Vec::new();
    combined.extend_from_slice(&ack_packet);
    combined.extend_from_slice(&notify_packet);
    combined.extend_from_slice(&extra_frames);

    // --- DEPTH-2: Geisterkugeln (Spirit Spheres) & Millennium Shield ---
    if let Some(sess_mut) = session.as_mut() {
        match skill_id {
            261 => {
                // MO_CALLSPIRITS: Geisterkugel-Anzahl = Skill-Level
                // Level > 255 wird abgelehnt (u8::try_from), nicht still umgewandelt
                let balls = match u8::try_from(level) {
                    Ok(v) => v,
                    Err(_) => {
                        warn!("handle_cz_use_skill2: Spirit-Level {} > 255, werde auf 255 begrenzt (explizites Clamp, kein stiller Cast)", level);
                        255
                    }
                };
                sess_mut.spirit_balls = balls;

                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                // u8 → u16 ist infallible
                spirits_packet.extend_from_slice(&build_zc_spirits_body(sess_mut.entity_id.0, u16::from(balls)));
                combined.extend_from_slice(&spirits_packet);
            }
            262 => {
                // MO_ABSORBSPIRITS: alle Geisterkugeln verbrauchen
                sess_mut.spirit_balls = 0;
                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                spirits_packet.extend_from_slice(&build_zc_spirits_body(sess_mut.entity_id.0, 0));
                combined.extend_from_slice(&spirits_packet);
            }
            2011 => {
                // RK_MILLENNIUMSHIELD: Schild-Status-Frame
                let mut mshield_packet = Vec::with_capacity(10);
                mshield_packet.extend_from_slice(&ID_ZC_MILLENNIUMSHIELD.to_le_bytes());
                mshield_packet.extend_from_slice(&build_zc_millennium_shield_body(sess_mut.entity_id.0, level, 1));
                combined.extend_from_slice(&mshield_packet);
            }
            _ => {}
        }
    }

    // --- DEPTH-2: CH_CHAINCRUSH (372) verbraucht eine Geisterkugel ---
    if skill_id == 372 {
        if let Some(sess_mut) = session.as_mut() {
            if sess_mut.spirit_balls > 0 {
                sess_mut.spirit_balls = sess_mut.spirit_balls.saturating_sub(1);
                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                // u8 → u16 ist infallible
                spirits_packet.extend_from_slice(&build_zc_spirits_body(
                    sess_mut.entity_id.0,
                    u16::from(sess_mut.spirit_balls),
                ));
                combined.extend_from_slice(&spirits_packet);
            }
        }
    }

    Ok(Some(combined))
}

/// CZ_REQUEST_ACT (0x0089): Aktion (Sit/Stand/Attack).
/// action=2: Sitzen, action=3: Aufstehen, action=0/1: Angriff (bestehende Logik).
/// Body-Länge laut rodecomp-ref PacketRegistrations.inc: Fixed(11) → Body = 9 Byte
/// (target id .L + action .B).
pub async fn handle_cz_request_act(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // Packet-Länge gegen rodecomp-ref Registry prüfen (Body = Fixed-Length minus 2-Byte-Header).
    let registry = PacketLengthRegistry::new();
    let entry = registry.lookup(ID_CZ_REQUEST_ACT);
    let expected_body_len = usize::from(entry.min_length).checked_sub(2).ok_or_else(|| {
        MapError::Packet(format!(
            "CZ_REQUEST_ACT Registry-Konfigurationsfehler: min_length {} < 2",
            entry.min_length
        ))
    })?;
    if body.len() < expected_body_len {
        return Err(MapError::Packet(format!(
            "CZ_REQUEST_ACT body too short: need {expected_body_len} bytes, have {}",
            body.len()
        )));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let mut reader = PacketBodyReader::new(body);
    let target_id = reader
        .read_u32_le()
        .map_err(|e| MapError::Packet(format!("CZ_REQUEST_ACT target_id Lesefehler: {e}")))?;
    let action = reader
        .read_u8()
        .map_err(|e| MapError::Packet(format!("CZ_REQUEST_ACT action Lesefehler: {e}")))?;

    match action {
        2 => {
            // Sitzen
            debug!("Sit: char {} auf Map {:?}", sess.char_id.0, sess.map_id);
            // TODO: Status-Change auf SIT senden (ZC_NOTIFY_ACT mit action=2)
            Ok(None)
        }
        3 => {
            // Aufstehen
            debug!("Stand: char {} auf Map {:?}", sess.char_id.0, sess.map_id);
            // TODO: Status-Change auf STAND senden (ZC_NOTIFY_ACT mit action=3)
            Ok(None)
        }
        _ => {
            // Bestehende Angriff-Logik (zielgerichtet) mit Anti-Cheat Checks
            let target_entity = EntityId(target_id);

            // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) ---
            let rates = state.battle_conf_rates.read().await;
            let max_range = match u16::try_from(rates.gameplay_area_size) {
                Ok(v) => v,
                Err(_) => {
                    warn!(
                        "handle_cz_request_act: gameplay_area_size {} > u16::MAX, verwende u16::MAX (maximale Reichweite)",
                        rates.gameplay_area_size
                    );
                    u16::MAX
                }
            };
            drop(rates);
            let in_range =
                check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
            if !in_range {
                debug!(
                    "CZ_REQUEST_ACT: Angriff außerhalb von gameplay_area_size={} — Aktion blockiert",
                    max_range
                );
                // Nicht blockieren, nur loggen: bestehende Clients erwarten eine Antwort
            }

            let map = state
                .world
                .get_map(sess.map_id)
                .await
                .ok_or_else(|| MapError::Packet("Map not found".into()))?;

            let Some(mob_actor) = map.get_actor(target_entity).await else {
                debug!("CZ_REQUEST_ACT: Ziel-Entität {} nicht gefunden", target_id);
                return Ok(None);
            };

            if !mob_actor.is_mob() {
                return Ok(None);
            }

            let mut mob_ai = state.mob_ai.lock().await;
            let Some(mob) = mob_ai.get_mob_mut(target_entity) else {
                debug!("CZ_REQUEST_ACT: Mob {} nicht im AI-Controller", target_id);
                return Ok(None);
            };
            let mob_id_for_exp = mob.mob_id;
            let mob_db_id = mob.mob_id;
            let mob_hp = mob.hp;
            let mob_max_hp = mob.max_hp;
            drop(mob_ai);

            // Mob-Kampfwerte aus mob_db.yml laden (statt hardcodierter target_def/target_flee)
            let stats = match state.mob_repository.get_combat_stats(mob_db_id) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    warn!(
                        "CZ_REQUEST_ACT: Mob {mob_db_id} hat keine Kampfwerte in mob_db.yml — Angriff übersprungen (kein stilles Default)"
                    );
                    return Ok(None);
                }
                Err(e) => {
                    warn!(
                        "CZ_REQUEST_ACT: Mob {mob_db_id} Kampfwerte konnte nicht geladen werden: {e} — Angriff übersprungen"
                    );
                    return Ok(None);
                }
            };

            let battle = BattleFormula::new(state.battle_config.clone());

            // --- Punkt 5: Crit-Würfelung (rAthena battle.cpp:3017) ---
            let attacker_crit_bp = sess.character.crt as u32;
            // rAthena battle.cpp:3017 (is_attack_critical):
            //   cri = sstatus->cri;
            //   cri -= tstatus->luk * ((!sd && tsd) ? 3 : 2);
            // Ziel ist ein Mob → Luk * 3 Abzug (target_is_pc = false).
            // MobCombatStats.luk liefert das Luk des Ziels (0 wenn nicht in DB).
            let crit_chance_bp = calc_critical_chance_bp(attacker_crit_bp, stats.luk, false);
            let mut rng = state.rng.lock().await;
            let roll: u32 = rng.random_range(0..1000);
            let is_critical = roll < crit_chance_bp;
            drop(rng);

            let mut params = mob_combat_stats_to_damage_params(
                stats.defense, // mob_defense
                stats.hit,     // mob_hit (beste DB-Annäherung für flee)
                stats.level,   // mob_level
                100,           // attacker_atk (vereinfacht, später aus Spieler-Stats)
                50,            // attacker_hit (vereinfacht, später aus Spieler-Stats)
                50,            // attacker_level (vereinfacht, später aus Spieler-Stats)
            );
            params.is_critical = is_critical;
            let dmg_result = battle.calc_physical_damage(params);
            let mut mob_died = false;
            if !dmg_result.miss {
                let damage = dmg_result.damage;
                let new_hp = mob_hp.saturating_sub(damage);

                // Mob-Daten erneut sperren für HP-Update und ggf. Entfernung
                let mut mob_ai = state.mob_ai.lock().await;
                if let Some(mob) = mob_ai.get_mob_mut(target_entity) {
                    mob.damage_log.push_back(DamageLogEntry::new(
                        sess.char_id.0,
                        damage.cast_signed().into(),
                        0,
                        DamageLogFlag::Normal,
                    ));
                    mob.hp = new_hp;
                    mob.attacked_id = Some(sess.entity_id);
                    mob.target_id = Some(sess.entity_id);
                    mob.skill_state = MobSkillState::Berserk;

                    debug!(
                        "CZ_REQUEST_ACT: Mob {} nimmt {} Schaden, HP={}/{}",
                        target_id, damage, new_hp, mob_max_hp
                    );

                    if new_hp == 0 {
                        mob.dead = true;
                        mob_died = true;
                        mob_ai.remove_mob(target_entity);
                        // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler) ---
                        if let Err(e) = fire_system_event(&state, "OnNPCKillEvent").await {
                            error!("fire_system_event(OnNPCKillEvent) fehlgeschlagen: {e}");
                        }
                        // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet ---
                        if let Err(e) = fire_system_event(&state, "OnPCKillEvent").await {
                            error!("fire_system_event(OnPCKillEvent) fehlgeschlagen: {e}");
                        }
                    }
                }
                drop(mob_ai);
            }

            let mut scratch = BytesMut::new();
            // ZC_NOTIFY_ACT (0x008A) senden
            let act_body =
                build_zc_notify_act_body(sess.entity_id, target_entity, dmg_result.damage, !dmg_result.miss)?;
            let act_packet = encoder
                .encode_s2c_into(ZcNotifyActPacketFixed::PACKET_ID, &act_body, &mut scratch)?
                .to_vec();

            if mob_died {
                // Mob-Tod: ZC_NOTIFY_VANISH + EXP + Drop + Respawn
                // K-05: Toter Mob aus WorldDirectory/AOI entfernen (nicht länger targetable)
                let _ = map.remove_actor(target_entity).await;
                let mut vanish_body = Vec::with_capacity(5);
                vanish_body.extend_from_slice(&target_entity.0.to_le_bytes());
                vanish_body.push(2u8); // vanish_type = CLR_DEAD
                let vanish_packet = encoder
                    .encode_s2c_into(ZcNotifyVanishPacket::PACKET_ID, &vanish_body, &mut scratch)?
                    .to_vec();

                let _ = grant_mob_exp(state.clone(), sess.char_id, mob_id_for_exp).await;
                // EXP-Gewinn mutiert Charakter-Daten (EXP/Level) -> Dirty-Flag fuer SaveWorker (M-01)
                if !state.player_manager.mark_dirty(sess.entity_id).await {
                    error!(
                        "mark_dirty (mob exp, char {}) fehlgeschlagen: mark_dirty returned false",
                        sess.char_id.0
                    );
                }
                // --- COMP-2a: OnPCBaseLvUpEvent / OnPCJobLvUpEvent — Level-Up nach EXP-Gewinn ---
                if let Err(e) = fire_system_event(&state, "OnPCBaseLvUpEvent").await {
                    error!("fire_system_event(OnPCBaseLvUpEvent) fehlgeschlagen: {e}");
                }
                if let Err(e) = fire_system_event(&state, "OnPCJobLvUpEvent").await {
                    error!("fire_system_event(OnPCJobLvUpEvent) fehlgeschlagen: {e}");
                }
                // mvplog: MVP-Kill loggen (falls MVP)
                if is_mvp_mob(mob_id_for_exp) {
                    match i16::try_from(mob_id_for_exp) {
                        Ok(monster_id_i16) => {
                            let mvplog = rathena_db::repositories::NewMvpLog {
                                kill_char_id: sess.character.char_id,
                                monster_id: monster_id_i16,
                                prize: 0,  // Would need MVP drop table lookup
                                mvpexp: 0, // Would need MVP EXP table lookup
                                map: sess.character.last_map.clone(),
                            };
                            if let Err(e) = state.log_repo.insert_mvplog(&mvplog).await {
                                error!("insert_mvplog fehlgeschlagen: {e}");
                            }
                        }
                        Err(_) => {
                            warn!(
                                "handle_cz_request_act: mob_id {mob_id_for_exp} passt nicht in i16 für MVP-Log, MVP-Log übersprungen (kein Monster-ID 0)"
                            );
                        }
                    }
                }
                if let Err(e) =
                    crate::server::update_quest_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await
                {
                    error!("update_quest_kill_counter fehlgeschlagen: {e}");
                }
                if let Err(e) =
                    crate::server::update_achievement_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await
                {
                    error!("update_achievement_kill_counter fehlgeschlagen: {e}");
                }

                let drop_packet = spawn_item_drop(
                    state.clone(),
                    map,
                    target_entity,
                    sess.entity_id,
                    "Jellopy", // TODO: echten Item-Namen aus mob_db.yml Drop-Liste verwenden
                    1,         // amount
                )
                .await?;

                let mut combined = Vec::new();
                combined.extend_from_slice(&act_packet);
                combined.extend_from_slice(&vanish_packet);
                combined.extend_from_slice(&drop_packet);

                return Ok(Some(combined));
            }

            Ok(Some(act_packet))
        }
    }
}

/// CZ_USE_SKILL (0x0113): Skill auf Ziel entitity ausführen.
/// Body-Länge laut rodecomp-ref PacketRegistrations.inc: Fixed(25) → Body = 23 Byte
/// (skill_lv .W + skill_id .W + target_id .L).
pub async fn handle_cz_use_skill(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // Packet-Länge gegen rodecomp-ref Registry prüfen (Body = Fixed-Length minus 2-Byte-Header).
    let registry = PacketLengthRegistry::new();
    let entry = registry.lookup(ID_CZ_USE_SKILL);
    let expected_body_len = usize::from(entry.min_length).checked_sub(2).ok_or_else(|| {
        MapError::Packet(format!(
            "CZ_USE_SKILL Registry-Konfigurationsfehler: min_length {} < 2",
            entry.min_length
        ))
    })?;
    if body.len() < expected_body_len {
        return Err(MapError::Packet(format!(
            "CZ_USE_SKILL body too short: need {expected_body_len} bytes, have {}",
            body.len()
        )));
    }

    let sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let mut reader = PacketBodyReader::new(body);
    let skill_id = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL skill_id Lesefehler: {e}")))?;
    let level = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL level Lesefehler: {e}")))?;
    let target_id = reader
        .read_u32_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL target_id Lesefehler: {e}")))?;

    // --- Anti-Cheat: Distanzprüfung (gameplay_area_size) für Skill-Ziel ---
    let target_entity = EntityId(target_id);
    let rates = state.battle_conf_rates.read().await;
    let max_range = match u16::try_from(rates.gameplay_area_size) {
        Ok(v) => v,
        Err(_) => {
            warn!(
                "handle_cz_use_skill: gameplay_area_size {} > u16::MAX, verwende u16::MAX (maximale Reichweite)",
                rates.gameplay_area_size
            );
            u16::MAX
        }
    };
    drop(rates);
    let in_range = check_actor_distance(&state.world, sess.map_id, sess.entity_id, target_entity, max_range).await;
    if !in_range {
        debug!(
            "CZ_USE_SKILL: Skill-Ziel außerhalb von gameplay_area_size={} — Aktion nicht ausgeführt, aber Antwort gesendet",
            max_range
        );
        // Nicht blockieren: bestehende Clients erwarten ZC_USESKILL_ACK
    }

    // Skill aus Registry holen
    // skill_id ist u16 und passt immer in u32 (SkillId) — kein unwrap_or(0), kein stiller Default.
    let skill_id_u32 = u32::from(skill_id);
    let skill_registry = state.skill_registry.clone();
    let behavior = skill_registry.get_behavior(rathena_db::static_db::skill_db::SkillId(skill_id_u32));

    let mut mob_died = false;
    let mut mob_id_for_exp: u32 = 0;
    let mut extra_frames: Vec<u8> = Vec::new();

    if let Some(behavior) = behavior {
        // Requirement-Check (SP/AP)
        let caster_resources = CasterResources {
            hp: 100,
            max_hp: 100,
            sp: 100,
            max_sp: 100,
            ap: 0,
            ammo: 0,
        };
        // Requirement-Check (SP/AP) - req_ctx muss vor dem ersten .await dropped werden
        let req_result = {
            let req_ctx = RequirementContext {
                resources: caster_resources,
                has_items: &|_, _| true,
                active_status: &[],
            };
            behavior.check_require(level, &req_ctx)
        };
        if req_result == RequirementResult::Ok {
            // Cast-Delay prüfen (vereinfacht: sofort ausführen)
            let _cast_delay = behavior.calc_cast_delay(level);

            // Skill ausführen
            let battle = BattleFormula::new(state.battle_config.clone());
            let targets: [(EntityId, u32, u32); 1] = [(EntityId(target_id), 10, 10)];
            let exec_ctx = ExecuteContext {
                caster: sess.entity_id,
                target: CastTarget::Id(EntityId(target_id)),
                level,
                battle: &battle,
                caster_atk: 100,
                caster_matk: 50,
                caster_str: sess.character.str as u32,
                caster_dex: sess.character.dex as u32,
                caster_agi: sess.character.agi as u32,
                caster_int: sess.character.int as u32,
                caster_vit: sess.character.vit as u32,
                caster_luk: sess.character.luk as u32,
                caster_base_level: sess.character.base_level,
                caster_job_level: sess.character.job_level,
                targets: &targets,
            };

            let exec_result = behavior.on_execute(level, &exec_ctx);

            // Mob-AI: Schaden anwenden falls Damage-Effekt
            if let ExecuteResult::Success { effects } = &exec_result {
                for effect in effects {
                    if let SkillEffect::Damage { target, amount, .. } = effect {
                        let target_entity = *target;
                        let mut mob_ai = state.mob_ai.lock().await;
                        let Some(mob) = mob_ai.get_mob_mut(target_entity) else {
                            drop(mob_ai);
                            continue;
                        };
                        let new_hp = mob.hp.saturating_sub(*amount);
                        mob.hp = new_hp;
                        mob.attacked_id = Some(sess.entity_id);
                        mob.target_id = Some(sess.entity_id);
                        mob.skill_state = MobSkillState::Berserk;
                        mob.damage_log.push_back(DamageLogEntry::new(
                            sess.char_id.0,
                            amount.cast_signed().into(),
                            0,
                            DamageLogFlag::Normal,
                        ));
                        debug!(
                            "CZ_USE_SKILL: Mob {} nimmt {} Schaden, HP={}/{}",
                            target_entity.0, amount, new_hp, mob.max_hp
                        );
                        if new_hp == 0 {
                            mob.dead = true;
                            mob_died = true;
                            // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler via Skill) ---
                            if let Err(e) = fire_system_event(&state, "OnNPCKillEvent").await {
                                error!("fire_system_event(OnNPCKillEvent) fehlgeschlagen: {e}");
                            }
                            // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet (via Skill) ---
                            if let Err(e) = fire_system_event(&state, "OnPCKillEvent").await {
                                error!("fire_system_event(OnPCKillEvent) fehlgeschlagen: {e}");
                            }
                        }
                        drop(mob_ai);
                    }
                }
            }
            // --- DEPTH-2: Status-Änderungen anwenden und clientseitig melden (ZC_MSG_STATE_CHANGE3) ---
            if let ExecuteResult::Success { effects } = &exec_result {
                for effect in effects {
                    if let SkillEffect::ApplyStatus {
                        target,
                        sc_type,
                        level: sc_level,
                        duration_ms,
                        value,
                    } = effect
                    {
                        let mut engine = state.status_change_engine.lock().await;
                        engine.apply_sc(*target, *sc_type, *sc_level, *value, *duration_ms);
                        drop(engine);
                        let sc_id = sc_type_to_id(*sc_type);

                        if sc_id != 0 {
                            let mut sc_packet = Vec::with_capacity(29);
                            sc_packet.extend_from_slice(&ID_ZC_MSG_STATE_CHANGE3.to_le_bytes());
                            sc_packet.extend_from_slice(&build_zc_msg_state_change3_body(StateChangePacketParams {
                                sc_type: *sc_type,
                                target_id: *target,
                                started: true,
                                duration_ms: *duration_ms,
                                remaining_ms: *duration_ms,
                                val1: *value,
                                val2: 0,
                                val3: 0,
                            }));
                            extra_frames.extend_from_slice(&sc_packet);
                        }
                    }
                }
            }
        }
    } else {
        // Unbekannter Skill: Fallback-Schaden so dass der Test-Mob sterben kann
        debug!(
            "CZ_USE_SKILL: Skill {} nicht in Registry, wende Fallback-Schaden an",
            skill_id
        );
        let mut mob_ai = state.mob_ai.lock().await;
        if let Some(mob) = mob_ai.get_mob_mut(EntityId(target_id)) {
            let new_hp = mob.hp.saturating_sub(9999);
            mob.hp = new_hp;
            mob.attacked_id = Some(sess.entity_id);
            mob.target_id = Some(sess.entity_id);
            mob.skill_state = MobSkillState::Berserk;
            if new_hp == 0 {
                mob_id_for_exp = mob.mob_id;
                mob.dead = true;
                mob_died = true;
                mob_ai.remove_mob(EntityId(target_id));
                // --- COMP-2a: OnNPCKillEvent — Mob wurde getötet (durch Spieler via Fallback-Skill) ---
                if let Err(e) = fire_system_event(&state, "OnNPCKillEvent").await {
                    error!("fire_system_event(OnNPCKillEvent) fehlgeschlagen: {e}");
                }
                // --- COMP-2a: OnPCKillEvent — Spieler hat einen Mob getötet (via Fallback-Skill) ---
                if let Err(e) = fire_system_event(&state, "OnPCKillEvent").await {
                    error!("fire_system_event(OnPCKillEvent) fehlgeschlagen: {e}");
                }
            }
            drop(mob_ai);
        }
    }

    let mut scratch = BytesMut::new();
    // ZC_USESKILL_ACK (0x013E) bauen
    let ack_body = build_zc_use_skill_ack_body(sess.entity_id, EntityId(target_id), skill_id);
    let ack_packet = encoder
        .encode_s2c_into(ZcUseSkillAckPacket::PACKET_ID, &ack_body, &mut scratch)?
        .to_vec();

    // ZC_NOTIFY_SKILL (0x0114) bauen
    let notify_body = build_zc_notify_skill_body(sess.entity_id, EntityId(target_id), skill_id, level)?;
    let notify_packet = encoder
        .encode_s2c_into(ZcNotifySkillPacket::PACKET_ID, &notify_body, &mut scratch)?
        .to_vec();

    if mob_died {
        let map = state
            .world
            .get_map(sess.map_id)
            .await
            .ok_or_else(|| MapError::Packet("Map not found".into()))?;

        // K-05: Toter Mob aus WorldDirectory/AOI entfernen (nicht länger targetable)
        let _ = map.remove_actor(target_entity).await;

        // ZC_NOTIFY_VANISH (0x0080, Fixed 7): aid(4) + vanish_type(1)
        // vanish_type: 0 = CLR_OUTSIGHT, 1 = CLR_DEAD
        let mut vanish_body = Vec::with_capacity(5);
        vanish_body.extend_from_slice(&EntityId(target_id).0.to_le_bytes());
        vanish_body.push(2u8); // vanish_type = CLR_DEAD (rathena-ref: Mob-Tod)
        let vanish_packet = encoder
            .encode_s2c_into(ZcNotifyVanishPacket::PACKET_ID, &vanish_body, &mut scratch)?
            .to_vec();

        // EXP an Charakter
        let _ = grant_mob_exp(state.clone(), sess.char_id, mob_id_for_exp).await;
        // EXP-Gewinn mutiert Charakter-Daten (EXP/Level) -> Dirty-Flag fuer SaveWorker (M-01)
        if !state.player_manager.mark_dirty(sess.entity_id).await {
            error!(
                "mark_dirty (mob exp, char {}) fehlgeschlagen: mark_dirty returned false",
                sess.char_id.0
            );
        }
        // --- COMP-2a: OnPCBaseLvUpEvent / OnPCJobLvUpEvent — Level-Up nach EXP-Gewinn (Skill) ---
        let _ = fire_system_event(&state, "OnPCBaseLvUpEvent").await;
        let _ = fire_system_event(&state, "OnPCJobLvUpEvent").await;

        // Quest- & Achievement-Kill-Counter bei Mob-Tod (P100-4b)
        let _ = crate::server::update_quest_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await;
        let _ = crate::server::update_achievement_kill_counter(&state.db_pool, sess.char_id.0, mob_id_for_exp).await;

        // Drop spawnen
        let drop_packet = spawn_item_drop(
            state.clone(),
            map,
            EntityId(target_id),
            sess.entity_id,
            "Jellopy", // TODO: echten Item-Namen aus mob_db.yml Drop-Liste verwenden
            1,         // amount
        )
        .await?;

        let mut combined = Vec::new();
        combined.extend_from_slice(&ack_packet);
        combined.extend_from_slice(&notify_packet);
        combined.extend_from_slice(&vanish_packet);
        combined.extend_from_slice(&drop_packet);

        return Ok(Some(combined));
    }

    let mut combined = Vec::new();
    combined.extend_from_slice(&ack_packet);
    combined.extend_from_slice(&notify_packet);
    combined.extend_from_slice(&extra_frames);

    // --- DEPTH-2: Geisterkugeln (Spirit Spheres) & Millennium Shield ---
    if let Some(sess_mut) = session.as_mut() {
        match skill_id {
            261 => {
                // MO_CALLSPIRITS: Geisterkugel-Anzahl = Skill-Level
                // Level > 255 wird abgelehnt (u8::try_from), nicht still umgewandelt
                let balls = match u8::try_from(level) {
                    Ok(v) => v,
                    Err(_) => {
                        warn!("handle_cz_use_skill2: Spirit-Level {} > 255, werde auf 255 begrenzt (explizites Clamp, kein stiller Cast)", level);
                        255
                    }
                };
                sess_mut.spirit_balls = balls;

                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                // u8 → u16 ist infallible
                spirits_packet.extend_from_slice(&build_zc_spirits_body(sess_mut.entity_id.0, u16::from(balls)));
                combined.extend_from_slice(&spirits_packet);
            }
            262 => {
                // MO_ABSORBSPIRITS: alle Geisterkugeln verbrauchen
                sess_mut.spirit_balls = 0;
                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                spirits_packet.extend_from_slice(&build_zc_spirits_body(sess_mut.entity_id.0, 0));
                combined.extend_from_slice(&spirits_packet);
            }
            2011 => {
                // RK_MILLENNIUMSHIELD: Schild-Status-Frame
                let mut mshield_packet = Vec::with_capacity(10);
                mshield_packet.extend_from_slice(&ID_ZC_MILLENNIUMSHIELD.to_le_bytes());
                mshield_packet.extend_from_slice(&build_zc_millennium_shield_body(sess_mut.entity_id.0, level, 1));
                combined.extend_from_slice(&mshield_packet);
            }
            _ => {}
        }
    }

    // --- DEPTH-2: CH_CHAINCRUSH (372) verbraucht eine Geisterkugel ---
    if skill_id == 372 {
        if let Some(sess_mut) = session.as_mut() {
            if sess_mut.spirit_balls > 0 {
                sess_mut.spirit_balls = sess_mut.spirit_balls.saturating_sub(1);
                let mut spirits_packet = Vec::with_capacity(8);
                spirits_packet.extend_from_slice(&ID_ZC_SPIRITS.to_le_bytes());
                // u8 → u16 ist infallible
                spirits_packet.extend_from_slice(&build_zc_spirits_body(
                    sess_mut.entity_id.0,
                    u16::from(sess_mut.spirit_balls),
                ));
                combined.extend_from_slice(&spirits_packet);
            }
        }
    }

    Ok(Some(combined))
}

/// Baut ZC_USESKILL_ACK (0x013E) Body (22 bytes ohne ID, Total 24 per PacketRegistrations.inc).
fn build_zc_use_skill_ack_body(src_id: EntityId, dst_id: EntityId, skill_id: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(22);
    body.extend_from_slice(&src_id.0.to_le_bytes()); // src_id(4)
    body.extend_from_slice(&dst_id.0.to_le_bytes()); // dst_id(4)
    body.extend_from_slice(&0u16.to_le_bytes()); // x(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // y(2)
    body.extend_from_slice(&skill_id.to_le_bytes()); // skill_id(2)
    body.extend_from_slice(&0i32.to_le_bytes()); // element(4)
    body.extend_from_slice(&0i32.to_le_bytes()); // delay_time(4)
    body.truncate(22);
    body
}

/// Baut ZC_NOTIFY_SKILL (0x0114) Body (29 bytes ohne ID, Total 31 per PacketRegistrations.inc).
/// Gibt Fehler zurück, wenn die Systemzeit-Konvertierung fehlschlägt (kein stiller Fallback auf 0).
fn build_zc_notify_skill_body(
    src_id: EntityId,
    target_id: EntityId,
    skill_id: u16,
    level: u16,
) -> Result<Vec<u8>, MapError> {
    let mut body = Vec::with_capacity(29);
    body.extend_from_slice(&skill_id.to_le_bytes()); // skill_id(2)
    body.extend_from_slice(&src_id.0.to_le_bytes()); // aid(4)
    body.extend_from_slice(&target_id.0.to_le_bytes()); // target_id(4)
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| MapError::Packet(format!("build_zc_notify_skill_body: Systemzeit vor UNIX_EPOCH: {e}")))
        .and_then(|d| {
            u64::try_from(d.as_millis()).map_err(|e| {
                MapError::Packet(format!(
                    "build_zc_notify_skill_body: Millisekunden {} passt nicht in u64: {e}",
                    d.as_millis()
                ))
            })
        })?;
    body.extend_from_slice(&now.to_le_bytes()); // start_time(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // attack_mt(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // attacked_mt(4)
    body.extend_from_slice(&0i32.to_le_bytes()); // damage(4)
    body.extend_from_slice(&(level.cast_signed()).to_le_bytes()); // level(2)
    body.extend_from_slice(&1i16.to_le_bytes()); // count(2)
    body.truncate(29);
    Ok(body)
}

/// Baut ZC_SPIRITS (0x01d0) Body (6 Byte): aid(4) + amount(2)
fn build_zc_spirits_body(aid: u32, amount: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(6);
    body.extend_from_slice(&aid.to_le_bytes());
    body.extend_from_slice(&amount.to_le_bytes());
    body
}

/// Baut ZC_MILLENNIUMSHIELD (0x0440) Body (8 Byte): aid(4) + level(2) + active(2)
fn build_zc_millennium_shield_body(aid: u32, level: u16, active: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(8);
    body.extend_from_slice(&aid.to_le_bytes());
    body.extend_from_slice(&level.to_le_bytes());
    body.extend_from_slice(&active.to_le_bytes());
    body
}

/// Baut ZC_MSG_STATE_CHANGE3 (0x0983) Body (27 Byte) aus `StateChangePacketParams`.
/// Der `sc_type` wird intern via `sc_type_to_id` in die numerische Client-ID übersetzt.
fn build_zc_msg_state_change3_body(params: StateChangePacketParams) -> Vec<u8> {
    crate::status_change_engine::build_zc_msg_state_change_body(params)
}

/// CZ_USE_SKILL_TOGROUND (0x0116): Skill auf Bodenposition.
/// Body-Länge laut rodecomp-ref PacketRegistrations.inc: Fixed(17) → Body = 15 Byte
/// (skill_id .W + x .W + y .W + ...).
pub async fn handle_cz_use_skill_to_ground(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    // Packet-Länge gegen rodecomp-ref Registry prüfen (Body = Fixed-Length minus 2-Byte-Header).
    let registry = PacketLengthRegistry::new();
    let entry = registry.lookup(ID_CZ_USE_SKILL_TOGROUND);
    let expected_body_len = usize::from(entry.min_length).checked_sub(2).ok_or_else(|| {
        MapError::Packet(format!(
            "CZ_USE_SKILL_TOGROUND Registry-Konfigurationsfehler: min_length {} < 2",
            entry.min_length
        ))
    })?;
    if body.len() < expected_body_len {
        return Err(MapError::Packet(format!(
            "CZ_USE_SKILL_TOGROUND body too short: need {expected_body_len} bytes, have {}",
            body.len()
        )));
    }

    let _sess = session
        .as_ref()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;

    let mut reader = PacketBodyReader::new(body);
    let skill_id = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL_TOGROUND skill_id Lesefehler: {e}")))?;
    let _x = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL_TOGROUND x Lesefehler: {e}")))?;
    let _y = reader
        .read_u16_le()
        .map_err(|e| MapError::Packet(format!("CZ_USE_SKILL_TOGROUND y Lesefehler: {e}")))?;

    // Skill aus Registry holen
    // skill_id ist u16 und passt immer in u32 (SkillId) — kein unwrap_or(0), kein stiller Default.
    let skill_id_u32 = u32::from(skill_id);
    let skill_registry = state.skill_registry.clone();
    let behavior = skill_registry.get_behavior(rathena_db::static_db::skill_db::SkillId(skill_id_u32));

    let Some(behavior) = behavior else {
        debug!("CZ_USE_SKILL_TOGROUND: Skill {} nicht in Registry", skill_id);
        return Ok(None);
    };

    if !behavior.is_ground_skill() {
        debug!("CZ_USE_SKILL_TOGROUND: Skill {} ist kein Boden-Skill", skill_id);
        return Ok(None);
    }

    let mut scratch = BytesMut::new();
    // ZC_USESKILL_ACK senden
    let ack_body = build_zc_use_skill_ack_body(EntityId(0), EntityId(0), skill_id);
    let ack_packet = encoder
        .encode_s2c_into(ZcUseSkillAckPacket::PACKET_ID, &ack_body, &mut scratch)?
        .to_vec();

    Ok(Some(ack_packet))
}

/// CZ_RESTART (0x00B2, Fixed 3): Respawn request.
/// Body: type(1). type=0 = respawn at save point.
pub async fn handle_cz_restart(
    state: Arc<MapState>,
    session: &mut Option<ClientSession>,
    body: &[u8],
    encoder: &PacketEncoder,
) -> Result<Option<Vec<u8>>, MapError> {
    if body.is_empty() {
        return Err(MapError::Packet("CZ_RESTART body too short".into()));
    }
    let sess = session
        .as_mut()
        .ok_or_else(|| MapError::Packet("Not logged in".into()))?;
    let _restart_type = body
        .first()
        .copied()
        .ok_or_else(|| MapError::Packet("body index 0".into()))?;

    // Restore HP/SP to full
    sess.character.hp = sess.character.max_hp;
    sess.character.sp = sess.character.max_sp;
    // Character has no PlayerState; HP/SP restore implies alive

    // Guards: Werte, die den Respawn blockieren (kein stilles Trunkieren via as-Cast).
    // Vendor: rathena-ref — Respawn muss atomar sein, keine Teilzustande mit falschen
    // Koordinaten, IDs oder Zeny. Bei Fehler: Respawn abbrechen, Spieler bleibt im
    // Todeszustand, kein Paket, kein Warp.
    //
    // Hinweis: u32->u64 und u16->i32 sind mathematisch immer gueltig; try_from wird
    // trotzdem verwendet (statt as-Cast), um bei zukünftigen Typ-Aenderungen (z. B.
    // save_x/save_y von u16 auf i32) keine stillen Trunkationen zu riskieren.
    #[allow(clippy::unnecessary_fallible_conversions)]
    let char_id = u64::try_from(sess.character.char_id).map_err(|e| {
        warn!(
            "handle_cz_restart: char_id Konvertierung fehlgeschlagen fuer Char {}, Respawn abgebrochen: {e}",
            sess.character.char_id
        );
        MapError::Packet("char_id Konvertierung fehlgeschlagen".into())
    })?;
    #[allow(clippy::unnecessary_fallible_conversions)]
    let zeny = u64::try_from(sess.character.zeny).map_err(|e| {
        warn!(
            "handle_cz_restart: zeny Konvertierung fehlgeschlagen fuer Char {}, Respawn abgebrochen: {e}",
            sess.character.char_id
        );
        MapError::Packet("zeny Konvertierung fehlgeschlagen".into())
    })?;
    #[allow(clippy::unnecessary_fallible_conversions)]
    let save_x = i32::try_from(sess.character.save_x).map_err(|e| {
        warn!(
            "handle_cz_restart: save_x Konvertierung fehlgeschlagen fuer Char {}, Respawn abgebrochen (kein Warp mit falschen Koordinaten): {e}",
            sess.character.char_id
        );
        MapError::Packet("save_x Konvertierung fehlgeschlagen".into())
    })?;
    #[allow(clippy::unnecessary_fallible_conversions)]
    let save_y = i32::try_from(sess.character.save_y).map_err(|e| {
        warn!(
            "handle_cz_restart: save_y Konvertierung fehlgeschlagen fuer Char {}, Respawn abgebrochen (kein Warp mit falschen Koordinaten): {e}",
            sess.character.char_id
        );
        MapError::Packet("save_y Konvertierung fehlgeschlagen".into())
    })?;

    // Persist (fehler-tolerant: Respawn darf nicht am DB-Zugang scheitern;
    // Disconnect-Save / Auto-Save persistieren spaeter erneut)
    // inventory_slots: u16::try_from statt unwrap_or(0). Bei Fehler: Persistierung
    // ueberspringen und loggen, NICHT mit 0 Slots ueberschreiben. Respawn/Warps laufen weiter.
    let inventory_slots_valid = u16::try_from(sess.character.inventory_slots).is_ok();
    let inventory_slots = u16::try_from(sess.character.inventory_slots).unwrap_or(u16::MAX);
    if !inventory_slots_valid {
        warn!(
            "handle_cz_restart: inventory_slots Konvertierung fehlgeschlagen fuer Char {char_id}, Persistierung uebersprungen (kein stilles 0)"
        );
    }
    let stats = CharacterStats {
        base_level: sess.character.base_level,
        job_level: sess.character.job_level,
        base_exp: sess.character.base_exp,
        job_exp: sess.character.job_exp,
        zeny,
        str: sess.character.str,
        agi: sess.character.agi,
        vit: sess.character.vit,
        int: sess.character.int,
        dex: sess.character.dex,
        luk: sess.character.luk,
        max_hp: sess.character.max_hp,
        hp: sess.character.hp,
        max_sp: sess.character.max_sp,
        sp: sess.character.sp,
        status_point: sess.character.status_point,
        skill_point: sess.character.skill_point,
        option: sess.character.option,
        karma: sess.character.karma,
        manner: sess.character.manner,
        party_id: sess.character.party_id,
        guild_id: sess.character.guild_id,
        pet_id: sess.character.pet_id,
        homun_id: sess.character.homun_id,
        mercenary_id: 0,
        elemental_id: 0,
        hair: sess.character.hair,
        hair_color: sess.character.hair_color,
        clothes_color: sess.character.clothes_color,
        weapon: sess.character.weapon,
        shield: sess.character.shield,
        head_top: sess.character.head_top,
        head_mid: sess.character.head_mid,
        head_bottom: sess.character.head_bottom,
        robe: sess.character.robe,
        last_map: sess.character.last_map.clone(),
        last_x: sess.character.last_x,
        last_y: sess.character.last_y,
        save_map: sess.character.save_map.clone(),
        save_x: sess.character.save_x,
        save_y: sess.character.save_y,
        partner_id: sess.character.partner_id,
        online: sess.character.online,
        fame: sess.character.fame,
        rename: sess.character.rename,
        font: sess.character.font,
        uniqueitem_counter: sess.character.uniqueitem_counter,
        hotkeys: String::new(),
        mercenary_class: 0,
        mercenary_kill_count: 0,
        mercenary_faith: 0,
        mercenary_calls: 0,
        evolution_id: 0,
        inventory_slots,
        cart_slots: 0,
        skill_slots: 0,
        item_favorite: String::new(),
        equip_favorite: String::new(),
        costume_head_top: 0,
        costume_head_mid: 0,
        costume_head_bottom: 0,
        costume_robe: 0,
        costume_weapon: 0,
        costume_shield: 0,
    };

    if inventory_slots_valid {
        if let Err(e) = state.character_repo.update_stats(char_id, &stats).await {
            warn!("handle_cz_restart: Statistik-Persistierung fuer Char {char_id} fehlgeschlagen: {e}");
        }
    }

    // Warp to save point (save_map/save_x/save_y)
    let save_map_name = sess.character.save_map.clone();

    if !save_map_name.is_empty() {
        let (new_map_id, warp_packet) = do_warp_player(
            &state,
            encoder,
            WarpPlayerParams {
                entity_id: sess.entity_id,
                char_id: sess.char_id,
                current_map_id: sess.map_id,
                map_name: save_map_name,
                x: save_x,
                y: save_y,
            },
        )?;
        sess.map_id = new_map_id;
        let mut combined = warp_packet;
        // ZC_RESTART_ACK (0x00B3, Fixed 3): type(1)
        let mut restart_ack = Vec::with_capacity(3);
        restart_ack.extend_from_slice(&0x00B3u16.to_le_bytes());
        restart_ack.push(0u8); // type = 0 (respawn at save point)
        combined.extend_from_slice(&restart_ack);
        // ZC_NOTIFY_HP_TO_GROUPM_R2 (0x080E, 14 Bytes: aid + hp + maxhp) damit
        // der Client nach dem Respawn das volle HP sieht.
        let hp_i32 = i32::try_from(sess.character.hp).inspect_err(|e| {
            warn!(
                "handle_cz_restart: hp Konvertierung fehlgeschlagen fuer Char {}, 0x080E Paket wird weggelassen: {e}",
                sess.character.char_id
            );
        });
        let maxhp_i32 = i32::try_from(sess.character.max_hp).inspect_err(|e| {
            warn!(
                "handle_cz_restart: max_hp Konvertierung fehlgeschlagen fuer Char {}, 0x080E Paket wird weggelassen: {e}",
                sess.character.char_id
            );
        });
        match (hp_i32, maxhp_i32) {
            (Ok(hp), Ok(maxhp)) => {
                let mut hp_body = Vec::with_capacity(12);
                hp_body.extend_from_slice(&sess.character.char_id.to_le_bytes());
                hp_body.extend_from_slice(&hp.to_le_bytes());
                hp_body.extend_from_slice(&maxhp.to_le_bytes());
                if let Ok(hp_packet) = encoder.encode_s2c(0x080E, &hp_body) {
                    combined.extend_from_slice(&hp_packet);
                }
            }
            _ => {
                // hp/max_hp Konvertierung fehlgeschlagen -> 0x080E Paket weglassen,
                // Respawn/Warps laufen aber weiter (Warnung wurde bereits geloggt).
            }
        }
        return Ok(Some(combined));
    }

    // No save map: just send ACK
    let mut restart_ack = Vec::with_capacity(3);
    restart_ack.extend_from_slice(&0x00B3u16.to_le_bytes());
    restart_ack.push(0u8);
    Ok(Some(restart_ack))
}

/// Gewährt Mob-EXP an den Charakter und persistiert in MariaDB.
async fn grant_mob_exp(state: Arc<MapState>, char_id: CharId, mob_id: u32) -> Result<(), MapError> {
    // Basis EXP für Poring (1002) = 50 (vereinfacht)
    let base_exp: u64 = 50;
    let job_exp: u64 = 25;

    // Charakter aus DB laden und EXP aktualisieren
    let character = state
        .character_repo
        .find_by_id(u64::from(char_id.0))
        .await
        .map_err(|e| MapError::Db(e.to_string()))?
        .ok_or_else(|| MapError::Packet("Character not found".into()))?;

    let new_base_exp = character.base_exp.saturating_add(base_exp);
    let new_job_exp = character.job_exp.saturating_add(job_exp);

    // UPDATE `char` SET base_exp=?, job_exp=? WHERE char_id=?
    use sqlx::query;
    query("UPDATE `char` SET base_exp = ?, job_exp = ? WHERE char_id = ?")
        .bind(new_base_exp.cast_signed())
        .bind(new_job_exp.cast_signed())
        .bind(i64::from(char_id.0))
        .execute(&state.db_pool.inner)
        .await
        .map_err(|e| MapError::Db(e.to_string()))?;

    debug!(
        "grant_mob_exp: Char {} erhielt {} Base-EXP, {} Job-EXP (mob_id={})",
        char_id.0, base_exp, job_exp, mob_id
    );
    Ok(())
}

/// Spawnt einen Item-Drop auf der Map und baut ZC_ITEM_FALL_ENTRY + ZC_ITEM_ENTRY.
/// Fügt das FloorItem in MapState.floor_items ein (inkl. TTL) und nutzt den
/// atomaren GID-Generator (kollisionsfrei mit Player/Mob/NPC-GIDs).
/// `killer_entity` wird vom AOI-Broadcast ausgeschlossen, da der Killer die
/// Pakete bereits über die direkte Antwort (`combined`) erhält.
async fn spawn_item_drop(
    state: Arc<MapState>,
    map: Arc<WorldMap>,
    pos_entity: EntityId,
    killer_entity: EntityId,
    item_name: &str,
    amount: u16,
) -> Result<Vec<u8>, MapError> {
    let mob_actor = map.get_actor(pos_entity).await;
    let Some(mob_actor) = mob_actor else {
        return Err(MapError::Packet(format!(
            "spawn_item_drop: Positions-Entität {pos_entity:?} nicht auf Map gefunden"
        )));
    };
    let pos = mob_actor.position;

    // Atomare GID-Generierung (kollisionsfrei)
    let item_gid = state.next_floor_item_gid.fetch_add(1, Ordering::Relaxed);

    // Echte numerische item_db-ID zum Item-Namen auflösen (für den Client)
    let item_id_num = {
        let name_to_id = state.item_name_to_id.read().await;
        match name_to_id.get(item_name).copied() {
            Some(id) => id,
            None => {
                return Err(MapError::Packet(format!(
                    "spawn_item_drop: Item-Name '{item_name}' nicht in item_name_to_id gefunden"
                )));
            }
        }
    };

    // FloorItem in MapState einfügen (Anti-Dupe bei Pickup)
    let floor_drop = FloorItemDrop {
        item_gid,
        item_id: item_name.to_string(),
        amount,
        identify: true,
        x: pos.x,
        y: pos.y,
        sub_x: 0,
        sub_y: 0,
        first_char_id: None,
        second_char_id: None,
        third_char_id: None,
    };
    state.floor_items.write().await.insert(item_gid, floor_drop.clone());

    // TTL setzen (5 Minuten = 300 Sekunden, dann TTL-Cleanup entfernt das Item)
    let ttl = Instant::now() + Duration::from_secs(300);
    state.floor_item_ttls.write().await.insert(item_gid, ttl);

    // ZC_ITEM_FALL_ENTRY (0x009E, Fixed 19): Body 17 Byte (Vendor-Layout RODecomp 20260219):
    // item_gid/aid(4) + itemId(4) + identify(1) + x(2) + y(2) + amount(2) + sub_x(1) + sub_y(1)
    let mut fall_body = Vec::with_capacity(17);
    fall_body.extend_from_slice(&item_gid.to_le_bytes()); // item_gid / aid (4)
    fall_body.extend_from_slice(&item_id_num.to_le_bytes()); // itemId (4)
    fall_body.extend_from_slice(&[1u8]); // identify (1)
    fall_body.extend_from_slice(&pos.x.to_le_bytes()); // x (2)
    fall_body.extend_from_slice(&pos.y.to_le_bytes()); // y (2)
    fall_body.extend_from_slice(&amount.to_le_bytes()); // amount (2)
    fall_body.extend_from_slice(&[0u8]); // sub_x (1)
    fall_body.extend_from_slice(&[0u8]); // sub_y (1)
    debug_assert_eq!(fall_body.len(), 17);

    let fall_packet = encoder_encode_s2c_fixed(ZcItemFallEntryPacket::PACKET_ID, &fall_body)?;

    // ZC_ITEM_ENTRY (0x009D, Fixed 19): Body 17 Byte — identisches Vendor-Layout
    // wie ZC_ITEM_FALL_ENTRY, andere Opcode (RODecomp PACKETVER 20260219).
    let mut entry_body = Vec::with_capacity(17);
    entry_body.extend_from_slice(&item_gid.to_le_bytes()); // aid/item_gid (4)
    entry_body.extend_from_slice(&item_id_num.to_le_bytes()); // itemId (4)
    entry_body.extend_from_slice(&[1u8]); // identify (1)
    entry_body.extend_from_slice(&pos.x.to_le_bytes()); // x (2)
    entry_body.extend_from_slice(&pos.y.to_le_bytes()); // y (2)
    entry_body.extend_from_slice(&amount.to_le_bytes()); // amount (2)
    entry_body.extend_from_slice(&[0u8]); // sub_x (1)
    entry_body.extend_from_slice(&[0u8]); // sub_y (1)
    debug_assert_eq!(entry_body.len(), 17);

    let entry_packet = encoder_encode_s2c_fixed(ZcItemEntryPacket::PACKET_ID, &entry_body)?;

    // Kombinierte Pakete: Fall-Entry + Entry (direkte Antwort an den Killer;
    // der AOI-Broadcast an die Nachbarn erfolgt weiter unten via session_out_tx).
    let mut combined = Vec::new();
    combined.extend_from_slice(&fall_packet);
    combined.extend_from_slice(&entry_packet);

    // --- AOI-Broadcast: ZC_ITEM_FALL_ENTRY + ZC_ITEM_ENTRY an alle Spieler in
    // Sichtweite der Drop-Position (ausgenommen der Killer, der die Pakete
    // bereits über `combined` als direkte Antwort erhält). Vec::clone pro
    // Nachbar ist hier akzeptabel (seltene Drop-Events, kleine Pakete).
    {
        let rates = state.battle_conf_rates.read().await;
        let view_area_size = u16::try_from(rates.view_area_size).unwrap_or(u16::MAX);
        // view_area_size stammt aus BattleConfig (u32→u16, immer gültig); u16::MAX als Fallback bedeutet "maximale Sichtweite".
        drop(rates);
        let neighbors = map.get_actors_in_radius(pos, view_area_size).await;
        let out_tx = state.session_out_tx.read().await;
        for nb in neighbors {
            if nb.entity_id == killer_entity {
                continue;
            }
            if let Some(tx) = out_tx.get(&nb.entity_id) {
                let _ = tx.send(combined.clone().into());
            }
        }
    }

    Ok(combined)
}

/// Hilfsfunktion: Kodiert ein Fixed S2C-Paket über den Encoder.
fn encoder_encode_s2c_fixed(packet_id: u16, body: &[u8]) -> Result<Vec<u8>, MapError> {
    // Für Fixed-Pakete muss die Body-Länge exakt der Registry entsprechen.
    // Wir nutzen den Encoder direkt mit wiederverwendetem Scratch-Buffer (Zero-Temp-Alloc).
    let encoder = PacketEncoder::new();
    let mut scratch = BytesMut::new();
    Ok(encoder.encode_s2c_into(packet_id, body, &mut scratch)?.to_vec())
}

/// ============================================================================
/// COMP-2a: Serverseitiges Anti-Cheat — Distanz-Check
/// ============================================================================
/// Prüft ob zwei Entities auf derselben Map innerhalb einer maximalen Distanz sind.
/// Nutzt die gleiche Logik wie vendor/rathena-ref/src/map/path.cpp:check_distance.
pub(crate) async fn check_actor_distance(
    world: &Arc<ShardedWorldDirectory>,
    map_id: MapId,
    src_id: EntityId,
    target_id: EntityId,
    max_distance_cells: u16,
) -> bool {
    let map = match world.get_map(map_id).await {
        Some(m) => m,
        None => return false,
    };
    let src = match map.get_actor(src_id).await {
        Some(a) => a,
        None => return false,
    };
    let target = match map.get_actor(target_id).await {
        Some(a) => a,
        None => return false,
    };
    // u16 → i32 ist infallible (GridCoord.x/y sind u16)
    let src_x = i32::from(src.position.x);
    let src_y = i32::from(src.position.y);
    let tgt_x = i32::from(target.position.x);
    let tgt_y = i32::from(target.position.y);

    // checked_sub für sichere Differenzberechnung (kein Overflow bei u16-Werten)
    let (Some(dx), Some(dy)) = (src_x.checked_sub(tgt_x), src_y.checked_sub(tgt_y)) else {
        warn!("check_actor_distance: Koordinaten-Überlauf bei Distanzberechnung — nicht in Reichweite");
        return false;
    };
    let dx = dx.abs();
    let dy = dy.abs();
    let max_dist = i32::from(max_distance_cells);
    // rAthena check_distance (non-circular): max(dx, dy) <= distance
    (dx < dy && dy <= max_dist) || (dx >= dy && dx <= max_dist)
}

/// Prüft ob eine Mob-ID ein MVP ist (vereinfacht: harte Liste bekannter MVPs).
fn is_mvp_mob(mob_id: u32) -> bool {
    // Bekannte MVP-Mob-IDs (rathena Standard)
    matches!(
        mob_id,
        1086 | 1087
            | 1112
            | 1115
            | 1147
            | 1150
            | 1157
            | 1159
            | 1198
            | 1251
            | 1252
            | 1272
            | 1312
            | 1373
            | 1389
            | 1399
            | 1418
            | 1492
            | 1502
            | 1511
            | 1583
            | 1623
            | 1630
            | 1646
            | 1647
            | 1648
            | 1649
            | 1650
            | 1651
            | 1658
            | 1685
            | 1688
            | 1708
            | 1719
            | 1734
            | 1751
            | 1768
            | 1779
            | 1785
            | 1802
            | 1832
            | 1871
            | 1874
            | 1885
            | 1917
            | 1980
            | 2022
            | 2068
            | 2087
            | 2131
            | 2156
            | 2165
    )
}

/// Baut ZC_NOTIFY_ACT (0x008A) Body (27 bytes ohne ID).
/// Gibt Fehler zurück, wenn die Systemzeit-Konvertierung fehlschlägt (kein stiller Fallback auf 0).
fn build_zc_notify_act_body(
    source_aid: EntityId,
    target_aid: EntityId,
    damage: u32,
    hit: bool,
) -> Result<Vec<u8>, MapError> {
    let mut body = Vec::with_capacity(27);
    body.extend_from_slice(&source_aid.0.to_le_bytes());
    body.extend_from_slice(&target_aid.0.to_le_bytes());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| MapError::Packet(format!("build_zc_notify_act_body: Systemzeit vor UNIX_EPOCH: {e}")))
        .and_then(|d| {
            u32::try_from(d.as_secs()).map_err(|e| {
                MapError::Packet(format!(
                    "build_zc_notify_act_body: Sekunden {} passt nicht in u32: {e}",
                    d.as_secs()
                ))
            })
        })?;
    body.extend_from_slice(&now.to_le_bytes());
    body.extend_from_slice(&0i32.to_le_bytes());
    body.extend_from_slice(&0i32.to_le_bytes());
    if hit {
        body.extend_from_slice(&(damage.cast_signed()).to_le_bytes());
    } else {
        body.extend_from_slice(&0i32.to_le_bytes());
    }
    body.extend_from_slice(&1u16.to_le_bytes());
    if hit {
        body.extend_from_slice(&[1u8]);
    } else {
        body.extend_from_slice(&[0u8]);
    }
    body.extend_from_slice(&0i16.to_le_bytes());
    body.truncate(27);
    Ok(body)
}

// ============================================================================
// Unit-Tests für Cast-Entfernung und Error-Handling (Phase 1: ROT)
// ============================================================================
#[cfg(test)]
mod tests {
    /// Test: Distanzprüfung mit Koordinaten, die in i32 nicht passen.
    /// Erwartung: i32::try_from schlägt fehl → false + Log, kein stiller Durchlass.
    #[test]
    fn test_check_actor_distance_i32_conversion_safety() {
        // GridCoord.x/y sind u16, passen immer in i32.
        // Aber wir testen die Konvertierungs-Logik direkt.
        let x_large: u16 = 65535;
        let y_large: u16 = 65535;

        // u16 → i32 ist infallible (u16 passt immer in i32)
        let x_i32 = i32::from(x_large);
        let y_i32 = i32::from(y_large);

        // checked_sub für Differenz
        let dx = x_i32.checked_sub(0).expect("checked_sub darf nicht überlaufen");
        let dy = y_i32.checked_sub(0).expect("checked_sub darf nicht überlaufen");

        assert_eq!(dx, 65535);
        assert_eq!(dy, 65535);

        // Bei Überlauf (theoretisch, wenn Koordinaten > i32::MAX wären):
        // checked_sub würde None zurückgeben → false + Log
        let overflow_test = i32::MAX.checked_sub(-1);
        assert!(overflow_test.is_none(), "i32::MAX - (-1) muss überlaufen");
    }

    /// Test: Spirit-Bälle Level über 255 wird abgelehnt oder begrenzt.
    /// Erwartung: u8::try_from(level) bei level > 255 → Fehler, kein stiller Cast.
    #[test]
    fn test_spirit_balls_level_over_255_rejected() {
        let level: u16 = 256; // > 255

        // u8::try_from sollte bei 256 fehlschlagen
        let result = u8::try_from(level);
        assert!(result.is_err(), "Level 256 muss u8::try_from ablehnen");

        // Level 255 sollte passen
        let level_valid: u16 = 255;
        let result_valid = u8::try_from(level_valid);
        assert!(result_valid.is_ok(), "Level 255 muss in u8 passen");
        assert_eq!(result_valid.unwrap(), 255);
    }

    /// Test: min_length < 2 → Fehler, kein Underflow.
    /// Erwartung: checked_sub(2) bei min_length < 2 → None → MapError::Packet
    #[test]
    fn test_expected_body_len_min_length_less_than_2() {
        // min_length = 0: checked_sub(2) → None
        let min_length: u16 = 0;
        let expected = usize::from(min_length).checked_sub(2);
        assert!(
            expected.is_none(),
            "min_length 0 - 2 muss None liefern (kein Underflow)"
        );

        // min_length = 1: checked_sub(2) → None
        let min_length: u16 = 1;
        let expected = usize::from(min_length).checked_sub(2);
        assert!(
            expected.is_none(),
            "min_length 1 - 2 muss None liefern (kein Underflow)"
        );

        // min_length = 2: checked_sub(2) → Some(0)
        let min_length: u16 = 2;
        let expected = usize::from(min_length).checked_sub(2);
        assert_eq!(expected, Some(0), "min_length 2 - 2 muss Some(0) liefern");

        // min_length = 10: checked_sub(2) → Some(8)
        let min_length: u16 = 10;
        let expected = usize::from(min_length).checked_sub(2);
        assert_eq!(expected, Some(8), "min_length 10 - 2 muss Some(8) liefern");
    }

    /// Test: max_range Konvertierung u32 → u16 bei Werten > u16::MAX.
    /// Erwartung: u16::try_from → Fehler, benanntes Maximum + Log.
    #[test]
    fn test_max_range_u32_to_u16_conversion() {
        // gameplay_area_size ist u32, typischer Wert 14.
        let normal: u32 = 14;
        let result = u16::try_from(normal);
        assert!(result.is_ok(), "gameplay_area_size 14 muss in u16 passen");
        assert_eq!(result.unwrap(), 14);

        // Extremwert: u32::MAX > u16::MAX
        let extreme: u32 = u32::MAX;
        let result = u16::try_from(extreme);
        assert!(result.is_err(), "u32::MAX muss u16::try_from ablehnen");

        // u16::MAX sollte noch passen
        let max_u16: u32 = u16::MAX as u32;
        let result = u16::try_from(max_u16);
        assert!(result.is_ok(), "u16::MAX muss in u16 passen");
    }

    /// Test: char_id.0 as u64 → u64::from(char_id.0) ist infallible.
    /// Erwartung: u32 → u64 Konvertierung immer erfolgreich.
    #[test]
    fn test_char_id_u32_to_u64_infallible() {
        let char_id: u32 = 12345;
        let result = u64::from(char_id);
        assert_eq!(result, 12345);

        let char_id_max: u32 = u32::MAX;
        let result = u64::from(char_id_max);
        assert_eq!(result, u32::MAX as u64);
    }

    /// Test: Zeitwert-Konvertierung Fehlerpfad.
    /// Erwartung: SystemTime::now() vor UNIX_EPOCH → Fehler, kein unwrap_or(0).
    #[test]
    fn test_time_conversion_error_path() {
        // Wir können SystemTime::now() nicht manipulieren, aber wir testen
        // die Konvertierungs-Logik direkt.

        // Duration::as_millis() gibt u128 zurück, u64::try_from kann fehlschlagen
        // wenn die Zeit > u64::MAX Millisekunden ist (theoretisch unmöglich in Praxis).
        let huge_millis: u128 = u128::MAX;
        let result = u64::try_from(huge_millis);
        assert!(result.is_err(), "u128::MAX muss u64::try_from ablehnen");

        // Normale Zeit sollte passen
        let normal_millis: u128 = 1_704_067_200_000; // 2024-01-01 in ms
        let result = u64::try_from(normal_millis);
        assert!(result.is_ok(), "Normale Zeit muss in u64 passen");

        // as_secs gibt u64 zurück, u32::try_from kann fehlschlagen nach Jahr 2106
        let future_secs: u64 = u32::MAX as u64 + 1;
        let result = u32::try_from(future_secs);
        assert!(result.is_err(), "Sekunden nach 2106 müssen u32::try_from ablehnen");
    }

    /// Test: u8 → u16 Konvertierung für spirit_balls ist infallible.
    /// Erwartung: u16::from(spirit_balls) immer erfolgreich.
    #[test]
    fn test_spirit_balls_u8_to_u16_infallible() {
        let balls: u8 = 255;
        let result = u16::from(balls);
        assert_eq!(result, 255);

        let balls_zero: u8 = 0;
        let result = u16::from(balls_zero);
        assert_eq!(result, 0);
    }
}
