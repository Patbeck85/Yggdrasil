//! Build script for rathena-protocol: generates packet registries from RODecomp sources.
//! Reads PacketRegistrations.inc and PacketId.h to create C2S/S2C length registries.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=../../vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc");
    println!("cargo:rerun-if-changed=../../vendor/rodecomp-ref/Source/Network/Packets/PacketId.h");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("operation failed"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("operation failed"));
    let rodecomp_root = manifest_dir.join("../../vendor/rodecomp-ref");

    // Parse PacketId.h to get opcode -> name mapping and C2S/S2C classification
    let packet_id_path = rodecomp_root.join("Source/Network/Packets/PacketId.h");
    let packet_id_content = fs::read_to_string(&packet_id_path).unwrap_or_else(|_| panic!("Failed to read PacketId.h"));

    let mut id_to_name = std::collections::HashMap::new();
    let mut c2s_ids = std::collections::HashSet::new();
    let mut s2c_ids = std::collections::HashSet::new();

    let re = regex::Regex::new(r#"ID_([A-Z_]+)\s*=\s*(0x[0-9a-fA-F]+)"#).expect("operation failed");
    for cap in re.captures_iter(&packet_id_content) {
        let name = cap[1].to_string();
        let id = u16::from_str_radix(&cap[2][2..], 16).expect("operation failed");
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
    let reg_path = rodecomp_root.join("Source/Network/Packets/PacketRegistrations.inc");
    let reg_content =
        fs::read_to_string(&reg_path).unwrap_or_else(|_| panic!("Failed to read PacketRegistrations.inc"));

    let reg_re =
        regex::Regex::new(r#"\{\s*(\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(\d+)\s*\}"#).expect("operation failed");

    let mut c2s_entries = Vec::new();
    let mut s2c_entries = Vec::new();
    let mut all_entries = Vec::new();

    for cap in reg_re.captures_iter(&reg_content) {
        let recorded = cap[1].parse::<u8>().expect("operation failed") != 0;
        let fixed_len = cap[2].parse::<i32>().expect("operation failed");
        let _variable = cap[3].parse::<i32>().expect("operation failed");
        let packet_id = cap[4].parse::<u16>().expect("operation failed");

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
    fs::write(out_dir.join("c2s_registry.rs"), c2s_registry)
        .unwrap_or_else(|_| panic!("Failed to write c2s_registry.rs"));

    let s2c_registry = generate_registry("S2cPacketLengthRegistry", &s2c_entries);
    fs::write(out_dir.join("s2c_registry.rs"), s2c_registry)
        .unwrap_or_else(|_| panic!("Failed to write s2c_registry.rs"));

    let combined_registry = generate_registry("PacketLengthRegistry", &all_entries);
    fs::write(out_dir.join("combined_registry.rs"), combined_registry)
        .unwrap_or_else(|_| panic!("Failed to write combined_registry.rs"));

    let c2s_enum = generate_enum("C2sPacketId", &c2s_entries, &id_to_name);
    fs::write(out_dir.join("c2s_enum.rs"), c2s_enum).unwrap_or_else(|_| panic!("Failed to write c2s_enum.rs"));

    let s2c_enum = generate_enum("S2cPacketId", &s2c_entries, &id_to_name);
    fs::write(out_dir.join("s2c_enum.rs"), s2c_enum).unwrap_or_else(|_| panic!("Failed to write s2c_enum.rs"));

    println!("cargo:rustc-env=C2S_COUNT={}", c2s_entries.len());
    println!("cargo:rustc-env=S2C_COUNT={}", s2c_entries.len());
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

    let fixed_re = regex::Regex::new(r"Fixed\((\d+)\)").expect("operation failed");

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

    s.push_str(
        r#"        }
    }
}
"#,
    );

    s
}

fn sanitize_variant_name(name: &str) -> String {
    let parts: Vec<&str> = name.split('_').collect();
    let mut result = String::new();
    for part in parts {
        if !part.is_empty() {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                result.push(first.to_uppercase().next().expect("operation failed"));
                for c in chars {
                    result.push(c.to_lowercase().next().expect("operation failed"));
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
