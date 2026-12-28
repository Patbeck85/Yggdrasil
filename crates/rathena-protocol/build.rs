//! Build script for rathena-protocol.
//! Checks vendor/rodecomp-ref/Source/Network/Packets/PacketId.h for opcode changes.
//! When vendor/ is available (local dev), regenerates src/generated_*_packet_ids.rs.
//! When vendor/ is missing (CI), uses the checked-in src/generated_*_packet_ids.rs files.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") else {
        return;
    };

    let manifest_dir = PathBuf::from(manifest_dir);
    let rodecomp_root = manifest_dir.join("../../vendor/rodecomp-ref");

    let packet_id_path = rodecomp_root.join("Source/Network/Packets/PacketId.h");
    let reg_path = rodecomp_root.join("Source/Network/Packets/PacketRegistrations.inc");

    // Wenn vendor/ existiert: Enums neu generieren in src/.
    // Wenn vendor/ fehlt (CI): nichts tun, die eingecheckten Dateien werden verwendet.
    if packet_id_path.exists() && reg_path.exists() {
        generate_packet_id_enums(&manifest_dir, &packet_id_path, &reg_path);
    } else {
        println!("cargo:warning=vendor/rodecomp-ref/ not found; using checked-in src/generated_*_packet_ids.rs");
    }
}

/// Parses PacketId.h and writes generated_c2s_packet_ids.rs + generated_s2c_packet_ids.rs
/// into src/ using numeric u16 IDs as the single source of truth. Duplicate variant names are skipped.
fn generate_packet_id_enums(manifest_dir: &Path, packet_id_path: &Path, _reg_path: &Path) {
    let Ok(content) = fs::read_to_string(packet_id_path) else {
        return;
    };

    let Ok(re) = regex::Regex::new(r#"ID_([A-Z_]+)\s*=\s*(\d+)"#) else {
        return;
    };

    let mut c2s_entries: Vec<(u16, String)> = Vec::new();
    let mut s2c_entries: Vec<(u16, String)> = Vec::new();
    let mut c2s_seen: HashSet<String> = HashSet::new();
    let mut s2c_seen: HashSet<String> = HashSet::new();

    for cap in re.captures_iter(&content) {
        let name = cap[1].to_string();
        let Ok(id) = cap[2].parse::<u16>() else {
            continue;
        };

        let base = name.strip_prefix("ID_").unwrap_or(&name);
        if base.starts_with("CA_") || base.starts_with("CH_") || base.starts_with("CZ_") {
            let vn = to_upper_camel(base);
            if !c2s_seen.insert(vn.clone()) {
                continue;
            }
            c2s_entries.push((id, vn));
        } else if base.starts_with("AC_")
            || base.starts_with("HC_")
            || base.starts_with("ZC_")
            || base.starts_with("SC_")
            || base.starts_with("TC_")
            || base.starts_with("CS_")
        {
            let vn = to_upper_camel(base);
            if !s2c_seen.insert(vn.clone()) {
                continue;
            }
            s2c_entries.push((id, vn));
        }
    }

    c2s_entries.sort_by_key(|e| e.0);
    s2c_entries.sort_by_key(|e| e.0);

    let src_dir = manifest_dir.join("crates/rathena-protocol/src");

    write_c2s_enum(&src_dir, &c2s_entries);
    write_s2c_enum(&src_dir, &s2c_entries);

    println!(
        "cargo:warning=Generated {} C2S and {} S2C packet opcodes from PacketId.h",
        c2s_entries.len(),
        s2c_entries.len()
    );
}

fn to_upper_camel(s: &str) -> String {
    let mut result = String::new();
    for part in s.split('_') {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            result.push(first.to_uppercase().next().unwrap_or('_'));
            for c in chars {
                result.push(c.to_lowercase().next().unwrap_or(c));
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

fn write_c2s_enum(src_dir: &Path, entries: &[(u16, String)]) {
    let mut s = String::new();
    s.push_str("// Auto-generated from vendor/rodecomp-ref/Source/Network/Packets/PacketId.h\n");
    s.push_str("// DO NOT EDIT MANUALLY\n\n");
    s.push_str("use crate::PacketLengthKind;\n\n");
    s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\n");
    s.push_str("#[repr(u16)]\n");
    s.push_str("pub enum C2sPacketId {\n");
    for (id, name) in entries {
        s.push_str(&format!("    {} = 0x{:04X},\n", name, id));
    }
    s.push_str("}\n\nimpl C2sPacketId {\n");
    s.push_str("    pub const fn packet_id(self) -> u16 {\n        self as u16\n    }\n\n");
    s.push_str("    pub const fn length_kind(self) -> PacketLengthKind {\n        match self {\n");
    for (_, name) in entries {
        s.push_str(&format!("            Self::{} => PacketLengthKind::Fixed(0),\n", name));
    }
    s.push_str("        }\n    }\n}\n");

    let _ = fs::write(src_dir.join("generated_c2s_packet_ids.rs"), s);
}

fn write_s2c_enum(src_dir: &Path, entries: &[(u16, String)]) {
    let mut s = String::new();
    s.push_str("// Auto-generated from vendor/rodecomp-ref/Source/Network/Packets/PacketId.h\n");
    s.push_str("// DO NOT EDIT MANUALLY\n\n");
    s.push_str("use crate::PacketLengthKind;\n\n");
    s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\n");
    s.push_str("#[repr(u16)]\n");
    s.push_str("pub enum S2cPacketId {\n");
    for (id, name) in entries {
        s.push_str(&format!("    {} = 0x{:04X},\n", name, id));
    }
    s.push_str("}\n\nimpl S2cPacketId {\n");
    s.push_str("    pub const fn packet_id(self) -> u16 {\n        self as u16\n    }\n\n");
    s.push_str("    pub const fn length_kind(self) -> PacketLengthKind {\n        match self {\n");
    for (_, name) in entries {
        s.push_str(&format!("            Self::{} => PacketLengthKind::Fixed(0),\n", name));
    }
    s.push_str("        }\n    }\n}\n");

    let _ = fs::write(src_dir.join("generated_s2c_packet_ids.rs"), s);
}
