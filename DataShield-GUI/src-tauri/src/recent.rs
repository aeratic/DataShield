//! What the access screen shows on each vault card before it is unlocked:
//! how many items it held and when this app last opened it. Neither can be
//! read from the encrypted file, so the GUI records them itself on every
//! successful unlock in `<vaults dir>/gui-recent.json`. Only a count and a
//! timestamp per vault name; no label, field or key ever lands here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Seen {
    pub items: usize,
    /// Seconds since the Unix epoch.
    pub opened: u64,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("gui-recent.json")
}

pub fn load(dir: &Path) -> BTreeMap<String, Seen> {
    std::fs::read_to_string(file(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Best effort: a failure to write only costs the card its metadata.
pub fn record(dir: &Path, name: &str, items: usize) {
    let opened = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut all = load(dir);
    all.insert(name.to_string(), Seen { items, opened });
    if let Ok(json) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(file(dir), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_reads_back_count_and_time() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(d.path()).is_empty());
        record(d.path(), "Demo", 7);
        record(d.path(), "Work", 3);
        record(d.path(), "Demo", 8);
        let all = load(d.path());
        assert_eq!(all.len(), 2);
        assert_eq!(all["Demo"].items, 8);
        assert!(all["Work"].opened > 0);
        // garbage in the file never breaks the access screen
        std::fs::write(file(d.path()), "not json").unwrap();
        assert!(load(d.path()).is_empty());
    }
}
