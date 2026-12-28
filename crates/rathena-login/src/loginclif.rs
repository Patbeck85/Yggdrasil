//! Login Client Interface (loginclif) Module
//!
//! Handles client-to-login-server packet processing for PACKETVER 20260219.
//! Equivalent to rAthena's `loginclif.cpp`.

use crate::{
    password::{hash_password, verify_password},
    shared::{AuthNode, CharServerInfo, OnlineLoginData, SharedLoginState},
    AccountRepository, IpBanService, LoginLogService, LoginServerConfig, SqlAccountRepository,
};
use bytes::{BufMut, BytesMut};
use rathena_common::crypto::auth_hash::md5_digest;
use rathena_protocol::obfuscation::SRPacketR2Engine;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, warn};

/// Client session data
#[derive(Debug, Clone)]
pub struct LoginClientSession {
    pub account_id: u32,
    pub userid: String,
    pub passwd: String,
    pub sex: char, // 'M', 'F', or 'S'
    pub login_id1: u32,
    pub login_id2: u32,
    pub auth_code: u32, // Neuer: zufälliger Auth-Code für Inter-Server-ReqAuth
    pub clienttype: u32,
    pub passwdenc: u8, // 0 = raw, 1 = MD5, 2 = SSO token
    pub has_client_hash: bool,
    pub client_hash: [u8; 16],
    pub md5key: [u8; 16],
    pub md5keylen: usize,
    pub web_auth_token: String,
    pub state: ClientState,
}

/// Client connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientState {
    Connected,
    Authenticating,
    Authenticated,
    CharServerSelect,
    Disconnected,
}

/// Authentication result codes (matching rAthena)
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthResult {
    // Standard auth results (sent via AC_REFUSE_LOGIN / SC_NOTIFY_BAN)
    UnregisteredId = 0,         // 0 = Unregistered ID
    IncorrectPassword = 1,      // 1 = Incorrect Password
    IdExpired = 2,              // 2 = This ID is expired
    RejectedFromServer = 3,     // 3 = Rejected from Server
    BlockedByGm = 4,            // 4 = You have been blocked by the GM Team
    InvalidClient = 5,          // 5 = Your Game's EXE file is not the latest version
    ProhibitedUntil = 6,        // 6 = You are prohibited to log in until %s
    ServerJammed = 7,           // 7 = Server is jammed due to over populated
    MaxConnections = 8,         // 8 = No more accounts may be connected from this company
    DbaBan = 9,                 // 9 = MSI_REFUSE_BAN_BY_DBA
    EmailNotConfirmed = 10,     // 10 = MSI_REFUSE_EMAIL_NOT_CONFIRMED
    GmBan = 11,                 // 11 = MSI_REFUSE_BAN_BY_GM
    TempBanDbWork = 12,         // 12 = MSI_REFUSE_TEMP_BAN_FOR_DBWORK
    SelfLock = 13,              // 13 = MSI_REFUSE_SELF_LOCK
    NotPermittedGroup = 14,     // 14 = MSI_REFUSE_NOT_PERMITTED_GROUP
    NotPermittedGroup2 = 15,    // 15 = MSI_REFUSE_NOT_PERMITTED_GROUP
    TotallyErased = 99,         // 99 = This ID has been totally erased
    LoginInfoRemains = 100,     // 100 = Login information remains at %s
    HackingInvestigation = 101, // 101 = Account locked for hacking investigation
    BugInvestigation = 102,     // 102 = Temporarily prohibited due to bug investigation
    CharDeleting1 = 103,        // 103 = Character being deleted
    CharDeleting2 = 104,        // 104 = Character being deleted
    ServerClosed = 105,         // 105 = Server closed / not permitted group
    AlreadyOnline = 106,        // 106 = Already online on char server
    StillRecognizes = 107,      // 107 = Still recognizes (client authenticated but not on char server)
}

/// Login packet handler
pub struct LoginClifHandler {
    config: Arc<LoginServerConfig>,
    account_repo: Arc<SqlAccountRepository>,
    ip_ban: Arc<IpBanService>,
    login_log: Arc<LoginLogService>,
    shared_state: Arc<SharedLoginState>,
    sro_engine: Arc<SRPacketR2Engine>,
}

