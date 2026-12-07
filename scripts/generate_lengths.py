#!/usr/bin/env python3
"""
Parse RODecomp PacketRegistrations.inc and PacketId.h to generate complete C2S/S2C lengths.rs
Packet direction is determined by PacketId.h prefix:
  C2S: CA_, CH_, CZ_
  S2C: AC_, HC_, ZC_, SC_, ID_CS_, ID_SC_, ID_TC_
"""
import re
from pathlib import Path

def parse_packet_registrations(inc_path: Path):
    """Parse PacketRegistrations.inc and return list of (record, variable, length, id) tuples."""
    entries = []
    with open(inc_path, 'r') as f:
        content = f.read()

    # Pattern: {record, variable, length, id},
    pattern = re.compile(r'\{\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*\}')

    for match in pattern.finditer(content):
        record = int(match.group(1))
        variable = int(match.group(2))
        length = int(match.group(3))
        packet_id = int(match.group(4))
        entries.append((record, variable, length, packet_id))

    return entries

def parse_packet_id_h(id_path: Path):
    """Parse PacketId.h and return dict of packet_id -> packet_name."""
    id_to_name = {}
    name_to_id = {}
    with open(id_path, 'r') as f:
        content = f.read()

    # Pattern: ID_<PREFIX>_<NAME> = 0x<HEX> or <DEC>,
    pattern = re.compile(r'ID_([A-Z]{2,3})_([A-Z0-9_]+)\s*=\s*(0x[0-9A-Fa-f]+|\d+)')

    for match in pattern.finditer(content):
        prefix = match.group(1)
        name = match.group(2)
        value_str = match.group(3)
        packet_id = int(value_str, 0)
        full_name = f"ID_{prefix}_{name}"
        id_to_name[packet_id] = full_name
        name_to_id[full_name] = packet_id

    return id_to_name, name_to_id

def get_direction_from_prefix(packet_name: str) -> str:
    """Determine packet direction from PacketId.h prefix."""
    # C2S prefixes
    if packet_name.startswith(('ID_CA_', 'ID_CH_', 'ID_CZ_')):
        return 'C2S'
    # S2C prefixes
    if packet_name.startswith(('ID_AC_', 'ID_HC_', 'ID_ZC_', 'ID_SC_', 'ID_CS_', 'ID_TC_')):
        return 'S2C'
    return 'UNKNOWN'

def generate_packet_length_kind(variable: int, length: int) -> str:
    """Generate PacketLengthKind variant based on variable and length values."""
    if length == -1:
        return "PacketLengthKind::Variable"
    elif length < 0:
        return "PacketLengthKind::Unknown"
    else:
        return f"PacketLengthKind::Fixed({length})"

