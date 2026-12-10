//! VIP character slot and storage slot management.

use crate::{CharacterSlotConfig, VipCharConfig};

/// Manages character slot allocation considering VIP status
pub struct SlotManager {
    base_config: CharacterSlotConfig,
    vip_config: VipCharConfig,
}

impl SlotManager {
    /// Create a new SlotManager
    pub fn new(base_config: CharacterSlotConfig, vip_config: VipCharConfig) -> Self {
        Self {
            base_config,
            vip_config,
        }
    }

    /// Get total character slots for an account (base + VIP bonus)
    pub fn total_char_slots(&self, is_vip: bool) -> u8 {
        if is_vip {
            self.base_config
                .normal_slots
                .saturating_add(self.vip_config.char_slot_increase)
        } else {
            self.base_config.normal_slots
        }
    }

    /// Get total storage slots for an account (base + VIP bonus)
    pub fn total_storage_slots(&self, is_vip: bool) -> u16 {
        if is_vip {
            (u16::from(self.base_config.normal_slots)).saturating_add(self.vip_config.storage_slot_increase)
        } else {
            u16::from(self.base_config.normal_slots)
        }
    }

    /// Calculate available character slots
    pub fn available_char_slots(&self, is_vip: bool, used_slots: u8) -> u8 {
        let total = self.total_char_slots(is_vip);
        total.saturating_sub(used_slots)
    }

    /// Check if a new character can be created
    pub fn can_create_character(&self, is_vip: bool, used_slots: u8) -> bool {
        used_slots < self.total_char_slots(is_vip)
    }

    /// Get slot breakdown for display
    pub fn slot_breakdown(&self, is_vip: bool) -> SlotBreakdown {
        SlotBreakdown {
            normal_slots: self.base_config.normal_slots,
            vip_bonus_slots: if is_vip { self.vip_config.char_slot_increase } else { 0 },
            premium_slots: self.base_config.premium_slots,
            billing_slots: self.base_config.billing_slots,
            producible_slots: self.base_config.producible_slots,
            total: self.total_char_slots(is_vip),
        }
    }
}

/// Slot breakdown for UI display
#[derive(Debug, Clone)]
pub struct SlotBreakdown {
    pub normal_slots: u8,
    pub vip_bonus_slots: u8,
    pub premium_slots: u8,
    pub billing_slots: u8,
    pub producible_slots: u8,
    pub total: u8,
}

impl Default for SlotManager {
    fn default() -> Self {
        Self::new(CharacterSlotConfig::default(), VipCharConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_total_char_slots_non_vip() {
        let mgr = SlotManager::default();
        assert_eq!(mgr.total_char_slots(false), 9);
    }

    #[test]
    fn test_total_char_slots_vip() {
        let config = CharacterSlotConfig {
            normal_slots: 9,
            ..Default::default()
        };
        let vip_config = VipCharConfig {
            char_slot_increase: 3,
            ..Default::default()
        };
        let mgr = SlotManager::new(config, vip_config);
        assert_eq!(mgr.total_char_slots(true), 12);
        assert_eq!(mgr.total_char_slots(false), 9);
    }

    #[test]
    fn test_available_slots() {
        let mgr = SlotManager::default();
        assert_eq!(mgr.available_char_slots(false, 0), 9);
        assert_eq!(mgr.available_char_slots(false, 5), 4);
        assert_eq!(mgr.available_char_slots(false, 9), 0);
        assert_eq!(mgr.available_char_slots(false, 10), 0);
    }

    #[test]
    fn test_can_create_character() {
        let mgr = SlotManager::default();
        assert!(mgr.can_create_character(false, 0));
        assert!(mgr.can_create_character(false, 8));
        assert!(!mgr.can_create_character(false, 9));
        assert!(!mgr.can_create_character(false, 10));
    }

    #[test]
    fn test_vip_can_create_more() {
        let config = CharacterSlotConfig {
            normal_slots: 9,
            ..Default::default()
        };
        let vip_config = VipCharConfig {
            char_slot_increase: 3,
            ..Default::default()
        };
        let mgr = SlotManager::new(config, vip_config);
        assert!(mgr.can_create_character(true, 9));
        assert!(mgr.can_create_character(true, 11));
        assert!(!mgr.can_create_character(true, 12));
    }

    #[test]
    fn test_storage_slots_vip() {
        let config = CharacterSlotConfig {
            normal_slots: 9,
            ..Default::default()
        };
        let vip_config = VipCharConfig {
            char_slot_increase: 0,
            storage_slot_increase: 100,
        };
        let mgr = SlotManager::new(config, vip_config);
        assert_eq!(mgr.total_storage_slots(true), 109);
        assert_eq!(mgr.total_storage_slots(false), 9);
    }

    #[test]
    fn test_slot_breakdown() {
        let mgr = SlotManager::default();
        let breakdown = mgr.slot_breakdown(false);
        assert_eq!(breakdown.normal_slots, 9);
        assert_eq!(breakdown.vip_bonus_slots, 0);
        assert_eq!(breakdown.total, 9);

        let config = CharacterSlotConfig {
            normal_slots: 9,
            ..Default::default()
        };
        let vip_config = VipCharConfig {
            char_slot_increase: 3,
            ..Default::default()
        };
        let mgr = SlotManager::new(config, vip_config);
        let breakdown = mgr.slot_breakdown(true);
        assert_eq!(breakdown.vip_bonus_slots, 3);
        assert_eq!(breakdown.total, 12);
    }
}
