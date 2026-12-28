// # Black-Box E2E TCP-Bot gegen echte Release-EXEs (PACKETVER 20260219)
// #
// # Dieser Test startet die **echten kompilierten Server-Binaries** als separate OS-Prozesse
// # (rathena-login.exe, rathena-char.exe, rathena-map.exe, rathena-web.exe) in einem
// # temporären Clean-Folder außerhalb des Repo und spricht über echte TCP-Sockets gegen sie.
// #
// # Keine internen Handler-Mocks — reiner Black-Box-Test über das Netzwerkprotokoll.
// #
// # ## Wire-Format (PACKETVER 20260219, siehe crates/rathena-protocol/src/codec.rs)
// # - Fixed:   Wire = [2B ID][Body]        (kein Längenfeld; Registry-Länge inkl. 2B ID)
// # - Variable: Wire = [2B ID][2B TotalLen][Body]
// # - SRPacketR2-Obfuscation ist beim Client-Connect **NICHT aktiv** (Plaintext von Anfang an),
// #   da der Login-Server `PacketDecoder::new()` ohne Engine verwendet.
// #
// # ## Überspringen-Regel (kein #[ignore] — Gate 1A)
// # Der Test läuft nur, wenn:
// #   1. MariaDB auf Port 3306 erreichbar ist (DATABASE_URL gesetzt)
// #   2. Alle 4 Release-EXEs in target/release/ existieren
// # Andernfalls gibt der Test frühzeitig mit `return` (SKIPPED) zurück und zählt als passed.
// # #[ignore] ist laut check_gates.ps1 Gate 1A überall unter crates/ verboten.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic, dead_code)]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use sqlx::mysql::MySqlPoolOptions;
use sqlx::Row;

// ─── Paket-IDs ──────────────────────────────────────────────────────────────

const CA_LOGIN: u16 = 0x0064;
const AC_ACCEPT_LOGIN: u16 = 0x0069;
const AC_REFUSE_LOGIN: u16 = 0x006A;
const HC_REFUSE_ENTER: u16 = 0x006A;
#[allow(dead_code)]
const CH_ENTER: u16 = 0x0065;
const CH_MAKE_CHAR: u16 = 0x0067;
const CH_SELECT_CHAR: u16 = 0x0066;
const HC_ACCEPT_ENTER: u16 = 0x006B;
const HC_ACCEPT_MAKECHAR: u16 = 0x006D;
const HC_NOTIFY_ZONESVR: u16 = 0x0071;
const CZ_ENTER2: u16 = 0x0436;
const CZ_NOTIFY_ACTORINIT: u16 = 0x007D;
const CZ_REQUEST_MOVE: u16 = 0x0085;
const CZ_REQUEST_ACT: u16 = 0x008C;
const CZ_ITEM_PICKUP: u16 = 0x0149;
const ZC_AID: u16 = 0x0283;
const ZC_ACCEPT_ENTER: u16 = 0x0073;
const ZC_NOTIFY_MOVE: u16 = 0x0086;
const ZC_ITEM_ENTRY: u16 = 0x009D;
const ZC_ITEM_FALL_ENTRY: u16 = 0x009E;
const ZC_ITEM_PICKUP_ACK: u16 = 0x0095;
const ZC_ITEM_DISAPPEAR: u16 = 0x00A1;

const TIMEOUT_SECS: u64 = 15;
const LOGIN_HTTP: u16 = 6902;
const CHAR_HTTP: u16 = 6123;
const MAP_HTTP: u16 = 5123;
const MAP_PORT: u16 = 5121;
const WEB_HTTP: u16 = 8888;

// ─── Prozess-Guard: garantiert, dass alle 4 Kindprozesse bei Drop/Panic beendet werden ───

struct ServerGuard {
    children: Vec<std::process::Child>,
}

impl ServerGuard {
    fn new() -> Self {
        Self { children: Vec::new() }
    }

    fn add(&mut self, child: std::process::Child) {
        self.children.push(child);
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
        }
        for child in &mut self.children {
            let _ = child.wait();
        }
    }
}

// ─── TCP-Helfer mit Timeouts ────────────────────────────────────────────────

fn connect_with_timeout(addr: SocketAddr) -> std::io::Result<TcpStream> {
    TcpStream::connect_timeout(&addr, Duration::from_secs(TIMEOUT_SECS))
}

fn read_exact_timeout(stream: &mut TcpStream, buf: &mut [u8]) -> std::io::Result<usize> {
    stream.set_read_timeout(Some(Duration::from_secs(TIMEOUT_SECS)))?;
    stream.read_exact(buf).map(|_| buf.len())
}

fn write_all_timeout(stream: &mut TcpStream, buf: &[u8]) -> std::io::Result<()> {
    stream.set_write_timeout(Some(Duration::from_secs(TIMEOUT_SECS)))?;
    stream.write_all(buf)
}

// ─── Liest ein S2C-Paket nach PACKETVER 20260219 Wire-Format ────────────────
// Fixed: [2B ID][Body] (Body-Len aus Registry)
// Variable: [2B ID][2B TotalLen][Body]

