//! Health-Checks für Observability.
//! Reference: 01_ENTERPRISE_STANDARDS_AND_RUST_RULES.md — /healthz, /readyz

use std::fmt;

/// Gesundheitsstatus eines Dienstes oder der Gesamtanwendung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, thiserror::Error)]
pub enum HealthStatus {
    /// Dienst ist gesund.
    #[default]
    #[error("healthy")]
    Healthy,
    /// Dienst ist eingeschränkt funktionsfähig.
    #[error("degraded")]
    Degraded,
    /// Dienst ist nicht verfügbar.
    #[error("unhealthy")]
    Unhealthy,
}

impl HealthStatus {
    /// Gibt `true` zurück wenn der Status `Healthy` ist.
    pub const fn is_healthy(self) -> bool {
        matches!(self, HealthStatus::Healthy)
    }

    /// Kombiniert zwei Status und gibt den schlechteren zurück.
    pub const fn worst(self, other: HealthStatus) -> HealthStatus {
        match (self, other) {
            (HealthStatus::Unhealthy, _) | (_, HealthStatus::Unhealthy) => HealthStatus::Unhealthy,
            (HealthStatus::Degraded, _) | (_, HealthStatus::Degraded) => HealthStatus::Degraded,
            _ => HealthStatus::Healthy,
        }
    }

    /// Numerische Schwere (0=Healthy, 1=Degraded, 2=Unhealthy).
    pub const fn severity(self) -> u8 {
        match self {
            HealthStatus::Healthy => 0,
            HealthStatus::Degraded => 1,
            HealthStatus::Unhealthy => 2,
        }
    }
}

/// Ein einzelner Health-Check (z. B. DB-Verbindung, externer Dienst).
pub trait HealthChecker: Send + Sync {
    /// Name des Checks (für Logs und Antworten).
    fn name(&self) -> &str;

    /// Führt den Check durch und gibt den Status zurück.
    fn check(&self) -> HealthStatus;
}

/// Kombiniert mehrere HealthChecker zu einem Gesamtstatus (schlechtester gewinnt).
#[derive(Default)]
pub struct CompositeHealthChecker {
    checkers: Vec<Box<dyn HealthChecker>>,
}

impl fmt::Debug for CompositeHealthChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompositeHealthChecker")
            .field("len", &self.checkers.len())
            .finish()
    }
}

impl CompositeHealthChecker {
    /// Erstellt einen neuen leeren CompositeHealthChecker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fügt einen HealthChecker hinzu.
    pub fn add_checker(&mut self, checker: Box<dyn HealthChecker>) {
        self.checkers.push(checker);
    }

    /// Führt alle Checks durch und gibt den kombinierten Status zurück.
    /// Bei keinen Checks wird `Healthy` zurückgegeben.
    pub fn check_all(&self) -> HealthStatus {
        self.checkers
            .iter()
            .map(|c| c.check())
            .fold(HealthStatus::Healthy, |acc, s| acc.worst(s))
    }

    /// Gibt die Anzahl der registrierten Checks zurück.
    pub fn len(&self) -> usize {
        self.checkers.len()
    }

    /// Gibt `true` zurück wenn keine Checks registriert sind.
    pub fn is_empty(&self) -> bool {
        self.checkers.is_empty()
    }
}

/// Ein einfacher HealthChecker mit festem Status (für Tests und Platzhalter).
#[derive(Debug, Clone, Copy)]
pub struct StaticHealthChecker {
    name: &'static str,
    status: HealthStatus,
}

impl StaticHealthChecker {
    /// Erstellt einen neuen StaticHealthChecker.
    pub const fn new(name: &'static str, status: HealthStatus) -> Self {
        Self { name, status }
    }
}

impl HealthChecker for StaticHealthChecker {
    fn name(&self) -> &str {
        self.name
    }

    fn check(&self) -> HealthStatus {
        self.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn health_status_default_is_healthy() {
        assert_eq!(HealthStatus::default(), HealthStatus::Healthy);
        assert!(HealthStatus::Healthy.is_healthy());
        assert!(!HealthStatus::Unhealthy.is_healthy());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn health_status_severity_ordering() {
        assert_eq!(HealthStatus::Healthy.severity(), 0);
        assert_eq!(HealthStatus::Degraded.severity(), 1);
        assert_eq!(HealthStatus::Unhealthy.severity(), 2);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn health_status_worst_returns_unhealthy() {
        assert_eq!(
            HealthStatus::Healthy.worst(HealthStatus::Unhealthy),
            HealthStatus::Unhealthy
        );
        assert_eq!(
            HealthStatus::Unhealthy.worst(HealthStatus::Healthy),
            HealthStatus::Unhealthy
        );
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn health_status_worst_returns_degraded() {
        assert_eq!(
            HealthStatus::Healthy.worst(HealthStatus::Degraded),
            HealthStatus::Degraded
        );
        assert_eq!(
            HealthStatus::Degraded.worst(HealthStatus::Healthy),
            HealthStatus::Degraded
        );
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn composite_health_returns_healthy_with_no_checks() {
        let checker = CompositeHealthChecker::new();
        assert!(checker.is_empty());
        assert_eq!(checker.check_all(), HealthStatus::Healthy);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn composite_health_returns_healthy_if_all_healthy() {
        let mut checker = CompositeHealthChecker::new();
        checker.add_checker(Box::new(StaticHealthChecker::new("db", HealthStatus::Healthy)));
        checker.add_checker(Box::new(StaticHealthChecker::new("cache", HealthStatus::Healthy)));
        assert_eq!(checker.len(), 2);
        assert!(!checker.is_empty());
        assert_eq!(checker.check_all(), HealthStatus::Healthy);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn composite_health_returns_unhealthy_if_any_unhealthy() {
        let mut checker = CompositeHealthChecker::new();
        checker.add_checker(Box::new(StaticHealthChecker::new("db", HealthStatus::Healthy)));
        checker.add_checker(Box::new(StaticHealthChecker::new("cache", HealthStatus::Unhealthy)));
        assert_eq!(checker.check_all(), HealthStatus::Unhealthy);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn composite_health_returns_degraded_if_any_degraded() {
        let mut checker = CompositeHealthChecker::new();
        checker.add_checker(Box::new(StaticHealthChecker::new("db", HealthStatus::Healthy)));
        checker.add_checker(Box::new(StaticHealthChecker::new("cache", HealthStatus::Degraded)));
        assert_eq!(checker.check_all(), HealthStatus::Degraded);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn static_health_checker_returns_configured_status() {
        let checker = StaticHealthChecker::new("test", HealthStatus::Degraded);
        assert_eq!(checker.name(), "test");
        assert_eq!(checker.check(), HealthStatus::Degraded);
    }
}
