//! FINAL-4B Integration Test: Real SC_* combat/CC/DoT effects.
//!
//! Testet:
//! 1. SC_FREEZE / SC_STUN blockt Bewegung & Angriff (und Hit bricht Freeze)
//! 2. SC_POISON zieht echt HP pro Tick ab
//! 3. SC_LEXAETERNA (SC_AETERNA) verdoppelt den nächsten Hit und verschwindet danach
//! 4. SC_KYRIE absorbiert Schaden bis Barriere aufgebraucht
//! 5. SC_HIDING schützt vor Normal-Attack
//! 6. ZC_MSG_STATE_CHANGE Paket wird bei Start/Ende erzeugt
//!
//! Kein #[ignore] — alle Tests müssen laufen.

use rathena_common::EntityId;
use rathena_map::sc_data::ScType;
use rathena_map::status_change_engine::{build_zc_msg_state_change_body, StateChangePacketParams, StatusChangeEngine};

const TEST_ENTITY: EntityId = EntityId(100);

// ---------------------------------------------------------------------------
// Test 1: SC_FREEZE / SC_STUN blockt Bewegung & Angriff
// ---------------------------------------------------------------------------

#[test]
fn final4b_freeze_blocks_move_and_attack() {
    let mut engine = StatusChangeEngine::new();
    assert!(engine.can_move(TEST_ENTITY));
    assert!(engine.can_attack(TEST_ENTITY));
    assert!(engine.can_use_skill(TEST_ENTITY));

    engine.apply_sc(TEST_ENTITY, ScType::Freeze, 1, 0, 30000);

    assert!(!engine.can_move(TEST_ENTITY), "Freeze blockt Bewegung");
    assert!(!engine.can_attack(TEST_ENTITY), "Freeze blockt Angriff");
    assert!(!engine.can_use_skill(TEST_ENTITY), "Freeze blockt Skills");
    assert!(engine.has_sc(TEST_ENTITY, ScType::Freeze));
}

#[test]
fn final4b_stun_blocks_move_and_attack() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::Stun, 1, 0, 30000);

    assert!(!engine.can_move(TEST_ENTITY), "Stun blockt Bewegung");
    assert!(!engine.can_attack(TEST_ENTITY), "Stun blockt Angriff");
    assert!(!engine.can_use_skill(TEST_ENTITY), "Stun blockt Skills");
}

// ---------------------------------------------------------------------------
// Test 2: Hit bricht Freeze / Stun (remove_on_damage)
// ---------------------------------------------------------------------------

#[test]
fn final4b_hit_breaks_freeze() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::Freeze, 1, 0, 30000);
    assert!(engine.has_sc(TEST_ENTITY, ScType::Freeze));

    let broken = engine.break_cc_on_damage(TEST_ENTITY);
    assert!(
        broken.contains(&ScType::Freeze),
        "Freeze muss durch Hit gebrochen werden"
    );
    assert!(!engine.has_sc(TEST_ENTITY, ScType::Freeze), "Freeze muss entfernt sein");
}

#[test]
fn final4b_hit_breaks_stun() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::Stun, 1, 0, 30000);
    assert!(engine.has_sc(TEST_ENTITY, ScType::Stun));

    let broken = engine.break_cc_on_damage(TEST_ENTITY);
    assert!(
        !broken.contains(&ScType::Stun),
        "Stun darf durch Hit NICHT gebrochen werden"
    );
    assert!(engine.has_sc(TEST_ENTITY, ScType::Stun), "Stun muss erhalten bleiben");
}

// ---------------------------------------------------------------------------
// Test 3: SC_POISON zieht echt HP pro Tick ab
// ---------------------------------------------------------------------------

#[test]
fn final4b_poison_drains_hp_per_tick() {
    let mut engine = StatusChangeEngine::new();
    // Poison Level 5: -10 HP pro Level pro Tick = -50 HP pro Sekunde
    engine.apply_sc(TEST_ENTITY, ScType::Poison, 5, 0, 10000);

    let (_expired, dots) = engine.tick(1000);
    assert_eq!(
        dots,
        vec![(TEST_ENTITY, -50)],
        "Poison Level 5 muss -50 HP pro Tick ziehen"
    );

    // Nach 1 Sekunde noch aktiv (10000ms Duration)
    assert!(
        engine.has_sc(TEST_ENTITY, ScType::Poison),
        "Poison muss noch aktiv sein"
    );
}

// ---------------------------------------------------------------------------
// Test 4: SC_LEXAETERNA verdoppelt nächsten Hit und verschwindet dann
// ---------------------------------------------------------------------------

#[test]
fn final4b_lex_aeterna_doubles_next_hit_and_consumes() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::Aeterna, 1, 0, 60000);
    assert!(engine.has_sc(TEST_ENTITY, ScType::Aeterna));

    let result = engine.modify_damage(TEST_ENTITY, 100);
    assert_eq!(
        result.final_damage, 200,
        "Lex Aeterna muss Schaden verdoppeln (100 -> 200)"
    );
    assert!(
        result.aeterna_consumed,
        "Lex Aeterna muss nach dem Hit verbraucht werden"
    );
    assert!(
        !engine.has_sc(TEST_ENTITY, ScType::Aeterna),
        "Lex Aeterna muss entfernt sein nach Verbrauch"
    );
}

// ---------------------------------------------------------------------------
// Test 5: SC_KYRIE absorbiert Schaden
// ---------------------------------------------------------------------------

