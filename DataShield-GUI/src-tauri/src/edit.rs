//! Writing to the vault: the item editor, categories, the password generator,
//! new vaults and the master password. Pure functions over a [`Vault`] so the
//! Tauri commands in `lib.rs` stay thin and everything here is unit-tested.
//!
//! Secrets and the editor: the draft the webview sends back carries a value
//! only for a field the user actually typed into. An existing field sent with
//! `value: None` KEEPS its stored value, so opening and saving an item never
//! needs the secret to travel to the webview and back. Pictures never travel
//! as bytes either: a picked file is staged here under a random token.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use datashield_core::crypto::{self, Algorithm, KdfSpec};
use datashield_core::model::{self, CategoryDef, FieldType, Item, ItemField, SecretString, BUILTINS};
use datashield_core::vault::{self, Vault};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use zeroize::Zeroizing;

/// Error codes (the frontend words them, see `src/strings.ts`).
pub mod code {
    pub const NO_LABEL: &str = "no_label";
    pub const SAVE_FAILED: &str = "save_failed";
    pub const NOT_FOUND: &str = "not_found";
    pub const BAD_NAME: &str = "bad_name";
    pub const NAME_TAKEN: &str = "name_taken";
    pub const NOT_EMPTY: &str = "category_not_empty";
    pub const WEAK: &str = "password_too_short";
    pub const MISMATCH: &str = "password_mismatch";
    pub const WRONG_PASSWORD: &str = "wrong_password";
    pub const BAD_IMAGE: &str = "bad_image";
    pub const IMAGE_TOO_LARGE: &str = "image_too_large";
    pub const VAULT_EXISTS: &str = "vault_exists";
    pub const UNREADABLE: &str = "unreadable";
}

/// The shortest master password a new vault (or a change) accepts.
pub const MIN_MASTER: usize = 8;
/// The TUI's import cap (`image_field::MAX_BYTES`).
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// Where an image field's metadata lives (`image_field::META_KEY`).
pub const IMAGE_META: &str = "x_image";
/// Where a custom category keeps its icon (additive `extra` member).
pub const ICON_KEY: &str = "x_icon";

// ------------------------------------------------------------------ drafts

/// One field as the editor sends it back.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DraftField {
    /// The index of the stored field this row edits; `None` for a new row.
    pub orig: Option<usize>,
    /// Template key for a new row (a built-in key such as `password`); a new
    /// row without one gets a key slugged from its label.
    pub key: Option<String>,
    pub kind: String,
    pub label: Option<String>,
    /// `None` keeps the stored value of `orig` (an untouched secret).
    pub value: Option<String>,
    /// A picture staged by `pick_image`, replacing the value.
    pub image: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// `None` creates a new item.
    pub id: Option<String>,
    pub category: String,
    pub label: String,
    pub favorite: bool,
    pub fields: Vec<DraftField>,
}

/// A picture read from disk, waiting for the draft that uses it.
pub struct StagedImage {
    pub b64: Zeroizing<String>,
    pub mime: &'static str,
    pub bytes: u64,
}

fn unique_key(base: &str, taken: &[String]) -> String {
    let base = if base.is_empty() { "field".to_string() } else { base.to_string() };
    if !taken.contains(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}_{n}")).find(|k| !taken.contains(k)).unwrap()
}

