//! Subnet Routing Module
//!
//! Implements LAN subnet checking (equivalent to rAthena's `lan_subnetcheck`)
//! for advanced subnet support where char/map servers have different IPs
//! for LAN vs WAN clients.

use std::net::Ipv4Addr;
use tracing::{debug, info, warn};

/// Subnet entry matching rAthena's `s_subnet` structure
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubnetEntry {
    /// Subnet mask (e.g., 255.255.255.0)
    pub mask: u32,
    /// Char server IP for clients in this subnet
    pub char_ip: u32,
    /// Map server IP for clients in this subnet
    pub map_ip: u32,
}

impl SubnetEntry {
    /// Create a new subnet entry from string IPs
    pub fn new(mask_str: &str, char_ip_str: &str, map_ip_str: &str) -> Result<Self, SubnetError> {
        let mask = parse_ipv4(mask_str)?;
        let char_ip = parse_ipv4(char_ip_str)?;
        let map_ip = parse_ipv4(map_ip_str)?;

        // Validate that char_ip and map_ip are in the same subnet
        if (char_ip & mask) != (map_ip & mask) {
            return Err(SubnetError::MismatchedSubnet);
        }

        Ok(Self { mask, char_ip, map_ip })
    }

    /// Check if an IP belongs to this subnet
    pub fn contains(&self, ip: u32) -> bool {
        (ip & self.mask) == (self.char_ip & self.mask)
    }

    /// Get the appropriate char server IP for a client IP
    pub fn char_ip_for(&self, client_ip: u32) -> u32 {
        if self.contains(client_ip) {
            self.char_ip
        } else {
            0
        }
    }
}

/// Subnet configuration errors
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SubnetError {
    #[error("Invalid IPv4 address: {0}")]
    InvalidIp(String),
    #[error("Char and Map IPs must be in the same subnet")]
    MismatchedSubnet,
    #[error("Too many subnets defined (max 16)")]
    TooManySubnets,
}

/// Parse IPv4 address string to u32 (network byte order)
fn parse_ipv4(ip_str: &str) -> Result<u32, SubnetError> {
    ip_str
        .parse::<Ipv4Addr>()
        .map(|addr| u32::from_be_bytes(addr.octets()))
        .map_err(|_| SubnetError::InvalidIp(ip_str.to_string()))
}

/// Subnet configuration for the login server
#[derive(Debug, Clone, Default)]
pub struct SubnetConfig {
    /// Maximum 16 subnets (matching rAthena)
    pub entries: [SubnetEntry; 16],
    pub count: usize,
}

impl SubnetConfig {
    pub const MAX_SUBNETS: usize = 16;

    /// Create an empty subnet configuration
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a subnet entry
    pub fn add(&mut self, entry: SubnetEntry) -> Result<(), SubnetError> {
        if self.count >= Self::MAX_SUBNETS {
            return Err(SubnetError::TooManySubnets);
        }
        self.entries[self.count] = entry;
        self.count += 1;
        Ok(())
    }

    /// Check an IP against all subnets and return the matching char server IP
    /// Returns 0 if no match (client is WAN), or the subnet's char_ip if LAN
    pub fn check(&self, client_ip: u32) -> u32 {
        for i in 0..self.count {
            if self.entries[i].contains(client_ip) {
                debug!(
                    "Subnet match: client {:?} -> char_ip {:?}",
                    Ipv4Addr::from(client_ip),
                    Ipv4Addr::from(self.entries[i].char_ip)
                );
                return self.entries[i].char_ip;
            }
        }
        0
    }

