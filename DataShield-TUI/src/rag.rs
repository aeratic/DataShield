//! Local semantic search — the engine lives in [`datashield_core::rag`]
//! (feature `rag`), shared with the GUI so both use the same model directory,
//! the same fingerprints and the same stored vectors. This module re-exports it
//! under the TUI's old `crate::rag` paths and adds the localized lines.

pub use datashield_core::rag::*;

use crate::i18n::{Key, Lang};

/// The localized reason of a [`RagFault`], ready for a status line.
pub trait RagFaultText {
    fn message(&self, lang: Lang) -> String;
}

impl RagFaultText for RagFault {
    fn message(&self, lang: Lang) -> String {
        match self {
            RagFault::ModelWorkerStopped => crate::i18n::t(lang, &Key::RagFaultModelWorker),
            RagFault::SearchWorkerStopped => crate::i18n::t(lang, &Key::RagFaultSearchWorker),
            RagFault::VectorCount => crate::i18n::t(lang, &Key::RagFaultVectorCount),
            RagFault::NoVector => crate::i18n::t(lang, &Key::RagFaultNoVector),
            RagFault::ModelLock => crate::i18n::t(lang, &Key::RagFaultModelLock),
            RagFault::Engine(why) => why.clone(),
        }
    }
}

/// The localized line of a [`RagStatus`].
pub trait RagStatusText {
    fn label(&self, lang: Lang) -> String;
}

impl RagStatusText for RagStatus {
    fn label(&self, lang: Lang) -> String {
        match self {
            RagStatus::Off => crate::i18n::t(lang, &Key::RagStatusOff),
            RagStatus::Absent => crate::i18n::t(lang, &Key::RagStatusAbsent),
            RagStatus::Downloading => crate::i18n::t(lang, &Key::RagStatusDownloading),
            RagStatus::Indexing => crate::i18n::t(lang, &Key::RagStatusIndexing),
            RagStatus::Ready => crate::i18n::t(lang, &Key::RagStatusReady),
            RagStatus::Failed(fault) => {
                crate::i18n::t(lang, &Key::RagStatusFailed(&fault.message(lang)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_this_crate_wrote_is_localized_like_every_other_line() {
        // `RagStatus::Failed` is shown as "ricerca semantica non disponibile:
        // {why}" — a raw English {why} would be half a sentence.
        for fault in [
            RagFault::ModelWorkerStopped,
            RagFault::SearchWorkerStopped,
            RagFault::VectorCount,
            RagFault::NoVector,
            RagFault::ModelLock,
        ] {
            let it = fault.message(Lang::It);
            let en = fault.message(Lang::En);
            assert_ne!(it, en, "{fault:?} says the same in both languages");
            assert_eq!(en, fault.to_string(), "…and English is the Display text");
            assert!(RagStatus::Failed(fault.clone()).label(Lang::It).contains(&it));
        }
        // the ENGINE's own words are not ours to translate: they pass through
        let engine = RagFault::Engine("model.onnx: no such file".to_string());
        assert_eq!(engine.message(Lang::It), "model.onnx: no such file");
        assert!(RagStatus::Failed(engine).label(Lang::It).starts_with("ricerca semantica"));
    }

    // ---- the one-time download's progress bar ------------------------------

}
