//! "Import from": turns a vault exported by another password manager into
//! DataShield items.
//!
//! Everything here is a pure function over bytes: no file is opened, nothing
//! is written. A front-end reads the export, calls [`detect`] and [`parse`],
//! shows the [`ImportBundle`] as a preview, and finally hands it to [`apply`],
//! which merges it into the open vault's content (the caller then saves).
//!
//! Secrets travel as [`SecretString`] from the moment they leave the source
//! format; the intermediate buffers (the decoded file, CSV cells, JSON trees
//! cannot be wiped in place) are kept as short-lived as possible and the ones
//! we own are zeroized on drop (see [`table::Table`] and [`Wiped`]).
//!
//! The formats and their mappings are documented in
//! `DataShield-GUI/design/import/RESEARCH.md`.

mod bitwarden;
mod dashlane;
mod enpass;
mod keepass;
mod keeper;
mod lastpass;
mod onepassword;
mod proton;
mod simple;
mod table;

use crate::model::{self, FieldType, Item, ItemField, SecretString, VaultContent};
use serde::Serialize;
use std::collections::HashSet;
use zeroize::Zeroize;

/// One supported export format of one product.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Source {
    #[serde(rename = "bitwarden_json")]
    BitwardenJson,
    #[serde(rename = "bitwarden_csv")]
    BitwardenCsv,
    #[serde(rename = "1password_1pux")]
    OnePasswordPux,
    #[serde(rename = "1password_csv")]
    OnePasswordCsv,
    #[serde(rename = "lastpass_csv")]
    LastPassCsv,
    #[serde(rename = "dashlane_csv")]
    DashlaneCsv,
    #[serde(rename = "keepass_xml")]
    KeePassXml,
    #[serde(rename = "keepass_csv")]
    KeePassCsv,
    #[serde(rename = "keepass_kdbx")]
    KeePassKdbx,
    #[serde(rename = "chrome_csv")]
    ChromeCsv,
    #[serde(rename = "apple_csv")]
    AppleCsv,
    #[serde(rename = "firefox_csv")]
    FirefoxCsv,
    #[serde(rename = "nordpass_csv")]
    NordPassCsv,
    #[serde(rename = "protonpass_json")]
    ProtonJson,
    #[serde(rename = "protonpass_csv")]
    ProtonCsv,
    #[serde(rename = "keeper_csv")]
    KeeperCsv,
    #[serde(rename = "keeper_json")]
    KeeperJson,
    #[serde(rename = "enpass_json")]
    EnpassJson,
    #[serde(rename = "enpass_csv")]
    EnpassCsv,
    #[serde(rename = "roboform_csv")]
    RoboFormCsv,
}

/// The products the "Import from" screen lists, in display order.
pub const PRODUCTS: [&str; 13] = [
    "1password", "bitwarden", "lastpass", "dashlane", "keepass", "chrome", "apple", "firefox", "nordpass",
    "protonpass", "keeper", "enpass", "roboform",
];

impl Source {
    pub const ALL: [Source; 20] = [
        Source::BitwardenJson,
        Source::BitwardenCsv,
        Source::OnePasswordPux,
        Source::OnePasswordCsv,
        Source::LastPassCsv,
        Source::DashlaneCsv,
        Source::KeePassXml,
        Source::KeePassCsv,
        Source::KeePassKdbx,
        Source::ChromeCsv,
        Source::AppleCsv,
        Source::FirefoxCsv,
        Source::NordPassCsv,
        Source::ProtonJson,
        Source::ProtonCsv,
        Source::KeeperCsv,
        Source::KeeperJson,
        Source::EnpassJson,
        Source::EnpassCsv,
        Source::RoboFormCsv,
    ];

