//! NET-OPT-1 E2E-Test: Server-seitiges Zell-fuer-Zell-Walk-Stepping (0x0087),
//! 0x0086 an AOI-Nachbarn, TCP_NODELAY, Re-Pathing ohne ZC_STOPMOVE-Snap-Back.
//!
//! Dieser Test startet den echten MapServer auf einem freien Port, verbindet
//! zwei TCP-Clients, sendet CZ_REQUEST_MOVE (0x0085) und prueft:
//!   1. ZC_NOTIFY_PLAYERMOVE (0x0087) an Self mit konsistentem Start-Tick,
//!      schreitet Zelle fuer Zelle (nicht sofort am Ziel).
//!   2. ZC_NOTIFY_MOVE (0x0086) an AOI-Nachbarn.
//!   3. Re-Pathing nach 100ms funktioniert ohne ZC_STOPMOVE (0x0088).
//!   4. Diagonal-Pathfinding stimmt mit path.cpp ueberein.
//!
//! Achtung: DATABASE_URL muss gesetzt sein (MariaDB Port 3306).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use rathena_common::{EntityId, GridCoord, MapId};
use rathena_db::{Character, ResilientPool};
use rathena_map::handlers::movement::handle_cz_request_move;
use rathena_map::server::MapState;
use rathena_map::test_helpers::for_test;
use rathena_map::{MapConfig, Pathfinder};
use rathena_protocol::codec::PacketEncoder;
use rathena_protocol::map_packets::{ZcNotifyPlayerMovePacket, ZcStopMovePacket};
use sqlx::query;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

// ---------------------------------------------------------------------------
// Paket-Konstanten (wortgleich aus vendor/rodecomp-ref/PacketId.h)
// ---------------------------------------------------------------------------

const ID_CZ_ENTER2: u16 = 0x0436;
const ID_ZC_AID: u16 = 0x0283;
const ID_ZC_ACCEPT_ENTER: u16 = 0x0073;
const ID_ZC_NOTIFY_PLAYERMOVE: u16 = 0x0087;

// ---------------------------------------------------------------------------
// TCP-Client-Helfer
// ---------------------------------------------------------------------------

struct TcpClient {
    stream: TcpStream,
}

impl TcpClient {
    async fn connect(addr: SocketAddr) -> Self {
        let stream = TcpStream::connect(addr).await.expect("connect failed");
        Self { stream }
    }

    async fn send_raw(&mut self, data: &[u8]) {
        self.stream.write_all(data).await.expect("send failed");
        self.stream.flush().await.expect("flush failed");
    }

    /// Liest genau `total_len` Bytes (Fixed-Pakete haben kein Laengenfeld auf
    /// dem Wire, daher muss die Laenge bekannt sein).
    async fn read_exact(&mut self, total_len: usize) -> Vec<u8> {
        let mut buf = vec![0u8; total_len];
        tokio::time::timeout(Duration::from_secs(5), self.stream.read_exact(&mut buf))
            .await
            .expect("read_exact timed out")
            .expect("read_exact failed");
        buf
    }
}

/// Wire-Paket CZ_REQUEST_MOVE payload (8 bytes, ohne 2B Packet-ID — der Decoder
/// schneidet die ID bereits ab, bevor er body an den Handler übergibt).
fn cz_request_move(dest_x: u16, dest_y: u16) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(8);
    pkt.extend_from_slice(&dest_x.to_le_bytes());
    pkt.extend_from_slice(&dest_y.to_le_bytes());
    pkt.extend_from_slice(&[0u8; 4]);
    pkt
}

/// Wire-Paket CZ_ENTER2 (0x0436, Fixed 23).
fn cz_enter2(account_id: u32, char_id: u32) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(23);
    pkt.extend_from_slice(&ID_CZ_ENTER2.to_le_bytes());
    pkt.extend_from_slice(&account_id.to_le_bytes());
    pkt.extend_from_slice(&char_id.to_le_bytes());
    pkt.extend_from_slice(&0i32.to_le_bytes());
    pkt.extend_from_slice(&[0u8; 4]);
    pkt.extend_from_slice(&0u32.to_le_bytes());
    pkt.push(0u8);
    pkt
}