impl LoginClifHandler {
    /// Create a new LoginClifHandler
    pub fn new(
        config: Arc<LoginServerConfig>,
        account_repo: Arc<SqlAccountRepository>,
        ip_ban: Arc<IpBanService>,
        login_log: Arc<LoginLogService>,
        shared_state: Arc<SharedLoginState>,
        sro_engine: Arc<SRPacketR2Engine>,
    ) -> Self {
        Self {
            config,
            account_repo,
            ip_ban,
            login_log,
            shared_state,
            sro_engine,
        }
    }

    /// Process incoming client packet
    pub async fn process_packet(
        &self,
        session: &mut LoginClientSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        if packet.len() < 2 {
            return Err(LoginClifError::PacketTooShort);
        }

        let packet_id = u16::from_le_bytes([packet[0], packet[1]]);

        // Handle SRPacketR2 decryption if enabled
        let decrypted_packet = if self.sro_engine.is_active() {
            let mut buf = BytesMut::from(packet);
            self.sro_engine.crypt_recv(&mut buf);
            buf.freeze().to_vec()
        } else {
            packet.to_vec()
        };

        // Dispatch based on packet ID
        match packet_id {
            // 0x0001: CA_LOGIN - Raw password login
            0x0001 => self.handle_login_raw(session, &decrypted_packet).await,
            // 0x0064: CA_LOGIN2 - MD5 password login
            0x0064 => self.handle_login_md5(session, &decrypted_packet).await,
            // 0x01FD: CA_LOGIN_PCBANG - PC Bang login
            0x01FD => self.handle_login_raw(session, &decrypted_packet).await,
            // 0x02AE: CA_LOGIN_CHANNEL - Channel login
            0x02AE => self.handle_login_raw(session, &decrypted_packet).await,
            // 0x027D: CA_REQ_HASH - Request MD5 key
            0x027D => self.handle_req_hash(session, &decrypted_packet).await,
            // 0x027E: CA_LOGIN3 - MD5 login v3
            0x027E => self.handle_login_md5(session, &decrypted_packet).await,
            // 0x0281: CA_LOGIN4 - MD5 login v4
            0x0281 => self.handle_login_md5(session, &decrypted_packet).await,
            // 0x0200: CA_CONNECT_INFO_CHANGED - Keepalive
            0x0200 => self.handle_keepalive(session, &decrypted_packet).await,
            // 0x0204: CA_EXE_HASHCHECK - Client hash check
            0x0204 => self.handle_exe_hashcheck(session, &decrypted_packet).await,
            // 0x0268: CT_AUTH - OTP auth
            0x0268 => self.handle_otp_login(session, &decrypted_packet).await,
            // 0x0438: CA_SSO_LOGIN_REQ - SSO login
            0x0438 => self.handle_sso_login(session, &decrypted_packet).await,
            // 0x2710: Char server connection request (handled in loginchrif)
            0x2710 => Err(LoginClifError::CharServerPacket),
            _ => {
                warn!("Unknown client packet: 0x{:04X}", packet_id);
                Err(LoginClifError::UnknownPacket(packet_id))
            }
        }
    }

    /// Handle raw password login (CA_LOGIN, CA_LOGIN_PCBANG, CA_LOGIN_CHANNEL)
    async fn handle_login_raw(
        &self,
        session: &mut LoginClientSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Parse packet based on type
        // All have similar structure: username (24B), password (24B), clienttype (4B)
        if packet.len() < 2 + 24 + 24 + 4 {
            return Err(LoginClifError::PacketTooShort);
        }

        let username = String::from_utf8_lossy(&packet[2..26])
            .trim_end_matches('\0')
            .to_string();
        let password = String::from_utf8_lossy(&packet[26..50])
            .trim_end_matches('\0')
            .to_string();
        let clienttype = u32::from_le_bytes([packet[50], packet[51], packet[52], packet[53]]);

        session.userid = username;
        session.passwd = password;
        session.clienttype = clienttype;
        session.passwdenc = 0;

        // Apply MD5 if configured
        if self.config.use_md5_passwords {
            session.passwd = hex::encode(md5_digest(session.passwd.as_bytes()));
        }

        // Authenticate
        self.authenticate(session, false).await
    }