    /// The product id (one of [`PRODUCTS`]).
    pub fn product(self) -> &'static str {
        use Source::*;
        match self {
            BitwardenJson | BitwardenCsv => "bitwarden",
            OnePasswordPux | OnePasswordCsv => "1password",
            LastPassCsv => "lastpass",
            DashlaneCsv => "dashlane",
            KeePassXml | KeePassCsv | KeePassKdbx => "keepass",
            ChromeCsv => "chrome",
            AppleCsv => "apple",
            FirefoxCsv => "firefox",
            NordPassCsv => "nordpass",
            ProtonJson | ProtonCsv => "protonpass",
            KeeperCsv | KeeperJson => "keeper",
            EnpassJson | EnpassCsv => "enpass",
            RoboFormCsv => "roboform",
        }
    }

    /// A short human name of the format ("1PUX", "JSON", "CSV", …).
    pub fn format(self) -> &'static str {
        use Source::*;
        match self {
            OnePasswordPux => "1PUX",
            KeePassXml => "XML",
            KeePassKdbx => "KDBX",
            BitwardenJson | ProtonJson | KeeperJson | EnpassJson => "JSON",
            _ => "CSV",
        }
    }

    /// Whether the format is opened with a password (the KeePass database).
    pub fn needs_password(self) -> bool {
        self == Source::KeePassKdbx
    }
}

/// Why an export could not be read. `code()` is what a front-end localizes.
#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not a format we know.
    Unrecognised,
    /// An encrypted export we cannot open (export it unencrypted instead).
    Encrypted,
    /// The format needs a password and none was given.
    NeedsPassword,
    WrongPassword,
    /// The file looked like `source` but did not parse; the detail is
    /// developer-facing (never carries a value from the file).
    Malformed(String),
    /// Built without the decoder this format needs.
    Unsupported,
    /// Parsed, but nothing in it.
    Empty,
}

impl ImportError {
    pub fn code(&self) -> &'static str {
        match self {
            ImportError::Unrecognised => "import_unrecognised",
            ImportError::Encrypted => "import_encrypted",
            ImportError::NeedsPassword => "import_needs_password",
            ImportError::WrongPassword => "wrong_password",
            ImportError::Malformed(_) => "import_malformed",
            ImportError::Unsupported => "import_unsupported",
            ImportError::Empty => "import_empty",
        }
    }
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Malformed(d) => write!(f, "{}: {d}", self.code()),
            _ => f.write_str(self.code()),
        }
    }
}

fn malformed(what: impl std::fmt::Display) -> ImportError {
    ImportError::Malformed(what.to_string())
}

/// A custom category the bundle wants (created by [`apply`] unless the vault
/// already has one of the same name).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NewCategory {
    pub id: String,
    pub name: String,
    /// One of the GUI's custom-category icons (`folder`, `server`, `home`,
    /// `briefcase`, `heart`, `cart`, `bolt`, `globe`).
    pub icon: String,
}

/// The parsed export, ready to preview and to apply.
pub struct ImportBundle {
    pub source: Source,
    pub items: Vec<Item>,
    pub categories: Vec<NewCategory>,
    /// Human-readable, never containing a secret value.
    pub warnings: Vec<String>,
    /// Records of the export that were left out (trash, empty rows, folder
    /// rows, exact duplicates inside the export…).
    pub skipped: usize,
}

impl ImportBundle {
    fn new(source: Source) -> Self {
        ImportBundle { source, items: Vec::new(), categories: Vec::new(), warnings: Vec::new(), skipped: 0 }
    }

    /// The id of a custom category, registering it on first use.
    pub(crate) fn category(&mut self, name: &str, icon: &str) -> String {
        if let Some(c) = self.categories.iter().find(|c| c.name.eq_ignore_ascii_case(name)) {
            return c.id.clone();
        }
        let mut id = model::slugify(name);
        if id.is_empty() {
            id = "imported".into();
        }
        if model::is_reserved_category_id(&id) {
            id = format!("imported_{id}");
        }
        self.categories.push(NewCategory { id: id.clone(), name: name.to_string(), icon: icon.to_string() });
        id
    }

