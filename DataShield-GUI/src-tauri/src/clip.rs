//! The system clipboard, with the TUI's discipline (`DataShield-TUI/src/clipboard.rs`):
//!   * a TOTP field copies the code it generates now, never the seed;
//!   * a copy is wiped after [`CLEAR_AFTER_SECS`], but only if it is still the
//!     latest copy we made AND the clipboard still holds exactly our bytes;
//!   * locking and quitting wipe at once (same "still ours?" check), because
//!     the timer thread alone could be outlived by a clipboard manager.

use datashield_core::model::{FieldType, Item, ItemField};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zeroize::Zeroizing;

pub const CLEAR_AFTER_SECS: u64 = 20;

/// A field carrying a TOTP seed: its declared type, or a key that says so.
pub fn is_totp_field(field: &ItemField) -> bool {
    field.ftype == FieldType::Totp || field.key.to_lowercase().contains("totp")
}

/// The bytes a copy of `item.fields[idx]` puts on the clipboard: the live code
/// for a valid TOTP seed, else the stored value. `None` = nothing to copy.
pub fn copy_payload(item: &Item, idx: usize, now: u64) -> Option<Zeroizing<String>> {
    let field = item.fields.get(idx)?;
    if field.value.is_empty() {
        return None;
    }
    if is_totp_field(field) {
        if let Some(code) = datashield_core::totp::code_at(field.value.as_str(), now) {
            return Some(Zeroizing::new(code));
        }
    }
    Some(Zeroizing::new(field.value.as_str().to_string()))
}

/// May a wipe go ahead? Only when the clipboard still holds our bytes.
pub fn should_clear(current: Option<&str>, ours: &str) -> bool {
    current == Some(ours)
}

#[derive(Default)]
struct Inner {
    handle: Option<arboard::Clipboard>,
    ours: Option<Zeroizing<String>>,
    generation: u64,
}

impl Inner {
    fn handle(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.handle.is_none() {
            self.handle = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        Ok(self.handle.as_mut().expect("just created"))
    }
}

#[derive(Default)]
pub struct ClipGuard {
    inner: Mutex<Inner>,
}

impl ClipGuard {
    /// Puts `text` on the clipboard and schedules its wipe.
    pub fn copy(self: &Arc<Self>, text: Zeroizing<String>) -> Result<(), String> {
        let generation = {
            let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            g.handle()?.set_text(text.as_str()).map_err(|e| e.to_string())?;
            g.generation += 1;
            g.ours = Some(text);
            g.generation
        };
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(CLEAR_AFTER_SECS));
            me.wipe(Some(generation));
        });
        Ok(())
    }

    /// Wipes now (lock, quit), if the clipboard still holds our last copy.
    pub fn wipe_now(&self) {
        self.wipe(None);
    }

    fn wipe(&self, generation: Option<u64>) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if generation.is_some_and(|want| want != g.generation) {
            return; // a newer copy owns the clipboard and its own timer
        }
        let Some(ours) = g.ours.take() else { return };
        if let Some(h) = g.handle.as_mut() {
            let current = h.get_text().ok().map(Zeroizing::new);
            if should_clear(current.as_ref().map(|c| c.as_str()), ours.as_str()) {
                let _ = h.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::model::SecretString;

    const SEED: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    fn field(key: &str, ftype: FieldType, value: &str) -> ItemField {
        ItemField {
            key: key.into(),
            ftype,
            label: None,
            value: SecretString::new(value),
            secret: true,
            extra: Default::default(),
        }
    }

    #[test]
    fn totp_copies_the_code_not_the_seed() {
        let mut item = Item::new("login", "Acme");
        item.fields = vec![field("totp", FieldType::Totp, SEED), field("password", FieldType::Password, "pw")];
        assert_eq!(copy_payload(&item, 0, 59).unwrap().as_str(), "287082");
        assert_eq!(copy_payload(&item, 1, 59).unwrap().as_str(), "pw");
        assert!(copy_payload(&item, 9, 59).is_none());
    }

    #[test]
    fn wipe_only_when_still_ours() {
        assert!(should_clear(Some("x"), "x"));
        assert!(!should_clear(Some("y"), "x"));
        assert!(!should_clear(None, "x"));
    }
}