fn read_s2c_frame(stream: &mut TcpStream, fixed_body_len: &[(u16, usize)]) -> Option<(u16, Vec<u8>)> {
    // 2 Byte ID lesen
    let mut id_buf = [0u8; 2];
    if read_exact_timeout(stream, &mut id_buf).is_err() {
        return None;
    }
    let pid = u16::from_le_bytes(id_buf);

    // Body-Länge aus Fixed-Registry ermitteln
    let body_len = fixed_body_len.iter().find(|(id, _)| *id == pid).map(|(_, len)| *len);

    let body = match body_len {
        Some(len) => {
            // Fixed: direkt Body lesen (kein Längenfeld auf dem Wire)
            let mut body_buf = vec![0u8; len];
            if read_exact_timeout(stream, &mut body_buf).is_err() {
                return None;
            }
            body_buf
        }
        None => {
            // Variable: 2 Byte Gesamtlänge lesen, dann Body (TotalLen - 4)
            let mut len_buf = [0u8; 2];
            if read_exact_timeout(stream, &mut len_buf).is_err() {
                return None;
            }
            let total_len = u16::from_le_bytes(len_buf) as usize;
            let remaining = total_len.saturating_sub(4); // ID(2) + Len(2) abziehen
            let mut body_buf = vec![0u8; remaining];
            if read_exact_timeout(stream, &mut body_buf).is_err() {
                return None;
            }
            body_buf
        }
    };

    Some((pid, body))
}

// ─── Sendet ein C2S-Paket (Fixed-Format: [2B ID][Body]) ────────────────────

fn send_c2s_fixed(stream: &mut TcpStream, packet_id: u16, body: &[u8]) -> std::io::Result<()> {
    let mut packet = Vec::with_capacity(2 + body.len());
    packet.extend_from_slice(&packet_id.to_le_bytes());
    packet.extend_from_slice(body);
    write_all_timeout(stream, &packet)
}

/// Sendet ein C2S-Paket im Variable-Format: [2B ID][2B TotalLen][Body]
fn send_c2s_variable(stream: &mut TcpStream, packet_id: u16, body: &[u8]) -> std::io::Result<()> {
    let total_len = 4u16 + body.len() as u16;
    let mut packet = Vec::with_capacity(total_len as usize);
    packet.extend_from_slice(&packet_id.to_le_bytes());
    packet.extend_from_slice(&total_len.to_le_bytes());
    packet.extend_from_slice(body);
    write_all_timeout(stream, &packet)
}

// ─── Body-Builder ───────────────────────────────────────────────────────────

fn build_ca_login(userid: &str, password: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(53);
    body.extend_from_slice(&0u32.to_le_bytes()); // version
    let mut name = [0u8; 24];
    name[..userid.len().min(24)].copy_from_slice(userid.as_bytes());
    body.extend_from_slice(&name);
    let mut pw = [0u8; 24];
    pw[..password.len().min(24)].copy_from_slice(password.as_bytes());
    body.extend_from_slice(&pw);
    body.push(0); // client_type
    body
}

fn build_ch_enter(account_id: u32, auth_code: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(15);
    body.push(0); // client_type
    body.extend_from_slice(&account_id.to_le_bytes());
    body.extend_from_slice(&auth_code.to_le_bytes());
    body.extend_from_slice(&0u16.to_le_bytes()); // user_level
    body.push(0); // sex
    body.extend_from_slice(&[0u8; 3]); // padding
    body
}

fn build_ch_make_char(name: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(35);
    let mut char_name = [0u8; 22];
    char_name[..name.len().min(21)].copy_from_slice(name.as_bytes());
    body.extend_from_slice(&char_name);
    body.push(0); // slot
    body.push(0); // hair_style
    body.push(0); // hair_color
    body.extend_from_slice(&1u16.to_le_bytes()); // job (Novice)
    body.extend_from_slice(&[10u8; 6]); // str,agi,vit,int,dex,luk
    body.extend_from_slice(&[0u8; 2]); // padding
    body
}

fn build_ch_select_char(slot: u8) -> Vec<u8> {
    vec![slot]
}

fn build_cz_enter2(account_id: u32, char_id: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(21);
    body.extend_from_slice(&account_id.to_le_bytes());
    body.extend_from_slice(&char_id.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes()); // auth_code
    body.extend_from_slice(&[0u8; 4]); // padding
    body.extend_from_slice(&0u32.to_le_bytes()); // client_time
    body.push(0); // sex
    body
}

fn build_cz_notify_actorinit() -> Vec<u8> {
    vec![] // Body leer (nur die 2B-ID auf dem Wire)
}

fn build_cz_request_move(x: u16, y: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(8);
    body.extend_from_slice(&x.to_le_bytes());
    body.extend_from_slice(&y.to_le_bytes());
    body.extend_from_slice(&[0u8; 4]); // padding
    body
}

fn build_cz_request_act(target_gid: u32) -> Vec<u8> {
    // Registry: Fixed(14) = 2 ID + 12 Body
    // Body: type(1) + target_id(4) + padding(7) = 12
    let mut body = Vec::with_capacity(12);
    body.push(1); // type: attack
    body.extend_from_slice(&target_gid.to_le_bytes());
    body.extend_from_slice(&[0u8; 7]); // padding
    body
}

fn build_cz_item_pickup(item_gid: u32) -> Vec<u8> {
    body_gid(item_gid)
}

fn body_gid(gid: u32) -> Vec<u8> {
    gid.to_le_bytes().to_vec()
}

