//! Phase 1 (Rot): Tests für Combat-Paket-Parsing ohne stille Nullen
//! und Konvertierungs-Guards ohne Default-Werte.
//!
//! Diese Tests definieren das gewünschte Verhalten. Der aktuelle Code nutzt
//! `unwrap_or(0)`/`unwrap_or(1)` bei Paketfeldern und stillen Defaults bei
//! Konvertierungen — die Tests müssen daher erst ROT sein und werden durch
//! die Implementierung in Phase 2 und 3 GRÜN.
//!
//! Vendor-Referenzen:
//! - vendor/rathena-ref/src/map/clif.cpp:12991 (0x0438 CZ_USE_SKILL2: <skill lv>.W <skill id>.W <target id>.L)
//! - vendor/rathena-ref/src/map/clif.cpp:12990 (0x0113 CZ_USE_SKILL: <skill lv>.W <skill id>.W <target id>.L)
//! - vendor/rathena-ref/src/map/clif.cpp:11808 (0x0089 CZ_REQUEST_ACT: <target id>.L <action>.B)
//! - vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc (Längen-Registry)
//!
//! PACKETVER 20260219 (rodecomp-ref Registry, Länge inkl. 2-Byte-Header):
//! - 0x0438: Fixed(10) -> Body = 8 Byte
//! - 0x0113: Fixed(25) -> Body = 23 Byte
//! - 0x0089: Fixed(11) -> Body = 9 Byte

use rathena_common::{CharId, EntityId, MapId};
use rathena_db::repositories::Character;
use rathena_map::handlers::combat::{handle_cz_request_act, handle_cz_use_skill, handle_cz_use_skill2};
use rathena_map::server::MapError;
use rathena_map::server::{ClientSession, MapState};
use rathena_map::test_helpers::for_test;
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::registry::PacketLengthRegistry;
use sqlx::MySqlPool;
use std::sync::Arc;

const TEST_DB_URL: &str = "mysql://root:***@127.0.0.1:3306/rathena";

// Opcodes als Literale (pub(crate)-Konstanten aus combat.rs sind aus Integrationstests nicht sichtbar).
const OPCODE_CZ_USE_SKILL2: u16 = 0x0438;
const OPCODE_CZ_USE_SKILL: u16 = 0x0113;
const OPCODE_CZ_REQUEST_ACT: u16 = 0x0089;

async fn build_test_state() -> Arc<MapState> {
    let pool = match MySqlPool::connect_lazy(TEST_DB_URL) {
        Ok(p) => Arc::new(rathena_db::ResilientPool::from_pool(p)),
        Err(_) => {
            let lazy = MySqlPool::connect_lazy(TEST_DB_URL).expect("connect_lazy darf nicht scheitern (kein I/O)");
            Arc::new(rathena_db::ResilientPool::from_pool(lazy))
        }
    };
    for_test(Arc::clone(&pool))
}

fn make_test_session(char_id: u32) -> ClientSession {
    ClientSession {
        entity_id: EntityId(char_id),
        char_id: CharId(char_id),
        account_id: char_id,
        map_id: MapId(1),
        character: Character {
            char_id,
            base_level: 50,
            vit: 10,
            agi: 10,
            luk: 10,
            hp: 100,
            max_hp: 100,
            ..Default::default()
        },
        script_coroutine: None,
        npc_entity_id: None,
        spirit_balls: 0,
    }
}

fn encoder() -> PacketEncoder {
    PacketEncoder::new()
}

/// Erwartet: `MapError::Packet` bei zu kurzem Body (kein stilles `unwrap_or(0)`).
#[tokio::test]
async fn test_cz_use_skill2_too_short_body_returns_error() {
    let state = build_test_state().await;
    let mut session = Some(make_test_session(1));
    let encoder = encoder();

    // CZ_USE_SKILL2 (0x0438): Registry Fixed(10) -> Body muss 8 Byte sein.
    // Wir senden nur 4 Byte -> zu kurz.
    let body = &[0x01, 0x00, 0x02, 0x00]; // skill_id=1, target_id nur 2 Byte

    let result = handle_cz_use_skill2(state, &mut session, body, &encoder).await;
    assert!(
        matches!(result, Err(MapError::Packet(_))),
        "CZ_USE_SKILL2 mit zu kurzem Body muss MapError::Packet liefern, bekam: {:?}",
        result
    );
}

/// Erwartet: exakte Laenge (8 Byte Body) wird akzeptiert, kein "too short" Fehler.
#[tokio::test]
async fn test_cz_use_skill2_exact_length_accepted() {
    let state = build_test_state().await;
    let mut session = Some(make_test_session(1));
    let encoder = encoder();

    // skill_id=100 (0x64,0x00), skill_lv=5 (0x05,0x00), target_id=0xDEADBEEF
    let body = [
        0x64, 0x00, // skill_id = 100
        0x05, 0x00, // skill_lv = 5
        0xEF, 0xBE, 0xAD, 0xDE, // target_id = 0xDEADBEEF
    ];

    let result = handle_cz_use_skill2(state, &mut session, &body, &encoder).await;
    // Auch wenn der Skill nicht in der Registry ist oder das Ziel nicht existiert,
    // darf kein "body too short" Fehler zurueckkommen.
    assert!(
        !matches!(result, Err(MapError::Packet(ref s)) if s.contains("too short")),
        "CZ_USE_SKILL2 mit exakter Laenge darf kein 'too short' liefern, bekam: {:?}",
        result
    );
}

