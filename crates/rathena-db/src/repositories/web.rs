//! Web panel repository for admin panel / control panel tables.

use crate::error::{DbError, DbResult};
use crate::pool::ResilientPool;
use chrono::NaiveDateTime;
use sqlx::{query, query_as};

/// Web user entity matching the `web_users` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebUser {
    pub id: u32,
    pub username: String,
    pub password_hash: String,
    pub email: String,
    pub level: u8,
    pub last_login: Option<NaiveDateTime>,
    pub last_ip: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub is_active: u8,
}

/// Web session entity matching the `web_sessions` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebSession {
    pub id: String,
    pub user_id: u32,
    pub ip: String,
    pub user_agent: String,
    pub created_at: NaiveDateTime,
    pub expires_at: NaiveDateTime,
}

/// Web API key entity matching the `web_api_keys` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebApiKey {
    pub id: u32,
    pub user_id: u32,
    pub key_hash: String,
    pub name: String,
    pub permissions: serde_json::Value,
    pub last_used: Option<NaiveDateTime>,
    pub expires_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub is_active: u8,
}

/// Web audit log entity matching the `web_audit_log` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebAuditLog {
    pub id: u64,
    pub user_id: u32,
    pub action: String,
    pub resource: String,
    pub resource_id: String,
    pub ip: String,
    pub details: Option<serde_json::Value>,
    pub created_at: NaiveDateTime,
}

/// Web server config entity matching the `web_server_config` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebServerConfig {
    pub id: u32,
    pub server_type: String, // 'login', 'char', 'map'
    pub server_name: String,
    pub config_key: String,
    pub config_value: String,
    pub is_encrypted: u8,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Web announcement entity matching the `web_announcements` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebAnnouncement {
    pub id: u32,
    pub title: String,
    pub message: String,
    pub type_: String, // 'info', 'warning', 'danger', 'success'
    pub start_at: NaiveDateTime,
    pub end_at: Option<NaiveDateTime>,
    pub is_active: u8,
    pub created_by: u32,
    pub created_at: NaiveDateTime,
}

/// Web ban log entity matching the `web_ban_log` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebBanLog {
    pub id: u64,
    pub account_id: u32,
    pub char_id: Option<u64>,
    pub ip: Option<String>,
    pub mac: Option<String>,
    pub type_: String, // 'account', 'character', 'ip', 'mac'
    pub reason: String,
    pub banned_by: u32,
    pub banned_at: NaiveDateTime,
    pub unban_at: Option<NaiveDateTime>,
    pub unbanned_by: Option<u32>,
    pub is_active: u8,
}

/// Web item DB entity matching the `web_item_db` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebItemDb {
    pub id: u32,
    pub nameid: u32,
    pub name_english: String,
    pub name_japanese: String,
    pub type_: u8,
    pub price_buy: u32,
    pub price_sell: u32,
    pub weight: u32,
    pub attack: u16,
    pub defense: u16,
    pub range: u8,
    pub slots: u8,
    pub job: u32,
    pub upper: u8,
    pub gender: u8,
    pub loc: u16,
    pub weapon_lv: u8,
    pub equip_lv: u8,
    pub refineable: u8,
    pub view: u32,
    pub script: String,
    pub equip_script: String,
    pub unequip_script: String,
    pub is_stackable: u8,
    pub is_tradable: u8,
    pub is_droppable: u8,
    pub is_npc_buy: u8,
    pub is_npc_sell: u8,
    pub is_cartable: u8,
    pub is_storable: u8,
    pub is_guild_storable: u8,
    pub is_mailable: u8,
    pub is_auctionable: u8,
    pub delay: u32,
    pub trade_restrict: u8,
    pub nouse: u8,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub updated_by: u32,
}

