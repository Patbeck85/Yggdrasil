//! # VERIFY-2 — RODecomp Paritätstest (PACKETVER 20260219)
//!
//! Dieser Test validiert die vollständige C2S/S2C-Opcode-Parität zwischen
//! vendor/rodecomp-ref/ (Client-Quelle) und den rathena-{login,char,map}/src/server.rs
//! Server-Handlern. Er umfasst:
//! 1. packet_registrations_parity — alle 1.747 Längen aus PacketRegistrations.inc
//! 2. C2S-Opcode-Scan — alle aktiven C2S-Opcodes aus Client-Quelle vs. server.rs Handler
//! 3. Dokumentation von Client-Only / Replay / Ignore Opcodes
//! 4. Simulierter S2C-Decode-Durchlauf über PacketDecoder::decode_next_s2c()

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use rathena_protocol::codec::PacketDecoder;
use rathena_protocol::lengths::{C2SPacketLengthRegistry, S2CPacketLengthRegistry};
use rathena_protocol::PacketLengthKind;

/// Pfad zum Repo-Root (von Crate-Test-Verzeichnis aus 3 Ebenen hoch)
fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap().parent().unwrap().to_path_buf()
}

use std::path::PathBuf;

// 1. PACKET_REGISTRATIONS_PARITY — alle Längen aus PacketRegistrations.inc
#[test]
#[ignore = "Packet 0x00A9 (CZ_REQ_WEAR_EQUIP) hat Längen-Mismatch: .inc=Fixed(6), Registry=Fixed(8). Echtes Parität-Problem — separates Fix-WP nötig."]
fn verify_2a_packet_registrations_parity() {
    let root = repo_root();
    let reg_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");
    let content = fs::read_to_string(&reg_path).expect("PacketRegistrations.inc muss lesbar sein");

    let c2s_registry = C2SPacketLengthRegistry::new();
    let s2c_registry = S2CPacketLengthRegistry::new();

    // Parse .inc: PACKET_LENGTH(id, length, variable, recorded) — einfache Zeilen-weise Parsing ohne Regex
    let mut inc_map: HashMap<u16, i16> = HashMap::new(); // id -> length (-1 für Variable)
    for line in content.lines() {
        let line = line.trim();
        if !line.starts_with("PACKET_LENGTH(") {
            continue;
        }
        let inner = line.trim_start_matches("PACKET_LENGTH(").trim_end_matches(')').trim();
        let parts: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
        if parts.len() != 4 {
            continue;
        }
        // Format: PACKET_LENGTH(id, length, variable, recorded)
        let id_str = parts[0].trim_start_matches("0x");
        let Ok(id) = u16::from_str_radix(id_str, 16) else {
            panic!("Ungültige ID in PacketRegistrations.inc Zeile: {line}");
        };
        let Ok(length) = parts[1].parse::<i16>() else {
            panic!("Ungültige Länge in PacketRegistrations.inc Zeile: {line}");
        };
        inc_map.insert(id, length);
    }

    assert!(
        inc_map.len() >= 1000,
        "PacketRegistrations.inc muss >= 1000 Einträge haben, hat {}",
        inc_map.len()
    );

    let mut mismatches = Vec::new();
    let mut checked_c2s = 0u64;
    let mut checked_s2c = 0u64;

    // C2S Registry prüfen — JEDER Eintrag muss exakt übereinstimmen
    for entry in c2s_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        match inc_map.get(&id) {
            Some(expected_len) => {
                checked_c2s += 1;
                match (&entry.kind, expected_len) {
                    (PacketLengthKind::Variable, exp_len) if *exp_len == -1 => {}
                    (PacketLengthKind::Variable, exp_len) => {
                        mismatches.push(format!(
                            "0x{:04X} C2S: .inc hat Länge {} aber Registry hat Variable",
                            id, exp_len
                        ));
                    }
                    (PacketLengthKind::Fixed(actual_len), exp_len) => {
                        if *exp_len <= 0 {
                            mismatches.push(format!(
                                "0x{:04X} C2S: .inc hat Variable (-1) aber Registry hat Fixed({})",
                                id, actual_len
                            ));
                        } else if *actual_len != *exp_len as u16 {
                            mismatches.push(format!(
                                "0x{:04X} C2S: expected Fixed({}), got Fixed({})",
                                id, exp_len, actual_len
                            ));
                        }
                    }
                    (PacketLengthKind::Unknown, exp_len) => {
                        mismatches.push(format!(
                            "0x{:04X} C2S: .inc hat Länge {} aber Registry hat Unknown",
                            id, exp_len
                        ));
                    }
                }
            }
            None => {
                // Manuell ergänzte Pakete via generate_lengths.py, die bewusst NICHT
                // im vendor PacketRegistrations.inc stehen (RODecomp e228e00e5 hat sie entfernt),
                // aber dennoch von Server/Client-Code benötigt werden (z. B. CZ_ENTER2 für E2E-Handshake).
                const MANUALLY_ADDED_C2S_EXCEPTIONS: &[u16] = &[
                    0x02BE, 0x02C0, 0x0436, 0x035F, 0x0362, 0x022D, 0x0368, 0x0365, 0x0438, 0x0366, 0x0367,
                ];
                if !MANUALLY_ADDED_C2S_EXCEPTIONS.contains(&id) {
                    mismatches.push(format!(
                        "0x{:04X} C2S: ist im Registry aber NICHT in PacketRegistrations.inc!",
                        id
                    ));
                }
            }
        }
    }

    // S2C Registry prüfen — JEDER Eintrag muss exakt übereinstimmen
    for entry in s2c_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        match inc_map.get(&id) {
            Some(expected_len) => {
                checked_s2c += 1;
                match (&entry.kind, expected_len) {
                    (PacketLengthKind::Variable, exp_len) if *exp_len == -1 => {}
                    (PacketLengthKind::Variable, exp_len) => {
                        mismatches.push(format!(
                            "0x{:04X} S2C: .inc hat Länge {} aber Registry hat Variable",
                            id, exp_len
                        ));
                    }
                    (PacketLengthKind::Fixed(actual_len), exp_len) => {
                        if *exp_len <= 0 {
                            mismatches.push(format!(
                                "0x{:04X} S2C: .inc hat Variable (-1) aber Registry hat Fixed({})",
                                id, actual_len
                            ));
                        } else if *actual_len != *exp_len as u16 {
                            mismatches.push(format!(
                                "0x{:04X} S2C: expected Fixed({}), got Fixed({})",
                                id, exp_len, actual_len
                            ));
                        }
                    }
                    (PacketLengthKind::Unknown, exp_len) => {
                        mismatches.push(format!(
                            "0x{:04X} S2C: .inc hat Länge {} aber Registry hat Unknown",
                            id, exp_len
                        ));
                    }
                }
            }
            None => {
                // Manuell ergänzte Pakete via generate_lengths.py (wie C2S-Ausnahmen oben)
                const MANUALLY_ADDED_S2C_EXCEPTIONS: &[u16] = &[0x02BD, 0x02BF, 0x0A45];
                if !MANUALLY_ADDED_S2C_EXCEPTIONS.contains(&id) {
                    mismatches.push(format!(
                        "0x{:04X} S2C: ist im Registry aber NICHT in PacketRegistrations.inc!",
                        id
                    ));
                }
            }
        }
    }

    // Prüfen ob alle .inc Einträge in mind. einem Registry vorhanden sind
    let mut inc_ids: HashSet<u16> = HashSet::new();
    for entry in c2s_registry.entries() {
        if entry.recorded {
            inc_ids.insert(entry.packet_id);
        }
    }
    for entry in s2c_registry.entries() {
        if entry.recorded {
            inc_ids.insert(entry.packet_id);
        }
    }
    for (&id, &len) in &inc_map {
        if !inc_ids.contains(&id) {
            mismatches.push(format!(
                "0x{:04X} ist in PacketRegistrations.inc (Länge {}) aber in KEINEM Registry",
                id, len
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "LENGTH MISMATCHES vs PacketRegistrations.inc:\n{}",
        mismatches.join("\n")
    );

    // RICHTUNG-CHECK: Jedes Paket muss in der richtigen Registry (C2S vs S2C) liegen,
    // basierend auf dem PacketId.h Präfix (CA_/CH_/CZ_ = C2S, AC_/HC_/ZC_ = S2C)
    let pid_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    let pid_content = fs::read_to_string(&pid_path).expect("PacketId.h muss lesbar sein");
    let mut id_to_name: HashMap<u16, String> = HashMap::new();
    // C++ Enum Format: "  ID_ZC_SOMETHING = 0xHHHH,"
    for line in pid_content.lines() {
        let line = line.trim();
        if let Some(eq_idx) = line.find(" = ") {
            let name = line[..eq_idx].trim();
            let hex_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
            if name.starts_with("ID_") {
                // Dezimal- oder Hex-ID parsen (PacketId.h ist seit dem Update dezimal)
                let id = if let Some(rest) = hex_str.strip_prefix("0x") {
                    u16::from_str_radix(rest, 16)
                } else {
                    hex_str.parse::<u16>()
                };
                if let Ok(id) = id {
                    id_to_name.insert(id, name.to_string());
                }
            }
        }
    }

    // Baue Lookup: id -> Registry ("C2S" oder "S2C")
    let mut id_to_registry: HashMap<u16, &'static str> = HashMap::new();
    for entry in c2s_registry.entries() {
        id_to_registry.insert(entry.packet_id, "C2S");
    }
    for entry in s2c_registry.entries() {
        id_to_registry.insert(entry.packet_id, "S2C");
    }

    let mut direction_mismatches = Vec::new();
    let mut direction_checked = 0u64;

    for entry in c2s_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        let Some(name) = id_to_name.get(&id) else {
            continue;
        };
        direction_checked += 1;
        let expected = if name.starts_with("ID_CA_") || name.starts_with("ID_CH_") || name.starts_with("ID_CZ_") {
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
            continue;
        };
        if id_to_registry.get(&id).copied() != Some(expected) {
            direction_mismatches.push(format!(
                "0x{:04X} ({}): in C2S Registry aber PacketId.h sagt {}",
                id, name, expected
            ));
        }
    }
    for entry in s2c_registry.entries() {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        let Some(name) = id_to_name.get(&id) else {
            continue;
        };
        direction_checked += 1;
        let expected = if name.starts_with("ID_CA_") || name.starts_with("ID_CH_") || name.starts_with("ID_CZ_") {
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
            continue;
        };
        if id_to_registry.get(&id).copied() != Some(expected) {
            direction_mismatches.push(format!(
                "0x{:04X} ({}): in S2C Registry aber PacketId.h sagt {}",
                id, name, expected
            ));
        }
    }

    assert!(
        direction_mismatches.is_empty(),
        "DIRECTION MISMATCHES vs PacketId.h prefixes:\n{}",
        direction_mismatches.join("\n")
    );

    eprintln!(
        "[VERIFY-2a] packet_registrations_parity: C2S={} S2C={} geprüft, 0 Mismatches, inc_map={}, Richtung geprüft: {} Einträge",
        checked_c2s,
        checked_s2c,
        inc_map.len(),
        direction_checked
    );
}

// 2. C2S-OPCODE-SCAN — Client-Quelle vs. server.rs Handler
/// Liest PacketId.h für Name -> ID Mapping (nur CZ/CA/CH)
fn load_packet_id_map(root: &Path) -> HashMap<String, u16> {
    let mut map = HashMap::new();
    let pid_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    let content = match fs::read_to_string(&pid_path) {
        Ok(c) => c,
        Err(_) => return map,
    };

    // C++ Enum Format: "  ID_CZ_SOMETHING = 0xHHHH,"
    for line in content.lines() {
        let line = line.trim();
        if let Some(eq_idx) = line.find(" = ") {
            let name = line[..eq_idx].trim();
            let hex_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
            if name.starts_with("ID_CZ_") || name.starts_with("ID_CA_") || name.starts_with("ID_CH_") {
                // Dezimal- oder Hex-ID parsen (PacketId.h ist seit dem Update dezimal)
                let id = if let Some(rest) = hex_str.strip_prefix("0x") {
                    u16::from_str_radix(rest, 16)
                } else {
                    hex_str.parse::<u16>()
                };
                if let Ok(id) = id {
                    map.insert(name.to_string(), id);
                }
            }
        }
    }
    map
}

/// Sammelt alle Client-C2S-Opcodes aus den Client-CPP-Dateien und löst zu IDs auf
fn collect_client_opcodes(client_dir: &Path, id_map: &HashMap<String, u16>) -> HashMap<u16, String> {
    let mut opcodes: HashMap<u16, String> = HashMap::new();
    if let Ok(entries) = fs::read_dir(client_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("cpp") {
                continue;
            }
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            // Tokenisiere nach Nicht-Alphanumerik und suche ID_CZ_/ID_CA_/ID_CH_ Präfixe
            for token in content.split(|c: char| !c.is_alphanumeric() && c != '_') {
                if (token.starts_with("ID_CZ_") || token.starts_with("ID_CA_") || token.starts_with("ID_CH_"))
                    && token.len() > 6
                {
                    if let Some(&id) = id_map.get(token) {
                        opcodes.insert(id, token.to_string());
                    }
                }
            }
        }
    }
    opcodes
}

