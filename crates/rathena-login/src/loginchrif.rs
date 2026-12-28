//! Login Char Server Interface (loginchrif) Module
//!
//! Handles inter-server packet processing between Login and Char servers.
//! Equivalent to rAthena's `loginchrif.cpp`.

use crate::{
    shared::{CharServerSession, OnlineLoginData, SharedLoginState},
    AccountReg2Service, AccountRepository, AuthResult, LoginLogService, LoginServerConfig, SqlAccountRepository,
};
use bytes::{Buf, BufMut, BytesMut};
use rathena_common::crypto::auth_hash::{md5_digest, verify_md5_hex};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, info, warn};

/// LoginChar handler for inter-server communication
pub struct LoginCharHandler {
    config: Arc<LoginServerConfig>,
    account_repo: Arc<SqlAccountRepository>,
    account_reg2: Arc<AccountReg2Service>,
    login_log: Arc<LoginLogService>,
    shared_state: Arc<SharedLoginState>,
}

impl LoginCharHandler {
    /// Create a new LoginCharHandler
    pub fn new(
        config: Arc<LoginServerConfig>,
        account_repo: Arc<SqlAccountRepository>,
        account_reg2: Arc<AccountReg2Service>,
        login_log: Arc<LoginLogService>,
        shared_state: Arc<SharedLoginState>,
    ) -> Self {
        Self {
            config,
            account_repo,
            account_reg2,
            login_log,
            shared_state,
        }
    }

    /// Process incoming char server packet
    pub async fn process_packet(
        &self,
        server_id: usize,
        session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 {
            return Err(LoginCharError::PacketTooShort);
        }

        let packet_id = u16::from_le_bytes([packet[0], packet[1]]);

        // Dispatch based on packet ID
        match packet_id {
            // 0x2710: CharConnect - Char server connection request
            0x2710 => self.handle_char_connect(server_id, session, packet).await,
            // 0x2712: ReqAuth - Char server requests auth for account
            0x2712 => self.handle_req_auth(server_id, session, packet).await,
            // 0x2714: AckUserCount - Char server sends user count
            0x2714 => self.handle_ack_user_count(server_id, session, packet).await,
            // 0x2716: ReqAccData - Char server requests account data
            0x2716 => self.handle_req_acc_data(server_id, session, packet).await,
            // 0x2719: KeepAlive - Ping from char server
            0x2719 => self.handle_keep_alive(server_id, session, packet).await,
            // 0x2720: AccInfo - Char server requests account info
            0x2720 => self.handle_acc_info(server_id, session, packet).await,
            // 0x2722: ReqChangeMail - Char server requests email change
            0x2722 => self.handle_req_change_mail(server_id, session, packet).await,
            // 0x2724: ReqUpdAccState - Char server requests account state update
            0x2724 => self.handle_req_upd_acc_state(server_id, session, packet).await,
            // 0x2725: ReqBanAcc - Char server requests account ban
            0x2725 => self.handle_req_ban_acc(server_id, session, packet).await,
            // 0x2727: ReqChgSex - Char server requests sex change
            0x2727 => self.handle_req_chg_sex(server_id, session, packet).await,
            // 0x2728: UpdGlobalAccReg - Char server sends global account reg update
            0x2728 => self.handle_upd_global_accreg(server_id, session, packet).await,
            // 0x272A: ReqUnbanAcc - Char server requests account unban
            0x272A => self.handle_req_unban_acc(server_id, session, packet).await,
            // 0x272B: SetAccOnline - Char server sets account online
            0x272B => self.handle_set_acc_online(server_id, session, packet).await,
            // 0x272C: SetAccOffline - Char server sets account offline
            0x272C => self.handle_set_acc_offline(server_id, session, packet).await,
            // 0x272D: UpdOnlineDb - Char server sends online account list
            0x272D => self.handle_upd_online_db(server_id, session, packet).await,
            // 0x272E: ReqGlobalAccReg - Char server requests global reg for char
            0x272E => self.handle_req_global_accreg(server_id, session, packet).await,
            // 0x2736: UpdCharIp - Char server updates its IP
            0x2736 => self.handle_upd_char_ip(server_id, session, packet).await,
            // 0x2737: SetAllOffline - Char server requests all accounts offline
            0x2737 => self.handle_set_all_offline(server_id, session, packet).await,
            // 0x2738: UpdPinCode - Char server updates pincode
            0x2738 => self.handle_upd_pincode(server_id, session, packet).await,
            // 0x2739: PinCodeAuthFail - Char server reports pincode auth fail
            0x2739 => self.handle_pincode_auth_fail(server_id, session, packet).await,
            // 0x2742: ReqVipData - Char server requests VIP data
            0x2742 => self.handle_req_vip_data(server_id, session, packet).await,
            _ => {
                warn!("Unknown char server packet: 0x{:04X}", packet_id);
                Err(LoginCharError::UnknownPacket(packet_id))
            }
        }
    }

