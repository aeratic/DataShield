//! Website favicons for the list tiles and the detail header — the TUI's
//! behaviour (`DataShield-TUI/src/favicon.rs`), sharing its on-disk cache:
//!
//!   * gated by the TUI's `favicons` setting in `settings.toml` (default on);
//!   * `https://<domain>/apple-touch-icon.png`, `…-precomposed.png`, then
//!     `/favicon.ico`, straight from the site, short timeouts, bounded body;
//!   * the cache is `<vaults dir>/favicons/<domain>.rgba` (128×128 raw RGBA)
//!     plus a `<domain>.miss` retry-after marker — the same files, the same
//!     format, so either app fills the cache for the other;
//!   * one attempt per domain per session; the result (icon or failure) is
//!     remembered in memory.
//!
//! The command handing these out runs on a blocking worker, never the UI.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SRC_DIM: u32 = 128;
const SRC_LEN: usize = (SRC_DIM * SRC_DIM * 4) as usize;
const MAX_BODY: usize = 512 * 1024;
const MAX_DIM: u32 = 1024;
const MISS_TTL_SECS: u64 = 24 * 60 * 60;

/// Per-domain slot: `None` = not settled yet; `Some(x)` = settled this session.
type Slot = Arc<Mutex<Option<Option<String>>>>;

pub struct Favicons {
    dir: PathBuf,
    settings: PathBuf,
    slots: Mutex<HashMap<String, Slot>>,
}

impl Favicons {
    pub fn new(vaults_dir: &Path) -> Favicons {
        let base = vaults_dir.parent().unwrap_or(vaults_dir);
        Favicons {
            dir: cache_dir(vaults_dir),
            settings: base.join("settings.toml"),
            slots: Mutex::new(HashMap::new()),
        }
    }

    /// The favicon of `domain` as a `data:image/png` URL, or `None`. Blocking
    /// (disk and maybe network): call it off the UI thread. Concurrent calls
    /// for one domain wait on the same slot, so a domain is fetched once.
    pub fn get(&self, domain: &str) -> Option<String> {
        if !enabled(&self.settings) {
            return None;
        }
        let slot = {
            let mut map = self.slots.lock().unwrap_or_else(|p| p.into_inner());
            Arc::clone(map.entry(domain.to_string()).or_default())
        };
        let mut slot = slot.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(done) = slot.as_ref() {
            return done.clone();
        }
        let url = resolve(&self.dir, domain).and_then(|rgba| data_url(&rgba));
        *slot = Some(url.clone());
        url
    }
}

/// The TUI's cache directory (`app.rs`: `paths.vaults_dir.join("favicons")`).
pub fn cache_dir(vaults_dir: &Path) -> PathBuf {
    vaults_dir.join("favicons")
}

/// The TUI's `favicons` preference; missing file/key/garbage = on (its default).
pub fn enabled(settings: &Path) -> bool {
    std::fs::read_to_string(settings)
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| t.get("favicons").and_then(|v| v.as_bool()))
        .unwrap_or(true)
}

/// Disk first, then the network (unless a live miss marker says not yet).
fn resolve(dir: &Path, domain: &str) -> Option<Vec<u8>> {
    if let Ok(src) = std::fs::read(icon_path(dir, domain)) {
        if src.len() == SRC_LEN {
            return Some(src);
        }
    }
    let miss = miss_path(dir, domain);
    if miss_active(&miss, now_secs()) {
        return None;
    }
    let _ = std::fs::create_dir_all(dir);
    match fetch(domain) {
        Some(src) => {
            let _ = std::fs::write(icon_path(dir, domain), &src);
            let _ = std::fs::remove_file(&miss);
            Some(src)
        }
        None => {
            let _ = std::fs::write(&miss, (now_secs() + MISS_TTL_SECS).to_string());
            None
        }
    }
}

pub fn icon_path(dir: &Path, domain: &str) -> PathBuf {
    dir.join(format!("{}.rgba", safe_name(domain)))
}

pub fn miss_path(dir: &Path, domain: &str) -> PathBuf {
    dir.join(format!("{}.miss", safe_name(domain)))
}