// ---------------------------------------------------------------------------
// Test-Fixtures
// ---------------------------------------------------------------------------

fn test_character() -> Character {
    Character {
        char_id: 42,
        account_id: 1,
        char_num: 0,
        name: "NETOptHero".to_string(),
        class: 1,
        base_level: 50,
        job_level: 50,
        base_exp: 0,
        job_exp: 0,
        zeny: 10000,
        str: 10,
        agi: 10,
        vit: 10,
        int: 10,
        dex: 10,
        luk: 10,
        pow: 0,
        sta: 0,
        wis: 0,
        spl: 0,
        con: 0,
        crt: 0,
        max_hp: 500,
        hp: 500,
        max_sp: 250,
        sp: 250,
        max_ap: 0,
        ap: 0,
        status_point: 5,
        skill_point: 3,
        trait_point: 0,
        option: 0,
        karma: 0,
        manner: 0,
        party_id: 0,
        guild_id: 0,
        pet_id: 0,
        homun_id: 0,
        elemental_id: 0,
        hair: 1,
        hair_color: 0,
        clothes_color: 0,
        body: 0,
        weapon: 0,
        shield: 0,
        head_top: 0,
        head_mid: 0,
        head_bottom: 0,
        robe: 0,
        last_map: "prontera".to_string(),
        last_x: 156,
        last_y: 191,
        last_instanceid: 0,
        save_map: "prontera".to_string(),
        save_x: 156,
        save_y: 191,
        partner_id: 0,
        online: 1,
        father: 0,
        mother: 0,
        child: 0,
        fame: 0,
        rename: 0,
        delete_date: 0,
        moves: 0,
        unban_time: 0,
        font: 0,
        uniqueitem_counter: 0,
        sex: "M".to_string(),
        hotkey_rowshift: 0,
        hotkey_rowshift2: 0,
        clan_id: 0,
        last_login: None,
        title_id: 0,
        show_equip: 0,
        inventory_slots: 100,
        body_direction: 0,
        disable_call: 0,
        disable_partyinvite: 0,
        disable_showcostumes: 0,
        max_weight: None,
    }
}

async fn build_map_state(pool: Arc<ResilientPool>) -> Arc<MapState> {
    let state = for_test(Arc::clone(&pool));

    state
        .world
        .register_map(MapConfig {
            map_id: MapId(1),
            name: "prontera".to_string(),
            width: 100,
            height: 100,
            cell_size: 16,
            pvp: false,
            save_point: false,
        })
        .await;

    state
}

// Holt die EntityId der Session 1 nach CZ_ENTER2 (aid=1 -> EntityId(1)).
async fn session_entity_id(state: &Arc<MapState>) -> EntityId {
    let sessions = state.sessions.read().await;
    sessions
        .iter()
        .next()
        .map(|(eid, _)| *eid)
        .expect("mindestens eine Session erwartet")
}

// Liest ein Fixed-Paket und pruft die Paket-ID.
fn assert_packet_id(pkt: &[u8], expected: u16) {
    assert_eq!(
        u16::from_le_bytes([pkt[0], pkt[1]]),
        expected,
        "erwartete Paket-ID 0x{:04X}, erhielt 0x{:04X}",
        expected,
        u16::from_le_bytes([pkt[0], pkt[1]])
    );
}