    pub(crate) fn warn(&mut self, w: impl Into<String>) {
        let w = w.into();
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    pub(crate) fn push(&mut self, b: ItemB) {
        if b.is_blank() {
            self.skipped += 1;
            return;
        }
        if let Some(w) = &b.totp_warning {
            let w = w.clone();
            self.warn(w);
        }
        self.items.push(b.build());
    }

    /// Items per category id, in first-seen order.
    pub fn counts(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for it in &self.items {
            match out.iter_mut().find(|(c, _)| *c == it.category) {
                Some((_, n)) => *n += 1,
                None => out.push((it.category.clone(), 1)),
            }
        }
        out
    }

    /// Drops exact repeats inside the export (same category, label, user,
    /// site and password), counting them as skipped.
    fn dedupe_self(&mut self) {
        let mut seen = HashSet::new();
        let before = self.items.len();
        self.items.retain(|it| {
            let mut k = identity_key(it);
            k.push('\u{1}');
            k.push_str(&it.category);
            if let Some(i) = model::item_password_index(it) {
                k.push('\u{1}');
                k.push_str(it.fields[i].value.as_str());
            }
            let fresh = seen.insert(k.clone());
            k.zeroize();
            fresh
        });
        self.skipped += before - self.items.len();
        for k in seen.drain() {
            let mut k = k;
            k.zeroize();
        }
    }
}

/// A plain buffer wiped on drop (decoded files, JSON text).
pub(crate) struct Wiped(pub String);

impl Drop for Wiped {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// The text of an export: UTF-8 (a BOM dropped), or Latin-1 as a fallback.
pub(crate) fn text(bytes: &[u8]) -> Wiped {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => Wiped(s.to_string()),
        Err(_) => Wiped(bytes.iter().map(|&b| b as char).collect()),
    }
}

// ------------------------------------------------------------ item builder

/// Builds one item; [`ItemB::build`] puts the fields in the reading order.
pub(crate) struct ItemB {
    item: Item,
    totp_warning: Option<String>,
}

impl ItemB {
    pub fn new(category: &str, label: &str) -> ItemB {
        let mut item = Item::new(category, label.trim());
        item.created_at = None;
        ItemB { item, totp_warning: None }
    }

    pub fn category(&self) -> &str {
        &self.item.category
    }

    pub fn set_category(&mut self, c: &str) {
        self.item.category = c.to_string();
    }

    fn is_blank(&self) -> bool {
        self.item.fields.is_empty() && self.item.label.is_empty()
    }

    fn unique(&self, base: &str) -> String {
        let base = if base.is_empty() { "field" } else { base };
        let mut key = base.to_string();
        let mut n = 2;
        while self.item.fields.iter().any(|f| f.key == key) {
            key = format!("{base}_{n}");
            n += 1;
        }
        key
    }

    fn raw(&mut self, key: &str, ftype: FieldType, label: Option<&str>, value: &str, secret: bool) {
        let value = value.trim_matches(|c: char| c == '\r' || c == '\n' || c == ' ');
        if value.is_empty() {
            return;
        }
        let key = self.unique(key);
        self.item.fields.push(ItemField {
            key,
            ftype,
            label: label.map(|l| l.trim().to_string()).filter(|l| !l.is_empty()),
            value: SecretString::new(value),
            secret,
            extra: serde_json::Map::new(),
        });
    }

    /// A built-in field: the key is localized by the app; the secret flag
    /// follows the type's default.
    pub fn put(&mut self, key: &str, ftype: FieldType, value: &str) -> &mut Self {
        if ftype == FieldType::Totp {
            self.totp(value);
            return self;
        }
        let secret = ftype.default_secret();
        self.raw(key, ftype, None, value, secret);
        self
    }

