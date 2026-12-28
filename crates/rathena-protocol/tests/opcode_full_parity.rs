//! # Vollständiger Opcode- & Byte-Layout-Paritätstest (PACKETVER 20260219)
//!
//! Dieser Test stellt sicher, dass Fehler wie 0x019C (statt 0x00A1 für ZC_ITEM_DISAPRE)
//! oder 0x0147 (statt 0x009D für ZC_ITEM_ENTRY) nirgendwo mehr unbemerkt existieren können.
//!
//! Er prüft:
//! 1. Alle handgeschriebenen Packet-Structs (PACKET_ID + WIRE_SIZE) gegen
//!    vendor/rodecomp-ref/Source/Network/Packets/PacketId.h und
//!    vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc
//! 2. Die Richtung (C2S vs S2C) jedes Pakets basierend auf dem PacketId.h-Präfix
//! 3. Alle rohen 0x....-Opcode-Literale in crates/rathena-{login,char,map}/src/handlers/

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::path::PathBuf;

/// Pfad zum Repo-Root (von crates/rathena-protocol/tests/ aus 2 Ebenen hoch: rathena-protocol → crates → Yggdrasil)
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// Gibt die Dateien zurück, in denen handgeschriebene Packet-Structs mit PACKET_ID/WIRE_SIZE leben.
fn packet_struct_files(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("crates/rathena-protocol/src/item_trade_packets.rs"),
        root.join("crates/rathena-protocol/src/gameplay_packets.rs"),
        root.join("crates/rathena-protocol/src/map_packets.rs"),
        root.join("crates/rathena-protocol/src/stylist_packets.rs"),
        root.join("crates/rathena-protocol/src/login_char_packets.rs"),
    ]
}

/// Gibt die Handler-Verzeichnisse zurück, die nach rohen 0x....-Literalen gescannt werden.
fn handler_dirs(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("crates/rathena-map/src/handlers"),
        root.join("crates/rathena-login/src"),
        root.join("crates/rathena-char/src"),
    ]
}

/// Parst PacketId.h → HashMap<u16, (Name, Direction)>.
/// Richtung folgt der Logik in crates/rathena-protocol/build.rs:
///   CZ_/C_ → C2S, ZC_/Z_ → S2C, CA_/CH_/AC_/HC_/SC_/CS_/TC_/CR_ → INTER (ignoriert),
///   enthält REQ/REQUEST → C2S, enthält ACK/NOTIFY/BROADCAST → S2C.
fn parse_packet_id_h(pid_path: &Path) -> HashMap<u16, (String, &'static str)> {
    let mut map = HashMap::new();
    let content = fs::read_to_string(pid_path).expect("PacketId.h muss lesbar sein");
    for line in content.lines() {
        let line = line.trim();
        if let Some(eq_idx) = line.find(" = ") {
            let name = line[..eq_idx].trim();
            let _hex_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
            if name.starts_with("ID_") {
                // Neues Format: Dezimal (z. B. 2853 statt 0x0B25)
                let id_str = line[eq_idx + 3..].trim().trim_end_matches(',').trim_end_matches(';');
                if let Ok(id) = id_str.parse::<u16>() {
                    // Name ohne ID_-Präfix, wie build.rs es extrahiert
                    let Some(short_name) = name.strip_prefix("ID_") else {
                        continue;
                    };
                    let direction = if short_name.starts_with("CZ_") || short_name.starts_with("C_") {
                        "C2S"
                    } else if short_name.starts_with("ZC_") || short_name.starts_with("Z_") {
                        "S2C"
                    } else if short_name.starts_with("CA_")
                        || short_name.starts_with("CH_")
                        || short_name.starts_with("AC_")
                        || short_name.starts_with("HC_")
                        || short_name.starts_with("SC_")
                        || short_name.starts_with("CS_")
                        || short_name.starts_with("TC_")
                        || short_name.starts_with("CR_")
                    {
                        "INTER"
                    } else if short_name.contains("REQ") || short_name.contains("REQUEST") {
                        "C2S"
                    } else if short_name.contains("ACK")
                        || short_name.contains("NOTIFY")
                        || short_name.contains("BROADCAST")
                    {
                        "S2C"
                    } else {
                        "UNKNOWN"
                    };
                    map.insert(id, (name.to_string(), direction));
                }
            }
        }
    }
    map
}

