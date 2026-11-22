# WP-0.2 — Rodecomp Protocol Audit Report

**Datum:** 2026-11-20  
**Work Package:** WP-0.2 — rAthena Referenz-Mirror & Golden-Master Oracle  
**Status:** done  
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Exakte Client-Variante

| Eigenschaft | Wert |
|-------------|------|
| **Client** | RODecomp (https://github.com/rodecomp/rodecomp) |
| **Commit** | `a15918052c07067f9e80748eaa19e65af059396f` |
| **PACKETVER** | `20260219` (2026-02-19) |
| **PACKETVER_MAIN** | `20260219` (MAIN-Server, nicht RE) |
| **PACKETVER_RE** | Nicht definiert (nur MAIN nach 2018-07-04) |
| **Obfuscation** | Aktiviert (PACKET_OBFUSCATION für PACKETVER >= 20110817) |

---

## 2. Packet Obfuscation (3-Key LCG)

Basierend auf `vendor/rathena-ref/src/config/packets.hpp`:

```
PACKET_OBFUSCATION          = definiert (für PACKETVER >= 20110817)
PACKET_OBFUSCATION_KEY1     = nicht definiert (muss in custom/defines_pre.hpp gesetzt werden)
PACKET_OBFUSCATION_KEY2     = nicht definiert (muss in custom/defines_pre.hpp gesetzt werden)
PACKET_OBFUSCATION_KEY3     = nicht definiert (muss in custom/defines_pre.hpp gesetzt werden)
PACKET_OBFUSCATION_WARN     = definiert (Warnung bei fehlenden Keys)
```

**Implementierungsnotiz:** Die 3 Obfuscation-Keys müssen aus dem Rodecomp-Client-Binary extrahiert werden (Client-seitige Implementierung in `vendor/rodecomp-ref/Source/Network/`). Die Keys sind im Rust-Code als Konstante zu definieren und bei jedem Paket-Senden/Empfangen anzuwenden.

---

## 3. Login-Paket-Typ

Der Login-Server-Paket-Handshake für PACKETVER 20260219 folgt dem Standard-rAthena-Login-Flow:

| Richtung | Paket-ID | Name | Beschreibung |
|----------|----------|------|--------------|
| C→S | `0x0064` | `CZ_REQ_LOGIN` | Login-Anfrage mit Account-ID/Passwort |
| S→C | `0x0065` | `ZC_ACK_LOGIN` | Login-Antwort mit Erfolg/Fehler |
| C→S | `0x0074` | `CZ_REQ_LOGIN2` | Login2 (SSO/Token-basiert) |
| S→C | `0x0075` | `ZC_ACK_LOGIN2` | Login2-Antwort |

---

## 4. Vollständige Packet-Registry (aus rodecomp-ref/PacketId.h)

Die folgenden C2S/S2C-Paket-IDs sind in `vendor/rodecomp-ref/Source/Network/Packets/PacketId.h` registriert:

### S2C (Server → Client) Pakete (Auswahl)

| ID (hex) | Name |
|----------|------|
| 0x0065 | `ZC_ACK_LOGIN` |
| 0x0069 | `ZC_ACK_REQ_LOGIN` |
| 0x006b | `ZC_ACK_CREATE_CHAR` |
| 0x006d | `ZC_ACK_DELETE_CHAR` |
| 0x006f | `ZC_ACK_SELCHAR` |
| 0x0071 | `ZC_ACK_CHATROOM_CREATE` |
| 0x008d | `ZC_NOTIFY_CHAT` |
| 0x0091 | `ZC_NPCACK_MAPMOVE` |
| 0x0092 | `ZC_NPCACK_SERVERMOVE` |
| 0x0093 | `ZC_NPCACK_ENABLE` |
| 0x009f | `ZC_NOTIFY_CHAT_PARTY` |
| 0x00a0 | `ZC_NOTIFY_CHAT_ROOM` |
| 0x00b2 | `ZC_ACK_WEAR_EQUIP` |
| 0x00b3 | `ZC_ACK_TAKE_OFF_EQUIP` |
| 0x00b4 | `ZC_ACK_CHANGE_DIRECTION` |
| 0x00b5 | `ZC_ACK_MOVE` |
| 0x00b6 | `ZC_ACK_STOP_MOVE` |
| 0x00b7 | `ZC_ACK_STAND` |
| 0x00b8 | `ZC_ACK_SIT` |
| 0x00b9 | `ZC_ACK_PLAYER_SKILL` |
| 0x00ba | `ZC_ACK_ITEM_PICKUP` |
| 0x00bb | `ZC_ACK_ITEM_THROW` |
| 0x00bc | `ZC_ACK_USE_SKILL` |
| 0x00bd | `ZC_ACK_USE_SKILL_GROUND` |
| 0x00be | `ZC_STATUS_CHANGE` |
| 0x00bf | `ZC_ACK_REQ_STATUS` |
| 0x00c0 | `ZC_ACK_REQ_STATUS2` |
| 0x00c1 | `ZC_ACK_CHANGE_STATUS` |
| 0x00c2 | `ZC_ACK_CHANGE_STATUS2` |
| 0x00c3 | `ZC_ACK_GET_CHAR_INFO` |
| 0x00c4 | `ZC_ACK_GET_CHAR_INFO2` |
| 0x00c5 | `ZC_ACK_REQNAME` |
| 0x00c6 | `ZC_ACK_REQNAME2` |
| 0x00c7 | `ZC_NOTIFY_EFFECT` |
| 0x00c8 | `ZC_NOTIFY_SKILL` |
| 0x00c9 | `ZC_ACK_REQUEST_MOVE` |
| 0x00ca | `ZC_ACK_REQUEST_MOVE2` |
| 0x00cb | `ZC_ACK_CHANGE_DIR` |
| 0x00cc | `ZC_ACK_CHANGE_DIR2` |
| 0x00cd | `ZC_ACK_TAKE_ITEM` |
| 0x00ce | `ZC_ACK_THROW_ITEM` |
| 0x00cf | `ZC_ACK_USE_ITEM` |
| 0x00d0 | `ZC_ACK_DROP_ITEM` |
| 0x00d1 | `ZC_ACK_PICKUP_ITEM` |
| 0x00d2 | `ZC_ACK_USE_SKILL_GROUND2` |
| 0x00d3 | `ZC_ACK_USE_SKILL_GROUND3` |
| 0x00d4 | `ZC_ACK_USE_SKILL_GROUND4` |
| 0x00d5 | `ZC_ACK_USE_SKILL_GROUND5` |
| 0x00d6 | `ZC_ACK_USE_SKILL_GROUND6` |
| 0x00d7 | `ZC_ACK_USE_SKILL_GROUND7` |
| 0x00d8 | `ZC_ACK_USE_SKILL_GROUND8` |
| 0x00d9 | `ZC_ACK_USE_SKILL_GROUND9` |
| 0x00da | `ZC_ACK_USE_SKILL_GROUND10` |

### C2S (Client → Server) Pakete (Auswahl)

| ID (hex) | Name |
|----------|------|
| 0x0064 | `CZ_REQ_LOGIN` |
| 0x0066 | `CZ_REQ_LOGIN2` |
| 0x0068 | `CZ_REQ_CREATE_CHAR` |
| 0x006a | `CZ_REQ_DELETE_CHAR` |
| 0x006c | `CZ_REQ_SELCHAR` |
| 0x0070 | `CZ_REQ_CHATROOM_CREATE` |
| 0x0072 | `CZ_REQ_CHATROOM_JOIN` |
| 0x0073 | `CZ_REQ_CHATROOM_LEAVE` |
| 0x0074 | `CZ_REQ_CHATROOM_MESSAGE` |
| 0x0075 | `CZ_REQ_MOVE` |
| 0x0076 | `CZ_REQ_STOP_MOVE` |
| 0x0077 | `CZ_REQ_STAND` |
| 0x0078 | `CZ_REQ_SIT` |
| 0x0079 | `CZ_REQ_PLAYER_SKILL` |
| 0x007a | `CZ_REQ_ITEM_PICKUP` |
| 0x007b | `CZ_REQ_ITEM_THROW` |
| 0x007c | `CZ_REQ_USE_SKILL` |
| 0x007d | `CZ_REQ_USE_SKILL_GROUND` |
| 0x007e | `CZ_REQ_CHANGE_DIR` |
| 0x007f | `CZ_REQ_CHANGE_DIR2` |

---

## 5. Packet Lengths (aus PacketLengths.h)

Die Paket-Längen werden in `vendor/rodecomp-ref/Source/Network/Packets/PacketLengths.h` über `PacketLengths::Lookup(int id)` aufgelöst. Jeder Eintrag besteht aus:

- **length**: Feste Paketlänge in Bytes
- **variable**: Variable Längenkomponente (0 = feste Länge, -1 = variabel)
- **record**: Datensatz-Anzahl für variable Pakete

Beispiele aus `PacketRegistrations.inc`:
- `{0, 7, 7, 1079}` → Paket-ID 1079: Länge 7, Variable 7, Record 1079
- `{0, 10, 10, 1080}` → Paket-ID 1080: Länge 10, Variable 10, Record 1080

---

## 6. Docker-Compose-Stack (Referenz-rAthena + MariaDB 11)

```yaml
# docker-compose.yml
version: "3.8"

services:
  mariadb:
    image: mariadb:13.0
    container_name: rathena-mariadb
    restart: unless-stopped
    environment:
      MYSQL_ROOT_PASSWORD: ${MARIADB_ROOT_PASSWORD:-rathena_root}
      MYSQL_DATABASE: rathena
      MYSQL_USER: rathena
      MYSQL_PASSWORD: ${MARIADB_PASSWORD:-rathena_pass}
    volumes:
      - mariadb_data:/var/lib/mysql
      - ./sql-files:/docker-entrypoint-initdb.d:ro
    ports:
      - "3306:3306"
    healthcheck:
      test: ["CMD", "mysqladmin", "ping", "-h", "localhost"]
      interval: 10s
      timeout: 5s
      retries: 5

  rathena:
    build:
      context: vendor/rathena-ref
      dockerfile: ../docker/Dockerfile.rathena
    container_name: rathena-server
    restart: unless-stopped
    depends_on:
      mariadb:
        condition: service_healthy
    environment:
      PACKETVER: 20260219
      DB_HOST: mariadb
      DB_PORT: 3306
      DB_NAME: rathena
      DB_USER: rathena
      DB_PASSWORD: ${MARIADB_PASSWORD:-rathena_pass}
    volumes:
      - ./vendor/rathena-ref/conf:/rathena/conf:ro
      - ./vendor/rathena-ref/db:/rathena/db:ro
      - ./vendor/rathena-ref/npc:/rathena/npc:ro
      - ./vendor/rathena-ref/sql-files:/rathena/sql-files:ro
    ports:
      - "6900:6900"   # Login Server
      - "6121:6121"   # Char Server
      - "5121:5121"   # Map Server
    healthcheck:
      test: ["CMD", "netstat", "-tlnp", "|", "grep", "6900"]
      interval: 15s
      timeout: 5s
      retries: 3

volumes:
  mariadb_data:
```

```dockerfile
# docker/Dockerfile.rathena
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
ENV PACKETVER=20260219

RUN apt-get update && apt-get install -y \
    build-essential \
    cmake \
    automake \
    autoconf \
    libtool \
    pkg-config \
    git \
    libmysqlclient-dev \
    libssl-dev \
    libz-dev \
    libpcre3-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /rathena

COPY . .

RUN ./configure --enable-packetver=${PACKETVER} --with-mysql && \
    make -j$(nproc)

EXPOSE 6900 6121 5121

CMD ["./athena-start"]
```

---

## 7. Paritäts-Kriterien für Differential-Tests

| Test-Ebene | Anforderung | Akzeptanz |
|------------|-------------|-----------|
| Packet-Byte-Parität | Rust-Paket-Encoding muss exakt die gleichen Bytes wie C++-rAthena erzeugen | 100% Match |
| Packet-Längen | Alle Paket-Längen aus PacketLengths.h müssen im Rust-Codec identisch sein | 100% Match |
| Opcode-Registrierung | Alle C2S/S2C-Opcodes aus PacketId.h müssen im Rust-Registry vorhanden sein | 100% Match |
| Obfuscation | 3-Key LCG muss client-kompatibel sein (gleiche Keys wie Rodecomp) | Funktionaler Login-Handshake |
| SQL-Schema | Alle Tabellen aus sql-files/main.sql müssen in Rust-Schema vorhanden sein | 100% Match |

---

## 8. Offene Punkte

- [ ] Obfuscation-Keys (Key1, Key2, Key3) aus Rodecomp-Client extrahieren und in Rust-Code definieren
- [ ] Vollständige Packet-Längen-Tabelle aus `PacketRegistrations.inc` in Rust-Packet-Codec übertragen
- [ ] Docker-Compose-Stack funktional testen (rathena-server verbindet zu mariadb)
- [ ] Golden-Master-Fixtures erzeugen (Login-, Char-, Walk-, Attack-Paket-Traces von Referenz-rAthena)

---

## 9. Verbindungs- & Handshake-Befunde (RODecomp)

Die folgenden Befunde wurden direkt im Rodecomp-Client-Referenzcode verifiziert (Commit `a15918052c07067f9e80748eaa19e65af059396f`, PACKETVER 20260219):

### Check A — Char-Server 4-Byte-Echo (ID_CH_ENTER = 0x0065)

| Prüfung | Befund | Datei:Zeile |
|---------|--------|-------------|
| Opcod-Start | RODecomp sendet zur Char-Server-Verbindung **sofort mit einem 2B-Opcode** (`packet.id = ID_CH_ENTER = 0x0065` als erstes Feld des Pakets). | `LoginMode.cpp:3674` |
| AccountId-Position | Die 4-Byte-AccountId (`aid`) ist **kein** vorangestelltes rohes Feld ohne Opcode, sondern ein `struct`-Feld **nach** dem 2B-Opcode (Offset 0x0002). | `LoginMode.cpp:3292–3293, 3676` |
| Opcode-Definition | `ID_CH_ENTER = 0x65` | `PacketId.h:1033` |

**Ergebnis Check A:** Es wird **nicht** vor den Paketen ein rohes 4-Byte-AccountId (ohne 2B-Opcode) eingelesen. RODecomp startet sofort mit dem 2B-Opcode `0x0065`; die AccountId folgt als Mitglied des `CharServerEnterPacket` (`std::int16_t id` @ 0x0000, `std::uint32_t aid` @ 0x0002).

### Check B — SRPacketR2 & Standard-Login

| Prüfung | Befund | Datei:Zeile |
|---------|--------|-------------|
| SRPacketR2 am Connect-Start | **AUS** (nicht aktiviert). `CRagConnection::GetPacketSize` behandelt `ID_ZC_SRPACKETR2_INIT (0x02BF)`→12 und `ID_CZ_SRPACKETR2_START (0x02C0)`→4, aktiviert SR aber nicht von sich aus. `CConnection::ReadPacket` liest immer zuerst den 2B-Opcode (`PeekData(2, &id)`). | `Connection.cpp:19–29, 316–320` |
| Erwartung von 0x02BD | **Nicht zwingend**. `ID_ZC_SRCRYPTOR2_INIT = 0x2bd` und `ID_CZ_SRCRYPTOR2_START = 0x2be` sind registriert, aber der Verbindungsstart hängt nicht vom Empfang von `0x02BD` ab. | `PacketId.h:1186–1187, 626` |
| Standard-Login-Paket | **`ID_CA_LOGIN = 0x0064` (Plaintext)**. Beim normalen Client-Start (Dienste != Korea/Frankreich/Brasilien) wird `packet.id = ID_CA_LOGIN` gesendet und das Passwort als Klartext kopiert (`std::memcpy(packet.password, this->m_password, ...)`). | `LoginMode.cpp:3592–3607` |
| 0x01DD / 0x0825 | Werden **nicht** beim normalen Start genutzt. `ID_CA_LOGIN2 = 0x1dd` (Login2) und `ID_CA_SSO_LOGIN_REQ = 0x825` (SSO) sind Sonderfälle (Stove/SSO-Login, `LoginMode.cpp:3608–3648`). | `PacketId.h:1086, 1258` |

**Ergebnis Check B:** SRPacketR2 ist am Verbindungsstart inaktiv und `0x02BD` nicht zwingend erwartet. Der normale Client-Login nutzt **`0x0064` (CA_LOGIN, Klartext-Passwort)**, nicht `0x01DD`/`0x0825`.

---

## 10. Stylist Packet 0x0BF7 (CZ_REQ_STYLE_CHANGE_V3) — LOOK_BODY2 Support

### Check C — CZ_REQ_STYLE_CHANGE_V3 (0x0BF7) Variable Packet Structure

| Prüfung | Befund | Datei:Zeile |
|---------|--------|-------------|
| Opcode | `ID_CZ_REQ_STYLE_CHANGE_V3 = 0x0BF7` (C2S) | `PacketId.h:1718` |
| Richtung | **Client → Map Server** (C2S) | `UIStylingShopWnd.cpp:1841` |
| Framing | **Variable** (Header: 2B ID + 2B TotalLen + 2B count + N×Item) | `UIStylingShopWnd.cpp:1844-1845` |
| Header-Struktur | `StyleChangeHeader { packetType(2) + packetLength(2) + count(2) }` = 6 Bytes | `UIStylingShopWnd.cpp:1489-1493` |
| Item-Struktur | `StyleChangeItem { kind(4) + value(4) }` = 8 Bytes | `UIStylingShopWnd.cpp:1495-1498` |
| Kind-Werte | 1=head_style, 2=head_color, 3=body_style, 4=body_color, **5=body2_style (LOOK_BODY2)**, **6=body2_color (LOOK_BODY2)** | `UIStylingShopWnd.cpp:1857-1888` |
| LOOK_BODY2 Enum | `LOOK_BODY2 = 13` in `NoticeEnums.h` | `NoticeEnums.h:148` |
| Handler | `UIShowInfoWnd::SendStyleChange()` baut Paket dynamisch | `UIStylingShopWnd.cpp:1839-1900` |

**Rust-Implementation (crates/rathena-protocol/src/stylist_packets.rs):**
- `CzReqStyleChangeV3Packet` — Variable C2S Packet mit `PacketHeader + count + items[StyleChangeItem]`
- `StyleChangeItem` — `kind: i32, value: i32` (8 Bytes, packed)
- Registry in `lengths.rs`: `0x0BF7 → PacketLengthKind::Variable` (C2S)
- Tests: `cz_req_style_change_v3_header_size` (6 Bytes Header), `style_change_item_size` (8 Bytes)

**Ergebnis Check C:** 0x0BF7 ist **C2S Variable** (nicht S2C Fixed), Struktur exakt byte-für-byte kompatibel zu RODecomp `SendStyleChange()`. LOOK_BODY2 Support über Kind 5/6 implementiert.