    /// A built-in key with an explicit secret flag.
    pub fn put_s(&mut self, key: &str, ftype: FieldType, value: &str, secret: bool) -> &mut Self {
        self.raw(key, ftype, None, value, secret);
        self
    }

    /// A field named by the source: the label is shown verbatim.
    pub fn custom(&mut self, label: &str, value: &str, secret: bool) -> &mut Self {
        let v = value.trim();
        if v.starts_with("otpauth://") {
            self.totp(v);
            return self;
        }
        let ftype = if secret {
            FieldType::Password
        } else if v.starts_with("http://") || v.starts_with("https://") {
            FieldType::Url
        } else if v.contains('\n') {
            FieldType::Note
        } else {
            FieldType::Text
        };
        let label = if label.trim().is_empty() { "Field" } else { label };
        let mut key = model::slugify(label);
        if key.is_empty() {
            key = "field".into();
        }
        // a source label must not collide with a key the app would localize
        if matches!(key.as_str(), "username" | "email" | "password" | "url" | "notes" | "totp" | "body") {
            key = format!("x_{key}");
        }
        self.raw(&key, ftype, Some(label), v, secret);
        self
    }

    pub fn username(&mut self, v: &str) -> &mut Self {
        if looks_like_email(v) {
            self.put("email", FieldType::Email, v)
        } else {
            self.put("username", FieldType::Username, v)
        }
    }

    pub fn password(&mut self, v: &str) -> &mut Self {
        self.put("password", FieldType::Password, v)
    }

    pub fn url(&mut self, v: &str) -> &mut Self {
        let v = v.trim();
        if v.is_empty() || self.item.fields.iter().any(|f| f.ftype == FieldType::Url && f.value.as_str() == v) {
            return self;
        }
        self.put("url", FieldType::Url, v)
    }

    pub fn notes(&mut self, v: &str) -> &mut Self {
        if self.item.category == "note" && !self.item.fields.iter().any(|f| f.key == "body") {
            return self.put_s("body", FieldType::Note, v, true);
        }
        self.put("notes", FieldType::Note, v)
    }

    pub fn folder(&mut self, v: &str) -> &mut Self {
        let v = v.trim().trim_matches('/').trim_matches('\\');
        if !v.is_empty() {
            self.raw("folder", FieldType::Text, Some("Folder"), v, false);
        }
        self
    }

    /// A TOTP seed: an `otpauth://` URI is reduced to its base32 secret
    /// (DataShield's TOTP field holds the seed and generates SHA-1/6/30 codes);
    /// anything else is kept as it is.
    pub fn totp(&mut self, v: &str) -> &mut Self {
        let v = v.trim();
        if v.is_empty() {
            return self;
        }
        if v.starts_with("otpauth://") {
            match otpauth_secret(v) {
                Some((secret, standard)) => {
                    if !standard {
                        self.totp_warning = Some("Some one-time codes use non-standard settings (digits, period or algorithm); only the secret was kept.".into());
                    }
                    self.raw("totp", FieldType::Totp, None, &secret, true);
                    let mut secret = secret;
                    secret.zeroize();
                }
                None => {
                    self.totp_warning = Some("A one-time code URI had no secret and was kept as a hidden field.".into());
                    self.raw("totp_uri", FieldType::Password, Some("One-time code URI"), v, true);
                }
            }
        } else if v.starts_with("steam://") {
            self.totp_warning = Some("Steam Guard codes are kept as hidden fields: DataShield generates standard codes only.".into());
            self.raw("totp_uri", FieldType::Password, Some("Steam Guard"), v, true);
        } else {
            self.raw("totp", FieldType::Totp, None, v, true);
        }
        self
    }

    pub fn favorite(&mut self, on: bool) -> &mut Self {
        self.item.favorite = on;
        self
    }

    pub fn created(&mut self, t: Option<String>) -> &mut Self {
        if t.is_some() {
            self.item.created_at = t;
        }
        self
    }