/// Web mob DB entity matching the `web_mob_db` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebMobDb {
    pub id: u32,
    pub mob_id: u32,
    pub name: String,
    pub sprite: String,
    pub lv: u16,
    pub hp: u32,
    pub sp: u32,
    pub exp: u32,
    pub job_exp: u32,
    pub attack: u16,
    pub attack2: u16,
    pub defense: u16,
    pub mdef: u16,
    pub str: u16,
    pub agi: u16,
    pub vit: u16,
    pub int: u16,
    pub dex: u16,
    pub luk: u16,
    pub range: u8,
    pub size: u8,
    pub race: u8,
    pub element: u8,
    pub mode: u32,
    pub speed: u16,
    pub adelay: u32,
    pub amotion: u32,
    pub dmotion: u32,
    pub mexp: u32,
    pub drop_item: serde_json::Value,
    pub mvpdrops: serde_json::Value,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub updated_by: u32,
}

/// Web skill DB entity matching the `web_skill_db` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebSkillDb {
    pub id: u32,
    pub skill_id: u32,
    pub name: String,
    pub description: String,
    pub max_lv: u8,
    pub range: u16,
    pub hit: u16,
    pub inf: u8,
    pub element: u8,
    pub splash: serde_json::Value,
    pub req: serde_json::Value,
    pub state: u8,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub updated_by: u32,
}

/// Web tool access entity matching the `web_tool_access` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebToolAccess {
    pub id: u32,
    pub user_id: u32,
    pub tool_name: String,
    pub can_read: u8,
    pub can_write: u8,
    pub can_delete: u8,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Web notification entity matching the `web_notifications` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebNotification {
    pub id: u64,
    pub user_id: u32,
    pub type_: String,
    pub title: String,
    pub message: String,
    pub data: Option<serde_json::Value>,
    pub is_read: u8,
    pub created_at: NaiveDateTime,
}

/// Web dashboard widget entity matching the `web_dashboard_widgets` table.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WebDashboardWidget {
    pub id: u32,
    pub user_id: u32,
    pub widget_type: String,
    pub position_x: u16,
    pub position_y: u16,
    pub width: u16,
    pub height: u16,
    pub config: serde_json::Value,
    pub is_visible: u8,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Web repository using ResilientPool.
#[derive(Debug, Clone)]
pub struct WebRepository {
    pool: ResilientPool,
}

impl WebRepository {
    /// Creates a new `WebRepository`.
    pub fn new(pool: ResilientPool) -> Self {
        Self { pool }
    }

    /// Returns the inner pool reference.
    pub fn pool(&self) -> &ResilientPool {
        &self.pool
    }

    // ==================== Web Users ====================