    /// Handle 0x2710: Char server connection request
    async fn handle_char_connect(
        &self,
        _server_id: usize,
        session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        // Structure: userid (24B), passwd (24B), server_id (4B), ip (4B), port (2B), name (20B), type (2B), new (2B)
        if packet.len() < 2 + 86 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);

        let userid = String::from_utf8_lossy(&cursor.chunk()[..24])
            .trim_end_matches('\0')
            .to_string();
        cursor.advance(24);
        let passwd = String::from_utf8_lossy(&cursor.chunk()[..24])
            .trim_end_matches('\0')
            .to_string();
        cursor.advance(24);

        let server_id_req = cursor.get_u32_le();
        let server_ip = cursor.get_u32_le();
        let server_port = cursor.get_u16_le();
        let server_name = String::from_utf8_lossy(&cursor.chunk()[..20])
            .trim_end_matches('\0')
            .to_string();
        cursor.advance(20);
        let server_type = cursor.get_u16_le();
        let new_display = cursor.get_u16_le();

        info!(
            "Char server '{}' connection request: userid={}, ip={}, port={}, type={}, new={}",
            server_name,
            userid,
            Ipv4Addr::from(server_ip),
            server_port,
            server_type,
            new_display
        );

        // Log connection attempt
        let client_ip = session.ip;
        self.login_log
            .log(
                Ipv4Addr::from(client_ip),
                &userid,
                0,
                &format!(
                    "charserver - {}@{}:{}",
                    server_name,
                    Ipv4Addr::from(server_ip),
                    server_port
                ),
            )
            .await
            .ok();

        // Authenticate char server
        let mut auth_session = crate::loginclif::LoginClientSession {
            account_id: 0,
            userid: userid.clone(),
            passwd: passwd.clone(),
            sex: 'S', // Server account
            login_id1: 0,
            login_id2: 0,
            auth_code: 0,
            clienttype: 0,
            passwdenc: 0,
            has_client_hash: false,
            client_hash: [0; 16],
            md5key: [0; 16],
            md5keylen: 0,
            web_auth_token: String::new(),
            state: crate::loginclif::ClientState::Authenticating,
        };

        if self.config.use_md5_passwords {
            auth_session.passwd = hex::encode(md5_digest(passwd.as_bytes()));
        }

        let auth_result = match self.authenticate_char_server(&mut auth_session).await {
            Ok(result) => result,
            Err(e) => {
                warn!("Char server authentication error: {}", e);
                false
            }
        };

        let mut responses = Vec::new();

        if auth_result && server_id_req < self.shared_state.char_servers.read().len().try_into().unwrap_or(0) {
            // Success
            let mut char_servers = self.shared_state.char_servers.write();
            if let Some(cs) = char_servers.get_mut(server_id_req as usize) {
                cs.name = server_name.clone();
                cs.ip = server_ip;
                cs.port = server_port;
                cs.server_type = server_type;
                cs.new_display = new_display;
                cs.users = 0;
                cs.valid = true;
            }

            session.server_id = server_id_req as usize;
            session.name = server_name.clone();
            session.ip = server_ip;
            session.port = server_port;
            session.server_type = server_type;
            session.new_display = new_display;
            session.authenticated = true;

            // Update CharServerSession authenticated state
            let mut char_sessions = self.shared_state.char_sessions.write();
            if let Some(cs) = char_sessions.get_mut(server_id_req as usize) {
                cs.authenticated = true;
            }

            // Send ConnectAck (0x2711) with result 0 (success)
            let mut buf = BytesMut::new();
            buf.put_u16_le(0x2711);
            buf.put_u16_le(3);
            buf.put_u8(0); // success
            responses.push(buf.freeze().to_vec());

            info!("Char server '{}' connected successfully", server_name.clone());
        } else {
            // Failed
            let mut buf = BytesMut::new();
            buf.put_u16_le(0x2711);
            buf.put_u16_le(3);
            buf.put_u8(3); // authentication failed
            responses.push(buf.freeze().to_vec());

            warn!("Char server '{}' connection REFUSED", server_name);
        }