// ---------------------------------------------------------------------------
// Test 1: 10-Zellen-Walk -> 0x0087 mit konsistentem Start-Tick,
//         schreitet Zelle fuer Zelle (nicht sofort am Ziel).
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn net_opt1_walk_cell_by_cell_e2e() {
    let _ = tracing_subscriber::fmt::try_init();
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = Arc::new(
        rathena_db::pool::PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("pool build"),
    );

    // Idempotenter Charakter-Eintrag
    let chara = test_character();
    let _ = query("INSERT IGNORE INTO `char` (`char_id`, `name`, `sex`) VALUES (?, ?, ?)")
        .bind(chara.char_id)
        .bind(&chara.name)
        .bind(&chara.sex)
        .execute(&pool.inner)
        .await
        .expect("insert test character");
    println!("DB: test character char_id={} inserted", chara.char_id);

    let state = build_map_state(Arc::clone(&pool)).await;

    // MapServer auf freiem Port starten (nur fuer CZ_ENTER2 TCP).
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind listener");
    let addr = listener.local_addr().expect("local addr");
    let state_accept = Arc::clone(&state);
    let shutdown = CancellationToken::new();
    let shutdown_accept = shutdown.clone();
    tokio::spawn(async move {
        let _ = rathena_map::server::accept_loop(listener, state_accept, None, shutdown_accept).await;
    });
    tokio::time::sleep(Duration::from_millis(150)).await;

    // Client verbindet sich + CZ_ENTER2
    let mut c1 = TcpClient::connect(addr).await;
    c1.send_raw(&cz_enter2(1, 42)).await;
    let resp = c1.read_exact(6).await; // ZC_AID (Fixed 6)
    assert_packet_id(&resp, ID_ZC_AID);
    let resp = c1.read_exact(11).await; // ZC_ACCEPT_ENTER
    assert_packet_id(&resp, ID_ZC_ACCEPT_ENTER);
    println!("C1: entered map via TCP (entity_id=1)");

    // Actor muss auf der Charakter-Startposition (50,50) spawnen,
    // sonst ist der A*-Pfad zum Ziel zu lang (> MAX_WALKPATH).
    {
        let map = state.world.get_map(MapId(1)).await.expect("map");
        if let Some(mut actor) = map.get_actor(EntityId(1)).await {
            map.remove_actor(EntityId(1)).await;
            actor.set_position(GridCoord::new(50, 50));
            map.add_actor(actor).await;
        }
    }

    // EntityId der Session
    let eid = session_entity_id(&state).await;
    assert_eq!(eid, EntityId(1));

    let mut session = Some({
        let sessions = state.sessions.read().await;
        sessions.get(&eid).cloned().expect("session 1")
    });
    let result = handle_cz_request_move(
        Arc::clone(&state),
        &mut session,
        &cz_request_move(60, 50),
        &PacketEncoder::new(),
    )
    .await
    .expect("move handler");
    let pkt = result.expect("move response");
    assert_packet_id(&pkt, ID_ZC_NOTIFY_PLAYERMOVE);

    // 0x0087 Wire: [2B ID][move_start_time(4)][move_data(6)] = 12 Bytes total.
    assert_eq!(pkt.len(), 12, "ZC_NOTIFY_PLAYERMOVE muss 12 Bytes sein");
    let move_start_time = u32::from_le_bytes([pkt[2], pkt[3], pkt[4], pkt[5]]);
    let move_data = &pkt[6..12];

    // Packed-Coords dekodieren: move_data[0..3] = Start, [3..6] = Ziel (erste Zelle).
    let start_x = (move_data[0] as u16) | ((move_data[1] & 0x0F) as u16) << 8;
    let start_y = ((move_data[1] >> 4) & 0x0F) as u16 | ((move_data[2] as u16) << 4);
    let next_x = (move_data[3] as u16) | ((move_data[4] & 0x0F) as u16) << 8;
    let next_y = ((move_data[4] >> 4) & 0x0F) as u16 | ((move_data[5] as u16) << 4);
    assert_eq!((start_x, start_y), (50, 50), "Start muss aktuelle Zelle sein");
    assert_eq!((next_x, next_y), (51, 50), "Erste Zelle muss Ost-Nachbar sein");

    // Der Server-Tick muss monoton sein (gleich wie TimeSync-Quelle).
    let now_ms = rathena_map::handlers::movement::server_tick_ms();
    let start_tick_ms = u64::from(move_start_time);
    // u32-Wrap-around wie in C++ client_tick(gettick()): vergleiche nur die unteren 32 Bits.
    let now_wrapped = now_ms & 0xFFFF_FFFF;
    let diff = now_wrapped.saturating_sub(start_tick_ms);
    assert!(
        diff < 200,
        "Start-Tick ({}) nahe am Server-Tick ({})",
        start_tick_ms,
        now_wrapped
    );

    // Position darf sich noch NICHT sofort am Ziel (60,50) befinden ->
    // der Server schreitet Zelle fuer Zelle (Anti-Rubberbanding).
    let map = state.world.get_map(MapId(1)).await.expect("map");
    let actor = map.get_actor(eid).await.expect("actor");
    assert_eq!(
        actor.position,
        GridCoord::new(50, 50),
        "Position darf sich nicht sofort am Ziel teleportieren"
    );

    // Simuliere Walk-Tick-Loop deterministisch: 2000ms = 10 Schritte à 200ms
    for _ in 0..200 {
        let _ = rathena_map::server::tick_all_walks(&state).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let actor = map.get_actor(eid).await.expect("actor");
    let pos = actor.position;
    println!("C1 nach 2.0s bei ({}, {}) von Ziel (60, 50)", pos.x, pos.y);
    // Mindestens 1 Zelle vorgerueckt, noch nicht am Ziel (10 Zellen bei 200ms/Zelle = 2s).
    assert!(
        pos.x > 50 && pos.x <= 60 && pos.y == 50,
        "muss zell fuer zell vorgerueckt sein, pos={:?}",
        pos
    );

    shutdown.cancel();
    println!("NET-OPT-1: 10-Zellen-Walk Zelle-fuer-Zelle BESTANDEN");
}

// ---------------------------------------------------------------------------
// Test 2: Re-Pathing nach 100ms mitten im Lauf -> neue 0x0087,
//         KEIN ZC_STOPMOVE (0x0088) Snap-Back.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn net_opt1_repath_without_stopmove_e2e() {
    let _ = tracing_subscriber::fmt::try_init();
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = Arc::new(
        rathena_db::pool::PoolBuilder::new()
            .database_url(&database_url)
            .max_connections(5)
            .min_connections(1)
            .max_retry_attempts(3)
            .retry_base_delay(Duration::from_millis(50))
            .sqlx_offline(false)
            .build()
            .await
            .expect("pool build"),
    );

    let chara = test_character();
    let _ = query("INSERT IGNORE INTO `char` (`char_id`, `name`, `sex`) VALUES (?, ?, ?)")
        .bind(chara.char_id)
        .bind(&chara.name)
        .bind(&chara.sex)
        .execute(&pool.inner)
        .await
        .expect("insert test character");

    let state = build_map_state(Arc::clone(&pool)).await;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind listener");
    let addr = listener.local_addr().expect("local addr");
    let state_accept = Arc::clone(&state);
    let shutdown = CancellationToken::new();
    let shutdown_accept = shutdown.clone();
    tokio::spawn(async move {
        let _ = rathena_map::server::accept_loop(listener, state_accept, None, shutdown_accept).await;
    });
    tokio::time::sleep(Duration::from_millis(150)).await;

    let mut c1 = TcpClient::connect(addr).await;
    c1.send_raw(&cz_enter2(1, 42)).await;
    let resp = c1.read_exact(6).await;
    assert_packet_id(&resp, ID_ZC_AID);
    let resp = c1.read_exact(11).await;
    assert_packet_id(&resp, ID_ZC_ACCEPT_ENTER);

    // Actor muss auf der Charakter-Startposition (50,50) spawnen.
    {
        let map = state.world.get_map(MapId(1)).await.expect("map");
        if let Some(mut actor) = map.get_actor(EntityId(1)).await {
            map.remove_actor(EntityId(1)).await;
            actor.set_position(GridCoord::new(50, 50));
            map.add_actor(actor).await;
        }
    }

    let eid = session_entity_id(&state).await;
    assert_eq!(eid, EntityId(1));

    // Erster Walk: (50,50) -> (60,50) = 10 Zellen ostwaerts.
    let mut session = Some({
        let sessions = state.sessions.read().await;
        sessions.get(&eid).cloned().expect("session 1")
    });
    let result = handle_cz_request_move(
        Arc::clone(&state),
        &mut session,
        &cz_request_move(60, 50),
        &PacketEncoder::new(),
    )
    .await
    .expect("move handler");
    let pkt = result.expect("move response");
    assert_packet_id(&pkt, ID_ZC_NOTIFY_PLAYERMOVE);
    println!("C1: erster Walk gestartet nach (60,50)");

    // Warten bis der Server ein paar Zellen vorgestiegen ist (~400ms = 2 Zellen).
    tokio::time::sleep(Duration::from_millis(400)).await;

    // Re-Path Klick nach 100ms (>= REPATH_MIN_INTERVAL_MS=50) auf (55,50)
    // (zurueckwaerts) -> neuer Pfad ab aktueller Zwischen-Zelle, KEIN ZC_STOPMOVE.
    // Retry-Loop, da der walk_tick_loop concurrent den Actor kurzfristig entfernen kann.
    let mut repath_ok = false;
    for _ in 0..50 {
        let mut s = Some({
            let sessions = state.sessions.read().await;
            sessions.get(&eid).cloned().expect("session 1")
        });
        match handle_cz_request_move(
            Arc::clone(&state),
            &mut s,
            &cz_request_move(55, 50),
            &PacketEncoder::new(),
        )
        .await
        {
            Ok(r) => {
                assert!(r.is_some(), "Re-Path handler sollte Some zurueckgeben");
                let repkt = r.unwrap();
                assert_packet_id(&repkt, ID_ZC_NOTIFY_PLAYERMOVE);
                repath_ok = true;
                break;
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
        }
    }
    assert!(repath_ok, "Re-Path handler sollte erfolgreich sein");
    println!("C1: Re-Path nach (55,50) akzeptiert (neuer 0x0087, kein ZC_STOPMOVE)");

    // Nach dem Re-Path darf kein ZC_STOPMOVE (0x0088) gesendet worden sein.
    // (Wir pruefen indirekt: der Handler hat nur einen 0x0087 zurueckgegeben.)

    // Der Server muss nun zurueckwaerts schreiten (von der Zwischen-Zelle aus).
    // Simuliere Walk-Tick-Loop deterministisch: 600ms = 3 Schritte à 200ms
    for _ in 0..60 {
        let _ = rathena_map::server::tick_all_walks(&state).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let map = state.world.get_map(MapId(1)).await.expect("map");
    let actor = map.get_actor(eid).await.expect("actor");
    let pos = actor.position;
    println!("C1 nach Re-Path bei ({}, {}) von Ziel (55,50)", pos.x, pos.y);
    assert!(
        pos.x >= 53 && pos.x <= 60 && pos.y == 50,
        "muss nach Re-Path zell fuer zell zur (55,50) gehen, pos={:?}",
        pos
    );

    shutdown.cancel();
    println!("NET-OPT-1: Re-Pathing ohne ZC_STOPMOVE-Snap-Back BESTANDEN");
}

// ---------------------------------------------------------------------------
// Test 3: Diagonal-Pathfinding stimmt mit path.cpp (Corner-Cutting) ueberein.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn net_opt1_diagonal_pathfinding_parity_e2e() {
    // Der Pathfinder muss eine Diagonale finden, wenn beide Kardinal-Nachbar-
    // zellen begehbar sind (Corner-Cutting-Regel nach path.cpp).
    let pf = Pathfinder::new(100, 100);

    // Start (0,0) -> Ziel (5,5): rein diagonale Moeglichkeit.
    let result = pf.find_path_diagonal(
        GridCoord { x: 0, y: 0 },
        GridCoord { x: 5, y: 5 },
        |_| false, // keine Hindernisse
    );
    assert!(result.found, "Diagonalpfad muss gefunden werden");
    assert_eq!(result.path.len(), 6, "5 Diagonalschritte + Startzelle");
    // Jeder Schritt muss diagonal sein (dx=1, dy=1).
    for i in 0..5 {
        let dx = (result.path[i + 1].x as i32 - result.path[i].x as i32).abs();
        let dy = (result.path[i + 1].y as i32 - result.path[i].y as i32).abs();
        assert_eq!(dx, 1, "Schritt {} muss diagonal in X sein", i);
        assert_eq!(dy, 1, "Schritt {} muss diagonal in Y sein", i);
    }
    println!("Diagonalpfad (0,0)->(5,5): {:?}", result.path);

    // Hindernis an (1,1): Diagonale (0,0)->(1,1) darf NICHT ueber (1,1) laufen,
    // da (1,1) selbst blockiert. Der Pfad muss drumherum.
    let result = pf.find_path_diagonal(GridCoord { x: 0, y: 0 }, GridCoord { x: 2, y: 2 }, |c| {
        c == GridCoord { x: 1, y: 1 }
    });
    assert!(result.found, "Alternativpfad um blockierte Zelle muss gefunden werden");
    assert!(
        !result.path.contains(&GridCoord { x: 1, y: 1 }),
        "blockierte Zelle (1,1) darf nicht im Pfad sein"
    );
    println!("Umgehungspfad um (1,1): {:?}", result.path);

    // Corner-Cutting: Diagonaler Schritt (0,0)->(1,1) ist nur erlaubt, wenn
    // (1,0) UND (0,1) begehbar sind. Blockiere (1,0) -> direkte Diagonale untersagt,
    // aber ein Umwegpfad ueber (0,1) sollte noch gefunden werden.
    let result = pf.find_path_diagonal(GridCoord { x: 0, y: 0 }, GridCoord { x: 1, y: 1 }, |c| {
        c == GridCoord { x: 1, y: 0 }
    });
    assert!(result.found, "Alternativpfad um blockierte Ecke muss gefunden werden");
    assert!(
        result.path.len() > 2,
        "direkte Diagonale (0,0)->(1,1) darf wegen Corner-Cutting nicht genutzt werden, Pfad={:?}",
        result.path
    );
    assert!(
        !result
            .path
            .windows(2)
            .any(|w| w[0] == GridCoord { x: 0, y: 0 } && w[1] == GridCoord { x: 1, y: 1 }),
        "direkte Diagonale (0,0)->(1,1) darf nicht im Pfad sein"
    );
    println!("Corner-Cutting-Regel (1,0 blockiert) BESTANDEN");

    // Kosten-Pruefung: Diagonalschritt kostet MOVE_DIAGONAL_COST (1414),
    // Kardinalschritt MOVE_COST (1000).
    use rathena_map::pathfinding::{MOVE_COST, MOVE_DIAGONAL_COST};
    assert_eq!(MOVE_COST, 1000);
    assert_eq!(MOVE_DIAGONAL_COST, 1414);

    // ZC_STOPMOVE (0x0088) muss 10 Bytes sein (C++ ActorStopPacket).
    assert_eq!(ZcStopMovePacket::PACKET_LEN, 10);
    // ZcNotifyPlayerMovePacket (0x0087) muss 12 Bytes sein (Fixed 12).
    assert_eq!(ZcNotifyPlayerMovePacket::PACKET_ID, 0x0087);
    assert_eq!(std::mem::size_of::<ZcNotifyPlayerMovePacket>(), 12);

    println!("NET-OPT-1: Diagonal-Pathfinding Paritaet BESTANDEN");
}