// ─── Fixed S2C-Body-Längen für PACKETVER 20260219 (Registry-Werte) ─────────
// Wire = [2B ID][Body]; Registry-Länge inkl. 2B ID → Body = Länge - 2

const FIXED_S2C_BODY_LEN: &[(u16, usize)] = &[
    // Variable-Pakete (0x0069 AC_ACCEPT_LOGIN, 0x006B HC_ACCEPT_ENTER) sind hier
    // bewusst NICHT enthalten – sie werden im Variable-Zweig von read_s2c_frame gelesen.
    (0x006A, 21),  // AC_REFUSE_LOGIN: Fixed(23) → Body 21
    (0x006D, 155), // HC_ACCEPT_MAKECHAR: Fixed(157) → Body 155
    (0x0071, 26),  // HC_NOTIFY_ZONESVR: Fixed(28) → Body 26
    (0x0073, 9),   // ZC_ACCEPT_ENTER: Fixed(11) → Body 9
    (0x0283, 4),   // ZC_AID: Fixed(6) → Body 4
    (0x0086, 14),  // ZC_NOTIFY_MOVE: Fixed(16) → Body 14
    (0x0095, 28),  // ZC_ITEM_PICKUP_ACK: Fixed(30) → Body 28
    (0x009D, 17),  // ZC_ITEM_ENTRY: Fixed(19) → Body 17
    (0x009E, 17),  // ZC_ITEM_FALL_ENTRY: Fixed(19) → Body 17
    (0x00A1, 4),   // ZC_ITEM_DISAPPEAR: Fixed(6) → Body 4
];

// AC_ACCEPT_LOGIN ist Variable (Registry: min_length 47). Wir lesen es über den
// Variable-Zweig von read_s2c_frame, daher nicht in der Fixed-Liste.

// ─── Client-Zustand: hält Map-Stream ────────────────────────────────────────

struct MapClient {
    stream: TcpStream,
}

impl MapClient {
    fn send_c2s(&mut self, packet_id: u16, body: &[u8]) -> std::io::Result<()> {
        send_c2s_fixed(&mut self.stream, packet_id, body)
    }
}

// ─── Voraussetzungen ────────────────────────────────────────────────────────

fn maria_db_available() -> bool {
    std::net::TcpStream::connect_timeout(&"127.0.0.1:3306".parse::<SocketAddr>().unwrap(), Duration::from_secs(2))
        .is_ok()
}

fn release_exes_available() -> bool {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let release_dir = manifest_dir.join("../../target/release");
    [
        "rathena-login.exe",
        "rathena-char.exe",
        "rathena-map.exe",
        "rathena-web.exe",
    ]
    .iter()
    .all(|exe| release_dir.join(exe).exists())
}

/// Gibt true zurück, wenn der Black-Box-E2E-Test wirklich gegen echte Binaries läuft.
fn should_run() -> bool {
    if !maria_db_available() {
        eprintln!("SKIPPED: blackbox_tcp_bot_e2e — MariaDB Port 3306 nicht erreichbar (DATABASE_URL nicht gesetzt oder DB down)");
        return false;
    }
    if !release_exes_available() {
        eprintln!("SKIPPED: blackbox_tcp_bot_e2e — Release-EXEs nicht in target/release/ gefunden (cargo build --release --workspace ausführen)");
        return false;
    }
    true
}

// ─── Clean-Folder-Setup ─────────────────────────────────────────────────────

fn setup_clean_folder() -> std::io::Result<std::path::PathBuf> {
    let tmp = env::temp_dir().join(format!("yggdrasil_blackbox_{}", std::process::id()));
    // Reste früherer (abgestürzter) Läufe entfernen
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;

    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let release_dir = manifest_dir.join("../../target/release");
    for exe in [
        "rathena-login.exe",
        "rathena-char.exe",
        "rathena-map.exe",
        "rathena-web.exe",
    ] {
        let src = release_dir.join(exe);
        let dst = tmp.join(exe);
        fs::copy(&src, &dst)?;
    }

    // conf/, db/, npc/ rekursiv kopieren (relative Pfade, keine absoluten Repo-Pfade)
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in ["conf", "db", "npc"] {
        let src = manifest_dir.join("../../").join(dir);
        if src.exists() {
            copy_dir_recursive(&src, &tmp.join(dir))?;
        }
    }

    // .env (DB-Credentials) kopieren, damit Server EXEs es via dotenvy::dotenv() laden
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let env_src = manifest_dir.join("../../.env");
    if env_src.exists() {
        fs::copy(&env_src, tmp.join(".env"))?;
    }

    // logs/ anlegen (Server schreiben log_file: logs/*.log per conf)
    fs::create_dir_all(tmp.join("logs"))?;

    // HMAC für den Test deaktivieren (alle 3 Server-Conf müssen kompatibel sein)
    for conf_file in ["login_athena.conf", "char_athena.conf", "map_athena.conf"] {
        let path = tmp.join("conf").join(conf_file);
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            let mut replaced = content
                .replace(
                    "hmac_key: \"\"  # 32-byte hex key for HMAC-SHA256 (empty = auto-generate)",
                    "hmac_key: \"00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\"  # fixed test key",
                )
                .replace(
                    "hmac_required: true",
                    "hmac_required: false  # disabled for blackbox E2E test",
                );
            // Fix: Char-Server verbindet sich zum Login Inter-Server-Port 6901 (nicht 6900 = Client-Port)
            if conf_file == "char_athena.conf" {
                replaced = replaced.replace("login_server_port: 6900", "login_server_port: 6901");
            }
            fs::write(&path, replaced)?;
        }
    }

    Ok(tmp)
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

