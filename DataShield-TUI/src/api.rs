//! The localhost agent API — the server lives in [`datashield_core::api`]
//! (feature `api`), shared with the desktop app so the browser extension and
//! local agents reach whichever DataShield is open. This module re-exports it
//! under the TUI's old `crate::api` paths and maps the TUI's language onto it.

pub use datashield_core::api::*;

impl From<crate::i18n::Lang> for Lang {
    fn from(lang: crate::i18n::Lang) -> Lang {
        match lang {
            crate::i18n::Lang::En => Lang::En,
            crate::i18n::Lang::It => Lang::It,
        }
    }
}