/// Builds the new field list for `draft` from the stored `old` fields (if
/// any). Empty values are dropped, as in the TUI. Pure: nothing is written.
pub fn build_fields(
    old: Option<&[ItemField]>,
    draft: &[DraftField],
    staged: &mut HashMap<String, StagedImage>,
) -> Result<Vec<ItemField>, String> {
    let mut out: Vec<ItemField> = Vec::new();
    for d in draft {
        let ftype = FieldType::from(d.kind.clone());
        let prev = d.orig.and_then(|i| old.and_then(|o| o.get(i)));
        let label = d.label.as_ref().map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
        let mut extra = prev.map(|p| p.extra.clone()).unwrap_or_default();
        let value: SecretString = if let Some(token) = &d.image {
            let img = staged.remove(token).ok_or(code::BAD_IMAGE)?;
            extra.insert(IMAGE_META.into(), serde_json::json!({ "mime": img.mime, "bytes": img.bytes }));
            SecretString::new(img.b64.as_str())
        } else {
            match (&d.value, prev) {
                (Some(v), _) => SecretString::new(if ftype == FieldType::Note { v.as_str() } else { v.trim() }),
                (None, Some(p)) => SecretString::new(p.value.as_str()),
                (None, None) => continue,
            }
        };
        if value.is_empty() {
            continue;
        }
        if ftype != FieldType::Image {
            extra.remove(IMAGE_META);
        }
        let taken: Vec<String> = out.iter().map(|f| f.key.clone()).collect();
        let key = match (prev, &d.key) {
            (Some(p), _) if !taken.contains(&p.key) => p.key.clone(),
            (_, Some(k)) if !k.is_empty() => unique_key(&model::slugify(k), &taken),
            _ => unique_key(&model::slugify(label.as_deref().unwrap_or(ftype.token())), &taken),
        };
        let secret = prev.filter(|p| p.ftype == ftype).map(|p| p.secret).unwrap_or_else(|| ftype.default_secret() || (ftype == FieldType::Note && key == "private_key"));
        out.push(ItemField { key, ftype, label, value, secret, extra });
    }
    Ok(out)
}

/// Applies a draft (new or edited item) and saves; rolls back on a failed
/// write. Returns the item id.
pub fn save_draft(vault: &mut Vault, draft: Draft, staged: &mut HashMap<String, StagedImage>) -> Result<String, String> {
    let label = draft.label.trim().to_string();
    if label.is_empty() {
        return Err(code::NO_LABEL.into());
    }
    match &draft.id {
        Some(id) => {
            let idx = vault.find_by_id(id).ok_or(code::NOT_FOUND)?;
            let fields = build_fields(Some(&vault.items()[idx].fields), &draft.fields, staged)?;
            let item = &mut vault.items_mut()[idx];
            let prev_label = std::mem::replace(&mut item.label, label);
            let prev_fields = std::mem::replace(&mut item.fields, fields);
            let prev_cat = std::mem::replace(&mut item.category, draft.category.clone());
            let prev_fav = std::mem::replace(&mut item.favorite, draft.favorite);
            let prev_mod = item.modified_at.replace(model::now_rfc3339());
            vault.content.bump_sync_counter("local");
            if vault.save().is_err() {
                let item = &mut vault.items_mut()[idx];
                item.label = prev_label;
                item.fields = prev_fields;
                item.category = prev_cat;
                item.favorite = prev_fav;
                item.modified_at = prev_mod;
                return Err(code::SAVE_FAILED.into());
            }
            Ok(id.clone())
        }
        None => {
            let mut item = Item::new(&draft.category, &label);
            item.favorite = draft.favorite;
            item.fields = build_fields(None, &draft.fields, staged)?;
            let id = item.id.clone();
            vault.items_mut().push(item);
            vault.content.bump_sync_counter("local");
            if vault.save().is_err() {
                vault.items_mut().pop();
                return Err(code::SAVE_FAILED.into());
            }
            Ok(id)
        }
    }
}

pub fn delete_item(vault: &mut Vault, id: &str) -> Result<(), String> {
    let idx = vault.find_by_id(id).ok_or(code::NOT_FOUND)?;
    let item = vault.items_mut().remove(idx);
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        vault.items_mut().insert(idx, item);
        return Err(code::SAVE_FAILED.into());
    }
    Ok(())
}

pub fn set_favorite(vault: &mut Vault, id: &str, on: bool) -> Result<bool, String> {
    let idx = vault.find_by_id(id).ok_or(code::NOT_FOUND)?;
    if vault.items()[idx].favorite == on {
        return Ok(on);
    }
    vault.toggle_favorite(id).map_err(|_| code::SAVE_FAILED.to_string())
}

// -------------------------------------------------------------- templates

/// One slot of a category template (metadata only).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TemplateField {
    pub key: String,
    pub kind: String,
    pub label: Option<String>,
    pub secret: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInfo {
    pub id: String,
    /// `None` for a built-in category (the frontend names it).
    pub name: Option<String>,
    pub custom: bool,
    pub icon: Option<String>,
    pub template: Vec<TemplateField>,
}

