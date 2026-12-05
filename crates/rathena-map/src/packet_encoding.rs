//! Packet-Encoding Hilfsfunktionen für den Map-Server.
//! Baut Paket-Bodies für verschiedene S2C-Pakete.

use crate::map_actor::{ActorType, MapActor};
use rathena_common::{CharId, GridCoord};
use rathena_db::repositories::GuildStorageItem;

/// Gibt die Position eines Actors zurück.
pub fn sess_actor_pos(actor: &MapActor) -> GridCoord {
    actor.position
}

/// Baut den Body für ZC_NOTIFY_NEWENTRY (0x0079, ActorTypedEntryPacket, 53 bytes body).
pub fn build_actor_typed_entry_body(actor: &MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(53);
    // object_type: 1=Player, 2=NPC, 3=Mob
    let object_type = match actor.actor_type {
        ActorType::Player => 1u8,
        ActorType::Npc => 2u8,
        ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // aid (4) - verwende entity_id als aid
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes());
    // speed(2) + body_state(2) + health_state(2) + effect_state(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // speed
    body.extend_from_slice(&0i16.to_le_bytes()); // body_state
    body.extend_from_slice(&0i16.to_le_bytes()); // health_state
    body.extend_from_slice(&0i16.to_le_bytes()); // effect_state
                                                 // job(2) + head(2) + weapon(2) + accessory(2) + shield(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_dir(2)
    body.extend_from_slice(&0i16.to_le_bytes()); // job
    body.extend_from_slice(&0i16.to_le_bytes()); // head
    body.extend_from_slice(&0i16.to_le_bytes()); // weapon
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory
    body.extend_from_slice(&0i16.to_le_bytes()); // shield
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0i16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0i16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0i16.to_le_bytes()); // head_dir
                                                 // guild_id(4) + guild_version(2) + honor(2) + virtue(2)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0i16.to_le_bytes()); // guild_version
    body.extend_from_slice(&0i16.to_le_bytes()); // honor
    body.extend_from_slice(&0i16.to_le_bytes()); // virtue
                                                 // pk_mode(1) + sex(1)
    body.push(0u8); // pk_mode
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level

    debug_assert_eq!(body.len(), 53, "NEWENTRY body must be 53 bytes");
    body
}

/// Baut den Body für ZC_NOTIFY_STANDENTRY (0x0078, ActorStandEntryPacket, 80 bytes body).
pub fn build_actor_stand_entry_body(actor: &MapActor) -> Vec<u8> {
    let mut body = Vec::with_capacity(80);
    // object_type (1)
    let object_type = match actor.actor_type {
        ActorType::Player => 1u8,
        ActorType::Npc => 2u8,
        ActorType::Mob => 3u8,
        _ => 0u8,
    };
    body.push(object_type);
    // account_id(4) + character_id(4)
    body.extend_from_slice(&actor.entity_id.0.to_le_bytes()); // account_id = entity_id
    body.extend_from_slice(&actor.char_id.unwrap_or(CharId(0)).0.to_le_bytes()); // character_id
                                                                                 // speed(2) + body_state(2) + health_state(2) + effect_state(4)
    body.extend_from_slice(&0u16.to_le_bytes()); // speed
    body.extend_from_slice(&0u16.to_le_bytes()); // body_state
    body.extend_from_slice(&0u16.to_le_bytes()); // health_state
    body.extend_from_slice(&0u32.to_le_bytes()); // effect_state
                                                 // job(2) + head(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // job
    body.extend_from_slice(&0u16.to_le_bytes()); // head
                                                 // weapon(8) - i64
    body.extend_from_slice(&0i64.to_le_bytes()); // weapon
                                                 // accessory(2) + accessory2(2) + accessory3(2) + head_palette(2) + body_palette(2) + head_direction(2) + robe(2)
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory2
    body.extend_from_slice(&0u16.to_le_bytes()); // accessory3
    body.extend_from_slice(&0u16.to_le_bytes()); // head_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // body_palette
    body.extend_from_slice(&0u16.to_le_bytes()); // head_direction
    body.extend_from_slice(&0u16.to_le_bytes()); // robe
                                                 // guild_id(4) + emblem_version(2) + honor(2) + virtue(4)
    body.extend_from_slice(&0u32.to_le_bytes()); // guild_id
    body.extend_from_slice(&0u16.to_le_bytes()); // emblem_version
    body.extend_from_slice(&0u16.to_le_bytes()); // honor
    body.extend_from_slice(&0u32.to_le_bytes()); // virtue
                                                 // is_pk_mode_on(1) + sex(1)
    body.push(0u8); // is_pk_mode_on
    body.push(0u8); // sex
                    // pos_dir[3](3) + x_size(1) + y_size(1) + state(1) + level(2) + font(2)
    body.extend_from_slice(&[0u8; 3]); // pos_dir
    body.push(0u8); // x_size
    body.push(0u8); // y_size
    body.push(0u8); // state
    body.extend_from_slice(&1u16.to_le_bytes()); // level
    body.extend_from_slice(&0u16.to_le_bytes()); // font
                                                 // max_hp(4) + hp(4) + is_boss(1) + body(2)
    body.extend_from_slice(&0i32.to_le_bytes()); // max_hp
    body.extend_from_slice(&0i32.to_le_bytes()); // hp
    body.push(0u8); // is_boss
    body.extend_from_slice(&0i16.to_le_bytes()); // body

    debug_assert_eq!(body.len(), 80, "STANDENTRY body must be 80 bytes");
    body
}

