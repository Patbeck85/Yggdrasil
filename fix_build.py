with open('crates/rathena-protocol/build.rs', 'r') as f:
    lines = f.readlines()

new_section = []
new_section.append('    # Close the impl block with get() method inside\n')
new_section.append('    s.push_str(&format!(\n')
new_section.append('        "        ];\n        Self {{ entries: ENTRIES }}\n\n\n')
new_section.append('        pub fn get(&self, packet_id: u16) -> Option<PacketLengthEntry> {{\n')
new_section.append('        let idx = self.entries.binary_search_by_key(&packet_id, |e| e.packet_id);\n')
new_section.append('        idx.ok().and_then(|i| self.entries.get(i))\n    }}\n    }}\n\n\n')
new_section.append('        impl Default for {} {{\n    fn default() -> Self {{\n        Self::new()\n    }}}\n",\n')
new_section.append('        struct_name\n')
new_section.append('    ));\n')
new_section.append('\n')
new_section.append('    s\n')
new_section.append('}\n')
new_section.append('\n')

result = lines[:146] + new_section + lines[164:]

with open('crates/rathena-protocol/build.rs', 'w') as f:
    f.writelines(result)
print('Fixed format string')
