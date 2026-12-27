//! Shared Types Module
//!
//! Common types shared between loginclif and loginchrif to avoid duplication.

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

/// Char server info for client session (shared)
#[derive(Debug, Clone)]
pub struct CharServerInfo {
    pub fd: i32,
    pub name: String,
    pub ip: u32,
    pub port: u16,
    pub users: u32,
    pub server_type: u16,
    pub new_display: u16,
    pub valid: bool,
}

/// Auth node (temporary authentication entry) - shared
#[derive(Debug, Clone)]
pub struct AuthNode {
    pub account_id: u32,
    pub login_id1: u32,
    pub login_id2: u32,
    pub auth_code: u32, // Neuer: zufälliger Auth-Code, der an den Client gesendet wurde
    pub sex: char,
    pub ip: u32,
    pub clienttype: u32,
    pub expiry: u64, // Unix timestamp
}

/// Online login data - shared
#[derive(Debug, Clone)]
pub struct OnlineLoginData {
    pub account_id: u32,
    pub char_server: i32,                // -1 = not on char server yet, 0..N = char server index
    pub waiting_disconnect: Option<u64>, // Timer ID for cleanup
}

/// Char server session state (for loginchrif)
#[derive(Debug, Clone)]
pub struct CharServerSession {
    pub server_id: usize,
    pub name: String,
    pub ip: u32,
    pub port: u16,
    pub server_type: u16,
    pub new_display: u16,
    pub users: u32,
    pub authenticated: bool,
}

/// Char server connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharServerState {
    Disconnected,
    Connecting,
    Authenticating,
    Connected,
    Syncing,
}

/// Shared state container for both handlers
#[derive(Debug, Clone)]
pub struct SharedLoginState {
    pub subnet: Arc<RwLock<crate::subnet::SubnetConfig>>,
    pub char_servers: Arc<RwLock<Vec<CharServerInfo>>>,
    pub char_sessions: Arc<RwLock<Vec<CharServerSession>>>,
    pub auth_db: Arc<RwLock<HashMap<u32, AuthNode>>>,
    pub online_db: Arc<RwLock<HashMap<u32, OnlineLoginData>>>,
}

impl SharedLoginState {
    pub fn new(subnet: crate::subnet::SubnetConfig, max_char_servers: usize) -> Self {
        Self {
            subnet: Arc::new(RwLock::new(subnet)),
            char_servers: Arc::new(RwLock::new(Vec::with_capacity(max_char_servers))),
            char_sessions: Arc::new(RwLock::new(Vec::with_capacity(max_char_servers))),
            auth_db: Arc::new(RwLock::new(HashMap::new())),
            online_db: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}