/// Every category this vault can file an item under: built-ins first, then
/// the custom ones in creation order. A custom def shadows a built-in id.
pub fn categories(vault: &Vault) -> Vec<CategoryInfo> {
    let mut out: Vec<CategoryInfo> = BUILTINS
        .iter()
        .filter(|b| !vault.content.categories.iter().any(|c| c.id == b.id))
        .map(|b| CategoryInfo {
            id: b.id.into(),
            name: None,
            custom: false,
            icon: None,
            template: b
                .fields
                .iter()
                .map(|f| TemplateField { key: f.key.into(), kind: f.ftype.token().into(), label: None, secret: f.secret })
                .collect(),
        })
        .collect();
    for c in &vault.content.categories {
        out.push(CategoryInfo {
            id: c.id.clone(),
            name: Some(c.name.clone()),
            custom: true,
            icon: c.extra.get(ICON_KEY).and_then(|v| v.as_str()).map(String::from),
            template: c
                .fields
                .iter()
                .map(|f| TemplateField { key: f.key.clone(), kind: f.ftype.token().into(), label: f.label.clone(), secret: f.secret })
                .collect(),
        });
    }
    out
}

pub fn add_category(vault: &mut Vault, name: &str, icon: Option<&str>) -> Result<String, String> {
    let name = name.trim();
    let id = model::slugify(name);
    if name.is_empty() || id.is_empty() {
        return Err(code::BAD_NAME.into());
    }
    if model::is_reserved_category_id(&id) || vault.content.categories.iter().any(|c| c.id == id || c.name.eq_ignore_ascii_case(name)) {
        return Err(code::NAME_TAKEN.into());
    }
    let mut extra = serde_json::Map::new();
    if let Some(icon) = icon.filter(|i| !i.is_empty()) {
        extra.insert(ICON_KEY.into(), serde_json::Value::String(icon.into()));
    }
    let notes = model::FieldSpec {
        key: "notes".into(),
        ftype: FieldType::Note,
        label: None,
        secret: false,
        required: false,
        extra: serde_json::Map::new(),
    };
    vault.content.categories.push(CategoryDef {
        id: id.clone(),
        name: name.to_string(),
        fields: vec![notes],
        created_at: Some(model::now_rfc3339()),
        extra,
    });
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        vault.content.categories.pop();
        return Err(code::SAVE_FAILED.into());
    }
    Ok(id)
}

pub fn rename_category(vault: &mut Vault, id: &str, name: &str, icon: Option<&str>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(code::BAD_NAME.into());
    }
    if vault.content.categories.iter().any(|c| c.id != id && c.name.eq_ignore_ascii_case(name)) {
        return Err(code::NAME_TAKEN.into());
    }
    let idx = vault.content.categories.iter().position(|c| c.id == id).ok_or(code::NOT_FOUND)?;
    let def = &mut vault.content.categories[idx];
    let prev_name = std::mem::replace(&mut def.name, name.to_string());
    let prev_icon = def.extra.get(ICON_KEY).cloned();
    if let Some(icon) = icon {
        def.extra.insert(ICON_KEY.into(), serde_json::Value::String(icon.into()));
    }
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        let def = &mut vault.content.categories[idx];
        def.name = prev_name;
        match prev_icon {
            Some(v) => def.extra.insert(ICON_KEY.into(), v),
            None => def.extra.remove(ICON_KEY),
        };
        return Err(code::SAVE_FAILED.into());
    }
    Ok(())
}

/// Deletes a custom category. Refused while items use it, unless `move_to`
/// names another category: those items move there first (one save).
pub fn delete_category(vault: &mut Vault, id: &str, move_to: Option<&str>) -> Result<(), String> {
    let idx = vault.content.categories.iter().position(|c| c.id == id).ok_or(code::NOT_FOUND)?;
    let users: Vec<usize> = vault.items().iter().enumerate().filter(|(_, i)| i.category == id).map(|(n, _)| n).collect();
    if !users.is_empty() {
        let to = move_to.filter(|t| *t != id).ok_or(code::NOT_EMPTY)?;
        if !categories(vault).iter().any(|c| c.id == to) {
            return Err(code::NOT_FOUND.into());
        }
        for &n in &users {
            vault.items_mut()[n].category = to.to_string();
        }
    }
    let def = vault.content.categories.remove(idx);
    vault.content.bump_sync_counter("local");
    if vault.save().is_err() {
        vault.content.categories.insert(idx, def);
        for &n in &users {
            vault.items_mut()[n].category = id.to_string();
        }
        return Err(code::SAVE_FAILED.into());
    }
    Ok(())
}

