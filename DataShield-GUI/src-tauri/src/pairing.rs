//! Browser extension pairing, mirroring the TUI's settings → BROWSER rows:
//! the extension's popup takes two things, the login token and the API port
//! (it then talks to the DataShield API on 127.0.0.1). The default browser is
//! detected with `datashield_core::browser` (the TUI's own code) to pick the
//! store page, which is read from `ui.toml` `[extension]` like the TUI does.

use datashield_core::browser::{self, BrowserFamily};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    /// What the platform calls the default browser (`com.brave.Browser`…).
    pub name: Option<String>,
    /// Firefox | Chrome | Safari | ? (the family, a product name)
    pub family: &'static str,
    /// The store page for that family, when `ui.toml` names one (http(s) only).
    pub store_url: Option<String>,
}

/// `[extension] chrome_url / firefox_url` of `ui.toml`, for `family`.
pub fn store_url(ui_toml: &Path, family: BrowserFamily) -> Option<String> {
    let table: toml::Table = std::fs::read_to_string(ui_toml).ok()?.parse().ok()?;
    let ext = table.get("extension")?.as_table()?;
    let key = match family {
        BrowserFamily::Chromium => "chrome_url",
        BrowserFamily::Gecko => "firefox_url",
        _ => return None,
    };
    let url = ext.get(key)?.as_str()?.trim();
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_string())
}

pub fn detect(base_dir: &Path) -> BrowserInfo {
    let found = browser::default_browser();
    let family = found.as_ref().map(|b| b.family).unwrap_or(BrowserFamily::Unknown);
    BrowserInfo {
        name: found.map(|b| b.name),
        family: family.label(),
        store_url: store_url(&base_dir.join("ui.toml"), family),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_page_comes_from_ui_toml_and_only_over_http() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("ui.toml");
        assert_eq!(store_url(&p, BrowserFamily::Chromium), None);
        std::fs::write(&p, "version = 4\n[extension]\nchrome_url = \"https://chromewebstore.google.com/detail/x\"\nfirefox_url = \" file:///etc/passwd \"\n").unwrap();
        assert_eq!(store_url(&p, BrowserFamily::Chromium).as_deref(), Some("https://chromewebstore.google.com/detail/x"));
        assert_eq!(store_url(&p, BrowserFamily::Gecko), None, "never a file: URL");
        assert_eq!(store_url(&p, BrowserFamily::Safari), None);
    }

    #[test]
    fn the_pairing_token_is_64_hex_and_regenerates() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        crate::prefs::set(&p, "login_assist", &serde_json::json!(true)).unwrap();
        let tok = crate::prefs::login_token(&p).unwrap();
        assert_eq!(tok.len(), 64);
        assert!(tok.chars().all(|c| c.is_ascii_hexdigit()));
        crate::prefs::regenerate_login_token(&p).unwrap();
        assert_ne!(crate::prefs::login_token(&p).unwrap(), tok);
        // the settings payload says a token exists, never what it is
        let s = serde_json::to_string(&crate::prefs::load(&p)).unwrap();
        assert!(!s.contains(&crate::prefs::login_token(&p).unwrap()));
    }
}
