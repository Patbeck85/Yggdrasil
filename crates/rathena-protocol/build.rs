//! Build script for rathena-protocol: generates packet registries from RODecomp sources.
//! Reads PacketRegistrations.inc and PacketId.h to create C2S/S2C length registries.
//! Wenn vendor/ nicht verfuegbar ist (z. B. auf GitHub, da .gitignore), fallt das
//! Skript sauber ohne Fehler zurück und die bereits eingecheckte src/lengths.rs wird verwendet.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };

    let manifest_dir = PathBuf::from(manifest_dir);
    let out_dir = PathBuf::from(out_dir);
    let rodecomp_root = manifest_dir.join("../../vendor/rodecomp-ref");

    let packet_id_path = rodecomp_root.join("Source/Network/Packets/PacketId.h");
    let reg_path = rodecomp_root.join("Source/Network/Packets/PacketRegistrations.inc");

    // Wenn vendor/ nicht vorhanden ist (z. B. auf GitHub), sauber zurückfallen
    // auf die bereits eingecheckte src/lengths.rs.
    if !packet_id_path.exists() || !reg_path.exists() {
        return;
    }

    let Ok(packet_id_content) = fs::read_to_string(&packet_id_path) else {
        return;
    };
    let Ok(reg_content) = fs::read_to_string(&reg_path) else {
        return;
    };

    // Parse PacketId.h to get opcode -> name mapping and C2S/S2C classification
    let Ok(re) = regex::Regex::new(r#"ID_([A-Z_]+)\s*=\s*(0x[0-9a-fA-F]+)"#) else {
        return;
    };

    let mut id_to_name = std::collections::HashMap::new();
    let mut c2s_ids = std::collections::HashSet::new();
    let mut s2c_ids = std::collections::HashSet::new();

    for cap in re.captures_iter(&packet_id_content) {
        let name = cap[1].to_string();
        let id = match u16::from_str_radix(&cap[2][2..], 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        id_to_name.insert(id, name.clone());

        if name.starts_with("CZ_") || name.starts_with("C_") {
            c2s_ids.insert(id);
        } else if name.starts_with("ZC_") || name.starts_with("Z_") {
            s2c_ids.insert(id);
        } else if name.starts_with("CA_")
            || name.starts_with("CH_")
            || name.starts_with("AC_")
            || name.starts_with("HC_")
            || name.starts_with("SC_")
            || name.starts_with("CS_")
            || name.starts_with("TC_")
            || name.starts_with("CR_")
        {
            // Inter-server - ignore for now
        } else if name.contains("REQ") || name.contains("REQUEST") {
            c2s_ids.insert(id);
        } else if name.contains("ACK") || name.contains("NOTIFY") || name.contains("BROADCAST") {
            s2c_ids.insert(id);
        }
    }

    // Parse PacketRegistrations.inc
    let Ok(reg_re) = regex::Regex::new(r#"\{\s*(\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(\d+)\s*\}"#) else {
        return;
    };

    let mut c2s_entries = Vec::new();
    let mut s2c_entries = Vec::new();
    let mut all_entries = Vec::new();

    for cap in reg_re.captures_iter(&reg_content) {
        let Ok(recorded) = cap[1].parse::<u8>() else {
            continue;
        };
        let Ok(fixed_len) = cap[2].parse::<i32>() else {
            continue;
        };
        let Ok(_variable) = cap[3].parse::<i32>() else {
            continue;
        };
        let Ok(packet_id) = cap[4].parse::<u16>() else {
            continue;
        };

        let recorded = recorded != 0;
        let kind = if _variable == -1 {
            "PacketLengthKind::Variable".to_string()
        } else {
            format!("PacketLengthKind::Fixed({})", fixed_len)
        };

        let entry = format!(
            "PacketLengthEntry {{ packet_id: 0x{:04X}, kind: {}, recorded: {}, min_length: {} }}",
            packet_id, kind, recorded, fixed_len as u16
        );

        all_entries.push((packet_id, entry.clone(), recorded));

        if c2s_ids.contains(&packet_id) {
            c2s_entries.push((packet_id, entry, recorded));
        } else if s2c_ids.contains(&packet_id) {
            s2c_entries.push((packet_id, entry, recorded));
        }
    }

    c2s_entries.sort_by_key(|e| e.0);
    s2c_entries.sort_by_key(|e| e.0);
    all_entries.sort_by_key(|e| e.0);

    let c2s_registry = generate_registry("C2sPacketLengthRegistry", &c2s_entries);
    let _ = fs::write(out_dir.join("c2s_registry.rs"), c2s_registry);

    let s2c_registry = generate_registry("S2cPacketLengthRegistry", &s2c_entries);
    let _ = fs::write(out_dir.join("s2c_registry.rs"), s2c_registry);

    let combined_registry = generate_registry("PacketLengthRegistry", &all_entries);
    let _ = fs::write(out_dir.join("combined_registry.rs"), combined_registry);

    let c2s_enum = generate_enum("C2sPacketId", &c2s_entries, &id_to_name);
    let _ = fs::write(out_dir.join("c2s_enum.rs"), c2s_enum);

    let s2c_enum = generate_enum("S2cPacketId", &s2c_entries, &id_to_name);
    let _ = fs::write(out_dir.join("s2c_enum.rs"), s2c_enum);
}

