//! Parity test: validates that EVERY recorded entry in the generated lengths.rs registries
//! that originates from PacketRegistrations.inc has the CORRECT LENGTH matching the .inc file.
//!
//! This test PREVENTS manual hand-patching of lengths.rs by asserting that for all
//! entries present in BOTH the registry (recorded: true) AND PacketRegistrations.inc,
//! the packet LENGTHS match 1:1 (regardless of C2S/S2C direction disagreements between
//! PacketId.h prefix heuristic and .inc record field).
//!
//! Run: cargo test -p rathena-protocol packet_registrations_parity

use rathena_protocol::{C2SPacketLengthRegistry, PacketLengthKind, S2CPacketLengthRegistry};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[test]
fn packet_registrations_parity() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let registrations_path = repo_root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");
    let packet_id_path = repo_root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");

    let registrations_content =
        fs::read_to_string(&registrations_path).expect("Failed to read PacketRegistrations.inc");
    let packet_id_content = fs::read_to_string(&packet_id_path).expect("Failed to read PacketId.h");

    // Parse PacketId.h for name -> id mapping
    // C++ Enum Format: "  ID_ZC_SOMETHING = 0xHHHH,"
    let mut packet_id_map: HashMap<u16, String> = HashMap::new();
    for line in packet_id_content.lines() {
        let line = line.trim();
        if let Some(eq_idx) = line.find(" = ") {
            let name = line[..eq_idx].trim();
            let hex_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
            if name.starts_with("ID_") {
                if let Ok(id) = u16::from_str_radix(hex_str.trim_start_matches("0x"), 16) {
                    packet_id_map.insert(id, name.to_string());
                }
            }
        }
    }

    // Parse PacketRegistrations.inc: {record, variable, length, id}
    let inc_regex = regex::Regex::new(r"\{\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\}").expect("Invalid regex");

    let mut inc_map: HashMap<u16, u16> = HashMap::new(); // id -> length
    for cap in inc_regex.captures_iter(&registrations_content) {
        let length: u16 = cap[3].parse().expect("length");
        let id: u16 = cap[4].parse().expect("id");
        inc_map.insert(id, length);
    }

    assert!(!inc_map.is_empty(), "No entries parsed from PacketRegistrations.inc");

    let c2s_registry = C2SPacketLengthRegistry::new();
    let s2c_registry = S2CPacketLengthRegistry::new();

    let mut mismatches = Vec::new();

    // Check recorded C2S registry entries that exist in .inc
    for entry in c2s_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        let Some(expected_len) = inc_map.get(&id) else {
            continue; // Manual addition (SRPacketR2 etc.) — skip
        };
        if let PacketLengthKind::Fixed(actual_len) = entry.kind {
            if actual_len != *expected_len {
                let name = packet_id_map.get(&id).map(|n| n.as_str()).unwrap_or("UNKNOWN");
                mismatches.push(format!(
                    "0x{:04X} ({}) C2S: expected Fixed({}), got Fixed({})",
                    id, name, expected_len, actual_len
                ));
            }
        } else {
            mismatches.push(format!(
                "0x{:04X} C2S: recorded entry is not Fixed (got {:?})",
                id, entry.kind
            ));
        }
    }

    // Check recorded S2C registry entries that exist in .inc
    for entry in s2c_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        let Some(expected_len) = inc_map.get(&id) else {
            continue;
        };
        if let PacketLengthKind::Fixed(actual_len) = entry.kind {
            if actual_len != *expected_len {
                let name = packet_id_map.get(&id).map(|n| n.as_str()).unwrap_or("UNKNOWN");
                mismatches.push(format!(
                    "0x{:04X} ({}) S2C: expected Fixed({}), got Fixed({})",
                    id, name, expected_len, actual_len
                ));
            }
        } else {
            mismatches.push(format!(
                "0x{:04X} S2C: recorded entry is not Fixed (got {:?})",
                id, entry.kind
            ));
        }
    }

    if !mismatches.is_empty() {
        panic!(
            "LENGTH MISMATCHES vs PacketRegistrations.inc:\n{}",
            mismatches.join("\n")
        );
    }

    let c2s_recorded = c2s_registry.entries().iter().filter(|e| e.recorded).count();
    let s2c_recorded = s2c_registry.entries().iter().filter(|e| e.recorded).count();
    println!(
        "PARITY OK: {} C2S + {} S2C = {} recorded entries validated against PacketRegistrations.inc",
        c2s_recorded,
        s2c_recorded,
        c2s_recorded + s2c_recorded
    );
}