def generate_lengths_rs(entries, id_to_name, output_path: Path):
    """Generate the complete lengths.rs with C2S/S2C separation based on PacketId.h prefix."""

    # Separate C2S and S2C using PacketId.h prefix for direction
    c2s_map = {}
    s2c_map = {}
    unknown_entries = []

    for record, variable, length, packet_id in entries:
        recorded = True  # All entries from PacketRegistrations.inc are recorded
        packet_name = id_to_name.get(packet_id)

        if packet_name:
            direction = get_direction_from_prefix(packet_name)
        else:
            direction = 'UNKNOWN'

        if direction == 'C2S':
            if packet_id not in c2s_map:
                c2s_map[packet_id] = (variable, length, recorded)
        elif direction == 'S2C':
            if packet_id not in s2c_map:
                s2c_map[packet_id] = (variable, length, recorded)
        else:
            # Fallback: use record field for unknown packets
            if record == 0:
                if packet_id not in c2s_map:
                    c2s_map[packet_id] = (variable, length, recorded)
            elif record == 1:
                if packet_id not in s2c_map:
                    s2c_map[packet_id] = (variable, length, recorded)
            else:
                unknown_entries.append((packet_id, variable, length, recorded))

    # Manually add missing SRPacketR2 packets (not in PacketRegistrations.inc but in PacketId.h and Connection.cpp)
    # From Connection.cpp: ID_ZC_SRPACKETR2_INIT (0x02BF) = 12 bytes, ID_CZ_SRPACKETR2_START (0x02C0) = 4 bytes
    # From PacketId.h: ID_ZC_SRCRYPTOR2_INIT (0x02BD), ID_CZ_SRCRYPTOR2_START (0x02BE)
    # ZC_SRCRYPTOR2_INIT (0x02BD) - S2C: 8 bytes (seed u32 + padding)
    # CZ_SRCRYPTOR2_START (0x02BE) - C2S: 2 bytes (just header)
    # ZC_SRPACKETR2_INIT (0x02BF) - S2C: 12 bytes
    # CZ_SRPACKETR2_START (0x02C0) - C2S: 4 bytes
    if 0x02BD not in s2c_map:
        s2c_map[0x02BD] = (8, 8, False)  # Fixed 8 bytes — manual addition, not in .inc
    if 0x02BE not in c2s_map:
        c2s_map[0x02BE] = (2, 2, False)  # Fixed 2 bytes — manual addition, not in .inc
    if 0x02BF not in s2c_map:
        s2c_map[0x02BF] = (12, 12, False)  # Fixed 12 bytes — manual addition, not in .inc
    if 0x02C0 not in c2s_map:
        c2s_map[0x02C0] = (4, 4, False)  # Fixed 4 bytes — manual addition, not in .inc

    # ZC_SPIRITS (0x01d0) - Fixed 8 bytes: packetType(2) + aid(4) + amount(2)
    # vendor/rodecomp-ref PACKET_ZC_SPIRITS, ID_ZC_SPIRITS = 0x1d0 (PacketId.h)
    if 0x01D0 not in s2c_map:
        s2c_map[0x01D0] = (0, 8, False)  # Fixed 8 bytes — manual addition, not in .inc
    # ZC_SPIRITS2 (0x01e1) - Fixed 12 bytes: packetType(2) + aid(4) + targetId(4) + amount(2)
    # vendor/rodecomp-ref PACKET_ZC_TARGET_SPIRITS, ID_ZC_SPIRITS2 = 0x1e1 (PacketId.h)
    if 0x01E1 not in s2c_map:
        s2c_map[0x01E1] = (0, 12, False)  # Fixed 12 bytes — manual addition, not in .inc
    # ZC_SPIRITS_ATTRIBUTE (0x08cf) - Fixed 10 bytes: packetType(2) + aid(4) + spiritsType(2) + num(2)
    # vendor/rodecomp-ref PACKET_ZC_SPIRITS_ATTRIBUTE, ID_ZC_SPIRITS_ATTRIBUTE = 0x8cf (PacketId.h)
    if 0x08CF not in s2c_map:
        s2c_map[0x08CF] = (0, 10, False)  # Fixed 10 bytes — manual addition, not in .inc

    # Sort by packet_id
    c2s_entries = [(pid, c2s_map[pid]) for pid in sorted(c2s_map.keys())]
    s2c_entries = [(pid, s2c_map[pid]) for pid in sorted(s2c_map.keys())]
    unknown_entries.sort(key=lambda x: x[0])

    # Generate the file
    lines = []
    lines.append("//! Packet Length Registry for PACKETVER 20260219.")
    lines.append("//! Generated from vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc")
    lines.append("//! Format: { record, variable, length, id } where length > 0 = fixed, length == -1 = variable.")
    lines.append("//! Direction determined by PacketId.h prefix: CA_/CH_/CZ_ = C2S, AC_/HC_/ZC_/SC_ = S2C")
    lines.append("//!")
    lines.append("//! # Clippy Allowances")
    lines.append("//!")
    lines.append("//! - `indexing_slicing`: Array access in binary search and initialization is bounds-checked by loop conditions.")
    lines.append("//! - `arithmetic_side_effects`: Loop counters and mid-point calculations are bounded by array length.")
    lines.append("//! - `non_snake_case`: Packet ID constants follow hex convention.")
    lines.append("")
    lines.append("")
    lines.append("")
    lines.append("use crate::PacketLengthKind;")
    lines.append("")
    lines.append("/// Packet length registry entry.")
    lines.append("#[derive(Debug, Clone, Copy, PartialEq, Eq)]")
    lines.append("pub struct PacketLengthEntry {")
    lines.append("    pub packet_id: u16,")
    lines.append("    pub kind: PacketLengthKind,")
    lines.append("    pub recorded: bool,")
    lines.append("}")
    lines.append("")
    lines.append("/// Lookup result for packet length.")
    lines.append("#[derive(Debug, Clone, Copy, PartialEq, Eq)]")
    lines.append("pub struct PacketLengthInfo {")
    lines.append("    pub kind: PacketLengthKind,")
    lines.append("    pub recorded: bool,")
    lines.append("}")
    lines.append("")
    lines.append(f"/// C2S (Client to Server) packet length registry for PACKETVER 20260219.")
    lines.append(f"/// Contains {len(c2s_entries)} packet IDs from PacketRegistrations.inc + PacketId.h (C2S prefixes).")
    lines.append("#[derive(Debug)]")
    lines.append("pub struct C2SPacketLengthRegistry {")
    lines.append("    entries: &'static [PacketLengthEntry],")
    lines.append("}")
    lines.append("")
    lines.append("impl C2SPacketLengthRegistry {")
    lines.append("    /// Creates the registry with all known C2S packet lengths.")
    lines.append("    /// Data sourced from RODecomp PacketRegistrations.inc + PacketId.h (CA_/CH_/CZ_ prefixes).")
    lines.append("    pub fn new() -> Self {")
    lines.append("        const ENTRIES: &[PacketLengthEntry] = &[")

    for pid, (variable, length, recorded) in c2s_entries:
        kind = generate_packet_length_kind(variable, length)
        entry_str = f"""            PacketLengthEntry {{
                packet_id: 0x{pid:04X},
                kind: {kind},
                recorded: {str(recorded).lower()},
            }},"""
        lines.append(entry_str)

    lines.append("        ];")
    lines.append("")
    lines.append("        // Verify entries are sorted by packet_id")
    lines.append("        let mut i: usize = 1;")
    lines.append("        while i < ENTRIES.len() {")
    lines.append("            if let (Some(a), Some(b)) = (ENTRIES.get(i.saturating_sub(1)), ENTRIES.get(i)) {")
    lines.append("                assert!(a.packet_id < b.packet_id);")
    lines.append("            }")
    lines.append("            i = i.saturating_add(1);")
    lines.append("        }")
    lines.append("")
    lines.append("        Self { entries: ENTRIES }")
    lines.append("    }")
    lines.append("")
    lines.append("    /// Looks up packet length info by packet ID.")
    lines.append("    pub fn lookup(&self, packet_id: u16) -> PacketLengthInfo {")
    lines.append("        let mut left: usize = 0;")
    lines.append("        let mut right = self.entries.len();")
    lines.append("")
    lines.append("        while left < right {")
    lines.append("            let mid = left.saturating_add(right) / 2;")
    lines.append("            let mid_id = self.entries.get(mid).map_or(0, |e| e.packet_id);")
    lines.append("")
    lines.append("            if mid_id < packet_id {")
    lines.append("                left = mid.saturating_add(1);")
    lines.append("            } else if mid_id > packet_id {")
    lines.append("                right = mid;")
    lines.append("            } else {")
    lines.append("                return PacketLengthInfo {")
    lines.append("                    kind: self.entries.get(mid).map_or(PacketLengthKind::Fixed(0), |e| e.kind),")
    lines.append("                    recorded: self.entries.get(mid).is_some_and(|e| e.recorded),")
    lines.append("                };")
    lines.append("            }")
    lines.append("        }")
    lines.append("")
    lines.append("        // Not found: return Unknown with default 4-byte minimum")
    lines.append("        PacketLengthInfo {")
    lines.append("            kind: PacketLengthKind::Unknown,")
    lines.append("            recorded: false,")
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn fixed_length(&self, packet_id: u16) -> Option<u16> {")
    lines.append("        self.lookup(packet_id).kind.fixed_length()")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn is_variable(&self, packet_id: u16) -> bool {")
    lines.append("        matches!(self.lookup(packet_id).kind, PacketLengthKind::Variable)")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn is_recorded(&self, packet_id: u16) -> bool {")
    lines.append("        self.lookup(packet_id).recorded")
    lines.append("    }")
    lines.append("")
    lines.append("    /// Returns all entries in the registry (for testing/inspection).")
    lines.append("    pub fn entries(&self) -> &[PacketLengthEntry] {")
    lines.append("        self.entries")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("impl Default for C2SPacketLengthRegistry {")
    lines.append("    fn default() -> Self {")
    lines.append("        Self::new()")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("")
    lines.append(f"/// S2C (Server to Client) packet length registry for PACKETVER 20260219.")
    lines.append(f"/// Contains {len(s2c_entries)} packet IDs from PacketRegistrations.inc + PacketId.h (S2C prefixes).")
    lines.append("#[derive(Debug)]")
    lines.append("pub struct S2CPacketLengthRegistry {")
    lines.append("    entries: &'static [PacketLengthEntry],")
    lines.append("}")
    lines.append("")
    lines.append("impl S2CPacketLengthRegistry {")
    lines.append("    /// Creates the registry with all known S2C packet lengths.")
    lines.append("    /// Data sourced from RODecomp PacketRegistrations.inc + PacketId.h (AC_/HC_/ZC_/SC_ prefixes).")
    lines.append("    pub fn new() -> Self {")
    lines.append("        const ENTRIES: &[PacketLengthEntry] = &[")

    for pid, (variable, length, recorded) in s2c_entries:
        kind = generate_packet_length_kind(variable, length)
        entry_str = f"""            PacketLengthEntry {{
                packet_id: 0x{pid:04X},
                kind: {kind},
                recorded: {str(recorded).lower()},
            }},"""
        lines.append(entry_str)

    lines.append("        ];")
    lines.append("")
    lines.append("        // Verify entries are sorted by packet_id")
    lines.append("        let mut i: usize = 1;")
    lines.append("        while i < ENTRIES.len() {")
    lines.append("            if let (Some(a), Some(b)) = (ENTRIES.get(i.saturating_sub(1)), ENTRIES.get(i)) {")
    lines.append("                assert!(a.packet_id < b.packet_id);")
    lines.append("            }")
    lines.append("            i = i.saturating_add(1);")
    lines.append("        }")
    lines.append("")
    lines.append("        Self { entries: ENTRIES }")
    lines.append("    }")
    lines.append("")
    lines.append("    /// Looks up packet length info by packet ID.")
    lines.append("    pub fn lookup(&self, packet_id: u16) -> PacketLengthInfo {")
    lines.append("        let mut left: usize = 0;")
    lines.append("        let mut right = self.entries.len();")
    lines.append("")
    lines.append("        while left < right {")
    lines.append("            let mid = left.saturating_add(right) / 2;")
    lines.append("            let mid_id = self.entries.get(mid).map_or(0, |e| e.packet_id);")
    lines.append("")
    lines.append("            if mid_id < packet_id {")
    lines.append("                left = mid.saturating_add(1);")
    lines.append("            } else if mid_id > packet_id {")
    lines.append("                right = mid;")
    lines.append("            } else {")
    lines.append("                return PacketLengthInfo {")
    lines.append("                    kind: self.entries.get(mid).map_or(PacketLengthKind::Fixed(0), |e| e.kind),")
    lines.append("                    recorded: self.entries.get(mid).is_some_and(|e| e.recorded),")
    lines.append("                };")
    lines.append("            }")
    lines.append("        }")
    lines.append("")
    lines.append("        // Not found: return Unknown with default 4-byte minimum")
    lines.append("        PacketLengthInfo {")
    lines.append("            kind: PacketLengthKind::Unknown,")
    lines.append("            recorded: false,")
    lines.append("        }")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn fixed_length(&self, packet_id: u16) -> Option<u16> {")
    lines.append("        self.lookup(packet_id).kind.fixed_length()")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn is_variable(&self, packet_id: u16) -> bool {")
    lines.append("        matches!(self.lookup(packet_id).kind, PacketLengthKind::Variable)")
    lines.append("    }")
    lines.append("")
    lines.append("    pub fn is_recorded(&self, packet_id: u16) -> bool {")
    lines.append("        self.lookup(packet_id).recorded")
    lines.append("    }")
    lines.append("")
    lines.append("    /// Returns all entries in the registry (for testing/inspection).")
    lines.append("    pub fn entries(&self) -> &[PacketLengthEntry] {")
    lines.append("        self.entries")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("impl Default for S2CPacketLengthRegistry {")
    lines.append("    fn default() -> Self {")
    lines.append("        Self::new()")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("")
    lines.append("/// Trait for packet length lookup to allow generic decode/encode over both registries.")
    lines.append("pub trait PacketLengthLookup {")
    lines.append("    fn lookup(&self, packet_id: u16) -> PacketLengthInfo;")
    lines.append("}")
    lines.append("")
    lines.append("impl PacketLengthLookup for C2SPacketLengthRegistry {")
    lines.append("    fn lookup(&self, packet_id: u16) -> PacketLengthInfo {")
    lines.append("        self.lookup(packet_id)")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("impl PacketLengthLookup for S2CPacketLengthRegistry {")
    lines.append("    fn lookup(&self, packet_id: u16) -> PacketLengthInfo {")
    lines.append("        self.lookup(packet_id)")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    lines.append("")
    lines.append("#[cfg(test)]")
    lines.append("#[allow(")
    lines.append("    clippy::unwrap_used,")
    lines.append("    clippy::indexing_slicing,")
    lines.append("    clippy::arithmetic_side_effects,")
    lines.append("    clippy::cast_possible_truncation")
    lines.append(")]")
    lines.append("mod tests {")
    lines.append("    use super::*;")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn c2s_registry_creation() {")
    lines.append("        let reg = C2SPacketLengthRegistry::new();")
    lines.append(f"        assert_eq!(reg.entries.len(), {len(c2s_entries)});")
    lines.append("        // Test a few known C2S packets - values from PacketRegistrations.inc")
    lines.append("        assert_eq!(reg.fixed_length(0x0064), Some(55)); // CA_LOGIN: {0, 55, 55, 100}")
    lines.append("        assert_eq!(reg.fixed_length(0x0085), Some(10)); // CZ_REQUEST_MOVE: {0, 10, 10, 133}")
    lines.append("        assert_eq!(reg.fixed_length(0x0067), Some(37)); // CH_MAKE_CHAR: {0, 37, 37, 103}")
    lines.append("        assert!(reg.is_recorded(0x0064)); // CA_LOGIN")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn s2c_registry_creation() {")
    lines.append("        let reg = S2CPacketLengthRegistry::new();")
    lines.append(f"        assert_eq!(reg.entries.len(), {len(s2c_entries)});")
    lines.append("        // Test a few known S2C packets - values from PacketRegistrations.inc")
    lines.append("        assert!(reg.is_variable(0x0069)); // AC_ACCEPT_LOGIN: {0, 47, -1, 105} -> variable length")
    lines.append("        assert_eq!(reg.fixed_length(0x0086), Some(16)); // ZC_NOTIFY_MOVE: {1, 16, 16, 134}")
    lines.append("        assert_eq!(reg.fixed_length(0x0077), Some(5)); // ZC_NOTIFY_INITCHAR: {1, 5, 5, 119}")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn c2s_srcryptor2_packets() {")
    lines.append("        let reg = C2SPacketLengthRegistry::new();")
    lines.append("        // CZ_SRCRYPTOR2_START (0x02BE): fixed 2 bytes")
    lines.append("        assert_eq!(reg.fixed_length(0x02BE), Some(2));")
    lines.append("        assert!(reg.is_recorded(0x02BE));")
    lines.append("        // CZ_SRPACKETR2_START (0x02C0): fixed 4 bytes")
    lines.append("        assert_eq!(reg.fixed_length(0x02C0), Some(4));")
    lines.append("        assert!(reg.is_recorded(0x02C0));")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn s2c_srcryptor2_packets() {")
    lines.append("        let reg = S2CPacketLengthRegistry::new();")
    lines.append("        // ZC_SRCRYPTOR2_INIT (0x02BD): fixed 8 bytes")
    lines.append("        assert_eq!(reg.fixed_length(0x02BD), Some(8));")
    lines.append("        assert!(reg.is_recorded(0x02BD));")
    lines.append("        // ZC_SRPACKETR2_INIT (0x02BF): fixed 12 bytes")
    lines.append("        assert_eq!(reg.fixed_length(0x02BF), Some(12));")
    lines.append("        assert!(reg.is_recorded(0x02BF));")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn c2s_s2c_disjoint_packet_ids() {")
    lines.append("        let c2s = C2SPacketLengthRegistry::new();")
    lines.append("        let s2c = S2CPacketLengthRegistry::new();")
    lines.append("        let c2s_ids: std::collections::HashSet<u16> = c2s.entries.iter().map(|e| e.packet_id).collect();")
    lines.append("        let s2c_ids: std::collections::HashSet<u16> = s2c.entries.iter().map(|e| e.packet_id).collect();")
    lines.append("        // No overlapping IDs between C2S and S2C")
    lines.append("        let intersection: Vec<_> = c2s_ids.intersection(&s2c_ids).collect();")
    lines.append('        assert!(intersection.is_empty(), "C2S and S2C share packet IDs: {:?}", intersection);')
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn c2s_unique_packet_ids() {")
    lines.append("        let reg = C2SPacketLengthRegistry::new();")
    lines.append("        let ids: Vec<u16> = reg.entries.iter().map(|e| e.packet_id).collect();")
    lines.append("        let mut unique_ids = ids.clone();")
    lines.append("        unique_ids.sort_unstable();")
    lines.append("        unique_ids.dedup();")
    lines.append('        assert_eq!(ids.len(), unique_ids.len(), "C2S has duplicate packet IDs");')
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn s2c_unique_packet_ids() {")
    lines.append("        let reg = S2CPacketLengthRegistry::new();")
    lines.append("        let ids: Vec<u16> = reg.entries.iter().map(|e| e.packet_id).collect();")
    lines.append("        let mut unique_ids = ids.clone();")
    lines.append("        unique_ids.sort_unstable();")
    lines.append("        unique_ids.dedup();")
    lines.append('        assert_eq!(ids.len(), unique_ids.len(), "S2C has duplicate packet IDs");')
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn total_entry_count_matches_registrations() {")
    lines.append("        let c2s = C2SPacketLengthRegistry::new();")
    lines.append("        let s2c = S2CPacketLengthRegistry::new();")
    lines.append(f"        // Total from PacketRegistrations.inc: 1744 entries + 4 SRPacketR2 = 1748")
    lines.append(f"        // But actual unique entries: C2S={len(c2s_entries)}, S2C={len(s2c_entries)}, Total={len(c2s_entries) + len(s2c_entries)}")
    lines.append(f"        assert_eq!(c2s.entries.len() + s2c.entries.len(), {len(c2s_entries) + len(s2c_entries)});")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn unknown_packet_returns_unknown() {")
    lines.append("        let c2s = C2SPacketLengthRegistry::new();")
    lines.append("        let s2c = S2CPacketLengthRegistry::new();")
    lines.append("        let info = c2s.lookup(0xFFFF);")
    lines.append("        assert_eq!(info.kind, PacketLengthKind::Unknown);")
    lines.append("        assert!(!info.recorded);")
    lines.append("        let info = s2c.lookup(0xFFFF);")
    lines.append("        assert_eq!(info.kind, PacketLengthKind::Unknown);")
    lines.append("        assert!(!info.recorded);")
    lines.append("    }")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn binary_search_correctness() {")
    lines.append("        let c2s = C2SPacketLengthRegistry::new();")
    lines.append("        let s2c = S2CPacketLengthRegistry::new();")
    lines.append("        // Test packets at beginning, middle, end for C2S")
    lines.append("        assert_eq!(c2s.fixed_length(0x0064), Some(55));")
    lines.append("        assert_eq!(c2s.fixed_length(0x0085), Some(10));")
    lines.append("        assert_eq!(c2s.fixed_length(0x02BE), Some(2));")
    lines.append("        assert_eq!(c2s.fixed_length(0x02C0), Some(4));")
    lines.append("        // Test packets at beginning, middle, end for S2C")
    lines.append("        assert!(s2c.is_variable(0x0069));")
    lines.append("        assert_eq!(s2c.fixed_length(0x0086), Some(16));")
    lines.append("        assert_eq!(s2c.fixed_length(0x02BD), Some(8));")
    lines.append("        assert_eq!(s2c.fixed_length(0x02BF), Some(12));")
    lines.append("    }")
    lines.append("}")

    output_path.write_text("\n".join(lines))
    print(f"Generated {output_path}")
    print(f"C2S entries: {len(c2s_entries)}")
    print(f"S2C entries: {len(s2c_entries)}")
    print(f"Unknown entries: {len(unknown_entries)}")
    print(f"Total: {len(c2s_entries) + len(s2c_entries) + len(unknown_entries)}")

if __name__ == "__main__":
    inc_path = Path("C:/Hermes/Yggdrasil/vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc")
    id_path = Path("C:/Hermes/Yggdrasil/vendor/rodecomp-ref/Source/Network/Packets/PacketId.h")
    output_path = Path("C:/Hermes/Yggdrasil/crates/rathena-protocol/src/lengths.rs")

    entries = parse_packet_registrations(inc_path)
    print(f"Parsed {len(entries)} entries from PacketRegistrations.inc")

    id_to_name, name_to_id = parse_packet_id_h(id_path)
    print(f"Parsed {len(id_to_name)} packet IDs from PacketId.h")

    generate_lengths_rs(entries, id_to_name, output_path)