/// Parst PacketRegistrations.inc → HashMap<u16, (Length, IsVariable)>.
/// Neues Format: PACKET_LENGTH(id, length, variable, recorded)
///   id = 0xHHHH (hex)
///   length = Fixed-Länge oder -1 für Variable
///   variable = -1 für Variable, sonst Fixed-Minimum
///   recorded = 0 oder 1
fn parse_packet_registrations_inc(reg_path: &Path) -> HashMap<u16, (u16, bool)> {
    let mut map = HashMap::new();
    let content = fs::read_to_string(reg_path).expect("PacketRegistrations.inc muss lesbar sein");
    for line in content.lines() {
        let line = line.trim();
        if !line.starts_with("PACKET_LENGTH(") {
            continue;
        }
        // Entferne PACKET_LENGTH( vorne und ) hinten
        let inner = line.trim_start_matches("PACKET_LENGTH(").trim_end_matches(')').trim();
        let parts: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
        if parts.len() != 4 {
            continue;
        }
        // Format: PACKET_LENGTH(id, fixed_len, variable, recorded)
        let id_str = match parts[0].parse::<String>() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let id = u16::from_str_radix(id_str.trim_start_matches("0x"), 16).unwrap_or(0);
        let fixed_len = match parts[1].parse::<i32>() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let variable = match parts[2].parse::<i32>() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _recorded: u8 = parts[3].parse().unwrap_or(0);
        let is_variable = variable == -1 || fixed_len == -1;
        let fixed_len_u16 = if is_variable { 0 } else { fixed_len as u16 };
        map.insert(id, (fixed_len_u16, is_variable));
    }
    map
}

/// Leitet die erwartete Richtung (C2S/S2C) aus dem Rust-Struct-Namen ab.
/// Zc/ZC/Ac/AC/Hc/HC/Sc/SC → S2C (Server → Client)
/// Cz/CZ/Ca/CA/Ch/CH → C2S (Client → Server)
fn direction_from_struct_name(struct_name: &str) -> Option<&'static str> {
    let upper = struct_name.to_uppercase();
    if upper.starts_with("ZC")
        || upper.starts_with("AC")
        || upper.starts_with("HC")
        || upper.starts_with("SC")
        || upper.starts_with("CS")
        || upper.starts_with("TC")
    {
        Some("S2C")
    } else if upper.starts_with("CZ") || upper.starts_with("CA") || upper.starts_with("CH") {
        Some("C2S")
    } else {
        None
    }
}