    /// Handle MD5 password login (CA_LOGIN2, CA_LOGIN3, CA_LOGIN4)
    async fn handle_login_md5(
        &self,
        session: &mut LoginClientSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Structure: username (24B), passwordMD5 (16B), clienttype (4B)
        if packet.len() < 2 + 24 + 16 + 4 {
            return Err(LoginClifError::PacketTooShort);
        }

        let username = String::from_utf8_lossy(&packet[2..26])
            .trim_end_matches('\0')
            .to_string();
        let password_md5 = &packet[26..42];
        let clienttype = u32::from_le_bytes([packet[42], packet[43], packet[44], packet[45]]);

        session.userid = username;
        session.clienttype = clienttype;
        session.passwdenc = 1; // PASSWORDENC

        // Convert binary MD5 to hex string
        session.passwd = hex::encode(password_md5);

        // If server uses MD5 passwords, reject (already MD5'd)
        if self.config.use_md5_passwords {
            return self.send_auth_failed(session, AuthResult::RejectedFromServer).await;
        }

        // Authenticate
        self.authenticate(session, false).await
    }

    /// Handle SSO login (CA_SSO_LOGIN_REQ)
    async fn handle_sso_login(
        &self,
        session: &mut LoginClientSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Structure: username (24B), clienttype (4B), token (variable)
        if packet.len() < 2 + 24 + 4 {
            return Err(LoginClifError::PacketTooShort);
        }

        let username = String::from_utf8_lossy(&packet[2..26])
            .trim_end_matches('\0')
            .to_string();
        let clienttype = u32::from_le_bytes([packet[26], packet[27], packet[28], packet[29]]);
        let token = String::from_utf8_lossy(&packet[30..])
            .trim_end_matches('\0')
            .to_string();

        session.userid = username;
        session.clienttype = clienttype;
        session.passwd = token; // Use token as password
        session.passwdenc = 0;

        if self.config.use_md5_passwords {
            session.passwd = hex::encode(md5_digest(session.passwd.as_bytes()));
        }

        self.authenticate(session, false).await
    }

    /// Handle MD5 key request (CA_REQ_HASH)
    async fn handle_req_hash(
        &self,
        session: &mut LoginClientSession,
        _packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Generate MD5 key (salt)
        use rathena_common::crypto::auth_hash::md5_digest;
        use std::time::{SystemTime, UNIX_EPOCH};

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginClifError::Internal(e.to_string()))?
            .as_secs();
        let mut seed = [0u8; 16];
        seed[..8].copy_from_slice(&timestamp.to_le_bytes());
        // Fill rest with random data
        use rand::RngCore;
        rand::rng().fill_bytes(&mut seed[8..]);

        let md5key = md5_digest(&seed);
        session.md5key = md5key;
        session.md5keylen = md5key.len();