#[test]
fn final4b_kyrie_absorbs_damage() {
    let mut engine = StatusChangeEngine::new();
    // Kyrie: val1 = 500 HP Barriere, level = 3 Treffer
    engine.apply_sc(TEST_ENTITY, ScType::Kyrie, 3, 500, 60000);
    assert!(engine.has_sc(TEST_ENTITY, ScType::Kyrie));

    // Erster Hit: 200 Schaden, Barriere absorbiert alles
    let result = engine.modify_damage(TEST_ENTITY, 200);
    assert_eq!(result.final_damage, 0, "Kyrie muss Schaden komplett absorbieren");
    assert_eq!(result.barrier_absorbed, 200, "200 HP von der Barriere absorbiert");
    assert!(
        !result.barrier_consumed,
        "Barriere darf noch nicht verbraucht sein (300 HP übrig)"
    );
    assert!(engine.has_sc(TEST_ENTITY, ScType::Kyrie), "Kyrie muss noch aktiv sein");

    // Zweiter Hit: 400 Schaden, Barriere hat noch 300 HP
    let result = engine.modify_damage(TEST_ENTITY, 400);
    assert_eq!(
        result.final_damage, 100,
        "Nach Barriere-Aufbrauch bleiben 100 HP Schaden"
    );
    assert_eq!(result.barrier_absorbed, 300, "Restliche 300 HP der Barriere");
    assert!(result.barrier_consumed, "Barriere muss verbraucht sein nach leer");
    assert!(
        !engine.has_sc(TEST_ENTITY, ScType::Kyrie),
        "Kyrie muss entfernt sein wenn Barriere leer"
    );
}

// ---------------------------------------------------------------------------
// Test 6: SC_HIDING schützt vor Normal-Attack
// ---------------------------------------------------------------------------

#[test]
fn final4b_hiding_protects_from_normal_attack() {
    let mut engine = StatusChangeEngine::new();
    assert!(!engine.is_hidden_from_attacks(TEST_ENTITY));

    engine.apply_sc(TEST_ENTITY, ScType::Hide, 1, 0, 60000);
    assert!(
        engine.is_hidden_from_attacks(TEST_ENTITY),
        "Hiding muss den Spieler vor Normal-Attack schützen"
    );
}

// ---------------------------------------------------------------------------
// Test 7: ZC_MSG_STATE_CHANGE Paket bei Start/Ende
// ---------------------------------------------------------------------------

#[test]
fn final4b_zc_msg_state_change_packet_start() {
    let body = build_zc_msg_state_change_body(StateChangePacketParams {
        sc_type: ScType::Freeze,
        target_id: TEST_ENTITY,
        started: true,
        duration_ms: 30000,
        remaining_ms: 30000,
        val1: 0,
        val2: 0,
        val3: 0,
    });
    assert_eq!(body.len(), 27, "Paket muss 27 Bytes lang sein");

    // type(2) = 1 (Freeze)
    let sc_id = u16::from_le_bytes([body[0], body[1]]);
    assert_eq!(sc_id, 1, "SC-Typ muss 1 (Freeze) sein, war: {}", sc_id);

    // targetId(4) = 100
    let target_id = u32::from_le_bytes([body[2], body[3], body[4], body[5]]);
    assert_eq!(target_id, TEST_ENTITY.0, "Target-ID muss stimmen");

    // state(1) = 1 (start)
    let state = body[6];
    assert_eq!(state, 1, "State muss 1 (start) sein");

    // duration(4) = 30000
    let duration = u32::from_le_bytes([body[7], body[8], body[9], body[10]]);
    assert_eq!(duration, 30000, "Duration muss 30000ms sein");
}

#[test]
fn final4b_zc_msg_state_change_packet_end() {
    let body = build_zc_msg_state_change_body(StateChangePacketParams {
        sc_type: ScType::Freeze,
        target_id: TEST_ENTITY,
        started: false,
        duration_ms: 30000,
        remaining_ms: 0,
        val1: 0,
        val2: 0,
        val3: 0,
    });
    assert_eq!(body.len(), 27, "Paket muss 27 Bytes lang sein");

    // state(1) = 0 (end)
    let state = body[6];
    assert_eq!(state, 0, "State muss 0 (end) sein");
}

// ---------------------------------------------------------------------------
// Test 8: SC_STEELBODY reduziert Schaden auf 1/10
// ---------------------------------------------------------------------------

#[test]
fn final4b_steelbody_reduces_damage() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::SteelBody, 1, 0, 60000);

    let result = engine.modify_damage(TEST_ENTITY, 100);
    assert_eq!(result.final_damage, 10, "Steel Body muss Schaden auf 1/10 reduzieren");

    // Mindestschaden 1
    let result = engine.modify_damage(TEST_ENTITY, 5);
    assert_eq!(result.final_damage, 1, "Steel Body Mindestschaden ist 1");
}

// ---------------------------------------------------------------------------
// Test 9: SC Silence blockt nur Skills, nicht Bewegung/Angriff
// ---------------------------------------------------------------------------

#[test]
fn final4b_silence_blocks_skills_only() {
    let mut engine = StatusChangeEngine::new();
    engine.apply_sc(TEST_ENTITY, ScType::Silence, 1, 0, 30000);

    assert!(engine.can_move(TEST_ENTITY), "Silence darf Bewegung nicht blocken");
    assert!(engine.can_attack(TEST_ENTITY), "Silence darf Angriff nicht blocken");
    assert!(!engine.can_use_skill(TEST_ENTITY), "Silence muss Skill-Nutzung blocken");
}