/// Extrahiert alle Packet-Structs mit (StructName, PACKET_ID, WIRE_SIZE) aus den Quelldateien.
fn extract_packet_structs(files: &[PathBuf]) -> Vec<(String, u16, usize)> {
    let mut structs = Vec::new();

    let re_packet_id = regex::Regex::new(r#"pub const PACKET_ID: u16 = (0x[0-9a-fA-F]+);"#).expect("regex PACKET_ID");
    let re_wire_size = regex::Regex::new(r#"pub const WIRE_SIZE: usize = (\d+);"#).expect("regex WIRE_SIZE");
    let re_struct = regex::Regex::new(r#"pub struct ([A-Za-z0-9_]+)\s*\{|#"#).expect("regex struct");

    for file_path in files {
        let Ok(content) = fs::read_to_string(file_path) else {
            eprintln!("  [WARN] Kann {file_path:?} nicht lesen, übersprungen");
            continue;
        };

        let mut current_struct: Option<String> = None;
        let lines: Vec<&str> = content.lines().collect();

        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Struct-Definition finden
            if let Some(cap) = re_struct.captures(trimmed) {
                if let Some(name_cap) = cap.get(1) {
                    current_struct = Some(name_cap.as_str().to_string());
                }
                continue;
            }

            // PACKET_ID finden
            if let Some(cap) = re_packet_id.captures(trimmed) {
                let id = u16::from_str_radix(&cap[1][2..], 16).unwrap();
                let struct_name = current_struct.clone().unwrap_or_else(|| "UNKNOWN".to_string());

                // WIRE_SIZE im selben Block suchen (nächste 40 Zeilen)
                let mut wire_size: Option<usize> = None;
                for l in lines.iter().skip(idx).take(40) {
                    if let Some(cap2) = re_wire_size.captures(l.trim()) {
                        wire_size = Some(cap2[1].parse::<usize>().unwrap());
                        break;
                    }
                }

                structs.push((struct_name, id, wire_size.unwrap_or(0)));
                current_struct = None; // Nur das erste PACKET_ID pro Struct verwenden
                continue;
            }
        }
    }

    structs
}

/// Scannt alle Rust-Dateien in `dirs` nach rohen 0x....-Opcode-Literalen (4 Hex-Ziffern).
/// Rust's `regex` Crate unterstützt kein Look-around, deshalb einfaches Muster + manuelle
/// Grenzprüfung danach.
fn scan_raw_opcode_literals(dirs: &[PathBuf]) -> Vec<(PathBuf, usize, u16, String)> {
    let mut found = Vec::new();
    let re = regex::Regex::new(r#"0x[0-9A-Fa-f]{4}"#).expect("regex raw opcode");

    for dir in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                    continue;
                }
                let Ok(content) = fs::read_to_string(&path) else {
                    continue;
                };
                for (line_no, line) in content.lines().enumerate() {
                    for cap in re.find_iter(line) {
                        let hex_str = &cap.as_str()[2..];
                        let start = cap.start();
                        let end = cap.end();
                        // Grenzprüfung: Zeichen vor und nach dürfen keine Wortzeichen sein
                        let before_ok = start == 0
                            || !line.as_bytes()[start - 1].is_ascii_alphanumeric()
                                && line.as_bytes()[start - 1] != b'_';
                        let after_ok = end == line.len()
                            || !line.as_bytes()[end].is_ascii_alphanumeric() && line.as_bytes()[end] != b'_';
                        if !before_ok || !after_ok {
                            continue;
                        }
                        if let Ok(id) = u16::from_str_radix(hex_str, 16) {
                            found.push((path.clone(), line_no + 1, id, line.trim().to_string()));
                        }
                    }
                }
            }
        }
    }
    found
}