        // Send AC_ACK_HASH (0x02B1)
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x02B1); // HEADER_AC_ACK_HASH
        buf.put_u16_le((4 + session.md5keylen) as u16); // Length
        buf.put_slice(&session.md5key[..session.md5keylen]);

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle keepalive (CA_CONNECT_INFO_CHANGED)
    async fn handle_keepalive(
        &self,
        _session: &mut LoginClientSession,
        _packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Do nothing, just keep connection alive
        Ok(vec![])
    }

    /// Handle client hash check (CA_EXE_HASHCHECK)
    async fn handle_exe_hashcheck(
        &self,
        session: &mut LoginClientSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Structure: hash (16B)
        if packet.len() < 2 + 16 {
            return Err(LoginClifError::PacketTooShort);
        }

        session.has_client_hash = true;
        session.client_hash.copy_from_slice(&packet[2..18]);

        Ok(vec![])
    }

    /// Handle OTP login (CT_AUTH)
    async fn handle_otp_login(
        &self,
        _session: &mut LoginClientSession,
        _packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        // Send TC_RESULT (0x0269)
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x0269); // HEADER_TC_RESULT
        buf.put_u16_le(28); // Length
        buf.put_u8(0); // Type: normal login
        buf.put_slice(b"S1000"); // Unknown1
        buf.put_u8(0); // Padding
        buf.put_slice(b"token"); // Unknown2
        buf.put_u8(0); // Padding

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Core authentication logic
    async fn authenticate(
        &self,
        session: &mut LoginClientSession,
        _is_char_server: bool,
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        let client_ip = 0u32; // Placeholder: client IP not stored in LoginClientSession yet; source from TCP peer_addr in connection layer

        // Check IP ban
        if self.config.ipban_enabled && self.ip_ban.check(Ipv4Addr::from(client_ip)).await? {
            self.login_log
                .log(Ipv4Addr::from(client_ip), &session.userid, 0, "ip banned")
                .await?;
            return self.send_auth_failed(session, AuthResult::RejectedFromServer).await;
        }

        // Load account
        let mut account = match self.account_repo.load_str(&session.userid).await {
            Ok(acc) => acc,
            Err(_) => {
                self.log_failed_login(session, AuthResult::UnregisteredId).await?;
                return self.send_auth_failed(session, AuthResult::UnregisteredId).await;
            }
        };

        // Check password (Argon2id with Legacy MD5/Plaintext migration)
        let password_result = if session.passwdenc == 1 {
            // Already MD5 from client - treat as legacy MD5 hash
            verify_password(&account.user_pass, &session.passwd)
        } else {
            // Raw password from client
            verify_password(&account.user_pass, &session.passwd)
        };

        let (password_ok, needs_rehash) = match password_result {
            Some(needs_rehash) => (true, needs_rehash),
            None => {
                // Stored password is empty/unverifiable
                debug!("Account {} has unverifiable password", account.account_id);
                (false, false)
            }
        };

        if !password_ok {
            self.log_failed_login(session, AuthResult::IncorrectPassword).await?;
            // Dynamic IP ban on failed password
            if self.config.dynamic_pass_failure_ban {
                let client_ip_addr = Ipv4Addr::from(client_ip);
                self.ip_ban.log_failure(client_ip_addr).await.ok();
            }
            return self.send_auth_failed(session, AuthResult::IncorrectPassword).await;
        }

        // Legacy password migration: re-hash to Argon2id on first successful login
        if needs_rehash {
            match hash_password(&session.passwd) {
                Ok(new_hash) => {
                    account.user_pass = new_hash;
                    if let Err(e) = self.account_repo.save(&account, false).await {
                        warn!(
                            "Failed to re-hash password for account {} to Argon2id: {}",
                            account.account_id, e
                        );
                    } else {
                        debug!("Account {} password migrated to Argon2id", account.account_id);
                    }
                }
                Err(e) => {
                    warn!(
                        "Failed to Argon2id-hash password for account {}: {}",
                        account.account_id, e
                    );
                }
            }
        }

        // Check account state
        if account.state != 0 {
            self.log_failed_login(session, AuthResult::BlockedByGm).await?;
            return self.send_auth_failed(session, AuthResult::BlockedByGm).await;
        }

        // Check expiration
        if account.expiration_time > 0 {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| LoginClifError::Internal(e.to_string()))?
                .as_secs()
                .cast_signed();
            if i64::from(account.expiration_time) <= now {
                self.log_failed_login(session, AuthResult::IdExpired).await?;
                return self.send_auth_failed(session, AuthResult::IdExpired).await;
            }
        }

        // Check group restrictions
        let group_id_to_connect = self.config.group_id_to_connect;
        let min_group_id_to_connect = self.config.min_group_id_to_connect;

        if group_id_to_connect >= 0 && account.group_id != group_id_to_connect as i8 {
            return self.send_auth_failed(session, AuthResult::ServerClosed).await;
        }

        if min_group_id_to_connect >= 0 && group_id_to_connect == -1 && account.group_id < min_group_id_to_connect as i8
        {
            return self.send_auth_failed(session, AuthResult::ServerClosed).await;
        }

        // Check for available char servers
        let active_servers: Vec<_> = {
            let char_servers = self.shared_state.char_servers.read();
            char_servers.iter().filter(|s| s.valid).cloned().collect()
        };
        if active_servers.is_empty() {
            return self.send_auth_failed(session, AuthResult::ServerClosed).await;
        }

        // Check if already online
        let is_online = {
            let online_db = self.shared_state.online_db.read();
            online_db
                .get(&account.account_id)
                .map(|o| (o.char_server, o.char_server == -1))
        };

        if let Some((char_server, is_waiting)) = is_online {
            if char_server > -1 {
                // Already on char server - kick
                let mut buf = BytesMut::new();
                buf.put_u16_le(0x2734); // AskKick
                buf.put_u32_le(account.account_id);
                // Send to char server (handled by loginchrif)
                // For now, just reject
                return self.send_auth_failed(session, AuthResult::StillRecognizes).await;
            } else if is_waiting {
                // Client authed but not on char server yet - wipe previous session
                self.remove_auth_node(account.account_id);
                self.remove_online_user(account.account_id);
            }
        }

        // Success!
        session.account_id = account.account_id;
        session.sex = account.sex.chars().next().unwrap_or('M');
        session.login_id1 = rand::random();
        session.login_id2 = rand::random();
        session.web_auth_token = account.web_auth_token.clone();

        self.login_log
            .log(Ipv4Addr::from(client_ip), &session.userid, 1, "login ok") // 1 = success
            .await?;

        // Send AC_ACCEPT_LOGIN with char server list
        let server_refs: Vec<_> = active_servers.iter().collect();
        self.send_accept_login(session, client_ip, &server_refs).await
    }

    /// Send AC_ACCEPT_LOGIN with char server list
    async fn send_accept_login(
        &self,
        session: &mut LoginClientSession,
        client_ip: u32,
        char_servers: &[&CharServerInfo],
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        let mut buf = BytesMut::new();

        // HEADER_AC_ACCEPT_LOGIN = 0x0069 (per WP-3.2 generated)
        buf.put_u16_le(0x0069); // Packet ID
        let len_pos = buf.len();
        buf.put_u16_le(0); // Length placeholder, filled below

        buf.put_u32_le(session.login_id1);
        buf.put_u32_le(session.account_id);
        buf.put_u32_le(session.login_id2);
        buf.put_u32_le(0); // last_ip (unused)
        buf.put_slice(&[0u8; 24]); // last_login (unused, 24 bytes)
        buf.put_u8(sex_str2num(session.sex)); // sex

        // Web auth token (PACKETVER >= 20170315)
        buf.put_slice(session.web_auth_token.as_bytes());
        buf.put_u8(0); // null terminator
                       // Pad to 32 bytes (WEB_AUTH_TOKEN_LENGTH)
        while !buf.len().is_multiple_of(32) {
            buf.put_u8(0);
        }

        // Char server entries
        for cs in char_servers {
            let subnet_char_ip = self.shared_state.subnet.read().check(client_ip);
            let char_ip = if subnet_char_ip != 0 { subnet_char_ip } else { cs.ip };

            // PACKET_AC_ACCEPT_LOGIN_sub structure
            buf.put_u32_le(char_ip); // IP (network byte order)
            buf.put_u16_le(cs.port.swap_bytes()); // Port (LE byte order!)
            buf.put_slice(cs.name.as_bytes());
            buf.put_u8(0); // null terminator
                           // Pad name to 32 bytes
            let name_len = cs.name.len().min(31);
            let padding = 32 - name_len - 1;
            for _ in 0..padding {
                buf.put_u8(0);
            }
            buf.put_u32_le(cs.users);
            buf.put_u8(cs.server_type as u8);
            buf.put_u8(cs.new_display as u8);
            buf.put_slice(&[0u8; 14]); // unknown padding (PACKETVER >= 20170315)
        }

        // Fill length
        let total_len = u16::try_from(buf.len()).map_err(|e| LoginClifError::Internal(e.to_string()))?;
        let end_pos = len_pos
            .checked_add(2)
            .ok_or_else(|| LoginClifError::Internal("length position overflow".into()))?;
        buf.get_mut(len_pos..end_pos)
            .ok_or_else(|| LoginClifError::Internal("length position out of bounds".into()))?
            .copy_from_slice(&total_len.to_le_bytes());

        // Create auth node
        self.add_auth_node(session, client_ip).await?;

        // Add to online database
        self.add_online_user(session.account_id).await?;

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Send authentication failed
    async fn send_auth_failed(
        &self,
        session: &mut LoginClientSession,
        result: AuthResult,
    ) -> Result<Vec<Vec<u8>>, LoginClifError> {
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x006A); // HEADER_AC_REFUSE_LOGIN
        buf.put_u16_le(6); // Length
        buf.put_u8(result as u8); // Error code
        buf.put_slice(&[0u8; 23]); // unblock_time (23 bytes, unused for most errors)

        // Special handling for result 6 (prohibited until)
        if result == AuthResult::ProhibitedUntil {
            // Load unban_time from account
            if let Ok(account) = self.account_repo.load_str(&session.userid).await {
                let unblock_time = format_time(account.unban_time as u64);
                let mut time_bytes = [0u8; 23];
                let len = unblock_time.len().min(23);
                time_bytes[..len].copy_from_slice(unblock_time.as_bytes());
                buf[3..26].copy_from_slice(&time_bytes);
            }
        }

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Log failed login attempt
    async fn log_failed_login(&self, session: &LoginClientSession, result: AuthResult) -> Result<(), LoginClifError> {
        if self.config.log_login {
            let client_ip = Ipv4Addr::from(0u32);
            let msg = match result as u8 {
                0..=15 => format!("Login failed: {}", result as u8),
                99..=104 => format!("Login failed: {}", result as u8 - 83),
                _ => "Unknown error".to_string(),
            };
            self.login_log
                .log(client_ip, &session.userid, 0, &msg) // 0 = failed
                .await?;
        }
        Ok(())
    }

    /// Add auth node (temporary authentication entry)
    async fn add_auth_node(&self, session: &LoginClientSession, client_ip: u32) -> Result<(), LoginClifError> {
        let mut auth_db = self.shared_state.auth_db.write();
        let expiry = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginClifError::Internal(e.to_string()))?
            .as_secs()
            + 30; // 30 second timeout

        auth_db.insert(
            session.account_id,
            AuthNode {
                account_id: session.account_id,
                login_id1: session.login_id1,
                login_id2: session.login_id2,
                auth_code: session.auth_code,
                sex: session.sex,
                ip: client_ip,
                clienttype: session.clienttype,
                expiry,
            },
        );
        Ok(())
    }

    /// Remove auth node
    fn remove_auth_node(&self, account_id: u32) {
        self.shared_state.auth_db.write().remove(&account_id);
    }

    /// Add online user
    async fn add_online_user(&self, account_id: u32) -> Result<(), LoginClifError> {
        let mut online_db = self.shared_state.online_db.write();
        online_db.insert(
            account_id,
            OnlineLoginData {
                account_id,
                char_server: -1,
                waiting_disconnect: Some(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|e| LoginClifError::Internal(e.to_string()))?
                        .as_secs()
                        + 30,
                ),
            },
        );
        Ok(())
    }

    /// Remove online user
    fn remove_online_user(&self, account_id: u32) {
        self.shared_state.online_db.write().remove(&account_id);
    }
}