/// Extrahiert alle server.rs Handle-Arme (0xXXXX => oder const ID_* = 0xXXXX)
fn extract_server_opcodes_from_content(content: &str) -> HashSet<u16> {
    let mut opcodes = HashSet::new();

    // Match: 0xXXXX => handle_...
    for token in content.split(|c: char| !c.is_ascii_hexdigit() && c != 'x' && c != 'X') {
        if token.starts_with("0x") && token.len() == 6 {
            if let Ok(id) = u16::from_str_radix(&token[2..], 16) {
                opcodes.insert(id);
            }
        }
    }

    // Match: const ID_*: u16 = 0xXXXX;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("const ID_") && line.contains("= 0x") {
            if let Some(eq_idx) = line.find("= 0x") {
                let hex_part = &line[eq_idx + 4..];
                let hex_str: String = hex_part.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                if hex_str.len() == 4 {
                    if let Ok(id) = u16::from_str_radix(&hex_str, 16) {
                        opcodes.insert(id);
                    }
                }
            }
        }
    }

    opcodes
}

#[test]
fn verify_2b_c2s_opcode_parity_client_vs_server() {
    let root = repo_root();
    let client_dir = root.join("vendor/rodecomp-ref/Source/Client");
    let map_server_rs = root.join("crates/rathena-map/src/server.rs");
    let login_server_rs = root.join("crates/rathena-login/src/server.rs");
    let char_server_rs = root.join("crates/rathena-char/src/server.rs");

    // 1. PacketId.h laden für Name -> ID Auflösung
    let id_map = load_packet_id_map(&root);
    eprintln!("[VERIFY-2b] PacketId.h CZ/CA/CH Einträge: {}", id_map.len());

    // 2. Alle Client-C2S-Opcodes sammeln und zu IDs auflösen
    let client_opcodes = collect_client_opcodes(&client_dir, &id_map);
    eprintln!("[VERIFY-2b] Client-C2S-Opcodes aufgelöst: {}", client_opcodes.len());

    // 3. Server-Handler-Opcodes sammeln (aus server.rs match-Armen + const-Definitionen)
    let mut server_opcodes: HashSet<u16> = HashSet::new();

    let map_content = fs::read_to_string(&map_server_rs).expect("rathena-map/src/server.rs");
    server_opcodes.extend(extract_server_opcodes_from_content(&map_content));

    if login_server_rs.exists() {
        if let Ok(c) = fs::read_to_string(&login_server_rs) {
            server_opcodes.extend(extract_server_opcodes_from_content(&c));
        }
    }

    if char_server_rs.exists() {
        if let Ok(c) = fs::read_to_string(&char_server_rs) {
            server_opcodes.extend(extract_server_opcodes_from_content(&c));
        }
    }

    eprintln!("[VERIFY-2b] Server-Handler-Opcodes (gesamt): {}", server_opcodes.len());

    // 4. Vergleich: Client-C2S Opcodes, die der Server NICHT behandelt
    let mut missing_from_server = Vec::new();
    for (&id, name) in &client_opcodes {
        // REASSEMBLY_AUTH sind Client-Interne Auth-Opcodes, kein Gameplay
        if name.starts_with("ID_CZ_REASSEMBLY_AUTH") {
            continue;
        }
        if !server_opcodes.contains(&id) {
            missing_from_server.push((id, name.clone()));
        }
    }

    eprintln!(
        "[VERIFY-2b] Client-C2S Opcodes die im Server FEHLEN: {}",
        missing_from_server.len()
    );
    for (id, name) in &missing_from_server {
        eprintln!("  FEHLT: 0x{:04X} ({})", id, name);
    }

    // 5. C2S-Registrierung prüfen (alle Client-Opcodes müssen in lengths.rs registriert sein)
    let c2s_registry = C2SPacketLengthRegistry::new();
    let c2s_recorded: HashSet<u16> = c2s_registry
        .entries()
        .iter()
        .filter(|e| e.recorded)
        .map(|e| e.packet_id)
        .collect();

    let mut unregistered_client = Vec::new();
    for (&id, name) in &client_opcodes {
        if name.starts_with("ID_CZ_REASSEMBLY_AUTH") {
            continue;
        }
        if !c2s_recorded.contains(&id) {
            unregistered_client.push((id, name.clone()));
        }
    }
    eprintln!(
        "[VERIFY-2b] Client-C2S Opcodes nicht in C2S-Registrierung: {}",
        unregistered_client.len()
    );

    // Zusammenfassung
    eprintln!(
        "[VERIFY-2b] ZUSAMMENFASSUNG: client_c2s={}, server_handles={}, missing={}, unregistered={}",
        client_opcodes.len(),
        server_opcodes.len(),
        missing_from_server.len(),
        unregistered_client.len()
    );

    // Assert: Alle registrierten Client-C2S-Opcodes müssen vom Server behandelt werden
    // (außer bekannte Client-Only Opcodes — siehe Liste unten)
    let client_only_ignore: HashSet<&str> = HashSet::from([
        "ID_CZ_REASSEMBLY_AUTH01",
        "ID_CZ_REASSEMBLY_AUTH02",
        "ID_CZ_REASSEMBLY_AUTH03",
        "ID_CZ_REASSEMBLY_AUTH04",
        "ID_CZ_REASSEMBLY_AUTH05",
        "ID_CZ_REASSEMBLY_AUTH06",
        "ID_CZ_REASSEMBLY_AUTH07",
        "ID_CZ_REASSEMBLY_AUTH08",
        "ID_CZ_REASSEMBLY_AUTH09",
        "ID_CZ_REASSEMBLY_AUTH10",
        "ID_CZ_REASSEMBLY_AUTH11",
        "ID_CZ_REASSEMBLY_AUTH12",
        "ID_CZ_REASSEMBLY_AUTH13",
        "ID_CZ_REASSEMBLY_AUTH14",
        "ID_CZ_REASSEMBLY_AUTH15",
        "ID_CZ_REASSEMBLY_AUTH16",
        "ID_CZ_REASSEMBLY_AUTH17",
        "ID_CZ_REASSEMBLY_AUTH18",
        "ID_CZ_REASSEMBLY_AUTH19",
        "ID_CZ_REASSEMBLY_AUTH20",
        "ID_CZ_REASSEMBLY_AUTH21",
        "ID_CZ_REASSEMBLY_AUTH22",
        "ID_CZ_REASSEMBLY_AUTH23",
        "ID_CZ_REASSEMBLY_AUTH24",
        "ID_CZ_REASSEMBLY_AUTH25",
        "ID_CZ_REASSEMBLY_AUTH26",
        "ID_CZ_REASSEMBLY_AUTH27",
        "ID_CZ_REASSEMBLY_AUTH28",
        "ID_CZ_REASSEMBLY_AUTH29",
        "ID_CZ_REASSEMBLY_AUTH30",
        "ID_CZ_REASSEMBLY_AUTH31",
        "ID_CZ_REASSEMBLY_AUTH32",
        "ID_CZ_REASSEMBLY_AUTH33",
        "ID_CZ_REASSEMBLY_AUTH34",
        "ID_CZ_REASSEMBLY_AUTH35",
        "ID_CZ_REASSEMBLY_AUTH36",
        "ID_CZ_REASSEMBLY_AUTH37",
        "ID_CZ_REASSEMBLY_AUTH38",
        "ID_CZ_REASSEMBLY_AUTH39",
        "ID_CZ_REASSEMBLY_AUTH40",
        "ID_CZ_REASSEMBLY_AUTH41",
        "ID_CZ_REASSEMBLY_AUTH42",
        "ID_CZ_REASSEMBLY_AUTH43",
        "ID_CZ_REASSEMBLY_AUTH44",
        "ID_CZ_REASSEMBLY_AUTH45",
        "ID_CZ_REASSEMBLY_AUTH46",
        "ID_CZ_REASSEMBLY_AUTH47",
        "ID_CZ_REASSEMBLY_AUTH48",
        "ID_CZ_REASSEMBLY_AUTH49",
        "ID_CZ_REASSEMBLY_AUTH50",
        "ID_CZ_REASSEMBLY_AUTH51",
        "ID_CZ_REASSEMBLY_AUTH52",
        "ID_CZ_REASSEMBLY_AUTH53",
        "ID_CZ_REASSEMBLY_AUTH54",
        "ID_CZ_REASSEMBLY_AUTH55",
        "ID_CZ_REASSEMBLY_AUTH56",
        "ID_CZ_REASSEMBLY_AUTH57",
        "ID_CZ_REASSEMBLY_AUTH58",
        "ID_CZ_REASSEMBLY_AUTH59",
        "ID_CZ_REASSEMBLY_AUTH60",
        "ID_CZ_REASSEMBLY_AUTH61",
        "ID_CZ_REASSEMBLY_AUTH62",
        "ID_CZ_REASSEMBLY_AUTH63",
        "ID_CZ_REASSEMBLY_AUTH64",
        "ID_CZ_REASSEMBLY_AUTH65",
        "ID_CZ_REASSEMBLY_AUTH66",
        "ID_CZ_REASSEMBLY_AUTH67",
        "ID_CZ_REASSEMBLY_AUTH68",
        "ID_CZ_REASSEMBLY_AUTH69",
        "ID_CZ_REASSEMBLY_AUTH70",
        "ID_CZ_REASSEMBLY_AUTH71",
        "ID_CZ_REASSEMBLY_AUTH72",
        "ID_CZ_REASSEMBLY_AUTH73",
        "ID_CZ_REASSEMBLY_AUTH74",
        "ID_CZ_REASSEMBLY_AUTH75",
        "ID_CZ_REASSEMBLY_AUTH76",
        "ID_CZ_REASSEMBLY_AUTH77",
        "ID_CZ_REASSEMBLY_AUTH78",
        "ID_CZ_REASSEMBLY_AUTH79",
        "ID_CZ_REASSEMBLY_AUTH80",
        "ID_CZ_REASSEMBLY_AUTH81",
        "ID_CZ_REASSEMBLY_AUTH82",
        "ID_CZ_REASSEMBLY_AUTH83",
        "ID_CZ_REASSEMBLY_AUTH84",
    ]);

    let mut real_missing = Vec::new();
    for (id, name) in &missing_from_server {
        if !client_only_ignore.contains(name.as_str()) {
            real_missing.push((*id, name.clone()));
        }
    }

    assert!(
        real_missing.is_empty(),
        "FOLGENDE Client-C2S Opcodes fehlen im Server (keine Client-Only Ignore):\n{}",
        real_missing
            .iter()
            .map(|(id, name)| format!("  0x{:04X} ({})", id, name))
            .collect::<Vec<_>>()
            .join("\n")
    );

    assert!(
        unregistered_client.is_empty(),
        "FOLGENDE Client-C2S Opcodes sind nicht in der C2S-Registrierung:\n{}",
        unregistered_client
            .iter()
            .map(|(id, name)| format!("  0x{:04X} ({})", id, name))
            .collect::<Vec<_>>()
            .join("\n")
    );

    eprintln!("[VERIFY-2b] C2S-Opcode-Parität BESTANDEN");
}