#[test]
fn packet_registrations_direction_parity() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let registrations_path = repo_root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");
    let packet_id_path = repo_root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");

    let registrations_content =
        fs::read_to_string(&registrations_path).expect("Failed to read PacketRegistrations.inc");
    let packet_id_content = fs::read_to_string(&packet_id_path).expect("Failed to read PacketId.h");

    // Parse PacketId.h: id -> name (with prefix)
    // C++ Enum Format: "  ID_ZC_SOMETHING = 0xHHHH,"
    let mut packet_id_map: HashMap<u16, String> = HashMap::new();
    for line in packet_id_content.lines() {
        let line = line.trim();
        if let Some(eq_idx) = line.find(" = ") {
            let name = line[..eq_idx].trim();
            let hex_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
            if name.starts_with("ID_") {
                if let Ok(id) = u16::from_str_radix(hex_str.trim_start_matches("0x"), 16) {
                    packet_id_map.insert(id, name.to_string());
                }
            }
        }
    }

    // Parse PacketRegistrations.inc: {record, variable, length, id}
    let inc_regex = regex::Regex::new(r"\{\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\}").expect("Invalid regex");

    let c2s_registry = C2SPacketLengthRegistry::new();
    let s2c_registry = S2CPacketLengthRegistry::new();

    // Build lookup: id -> registry ("C2S" or "S2C")
    let mut registry_lookup: HashMap<u16, &'static str> = HashMap::new();
    for entry in c2s_registry.entries() {
        registry_lookup.insert(entry.packet_id, "C2S");
    }
    for entry in s2c_registry.entries() {
        registry_lookup.insert(entry.packet_id, "S2C");
    }

    let mut direction_mismatches = Vec::new();
    let mut total_checked = 0u64;

    for cap in inc_regex.captures_iter(&registrations_content) {
        let id: u16 = cap[4].parse().expect("id");
        total_checked += 1;

        let Some(name) = packet_id_map.get(&id) else {
            continue; // No name in PacketId.h — skip direction check
        };

        let expected_direction =
            if name.starts_with("ID_CA_") || name.starts_with("ID_CH_") || name.starts_with("ID_CZ_") {
                "C2S"
            } else if name.starts_with("ID_AC_")
                || name.starts_with("ID_HC_")
                || name.starts_with("ID_ZC_")
                || name.starts_with("ID_SC_")
                || name.starts_with("ID_CS_")
                || name.starts_with("ID_TC_")
            {
                "S2C"
            } else {
                continue; // Unknown prefix — skip
            };

        let actual_direction = registry_lookup.get(&id).copied().unwrap_or("MISSING");
        if actual_direction != expected_direction {
            direction_mismatches.push(format!(
                "0x{:04X} ({}): PacketId.h says {} but registry has {}",
                id, name, expected_direction, actual_direction
            ));
        }
    }

    assert!(
        direction_mismatches.is_empty(),
        "DIRECTION MISMATCHES vs PacketId.h prefixes:\\n{}",
        direction_mismatches.join("\n")
    );

    println!(
        "DIRECTION PARITY OK: {} entries checked, 0 direction mismatches (CA_/CH_/CZ_=C2S, AC_/HC_/ZC_/SC_/CS_/TC_=S2C)",
        total_checked
    );
}