/// Baut ein Fixed-Paket (ohne Längenfeld) mit der angegebenen Packet-ID und Body.
pub fn encode_fixed_packet(packet_id: u16, body: &[u8]) -> Vec<u8> {
    let mut wire = Vec::with_capacity(2 + body.len());
    wire.extend_from_slice(&packet_id.to_le_bytes());
    wire.extend_from_slice(body);
    wire
}

/// Baut den Body für ZC_NOTIFY_GUILD_STORAGE_NORMAL.
pub fn build_guild_storage_normal_body(items: &[&GuildStorageItem]) -> Vec<u8> {
    // Placeholder - tatsächliche Implementierung hängt von der GuildStorageItem-Struktur ab
    let mut body = Vec::new();
    for item in items {
        body.extend_from_slice(&item.nameid.to_le_bytes());
        body.extend_from_slice(&item.amount.to_le_bytes());
        body.extend_from_slice(&item.equip.to_le_bytes());
        body.extend_from_slice(&item.identify.to_le_bytes());
        body.extend_from_slice(&item.refine.to_le_bytes());
        body.extend_from_slice(&item.attribute.to_le_bytes());
        body.extend_from_slice(&item.card0.to_le_bytes());
        body.extend_from_slice(&item.card1.to_le_bytes());
        body.extend_from_slice(&item.card2.to_le_bytes());
        body.extend_from_slice(&item.card3.to_le_bytes());
    }
    body
}

/// Baut den Body für ZC_NOTIFY_GUILD_STORAGE_EQUIP.
pub fn build_guild_storage_equip_body(items: &[&GuildStorageItem]) -> Vec<u8> {
    // Placeholder - tatsächliche Implementierung hängt von der GuildStorageItem-Struktur ab
    let mut body = Vec::new();
    for item in items {
        body.extend_from_slice(&item.nameid.to_le_bytes());
        body.extend_from_slice(&item.amount.to_le_bytes());
        body.extend_from_slice(&item.equip.to_le_bytes());
        body.extend_from_slice(&item.identify.to_le_bytes());
        body.extend_from_slice(&item.refine.to_le_bytes());
        body.extend_from_slice(&item.attribute.to_le_bytes());
        body.extend_from_slice(&item.card0.to_le_bytes());
        body.extend_from_slice(&item.card1.to_le_bytes());
        body.extend_from_slice(&item.card2.to_le_bytes());
        body.extend_from_slice(&item.card3.to_le_bytes());
    }
    body
}
