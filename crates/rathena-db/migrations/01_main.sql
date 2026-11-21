-- main.sql
-- Core rAthena database schema (PACKETVER 20260219)
-- Charset: utf8mb4, Engine: InnoDB

CREATE DATABASE IF NOT EXISTS `rathena` DEFAULT CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
USE `rathena`;

-- ============================================================
-- accounts
-- ============================================================
CREATE TABLE IF NOT EXISTS `accounts` (
    `account_id`         INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `userid`             VARCHAR(32) NOT NULL DEFAULT '',
    `user_pass`          VARCHAR(255) NOT NULL DEFAULT '',
    `sex`                ENUM('M','F') NOT NULL DEFAULT 'M',
    `email`              VARCHAR(40) NOT NULL DEFAULT '',
    `group_id`           INT UNSIGNED NOT NULL DEFAULT 0,
    `state`              INT NOT NULL DEFAULT 0,
    `unban_time`         BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `expiration_time`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `logincount`         INT UNSIGNED NOT NULL DEFAULT 0,
    `lastlogin`          DATETIME NULL DEFAULT NULL,
    `last_ip`            VARCHAR(45) NOT NULL DEFAULT '',
    `vip_time`           BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `old_group`          INT UNSIGNED NOT NULL DEFAULT 0,
    `character_slots`    TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `pincode`            VARCHAR(4) NOT NULL DEFAULT '',
    `pincode_change`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `last_mac`           VARCHAR(17) NOT NULL DEFAULT '',
    `last_ip2`           VARCHAR(45) NOT NULL DEFAULT '',
    PRIMARY KEY (`account_id`),
    UNIQUE KEY `userid` (`userid`),
    KEY `email` (`email`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- loginlog
-- ============================================================
CREATE TABLE IF NOT EXISTS `loginlog` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `account_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `userid`      VARCHAR(32) NOT NULL DEFAULT '',
    `time`        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `ip`          VARCHAR(45) NOT NULL DEFAULT '',
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `success`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `account_id` (`account_id`),
    KEY `time` (`time`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- ipbanlist (Brute-Force IP Ban)
-- ============================================================
CREATE TABLE IF NOT EXISTS `ipbanlist` (
    `list`     VARCHAR(45) NOT NULL DEFAULT '',
    `btime`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `rtime`    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `reason`   VARCHAR(255) NOT NULL DEFAULT '',
    PRIMARY KEY (`list`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- chars
-- ============================================================
CREATE TABLE IF NOT EXISTS `chars` (
    `char_id`           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `account_id`        INT UNSIGNED NOT NULL DEFAULT 0,
    `char_num`          TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `name`              VARCHAR(24) NOT NULL DEFAULT '',
    `class`             INT UNSIGNED NOT NULL DEFAULT 0,
    `base_level`        SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `job_level`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `base_exp`          BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `job_exp`           BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `zeny`              BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `str`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `agi`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `vit`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `int`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `dex`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `luk`               SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `max_hp`            INT UNSIGNED NOT NULL DEFAULT 0,
    `hp`                INT UNSIGNED NOT NULL DEFAULT 0,
    `max_sp`            INT UNSIGNED NOT NULL DEFAULT 0,
    `sp`                INT UNSIGNED NOT NULL DEFAULT 0,
    `status_point`      SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_point`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `option`            INT UNSIGNED NOT NULL DEFAULT 0,
    `karma`             INT NOT NULL DEFAULT 0,
    `manner`            SMALLINT NOT NULL DEFAULT 0,
    `party_id`          INT UNSIGNED NOT NULL DEFAULT 0,
    `guild_id`          INT UNSIGNED NOT NULL DEFAULT 0,
    `pet_id`            INT UNSIGNED NOT NULL DEFAULT 0,
    `homun_id`          INT UNSIGNED NOT NULL DEFAULT 0,
    `mercenary_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `elemental_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `hair`              SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `hair_color`        SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `clothes_color`     SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `weapon`            INT UNSIGNED NOT NULL DEFAULT 0,
    `shield`            INT UNSIGNED NOT NULL DEFAULT 0,
    `head_top`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `head_mid`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `head_bottom`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `robe`              INT UNSIGNED NOT NULL DEFAULT 0,
    `last_map`          VARCHAR(32) NOT NULL DEFAULT 'prontera',
    `last_x`            SMALLINT UNSIGNED NOT NULL DEFAULT 153,
    `last_y`            SMALLINT UNSIGNED NOT NULL DEFAULT 191,
    `save_map`          VARCHAR(32) NOT NULL DEFAULT 'prontera',
    `save_x`            SMALLINT UNSIGNED NOT NULL DEFAULT 153,
    `save_y`            SMALLINT UNSIGNED NOT NULL DEFAULT 191,
    `partner_id`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `online`            TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `father`            BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `mother`            BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `child`             BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `fame`              INT NOT NULL DEFAULT 0,
    `rename`            TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `delete_date`       DATETIME NULL DEFAULT NULL,
    `font`              TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `uniqueitem_counter` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `hotkeys`           VARCHAR(1024) NOT NULL DEFAULT '',
    `mercenary_class`   SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `mercenary_kill_count` INT UNSIGNED NOT NULL DEFAULT 0,
    `mercenary_faith`   INT NOT NULL DEFAULT 0,
    `mercenary_calls`   INT UNSIGNED NOT NULL DEFAULT 0,
    `evolution_id`      INT UNSIGNED NOT NULL DEFAULT 0,
    `inventory_slots`   TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `cart_slots`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_slots`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `item_favorite`     VARCHAR(512) NOT NULL DEFAULT '',
    `equip_favorite`    VARCHAR(512) NOT NULL DEFAULT '',
    `costume_head_top`     SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `costume_head_mid`     SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `costume_head_bottom`  SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `costume_robe`         INT UNSIGNED NOT NULL DEFAULT 0,
    `costume_weapon`       INT UNSIGNED NOT NULL DEFAULT 0,
    `costume_shield`       INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`),
    UNIQUE KEY `name` (`name`),
    KEY `account_id` (`account_id`),
    KEY `online` (`online`),
    KEY `guild_id` (`guild_id`),
    KEY `party_id` (`party_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- inventory
-- ============================================================
CREATE TABLE IF NOT EXISTS `inventory` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`        INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`        INT NOT NULL DEFAULT 1,
    `equip`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `identify`      TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `refine`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `attribute`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `card0`         SMALLINT NOT NULL DEFAULT 0,
    `card1`         SMALLINT NOT NULL DEFAULT 0,
    `card2`         SMALLINT NOT NULL DEFAULT 0,
    `card3`         SMALLINT NOT NULL DEFAULT 0,
    `expire_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `bound`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `unique_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `favorite`      TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `enchantgrade`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- cart_inventory
-- ============================================================
CREATE TABLE IF NOT EXISTS `cart_inventory` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`        INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`        INT NOT NULL DEFAULT 1,
    `identify`      TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `refine`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `attribute`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `card0`         SMALLINT NOT NULL DEFAULT 0,
    `card1`         SMALLINT NOT NULL DEFAULT 0,
    `card2`         SMALLINT NOT NULL DEFAULT 0,
    `card3`         SMALLINT NOT NULL DEFAULT 0,
    `expire_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `bound`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `unique_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `enchantgrade`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- storage
-- ============================================================
CREATE TABLE IF NOT EXISTS `storage` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `account_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`        INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`        INT NOT NULL DEFAULT 1,
    `identify`      TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `refine`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `attribute`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `card0`         SMALLINT NOT NULL DEFAULT 0,
    `card1`         SMALLINT NOT NULL DEFAULT 0,
    `card2`         SMALLINT NOT NULL DEFAULT 0,
    `card3`         SMALLINT NOT NULL DEFAULT 0,
    `expire_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `bound`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `unique_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `enchantgrade`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `account_id` (`account_id`),
    KEY `nameid` (`nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- guild
-- ============================================================
CREATE TABLE IF NOT EXISTS `guild` (
    `guild_id`         INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `name`             VARCHAR(24) NOT NULL DEFAULT '',
    `guild_lv`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `connect_member`   SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `max_member`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `average_lv`       SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `exp`              BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `next_exp`         BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_point`      SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `mes`              TEXT NOT NULL,
    `mes1`             TEXT NOT NULL,
    `mes2`             TEXT NOT NULL,
    `mes3`             TEXT NOT NULL,
    `mes4`             TEXT NOT NULL,
    `emblem_id`        INT UNSIGNED NOT NULL DEFAULT 0,
    `emblem_len`       INT UNSIGNED NOT NULL DEFAULT 0,
    `emblem_data`      LONGBLOB NULL,
    `master`           BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `castle_id`        INT UNSIGNED NOT NULL DEFAULT 0,
    `guild_alliance`   INT UNSIGNED NOT NULL DEFAULT 0,
    `airship`          INT UNSIGNED NOT NULL DEFAULT 0,
    `insignia`         INT UNSIGNED NOT NULL DEFAULT 0,
    `insignia_len`     INT UNSIGNED NOT NULL DEFAULT 0,
    `insignia_data`    LONGBLOB NULL,
    PRIMARY KEY (`guild_id`),
    UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- guild_member
-- ============================================================
CREATE TABLE IF NOT EXISTS `guild_member` (
    `guild_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `position`    TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `contribution` INT UNSIGNED NOT NULL DEFAULT 0,
    `join_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`guild_id`, `char_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- guild_skill
-- ============================================================
CREATE TABLE IF NOT EXISTS `guild_skill` (
    `guild_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `lv`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`guild_id`, `skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- party
-- ============================================================
CREATE TABLE IF NOT EXISTS `party` (
    `party_id`    INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `name`        VARCHAR(24) NOT NULL DEFAULT '',
    `leader_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `item_share`  TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `item_split`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `take_turn`   TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`party_id`),
    UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- party_member
-- ============================================================
CREATE TABLE IF NOT EXISTS `party_member` (
    `party_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `position`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`party_id`, `char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- skill
-- ============================================================
CREATE TABLE IF NOT EXISTS `skill` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `lv`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `flag`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `char_skill` (`char_id`, `skill_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- quest
-- ============================================================
CREATE TABLE IF NOT EXISTS `quest` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `quest_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `state`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `time`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `count`       INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `char_quest` (`char_id`, `quest_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- global_reg_value / global_reg_str (character variables)
-- ============================================================
CREATE TABLE IF NOT EXISTS `global_reg_value` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `account_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `key`         VARCHAR(32) NOT NULL DEFAULT '',
    `value`       BIGINT NOT NULL DEFAULT 0,
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 3,
    PRIMARY KEY (`id`),
    UNIQUE KEY `char_key` (`char_id`, `key`, `type`),
    KEY `account_id` (`account_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS `global_reg_str` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `account_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `key`         VARCHAR(32) NOT NULL DEFAULT '',
    `value`       VARCHAR(255) NOT NULL DEFAULT '',
    `type`        TINYINT UNSIGNED NOT NULL DEFAULT 3,
    PRIMARY KEY (`id`),
    UNIQUE KEY `char_key` (`char_id`, `key`, `type`),
    KEY `account_id` (`account_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- friends / blocklist
-- ============================================================
CREATE TABLE IF NOT EXISTS `friends` (
    `char_id`  BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `friend_id` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`, `friend_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS `blocklist` (
    `char_id`  BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `block_id` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`, `block_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- mail (RODEX)
-- ============================================================
CREATE TABLE IF NOT EXISTS `mail` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `send_name`   VARCHAR(24) NOT NULL DEFAULT '',
    `dest_name`   VARCHAR(24) NOT NULL DEFAULT '',
    `title`       VARCHAR(60) NOT NULL DEFAULT '',
    `message`     TEXT NOT NULL,
    `nameid`      INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`      INT NOT NULL DEFAULT 1,
    `identify`    TINYINT UNSIGNED NOT NULL DEFAULT 1,
    `refine`      TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `attribute`   TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `card0`       SMALLINT NOT NULL DEFAULT 0,
    `card1`       SMALLINT NOT NULL DEFAULT 0,
    `card2`       SMALLINT NOT NULL DEFAULT 0,
    `card3`       SMALLINT NOT NULL DEFAULT 0,
    `expire_time` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `zeny`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `time`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `status`      TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `dest_name` (`dest_name`),
    KEY `send_name` (`send_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- auction
-- ============================================================
CREATE TABLE IF NOT EXISTS `auction` (
    `id`              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `seller_id`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `buyer_id`        BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`          INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`          INT NOT NULL DEFAULT 1,
    `price`           BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `hours`           TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `buynow`          BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `name`            VARCHAR(24) NOT NULL DEFAULT '',
    `card0`           SMALLINT NOT NULL DEFAULT 0,
    `card1`           SMALLINT NOT NULL DEFAULT 0,
    `card2`           SMALLINT NOT NULL DEFAULT 0,
    `card3`           SMALLINT NOT NULL DEFAULT 0,
    `expire_time`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `refine`          TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `attribute`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `enchantgrade`    TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `seller_id` (`seller_id`),
    KEY `buyer_id` (`buyer_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- pet
-- ============================================================
CREATE TABLE IF NOT EXISTS `pet` (
    `pet_id`      BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `class`       INT UNSIGNED NOT NULL DEFAULT 0,
    `name`        VARCHAR(24) NOT NULL DEFAULT '',
    `level`       SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `hungry`      SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `intimate`    INT NOT NULL DEFAULT 0,
    `rename_flag` TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `incubate_time` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`pet_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- homunculus
-- ============================================================
CREATE TABLE IF NOT EXISTS `homunculus` (
    `hom_id`      BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `class`       INT UNSIGNED NOT NULL DEFAULT 0,
    `hp`          INT UNSIGNED NOT NULL DEFAULT 0,
    `max_hp`      INT UNSIGNED NOT NULL DEFAULT 0,
    `sp`          INT UNSIGNED NOT NULL DEFAULT 0,
    `max_sp`      INT UNSIGNED NOT NULL DEFAULT 0,
    `str`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `agi`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `vit`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `int`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `dex`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `luk`         SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `level`       SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `exp`         BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_point` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `intimate`    INT NOT NULL DEFAULT 0,
    `rename_flag` TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `virtue`      SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `evolution_id` INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`hom_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- mercenary
-- ============================================================
CREATE TABLE IF NOT EXISTS `mercenary` (
    `merc_id`     BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `class`       INT UNSIGNED NOT NULL DEFAULT 0,
    `hp`          INT UNSIGNED NOT NULL DEFAULT 0,
    `max_hp`      INT UNSIGNED NOT NULL DEFAULT 0,
    `sp`          INT UNSIGNED NOT NULL DEFAULT 0,
    `max_sp`      INT UNSIGNED NOT NULL DEFAULT 0,
    `level`       SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `exp`         BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_point` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `faith`       INT NOT NULL DEFAULT 0,
    `calls`       INT UNSIGNED NOT NULL DEFAULT 0,
    `kill_count`  INT UNSIGNED NOT NULL DEFAULT 0,
    `life_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `contract_end` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`merc_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- elemental
-- ============================================================
CREATE TABLE IF NOT EXISTS `elemental` (
    `elemental_id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`      BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `class`        INT UNSIGNED NOT NULL DEFAULT 0,
    `mode`         TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `hp`           INT UNSIGNED NOT NULL DEFAULT 0,
    `max_hp`       INT UNSIGNED NOT NULL DEFAULT 0,
    `sp`           INT UNSIGNED NOT NULL DEFAULT 0,
    `max_sp`       INT UNSIGNED NOT NULL DEFAULT 0,
    `str`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `agi`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `vit`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `int`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `dex`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `luk`          SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `level`        SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `exp`          BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_point`  SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `faith`        INT NOT NULL DEFAULT 0,
    `life_time`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `summon_end`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`elemental_id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- achievement
-- ============================================================
CREATE TABLE IF NOT EXISTS `achievement` (
    `char_id`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `ach_id`     INT UNSIGNED NOT NULL DEFAULT 0,
    `flag`       TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `time`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`, `ach_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- instance
-- ============================================================
CREATE TABLE IF NOT EXISTS `instance` (
    `instance_id` INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `name`        VARCHAR(32) NOT NULL DEFAULT '',
    `map`         VARCHAR(32) NOT NULL DEFAULT '',
    `create_time` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `owner_id`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `party_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `guild_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`instance_id`),
    KEY `owner_id` (`owner_id`),
    KEY `party_id` (`party_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- quest_db_dependencies (for quest progress tracking)
-- ============================================================
CREATE TABLE IF NOT EXISTS `quest_db_dependencies` (
    `quest_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `need_quest`  INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`quest_id`, `need_quest`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- skill_cooldown
-- ============================================================
CREATE TABLE IF NOT EXISTS `skill_cooldown` (
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    `tick`      BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`, `skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- cart
-- ============================================================
CREATE TABLE IF NOT EXISTS `cart` (
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`    INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`    INT NOT NULL DEFAULT 1,
    PRIMARY KEY (`char_id`, `nameid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- hotkey
-- ============================================================
CREATE TABLE IF NOT EXISTS `hotkey` (
    `char_id`  BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `idx`      TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id` INT UNSIGNED NOT NULL DEFAULT 0,
    `type`     TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `item_id`  INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`char_id`, `idx`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- sc_data (status changes)
-- ============================================================
CREATE TABLE IF NOT EXISTS `sc_data` (
    `id`        BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `type`      INT UNSIGNED NOT NULL DEFAULT 0,
    `tick`      BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `val1`      INT NOT NULL DEFAULT 0,
    `val2`      INT NOT NULL DEFAULT 0,
    `val3`      INT NOT NULL DEFAULT 0,
    `val4`      INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- clan
-- ============================================================
CREATE TABLE IF NOT EXISTS `clan` (
    `clan_id`   INT UNSIGNED NOT NULL AUTO_INCREMENT,
    `name`      VARCHAR(24) NOT NULL DEFAULT '',
    `leader_id` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `lv`        SMALLINT UNSIGNED NOT NULL DEFAULT 1,
    `exp`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `max_member` SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`clan_id`),
    UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- clan_member
-- ============================================================
CREATE TABLE IF NOT EXISTS `clan_member` (
    `clan_id`   INT UNSIGNED NOT NULL DEFAULT 0,
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `position`  TINYINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`clan_id`, `char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- booking_register / booking_data (party booking)
-- ============================================================
CREATE TABLE IF NOT EXISTS `booking_register` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `name`          VARCHAR(24) NOT NULL DEFAULT '',
    `msg`           VARCHAR(120) NOT NULL DEFAULT '',
    `job`           INT UNSIGNED NOT NULL DEFAULT 0,
    `level`         SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `map`           VARCHAR(32) NOT NULL DEFAULT '',
    `delete_date`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS `booking_data` (
    `id`        BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `leader_id` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `member_id` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `delete_date` BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `leader_id` (`leader_id`),
    KEY `member_id` (`member_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- autotrade
-- ============================================================
CREATE TABLE IF NOT EXISTS `autotrade` (
    `id`            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`       BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `name`          VARCHAR(36) NOT NULL DEFAULT '',
    `title`         VARCHAR(36) NOT NULL DEFAULT '',
    `map`           VARCHAR(32) NOT NULL DEFAULT '',
    `x`             SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `y`             SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    `price`         BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`        INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`        INT NOT NULL DEFAULT 1,
    `refine`        TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `card0`         SMALLINT NOT NULL DEFAULT 0,
    `card1`         SMALLINT NOT NULL DEFAULT 0,
    `card2`         SMALLINT NOT NULL DEFAULT 0,
    `card3`         SMALLINT NOT NULL DEFAULT 0,
    `expire_time`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- event_reward
-- ============================================================
CREATE TABLE IF NOT EXISTS `event_reward` (
    `id`        BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `char_id`   BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `nameid`    INT UNSIGNED NOT NULL DEFAULT 0,
    `amount`    INT NOT NULL DEFAULT 1,
    `time`      BIGINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    KEY `char_id` (`char_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- ============================================================
-- skill_homunculus / skill_mercenary / skill_elemental
-- ============================================================
CREATE TABLE IF NOT EXISTS `skill_homunculus` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `hom_id`      BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `lv`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `hom_skill` (`hom_id`, `skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS `skill_mercenary` (
    `id`          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `merc_id`     BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`    INT UNSIGNED NOT NULL DEFAULT 0,
    `lv`          SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `merc_skill` (`merc_id`, `skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS `skill_elemental` (
    `id`              BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    `elemental_id`    BIGINT UNSIGNED NOT NULL DEFAULT 0,
    `skill_id`        INT UNSIGNED NOT NULL DEFAULT 0,
    `lv`              SMALLINT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `elemental_skill` (`elemental_id`, `skill_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;