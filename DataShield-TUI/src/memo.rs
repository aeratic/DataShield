//! The Memorandum: a chat with yourself, kept INSIDE the vault.
//!
//! The storage logic lives in [`datashield_core::memo`] (shared with the GUI);
//! this module re-exports it under the TUI's old `crate::memo` paths and adds
//! the two TUI-only bits: the localized copy payload and the import adapter.

pub use datashield_core::memo::*;

/// The text a copy of one message puts on the clipboard, with the captionless
/// photo note in the user's language (see the core function).
pub fn memo_copy_payload(msg: &MemoMessage, lang: crate::i18n::Lang) -> String {
    datashield_core::memo::memo_copy_payload(
        msg,
        &crate::i18n::t(lang, &crate::i18n::Key::MemoCopyImage),
    )
}

/// `MemoImage::from_import`: the picture a validated TUI import produced.
pub trait MemoImageImport {
    fn from_import(img: &crate::image_field::Imported, caption: Option<String>) -> MemoImage;
}

impl MemoImageImport for MemoImage {
    fn from_import(img: &crate::image_field::Imported, caption: Option<String>) -> MemoImage {
        MemoImage::new(img.b64.clone(), img.mime, img.bytes, caption)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use serde_json::Map;

    fn photo(caption: Option<&str>) -> MemoImage {
        MemoImage::new("iVBORw0KGgo=".to_string(), "image/png", 40213, caption.map(str::to_string))
    }

    #[test]
    fn a_photo_reads_through_the_tui_image_machinery() {
        let img = photo(Some("the receipt"));
        let field = img.as_field();
        assert_eq!(crate::image_field::meta(&field).0.as_deref(), Some("image/png"));
        assert_eq!(
            crate::image_field::placeholder(Lang::En, &img.as_meta_field()),
            crate::image_field::placeholder(Lang::En, &field),
        );
        assert_eq!(crate::image_field::META_KEY, IMAGE_META_KEY);
        let _ = Map::<String, serde_json::Value>::new();
    }

    #[test]
    fn a_copy_takes_the_whole_message_never_the_base64() {
        let multi = MemoMessage::new("line one\nline two\nline three", None);
        assert_eq!(memo_copy_payload(&multi, Lang::En), "line one\nline two\nline three");
        let captioned = MemoMessage::new("", Some(photo(Some("the receipt"))));
        assert_eq!(memo_copy_payload(&captioned, Lang::En), "the receipt");
        let bare = MemoMessage::new("", Some(photo(None)));
        assert_eq!(memo_copy_payload(&bare, Lang::En), "image");
        assert_eq!(memo_copy_payload(&bare, Lang::It), "immagine");
        assert!(!memo_copy_payload(&bare, Lang::En).contains("iVBOR"));
        let both = MemoMessage::new("look at this", Some(photo(Some("cap"))));
        assert_eq!(memo_copy_payload(&both, Lang::En), "look at this");
    }
}
