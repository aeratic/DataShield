//! DataShield core — the vault format, the cryptography, sync and the shared
//! data model. Every DataShield front-end (the TUI today, the GUI next) reads
//! and writes vaults through this crate and nothing else, so there is exactly
//! one implementation of the storage standard (`docs/STORAGE-STANDARD.md`).

#[cfg(feature = "api")]
pub mod api;
pub mod browser;
pub mod config;
pub mod content_ext;
pub mod crypto;
#[cfg(feature = "import")]
pub mod import;
pub mod memo;
pub mod model;
pub mod rag;
pub mod sync;
pub mod totp;
pub mod vault;