    /// Inserts a new web user.
    pub async fn insert_user(&self, user: &WebUser) -> DbResult<u32> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_users` (`username`, `password_hash`, `email`, `level`, `last_login`, `last_ip`, `created_at`, `updated_at`, `is_active`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                user.username,
                user.password_hash,
                user.email,
                user.level as i64,
                user.last_login,
                user.last_ip,
                user.created_at,
                user.updated_at,
                user.is_active as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.last_insert_id())
    }

    /// Finds a web user by ID.
    pub async fn find_user_by_id(&self, id: u32) -> DbResult<Option<WebUser>> {
        let user = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebUser,
                "SELECT `id`, `username`, `password_hash`, `email`, `level`, `last_login`, `last_ip`, `created_at`, `updated_at`, `is_active` FROM `web_users` WHERE `id` = ?",
                id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(user)
    }

    /// Finds a web user by username.
    pub async fn find_user_by_username(&self, username: &str) -> DbResult<Option<WebUser>> {
        let user = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebUser,
                "SELECT `id`, `username`, `password_hash`, `email`, `level`, `last_login`, `last_ip`, `created_at`, `updated_at`, `is_active` FROM `web_users` WHERE `username` = ?",
                username
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(user)
    }

    /// Finds a web user by email.
    pub async fn find_user_by_email(&self, email: &str) -> DbResult<Option<WebUser>> {
        let user = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebUser,
                "SELECT `id`, `username`, `password_hash`, `email`, `level`, `last_login`, `last_ip`, `created_at`, `updated_at`, `is_active` FROM `web_users` WHERE `email` = ?",
                email
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(user)
    }

    /// Updates a web user's password hash.
    pub async fn update_user_password(&self, id: u32, password_hash: &str) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `web_users` SET `password_hash` = ?, `updated_at` = ? WHERE `id` = ?",
                    password_hash,
                    chrono::Utc::now().naive_utc(),
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates a web user's last login.
    pub async fn update_user_last_login(&self, id: u32, ip: &str) -> DbResult<bool> {
        let now = chrono::Utc::now().naive_utc();
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `web_users` SET `last_login` = ?, `last_ip` = ? WHERE `id` = ?",
                    now,
                    ip,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Updates a web user's active status.
    pub async fn update_user_active(&self, id: u32, is_active: u8) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `web_users` SET `is_active` = ?, `updated_at` = ? WHERE `id` = ?",
                    is_active as i64,
                    chrono::Utc::now().naive_utc(),
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Lists web users with pagination.
    pub async fn list_users(&self, limit: u32, offset: u32) -> DbResult<Vec<WebUser>> {
        let users = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebUser,
                "SELECT `id`, `username`, `password_hash`, `email`, `level`, `last_login`, `last_ip`, `created_at`, `updated_at`, `is_active` FROM `web_users` ORDER BY `id` DESC LIMIT ? OFFSET ?",
                limit as i64,
                offset as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(users)
    }

    // ==================== Web Sessions ====================

    /// Inserts a new web session.
    pub async fn insert_session(&self, session: &WebSession) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                "INSERT INTO `web_sessions` (`id`, `user_id`, `ip`, `user_agent`, `created_at`, `expires_at`) VALUES (?, ?, ?, ?, ?, ?)",
                session.id,
                session.user_id as i64,
                session.ip,
                session.user_agent,
                session.created_at,
                session.expires_at
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Finds a session by ID.
    pub async fn find_session(&self, id: &str) -> DbResult<Option<WebSession>> {
        let session = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebSession,
                "SELECT `id`, `user_id`, `ip`, `user_agent`, `created_at`, `expires_at` FROM `web_sessions` WHERE `id` = ?",
                id
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(session)
    }

    /// Deletes a session.
    pub async fn delete_session(&self, id: &str) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `web_sessions` WHERE `id` = ?", id)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes expired sessions.
    pub async fn delete_expired_sessions(&self) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "DELETE FROM `web_sessions` WHERE `expires_at` < ?",
                    chrono::Utc::now().naive_utc()
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    /// Deletes all sessions for a user.
    pub async fn delete_user_sessions(&self, user_id: u32) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `web_sessions` WHERE `user_id` = ?", user_id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected())
    }

    // ==================== Web API Keys ====================

    /// Inserts a new API key.
    pub async fn insert_api_key(&self, api_key: &WebApiKey) -> DbResult<u32> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_api_keys` (`user_id`, `key_hash`, `name`, `permissions`, `last_used`, `expires_at`, `created_at`, `is_active`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                api_key.user_id as i64,
                api_key.key_hash,
                api_key.name,
                api_key.permissions,
                api_key.last_used,
                api_key.expires_at,
                api_key.created_at,
                api_key.is_active as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.last_insert_id())
    }

    /// Finds an API key by ID.
    pub async fn find_api_key(&self, id: u32) -> DbResult<Option<WebApiKey>> {
        let api_key = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebApiKey,
                "SELECT `id`, `user_id`, `key_hash`, `name`, `permissions`, `last_used`, `expires_at`, `created_at`, `is_active` FROM `web_api_keys` WHERE `id` = ?",
                id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(api_key)
    }

    /// Finds API keys by user ID.
    pub async fn find_api_keys_by_user(&self, user_id: u32) -> DbResult<Vec<WebApiKey>> {
        let api_keys = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebApiKey,
                "SELECT `id`, `user_id`, `key_hash`, `name`, `permissions`, `last_used`, `expires_at`, `created_at`, `is_active` FROM `web_api_keys` WHERE `user_id` = ?",
                user_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(api_keys)
    }

    /// Updates API key last used timestamp.
    pub async fn update_api_key_last_used(&self, id: u32) -> DbResult<bool> {
        let now = chrono::Utc::now().naive_utc();
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    "UPDATE `web_api_keys` SET `last_used` = ? WHERE `id` = ?",
                    now,
                    id as i64
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Deletes an API key.
    pub async fn delete_api_key(&self, id: u32) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!("DELETE FROM `web_api_keys` WHERE `id` = ?", id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    // ==================== Web Audit Log ====================

    /// Inserts an audit log entry.
    pub async fn insert_audit_log(&self, log: &WebAuditLog) -> DbResult<u64> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_audit_log` (`user_id`, `action`, `resource`, `resource_id`, `ip`, `details`, `created_at`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
                log.user_id as i64,
                log.action,
                log.resource,
                log.resource_id,
                log.ip,
                log.details,
                log.created_at
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.last_insert_id())
    }

    /// Gets audit logs with pagination.
    pub async fn get_audit_logs(&self, limit: u32, offset: u32) -> DbResult<Vec<WebAuditLog>> {
        let logs = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebAuditLog,
                "SELECT `id`, `user_id`, `action`, `resource`, `resource_id`, `ip`, `details`, `created_at` FROM `web_audit_log` ORDER BY `created_at` DESC LIMIT ? OFFSET ?",
                limit as i64,
                offset as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(logs)
    }

    // ==================== Web Server Config ====================

    /// Inserts or updates a server config.
    pub async fn upsert_server_config(&self, config: &WebServerConfig) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_server_config` (`server_type`, `server_name`, `config_key`, `config_value`, `is_encrypted`, `created_at`, `updated_at`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `config_value` = VALUES(`config_value`), `is_encrypted` = VALUES(`is_encrypted`), `updated_at` = VALUES(`updated_at`)
                "#,
                config.server_type,
                config.server_name,
                config.config_key,
                config.config_value,
                config.is_encrypted as i64,
                config.created_at,
                config.updated_at,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        // Ok(result.rows_affected() > 0)
        // }

        /// Gets a server config.
        pub async fn get_server_config(
            &self,
            server_type: &str,
            server_name: &str,
            config_key: &str,
        ) -> DbResult<Option<WebServerConfig>> {
            let config = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebServerConfig,
                "SELECT `id`, `server_type`, `server_name`, `config_key`, `config_value`, `is_encrypted`, `created_at`, `updated_at` FROM `web_server_config` WHERE `server_type` = ? AND `server_name` = ? AND `config_key` = ?",
                server_type,
                server_name,
                config_key
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(config)
        }

        /// Gets all server configs for a server.
        pub async fn get_server_configs(&self, server_type: &str, server_name: &str) -> DbResult<Vec<WebServerConfig>> {
            let configs = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebServerConfig,
                "SELECT `id`, `server_type`, `server_name`, `config_key`, `config_value`, `is_encrypted`, `created_at`, `updated_at` FROM `web_server_config` WHERE `server_type` = ? AND `server_name` = ?",
                server_type,
                server_name
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(configs)
        }

        // ==================== Web Announcements ====================

        /// Inserts an announcement.
        pub async fn insert_announcement(&self, announcement: &WebAnnouncement) -> DbResult<u32> {
            let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_announcements` (`title`, `message`, `type`, `start_at`, `end_at`, `is_active`, `created_by`, `created_at`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                announcement.title,
                announcement.message,
                announcement.type_,
                announcement.start_at,
                announcement.end_at,
                announcement.is_active as i64,
                announcement.created_by as i64,
                announcement.created_at,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(result.last_insert_id())
        }

        /// Gets active announcements.
        pub async fn get_active_announcements(&self) -> DbResult<Vec<WebAnnouncement>> {
            let now = chrono::Utc::now().naive_utc();
            let announcements = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebAnnouncement,
                "SELECT `id`, `title`, `message`, `type`, `start_at`, `end_at`, `is_active`, `created_by`, `created_at` FROM `web_announcements` WHERE `is_active` = 1 AND `start_at` <= ? AND (`end_at` IS NULL OR `end_at` > ?) ORDER BY `start_at` DESC",
                now,
                now
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(announcements)
        }

        // ==================== Web Ban Log ====================

        /// Inserts a ban log entry.
        pub async fn insert_ban_log(&self, ban: &WebBanLog) -> DbResult<u64> {
            let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_ban_log` (`account_id`, `char_id`, `ip`, `mac`, `type`, `reason`, `banned_by`, `banned_at`, `unban_at`, `unbanned_by`, `is_active`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                ban.account_id as i64,
                ban.char_id.map(|v| v as i64),
                ban.ip,
                ban.mac,
                ban.type_,
                ban.reason,
                ban.banned_by as i64,
                ban.banned_at,
                ban.unban_at,
                ban.unbanned_by.map(|v| v as i64),
                ban.is_active as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(result.last_insert_id())
        }

        /// Gets active bans for an account.
        pub async fn get_active_bans_for_account(&self, account_id: u32) -> DbResult<Vec<WebBanLog>> {
            let bans = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebBanLog,
                "SELECT `id`, `account_id`, `char_id`, `ip`, `mac`, `type`, `reason`, `banned_by`, `banned_at`, `unban_at`, `unbanned_by`, `is_active` FROM `web_ban_log` WHERE `account_id` = ? AND `is_active` = 1 AND (`unban_at` IS NULL OR `unban_at` > ?)",
                account_id as i64,
                chrono::Utc::now().naive_utc()
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(bans)
        }

        /// Unbans a ban log entry.
        pub async fn unban(&self, id: u64, unbanned_by: u32) -> DbResult<bool> {
            let now = chrono::Utc::now().naive_utc();
            let result = self
                .pool
                .query_with_retry(|p| async move {
                    query!(
                        "UPDATE `web_ban_log` SET `is_active` = 0, `unban_at` = ?, `unbanned_by` = ? WHERE `id` = ?",
                        now,
                        unbanned_by as i64,
                        id as i64
                    )
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
                })
                .await?;

            Ok(result.rows_affected() > 0)
        }

        // ==================== Web Item DB ====================

        /// Upserts a web item. (TODO: fix query! macro with ON DUPLICATE KEY UPDATE)
    // pub async fn upsert_web_item(&self, item: &WebItemDb) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_item_db` (`nameid`, `name_english`, `name_japanese`, `type`, `price_buy`, `price_sell`, `weight`, `attack`, `defense`, `range`, `slots`, `job`, `upper`, `gender`, `loc`, `weapon_lv`, `equip_lv`, `refineable`, `view`, `script`, `equip_script`, `unequip_script`, `is_stackable`, `is_tradable`, `is_droppable`, `is_npc_buy`, `is_npc_sell`, `is_cartable`, `is_storable`, `is_guild_storable`, `is_mailable`, `is_auctionable`, `delay`, `trade_restrict`, `nouse`, `created_at`, `updated_at`, `updated_by`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `name_english` = VALUES(`name_english`), `name_japanese` = VALUES(`name_japanese`),
                    `type` = VALUES(`type`), `price_buy` = VALUES(`price_buy`), `price_sell` = VALUES(`price_sell`),
                    `weight` = VALUES(`weight`), `attack` = VALUES(`attack`), `defense` = VALUES(`defense`),
                    `range` = VALUES(`range`), `slots` = VALUES(`slots`), `job` = VALUES(`job`),
                    `upper` = VALUES(`upper`), `gender` = VALUES(`gender`), `loc` = VALUES(`loc`),
                    `weapon_lv` = VALUES(`weapon_lv`), `equip_lv` = VALUES(`equip_lv`),
                    `refineable` = VALUES(`refineable`), `view` = VALUES(`view`),
                    `script` = VALUES(`script`), `equip_script` = VALUES(`equip_script`),
                    `unequip_script` = VALUES(`unequip_script`), `is_stackable` = VALUES(`is_stackable`),
                    `is_tradable` = VALUES(`is_tradable`), `is_droppable` = VALUES(`is_droppable`),
                    `is_npc_buy` = VALUES(`is_npc_buy`), `is_npc_sell` = VALUES(`is_npc_sell`),
                    `is_cartable` = VALUES(`is_cartable`), `is_storable` = VALUES(`is_storable`),
                    `is_guild_storable` = VALUES(`is_guild_storable`), `is_mailable` = VALUES(`is_mailable`),
                    `is_auctionable` = VALUES(`is_auctionable`), `delay` = VALUES(`delay`),
                    `trade_restrict` = VALUES(`trade_restrict`), `nouse` = VALUES(`nouse`),
                    `updated_at` = VALUES(`updated_at`), `updated_by` = VALUES(`updated_by`)
                "#,
                item.nameid as i64,
                item.name_english,
                item.name_japanese,
                item.type_ as i64,
                item.price_buy as i64,
                item.price_sell as i64,
                item.weight as i64,
                item.attack as i64,
                item.defense as i64,
                item.range as i64,
                item.slots as i64,
                item.job as i64,
                item.upper as i64,
                item.gender as i64,
                item.loc as i64,
                item.weapon_lv as i64,
                item.equip_lv as i64,
                item.refineable as i64,
                item.view as i64,
                item.script,
                item.equip_script,
                item.unequip_script,
                item.is_stackable as i64,
                item.is_tradable as i64,
                item.is_droppable as i64,
                item.is_npc_buy as i64,
                item.is_npc_sell as i64,
                item.is_cartable as i64,
                item.is_storable as i64,
                item.is_guild_storable as i64,
                item.is_mailable as i64,
                item.is_auctionable as i64,
                item.delay as i64,
                item.trade_restrict as i64,
                item.nouse as i64,
                item.created_at,
                item.updated_at,
                item.updated_by as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        // Ok(result.rows_affected() > 0)
        // }

        /// Gets a web item by nameid.
        pub async fn get_web_item(&self, nameid: u32) -> DbResult<Option<WebItemDb>> {
            let item = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebItemDb,
                "SELECT `id`, `nameid`, `name_english`, `name_japanese`, `type`, `price_buy`, `price_sell`, `weight`, `attack`, `defense`, `range`, `slots`, `job`, `upper`, `gender`, `loc`, `weapon_lv`, `equip_lv`, `refineable`, `view`, `script`, `equip_script`, `unequip_script`, `is_stackable`, `is_tradable`, `is_droppable`, `is_npc_buy`, `is_npc_sell`, `is_cartable`, `is_storable`, `is_guild_storable`, `is_mailable`, `is_auctionable`, `delay`, `trade_restrict`, `nouse`, `created_at`, `updated_at`, `updated_by` FROM `web_item_db` WHERE `nameid` = ?",
                nameid as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(item)
        }

        // ==================== Web Mob DB ====================

        /// Upserts a web mob. (TODO: fix query! macro with ON DUPLICATE KEY UPDATE)
    // pub async fn upsert_web_mob(&self, mob: &WebMobDb) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_mob_db` (`mob_id`, `name`, `sprite`, `lv`, `hp`, `sp`, `exp`, `job_exp`, `attack`, `attack2`, `defense`, `mdef`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `range`, `size`, `race`, `element`, `mode`, `speed`, `adelay`, `amotion`, `dmotion`, `mexp`, `drop_item`, `mvpdrops`, `created_at`, `updated_at`, `updated_by`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `name` = VALUES(`name`), `sprite` = VALUES(`sprite`), `lv` = VALUES(`lv`),
                    `hp` = VALUES(`hp`), `sp` = VALUES(`sp`), `exp` = VALUES(`exp`),
                    `job_exp` = VALUES(`job_exp`), `attack` = VALUES(`attack`), `attack2` = VALUES(`attack2`),
                    `defense` = VALUES(`defense`), `mdef` = VALUES(`mdef`), `str` = VALUES(`str`),
                    `agi` = VALUES(`agi`), `vit` = VALUES(`vit`), `int` = VALUES(`int`),
                    `dex` = VALUES(`dex`), `luk` = VALUES(`luk`), `range` = VALUES(`range`),
                    `size` = VALUES(`size`), `race` = VALUES(`race`), `element` = VALUES(`element`),
                    `mode` = VALUES(`mode`), `speed` = VALUES(`speed`), `adelay` = VALUES(`adelay`),
                    `amotion` = VALUES(`amotion`), `dmotion` = VALUES(`dmotion`),
                    `mexp` = VALUES(`mexp`), `drop_item` = VALUES(`drop_item`),
                    `mvpdrops` = VALUES(`mvpdrops`), `updated_at` = VALUES(`updated_at`),
                    `updated_by` = VALUES(`updated_by`)
                "#,
                mob.mob_id as i64,
                mob.name,
                mob.sprite,
                mob.lv as i64,
                mob.hp as i64,
                mob.sp as i64,
                mob.exp as i64,
                mob.job_exp as i64,
                mob.attack as i64,
                mob.attack2 as i64,
                mob.defense as i64,
                mob.mdef as i64,
                mob.str as i64,
                mob.agi as i64,
                mob.vit as i64,
                mob.int as i64,
                mob.dex as i64,
                mob.luk as i64,
                mob.range as i64,
                mob.size as i64,
                mob.race as i64,
                mob.element as i64,
                mob.mode as i64,
                mob.speed as i64,
                mob.adelay as i64,
                mob.amotion as i64,
                mob.dmotion as i64,
                mob.mexp as i64,
                mob.drop_item,
                mob.mvpdrops,
                mob.created_at,
                mob.updated_at,
                mob.updated_by as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        // Ok(result.rows_affected() > 0)
        // }

        /// Gets a web mob by mob_id.
        pub async fn get_web_mob(&self, mob_id: u32) -> DbResult<Option<WebMobDb>> {
            let mob = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebMobDb,
                "SELECT `id`, `mob_id`, `name`, `sprite`, `lv`, `hp`, `sp`, `exp`, `job_exp`, `attack`, `attack2`, `defense`, `mdef`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `range`, `size`, `race`, `element`, `mode`, `speed`, `adelay`, `amotion`, `dmotion`, `mexp`, `drop_item`, `mvpdrops`, `created_at`, `updated_at`, `updated_by` FROM `web_mob_db` WHERE `mob_id` = ?",
                mob_id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(mob)
        }

        // ==================== Web Skill DB ====================

        /// Upserts a web skill. (TODO: fix query! macro with ON DUPLICATE KEY UPDATE)
    // pub async fn upsert_web_skill(&self, skill: &WebSkillDb) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_skill_db` (`skill_id`, `name`, `description`, `max_lv`, `range`, `hit`, `inf`, `element`, `splash`, `req`, `state`, `created_at`, `updated_at`, `updated_by`)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE
                    `name` = VALUES(`name`), `description` = VALUES(`description`),
                    `max_lv` = VALUES(`max_lv`), `range` = VALUES(`range`),
                    `hit` = VALUES(`hit`), `inf` = VALUES(`inf`),
                    `element` = VALUES(`element`), `splash` = VALUES(`splash`),
                    `req` = VALUES(`req`), `state` = VALUES(`state`),
                    `updated_at` = VALUES(`updated_at`), `updated_by` = VALUES(`updated_by`)
                "#,
                skill.skill_id as i64,
                skill.name,
                skill.description,
                skill.max_lv as i64,
                skill.range as i64,
                skill.hit as i64,
                skill.inf as i64,
                skill.element as i64,
                skill.splash,
                skill.req,
                skill.state as i64,
                skill.created_at,
                skill.updated_at,
                skill.updated_by as i64,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        // Ok(result.rows_affected() > 0)
        // }

        /// Gets a web skill by skill_id.
        pub async fn get_web_skill(&self, skill_id: u32) -> DbResult<Option<WebSkillDb>> {
            let skill = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebSkillDb,
                "SELECT `id`, `skill_id`, `name`, `description`, `max_lv`, `range`, `hit`, `inf`, `element`, `splash`, `req`, `state`, `created_at`, `updated_at`, `updated_by` FROM `web_skill_db` WHERE `skill_id` = ?",
                skill_id as i64
            )
            .fetch_optional(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

            Ok(skill)
        }

        // ==================== Web Tool Access ====================

        /// Upserts tool access. (TODO: fix query! macro with ON DUPLICATE KEY UPDATE)
    // pub async fn upsert_tool_access(&self, access: &WebToolAccess) -> DbResult<bool> {
        let result = self.pool.query_with_retry(|p| async move {
            query!(
                r#"
                INSERT INTO `web_tool_access` (`user_id`, `tool_name`, `can_read`, `can_write`, `can_delete`, `created_at`, `updated_at`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ON DUPLICATE KEY UPDATE `can_read` = VALUES(`can_read`), `can_write` = VALUES(`can_write`), `can_delete` = VALUES(`can_delete`), `updated_at` = VALUES(`updated_at`)
                "#,
                access.user_id as i64,
                access.tool_name,
                access.can_read as i64,
                access.can_write as i64,
                access.can_delete as i64,
                access.created_at,
                access.updated_at,
            )
            .execute(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(result.rows_affected() > 0)
    }

    /// Gets tool access for a user.
    pub async fn get_tool_access(&self, user_id: u32) -> DbResult<Vec<WebToolAccess>> {
        let accesses = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebToolAccess,
                "SELECT `id`, `user_id`, `tool_name`, `can_read`, `can_write`, `can_delete`, `created_at`, `updated_at` FROM `web_tool_access` WHERE `user_id` = ?",
                user_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(accesses)
    }

    // ==================== Web Notifications ====================

    /// Inserts a notification.
    pub async fn insert_notification(&self, notification: &WebNotification) -> DbResult<u64> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                query!(
                    r#"
                INSERT INTO `web_notifications` (`user_id`, `type`, `title`, `message`, `data`, `is_read`, `created_at`)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
                    notification.user_id as i64,
                    notification.type_,
                    notification.title,
                    notification.message,
                    notification.data,
                    notification.is_read as i64,
                    notification.created_at,
                )
                .execute(p)
                .await
                .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.last_insert_id())
    }

    /// Gets unread notifications for a user.
    pub async fn get_unread_notifications(&self, user_id: u32) -> DbResult<Vec<WebNotification>> {
        let notifications = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebNotification,
                "SELECT `id`, `user_id`, `type`, `title`, `message`, `data`, `is_read`, `created_at` FROM `web_notifications` WHERE `user_id` = ? AND `is_read` = 0 ORDER BY `created_at` DESC",
                user_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(notifications)
    }

    /// Marks a notification as read.
    pub async fn mark_notification_read(&self, id: u64) -> DbResult<bool> {
        let result = self
            .pool
            .query_with_retry(|p| async move {
                sqlx::query("UPDATE `web_notifications` SET `is_read` = 1 WHERE `id` = ?")
                    .bind(id as i64)
                    .execute(p)
                    .await
                    .map_err(|e| DbError::Query(e.to_string()))
            })
            .await?;

        Ok(result.rows_affected() > 0)
    }

    // ==================== Web Dashboard Widgets ====================

    /// Upserts a dashboard widget. (TODO: fix query! macro with ON DUPLICATE KEY UPDATE)
    // pub async fn upsert_dashboard_widget(&self, widget: &WebDashboardWidget) -> DbResult<bool> {
    //     let result = self.pool.query_with_retry(|p| async move {
    //         query!(
    //             r#"
    //             INSERT INTO `web_dashboard_widgets` (`user_id`, `widget_type`, `position_x`, `position_y`, `width`, `height`, `config`, `is_visible`, `created_at`, `updated_at`)
    //             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    //             ON DUPLICATE KEY UPDATE
    //                 `widget_type` = VALUES(`widget_type`), `position_x` = VALUES(`position_x`),
    //                 `position_y` = VALUES(`position_y`), `width` = VALUES(`width`),
    //                 `height` = VALUES(`height`), `config` = VALUES(`config`),
    //                 `is_visible` = VALUES(`is_visible`), `updated_at` = VALUES(`updated_at`)
    //             "#,
    //             widget.user_id as i64,
    //             widget.widget_type,
    //             widget.position_x as i64,
    //             widget.position_y as i64,
    //             widget.width as i64,
    //             widget.height as i64,
    //             widget.config,
    //             widget.is_visible as i64,
    //             widget.created_at,
    //             widget.updated_at,
    //         )
    //         .execute(p)
    //         .await
    //         .map_err(|e| DbError::Query(e.to_string()))
    //     }).await?;
    //
    //     Ok(result.rows_affected() > 0)
    // }

    /// Gets dashboard widgets for a user.
    pub async fn get_dashboard_widgets(&self, user_id: u32) -> DbResult<Vec<WebDashboardWidget>> {
        let widgets = self.pool.query_with_retry(|p| async move {
            query_as!(
                WebDashboardWidget,
                "SELECT `id`, `user_id`, `widget_type`, `position_x`, `position_y`, `width`, `height`, `config`, `is_visible`, `created_at`, `updated_at` FROM `web_dashboard_widgets` WHERE `user_id` = ?",
                user_id as i64
            )
            .fetch_all(p)
            .await
            .map_err(|e| DbError::Query(e.to_string()))
        }).await?;

        Ok(widgets)
    }
}
