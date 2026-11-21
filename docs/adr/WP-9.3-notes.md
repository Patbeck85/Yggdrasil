# WP-9.3 — Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan

**Datum:** 2026-11-21
**Work Package:** WP-9.3 — Party, Guild, WoE 1.0/SE, Battleground, Duel, Clan
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/*, db/*)

### Bestehende DB-Typen (rathena-db::static_db::*)
Bereits vorhanden: `ItemId`, `ItemData`, `SkillId`, `SkillInf2`, etc.

### Neue DB-Typen & Logik (basierend auf vendor/rathena-ref/src/map/*)

#### Party (party.hpp / party.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `MAX_PARTY` | u16 | Maximale Party-Mitglieder (12) |
| `MAX_PARTY_BOOKING_JOBS` | u16 | 6 |
| `MAX_PARTY_BOOKING_RESULTS` | u16 | 10 |
| `party_member_data.sd` | ptr | Session reference |
| `party_member_data.hp` | u32 | HP für Refresh |
| `party_member_data.x, y` | u16 | Position |
| `party_data.party` | Party | Kern-Party-Daten |
| `party_data.data` | [PartyMemberData; MAX_PARTY] | Mitglieder |
| `party_data.itemc` | u8 | Item-Verteilungs-Position |
| `party_data.instance_id` | i32 | Instanz-ID |
| `party_data.state.monk/sg/snovice/tk` | bool | Klassenzustände |

**Party-Booking:**
- `party_booking_detail.level` (i16), `mapid` (i16), `job` ([i16; 6])
- `party_booking_ad_info.index` (u64), `charname` (String), `starttime` (i64), `p_detail`
- `party_booking_requirement.minimum_level` (u16), `maximum_level` (u16)

**Party-Antwort-Codes (implizit):** CREATE_OK, CREATE_FAILED, INVITE_OK, INVITE_FAILED, JOIN_OK, JOIN_FAILED, LEAVE_OK, EXPELLED, BROKEN

#### Guild (guild.hpp / guild.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `MAX_GUARDIANS` | u16 | Guardians + Emperium |
| `mmo_guild` | — | Kern-Guild-Daten (ID, Name, Level, Exp, Emblem, Master, etc.) |
| `guild_member` | — | Guild-Mitglied (AccountID, CharID, Position, Exp, etc.) |
| `guild_position` | — | Guild-Position (Idx, Mode, ExpMode, Name) |
| `guild_castle` | — | Schloss-Daten (ID, Name, Economy, Defense, etc.) |
| `guardian_data` | — | Guardian-Daten (Number, GuildID, EmblemID, GuardupLevel, Castle) |
| `MapGuild` | — | Map-seitige Guild mit Channel, InstanceID |

**Guild-Operationen:** CREATE, INVITE, REPLY_INVITE, LEAVE, WITHDRAW, EXPULSION, CHANGE_POSITION, CHANGE_NOTICE, CHANGE_EMBLEM, ALLIANCE, OPPOSITION, BREAK
**Guild-Emblem:** `change_emblem(len, data)`, `change_emblem_version(version)`
**Castle-Operations:** `guild_castledatasave`, `guild_castledataloadack`, `agit_start/end`, `agit2_start/end`, `agit3_start/end` (WoE 1.0/SE)

#### Battleground (battleground.hpp / battleground.cpp + battleground_db.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `MAX_BG_MEMBERS` | u16 | 30 |
| `s_battleground_member_data` | — | x, y, sd, afk, entry_point |
| `s_battleground_data` | — | id, members, cemetery, logout/die/active events |
| `s_battleground_team` | — | warp_x, warp_y, quit/death/active events, bg_id_var |
| `s_battleground_map` | — | id, mapindex, team1, team2, bgcallscript, isReserved |
| `s_battleground_queue` | — | queue_id, id, teama_members, teamb_members, required_players, max_players, accepted_players, state |
| `s_battleground_type` | — | id, name, required_players, max_players, min_lvl, max_lvl, maps, deserter_time, start_delay, solo, party, guild, job_restrictions |

**Queue-State:** SETUP, SETUP_DELAY, ACTIVE, ENDED
**Apply-ACK:** NONE, ACCEPT, QUEUE_FINISHED, INVALID_NAME, INVALID_APP, PLAYER_COUNT, PLAYER_LEVEL, DUPLICATE, RECONNECT, PARTYGUILD_LEADER, PLAYER_CLASS

#### Duel (duel.hpp / duel.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `duel.members_count` | i32 | |
| `duel.invites_count` | i32 | |
| `duel.max_players_limit` | i32 | |

**Duel-Operationen:** CREATE, INVITE, ACCEPT, REJECT, LEAVE, SHOWINFO

#### Clan (clan.hpp / clan.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `clan.id` | i32 | |
| `clan.name` | String | |

**Clan-Operationen:** MEMBER_JOIN, MEMBER_LEAVE, SEND_MESSAGE, RECV_MESSAGE

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic`).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i).copied()` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **Party-Ergebnis**: `PartyResult { success: bool, response: PartyResponse, party_id: u32 }`.
- **Guild-Ergebnis**: `GuildResult { success: bool, response: GuildResponse, guild_id: u32 }`.
- **Battleground-Ergebnis**: `BgResult { success: bool, response: BgResponse, queue_id: u32 }`.
- **Duel-Ergebnis**: `DuelResult { success: bool, response: DuelResponse, duel_id: u32 }`.
- **Clan-Ergebnis**: `ClanResult { success: bool, response: ClanResponse, clan_id: u32 }`.
- **Alle DB-Typen hängen nur von `rathena-common` und `rathena-db` ab** (azyklischer DAG gewahrt).
- **`rathena-map::social_systems`** hängt von `rathena-common` und `rathena-db` ab.

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::social_systems` -> `rathena-common` (EntityId), `rathena-db` (ItemId, SkillId, StaticDb)
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- Party: maximal MAX_PARTY (12) Mitglieder, MAX_PARTY_BOOKING_JOBS (6) Jobs, MAX_PARTY_BOOKING_RESULTS (10).
- Guild: WoE Agit (agit_start/end, agit2_start/end, agit3_start/end), Emblem-Version, Castle-Datenbank.
- Battleground: MAX_BG_MEMBERS (30), Queue-State (SETUP/SETUP_DELAY/ACTIVE/ENDED), Apply-ACK (13 Codes), JobRestrictions.
- Duel: max_players_limit, invite/accept/reject/leave Flow.
- Clan: Alliance-Count, Member-Join/Leave, Message-Send/Recv.
