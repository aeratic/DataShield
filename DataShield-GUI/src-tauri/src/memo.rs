//! The Memorandum (a chat with yourself, stored in the vault under `x_memo`).
//! All storage logic is `datashield_core::memo`, shared with the TUI; this
//! module only shapes it for the webview and runs every write down the same
//! path as the TUI: change in memory, bump the sync counter, save, roll back
//! when the save is refused.

use datashield_core::memo::{self, MemoImage, MemoMessage};
use datashield_core::vault::Vault;
use serde::Serialize;
use zeroize::Zeroizing;

/// One message as the thread draws it. A photo travels as metadata only; its
/// picture comes from [`image_url`] when the bubble is on screen.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoView {
    pub id: String,
    pub ts: String,
    pub text: String,
    pub image: Option<MemoImageView>,
    /// Carries an up-to-date embedding (developer panel).
    pub indexed: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoImageView {
    pub mime: String,
    pub bytes: u64,
    pub caption: Option<String>,
}

pub fn thread(vault: &Vault) -> Vec<MemoView> {
    memo::messages(&vault.content.extra)
        .into_iter()
        .map(|m| MemoView {
            indexed: m.vec.as_ref().is_some_and(|v| v.len() == datashield_core::rag::EMBED_DIM),
            image: m.image.as_ref().map(|i| MemoImageView { mime: i.mime.clone(), bytes: i.bytes, caption: i.caption.clone() }),
            id: m.id,
            ts: m.ts,
            text: m.text,
        })
        .collect()
}

/// Appends a message and saves; on a refused save the message is taken back
/// off (`memo::pop`, the exact inverse) so memory matches the disk.
pub fn send(vault: &mut Vault, msg: MemoMessage) -> Result<String, String> {
    let id = msg.id.clone();
    memo::push(&mut vault.content.extra, msg);
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        memo::pop(&mut vault.content.extra);
        return Err("save_failed".into());
    }
    Ok(id)
}

/// A text message (trimmed; blank sends nothing) and/or a staged picture.
pub fn compose(text: &str, image: Option<(String, &str, u64)>, caption: Option<String>) -> Option<MemoMessage> {
    let text = text.trim();
    let image = image.map(|(b64, mime, bytes)| {
        MemoImage::new(b64, mime, bytes, caption.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()))
    });
    if text.is_empty() && image.is_none() {
        return None;
    }
    Some(MemoMessage::new(text, image))
}

/// Deletes any message by id. The storage is an array the TUI reads in order,
/// so removing one entry keeps the format; a refused save puts it all back.
pub fn delete(vault: &mut Vault, id: &str) -> Result<(), String> {
    let before = vault.content.extra.get(memo::MEMO_KEY).cloned();
    if !memo::remove(&mut vault.content.extra, id) {
        return Err("not_found".into());
    }
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        match before {
            Some(v) => {
                vault.content.extra.insert(memo::MEMO_KEY.to_string(), v);
            }
            None => {
                vault.content.extra.remove(memo::MEMO_KEY);
            }
        }
        return Err("save_failed".into());
    }
    Ok(())
}

/// What a copy of message `id` puts on the clipboard (the core's rule: the
/// words verbatim, else the caption, else `image_note`; never the base64).
pub fn copy_payload(vault: &Vault, id: &str, image_note: &str) -> Option<Zeroizing<String>> {
    let msg = memo::messages(&vault.content.extra).into_iter().find(|m| m.id == id)?;
    let p = memo::memo_copy_payload(&msg, image_note);
    (!p.is_empty()).then(|| Zeroizing::new(p))
}

/// The photo of message `id` as a data URL (bounded like an image field).
pub fn image_url(vault: &Vault, id: &str) -> Option<String> {
    let msg = memo::messages(&vault.content.extra).into_iter().find(|m| m.id == id)?;
    crate::picture::data_url(&msg.image.as_ref()?.as_field())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    #[test]
    fn compose_refuses_nothing_and_keeps_the_caption() {
        assert!(compose("   ", None, None).is_none());
        let m = compose("  hi  ", None, None).unwrap();
        assert_eq!(m.text, "hi");
        let p = compose("", Some(("iVBORw0KGgo=".into(), "image/png", 9)), Some(" receipt ".into())).unwrap();
        assert_eq!(p.image.as_ref().unwrap().caption.as_deref(), Some("receipt"));
        let bare = compose("", Some(("iVBORw0KGgo=".into(), "image/png", 9)), Some("  ".into())).unwrap();
        assert!(bare.image.unwrap().caption.is_none());
    }

    #[test]
    fn push_then_copy_payload_matches_the_tui_rule() {
        let mut extra = Map::new();
        memo::push(&mut extra, compose("line one\nline two", None, None).unwrap());
        memo::push(&mut extra, compose("", Some(("iVBORw0KGgo=".into(), "image/png", 9)), None).unwrap());
        let msgs = memo::messages(&extra);
        assert_eq!(memo::memo_copy_payload(&msgs[0], "immagine"), "line one\nline two");
        assert_eq!(memo::memo_copy_payload(&msgs[1], "immagine"), "immagine");
        assert!(!memo::memo_copy_payload(&msgs[1], "image").contains("iVBOR"));
    }

    #[test]
    fn a_real_vault_round_trips_send_and_delete() {
        let d = tempfile::tempdir().unwrap();
        use datashield_core::crypto::{Algorithm, KdfSpec, Pbkdf2Hash};
        let kdf = KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(d.path(), "memo-test", "a-long-password", Algorithm::Aes256Gcm, kdf, "Vanilla").unwrap();
        let id = send(&mut v, compose("remember the milk", None, None).unwrap()).unwrap();
        send(&mut v, compose("and the bread", None, None).unwrap()).unwrap();
        let reopened = Vault::open(d.path(), "memo-test", "a-long-password").ok().unwrap();
        let t = thread(&reopened);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].text, "remember the milk");
        assert_eq!(copy_payload(&reopened, &id, "image").unwrap().as_str(), "remember the milk");
        delete(&mut v, &id).unwrap();
        assert_eq!(thread(&v).len(), 1);
        assert_eq!(delete(&mut v, "nobody"), Err("not_found".into()));
    }
}