fn miss_active(path: &Path, now: u64) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .is_some_and(|retry_after| now < retry_after)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fetch(domain: &str) -> Option<Vec<u8>> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(5))
        .build();
    ["/apple-touch-icon.png", "/apple-touch-icon-precomposed.png", "/favicon.ico"]
        .iter()
        .find_map(|path| {
            let resp = agent.get(&format!("https://{domain}{path}")).call().ok()?;
            let mut buf = Vec::new();
            resp.into_reader().take(MAX_BODY as u64).read_to_end(&mut buf).ok()?;
            process(&buf)
        })
}

/// Any image bytes (PNG, ICO, …) → the 128×128 RGBA cache source.
pub fn process(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIM);
    limits.max_image_height = Some(MAX_DIM);
    reader.limits(limits);
    let src = reader
        .decode()
        .ok()?
        .resize_exact(SRC_DIM, SRC_DIM, image::imageops::FilterType::Lanczos3)
        .to_rgba8()
        .into_raw();
    (src.len() == SRC_LEN).then_some(src)
}

/// 128×128 RGBA → `data:image/png;base64,…`.
pub fn data_url(rgba: &[u8]) -> Option<String> {
    let img = image::RgbaImage::from_raw(SRC_DIM, SRC_DIM, rgba.to_vec())?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", B64.encode(&png)))
}

/// The host of a URL/domain string — same rules as the TUI's `domain_of`.
pub fn domain_of(url: &str) -> Option<String> {
    let s = url.trim();
    let s = s.split_once("://").map(|(_, r)| r).unwrap_or(s);
    let s = s.split(['/', '?', '#']).next().unwrap_or(s);
    let s = s.rsplit('@').next().unwrap_or(s);
    let host = s.split(':').next().unwrap_or(s).trim().to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') || host.contains(' ') {
        return None;
    }
    Some(host)
}

fn safe_name(domain: &str) -> String {
    domain
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_layout_matches_the_tui() {
        let v = Path::new("/x/DataShield/UsersVaultData");
        let d = cache_dir(v);
        assert_eq!(d, Path::new("/x/DataShield/UsersVaultData/favicons"));
        assert_eq!(icon_path(&d, "www.amazon.it"), d.join("www.amazon.it.rgba"));
        assert_eq!(miss_path(&d, "a/b"), d.join("a_b.miss"));
        let f = Favicons::new(v);
        assert_eq!(f.settings, Path::new("/x/DataShield/settings.toml"));
    }

    #[test]
    fn domains() {
        assert_eq!(domain_of("https://www.amazon.it/foo?x=1").as_deref(), Some("www.amazon.it"));
        assert_eq!(domain_of("user:pw@GitHub.com:8080/x").as_deref(), Some("github.com"));
        assert_eq!(domain_of("localhost"), None);
    }

    #[test]
    fn ico_becomes_a_png_data_url() {
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([12, 200, 90, 255]));
        let mut ico = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut ico), image::ImageFormat::Ico)
            .unwrap();
        assert_eq!(image::guess_format(&ico).unwrap(), image::ImageFormat::Ico);
        let src = process(&ico).expect("ico decodes");
        assert_eq!(src.len(), SRC_LEN);
        let url = data_url(&src).unwrap();
        let png = B64.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
        assert_eq!(image::guess_format(&png).unwrap(), image::ImageFormat::Png);
        assert!(process(b"not an image").is_none());
    }

    #[test]
    fn setting_and_disk_cache_settle_without_network() {
        let home = tempfile::tempdir().unwrap();
        let vaults = home.path().join("UsersVaultData");
        std::fs::create_dir_all(&vaults).unwrap();
        let f = Favicons::new(&vaults);
        // a TUI-written cache entry is served as-is
        std::fs::create_dir_all(cache_dir(&vaults)).unwrap();
        std::fs::write(icon_path(&cache_dir(&vaults), "cached.example"), vec![9u8; SRC_LEN]).unwrap();
        assert!(f.get("cached.example").unwrap().starts_with("data:image/png;base64,"));
        // a live miss marker means no network and None
        std::fs::write(miss_path(&cache_dir(&vaults), "dead.example"), (now_secs() + 100).to_string()).unwrap();
        assert_eq!(f.get("dead.example"), None);
        // setting off => nothing at all, even from the disk
        assert!(enabled(&home.path().join("settings.toml")), "default on");
        std::fs::write(home.path().join("settings.toml"), "favicons = false\n").unwrap();
        assert!(!enabled(&home.path().join("settings.toml")));
        assert_eq!(Favicons::new(&vaults).get("cached.example"), None);
    }
}
