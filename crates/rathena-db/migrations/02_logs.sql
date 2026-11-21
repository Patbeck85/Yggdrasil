-- logs.sql
-- Logging tables for rAthena (PACKETVER 20260219)
-- Charset: utf8mb4, Engine: InnoDB

USE `rathena`;

-- ============================================================
-- log_chat (chat logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_chat` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `src_name`    VARCHAR(24) NOT NULL DEFAULT '',
    `dst_name`    VARCHAR(24) NOT NULL DEFAULT '',
    `message`     TEXT NOT NULL,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `src_name` (`src_name`),
    KEY `dst_name` (`dst_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_pickdrop (item pick/drop logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_pickdrop` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `x`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `y`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_zeny (zeny transaction logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_zeny` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      BIGINT NOT NULL DEFAULT 0,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `npc_name`    VARCHAR(24) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_mvp (MVP kill logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_mvp` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `mvp_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `x`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `y`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`),
    KEY `mvp_id` (`mvp_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_mob (mob kill logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_mob` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `mob_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `x`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `y`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`),
    KEY `mob_id` (`mob_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_gm (GM command logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_gm` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `account_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `command`     VARCHAR(255) NOT NULL DEFAULT '',
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `account_id` (`account_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_npc (NPC interaction logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_npc` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `npc_name`    VARCHAR(24) NOT NULL DEFAULT '',
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_guild (guild logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_guild` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `guild_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `name`        VARCHAR(24) NOT NULL DEFAULT '',
    `message`     TEXT NOT NULL,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `guild_id` (`guild_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_party (party logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_party` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `party_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `name`        VARCHAR(24) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `party_id` (`party_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_mail (mail/RODEX logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_mail` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `send_name`   VARCHAR(24) NOT NULL DEFAULT '',
    `dest_name`   VARCHAR(24) NOT NULL DEFAULT '',
    `title`       VARCHAR(60) NOT NULL DEFAULT '',
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `zeny`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `send_name` (`send_name`),
    KEY `dest_name` (`dest_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_trade (trade logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_trade` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id1`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `char_id2`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `price`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id1` (`char_id1`),
    KEY `char_id2` (`char_id2`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_vending (vending logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_vending` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `price`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `x`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `y`           SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_script (script execution logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_script` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `script`      VARCHAR(64) NOT NULL DEFAULT '',
    `function`    VARCHAR(64) NOT NULL DEFAULT '',
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_battle (battle/combat logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_battle` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `target_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `damage`      INT NOT NULL DEFAULT 0,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `char_id` (`char_id`),
    KEY `target_id` (`target_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_command (command usage logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_command` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `account_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `command`     VARCHAR(128) NOT NULL DEFAULT '',
    `args`        TEXT NOT NULL,
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `account_id` (`account_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- log_item_mob (item drop from mob logs)
-- ============================================================
CREATE TABLE IF NOT EXISTS `log_item_mob` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `mob_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    PRIMARY KEY (`id`),
    KEY `time` (`time`),
    KEY `mob_id` (`mob_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;