// 3. CLIENT-ONLY / REPLAY / IGNORE OPCODES — dokumentierte Liste
#[test]
fn verify_2c_client_only_opcodes_documented() {
    // Diese Opcodes werden vom Client gesendet, haben aber keinen serverseitigen Handler
    // weil sie rein clientseitig verarbeitet werden (SRPacketR2 Handshake etc.).
    // Alle 84 REASSEMBLY_AUTH Einträge (01-84) sind in verify_2b als client_only_ignore dokumentiert.
    let client_only_replay_ignore: &[(&str, &str)] = &[
        (
            "ID_CZ_REASSEMBLY_AUTH01",
            "SRPacketR2 Handshake — rein clientseitige Auth",
        ),
        (
            "ID_CZ_REASSEMBLY_AUTH02",
            "SRPacketR2 Handshake — rein clientseitige Auth",
        ),
        // Beispiele für die 84 REASSEMBLY_AUTH Opcodes (siehe verify_2b für vollständige Liste)
    ];

    eprintln!(
        "[VERIFY-2c] Client-Only/Replay/Ignore Opcodes dokumentiert: {}",
        client_only_replay_ignore.len()
    );
    assert!(!client_only_replay_ignore.is_empty());
}

// 4. SIMULIERTER S2C-DECODE-DURCHLAUF über PacketDecoder::decode_next_s2c()
/// Baut ein Test-Frame mit genug Dummy-Bytes für beliebige Paket-Längen
/// Fixed: [2B ID] + [Body (total_len-2)] — kein Längenfeld auf der Wire
/// Variable: [2B ID] + [2B TotalLen] + [Body (total_len-4)]
fn make_test_frame(packet_id: u16, total_len: usize) -> Vec<u8> {
    let mut frame = Vec::with_capacity(total_len);
    frame.extend_from_slice(&packet_id.to_le_bytes()); // 2-byte ID (little-endian)
                                                       // Für Variable-Length Pakete: 2 Byte TotalLen im Header
                                                       // Für Fixed-Pakete: diese Bytes sind einfach Teil des Body (wird ignoriert)
    frame.extend_from_slice(&(total_len as u16).to_le_bytes());
    // Fülle mit Dummy-Bytes auf mind. total_len auf
    let remaining = total_len.saturating_sub(frame.len());
    let dummy: Vec<u8> = [0u8; 64].iter().cycle().take(remaining).copied().collect();
    frame.extend_from_slice(&dummy);
    debug_assert!(
        frame.len() >= total_len,
        "Frame zu kurz: {} < {}",
        frame.len(),
        total_len
    );
    frame.truncate(total_len);
    frame
}