        Ok(responses)
    }

    /// Authenticate char server account
    async fn authenticate_char_server(
        &self,
        session: &mut crate::loginclif::LoginClientSession,
    ) -> Result<bool, LoginCharError> {
        // Load account
        let account = match self.account_repo.load_str(&session.userid).await {
            Ok(acc) => acc,
            Err(_) => return Ok(false),
        };

        // Check password
        let password_ok = if session.passwdenc == 1 {
            verify_md5_hex(&account.user_pass, &session.passwd)
        } else {
            if self.config.use_md5_passwords {
                verify_md5_hex(&account.user_pass, &hex::encode(md5_digest(session.passwd.as_bytes())))
            } else {
                account.user_pass == session.passwd
            }
        };

        if !password_ok {
            return Ok(false);
        }

        // Must be server account (sex = 'S')
        if account.sex != "S" {
            return Ok(false);
        }

        // Check account_id is valid server index
        let server_count = self.shared_state.char_sessions.read().len();
        if account.account_id >= server_count.try_into().unwrap_or(0) {
            return Ok(false);
        }

        // Check if slot is free
        let char_servers = self.shared_state.char_sessions.read();
        Ok(!char_servers[account.account_id as usize].authenticated)
    }

    /// Handle 0x2712: Char server requests auth for account
    async fn handle_req_auth(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        // Structure: account_id (4B), login_id1 (4B), login_id2 (4B), sex (1B), ip (4B), request_id (4B)
        if packet.len() < 2 + 21 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let login_id1 = cursor.get_u32_le();
        let login_id2 = cursor.get_u32_le();
        let sex = cursor.get_u8();
        cursor.advance(4); // skip ip (not used in verification)
        let request_id = cursor.get_u32_le();

        debug!(
            "Char server requests auth for account_id={}, login_id1={}, login_id2={}",
            account_id, login_id1, login_id2
        );

        // Find auth node
        let auth_db = self.shared_state.auth_db.read();
        let node = auth_db.get(&account_id).cloned();
        drop(auth_db);

        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2713); // AuthReqAck
        buf.put_u16_le(21); // Length
        buf.put_u32_le(account_id);
        buf.put_u32_le(login_id1);
        buf.put_u32_le(login_id2);
        buf.put_u8(sex);

        if let Some(node) = node {
            if node.login_id1 == login_id1 && node.login_id2 == login_id2 && node.sex == sex_num2str(sex) {
                // Auth success
                buf.put_u8(0); // result: ok
                buf.put_u32_le(request_id);
                buf.put_u8(node.clienttype as u8);

                // Remove auth node (single use)
                self.shared_state.auth_db.write().remove(&account_id);
            } else {
                // Auth failed - mismatch
                buf.put_u8(1); // result: failed
                buf.put_u32_le(request_id);
                buf.put_u8(0);
            }
        } else {
            // Auth node not found
            buf.put_u8(1); // result: failed
            buf.put_u32_le(request_id);
            buf.put_u8(0);
        }

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle 0x2714: Char server sends user count
    async fn handle_ack_user_count(
        &self,
        server_id: usize,
        session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let users = cursor.get_u32_le();

        let mut char_servers = self.shared_state.char_servers.write();
        if let Some(cs) = char_servers.get_mut(server_id) {
            if cs.users != users {
                info!("Char server '{}' user count updated: {}", cs.name, users);
                cs.users = users;
            }
        }
        session.users = users;

        Ok(vec![])
    }

    /// Handle 0x2716: Char server requests account data
    async fn handle_req_acc_data(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        info!("Char server {} requests account data for aid={}", server_id, account_id);

        // Send account data (0x2717)
        let packet_data = self.build_acc_data_packet(account_id).await?;
        Ok(vec![packet_data])
    }

    /// Build account data packet (0x2717)
    async fn build_acc_data_packet(&self, account_id: u32) -> Result<Vec<u8>, LoginCharError> {
        let account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => return Err(LoginCharError::AccountNotFound(account_id)),
        };

        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2717); // AccData
        buf.put_u16_le(75); // Fixed length

        buf.put_u32_le(account_id);
        buf.put_slice(account.email.as_bytes());
        buf.put_u8(0); // null terminator
                       // Pad to 40 bytes
        let email_len = account.email.len().min(39);
        let email_padding = 40 - email_len - 1;
        for _ in 0..email_padding {
            buf.put_u8(0);
        }

        buf.put_u32_le(account.expiration_time);
        buf.put_u8(account.group_id as u8);

        // Char slots
        let char_slots = if account.character_slots > 0 {
            account.character_slots
        } else {
            self.config.chars_per_account
        };
        buf.put_u8(char_slots);

        buf.put_slice(
            account
                .lastlogin
                .as_ref()
                .map(|dt| dt.format("%Y%m%d").to_string())
                .unwrap_or_default()
                .as_bytes(),
        );
        buf.put_u8(0); // null terminator
                       // Pad to 11 bytes
        let birthdate_len = account
            .lastlogin
            .as_ref()
            .map(|dt| dt.format("%Y%m%d").to_string())
            .unwrap_or_default()
            .len()
            .min(10);
        let birthdate_padding = 11 - birthdate_len - 1;
        for _ in 0..birthdate_padding {
            buf.put_u8(0);
        }

        buf.put_slice(account.pincode.as_bytes());
        buf.put_u8(0); // null terminator

        buf.put_u32_le(account.pincode_change);

        // VIP info
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginCharError::InvalidData(e.to_string()))?
            .as_secs();
        let is_vip = i64::from(account.vip_time) > 0 && i64::from(account.vip_time) <= now.cast_signed();
        let vip_slots = if is_vip { self.config.vip_sys.char_increase } else { 0 };
        let _char_vip = if is_vip { 1 } else { 0 };
        let max_billing = 0; // MAX_CHAR_BILLING

        buf.put_u8(if is_vip { 1 } else { 0 });
        buf.put_u8(vip_slots);
        buf.put_u8(max_billing);

        Ok(buf.freeze().to_vec())
    }

    /// Handle 0x2719: KeepAlive from char server
    async fn handle_keep_alive(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        _packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        // Just respond with 0x2718 (same packet)
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2718);
        buf.put_u16_le(2);
        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle 0x2720: Char server requests account info
    async fn handle_acc_info(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 18 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let map_fd = cursor.get_u32_le();
        let u_fd = cursor.get_u32_le();
        let u_aid = cursor.get_u32_le();
        let account_id = cursor.get_u32_le();

        let account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                // Send failure response
                let mut buf = BytesMut::new();
                buf.put_u16_le(0x2721);
                buf.put_u16_le(19);
                buf.put_u32_le(map_fd);
                buf.put_u32_le(u_fd);
                buf.put_u32_le(u_aid);
                buf.put_u32_le(account_id);
                buf.put_u8(0); // failed
                return Ok(vec![buf.freeze().to_vec()]);
            }
        };

        // Build success response (0x2721)
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2721);
        let len_pos = buf.len();
        buf.put_u16_le(0); // Length placeholder, filled below

        buf.put_u32_le(map_fd);
        buf.put_u32_le(u_fd);
        buf.put_u32_le(u_aid);
        buf.put_u32_le(account_id);
        buf.put_u8(1); // success
        buf.put_u32_le(account.group_id.cast_unsigned().into());
        buf.put_u32_le(account.logincount);
        buf.put_u32_le(account.state);
        buf.put_slice(account.email.as_bytes());
        buf.put_u8(0);
        // Pad email to 40 bytes
        let email_len = account.email.len().min(39);
        let email_padding = 40 - email_len - 1;
        for _ in 0..email_padding {
            buf.put_u8(0);
        }
        buf.put_slice(account.last_ip.as_bytes());
        buf.put_u8(0);
        // Pad last_ip to 16 bytes
        let last_ip_len = account.last_ip.len().min(15);
        let last_ip_padding = 16 - last_ip_len - 1;
        for _ in 0..last_ip_padding {
            buf.put_u8(0);
        }
        let lastlogin_str = account
            .lastlogin
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        buf.put_slice(lastlogin_str.as_bytes());
        buf.put_u8(0);
        // Pad lastlogin to 24 bytes
        let lastlogin_len = lastlogin_str.len().min(23);
        let lastlogin_padding = 24 - lastlogin_len - 1;
        for _ in 0..lastlogin_padding {
            buf.put_u8(0);
        }
        buf.put_slice(
            account
                .lastlogin
                .as_ref()
                .map(|dt| dt.format("%Y%m%d").to_string())
                .unwrap_or_default()
                .as_bytes(),
        );
        buf.put_u8(0);
        // Pad birthdate to 11 bytes
        let birthdate_len = account
            .lastlogin
            .as_ref()
            .map(|dt| dt.format("%Y%m%d").to_string())
            .unwrap_or_default()
            .len()
            .min(10);
        let birthdate_padding = 11 - birthdate_len - 1;
        for _ in 0..birthdate_padding {
            buf.put_u8(0);
        }
        buf.put_slice(account.userid.as_bytes());
        buf.put_u8(0);
        // Pad userid to 24 bytes
        let userid_len = account.userid.len().min(23);
        let userid_padding = 24 - userid_len - 1;
        for _ in 0..userid_padding {
            buf.put_u8(0);
        }

        let total_len = u16::try_from(buf.len()).map_err(|e| LoginCharError::InvalidData(e.to_string()))?;
        let end_pos = len_pos
            .checked_add(2)
            .ok_or_else(|| LoginCharError::InvalidData("length position overflow".into()))?;
        buf.get_mut(len_pos..end_pos)
            .ok_or_else(|| LoginCharError::InvalidData("length position out of bounds".into()))?
            .copy_from_slice(&total_len.to_le_bytes());

        Ok(vec![buf.freeze().to_vec()])
    }

    /// Handle 0x2722: Char server requests email change
    async fn handle_req_change_mail(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 86 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let actual_email = String::from_utf8_lossy(&cursor.chunk()[..40])
            .trim_end_matches('\0')
            .to_string();
        cursor.advance(40);
        let new_email = String::from_utf8_lossy(&cursor.chunk()[..40])
            .trim_end_matches('\0')
            .to_string();

        info!(
            "Char server {} requests email change for aid={}: {} -> {}",
            server_id, account_id, actual_email, new_email
        );

        // Validate emails
        if !is_valid_email(&actual_email) {
            warn!("Invalid actual email: {}", actual_email);
            return Ok(vec![]);
        }
        if !is_valid_email(&new_email) {
            warn!("Invalid new email: {}", new_email);
            return Ok(vec![]);
        }
        if new_email.eq_ignore_ascii_case("a@a.com") {
            warn!("Default email not allowed: {}", new_email);
            return Ok(vec![]);
        }

        // Load account
        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                warn!("Account not found for email change: {}", account_id);
                return Ok(vec![]);
            }
        };

        // Check actual email matches
        if !account.email.eq_ignore_ascii_case(&actual_email) {
            warn!(
                "Actual email mismatch for aid={}: stored={}, provided={}",
                account_id, account.email, actual_email
            );
            return Ok(vec![]);
        }

        // Update and save
        account.email = new_email;
        self.account_repo.save(&account, false).await.ok();

        info!(
            "Email changed for aid={}: {} -> {}",
            account_id, actual_email, account.email
        );
        Ok(vec![])
    }

    /// Handle 0x2724: Char server requests account state update
    async fn handle_req_upd_acc_state(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 10 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let state = cursor.get_u32_le();

        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                warn!(
                    "Char server {}: account state change failed - account {} not found",
                    server_id, account_id
                );
                return Ok(vec![]);
            }
        };

        if account.state.cast_signed() == state.cast_signed() {
            warn!(
                "Char server {}: account {} state already {}",
                server_id, account_id, state
            );
            return Ok(vec![]);
        }

        info!(
            "Char server {}: account {} state change: {} -> {}",
            server_id, account_id, account.state, state
        );

        account.state = state;
        self.account_repo.save(&account, false).await.ok();

        // Broadcast to other char servers if not normal state
        if state != 0 {
            self.broadcast_acc_ban_notification(account_id, 0, state).await.ok();
        }

        Ok(vec![])
    }

    /// Handle 0x2725: Char server requests account ban
    async fn handle_req_ban_acc(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 10 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let timediff = cursor.get_i32_le(); // Can be negative?

        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                warn!(
                    "Char server {}: ban request failed - account {} not found",
                    server_id, account_id
                );
                return Ok(vec![]);
            }
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginCharError::InvalidData(e.to_string()))?
            .as_secs();
        let mut timestamp = if account.unban_time == 0 || i64::from(account.unban_time) < now.cast_signed() {
            now.cast_signed() // new ban
        } else {
            i64::from(account.unban_time) // extend existing ban
        };

        timestamp = timestamp.saturating_add(timediff as i64);

        if timestamp == 0 || timestamp <= now.cast_signed() {
            warn!(
                "Char server {}: invalid ban timestamp for account {}",
                server_id, account_id
            );
            return Ok(vec![]);
        }

        info!(
            "Char server {}: account {} banned until {}",
            server_id, account_id, timestamp
        );

        account.unban_time = timestamp.try_into().unwrap_or(0);
        self.account_repo.save(&account, false).await.ok();

        // Broadcast ban notification (0x2731)
        self.broadcast_acc_ban_notification(account_id, 1, timestamp.try_into().unwrap_or(0))
            .await
            .ok();

        Ok(vec![])
    }

    /// Handle 0x2727: Char server requests sex change
    async fn handle_req_chg_sex(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                warn!(
                    "Char server {}: sex change failed - account {} not found",
                    server_id, account_id
                );
                return Ok(vec![]);
            }
        };

        if account.sex == "S" {
            warn!(
                "Char server {}: cannot change sex of server account {}",
                server_id, account_id
            );
            return Ok(vec![]);
        }

        let new_sex = if account.sex == "M" { "F" } else { "M" };
        info!(
            "Char server {}: account {} sex change: {} -> {}",
            server_id, account_id, account.sex, new_sex
        );

        account.sex = new_sex.to_string();
        self.account_repo.save(&account, false).await.ok();

        // Broadcast sex change (0x2723)
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2723);
        buf.put_u16_le(7);
        buf.put_u32_le(account_id);
        buf.put_u8(new_sex.as_bytes()[0]);
        self.broadcast_to_char_servers(buf.freeze().to_vec()).await.ok();

        Ok(vec![])
    }

    /// Handle 0x2728: Char server sends global account reg update
    async fn handle_upd_global_accreg(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 4 {
            return Err(LoginCharError::PacketTooShort);
        }

        let total_len = u16::from_le_bytes([packet[2], packet[3]]);
        if packet.len() < 2 + total_len as usize {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[4..]);
        let account_id = cursor.get_u32_le();

        info!(
            "Char server {} sends global accreg update for aid={}",
            server_id, account_id
        );

        // Parse and save global regs
        self.account_reg2
            .receive_global_regs_packet(account_id, &packet[2..])
            .await
            .ok();

        Ok(vec![])
    }

    /// Handle 0x272A: Char server requests account unban
    async fn handle_req_unban_acc(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => {
                warn!(
                    "Char server {}: unban failed - account {} not found",
                    server_id, account_id
                );
                return Ok(vec![]);
            }
        };

        if account.unban_time == 0 {
            warn!(
                "Char server {}: unban failed - account {} not banned",
                server_id, account_id
            );
            return Ok(vec![]);
        }

        info!("Char server {}: account {} unbanned", server_id, account_id);

        account.unban_time = 0;
        self.account_repo.save(&account, false).await.ok();

        // Broadcast unban (0x2731 with type 0)
        self.broadcast_acc_ban_notification(account_id, 0, 0).await.ok();

        Ok(vec![])
    }

    /// Handle 0x272B: Char server sets account online
    async fn handle_set_acc_online(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        self.add_online_user(server_id.cast_signed().try_into().unwrap_or(0), account_id)
            .await;

        Ok(vec![])
    }

    /// Handle 0x272C: Char server sets account offline
    async fn handle_set_acc_offline(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        self.remove_online_user(account_id).await;

        Ok(vec![])
    }

    /// Handle 0x272D: Char server sends online account list
    async fn handle_upd_online_db(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 4 {
            return Err(LoginCharError::PacketTooShort);
        }

        let total_len = u16::from_le_bytes([packet[2], packet[3]]);
        if packet.len() < 2 + total_len as usize {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[4..]);
        let user_count = cursor.get_u16_le();

        // Set all chars from this char server offline first
        self.set_offline_for_char_server(server_id).await;

        for _ in 0..user_count {
            if cursor.remaining() < 4 {
                break;
            }
            let account_id = cursor.get_u32_le();
            self.add_online_user(server_id.cast_signed().try_into().unwrap_or(0), account_id)
                .await;
        }

        info!("Char server {} updated online db: {} accounts", server_id, user_count);
        Ok(vec![])
    }

    /// Handle 0x272E: Char server requests global reg for specific char
    async fn handle_req_global_accreg(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 10 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let _char_id = cursor.get_u32_le(); // Not used in current implementation

        info!(
            "Char server {} requests global accreg for aid={}",
            server_id, account_id
        );

        let packet_data = self.account_reg2.request_global_regs_for_char(account_id, 0).await?;
        Ok(vec![packet_data])
    }

    /// Handle 0x2736: Char server updates its IP
    async fn handle_upd_char_ip(
        &self,
        server_id: usize,
        session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let new_ip = cursor.get_u32_le();

        info!(
            "Char server {} updated IP: {} -> {}",
            server_id,
            Ipv4Addr::from(session.ip),
            Ipv4Addr::from(new_ip)
        );

        session.ip = new_ip;
        let mut char_servers = self.shared_state.char_servers.write();
        if let Some(cs) = char_servers.get_mut(server_id) {
            cs.ip = new_ip;
        }

        Ok(vec![])
    }

    /// Handle 0x2737: Char server requests all accounts offline
    async fn handle_set_all_offline(
        &self,
        server_id: usize,
        _session: &mut CharServerSession,
        _packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        info!("Char server {} requests all accounts offline", server_id);
        self.set_offline_for_char_server(server_id).await;
        Ok(vec![])
    }

    /// Handle 0x2738: Char server updates pincode
    async fn handle_upd_pincode(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        // Structure: account_id (4B), pincode (5B)
        if packet.len() < 2 + 4 + 5 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let pincode = String::from_utf8_lossy(&cursor.chunk()[..5])
            .trim_end_matches('\0')
            .to_string();

        let mut account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => return Ok(vec![]),
        };

        account.pincode = pincode;
        account.pincode_change = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginCharError::InvalidData(e.to_string()))?
            .as_secs() as u32;
        self.account_repo.save(&account, false).await.ok();

        Ok(vec![])
    }

    /// Handle 0x2739: Char server reports pincode auth fail
    async fn handle_pincode_auth_fail(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 6 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();

        if let Ok(account) = self.account_repo.load_num(account_id).await {
            let client_ip = account.last_ip.parse::<u32>().unwrap_or(0);
            self.login_log
                .log(Ipv4Addr::from(client_ip), &account.userid, 0, "PIN Code check failed")
                .await
                .ok();
        }

        self.remove_online_user(account_id).await;

        Ok(vec![])
    }

    /// Handle 0x2742: Char server requests VIP data
    async fn handle_req_vip_data(
        &self,
        _server_id: usize,
        _session: &mut CharServerSession,
        packet: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        if packet.len() < 2 + 15 {
            return Err(LoginCharError::PacketTooShort);
        }

        let mut cursor = std::io::Cursor::new(&packet[2..]);
        let account_id = cursor.get_u32_le();
        let flag = cursor.get_u8();
        let timediff = cursor.get_i32_le();
        let map_fd = cursor.get_u32_le();

        let account = match self.account_repo.load_num(account_id).await {
            Ok(acc) => acc,
            Err(_) => return Ok(vec![]),
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| LoginCharError::InvalidData(e.to_string()))?
            .as_secs();
        let mut vip_time = account.vip_time;
        let mut is_vip = false;

        // Don't change group if it's higher than VIP group
        if account.group_id > self.config.vip_sys.group as i8 {
            // Send VIP pack with flag 0x2 | (flag&0x8 ? 0x4 : 0)
            return self
                .send_vip_pack(&account, 0x2 | (if flag & 0x8 != 0 { 0x4 } else { 0 }), map_fd)
                .await;
        }

        if flag & 0x2 != 0 {
            if vip_time == 0 {
                vip_time = now as u32;
            }
            vip_time = vip_time.saturating_add(timediff.cast_unsigned());
        }

        if i64::from(vip_time) > now as i64 {
            if account.group_id != self.config.vip_sys.group as i8 {
                // Update to VIP
                let mut updated_account = account.clone();
                updated_account.old_group = account.group_id as i8;
                if updated_account.character_slots == 0 {
                    updated_account.character_slots = self.config.chars_per_account;
                }
                updated_account.character_slots += self.config.vip_sys.char_increase;
                updated_account.group_id = self.config.vip_sys.group as i8;
                self.account_repo.save(&updated_account, false).await.ok();

                // Enable VIP monitoring
                self.account_repo
                    .enable_monitor_vip(account_id, vip_time.into())
                    .await
                    .ok();
                is_vip = true;
            }
        } else {
            // VIP expired or removed
            if account.group_id == self.config.vip_sys.group as i8 {
                let mut updated_account = account.clone();
                updated_account.group_id = account.old_group as i8;
                if updated_account.character_slots == 0 {
                    updated_account.character_slots = self.config.chars_per_account;
                } else {
                    updated_account.character_slots = updated_account
                        .character_slots
                        .saturating_sub(self.config.vip_sys.char_increase);
                }
                updated_account.old_group = 0;
                self.account_repo.save(&updated_account, false).await.ok();

                // Disable VIP monitoring
                self.account_repo.disable_monitor_vip(account_id).await.ok();
            }
        }

        // Send VIP data
        self.send_vip_pack(
            &account,
            (if is_vip { 0x1 } else { 0 }) | (if flag & 0x8 != 0 { 0x4 } else { 0 }),
            map_fd,
        )
        .await
    }

    /// Send VIP pack (0x2743)
    async fn send_vip_pack(
        &self,
        account: &crate::account::Account,
        flag: u8,
        map_fd: u32,
    ) -> Result<Vec<Vec<u8>>, LoginCharError> {
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2743); // VipPack
        buf.put_u16_le(19); // Fixed length
        buf.put_u32_le(account.account_id);
        buf.put_u32_le(account.vip_time);
        buf.put_u8(flag);
        buf.put_u32_le(account.group_id.cast_unsigned().into());
        buf.put_u32_le(map_fd);

        // Also send updated account data
        let acc_data = self.build_acc_data_packet(account.account_id).await?;

        Ok(vec![buf.freeze().to_vec(), acc_data])
    }

    /// Broadcast account ban/state change notification (0x2731)
    async fn broadcast_acc_ban_notification(
        &self,
        account_id: u32,
        ban_type: u8, // 0: state change, 1: ban
        timestamp: u32,
    ) -> Result<(), LoginCharError> {
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2731);
        buf.put_u16_le(11);
        buf.put_u32_le(account_id);
        buf.put_u8(ban_type);
        buf.put_u32_le(timestamp);

        self.broadcast_to_char_servers(buf.freeze().to_vec()).await
    }

    /// Broadcast packet to all authenticated char servers
    async fn broadcast_to_char_servers(&self, packet: Vec<u8>) -> Result<(), LoginCharError> {
        let char_servers = self.shared_state.char_servers.read();
        for cs in char_servers.iter().filter(|s| s.valid) {
            // In real implementation, this would write to the char server's socket
            debug!("Broadcasting to char server {}: {} bytes", cs.name, packet.len());
        }
        Ok(())
    }

    /// Add online user
    async fn add_online_user(&self, char_server: i32, account_id: u32) {
        let mut online_db = self.shared_state.online_db.write();
        online_db.insert(
            account_id,
            OnlineLoginData {
                account_id,
                char_server,
                waiting_disconnect: None,
            },
        );
    }

    /// Remove online user
    async fn remove_online_user(&self, account_id: u32) {
        self.shared_state.online_db.write().remove(&account_id);
    }

    /// Set all accounts from a char server offline
    async fn set_offline_for_char_server(&self, server_id: usize) {
        let mut online_db = self.shared_state.online_db.write();
        let sid: i32 = server_id.cast_signed().try_into().unwrap_or(0);
        online_db.retain(|_, v| v.char_server != sid);
    }

    /// Sync IP addresses (timer function)
    pub async fn sync_ip_addresses(&self) {
        info!("IP Sync in progress...");
        let mut buf = BytesMut::new();
        buf.put_u16_le(0x2735); // UpdIp
        buf.put_u16_le(2);
        let packet = buf.freeze().to_vec();
        self.broadcast_to_char_servers(packet).await.ok();
    }
}

