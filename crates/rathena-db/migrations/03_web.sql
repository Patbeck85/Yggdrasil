-- web.sql
-- Web panel / control panel tables for rAthena (PACKETVER 20260219)
-- Charset: utf8mb4, Engine: InnoDB

USE `rathena`;

-- ============================================================
-- web_users (admin panel users)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_users` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `username`      VARCHAR(32) NOT NULL DEFAULT '',
    `password_hash` VARCHAR(255) NOT NULL DEFAULT '',
    `email`         VARCHAR(64) NOT NULL DEFAULT '',
    `level`         TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `last_login`    DATETIME NULL DEFAULT NULL,
    `last_ip`       VARCHAR(45) NOT NULL DEFAULT '',
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `is_active`     TINYINT UNSIGNED NOT NULL DEFAULT 1,
    PRIMARY KEY (`id`),
    UNIQUE KEY `username` (`username`),
    UNIQUE KEY `email` (`email`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_sessions (admin panel sessions)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_sessions` (
    `id`            VARCHAR(128) NOT NULL DEFAULT '',
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `ip`            VARCHAR(45) NOT NULL DEFAULT '',
    `user_agent`    TEXT NOT NULL,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `expires_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    KEY `user_id` (`user_id`),
    KEY `expires_at` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_api_keys (API access keys)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_api_keys` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `key_hash`      VARCHAR(255) NOT NULL DEFAULT '',
    `name`          VARCHAR(64) NOT NULL DEFAULT '',
    `permissions`   JSON NOT NULL,
    `last_used`     DATETIME NULL DEFAULT NULL,
    `expires_at`    DATETIME NULL DEFAULT NULL,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `is_active`     TINYINT UNSIGNED NOT NULL DEFAULT 1,
    PRIMARY KEY (`id`),
    KEY `user_id` (`user_id`),
    KEY `expires_at` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_audit_log (audit trail)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_audit_log` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `action`        VARCHAR(64) NOT NULL DEFAULT '',
    `resource`      VARCHAR(64) NOT NULL DEFAULT '',
    `resource_id`   VARCHAR(64) NOT NULL DEFAULT '',
    `ip`            VARCHAR(45) NOT NULL DEFAULT '',
    `details`       JSON NULL,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    KEY `user_id` (`user_id`),
    KEY `action` (`action`),
    KEY `created_at` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_server_config (server configuration storage)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_server_config` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `server_type`   ENUM('login','char','map') NOT NULL DEFAULT 'map',
    `server_name`   VARCHAR(64) NOT NULL DEFAULT '',
    `config_key`    VARCHAR(128) NOT NULL DEFAULT '',
    `config_value`  TEXT NOT NULL,
    `is_encrypted`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    UNIQUE KEY `server_config` (`server_type`, `server_name`, `config_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_announcements (server announcements)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_announcements` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `title`         VARCHAR(128) NOT NULL DEFAULT '',
    `message`       TEXT NOT NULL,
    `type`          ENUM('info','warning','danger','success') NOT NULL DEFAULT 'info',
    `start_at`      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `end_at`        DATETIME NULL DEFAULT NULL,
    `is_active`     TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `created_by`    INT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    KEY `is_active` (`is_active`),
    KEY `start_at` (`start_at`),
    KEY `end_at` (`end_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_ban_log (ban management)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_ban_log` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `account_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`       BIGINT UNSIGNED NULL,
    `ip`            VARCHAR(45) NULL,
    `mac`           VARCHAR(17) NULL,
    `type`          ENUM('account','character','ip','mac') NOT NULL DEFAULT 'account',
    `reason`        TEXT NOT NULL,
    `banned_by`     INT UNSIGNED NOT NULL DEFAULT 0,
    `banned_at`     DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `unban_at`      DATETIME NULL DEFAULT NULL,
    `unbanned_by`   INT UNSIGNED NULL,
    `is_active`     TINYINT UNSIGNED NOT NULL DEFAULT 1,
    PRIMARY KEY (`id`),
    KEY `account_id` (`account_id`),
    KEY `char_id` (`char_id`),
    KEY `ip` (`ip`),
    KEY `is_active` (`is_active`),
    KEY `unban_at` (`unban_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_item_db (web-editable item database)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_item_db` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `nameid`        INT UNSIGNED NOT NULL DEFAULT 0,
    `name_english`  VARCHAR(50) NOT NULL DEFAULT '',
    `name_japanese` VARCHAR(50) NOT NULL DEFAULT '',
    `type`          TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `price_buy`     INT UNSIGNED NOT NULL DEFAULT 0,
    `price_sell`    INT UNSIGNED NOT NULL DEFAULT 0,
    `weight`        INT UNSIGNED NOT NULL DEFAULT 0,
    `attack`        SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `defense`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `range`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `slots`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `job`           INT UNSIGNED NOT NULL DEFAULT 0xFFFFFFFF,
    `upper`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `gender`        TINYINT UNSIGNED NOT NULL DEFAULT 2,
    `loc`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `weapon_lv`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `equip_lv`      TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `refineable`    TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `view`          INT UNSIGNED NOT NULL DEFAULT 0,
    `script`        TEXT NOT NULL,
    `equip_script`  TEXT NOT NULL,
    `unequip_script` TEXT NOT NULL,
    `is_stackable`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `is_tradable`   TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_droppable`  TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_npc_buy`    TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_npc_sell`   TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_cartable`   TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_storable`   TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_guild_storable` TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_mailable`   TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `is_auctionable` TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `delay`         INT UNSIGNED NOT NULL DEFAULT 0,
    `trade_restrict` TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `nouse`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `updated_by`    INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_mob_db (web-editable mob database)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_mob_db` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `mob_id`        INT UNSIGNED NOT NULL DEFAULT 0,
    `name`          VARCHAR(50) NOT NULL DEFAULT '',
    `sprite`        VARCHAR(50) NOT NULL DEFAULT '',
    `lv`            SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `hp`            INT UNSIGNED NOT NULL DEFAULT 0,
    `sp`            INT UNSIGNED NOT NULL DEFAULT 0,
    `exp`           INT UNSIGNED NOT NULL DEFAULT 0,
    `job_exp`       INT UNSIGNED NOT NULL DEFAULT 0,
    `attack`        SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `attack2`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `defense`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `mdef`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `str`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `agi`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `vit`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `int`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `dex`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `luk`           SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `range`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `size`          TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `race`          TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `element`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `mode`          INT UNSIGNED NOT NULL DEFAULT 0,
    `speed`         SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `adelay`        INT UNSIGNED NOT NULL DEFAULT 0,
    `amotion`       INT UNSIGNED NOT NULL DEFAULT 0,
    `dmotion`       INT UNSIGNED NOT NULL DEFAULT 0,
    `mexp`          INT UNSIGNED NOT NULL DEFAULT 0,
    `drop_item`     JSON NOT NULL,
    `mvpdrops`      JSON NOT NULL,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `updated_by`    INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `mob_id` (`mob_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_skill_db (web-editable skill database)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_skill_db` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `skill_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `name`          VARCHAR(50) NOT NULL DEFAULT '',
    `description`   TEXT NOT NULL,
    `max_lv`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `range`         SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `hit`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `inf`           TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `element`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `splash`        JSON NOT NULL,
    `req`           JSON NOT NULL,
    `state`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    `updated_by`    INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `skill_id` (`skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_tool_access (tool access control)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_tool_access` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `tool_name`     VARCHAR(64) NOT NULL DEFAULT '',
    `can_read`      TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `can_write`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `can_delete`    TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    UNIQUE KEY `user_tool` (`user_id`, `tool_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_notifications (user notifications)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_notifications` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `type`          VARCHAR(32) NOT NULL DEFAULT '',
    `title`         VARCHAR(128) NOT NULL DEFAULT '',
    `message`       TEXT NOT NULL,
    `data`          JSON NULL,
    `is_read`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    KEY `user_id` (`user_id`),
    KEY `is_read` (`is_read`),
    KEY `created_at` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- web_dashboard_widgets (dashboard customization)
-- ============================================================
CREATE TABLE IF NOT EXISTS `web_dashboard_widgets` (
    `id`            INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `user_id`       INT UNSIGNED NOT NULL DEFAULT 0,
    `widget_type`   VARCHAR(64) NOT NULL DEFAULT '',
    `position_x`    SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `position_y`    SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `width`         SMALLINT UNSIGNED NOT NULL DEFAULT 6,
    `height`        SMALLINT UNSIGNED NOT NULL DEFAULT 4,
    `config`        JSON NOT NULL,
    `is_visible`    TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `created_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (`id`),
    KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;