// --------------------------------------------------------- password generator

pub const LOWER: &str = "abcdefghijkmnopqrstuvwxyz";
pub const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
pub const DIGITS: &str = "23456789";
pub const SYMBOLS: &str = "!#$%&*+-=?@^_~.:;";
pub const GEN_MIN: usize = 8;
pub const GEN_MAX: usize = 128;

/// A uniformly random index below `n` (rejection sampling: no modulo bias).
fn below(n: usize) -> usize {
    debug_assert!(n > 0 && n <= 256);
    let limit = 256 - (256 % n);
    loop {
        let b = crypto::random_bytes(1)[0] as usize;
        if b < limit {
            return b % n;
        }
    }
}

/// The alphabet the generator draws from (look-alikes 0/O, 1/l/I left out).
pub fn alphabet(symbols: bool) -> Vec<char> {
    let mut a: String = [LOWER, UPPER, DIGITS].concat();
    if symbols {
        a.push_str(SYMBOLS);
    }
    a.chars().collect()
}

/// Bits of entropy of a password of `length` drawn from the alphabet.
#[allow(dead_code)] // used by the tests and documented for the UI
pub fn entropy_bits(length: usize, symbols: bool) -> f64 {
    length as f64 * (alphabet(symbols).len() as f64).log2()
}

/// A random password: `length` (clamped 8..=128) chars from the alphabet,
/// with at least one character of every class in use.
pub fn generate_password(length: usize, symbols: bool) -> Zeroizing<String> {
    let length = length.clamp(GEN_MIN, GEN_MAX);
    let classes: Vec<Vec<char>> = [Some(LOWER), Some(UPPER), Some(DIGITS), symbols.then_some(SYMBOLS)]
        .into_iter()
        .flatten()
        .map(|s| s.chars().collect())
        .collect();
    let all = alphabet(symbols);
    loop {
        let pw: Zeroizing<Vec<char>> = Zeroizing::new((0..length).map(|_| all[below(all.len())]).collect());
        if classes.iter().all(|c| pw.iter().any(|ch| c.contains(ch))) {
            return Zeroizing::new(pw.iter().collect());
        }
    }
}

// ------------------------------------------------------------------ images

/// Reads and checks a picture file the way the TUI's `image_field::import`
/// does: size first, then the magic number, then a bounded decode.
pub fn import_image(path: &Path) -> Result<StagedImage, String> {
    let meta = std::fs::metadata(path).map_err(|_| code::BAD_IMAGE)?;
    if !meta.is_file() {
        return Err(code::BAD_IMAGE.into());
    }
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(code::IMAGE_TOO_LARGE.into());
    }
    let bytes = Zeroizing::new(std::fs::read(path).map_err(|_| code::BAD_IMAGE)?);
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err(code::IMAGE_TOO_LARGE.into());
    }
    let mime = match image::guess_format(&bytes).map_err(|_| code::BAD_IMAGE)? {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Gif => "image/gif",
        _ => return Err(code::BAD_IMAGE.into()),
    };
    let field = ItemField {
        key: "probe".into(),
        ftype: FieldType::Image,
        label: None,
        value: SecretString::new(B64.encode(&bytes[..])),
        secret: true,
        extra: Default::default(),
    };
    if crate::picture::data_url(&field).is_none() {
        return Err(code::BAD_IMAGE.into());
    }
    Ok(StagedImage { b64: Zeroizing::new(field.value.as_str().to_string()), mime, bytes: bytes.len() as u64 })
}

/// A preview of a staged picture for the editor (it is the user's own file).
pub fn staged_preview(img: &StagedImage) -> Option<String> {
    let field = ItemField {
        key: "probe".into(),
        ftype: FieldType::Image,
        label: None,
        value: SecretString::new(img.b64.as_str()),
        secret: true,
        extra: Default::default(),
    };
    crate::picture::data_url(&field)
}