fn generate_registry(struct_name: &str, entries: &[(u16, String, bool)]) -> String {
    let mut s = String::new();

    s.push_str(
        r#"// Auto-generated from RODecomp PacketRegistrations.inc

// DO NOT EDIT MANUALLY

use crate::{PacketLengthEntry, PacketLengthKind};

pub struct "#,
    );
    s.push_str(struct_name);
    s.push_str(
        r#" {
    pub entries: &'static [PacketLengthEntry],
}

impl "#,
    );
    s.push_str(struct_name);
    s.push_str(
        r#" {
    pub const fn new() -> Self {
        const ENTRIES: &[PacketLengthEntry] = &[
"#,
    );

    for (_, entry, _) in entries {
        s.push_str("            ");
        s.push_str(entry);
        s.push_str(",\n");
    }

    s.push_str(
        r#"        ];
        Self { entries: ENTRIES }
    }

    pub fn get(&self, packet_id: u16) -> Option<PacketLengthEntry> {
        let idx = self.entries.binary_search_by_key(&packet_id, |e| e.packet_id);
        idx.ok().and_then(|i| self.entries.get(i)).copied()
    }
}

impl Default for "#,
    );
    s.push_str(struct_name);
    s.push_str(
        r#" {
    fn default() -> Self {
        Self::new()
    }
}
"#,
    );

    s
}

fn generate_enum(
    enum_name: &str,
    entries: &[(u16, String, bool)],
    id_to_name: &std::collections::HashMap<u16, String>,
) -> String {
    let mut s = String::new();

    s.push_str(
        r#"// Auto-generated from RODecomp PacketId.h
// DO NOT EDIT MANUALLY

use crate::PacketLengthKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum "#,
    );
    s.push_str(enum_name);
    s.push_str(
        r#" {
"#,
    );

    for (id, _, _) in entries {
        let name = id_to_name
            .get(id)
            .map(|n| sanitize_variant_name(n))
            .unwrap_or_else(|| format!("Unknown0x{:04X}", id));
        s.push_str("    ");
        s.push_str(&name);
        s.push_str(" = 0x");
        s.push_str(&format!("{:04X}", id));
        s.push_str(",\n");
    }

    s.push_str(
        r#"}

impl "#,
    );
    s.push_str(enum_name);
    s.push_str(
        r#" {
    pub const fn packet_id(self) -> u16 {
        self as u16
    }

    pub const fn length_kind(self) -> PacketLengthKind {
        match self {
"#,
    );

    let Ok(fixed_re) = regex::Regex::new(r"Fixed\((\d+)\)") else {
        return s + "        }\n    }\n}\n";
    };

    for (id, entry_str, _) in entries {
        let name = id_to_name
            .get(id)
            .map(|n| sanitize_variant_name(n))
            .unwrap_or_else(|| format!("Unknown0x{:04X}", id));

        let kind = if entry_str.contains("Variable") {
            "PacketLengthKind::Variable"
        } else {
            if let Some(cap) = fixed_re.captures(entry_str) {
                &format!("PacketLengthKind::Fixed({})", &cap[1])
            } else {
                "PacketLengthKind::Fixed(0)"
            }
        };

        s.push_str("            ");
        s.push_str(enum_name);
        s.push_str("::");
        s.push_str(&name);
        s.push_str(" => ");
        s.push_str(kind);
        s.push_str(",\n");
    }

    s.push_str("        }\n    }\n}\n");
    s
}

fn sanitize_variant_name(name: &str) -> String {
    let parts: Vec<&str> = name.split('_').collect();
    let mut result = String::new();
    for part in parts {
        if !part.is_empty() {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                result.push(first.to_uppercase().next().unwrap_or('_'));
                for c in chars {
                    result.push(c.to_lowercase().next().unwrap_or(c));
                }
            }
        }
    }
    result = result.replace("Zc", "ZC").replace("Cz", "CZ");
    result = result.replace("Hp", "HP").replace("Sp", "SP").replace("Mp", "MP");
    result = result.replace("Id", "ID").replace("Ui", "UI").replace("Sso", "SSO");
    result = result
        .replace("Npc", "NPC")
        .replace("Gvg", "GVG")
        .replace("Homun", "Homunculus");
    result
}
