//! Packet-Handler für den Map-Server.
//!
//! Dieses Modul entsteht durch die schrittweise Modularisierung von
//! `crates/rathena-map/src/server.rs` (MOD-0 … MOD-10, jeweils 0
//! Verhaltensänderung pro Schritt). Die einzelnen Handler-Dateien
//! (`connection.rs`, `movement.rs`, `combat.rs`, `items.rs`, …) werden hier
//! schrittweise eingezogen.
//!
//! Stand MOD-5: connection, movement, combat, items, npc Module sind aktiv.
//! `server.rs` bleibt der einzelne Router (`handle_packet`, Tick, Accept).
//! Die gemeinsam genutzten Server-Typen
//! (`MapState`, `ClientSession`) sowie packet-encoder-Helper stehen den
//! Handler-Modulen über `pub(crate)` zur Verfügung.

/// Gemeinsam genutzte Typen, die von den Handler-Modulen verwendet werden.
/// `pub(crate)`, damit sie außerhalb des Crates nicht Teil der öffentlichen
/// API werden und die Handler-Module (MOD-1 … MOD-10) darauf zugreifen können.
/// Wird ab MOD-1 aktiv genutzt von den Handler-Modulen.
pub(crate) use crate::server::{ClientSession, MapState};

pub mod atcommands;
pub mod combat;
pub mod connection;
pub mod economy_shop_storage;
pub mod economy_trade_vending_rodex;
pub mod items;
pub mod market_roulette;
pub mod movement;
pub mod npc;
pub mod social;
pub mod ui_and_companions;