// ------------------------------------------------------------------ vaults

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CryptoChoice {
    pub name: String,
    pub note: String,
    pub hardened: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CryptoChoices {
    pub algorithms: Vec<CryptoChoice>,
    pub kdfs: Vec<CryptoChoice>,
    pub default_algorithm: String,
    pub default_kdf: String,
}

pub fn crypto_choices() -> CryptoChoices {
    CryptoChoices {
        algorithms: Algorithm::ALL.iter().map(|a| CryptoChoice { name: a.name().into(), note: a.note().into(), hardened: true }).collect(),
        kdfs: KdfSpec::ALL
            .iter()
            .map(|k| CryptoChoice { name: k.name().into(), note: k.description(), hardened: !k.below_owasp() && k.is_sane() && !matches!(k, KdfSpec::Hkdf { .. } | KdfSpec::Blake3) })
            .collect(),
        default_algorithm: Algorithm::Aes256Gcm.name().into(),
        default_kdf: KdfSpec::default().name().into(),
    }
}

pub fn check_new_password(password: &str, confirm: &str) -> Result<(), String> {
    if password.chars().count() < MIN_MASTER {
        return Err(code::WEAK.into());
    }
    if password != confirm {
        return Err(code::MISMATCH.into());
    }
    Ok(())
}

/// Creates a vault in `dir` (the TUI's create: same defaults, style Vanilla).
pub fn create_vault(dir: &Path, name: &str, password: &str, confirm: &str, algorithm: Option<&str>, kdf: Option<&str>) -> Result<Vault, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(|c| c.is_control() || c == '/' || c == '\\') {
        return Err(code::BAD_NAME.into());
    }
    if vault::vault_exists(dir, name) {
        return Err(code::VAULT_EXISTS.into());
    }
    check_new_password(password, confirm)?;
    let algorithm = algorithm.and_then(Algorithm::from_name).unwrap_or(Algorithm::Aes256Gcm);
    let kdf = kdf.and_then(KdfSpec::from_name).unwrap_or_default();
    Vault::create(dir, name, password, algorithm, kdf, "Vanilla").map_err(|_| code::SAVE_FAILED.to_string())
}

pub fn change_password(vault: &mut Vault, current: &str, new: &str, confirm: &str) -> Result<(), String> {
    if !vault.verify_password(current) {
        return Err(code::WRONG_PASSWORD.into());
    }
    check_new_password(new, confirm)?;
    vault.change_password(new).map_err(|_| code::SAVE_FAILED.to_string())
}