    pub fn modified(&mut self, t: Option<String>) -> &mut Self {
        if t.is_some() {
            self.item.modified_at = t;
        }
        self
    }

    pub fn has(&self, key: &str) -> bool {
        self.item.fields.iter().any(|f| f.key == key)
    }

    pub fn first_value(&self, key: &str) -> Option<&str> {
        self.item.fields.iter().find(|f| f.key == key).map(|f| f.value.as_str())
    }

    /// Orders the fields (identity first, then user, password, one-time
    /// code, website, the rest in source order, folder, notes last) and gives
    /// an unnamed item a label.
    fn build(mut self) -> Item {
        fn rank(f: &ItemField) -> u8 {
            match f.key.as_str() {
                "ssid" | "host" | "cardholder" | "full_name" | "body" | "service" => 0,
                "username" | "email" => 1,
                "password" => 2,
                "totp" => 3,
                k if k == "url" || k.starts_with("url_") => 4,
                "folder" => 8,
                k if k == "notes" || k.starts_with("notes_") => 9,
                _ => 5,
            }
        }
        self.item.fields.sort_by_key(rank);
        if self.item.label.is_empty() {
            let guess = model::item_website(&self.item)
                .map(host_of)
                .or_else(|| model::item_user_index(&self.item).map(|i| self.item.fields[i].value.as_str().to_string()))
                .unwrap_or_else(|| "Untitled".to_string());
            self.item.label = guess;
        }
        self.item
    }
}

// ------------------------------------------------------------ helpers

pub(crate) fn looks_like_email(v: &str) -> bool {
    let v = v.trim();
    match v.split_once('@') {
        Some((a, b)) => !a.is_empty() && b.contains('.') && !v.contains(' '),
        None => false,
    }
}

/// The host of a URL-ish value (`https://www.x.com/a` → `x.com`), lowercased.
pub fn host_of(url: &str) -> String {
    let s = url.trim();
    let s = s.split_once("://").map(|(_, r)| r).unwrap_or(s);
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit_once('@').map(|(_, h)| h).unwrap_or(s);
    let s = s.split(':').next().unwrap_or("");
    s.trim_start_matches("www.").to_ascii_lowercase()
}

/// `(secret, uses SHA1/6 digits/30 s)` from an otpauth URI.
fn otpauth_secret(uri: &str) -> Option<(String, bool)> {
    let query = uri.split_once('?')?.1;
    let mut secret = None;
    let mut standard = true;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k.to_ascii_lowercase().as_str() {
            "secret" => secret = Some(v.replace("%20", "").replace(' ', "").to_ascii_uppercase()),
            "digits" => standard &= v == "6",
            "period" => standard &= v == "30",
            "algorithm" => standard &= v.eq_ignore_ascii_case("sha1"),
            _ => {}
        }
    }
    if uri.starts_with("otpauth://hotp") {
        standard = false;
    }
    secret.filter(|s| !s.is_empty()).map(|s| (s, standard))
}

/// Unix seconds (or milliseconds, told apart by size) → RFC 3339.
pub(crate) fn from_unix(t: i64) -> Option<String> {
    let secs = if t > 100_000_000_000 { t / 1000 } else { t };
    (secs > 0).then(|| model::rfc3339_from_unix(secs as u64))
}

/// An ISO-8601 / RFC 3339 timestamp (or a number of seconds) → RFC 3339 UTC.
pub(crate) fn from_iso(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<i64>() {
        return from_unix(n);
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return from_unix(dt.timestamp());
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return from_unix(dt.and_utc().timestamp());
        }
    }
    None
}

/// `MM/YYYY` from loose month/year parts ("3", "2027" or "27").
pub(crate) fn expiry(month: &str, year: &str) -> String {
    let (m, y) = (month.trim(), year.trim());
    if m.is_empty() && y.is_empty() {
        return String::new();
    }
    let m = m.parse::<u32>().map(|m| format!("{m:02}")).unwrap_or_else(|_| m.to_string());
    let y = if y.len() == 2 { format!("20{y}") } else { y.to_string() };
    format!("{m}/{y}")
}