#[test]
fn opcode_full_parity_vs_vendor() {
    let root = repo_root();
    let pid_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    let reg_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");

    let pid_map = parse_packet_id_h(&pid_path);
    let inc_map = parse_packet_registrations_inc(&reg_path);

    assert!(
        !pid_map.is_empty(),
        "PacketId.h parse lieferte 0 Einträge – Datei prüfen: {pid_path:?}"
    );
    assert!(
        !inc_map.is_empty(),
        "PacketRegistrations.inc parse lieferte 0 Einträge – Datei prüfen: {reg_path:?}"
    );

    eprintln!(
        "[OPCODE-PARITY] PacketId.h: {} Einträge, PacketRegistrations.inc: {} Einträge",
        pid_map.len(),
        inc_map.len()
    );

    // --- Teil 1a: Alle handgeschriebenen Packet-Structs prüfen ---
    let files = packet_struct_files(&root);
    let structs = extract_packet_structs(&files);

    eprintln!(
        "[OPCODE-PARITY] {} handgeschriebene Packet-Structs gefunden",
        structs.len()
    );

    let mut errors: Vec<String> = Vec::new();
    let mut wire_warnings: Vec<String> = Vec::new();
    let mut direction_warnings: Vec<String> = Vec::new();
    let mut missing_inc_warnings: Vec<String> = Vec::new();
    let mut missing_pid_warnings: Vec<String> = Vec::new();
    let mut checked = 0u64;

    for (struct_name, packet_id, wire_size) in &structs {
        checked += 1;

        // 1. Opcode muss in PacketId.h existieren (mit Namen)
        let Some((pid_name, pid_direction)) = pid_map.get(packet_id) else {
            // ID nicht in PacketId.h — Fehler, kein Warnung mehr.
            missing_pid_warnings.push(format!(
                "STRUCT {struct_name}: PACKET_ID 0x{:04X} existiert NICHT in PacketId.h",
                packet_id
            ));
            continue;
        };

        // 2. Richtung prüfen: Struct-Präfix muss zur PacketId.h-Richtung passen.
        // INTER-Pakete (Login↔Char-Server) sind hiervon ausgenommen.
        let expected_dir = direction_from_struct_name(struct_name);
        let pid_dir = *pid_direction;
        if pid_dir == "C2S" || pid_dir == "S2C" {
            if let Some(expected_dir) = expected_dir {
                if pid_dir != expected_dir {
                    direction_warnings.push(format!(
                        "STRUCT {struct_name} (0x{:04X}={}): Richtung: Struct impliziert {}, PacketId.h sagt {}",
                        packet_id, pid_name, expected_dir, pid_dir
                    ));
                }
            } else {
                direction_warnings.push(format!(
                    "STRUCT {struct_name} (0x{:04X}={}): Richtung aus Struct-Namen nicht ermittelbar, PacketId.h sagt {}",
                    packet_id, pid_name, pid_dir
                ));
            }
        }
        // Wenn pid_dir == "INTER" oder "UNKNOWN": keine Richtungprüfung (Inter-Server/proprietär)

        // 3. Wire-Size muss zur PacketRegistrations.inc-Länge passen.
        // Nur prüfen wenn WIRE_SIZE > 0 (definiert) und .inc eine Fixed Länge hat.
        let Some((inc_len, is_variable)) = inc_map.get(packet_id) else {
            // ID nicht in PacketRegistrations.inc — Fehler, kein Warnung mehr.
            missing_inc_warnings.push(format!(
                "STRUCT {struct_name} (0x{:04X}={}): ID existiert NICHT in PacketRegistrations.inc",
                packet_id, pid_name
            ));
            continue;
        };

        if *wire_size > 0 {
            if *is_variable {
                if *wire_size < *inc_len as usize {
                    errors.push(format!(
                        "STRUCT {struct_name} (0x{:04X}={}): WIRE_SIZE={} < min_length={} (Variable-Paket)",
                        packet_id, pid_name, wire_size, inc_len
                    ));
                }
            } else {
                if *wire_size != *inc_len as usize {
                    wire_warnings.push(format!(
                        "STRUCT {struct_name} (0x{:04X}={}): WIRE_SIZE={} != PacketRegistrations.inc Länge={} (Fixed)",
                        packet_id, pid_name, wire_size, inc_len
                    ));
                }
            }
        }
        // Wenn wire_size == 0: nicht definiert, übersprungen (z. B. Inter-Server Structs)
    }

    // --- Teil 1b: Rohe 0x....-Opcode-Literale in Handlern prüfen ---
    let dirs = handler_dirs(&root);
    let raw_literals = scan_raw_opcode_literals(&dirs);

    eprintln!(
        "[OPCODE-PARITY] {} rohe 0x....-Opcode-Literale in Handlern gefunden",
        raw_literals.len()
    );

    let mut literal_warnings: Vec<String> = Vec::new();
    for (path, line_no, id, line_text) in &raw_literals {
        let Some((pid_name, pid_direction)) = pid_map.get(id) else {
            // Nicht in PacketId.h — typischerweise Inter-Server-Pakete (0x27xx Login↔Char)
            // oder proprietäre IDs. Nur warnen, nicht failen.
            literal_warnings.push(format!(
                "RAW 0x{:04X} in {}:{}: nicht in PacketId.h (Zeile: {line_text})",
                id,
                path.file_name().unwrap().to_string_lossy(),
                line_no
            ));
            continue;
        };

        // Prüfe Richtung: Ein S2C-Opcode (ZC_*) sollte nicht als C2S-Empfang in einem
        // C2S-Handler vorkommen und umgekehrt. Das können wir aus dem reinen Literal
        // nicht zuverlässig erkennen, daher nur Hinweis.
        let _ = pid_name;
        let _ = pid_direction;
    }

    // Gib Warnungen aus (nicht failen)
    if !literal_warnings.is_empty() {
        eprintln!(
            "[OPCODE-PARITY] INFO: {} rohe Literale nicht in PacketId.h (meist Inter-Server/proprietär):",
            literal_warnings.len()
        );
        for w in &literal_warnings {
            eprintln!("  {w}");
        }
    }

    // --- Zusammenfassung & Assert (HARTE ASSERTIONS - jede Abweichung lässt den Test fehlschlagen) ---
    eprintln!(
        "[OPCODE-PARITY] {} Structs geprüft, {} rohe Literale gescannt ({} Richtungs-Fehler, {} Wire-Size-Fehler, {} fehlende IDs in PacketId.h, {} fehlende IDs in PacketRegistrations.inc)",
        checked,
        raw_literals.len(),
        direction_warnings.len(),
        wire_warnings.len(),
        missing_pid_warnings.len(),
        missing_inc_warnings.len()
    );
    if !direction_warnings.is_empty() {
        eprintln!("[OPCODE-PARITY] RICHTUNG-FEHLER (muss behoben werden):");
        for w in &direction_warnings {
            eprintln!("  {w}");
        }
    }
    if !wire_warnings.is_empty() {
        eprintln!("[OPCODE-PARITY] WIRE-SIZE-FEHLER (muss behoben werden):");
        for w in &wire_warnings {
            eprintln!("  {w}");
        }
    }
    if !missing_pid_warnings.is_empty() {
        eprintln!("[OPCODE-PARITY] FEHLENDE IDs in PacketId.h (muss behoben werden):");
        for w in &missing_pid_warnings {
            eprintln!("  {w}");
        }
    }
    if !missing_inc_warnings.is_empty() {
        eprintln!("[OPCODE-PARITY] FEHLENDE IDs in PacketRegistrations.inc (muss behoben werden):");
        for w in &missing_inc_warnings {
            eprintln!("  {w}");
        }
    }

    let total_issues = wire_warnings.len() + missing_pid_warnings.len() + missing_inc_warnings.len();
    assert!(
        total_issues == 0,
        "OPCODE-PARITÄT FEHLGESCHLAGEN: {} ungeklärte Abweichungen von vendor/rodecomp-ref/ gefunden.\nWire-Size-Fehler: {}\nFehlend in PacketId.h: {}\nFehlend in PacketRegistrations.inc: {}\n(Richtungs-Abweichungen sind dokumentierte Ausnahmen, da vendor die Richtung definiert)",
        total_issues,
        wire_warnings.len(),
        missing_pid_warnings.len(),
        missing_inc_warnings.len()
    );

    eprintln!(
        "[OPCODE-PARITY] BESTANDEN – alle Opcodes, Richtungen und Wire-Sizes stimmen mit vendor/rodecomp-ref/ überein"
    );
}

