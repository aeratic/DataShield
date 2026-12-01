//! "Import from": another password manager's export into the open vault.
//!
//! The parsing lives in `datashield_core::import`; this file reads the picked
//! file, builds the preview the webview shows, and merges the bundle into the
//! vault. Like the vault picker, the webview never names a path: the native
//! dialog's choice is kept in the app state and only its file name crosses.

use datashield_core::import::{self, ApplyReport, ImportBundle, Source};
use datashield_core::model::SecretString;
use datashield_core::vault::Vault;
use serde::Serialize;
use std::path::Path;
use zeroize::Zeroize;

/// Exports above this size are refused (a vault export is text; 1PUX/zip
/// files carry no attachments' bytes we would read).
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

pub mod code {
    pub const TOO_LARGE: &str = "import_too_large";
    pub const UNREADABLE: &str = "unreadable";
    pub const NOTHING_PICKED: &str = "import_nothing_picked";
    pub const SAVE_FAILED: &str = "save_failed";
}

/// The file the user picked, as the webview learns it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    pub name: String,
    /// The detected format, `None` when the file is not one we know.
    pub source: Option<Source>,
    pub product: Option<&'static str>,
    pub format: Option<&'static str>,
    pub needs_password: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub id: String,
    /// The name of a custom category the import would create (built-ins are
    /// named by the webview).
    pub name: Option<String>,
    pub count: usize,
    pub new: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub source: Source,
    pub product: &'static str,
    pub format: &'static str,
    pub total: usize,
    pub counts: Vec<CategoryCount>,
    pub warnings: Vec<String>,
    /// Items that already look present in the vault (label + user + site).
    pub duplicates: usize,
    /// Records of the export left out while reading (trash, repeats…).
    pub skipped: usize,
}

/// Reads the export (bounded) — the caller wipes the buffer.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|_| code::UNREADABLE)?;
    if meta.len() > MAX_BYTES {
        return Err(code::TOO_LARGE.into());
    }
    std::fs::read(path).map_err(|_| code::UNREADABLE.into())
}

pub fn pick_info(path: &Path, product: Option<&str>) -> Result<Picked, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut bytes = read(path)?;
    let source = import::detect_for(&bytes, &name, product);
    bytes.zeroize();
    Ok(Picked {
        name,
        source,
        product: source.map(|s| s.product()),
        format: source.map(|s| s.format()),
        needs_password: source.map(|s| s.needs_password()).unwrap_or(false),
    })
}

/// Detects and parses the file.
pub fn bundle(path: &Path, product: Option<&str>, password: Option<&SecretString>) -> Result<ImportBundle, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut bytes = read(path)?;
    let r = match import::detect_for(&bytes, &name, product) {
        Some(source) => import::parse(source, &bytes, password).map_err(|e| e.code().to_string()),
        None => Err(import::ImportError::Unrecognised.code().to_string()),
    };
    bytes.zeroize();
    r
}

pub fn preview(b: &ImportBundle, vault: &Vault) -> Preview {
    let counts = b
        .counts()
        .into_iter()
        .map(|(id, count)| {
            let new = b.categories.iter().find(|c| c.id == id);
            let have = new.and_then(|n| vault.content.categories.iter().find(|d| d.name.eq_ignore_ascii_case(&n.name) || d.id == n.id));
            CategoryCount {
                name: have.map(|d| d.name.clone()).or_else(|| new.map(|n| n.name.clone())),
                id: have.map(|d| d.id.clone()).unwrap_or(id),
                count,
                new: new.is_some() && have.is_none(),
            }
        })
        .collect();
    Preview {
        source: b.source,
        product: b.source.product(),
        format: b.source.format(),
        total: b.items.len(),
        counts,
        warnings: b.warnings.clone(),
        duplicates: import::duplicates(b, vault.items()).len(),
        skipped: b.skipped,
    }
}

/// Merges the bundle and saves; on a failed save the vault is put back as it
/// was.
pub fn apply(vault: &mut Vault, b: ImportBundle, skip_duplicates: bool, progress: impl FnMut(usize, usize)) -> Result<ApplyReport, String> {
    let skip = if skip_duplicates { import::duplicates(&b, vault.items()) } else { Vec::new() };
    let (items, cats) = (vault.content.items.len(), vault.content.categories.len());
    let report = import::apply(b, &mut vault.content, &skip, crate::edit::ICON_KEY, progress);
    if report.imported == 0 && report.categories_created == 0 {
        return Ok(report);
    }
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        vault.content.items.truncate(items);
        vault.content.categories.truncate(cats);
        return Err(code::SAVE_FAILED.into());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::crypto::{Algorithm, KdfSpec, Pbkdf2Hash};

    #[test]
    fn a_chrome_csv_previews_then_applies_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let kdf = KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(dir.path(), "demo", "demopassword", Algorithm::Aes256Gcm, kdf, "Vanilla").unwrap();
        let csv = dir.path().join("Chrome Passwords.csv");
        std::fs::write(&csv, "name,url,username,password,note\nShop,https://shop.example.com,ada,pw,\n").unwrap();
        let info = pick_info(&csv, Some("chrome")).unwrap();
        assert_eq!((info.product, info.needs_password), (Some("chrome"), false));
        let b = bundle(&csv, Some("chrome"), None).unwrap();
        let p = preview(&b, &v);
        assert_eq!((p.total, p.duplicates), (1, 0));
        let mut ticks = 0;
        let r = apply(&mut v, b, true, |_, _| ticks += 1).unwrap();
        assert_eq!(r.imported, 1);
        assert_eq!(ticks, 1);
        // a second import of the same file finds it already present
        let b = bundle(&csv, Some("chrome"), None).unwrap();
        assert_eq!(preview(&b, &v).duplicates, 1);
        let r = apply(&mut v, b, true, |_, _| {}).unwrap();
        assert_eq!((r.imported, r.skipped), (0, 1));
        let again = Vault::open(dir.path(), "demo", "demopassword").unwrap();
        assert_eq!(again.items().len(), 1);
    }
}
