//! Packet-Handler für den Map-Server.
//!
//! Dieses Modul entsteht durch die schrittweise Modularisierung von
//! `crates/rathena-map/src/server.rs` (MOD-0 … MOD-10, jeweils 0
//! Verhaltensänderung pro Schritt). Die einzelnen Handler-Dateien
//! (`connection.rs`, `movement.rs`, `combat.rs`, …) werden hier
//! schrittweise eingezogen.
//!
//! Stand MOD-0: Nur das Modul-Grundgerüst. Es werden noch keine Handler
//! verschoben. `server.rs` bleibt der einzelne Router (`handle_packet`,
//! Tick, Accept). Die gemeinsam genutzten Server-Typen
//! (`MapState`, `ClientSession`) sowie packet-encoder-Helper stehen den
//! Handler-Modulen über `pub(crate)` zur Verfügung.

/// Gemeinsam genutzte Typen, die von den Handler-Modulen verwendet werden.
/// `pub(crate)`, damit sie außerhalb des Crates nicht Teil der öffentlichen
/// API werden und die Handler-Module (MOD-1 … MOD-10) darauf zugreifen können.
/// Wird erst ab MOD-1 aktiv genutzt; bis dahin bewusst importiert, um die
/// pub(crate)-Schnittstelle für die Handler-Module festzulegen.
#[expect(unused_imports)]
pub(crate) use crate::server::{ClientSession, MapState};