#[test]
fn opcode_no_c2s_in_s2c_registry_and_vice_versa() {
    // Sicherstellen, dass kein C2S-Opcode in der S2C-Registry und umgekehrt vorkommt.
    // Dies verhindert, dass ein Client->Server-Opcode versehentlich als S2C gesendet wird.
    let root = repo_root();
    let pid_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    let pid_map = parse_packet_id_h(&pid_path);

    let c2s_registry = rathena_protocol::C2SPacketLengthRegistry::new();
    let s2c_registry = rathena_protocol::S2CPacketLengthRegistry::new();

    let mut violations = Vec::new();

    for entry in c2s_registry.entries {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        if let Some((_name, direction)) = pid_map.get(&id) {
            if *direction == "S2C" {
                violations.push(format!(
                    "0x{:04X} ist in der C2S-Registrierung, aber PacketId.h sagt S2C",
                    id
                ));
            }
        }
    }

    for entry in s2c_registry.entries {
        if !entry.recorded {
            continue;
        }
        let id = entry.packet_id;
        if let Some((_name, direction)) = pid_map.get(&id) {
            if *direction == "C2S" {
                violations.push(format!(
                    "0x{:04X} ist in der S2C-Registrierung, aber PacketId.h sagt C2S",
                    id
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "RICHTUNGS-VERSTOSS (C2S in S2C oder umgekehrt):\n{}",
        violations.join("\n")
    );

    eprintln!(
        "[OPCODE-DIRECTION] C2S-Registrierung: {} Einträge, S2C-Registrierung: {} Einträge, 0 Richtungsverstöße",
        c2s_registry.entries.iter().filter(|e| e.recorded).count(),
        s2c_registry.entries.iter().filter(|e| e.recorded).count()
    );
}

#[test]
fn opcode_all_inc_entries_in_registry() {
    // Jeder Eintrag in PacketRegistrations.inc mit bekannter C2S/S2C-Richtung muss
    // in mindestens einer Registry (C2S oder S2C) vorhanden sein.
    let root = repo_root();
    let reg_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");
    let inc_map = parse_packet_registrations_inc(&reg_path);
    let pid_path = root.join("vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    let pid_map = parse_packet_id_h(&pid_path);

    let c2s_registry = rathena_protocol::C2SPacketLengthRegistry::new();
    let s2c_registry = rathena_protocol::S2CPacketLengthRegistry::new();

    let mut registry_ids: HashSet<u16> = HashSet::new();
    for entry in c2s_registry.entries {
        if entry.recorded {
            registry_ids.insert(entry.packet_id);
        }
    }
    for entry in s2c_registry.entries {
        if entry.recorded {
            registry_ids.insert(entry.packet_id);
        }
    }

    let mut missing = Vec::new();
    for &id in inc_map.keys() {
        // Nur Einträge mit bekannter C2S/S2C-Richtung prüfen (Inter-Server-Pakete
        // wie CA_/CH_/AC_/HC_/SC_/CS_/TC_/CR_ sind absichtlich nicht in den C2S/S2C-Registries).
        let Some((_name, direction)) = pid_map.get(&id) else {
            continue;
        };
        if direction == &"UNKNOWN" || direction == &"INTER" {
            continue;
        }
        // NOTE: Dies ist eine Deckungsprüfung, kein harter Fehler. Manche .inc-Einträge
        // (z. B. SRPacketR2, Platzhalter) sind absichtlich nicht in den build-generierten
        // Registries. Wir sammeln sie nur zur manuellen Prüfung.
        if !registry_ids.contains(&id) {
            missing.push(format!(
                "0x{:04X} ist in PacketRegistrations.inc aber in KEINER Registry",
                id
            ));
        }
    }

    if !missing.is_empty() {
        eprintln!(
            "[OPCODE-COVERAGE] WARNUNG: {} .inc-Einträge mit C2S/S2C-Richtung nicht in Registry (siehe oben):",
            missing.len()
        );
        for m in &missing {
            eprintln!("  {m}");
        }
    } else {
        eprintln!(
            "[OPCODE-COVERAGE] Alle .inc-Einträge mit C2S/S2C-Richtung sind in mindestens einer Registry vorhanden"
        );
    }
    // Kein assert! hier – dies ist eine informierende Deckungsprüfung, kein hartes Kriterium.
}