/// The TUI's import: open a vault file from anywhere, then re-home it into the
/// data directory (fresh nonce, atomic write). The source file is untouched.
pub fn import_vault(dir: &Path, source: &Path, password: &str) -> Result<Vault, String> {
    let mut opened = Vault::open_file(source, password).map_err(|e| match e {
        vault::UnlockError::WrongPassword => code::WRONG_PASSWORD,
        vault::UnlockError::Corrupted(_) => code::UNREADABLE,
    })?;
    let target = vault::vault_path(dir, &opened.username);
    if target == source {
        return Ok(opened);
    }
    if vault::vault_exists(dir, &opened.username) {
        return Err(code::VAULT_EXISTS.into());
    }
    opened.path = target;
    opened.save().map_err(|_| code::SAVE_FAILED.to_string())?;
    Ok(opened)
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::crypto::Pbkdf2Hash;

    fn fast() -> KdfSpec {
        KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 }
    }

    fn vault(dir: &Path) -> Vault {
        Vault::create(dir, "T", "pw-test-123", Algorithm::Aes256Gcm, fast(), "Vanilla").unwrap()
    }

    fn df(orig: Option<usize>, key: Option<&str>, kind: &str, label: Option<&str>, value: Option<&str>) -> DraftField {
        DraftField { orig, key: key.map(String::from), kind: kind.into(), label: label.map(String::from), value: value.map(String::from), image: None }
    }

    fn reopen(dir: &Path) -> Vault {
        Vault::open(dir, "T", "pw-test-123").unwrap()
    }

    #[test]
    fn new_then_edit_round_trips_label_fields_and_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = vault(dir.path());
        let mut staged = HashMap::new();
        let draft = Draft {
            id: None,
            category: "login".into(),
            label: "  Acme  ".into(),
            favorite: false,
            fields: vec![
                df(None, Some("username"), "username", None, Some("alice")),
                df(None, Some("password"), "password", None, Some("s3cret-old")),
                df(None, Some("email"), "email", None, Some("")),
                df(None, None, "text", Some("Recovery word"), Some("tulip")),
            ],
        };
        let id = save_draft(&mut v, draft, &mut staged).unwrap();
        drop(v);
        let mut v = reopen(dir.path());
        let it = &v.items()[0];
        assert_eq!(it.label, "Acme");
        let keys: Vec<&str> = it.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["username", "password", "recovery_word"], "empty email dropped");
        assert!(it.fields[1].secret && it.fields[2].label.as_deref() == Some("Recovery word"));
        assert!(it.modified_at.is_none());

        // edit: reorder, keep the secret untouched (value None), rename, star, move category
        let draft = Draft {
            id: Some(id.clone()),
            category: "account".into(),
            label: "Acme Corp".into(),
            favorite: true,
            fields: vec![
                df(Some(2), None, "text", Some("Recovery word"), Some("rose")),
                df(Some(1), None, "password", None, None),
                df(Some(0), None, "username", None, Some("bob")),
            ],
        };
        save_draft(&mut v, draft, &mut staged).unwrap();
        drop(v);
        let v = reopen(dir.path());
        let it = &v.items()[0];
        assert_eq!((it.label.as_str(), it.category.as_str(), it.favorite), ("Acme Corp", "account", true));
        let got: Vec<(&str, &str)> = it.fields.iter().map(|f| (f.key.as_str(), f.value.as_str())).collect();
        assert_eq!(got, [("recovery_word", "rose"), ("password", "s3cret-old"), ("username", "bob")]);
        assert!(it.modified_at.is_some());
    }

    #[test]
    fn removing_a_row_drops_the_field_and_label_is_required() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = vault(dir.path());
        let mut st = HashMap::new();
        let id = save_draft(&mut v, Draft { id: None, category: "note".into(), label: "N".into(), favorite: false,
            fields: vec![df(None, Some("body"), "note", None, Some("line 1\nline 2 ")), df(None, Some("url"), "url", None, Some("x.example"))] }, &mut st).unwrap();
        assert_eq!(v.items()[0].fields[0].value.as_str(), "line 1\nline 2 ", "notes keep their whitespace");
        save_draft(&mut v, Draft { id: Some(id.clone()), category: "note".into(), label: "N".into(), favorite: false,
            fields: vec![df(Some(1), None, "url", None, None)] }, &mut st).unwrap();
        assert_eq!(v.items()[0].fields.len(), 1);
        assert_eq!(v.items()[0].fields[0].key, "url");
        let e = save_draft(&mut v, Draft { id: Some(id), category: "note".into(), label: " ".into(), favorite: false, fields: vec![] }, &mut st);
        assert_eq!(e.err().unwrap(), code::NO_LABEL);
    }

    #[test]
    fn delete_item_persists() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = vault(dir.path());
        let mut st = HashMap::new();
        let a = save_draft(&mut v, Draft { id: None, category: "login".into(), label: "A".into(), favorite: false, fields: vec![] }, &mut st).unwrap();
        save_draft(&mut v, Draft { id: None, category: "login".into(), label: "B".into(), favorite: false, fields: vec![] }, &mut st).unwrap();
        delete_item(&mut v, &a).unwrap();
        assert_eq!(delete_item(&mut v, &a).err().unwrap(), code::NOT_FOUND);
        drop(v);
        let v = reopen(dir.path());
        assert_eq!(v.items().len(), 1);
        assert_eq!(v.items()[0].label, "B");
    }

    #[test]
    fn categories_add_rename_delete_and_move() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = vault(dir.path());
        let id = add_category(&mut v, "Databases", Some("server")).unwrap();
        assert_eq!(id, "databases");
        assert_eq!(add_category(&mut v, "databases", None).err().unwrap(), code::NAME_TAKEN);
        assert_eq!(add_category(&mut v, "Login", None).err().unwrap(), code::NAME_TAKEN, "built-in ids are reserved");
        assert_eq!(add_category(&mut v, "  ", None).err().unwrap(), code::BAD_NAME);
        drop(v);
        let mut v = reopen(dir.path());
        let c = categories(&v).into_iter().find(|c| c.id == "databases").unwrap();
        assert!(c.custom && c.icon.as_deref() == Some("server") && c.name.as_deref() == Some("Databases"));
        rename_category(&mut v, "databases", "DB servers", None).unwrap();
        let mut st = HashMap::new();
        save_draft(&mut v, Draft { id: None, category: "databases".into(), label: "pg".into(), favorite: false, fields: vec![] }, &mut st).unwrap();
        assert_eq!(delete_category(&mut v, "databases", None).err().unwrap(), code::NOT_EMPTY);
        delete_category(&mut v, "databases", Some("login")).unwrap();
        drop(v);
        let v = reopen(dir.path());
        assert!(v.content.categories.is_empty());
        assert_eq!(v.items()[0].category, "login");
    }

    #[test]
    fn create_vault_validates_and_opens() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(create_vault(dir.path(), "New", "short", "short", None, None).err().unwrap(), code::WEAK);
        assert_eq!(create_vault(dir.path(), "New", "long-enough-1", "long-enough-2", None, None).err().unwrap(), code::MISMATCH);
        assert_eq!(create_vault(dir.path(), " ", "long-enough-1", "long-enough-1", None, None).err().unwrap(), code::BAD_NAME);
        let v = create_vault(dir.path(), "New", "long-enough-1", "long-enough-1", Some("XChaCha20-Poly1305"), Some(fast().name())).unwrap();
        assert_eq!(v.algorithm, Algorithm::XChaCha20Poly1305);
        drop(v);
        assert_eq!(create_vault(dir.path(), "New", "long-enough-1", "long-enough-1", None, None).err().unwrap(), code::VAULT_EXISTS);
        assert!(Vault::open(dir.path(), "New", "long-enough-1").is_ok());
        let h = vault::header_tech(&vault::vault_path(dir.path(), "New")).unwrap();
        assert_eq!(h.algorithm, "XChaCha20-Poly1305");
    }

    #[test]
    fn change_password_needs_the_current_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = vault(dir.path());
        assert_eq!(change_password(&mut v, "nope", "brand-new-pw", "brand-new-pw").err().unwrap(), code::WRONG_PASSWORD);
        assert_eq!(change_password(&mut v, "pw-test-123", "brand-new-pw", "brand-new-px").err().unwrap(), code::MISMATCH);
        change_password(&mut v, "pw-test-123", "brand-new-pw", "brand-new-pw").unwrap();
        drop(v);
        assert!(Vault::open(dir.path(), "T", "pw-test-123").is_err());
        assert!(Vault::open(dir.path(), "T", "brand-new-pw").is_ok());
    }

    #[test]
    fn import_rehomes_a_vault_file() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        drop(vault(src.path()));
        let path = vault::vault_path(src.path(), "T");
        assert_eq!(import_vault(dst.path(), &path, "bad").err().unwrap(), code::WRONG_PASSWORD);
        import_vault(dst.path(), &path, "pw-test-123").unwrap();
        assert_eq!(vault::list_vaults(dst.path()), vec!["T".to_string()]);
        assert_eq!(import_vault(dst.path(), &path, "pw-test-123").err().unwrap(), code::VAULT_EXISTS);
    }

    #[test]
    fn generator_lengths_charsets_and_entropy() {
        for &(len, sym) in &[(8, false), (20, true), (64, true), (128, false)] {
            let pw = generate_password(len, sym);
            assert_eq!(pw.chars().count(), len);
            let a = alphabet(sym);
            assert!(pw.chars().all(|c| a.contains(&c)));
            assert!(pw.chars().any(|c| LOWER.contains(c)) && pw.chars().any(|c| UPPER.contains(c)) && pw.chars().any(|c| DIGITS.contains(c)));
            assert_eq!(pw.chars().any(|c| SYMBOLS.contains(c)), sym, "symbols only when asked");
        }
        assert_eq!(generate_password(2, false).len(), GEN_MIN);
        assert_eq!(generate_password(999, false).len(), GEN_MAX);
        assert_eq!(alphabet(false).len(), 57);
        assert_eq!(alphabet(true).len(), 74);
        assert!(entropy_bits(20, true) > 120.0);
        assert!(entropy_bits(16, false) > 90.0);
        // no two of many draws collide, and every symbol of the alphabet shows up
        let draws: Vec<String> = (0..200).map(|_| generate_password(20, true).to_string()).collect();
        let uniq: std::collections::HashSet<_> = draws.iter().collect();
        assert_eq!(uniq.len(), draws.len());
        let all: String = draws.concat();
        assert!(alphabet(true).iter().all(|c| all.contains(*c)));
        // rough uniformity: no character more than 3x its expected share
        let expected = all.chars().count() as f64 / 74.0;
        for c in alphabet(true) {
            let n = all.chars().filter(|x| *x == c).count() as f64;
            assert!(n < expected * 3.0 && n > expected / 3.0, "{c} drawn {n} times, expected ~{expected}");
        }
    }

    #[test]
    fn images_are_checked_and_stored_like_the_tui() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        image::RgbaImage::from_pixel(4, 3, image::Rgba([200, 10, 10, 255])).save(&png).unwrap();
        let txt = dir.path().join("a.txt");
        std::fs::write(&txt, b"not a picture").unwrap();
        assert_eq!(import_image(&txt).err().unwrap(), code::BAD_IMAGE);
        let img = import_image(&png).unwrap();
        assert_eq!(img.mime, "image/png");
        let mut st = HashMap::new();
        st.insert("tok".to_string(), img);
        let mut v = vault(dir.path());
        let mut f = df(None, Some("photo_front"), "image", None, None);
        f.image = Some("tok".into());
        save_draft(&mut v, Draft { id: None, category: "identity".into(), label: "ID".into(), favorite: false, fields: vec![f] }, &mut st).unwrap();
        let field = &v.items()[0].fields[0];
        assert!(field.secret && field.ftype == FieldType::Image);
        assert_eq!(field.extra[IMAGE_META]["mime"], "image/png");
        assert!(st.is_empty(), "a staged picture is used once");
    }

    /// Round trip on the throw-away demo home (never a real vault):
    ///   DS_ROUNDTRIP_HOME=<scratch>/dshome DS_ROUNDTRIP_PASSWORD=... \
    ///     cargo test -p datashield-gui demo_home_round_trip -- --ignored
    #[test]
    #[ignore]
    fn demo_home_round_trip() {
        let home = std::path::PathBuf::from(std::env::var("DS_ROUNDTRIP_HOME").expect("DS_ROUNDTRIP_HOME"));
        let pw = std::env::var("DS_ROUNDTRIP_PASSWORD").expect("DS_ROUNDTRIP_PASSWORD");
        let dir = home.join("UsersVaultData");
        let mut v = Vault::open(&dir, "Demo", &pw).unwrap();
        let before = v.items().len();
        let mut st = HashMap::new();
        let id = save_draft(&mut v, Draft { id: None, category: "login".into(), label: "GUI round trip".into(), favorite: false,
            fields: vec![df(None, Some("username"), "username", None, Some("rt-user")), df(None, Some("password"), "password", None, Some(&generate_password(24, true)))] }, &mut st).unwrap();
        drop(v);
        let mut v = Vault::open(&dir, "Demo", &pw).unwrap();
        assert_eq!(v.items().len(), before + 1);
        save_draft(&mut v, Draft { id: Some(id.clone()), category: "login".into(), label: "GUI round trip (edited)".into(), favorite: true,
            fields: vec![df(Some(1), None, "password", None, None), df(Some(0), None, "username", None, Some("rt-user-2"))] }, &mut st).unwrap();
        drop(v);
        let mut v = Vault::open(&dir, "Demo", &pw).unwrap();
        let it = &v.items()[v.find_by_id(&id).unwrap()];
        assert_eq!(it.label, "GUI round trip (edited)");
        assert_eq!(it.fields[0].key, "password");
        assert_eq!(it.fields[0].value.as_str().len(), 24);
        assert_eq!(it.fields[1].value.as_str(), "rt-user-2");
        assert!(it.favorite && it.modified_at.is_some());
        delete_item(&mut v, &id).unwrap();
        drop(v);
        let v = Vault::open(&dir, "Demo", &pw).unwrap();
        assert_eq!(v.items().len(), before);
        assert!(v.find_by_id(&id).is_none());
    }
}
