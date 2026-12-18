//! RomM remote library provider.
//!
//! RomM is a self-hosted ROM manager. Vitrine treats it as a **read-only remote
//! catalogue**: platforms, titles, metadata and artwork come from the user's
//! own RomM server, authenticated with a Client API Token. Vitrine never
//! bundles or fetches ROMs or firmware on its own (ADR-0009).
//!
//! This module deliberately has no dependency on Tauri or the database for its
//! API client, mapping and configuration validation, so it is unit-testable
//! with a local mock HTTP server. The database-backed service is behind the
//! `db` feature.

pub mod client;
pub mod config;
pub mod error;
mod map;
pub mod model;
pub mod secrets;

#[cfg(feature = "db")]
pub mod service;

pub use client::RommClient;
pub use config::{normalize_server_url, RommToken};
pub use error::RommError;
pub use model::{
    RommConfigInput, RommConnectionInput, RommConnectionTest, RommGame, RommLibrarySnapshot,
    RommPlatform, RommStatus,
};
pub use secrets::{SecretError, SecretStore};

#[cfg(feature = "db")]
pub use service::RommService;
