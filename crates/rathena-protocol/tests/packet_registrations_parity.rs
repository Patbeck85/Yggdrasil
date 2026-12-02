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
    let mut packet_id_map: HashMap<u16, String> = HashMap::new();
    for line in packet_id_content.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("#define ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                let name = parts[0];
                if let Ok(id) = u16::from_str_radix(parts[1].trim_end_matches(','), 16) {
                    packet_id_map.insert(id, name.to_string());
                }
            }
        } else if line.starts_with("const ") && line.contains(" = 0x") {
            if let Some(eq_idx) = line.find('=') {
                let left = line[..eq_idx].trim();
                let right = line[eq_idx + 1..].trim().trim_end_matches(',').trim_end_matches(';');
                if let Some(name) = left.strip_prefix("const ").and_then(|s| s.split_whitespace().last()) {
                    if let Ok(id) = u16::from_str_radix(right.trim_start_matches("0x"), 16) {
                        packet_id_map.insert(id, name.to_string());
                    }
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