    /// Load subnet configuration from a file
    /// File format: `subnet: <mask>:<char_ip>:<map_ip>`
    pub fn load_from_file(&mut self, path: &str) -> Result<(), SubnetError> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};

        let file = File::open(path).map_err(|e| SubnetError::InvalidIp(e.to_string()))?;
        let reader = BufReader::new(file);

        for (line_num, line) in reader.lines().enumerate() {
            let line = line.map_err(|e| SubnetError::InvalidIp(e.to_string()))?;
            let line_num = line_num + 1;

            // Skip comments and empty lines
            let trimmed = line.trim();
            if trimmed.starts_with("//") || trimmed.is_empty() {
                continue;
            }

            // Parse: subnet: mask:char_ip:map_ip
            if let Some(rest) = trimmed.strip_prefix("subnet:") {
                let parts: Vec<&str> = rest.split(':').collect();
                if parts.len() != 3 {
                    warn!(
                        "Invalid subnet config line {}: expected 3 parts, got {}",
                        line_num,
                        parts.len()
                    );
                    continue;
                }

                let entry = SubnetEntry::new(parts[0].trim(), parts[1].trim(), parts[2].trim())?;
                self.add(entry).map_err(|e| {
                    warn!("Failed to add subnet at line {}: {}", line_num, e);
                    e
                })?;
                info!(
                    "Loaded subnet: mask={}, char_ip={}, map_ip={}",
                    parts[0], parts[1], parts[2]
                );
            } else {
                warn!("Unknown config line {}: {}", line_num, line);
            }
        }

        if self.count > 1 {
            info!("Loaded {} subnetworks", self.count);
        }

        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_subnet_entry_new() {
        let entry = SubnetEntry::new("255.255.255.0", "192.168.1.10", "192.168.1.20").expect("operation failed");
        assert_eq!(entry.mask, 0xFFFFFF00);
        assert_eq!(entry.char_ip, 0xC0A8010A); // 192.168.1.10
        assert_eq!(entry.map_ip, 0xC0A80114); // 192.168.1.20
    }

    #[test]
    fn test_subnet_entry_mismatched() {
        let result = SubnetEntry::new("255.255.255.0", "192.168.1.10", "10.0.0.20");
        assert!(matches!(result, Err(SubnetError::MismatchedSubnet)));
    }

    #[test]
    fn test_subnet_contains() {
        let entry = SubnetEntry::new("255.255.255.0", "192.168.1.10", "192.168.1.20").expect("operation failed");
        assert!(entry.contains(0xC0A80150)); // 192.168.1.80 in same subnet
        assert!(!entry.contains(0x0A000050)); // 10.0.0.80 different subnet
    }

    #[test]
    fn test_subnet_config() {
        let mut config = SubnetConfig::new();
        config
            .add(SubnetEntry::new("255.255.255.0", "192.168.1.10", "192.168.1.20").expect("operation failed"))
            .expect("operation failed");
        config
            .add(SubnetEntry::new("255.255.0.0", "10.0.1.5", "10.0.2.5").expect("operation failed"))
            .expect("operation failed");

        // Client in first subnet
        assert_eq!(config.check(0xC0A80150), 0xC0A8010A); // 192.168.1.80 -> 192.168.1.10

        // Client in second subnet
        assert_eq!(config.check(0x0A000150), 0x0A000105); // 10.0.1.80 -> 10.0.1.5

        // Client not in any subnet (WAN)
        assert_eq!(config.check(0x08080808), 0); // 8.8.8.8 -> 0
    }

    #[test]
    fn test_subnet_config_max() {
        let mut config = SubnetConfig::new();
        for i in 0..16 {
            let mask = "255.255.255.0";
            let char_ip = format!("192.168.{}.1", i + 1);
            let map_ip = format!("192.168.{}.2", i + 1);
            config
                .add(SubnetEntry::new(mask, &char_ip, &map_ip).expect("operation failed"))
                .expect("operation failed");
        }

        // 17th should fail
        let result =
            config.add(SubnetEntry::new("255.255.255.0", "192.168.17.1", "192.168.17.2").expect("operation failed"));
        assert!(matches!(result, Err(SubnetError::TooManySubnets)));
    }
}
