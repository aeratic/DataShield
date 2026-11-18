//! The vault file can change under an open GUI session: the TUI (or a sync
//! round from another machine) saves the same file. The GUI kept its unlock-time
//! copy forever, so a star set in the TUI never showed here ("no favorites"),
//! and the GUI's next save (an edit, an index pass) wrote the stale copy back
//! over it. Before reading for the list and before every write, the content on
//! disk is adopted when the file changed since we last looked.

use datashield_core::vault::{decrypt_blob_with, Vault};
use std::time::SystemTime;

fn mtime(v: &Vault) -> Option<SystemTime> {
    std::fs::metadata(&v.path).and_then(|m| m.modified()).ok()
}

/// What we saw of the file right after opening (or saving) it.
pub fn stamp(v: &Vault) -> Option<SystemTime> {
    mtime(v)
}

/// Adopts the on-disk content when the file changed since `seen` and differs
/// from ours. Returns whether the content was replaced.
pub fn adopt_disk_changes(v: &mut Vault, seen: &mut Option<SystemTime>) -> bool {
    let now = mtime(v);
    if now.is_none() || now == *seen {
        return false;
    }
    *seen = now;
    match decrypt_blob_with(&v.path, &v.key_material()) {
        Ok(content) if content.content_fingerprint() != v.content.content_fingerprint() => {
            v.content = content;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::crypto::{Algorithm, KdfSpec, Pbkdf2Hash};
    use datashield_core::model::Item;

    #[test]
    fn a_star_set_by_another_app_shows_up_and_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let kdf = KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(dir.path(), "T", "pw", Algorithm::Aes256Gcm, kdf, "default").unwrap();
        v.items_mut().push(Item::new("login", "Acme"));
        v.items_mut().push(Item::new("note", "Other"));
        v.save().unwrap();
        let id = v.items()[0].id.clone();
        drop(v);

        // the GUI unlocks…
        let mut gui = Vault::open(dir.path(), "T", "pw").unwrap();
        let mut seen = stamp(&gui);
        // …then the TUI stars the item in the same file
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut tui = Vault::open(dir.path(), "T", "pw").unwrap();
        assert!(tui.toggle_favorite(&id).unwrap());

        assert!(!crate::view::overview(&gui).items.iter().any(|i| i.favorite), "the stale copy (the bug)");
        assert!(adopt_disk_changes(&mut gui, &mut seen));
        let o = crate::view::overview(&gui);
        assert_eq!(o.items.iter().filter(|i| i.favorite).count(), 1, "the star is visible in the GUI");

        // a GUI write now keeps the star on disk
        let other = gui.items()[1].id.clone();
        crate::edit::set_favorite(&mut gui, &other, true).unwrap();
        let reread = Vault::open(dir.path(), "T", "pw").unwrap();
        assert_eq!(reread.items().iter().filter(|i| i.favorite).count(), 2);
        // nothing changed since: no reload
        let mut seen = stamp(&gui);
        assert!(!adopt_disk_changes(&mut gui, &mut seen));
    }
}