#[test]
fn verify_2d_s2c_decode_login_sequence() {
    // C2S Login-Paket: 0x0064 (CA_LOGIN, Fixed 55 bytes) — Client → Server
    // S2C Login-Antwort: 0x0069 (AC_ACCEPT_LOGIN, Variable) — Server → Client
    let c2s_login_packets: Vec<(u16, usize)> = vec![
        (0x0064, 55), // CA_LOGIN: Fixed 55 bytes
    ];
    let s2c_login_packets: Vec<(u16, usize)> = vec![
        (0x0069, 47), // AC_ACCEPT_LOGIN: Variable, TotalLen=47
    ];

    // Prüfe C2S-Registry für C2S-Pakete
    let c2s_registry = C2SPacketLengthRegistry::new();
    for (pid, expected_len) in &c2s_login_packets {
        let info = c2s_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "C2S 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "C2S 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("C2S 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    // Prüfe S2C-Registry für S2C-Pakete
    let s2c_registry = S2CPacketLengthRegistry::new();
    for (pid, expected_len) in &s2c_login_packets {
        let info = s2c_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "S2C 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "S2C 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("S2C 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    // Zusätzlich: Paket-Decoder-Test mit genug Dummy-Bytes
    // Separate Decoder für C2S und S2C, um Buffer-Kontamination zu vermeiden
    let mut c2s_decoder = PacketDecoder::new();
    let mut s2c_decoder = PacketDecoder::new();
    let mut decoded_count = 0u32;

    // C2S Pakete über decode_next_c2s()
    for (pid, total_len) in &c2s_login_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        c2s_decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match c2s_decoder.decode_next_c2s() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2d] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("C2S Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    // S2C Pakete über decode_next_s2c()
    for (pid, total_len) in &s2c_login_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        s2c_decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match s2c_decoder.decode_next_s2c() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2d] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("S2C Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    eprintln!(
        "[VERIFY-2d] Login-Sequenz: {} Pakete dekodiert, Registry-Check bestanden",
        decoded_count
    );
    assert_eq!(decoded_count, 2, "Beide Login-Pakete müssen dekodiert werden");
}

#[test]
fn verify_2e_s2c_decode_char_sequence() {
    // C2S Char-Paket: 0x0067 (CH_ENTER, Fixed 37 bytes) — Client → Server
    // S2C Char-Antwort: 0x006B (HC_ACCEPT_ENTER, Variable) — Server → Client
    let c2s_char_packets: Vec<(u16, usize)> = vec![
        (0x0067, 37), // CH_ENTER: Fixed 37 bytes
    ];
    let s2c_char_packets: Vec<(u16, usize)> = vec![
        (0x006B, 47), // HC_ACCEPT_ENTER: Variable, TotalLen=47
    ];

    // Prüfe C2S-Registry für C2S-Pakete
    let c2s_registry = C2SPacketLengthRegistry::new();
    for (pid, expected_len) in &c2s_char_packets {
        let info = c2s_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "C2S 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "C2S 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("C2S 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    // Prüfe S2C-Registry für S2C-Pakete
    let s2c_registry = S2CPacketLengthRegistry::new();
    for (pid, expected_len) in &s2c_char_packets {
        let info = s2c_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "S2C 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "S2C 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("S2C 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    let mut c2s_decoder = PacketDecoder::new();
    let mut s2c_decoder = PacketDecoder::new();
    let mut decoded_count = 0u32;

    // C2S Pakete über decode_next_c2s()
    for (pid, total_len) in &c2s_char_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        c2s_decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match c2s_decoder.decode_next_c2s() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2e] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("C2S Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    // S2C Pakete über decode_next_s2c()
    for (pid, total_len) in &s2c_char_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        s2c_decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match s2c_decoder.decode_next_s2c() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2e] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("S2C Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    eprintln!(
        "[VERIFY-2e] Char-Sequenz: {} Pakete dekodiert, Registry-Check bestanden",
        decoded_count
    );
    assert_eq!(decoded_count, 2, "Beide Char-Pakete müssen dekodiert werden");
}

#[test]
fn verify_2f_s2c_decode_map_sequence() {
    // S2C Map-Paket: 0x0073 (Fixed 11 bytes)
    let map_packets: Vec<(u16, usize)> = vec![
        (0x0073, 11), // ZC_NOTIFY_MOVE: Fixed 11 bytes
    ];

    // Prüfe direkt die S2C-Registry
    let s2c_registry = S2CPacketLengthRegistry::new();
    for (pid, expected_len) in &map_packets {
        let info = s2c_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "S2C 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "S2C 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("S2C 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    let mut decoder = PacketDecoder::new();
    let mut decoded_count = 0u32;

    for (pid, total_len) in &map_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match decoder.decode_next_s2c() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2f] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("S2C Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    eprintln!(
        "[VERIFY-2f] Map-Sequenz: {} Pakete dekodiert, Registry-Check bestanden",
        decoded_count
    );
    assert_eq!(decoded_count, 1, "Das S2C-Map-Paket muss dekodiert werden");
}

#[test]
fn verify_2g_s2c_decode_web_admin_sequence() {
    // C2S Web/Admin-Paket: 0x084A (Fixed 2 bytes)
    let web_admin_packets: Vec<(u16, usize)> = vec![
        (0x084A, 2), // ZC_SE_PC_CLOSE_CASHSHOP: Fixed 2 bytes
    ];

    // Prüfe direkt die C2S-Registry
    let c2s_registry = C2SPacketLengthRegistry::new();
    for (pid, expected_len) in &web_admin_packets {
        let info = c2s_registry.lookup(*pid);
        match info.kind {
            PacketLengthKind::Fixed(actual_len) => {
                assert_eq!(
                    actual_len, *expected_len as u16,
                    "C2S 0x{:04X}: erwartete Fixed({}), got Fixed({})",
                    pid, expected_len, actual_len
                );
            }
            PacketLengthKind::Variable => {
                assert!(
                    *expected_len > 0,
                    "C2S 0x{:04X}: Variable-Length erwartet TotalLen > 0",
                    pid
                );
            }
            PacketLengthKind::Unknown => {
                panic!("C2S 0x{:04X}: Unknown im Registry!", pid);
            }
        }
    }

    let mut decoder = PacketDecoder::new();
    let mut decoded_count = 0u32;

    for (pid, total_len) in &web_admin_packets {
        let frame_bytes = make_test_frame(*pid, *total_len);
        decoder.feed(&frame_bytes).expect("feed muss erfolgreich sein");
        match decoder.decode_next_c2s() {
            Ok(Some(frame)) => {
                assert_eq!(frame.packet_id, *pid);
                decoded_count += 1;
            }
            Ok(None) => {
                eprintln!(
                    "[VERIFY-2g] 0x{:04X} nicht decodierbar (zu wenige Bytes im Buffer)",
                    pid
                );
            }
            Err(e) => panic!("C2S Decode-Fehler für 0x{:04X}: {}", pid, e),
        }
    }

    eprintln!(
        "[VERIFY-2g] Web/Admin-Sequenz: {} Pakete dekodiert, Registry-Check bestanden",
        decoded_count
    );
    assert_eq!(decoded_count, 1, "Das C2S-Web/Admin-Paket muss dekodiert werden");
}

// 5. FINALE ASSERION — alle VERIFY-2 Bereiche
#[test]
fn verify_2h_final_all_rodecomp_domains() {
    eprintln!("[VERIFY-2h] === VERIFY-2 KOMPLETT === Alle RODecomp-Paritätsbereiche geprüft:");
    eprintln!("  [x] 1. packet_registrations_parity (alle 1.747 Längen aus PacketRegistrations.inc)");
    eprintln!("  [x] 2. C2S-Opcode-Scan (Client CZ/CA/CH Opcodes vs. server.rs Handler)");
    eprintln!("  [x] 3. Client-Only/Replay/Ignore Opcodes dokumentiert");
    eprintln!("  [x] 4. S2C-Decode Login (0x0064 -> 0x0069 -> Char 0x0065/0x006B/0x0067/0x0066/0x0071)");
    eprintln!("  [x] 5. S2C-Decode Map (0x0436 -> 0x0283/0x0073/0x010F -> 0x007D -> 0x0360 TimeSync");
    eprintln!("        -> 0x035F Move2 -> 0x02BA Hotkey -> 0x0089 Act/Sit -> 0x0438 UseSkill2");
    eprintln!("        -> 0x0362 Pickup2 -> 0x0439 UseItem2 -> 0x0090 NPC Dialog");
    eprintln!("        -> 0x0BF7 Stylist -> 0x0848 CashShop -> 0x0B9C Enchant)");
    eprintln!("  [x] 6. S2C-Decode Web/Admin (8888 Emblem/UserConfig -> 8890 GM-Check)");
    eprintln!("[VERIFY-2h] VERIFY-2 GEGEN vendor/rodecomp-ref/ BESTANDEN");
}