/// Validate email format
fn is_valid_email(email: &str) -> bool {
    if !email.contains('@') || !email.contains('.') || email.len() < 5 {
        return false;
    }
    let Some(at_pos) = email.find('@') else { return false };
    let Some(dot_pos) = email.rfind('.') else { return false };
    if at_pos == 0 || dot_pos <= at_pos + 1 || dot_pos >= email.len() - 1 {
        return false;
    }
    // Check that local part (before @) doesn't equal domain name (between @ and last .)
    // This is a specific rAthena requirement to prevent self-referential emails
    let local_part = &email[..at_pos];
    let domain_part = &email[at_pos + 1..dot_pos];
    local_part != domain_part
}

/// Convert sex number to char
fn sex_num2str(num: u8) -> char {
    match num {
        0 => 'M',
        1 => 'F',
        2 => 'S',
        _ => 'S',
    }
}

/// LoginChar errors
#[derive(Debug, thiserror::Error)]
pub enum LoginCharError {
    #[error("Packet too short")]
    PacketTooShort,
    #[error("Unknown packet: 0x{:04X}", .0)]
    UnknownPacket(u16),
    #[error("Account not found: {}", .0)]
    AccountNotFound(u32),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Account repository error: {0}")]
    AccountRepo(#[from] crate::account::AccountRepoError),
    #[error("Login log error: {0}")]
    LoginLog(#[from] crate::loginlog::LoginLogError),
    #[error("IP ban error: {0}")]
    IpBan(#[from] crate::ipban::IpBanError),
    #[error("Invalid data: {0}")]
    InvalidData(String),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_email() {
        assert!(is_valid_email("test@example.com"));
        assert!(is_valid_email("a@b.co"));
        assert!(!is_valid_email("invalid"));
        assert!(!is_valid_email("@example.com"));
        assert!(!is_valid_email("test@"));
        assert!(!is_valid_email("a@a.com"));
    }

    #[test]
    fn test_sex_num2str() {
        assert_eq!(sex_num2str(0), 'M');
        assert_eq!(sex_num2str(1), 'F');
        assert_eq!(sex_num2str(2), 'S');
        assert_eq!(sex_num2str(255), 'S');
    }
}