/// Convert sex char to number (M=0, F=1, S=2)
fn sex_str2num(sex: char) -> u8 {
    match sex {
        'M' => 0,
        'F' => 1,
        'S' => 2,
        _ => 0,
    }
}

/// Format timestamp for unblock time display
fn format_time(timestamp: u64) -> String {
    use chrono::{Local, TimeZone};
    if timestamp == 0 {
        return "Unknown".to_string();
    }
    Local
        .timestamp_opt(timestamp.cast_signed(), 0)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

/// LoginClif errors
#[derive(Debug, thiserror::Error)]
pub enum LoginClifError {
    #[error("Packet too short")]
    PacketTooShort,
    #[error("Unknown packet: 0x{:04X}", .0)]
    UnknownPacket(u16),
    #[error("Char server packet received on client interface")]
    CharServerPacket,
    #[error("Authentication failed: {:?}", .0)]
    AuthFailed(AuthResult),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Crypto error: {0}")]
    Crypto(#[from] rathena_common::crypto::CryptoError),
    #[error("Account repository error: {0}")]
    AccountRepo(#[from] crate::account::AccountRepoError),
    #[error("Login log error: {0}")]
    LoginLog(#[from] crate::loginlog::LoginLogError),
    #[error("IP ban error: {0}")]
    IpBan(#[from] crate::ipban::IpBanError),
    #[error("Internal error: {0}")]
    Internal(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sex_conversion() {
        assert_eq!(sex_str2num('M'), 0);
        assert_eq!(sex_str2num('F'), 1);
        assert_eq!(sex_str2num('S'), 2);
    }

    #[test]
    fn test_format_time() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("operation failed")
            .as_secs();
        let formatted = format_time(now);
        assert!(!formatted.is_empty());
        assert_ne!(formatted, "Unknown");
    }
}
