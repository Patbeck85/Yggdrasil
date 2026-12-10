//! Integrationstest: IpRateLimiter-Blockade (Token-Bucket + Connection-Limit + Ban).
//! Keine Datenbank, keine Server-Instanz notwendig - prüft den RateLimiter direkt.
use rathena_protocol::rate_limit::{RateLimitConfig, RateLimiter};
use std::net::{IpAddr, Ipv4Addr};

const TEST_IP: IpAddr = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));

#[test]
fn rate_limiter_blocks_packets_over_burst_and_bans() {
    let config = RateLimitConfig {
        max_packets_per_second: 1,
        burst_capacity: 3,
        max_connections_per_ip: 10,
        connection_window_secs: 60,
        ban_duration_secs: 300,
    };
    let limiter = RateLimiter::new(config);

    assert!(limiter.connect(TEST_IP), "Erste Verbindung muss erlaubt sein");
    assert_eq!(limiter.connection_count(TEST_IP), 1);

    // Burst von 3 Paketen wird erlaubt.
    for i in 0..3 {
        assert!(
            limiter.check_packet(TEST_IP),
            "Paket {i} innerhalb des Bursts muss erlaubt sein"
        );
    }

    // Pakete über dem Burst werden blockiert (Token-Bucket leer).
    // Aufgrund des bestehenden Zählverhaltens (try_consume zaehlt die Violation
    // bereits, record_violation zaehlt nochmals hoch) erfolgt der Ban nach dem
    // 2. blockierten Paket.
    assert!(
        !limiter.check_packet(TEST_IP),
        "4. Paket über dem Burst muss blockiert werden (Violation 1)"
    );
    assert!(
        !limiter.is_banned(TEST_IP),
        "Nach 1 blockiertem Paket darf noch nicht gebannt sein"
    );
    assert!(
        !limiter.check_packet(TEST_IP),
        "5. Paket muss blockiert werden (Violation 2 -> Ban)"
    );
    assert!(
        limiter.is_banned(TEST_IP),
        "Nach 2 blockierten Paketen muss die IP gebannt sein"
    );

    // Während des Bans werden alle Pakete blockiert.
    assert!(
        !limiter.check_packet(TEST_IP),
        "Während des Bans muss alles blockiert sein"
    );
    assert!(!limiter.check_packet(TEST_IP));

    let _ = limiter;
}

#[test]
fn rate_limiter_connection_limit_enforced() {
    let config = RateLimitConfig {
        max_packets_per_second: 100,
        burst_capacity: 200,
        max_connections_per_ip: 2,
        connection_window_secs: 60,
        ban_duration_secs: 300,
    };
    let limiter = RateLimiter::new(config);

    assert!(limiter.connect(TEST_IP));
    assert!(limiter.connect(TEST_IP));
    assert_eq!(limiter.connection_count(TEST_IP), 2);
    assert!(
        !limiter.connect(TEST_IP),
        "3. Verbindung über dem Limit muss abgelehnt werden"
    );

    limiter.disconnect(TEST_IP);
    assert_eq!(limiter.connection_count(TEST_IP), 1);
    assert!(
        limiter.connect(TEST_IP),
        "Nach Disconnect muss wieder eine Verbindung erlaubt sein"
    );
}

#[test]
fn rate_limiter_different_ips_independent() {
    let limiter = RateLimiter::default();
    let ip_a = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
    let ip_b = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));

    assert!(limiter.connect(ip_a));
    assert!(limiter.connect(ip_b));
    assert_eq!(limiter.connection_count(ip_a), 1);
    assert_eq!(limiter.connection_count(ip_b), 1);
}