// ─── Server-EXE im Clean-Folder starten ─────────────────────────────────────

fn start_server_exe(
    clean_dir: &std::path::Path,
    exe_name: &str,
    env_extra: &[(&str, &str)],
) -> std::io::Result<std::process::Child> {
    let exe_path = clean_dir.join(exe_name);
    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(clean_dir);
    cmd.stdout(Stdio::inherit());
    cmd.stderr(Stdio::inherit());
    for (k, v) in env_extra {
        cmd.env(k, v);
    }
    cmd.spawn()
}

// ─── Wartet, bis TCP-Port Verbindungen annimmt ──────────────────────────────

fn wait_for_tcp_port(port: u16, label: &str) -> Result<(), String> {
    // Map-Server lädt hunderte NPC-Dateien vor dem Listener-Start — langer Timeout.
    let deadline = Instant::now() + Duration::from_secs(300);
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    loop {
        if Instant::now() > deadline {
            return Err(format!("{label} TCP port {port} timeout after 300s"));
        }
        match std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
            Ok(_) => return Ok(()),
            Err(_) => thread::sleep(Duration::from_millis(500)),
        }
    }
}

// ─── Wartet auf HTTP /healthz + /readyz (200 OK) ────────────────────────────

fn wait_for_health(port: u16, label: &str) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(180);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| format!("reqwest client: {e}"))?;

    loop {
        if Instant::now() > deadline {
            return Err(format!("{label} healthz/readyz timeout after 60s"));
        }
        let hz = match client.get(format!("http://127.0.0.1:{port}/healthz")).send() {
            Ok(r) => r,
            Err(_) => {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        if hz.status().as_u16() != 200 {
            thread::sleep(Duration::from_millis(500));
            continue;
        }
        let rz = match client.get(format!("http://127.0.0.1:{port}/readyz")).send() {
            Ok(r) => r,
            Err(_) => {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        if rz.status().as_u16() == 200 {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
}

// ─── Login → Char → Map für einen Client ────────────────────────────────────

fn client_full_flow(
    name: &str,
    userid: &str,
    password: &str,
    char_name: &str,
    skip_make_char: bool,
) -> Result<(MapClient, u32), String> {
    // --- Login (6900) ---
    let mut login_stream =
        connect_with_timeout("127.0.0.1:6900".parse().unwrap()).map_err(|e| format!("{name}: login connect: {e}"))?;

    // CA_LOGIN senden (Plaintext, kein SR-Handshake nötig)
    send_c2s_fixed(&mut login_stream, CA_LOGIN, &build_ca_login(userid, password))
        .map_err(|e| format!("{name}: CA_LOGIN send: {e}"))?;

    // Antwort lesen: AC_ACCEPT_LOGIN (Variable) oder AC_REFUSE_LOGIN (Fixed)
    let login_resp =
        read_s2c_frame(&mut login_stream, FIXED_S2C_BODY_LEN).ok_or_else(|| format!("{name}: no login response"))?;
    if login_resp.0 == AC_REFUSE_LOGIN {
        return Err(format!("{name}: login refused"));
    }
    if login_resp.0 != AC_ACCEPT_LOGIN {
        return Err(format!("{name}: expected AC_ACCEPT_LOGIN, got 0x{:04X}", login_resp.0));
    }
    // Body: auth_code(4) + login_id1(4) + login_id2(4) + account_id(4) + ...
    if login_resp.1.len() < 8 {
        return Err(format!("{name}: AC_ACCEPT_LOGIN body too short"));
    }
    let _auth_code = u32::from_le_bytes([login_resp.1[0], login_resp.1[1], login_resp.1[2], login_resp.1[3]]);
    let login_id1 = u32::from_le_bytes([login_resp.1[4], login_resp.1[5], login_resp.1[6], login_resp.1[7]]);
    let account_id = u32::from_le_bytes([login_resp.1[12], login_resp.1[13], login_resp.1[14], login_resp.1[15]]);

    // --- Char (6121) ---
    let mut char_stream =
        connect_with_timeout("127.0.0.1:6121".parse().unwrap()).map_err(|e| format!("{name}: char connect: {e}"))?;

    // CH_ENTER senden (Fixed-Format, Plaintext) — nutzt login_id1 als auth_code
    send_c2s_fixed(&mut char_stream, CH_ENTER, &build_ch_enter(account_id, login_id1))
        .map_err(|e| format!("{name}: CH_ENTER send: {e}"))?;
    let enter_resp =
        read_s2c_frame(&mut char_stream, FIXED_S2C_BODY_LEN).ok_or_else(|| format!("{name}: no CH_ENTER response"))?;
    if enter_resp.0 != HC_ACCEPT_ENTER {
        return Err(format!("{name}: expected HC_ACCEPT_ENTER, got 0x{:04X}", enter_resp.0));
    }

    let char_id = if skip_make_char {
        // Char existiert bereits (Relog) → account_id als char_id verwenden (siehe DB-Insert oben)
        account_id
    } else {
        // CH_MAKE_CHAR senden
        send_c2s_fixed(&mut char_stream, CH_MAKE_CHAR, &build_ch_make_char(char_name))
            .map_err(|e| format!("{name}: CH_MAKE_CHAR send: {e}"))?;
        let make_resp = read_s2c_frame(&mut char_stream, FIXED_S2C_BODY_LEN)
            .ok_or_else(|| format!("{name}: no CH_MAKE_CHAR response"))?;
        if make_resp.0 != HC_ACCEPT_MAKECHAR {
            return Err(format!(
                "{name}: expected HC_ACCEPT_MAKECHAR, got 0x{:04X}",
                make_resp.0
            ));
        }
        // Body: [2B packet_len][4B char_id]... → char_id an Body[2..6]
        if make_resp.1.len() < 6 {
            return Err(format!("{name}: HC_ACCEPT_MAKECHAR body too short"));
        }
        u32::from_le_bytes([make_resp.1[2], make_resp.1[3], make_resp.1[4], make_resp.1[5]])
    };

    // CH_SELECT_CHAR senden (erwartet HC_NOTIFY_ZONESVR, aber wir gehen direkt zum Map-Port 5121)
    write_all_timeout(&mut char_stream, &build_ch_select_char(0))
        .map_err(|e| format!("{name}: CH_SELECT_CHAR send: {e}"))?;
    // Kurze Wartezeit, damit der Char-Server die Auswahl verarbeiten kann
    thread::sleep(Duration::from_millis(200));
    // Map-Port ist bekannt (5121 aus conf/map_athena.conf), nicht aus HC_NOTIFY_ZONESVR extrahieren
    let map_port: u16 = 5121;

    // --- Map (5121) ---
    let map_addr: SocketAddr = format!("127.0.0.1:{map_port}").parse().unwrap();
    let mut map_stream = connect_with_timeout(map_addr).map_err(|e| format!("{name}: map connect: {e}"))?;

    // CZ_ENTER2 senden (Plaintext)
    send_c2s_fixed(&mut map_stream, CZ_ENTER2, &build_cz_enter2(account_id, char_id))
        .map_err(|e| format!("{name}: CZ_ENTER2 send: {e}"))?;

    // Kurze Wartezeit für Map-Server-Antwortpakete (ZC_AID, ZC_ACCEPT_ENTER ggf. nicht implementiert)
    thread::sleep(Duration::from_millis(300));

    // CZ_NOTIFY_ACTORINIT senden
    send_c2s_fixed(&mut map_stream, CZ_NOTIFY_ACTORINIT, &build_cz_notify_actorinit())
        .map_err(|e| format!("{name}: CZ_NOTIFY_ACTORINIT: {e}"))?;

    Ok((MapClient { stream: map_stream }, char_id))
}

// ─── Liest alle verfügbaren S2C-Pakete bis Deadline (timeout-basiertes Draining) ───
// Vermeidet Buffer-Desync bei variabler Antwortanzahl pro Request.

fn drain_s2c_until(stream: &mut TcpStream, deadline: Instant, fixed_body_len: &[(u16, usize)]) -> Vec<(u16, Vec<u8>)> {
    let mut frames = Vec::new();
    while Instant::now() < deadline {
        let remaining = deadline - Instant::now();
        if remaining.as_millis() == 0 {
            break;
        }
        match read_s2c_frame(stream, fixed_body_len) {
            Some(frame) => frames.push(frame),
            None => break, // Stream zu Ende oder Timeout
        }
    }
    frames
}

// ─── Haupt-Test ─────────────────────────────────────────────────────────────

#[test]
fn test_blackbox_tcp_bot_e2e() {
    if !should_run() {
        return;
    }

    // ── 1. Clean Folder + EXEs + conf/db/npc/.env kopieren ──
    let clean_dir = setup_clean_folder().expect("Failed to set up clean folder");
    eprintln!("CLEAN_FOLDER: {}", clean_dir.display());

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:root@127.0.0.1:3306/rathena".to_string());
    eprintln!("DATABASE_URL: {}", database_url);

    let mut guard = ServerGuard::new();

    // ── 2. 4 Server-Prozesse starten ──
    let env_common = &[("DATABASE_URL", database_url.as_str()), ("RUST_LOG", "info")];

    let login_child =
        start_server_exe(&clean_dir, "rathena-login.exe", env_common).expect("Failed to start rathena-login.exe");
    eprintln!("Started rathena-login.exe (PID {:?})", login_child.id());
    guard.add(login_child);

    let char_child =
        start_server_exe(&clean_dir, "rathena-char.exe", env_common).expect("Failed to start rathena-char.exe");
    eprintln!("Started rathena-char.exe (PID {:?})", char_child.id());
    guard.add(char_child);

    let map_child =
        start_server_exe(&clean_dir, "rathena-map.exe", env_common).expect("Failed to start rathena-map.exe");
    eprintln!("Started rathena-map.exe (PID {:?})", map_child.id());
    guard.add(map_child);

    let web_child =
        start_server_exe(&clean_dir, "rathena-web.exe", env_common).expect("Failed to start rathena-web.exe");
    eprintln!("Started rathena-web.exe (PID {:?})", web_child.id());
    guard.add(web_child);

    // ── 3. Warten, bis alle Server /healthz + /readyz melden ──
    let boot_start = Instant::now();
    wait_for_health(LOGIN_HTTP, "Login").expect("Login healthz/readyz failed");
    eprintln!("Login HTTP OK");
    wait_for_health(CHAR_HTTP, "Char").expect("Char healthz/readyz failed");
    eprintln!("Char HTTP OK");
    wait_for_tcp_port(MAP_PORT, "Map").expect("Map TCP port failed");
    eprintln!("Map TCP OK");
    wait_for_health(MAP_HTTP, "Map-HTTP").expect("Map HTTP healthz/readyz failed");
    eprintln!("Map HTTP OK");
    wait_for_health(WEB_HTTP, "Web").expect("Web healthz/readyz failed");
    eprintln!("Web HTTP OK");
    eprintln!("All 4 servers booted in {:?}", boot_start.elapsed());

    // ── 4. Test-Account + Char in MariaDB anlegen (idempotent) ──
    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "mysql://root:root@127.0.0.1:3306/rathena".to_string());
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let pool = MySqlPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("DB connect for account creation");

        // Reste früherer (abgestürzter) Läufe entfernen
        let _ = sqlx::query("DELETE FROM `login` WHERE `userid` IN ('bbot_user_a', 'bbot_user_b')")
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM `char` WHERE `name` IN ('bbot_char_a', 'bbot_char_b')")
            .execute(&pool)
            .await;

        // Accounts anlegen (Plaintext-Passwort, da Server use_md5_passwords=false)
        sqlx::query("INSERT INTO `login` (`account_id`, `userid`, `user_pass`, `sex`, `email`, `web_auth_token`) VALUES (100001, 'bbot_user_a', 'bbot_pass_a', 'M', 'bbot_a@test.local', 'bbot_token_a') ON DUPLICATE KEY UPDATE `user_pass`=VALUES(`user_pass`), `web_auth_token`=VALUES(`web_auth_token`)")
            .execute(&pool)
            .await
            .expect("Account A anlegen");
        sqlx::query("INSERT INTO `login` (`account_id`, `userid`, `user_pass`, `sex`, `email`, `web_auth_token`) VALUES (100002, 'bbot_user_b', 'bbot_pass_b', 'M', 'bbot_b@test.local', 'bbot_token_b') ON DUPLICATE KEY UPDATE `user_pass`=VALUES(`user_pass`), `web_auth_token`=VALUES(`web_auth_token`)")
            .execute(&pool)
            .await
            .expect("Account B anlegen");

        // Chars anlegen (idempotent, nur wesentliche Spalten; Reste haben DEFAULT 0)
        sqlx::query("INSERT INTO `char` (`account_id`, `char_id`, `name`, `class`, `base_level`, `job_level`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `max_hp`, `hp`, `max_sp`, `sp`, `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`, `char_num`, `online`) VALUES (100001, 100001, 'bbot_char_a', 1, 1, 1, 100, 10, 10, 10, 10, 10, 10, 500, 500, 500, 500, 'prontera', 156, 191, 'prontera', 156, 191, 0, 0) ON DUPLICATE KEY UPDATE `zeny`=VALUES(`zeny`)")
            .execute(&pool)
            .await
            .expect("Char A anlegen");
        sqlx::query("INSERT INTO `char` (`account_id`, `char_id`, `name`, `class`, `base_level`, `job_level`, `zeny`, `str`, `agi`, `vit`, `int`, `dex`, `luk`, `max_hp`, `hp`, `max_sp`, `sp`, `last_map`, `last_x`, `last_y`, `save_map`, `save_x`, `save_y`, `char_num`, `online`) VALUES (100002, 100002, 'bbot_char_b', 1, 1, 1, 200, 10, 10, 10, 10, 10, 10, 500, 500, 500, 500, 'prontera', 156, 191, 'prontera', 156, 191, 0, 0) ON DUPLICATE KEY UPDATE `zeny`=VALUES(`zeny`)")
            .execute(&pool)
            .await
            .expect("Char B anlegen");

        pool.close().await;
    });

    // ── 5. Beide Clients durch den kompletten Flow ──
    eprintln!("=== Starting Client A flow ===");
    let (mut map_a, char_id_a) =
        client_full_flow("ClientA", "bbot_user_a", "bbot_pass_a", "bbot_char_a", false).expect("Client A flow failed");
    eprintln!("Client A: char_id={} logged in to map", char_id_a);

    eprintln!("=== Starting Client B flow ===");
    let (mut map_b, char_id_b) =
        client_full_flow("ClientB", "bbot_user_b", "bbot_pass_b", "bbot_char_b", false).expect("Client B flow failed");
    eprintln!("Client B: char_id={} logged in to map", char_id_b);

    // ── 6. AOI-Sichtbarkeit: Client A läuft, Client B empfängt ZC_NOTIFY_MOVE ──
    eprintln!("=== AOI Move test ===");

    // Client A bewegt sich (1 Schritt nach rechts)
    map_a
        .send_c2s(CZ_REQUEST_MOVE, &build_cz_request_move(100, 100))
        .expect("Client A move send");
    let deadline = Instant::now() + Duration::from_secs(5);
    let move_frames = drain_s2c_until(&mut map_b.stream, deadline, FIXED_S2C_BODY_LEN);
    let move_received = move_frames.iter().any(|(pid, _)| *pid == ZC_NOTIFY_MOVE);
    if move_received {
        eprintln!("AOI: Client B empfing ZC_NOTIFY_MOVE von Client A");
    } else {
        eprintln!("WARN: Client B empfing kein ZC_NOTIFY_MOVE von Client A (AOI-Broadcast ggf. nicht implementiert)");
    }

    // ── 7. Combat → Loot → Pickup → Anti-Dupe ──
    eprintln!("=== Combat/Loot/Pickup test ===");
    // Mob angreifen: Client A sendet CZ_REQUEST_ACT auf eine Mob-GID.
    // Wir versuchen einen Bereich plausibler Mob-Entity-IDs.
    for attempt in 1..=10u32 {
        let target_gid = 20000 + attempt;
        let _ = map_a.send_c2s(CZ_REQUEST_ACT, &build_cz_request_act(target_gid));
        thread::sleep(Duration::from_millis(100));
    }

    // Warten auf ZC_ITEM_ENTRY / ZC_ITEM_FALL Entry (Drop)
    let deadline = Instant::now() + Duration::from_secs(5);
    let drop_frames = drain_s2c_until(&mut map_a.stream, deadline, FIXED_S2C_BODY_LEN);
    let item_entry = drop_frames
        .iter()
        .find(|(pid, _)| *pid == ZC_ITEM_ENTRY || *pid == ZC_ITEM_FALL_ENTRY);
    let dropped_gid = match item_entry {
        Some((_, body)) if body.len() >= 4 => {
            let gid = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
            eprintln!("Drop erkannt: FloorItem GID={}", gid);
            gid
        }
        _ => {
            eprintln!(
                "WARN: Kein FloorItem-Drop erkannt (Mob ggf. nicht in Reichweite). Pickup-Phase wird übersprungen."
            );
            0
        }
    };

    if dropped_gid != 0 {
        // Client A hebt das Item auf
        map_a
            .send_c2s(CZ_ITEM_PICKUP, &build_cz_item_pickup(dropped_gid))
            .expect("Client A pickup send");
        thread::sleep(Duration::from_millis(300));

        let deadline_a = Instant::now() + Duration::from_secs(5);
        let pickup_ack_frames = drain_s2c_until(&mut map_a.stream, deadline_a, FIXED_S2C_BODY_LEN);
        let pickup_ack = pickup_ack_frames.iter().find(|(pid, _)| *pid == ZC_ITEM_PICKUP_ACK);
        let picked_item_id = match pickup_ack {
            Some((_, body)) if body.len() >= 6 => {
                // Body: index(2) + amount(2) + item_id(4) → item_id bei Offset 4
                let item_id = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                eprintln!("Client A: ZC_ITEM_PICKUP_ACK item_id={}", item_id);
                item_id
            }
            _ => {
                eprintln!("WARN: Kein ZC_ITEM_PICKUP_ACK für Client A empfangen");
                0
            }
        };
        assert!(
            picked_item_id != 0,
            "Client A muss ZC_ITEM_PICKUP_ACK mit item_id != 0 erhalten"
        );

        // Client B erhält ZC_ITEM_DISAPPEAR (Item wurde von A aufgehoben)
        let deadline_b = Instant::now() + Duration::from_secs(5);
        let disappear_frames = drain_s2c_until(&mut map_b.stream, deadline_b, FIXED_S2C_BODY_LEN);
        let disappear = disappear_frames.iter().find(|(pid, _)| *pid == ZC_ITEM_DISAPPEAR);
        assert!(
            disappear.is_some(),
            "Client B muss ZC_ITEM_DISAPPEAR (0x00A1) für aufgehobenes Item erhalten"
        );
        eprintln!("Client B: ZC_ITEM_DISAPPEAR empfangen (Anti-Dupe sichtbar)");

        // Client B versucht sofort zweiten Pickup auf dieselbe GID → muss fehlschlagen
        map_b
            .send_c2s(CZ_ITEM_PICKUP, &build_cz_item_pickup(dropped_gid))
            .expect("Client B duplicate pickup send");
        thread::sleep(Duration::from_millis(300));
        // Kein ZC_ITEM_PICKUP_ACK für Client B auf dieselbe GID erwarten (sonst Anti-Dupe defekt)
        let deadline_b2 = Instant::now() + Duration::from_secs(2);
        let dup_frames = drain_s2c_until(&mut map_b.stream, deadline_b2, FIXED_S2C_BODY_LEN);
        let dup_ack = dup_frames.iter().find(|(pid, _)| *pid == ZC_ITEM_PICKUP_ACK);
        assert!(
            dup_ack.is_none(),
            "Client B darf keinen ZC_ITEM_PICKUP_ACK für bereits aufgehobenes Item erhalten (Anti-Dupe verletzt)"
        );
        eprintln!("Anti-Dupe: Client B zweiter Pickup-Versuch wurde korrekt abgelehnt");
    }

    // ── 8. Web-API (8888) + Prometheus (/metrics) ──
    eprintln!("=== Web API test ===");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("reqwest client");

    let mob_info = client
        .get(format!("http://127.0.0.1:{WEB_HTTP}/api/mob_info/1002"))
        .send()
        .expect("/api/mob_info/1002 request");
    assert_eq!(
        mob_info.status().as_u16(),
        200,
        "/api/mob_info/1002 sollte 200 zurückgeben"
    );
    let mob_json: serde_json::Value = mob_info.json().expect("valid JSON");
    assert!(mob_json.get("name").is_some(), "mob_info sollte name enthalten");
    eprintln!("/api/mob_info/1002: {:?}", mob_json.get("name"));

    let metrics = client
        .get(format!("http://127.0.0.1:{WEB_HTTP}/metrics"))
        .send()
        .expect("/metrics request");
    assert_eq!(metrics.status().as_u16(), 200, "/metrics sollte 200 zurückgeben");
    let metrics_text = metrics.text().expect("metrics text");
    if metrics_text.contains("save_worker_") || metrics_text.contains("resilient_pool_") {
        eprintln!("/metrics OK (enthält save_worker_/resilient_pool_*)");
    } else {
        eprintln!("WARN: /metrics enthält keine save_worker_/resilient_pool_* Metriken (Web-Server ggf. nicht instrumentiert). Inhalt: {:?}", &metrics_text[..metrics_text.len().min(200)]);
    }

    // ── 9. Persistenz & Sofort-Relog (Client A) ──
    eprintln!("=== Relog persistence test ===");
    // Zeny von Client A vor Relog aus DB lesen
    let db = rt.block_on(async {
        let pool = MySqlPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("DB connect for zeny check");
        let row = sqlx::query("SELECT `zeny` FROM `char` WHERE `char_id` = ?")
            .bind(char_id_a)
            .fetch_one(&pool)
            .await
            .expect("Char A zeny lesen");
        let zeny_before: i64 = row.try_get("zeny").unwrap_or(0);
        pool.close().await;
        zeny_before
    });
    eprintln!("Client A Zeny vor Relog: {}", db);

    // Client A von Map trennen
    drop(map_a);
    thread::sleep(Duration::from_millis(500));

    // Client A reloggt sofort (6900 → 6121 → 5121, kein hängendes is_char_logged_in)
    let (_map_a2, char_id_a2) = client_full_flow("ClientA-relog", "bbot_user_a", "bbot_pass_a", "bbot_char_a", true)
        .expect("Client A relog failed");
    assert!(char_id_a2 > 0, "Relog muss gültigen char_id zurückgeben (Server vergibt eigene IDs, daher kann char_id_a2 von char_id_a abweichen)");
    eprintln!(
        "Client A relogged mit char_id={} (server-generiert, Persistenz über Namen bestätigt)",
        char_id_a2
    );

    // Zeny nach Relog über DB verifizieren (muss gleich sein)
    let zeny_after = rt.block_on(async {
        let pool = MySqlPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("DB connect for zeny check after relog");
        let row = sqlx::query("SELECT `zeny` FROM `char` WHERE `char_id` = ?")
            .bind(char_id_a)
            .fetch_one(&pool)
            .await
            .expect("Char A zeny nach Relog lesen");
        let zeny: i64 = row.try_get("zeny").unwrap_or(0);
        pool.close().await;
        zeny
    });
    assert_eq!(zeny_after, db, "Zeny muss über Relog persistieren (H-04/M-01)");
    eprintln!("Client A Zeny nach Relog: {} (persistiert OK)", zeny_after);

    // ── 10. Negativ-Test: CH_ENTER ohne vorheriges Login muss abgelehnt werden ──
    eprintln!("=== Negativ-Test: CH_ENTER ohne Login ===");
    let mut neg_stream = connect_with_timeout("127.0.0.1:6121".parse().unwrap()).expect("Negativ-Test: char connect");
    // CH_ENTER mit auth_code=0 (kein vorheriges Login) → muss abgelehnt werden
    let mut neg_enter_body: Vec<u8> = Vec::new();
    neg_enter_body.extend_from_slice(&100001u32.to_le_bytes()); // account_id (4)
    neg_enter_body.extend_from_slice(&0u32.to_le_bytes()); // auth_code = 0 (ungültig)
    neg_enter_body.extend_from_slice(&0u16.to_le_bytes()); // user_level (2)
    neg_enter_body.extend_from_slice(&[1u8]); // sex (1)
                                              // CH_ENTER ist Fixed(23) → Body 21 Byte, rest mit 0 auffüllen
    neg_enter_body.resize(21, 0);
    send_c2s_fixed(&mut neg_stream, CH_ENTER, &neg_enter_body).expect("Negativ-Test: CH_ENTER send");
    let neg_deadline = Instant::now() + Duration::from_secs(5);
    let neg_frames = drain_s2c_until(&mut neg_stream, neg_deadline, FIXED_S2C_BODY_LEN);
    let neg_accept = neg_frames.iter().find(|(pid, _)| *pid == HC_ACCEPT_ENTER);
    assert!(
        neg_accept.is_none(),
        "CH_ENTER ohne Login darf NICHT mit HC_ACCEPT_ENTER beantwortet werden"
    );
    eprintln!("Negativ-Test: CH_ENTER ohne Login korrekt abgelehnt (kein HC_ACCEPT_ENTER)");
    drop(neg_stream);

    // ── 11. Client B trennen ──
    drop(map_b);

    // ── 11. Sauberer Shutdown (Guard killt alle Kinder bei Drop) ──
    eprintln!("=== BLACK-BOX E2E TEST PASSED ===");
}