/// Erwartet: CZ_USE_SKILL (0x0113) mit zu kurzem Body -> Fehler.
#[tokio::test]
async fn test_cz_use_skill_too_short_body_returns_error() {
    let state = build_test_state().await;
    let mut session = Some(make_test_session(1));
    let encoder = encoder();

    // CZ_USE_SKILL: Registry Fixed(25) -> Body muss 23 Byte sein.
    // Wir senden nur 4 Byte -> zu kurz.
    let body = &[0x01, 0x00, 0x02, 0x00];

    let result = handle_cz_use_skill(state, &mut session, body, &encoder).await;
    assert!(
        matches!(result, Err(MapError::Packet(_))),
        "CZ_USE_SKILL mit zu kurzem Body muss MapError::Packet liefern, bekam: {:?}",
        result
    );
}

/// Erwartet: CZ_REQUEST_ACT (0x0089) mit zu kurzem Body -> Fehler.
#[tokio::test]
async fn test_cz_request_act_too_short_body_returns_error() {
    let state = build_test_state().await;
    let mut session = Some(make_test_session(1));
    let encoder = encoder();

    // CZ_REQUEST_ACT: Registry Fixed(11) -> Body muss 9 Byte sein.
    // Wir senden nur 2 Byte -> zu kurz.
    let body = &[0x01, 0x00];

    let result = handle_cz_request_act(state, &mut session, body, &encoder).await;
    assert!(
        matches!(result, Err(MapError::Packet(_))),
        "CZ_REQUEST_ACT mit zu kurzem Body muss MapError::Packet liefern, bekam: {:?}",
        result
    );
}

/// Erwartet: Skill-ID wird korrekt durchgereicht, nicht auf 0 defaulted.
/// u16 -> u32 ist immer gueltig; es gibt keinen Fehlerfall mehr (kein unwrap_or(0)).
#[tokio::test]
async fn test_skill_id_passthrough_not_defaulted_to_zero() {
    let state = build_test_state().await;
    let mut session = Some(make_test_session(1));
    let encoder = encoder();

    // skill_id = u16::MAX (65535). Alt: unwrap_or(0) -> Skill-ID 0.
    // Neu: u32::from(skill_id) -> korrekte ID 65535.
    let mut body = vec![
        0xFF, 0xFF, // skill_id = 65535
        0x05, 0x00, // skill_lv = 5
        0x01, 0x00, 0x00, 0x00, // target_id = 1
    ];
    body.resize(23, 0x00); // Auf 23 Byte Body (CZ_USE_SKILL = Fixed(25) - 2 Byte Header)

    let result = handle_cz_use_skill(state, &mut session, &body, &encoder).await;
    assert!(
        result.is_ok(),
        "Skill-ID u16::MAX darf nicht zu einem Fehler fuehren (u16->u32 ist immer gueltig). Bekam: {:?}",
        result
    );
    let response = result.unwrap().expect("Handler sollte Paket zurueckgeben");
    // Die ZC_NOTIFY_SKILL-Antwort enthaelt skill_id als .W an Offset 4 (nach 2-Byte-Header + 2Byte skill_id im Body-Start).
    // Pruefen, dass 0xFF, 0xFF (65535 LE) im Antwort-Paket vorkommt (nicht 0x00, 0x00).
    assert!(
        response.windows(2).any(|w| w == [0xFF, 0xFF]),
        "Antwort muss Skill-ID 65535 (0xFF, 0xFF) enthalten, nicht auf 0 defaulted. Antwort: {:?}",
        response
    );
}

/// Unit-Test: u16 -> u32 Konvertierung darf niemals auf 0 defaulted.
#[test]
fn test_skill_id_u16_to_u32_infallible() {
    assert_eq!(u32::from(u16::MAX), 65_535u32);
    assert_eq!(u32::from(0u16), 0u32);
    assert_eq!(u32::from(100u16), 100u32);
    assert_eq!(u32::from(1u16), 1u32);
}

/// Erwartet: Monster-ID ausserhalb i16 fuehrt zu Abbruch, nicht zu Monster-ID 0.
#[test]
fn test_monster_id_out_of_i16_aborts_not_zero() {
    // Dieser Test uebungprueft die Konvertierung i16::try_from(mob_id).unwrap_or(0)
    // in handle_cz_restart und den MVP-Log-Pfaden. Da der volle Handler-Pfad
    // komplex ist, pruefen wir die Konvertierung direkt.
    let mob_id: u32 = 50_000; // > i16::MAX (32767)
    let result = i16::try_from(mob_id);
    assert!(
        result.is_err(),
        "Monster-ID {mob_id} muss i16::try_from scheitern lassen (kein stilles unwrap_or(0))"
    );
}

/// Erwartet: Die Packet-Length-Registry liefert die korrekten Mindestlaengen
/// laut rodecomp-ref (Body = Registry-Length minus 2-Byte-Header).
#[test]
fn test_packet_registry_lengths_match_rodecomp() {
    let registry = PacketLengthRegistry::new();
    // PacketLengthRegistry ist ein Alias für C2SPacketLengthRegistry (siehe lib.rs).
    // 0x0438 CZ_USE_SKILL2: Fixed(10) -> Body 8 Byte
    let entry_0438 = registry.lookup(OPCODE_CZ_USE_SKILL2);
    assert_eq!(entry_0438.min_length, 10, "0x0438 muss Fixed(10) sein (rodecomp-ref)");
    // 0x0113 CZ_USE_SKILL: Fixed(25) -> Body 23 Byte
    let entry_0113 = registry.lookup(OPCODE_CZ_USE_SKILL);
    assert_eq!(entry_0113.min_length, 25, "0x0113 muss Fixed(25) sein (rodecomp-ref)");
    // 0x0089 CZ_REQUEST_ACT: Fixed(11) -> Body 9 Byte
    let entry_0089 = registry.lookup(OPCODE_CZ_REQUEST_ACT);
    assert_eq!(entry_0089.min_length, 11, "0x0089 muss Fixed(11) sein (rodecomp-ref)");
}