/// The identity used to spot an item that is already in the vault:
/// label + user + site host, case-insensitive.
fn identity_key(it: &Item) -> String {
    let user = model::item_user_index(it).map(|i| it.fields[i].value.as_str().trim().to_lowercase()).unwrap_or_default();
    let site = model::item_website(it).map(host_of).unwrap_or_default();
    format!("{}\u{1}{}\u{1}{}", it.label.trim().to_lowercase(), user, site)
}

// ------------------------------------------------------------ detection

const KDBX_MAGIC: [u8; 8] = [0x03, 0xD9, 0xA2, 0x9A, 0x67, 0xFB, 0x4B, 0xB5];

/// Recognizes an export from its content (the file name only breaks ties).
pub fn detect(bytes: &[u8], filename: &str) -> Option<Source> {
    detect_for(bytes, filename, None)
}

/// [`detect`], told which product the user picked: formats that carry no
/// signature of their own (Keeper's header-less CSV) are recognized only then.
pub fn detect_for(bytes: &[u8], filename: &str, product: Option<&str>) -> Option<Source> {
    let name = filename.to_ascii_lowercase();
    if bytes.starts_with(&KDBX_MAGIC) {
        return Some(Source::KeePassKdbx);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        let names = zip_names(bytes)?;
        if names.iter().any(|n| n == "export.data") {
            return Some(Source::OnePasswordPux);
        }
        if names.iter().any(|n| n.ends_with("data.json")) {
            return Some(Source::ProtonJson);
        }
        if names.iter().any(|n| n.ends_with(".csv")) {
            return Some(Source::DashlaneCsv);
        }
        return None;
    }
    let text = text(&bytes[..bytes.len().min(64 * 1024)]);
    let head = text.0.trim_start();
    if head.starts_with("-----BEGIN PGP") {
        return (product == Some("protonpass") || name.contains("proton")).then_some(Source::ProtonJson);
    }
    if head.starts_with("<?xml") || head.starts_with("<KeePassFile") {
        return head.contains("<KeePassFile").then_some(Source::KeePassXml);
    }
    if head.starts_with('{') || head.starts_with('[') {
        return detect_json(bytes, product);
    }
    detect_csv(head, &name, product)
}

fn detect_json(bytes: &[u8], product: Option<&str>) -> Option<Source> {
    let v: serde_json::Value = serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)).ok()?;
    let o = v.as_object()?;
    if o.contains_key("accounts") {
        return Some(Source::OnePasswordPux);
    }
    if o.get("vaults").map(|v| v.is_object()).unwrap_or(false) {
        return Some(Source::ProtonJson);
    }
    if o.contains_key("records") || o.contains_key("shared_folders") {
        return Some(Source::KeeperJson);
    }
    if o.contains_key("encKeyValidation_DO_NOT_EDIT") || o.contains_key("passwordProtected") {
        return Some(Source::BitwardenJson);
    }
    if let Some(items) = o.get("items").and_then(|i| i.as_array()) {
        let first = items.first();
        if first.map(|i| i.get("category").is_some() || i.get("template_type").is_some()).unwrap_or(false) {
            return Some(Source::EnpassJson);
        }
        if first.map(|i| i.get("type").map(|t| t.is_number()).unwrap_or(false)).unwrap_or(false)
            || o.contains_key("folders")
            || o.contains_key("collections")
        {
            return Some(match product {
                Some("enpass") => Source::EnpassJson,
                _ => Source::BitwardenJson,
            });
        }
        if items.is_empty() && product == Some("enpass") {
            return Some(Source::EnpassJson);
        }
    }
    None
}

