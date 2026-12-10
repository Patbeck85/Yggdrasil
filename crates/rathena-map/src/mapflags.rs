//! Mapflags module — bitflags for map properties.
//! Defines map attributes such as PVP, save point, no teleport, etc.

use bitflags::bitflags;

bitflags! {
    /// Map flags — properties that define map behavior.
    /// Each flag is a bit in a u16 bitmask.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MapFlags: u16 {
        /// Player vs Player combat is enabled on this map
        const PVP = 1 << 0;
        /// Map is a save point (players respawn here)
        const SAVE_POINT = 1 << 1;
        /// Teleport is disabled on this map
        const NO_TELEPORT = 1 << 2;
        /// Random encounters (mobs) are disabled
        const NO_RANDOM_ENCOUNTERS = 1 << 3;
        /// Map is a battleground / WoE map
        const BATTLEGROUND = 1 << 4;
        /// Map is a guild versus guild map
        const GUILD_VS_GUILD = 1 << 5;
        /// Players cannot drop items on this map
        const NO_DROP = 1 << 6;
        /// Players cannot use skills on this map
        const NO_SKILL = 1 << 7;
        /// Map is instanced (dungeon instance)
        const INSTANCED = 1 << 8;
        /// Map is a safe zone (no damage)
        const SAFE_ZONE = 1 << 9;
        /// Map allows item storage (Kafra)
        const STORAGE_ALLOWED = 1 << 10;
        /// Map is a restricted GM-only area
        const GM_ONLY = 1 << 11;
    }
}

impl Default for MapFlags {
    fn default() -> Self {
        Self::empty()
    }
}

impl MapFlags {
    /// Check if any of the given flags are set
    pub fn has_any(self, other: Self) -> bool {
        self.intersects(other)
    }

    /// Check if all of the given flags are set
    pub fn has_all(self, other: Self) -> bool {
        self.contains(other)
    }

    /// Add flags
    pub fn add_flags(self, other: Self) -> Self {
        self | other
    }

    /// Remove flags
    pub fn remove_flags(self, other: Self) -> Self {
        let mut result = self;
        result.remove(other);
        result
    }

    /// Get a human-readable description of all active flags
    pub fn describe(self) -> Vec<&'static str> {
        let mut desc = Vec::new();
        if self.contains(Self::PVP) {
            desc.push("PVP");
        }
        if self.contains(Self::SAVE_POINT) {
            desc.push("SAVE_POINT");
        }
        if self.contains(Self::NO_TELEPORT) {
            desc.push("NO_TELEPORT");
        }
        if self.contains(Self::NO_RANDOM_ENCOUNTERS) {
            desc.push("NO_RANDOM_ENCOUNTERS");
        }
        if self.contains(Self::BATTLEGROUND) {
            desc.push("BATTLEGROUND");
        }
        if self.contains(Self::GUILD_VS_GUILD) {
            desc.push("GUILD_VS_GUILD");
        }
        if self.contains(Self::NO_DROP) {
            desc.push("NO_DROP");
        }
        if self.contains(Self::NO_SKILL) {
            desc.push("NO_SKILL");
        }
        if self.contains(Self::INSTANCED) {
            desc.push("INSTANCED");
        }
        if self.contains(Self::SAFE_ZONE) {
            desc.push("SAFE_ZONE");
        }
        if self.contains(Self::STORAGE_ALLOWED) {
            desc.push("STORAGE_ALLOWED");
        }
        if self.contains(Self::GM_ONLY) {
            desc.push("GM_ONLY");
        }
        desc
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;

    #[test]
    fn test_map_flags_default() {
        let flags = MapFlags::default();
        assert!(flags.is_empty());
        assert_eq!(flags.bits(), 0);
    }

    #[test]
    fn test_map_flags_pvp() {
        let flags = MapFlags::PVP;
        assert!(flags.contains(MapFlags::PVP));
        assert!(!flags.contains(MapFlags::SAVE_POINT));
    }

    #[test]
    fn test_map_flags_multiple() {
        let flags = MapFlags::PVP | MapFlags::SAVE_POINT | MapFlags::NO_TELEPORT;
        assert!(flags.contains(MapFlags::PVP));
        assert!(flags.contains(MapFlags::SAVE_POINT));
        assert!(flags.contains(MapFlags::NO_TELEPORT));
        assert!(!flags.contains(MapFlags::BATTLEGROUND));
    }

    #[test]
    fn test_map_flags_add_remove() {
        let mut flags = MapFlags::PVP;
        flags = flags.add_flags(MapFlags::SAVE_POINT);
        assert!(flags.contains(MapFlags::PVP));
        assert!(flags.contains(MapFlags::SAVE_POINT));

        flags = flags.remove_flags(MapFlags::PVP);
        assert!(!flags.contains(MapFlags::PVP));
        assert!(flags.contains(MapFlags::SAVE_POINT));
    }

    #[test]
    fn test_map_flags_has_any() {
        let flags = MapFlags::PVP | MapFlags::BATTLEGROUND;
        assert!(flags.has_any(MapFlags::PVP));
        assert!(flags.has_any(MapFlags::BATTLEGROUND));
        assert!(flags.has_any(MapFlags::PVP | MapFlags::SAVE_POINT));
        assert!(!flags.has_any(MapFlags::SAVE_POINT | MapFlags::NO_TELEPORT));
    }

    #[test]
    fn test_map_flags_has_all() {
        let flags = MapFlags::PVP | MapFlags::SAVE_POINT;
        assert!(flags.has_all(MapFlags::PVP | MapFlags::SAVE_POINT));
        assert!(!flags.has_all(MapFlags::PVP | MapFlags::NO_TELEPORT));
    }

    #[test]
    fn test_map_flags_describe() {
        let flags = MapFlags::PVP | MapFlags::SAFE_ZONE;
        let desc = flags.describe();
        assert!(desc.contains(&"PVP"));
        assert!(desc.contains(&"SAFE_ZONE"));
        assert_eq!(desc.len(), 2);
    }

    #[test]
    fn test_map_flags_all_bits() {
        let all = MapFlags::all();
        assert!(all.contains(MapFlags::PVP));
        assert!(all.contains(MapFlags::SAVE_POINT));
        assert!(all.contains(MapFlags::NO_TELEPORT));
        assert!(all.contains(MapFlags::GM_ONLY));
    }

    #[test]
    fn test_map_flags_empty_describe() {
        let flags = MapFlags::empty();
        let desc = flags.describe();
        assert!(desc.is_empty());
    }
}