fn detect_csv(head: &str, name: &str, product: Option<&str>) -> Option<Source> {
    let first = head.lines().next().unwrap_or("");
    let cols: Vec<String> = table::split_header(first);
    let has = |c: &str| cols.iter().any(|x| x == c);
    let src = if has("login_uri") && has("login_password") {
        Source::BitwardenCsv
    } else if has("grouping") && has("extra") {
        Source::LastPassCsv
    } else if has("matchurl") && has("pwd") {
        Source::RoboFormCsv
    } else if has("httprealm") || has("formactionorigin") {
        Source::FirefoxCsv
    } else if has("cardholdername") && has("type") {
        Source::NordPassCsv
    } else if has("username2") || has("otpurl") || has("otpsecret") || (has("cc_number") && has("account_holder")) {
        Source::DashlaneCsv
    } else if has("createtime") && has("vault") {
        Source::ProtonCsv
    } else if has("title") && has("archived") {
        Source::OnePasswordCsv
    } else if has("otpauth") && has("title") {
        Source::AppleCsv
    } else if (has("group") && has("title")) || has("login name") {
        Source::KeePassCsv
    } else if cols.first().map(|c| c == "title").unwrap_or(false) && cols.get(1).map(|c| c == "field").unwrap_or(false) {
        Source::EnpassCsv
    } else if has("name") && has("url") && has("username") && has("password") {
        Source::ChromeCsv
    } else if has("title") && has("url") && has("username") && has("password") {
        Source::AppleCsv
    } else if product == Some("keeper") || name.contains("keeper") {
        Source::KeeperCsv
    } else if product == Some("enpass") {
        Source::EnpassCsv
    } else {
        return None;
    };
    Some(src)
}

fn zip_names(bytes: &[u8]) -> Option<Vec<String>> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    Some(z.file_names().map(|n| n.to_string()).collect())
}

/// One entry of a zip archive (first whose name satisfies `pick`).
pub(crate) fn zip_entry(bytes: &[u8], pick: impl Fn(&str) -> bool) -> Result<Option<Wiped>, ImportError> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(malformed)?;
    let name = z.file_names().find(|n| pick(n)).map(String::from);
    let Some(name) = name else { return Ok(None) };
    let mut f = z.by_name(&name).map_err(|e| match e {
        zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") => ImportError::Encrypted,
        e => malformed(e),
    })?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).map_err(malformed)?;
    let t = text(&buf);
    buf.zeroize();
    Ok(Some(t))
}

/// Every entry of a zip archive whose name satisfies `pick`, with its name.
pub(crate) fn zip_entries(bytes: &[u8], pick: impl Fn(&str) -> bool) -> Result<Vec<(String, Wiped)>, ImportError> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(malformed)?;
    let names: Vec<String> = z.file_names().filter(|n| pick(n)).map(String::from).collect();
    let mut out = Vec::new();
    for name in names {
        let mut f = z.by_name(&name).map_err(malformed)?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(malformed)?;
        out.push((name, text(&buf)));
        buf.zeroize();
    }
    Ok(out)
}

// ------------------------------------------------------------ parse

/// Parses an export of `source`. `password` opens a KeePass database; the
/// other formats ignore it.
pub fn parse(source: Source, bytes: &[u8], password: Option<&SecretString>) -> Result<ImportBundle, ImportError> {
    let mut b = ImportBundle::new(source);
    match source {
        Source::BitwardenJson => bitwarden::json(bytes, &mut b)?,
        Source::BitwardenCsv => bitwarden::csv(bytes, &mut b)?,
        Source::OnePasswordPux => onepassword::pux(bytes, &mut b)?,
        Source::OnePasswordCsv => onepassword::csv(bytes, &mut b)?,
        Source::LastPassCsv => lastpass::csv(bytes, &mut b)?,
        Source::DashlaneCsv => dashlane::parse(bytes, &mut b)?,
        Source::KeePassXml => keepass::xml(bytes, &mut b)?,
        Source::KeePassCsv => keepass::csv(bytes, &mut b)?,
        Source::KeePassKdbx => keepass::kdbx(bytes, password, &mut b)?,
        Source::ChromeCsv => simple::chrome(bytes, &mut b)?,
        Source::AppleCsv => simple::apple(bytes, &mut b)?,
        Source::FirefoxCsv => simple::firefox(bytes, &mut b)?,
        Source::NordPassCsv => simple::nordpass(bytes, &mut b)?,
        Source::RoboFormCsv => simple::roboform(bytes, &mut b)?,
        Source::ProtonJson => proton::json(bytes, &mut b)?,
        Source::ProtonCsv => proton::csv(bytes, &mut b)?,
        Source::KeeperCsv => keeper::csv(bytes, &mut b)?,
        Source::KeeperJson => keeper::json(bytes, &mut b)?,
        Source::EnpassJson => enpass::json(bytes, &mut b)?,
        Source::EnpassCsv => enpass::csv(bytes, &mut b)?,
    }
    b.dedupe_self();
    if b.items.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok(b)
}

// ------------------------------------------------------------ apply

/// Indexes of bundle items that already look present in `existing` (same
/// label, user and site). Never acted on silently: the caller shows the count
/// and lets the user choose.
pub fn duplicates(bundle: &ImportBundle, existing: &[Item]) -> Vec<usize> {
    let have: HashSet<String> = existing.iter().map(identity_key).collect();
    bundle.items.iter().enumerate().filter(|(_, it)| have.contains(&identity_key(it))).map(|(i, _)| i).collect()
}

/// What [`apply`] did.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct ApplyReport {
    pub imported: usize,
    /// Duplicates left out at the user's request, plus the bundle's own skips.
    pub skipped: usize,
    pub categories_created: usize,
}

/// Merges the bundle into the vault content: creates the custom categories
/// the vault lacks (an existing one with the same name is reused), then
/// appends the items, leaving out the ones in `skip`. Calls `progress(done,
/// total)` as it goes. The caller bumps the sync counter and saves.
pub fn apply(
    bundle: ImportBundle,
    content: &mut VaultContent,
    skip: &[usize],
    icon_key: &str,
    mut progress: impl FnMut(usize, usize),
) -> ApplyReport {
    let mut report = ApplyReport { skipped: bundle.skipped, ..Default::default() };
    let mut remap: Vec<(String, String)> = Vec::new();
    for c in &bundle.categories {
        if let Some(have) = content.categories.iter().find(|d| d.name.eq_ignore_ascii_case(&c.name) || d.id == c.id) {
            remap.push((c.id.clone(), have.id.clone()));
            continue;
        }
        let mut extra = serde_json::Map::new();
        extra.insert(icon_key.to_string(), serde_json::Value::String(c.icon.clone()));
        content.categories.push(model::CategoryDef {
            id: c.id.clone(),
            name: c.name.clone(),
            fields: vec![model::FieldSpec {
                key: "notes".into(),
                ftype: FieldType::Note,
                label: None,
                secret: false,
                required: false,
                extra: serde_json::Map::new(),
            }],
            created_at: Some(model::now_rfc3339()),
            extra,
        });
        report.categories_created += 1;
    }
    let skip: HashSet<usize> = skip.iter().copied().collect();
    let total = bundle.items.len();
    for (i, mut it) in bundle.items.into_iter().enumerate() {
        if skip.contains(&i) {
            report.skipped += 1;
        } else {
            if let Some((_, to)) = remap.iter().find(|(from, _)| *from == it.category) {
                it.category = to.clone();
            }
            if it.created_at.is_none() {
                it.created_at = Some(model::now_rfc3339());
            }
            content.items.push(it);
            report.imported += 1;
        }
        if (i + 1) % 50 == 0 || i + 1 == total {
            progress(i + 1, total);
        }
    }
    report
}

#[cfg(test)]
mod tests;
