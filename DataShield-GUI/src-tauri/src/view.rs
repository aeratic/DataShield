//! What the webview is allowed to see. List and detail payloads carry field
//! metadata and NON-secret values only; a secret value crosses only through
//! the explicit `reveal_field` / `copy_field` commands.

use crate::clip::is_totp_field;
use datashield_core::model::{self, FieldType, Item, ItemField, BUILTINS};
use datashield_core::vault::Vault;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: String,
    pub label: String,
    pub category: String,
    pub subtitle: Option<String>,
    pub website: Option<String>,
    pub favorite: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub id: String,
    /// The user's name for a custom category; `None` for a built-in one
    /// (the frontend names those from its strings file).
    pub name: Option<String>,
    pub count: usize,
    /// A user-made category (can be renamed / deleted, kept even when empty).
    pub custom: bool,
    pub icon: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub name: String,
    pub categories: Vec<CategoryCount>,
    pub items: Vec<ItemSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldView {
    pub index: usize,
    pub key: String,
    pub label: Option<String>,
    pub kind: String,
    /// username | password | totp | website | notes | other
    pub role: &'static str,
    pub secret: bool,
    /// Present only for non-secret fields.
    pub value: Option<String>,
    /// Can the user ask to see it (false for pictures and TOTP seeds).
    pub revealable: bool,
    /// A TOTP field whose seed generates codes.
    pub totp_valid: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetail {
    pub id: String,
    pub label: String,
    pub category: String,
    pub favorite: bool,
    /// Local calendar date, `YYYY-MM-DD`.
    pub modified: Option<String>,
    pub created: Option<String>,
    /// The raw RFC 3339 timestamps, for the developer panel.
    pub created_at: Option<String>,
    pub modified_at: Option<String>,
    pub fields: Vec<FieldView>,
}

fn visible(f: &ItemField) -> Option<String> {
    (!f.secret && !f.value.is_empty()).then(|| f.value.as_str().to_string())
}

fn subtitle(item: &Item) -> Option<String> {
    if let Some(v) = model::item_user_index(item).and_then(|i| visible(&item.fields[i])) {
        return Some(v);
    }
    if let Some(w) = website(item) {
        return Some(w);
    }
    item.fields
        .iter()
        .filter(|f| !matches!(f.ftype, FieldType::Note | FieldType::Image))
        .find_map(visible)
}

fn website(item: &Item) -> Option<String> {
    let site = model::item_website(item)?;
    let field = item.fields.iter().find(|f| f.value.as_str() == site)?;
    visible(field)
}

pub fn summary(item: &Item) -> ItemSummary {
    ItemSummary {
        id: item.id.clone(),
        label: item.label.clone(),
        category: item.category.clone(),
        subtitle: subtitle(item),
        website: website(item),
        favorite: item.favorite,
    }
}

pub fn overview(vault: &Vault) -> Overview {
    let items = vault.items();
    let mut order: Vec<(String, Option<String>)> = BUILTINS.iter().map(|b| (b.id.to_string(), None)).collect();
    for c in &vault.content.categories {
        if !order.iter().any(|(id, _)| id == &c.id) {
            order.push((c.id.clone(), Some(c.name.clone())));
        }
    }
    for it in items {
        if !order.iter().any(|(id, _)| id == &it.category) {
            order.push((it.category.clone(), None));
        }
    }
    let categories = order
        .into_iter()
        .map(|(id, name)| {
            let count = items.iter().filter(|i| i.category == id).count();
            let def = vault.content.categories.iter().find(|c| c.id == id);
            let icon = def.and_then(|d| d.extra.get(crate::edit::ICON_KEY)).and_then(|v| v.as_str()).map(String::from);
            CategoryCount { custom: def.is_some(), icon, id, name, count }
        })
        .filter(|c| c.count > 0 || c.custom)
        .collect();
    let mut summaries: Vec<ItemSummary> = items.iter().map(summary).collect();
    summaries.sort_by_key(|s| s.label.to_lowercase());
    Overview { name: vault.username.clone(), categories, items: summaries }
}

fn local_date(ts: &Option<String>) -> Option<String> {
    let ts = ts.as_deref()?;
    model::wall_clock(ts, model::local_utc_offset()).map(|(d, _)| d)
}

pub fn detail(item: &Item) -> ItemDetail {
    let user = model::item_user_index(item);
    let pass = model::item_password_index(item);
    let fields = item
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.value.is_empty())
        .map(|(index, f)| {
            let totp = is_totp_field(f);
            let role = if Some(index) == user {
                "username"
            } else if Some(index) == pass {
                "password"
            } else if totp {
                "totp"
            } else if f.ftype == FieldType::Url || matches!(f.key.as_str(), "url" | "website") {
                "website"
            } else if f.ftype == FieldType::Note {
                "notes"
            } else {
                "other"
            };
            let totp_valid = totp && datashield_core::totp::code_at(f.value.as_str(), 0).is_some();
            FieldView {
                index,
                key: f.key.clone(),
                label: f.label.clone(),
                kind: f.ftype.token().to_string(),
                role,
                secret: f.secret,
                value: if f.ftype == FieldType::Image { None } else { visible(f) },
                revealable: f.ftype != FieldType::Image && !totp_valid,
                totp_valid,
            }
        })
        .collect();
    ItemDetail {
        id: item.id.clone(),
        label: item.label.clone(),
        category: item.category.clone(),
        favorite: item.favorite,
        modified: local_date(&item.modified_at),
        created: local_date(&item.created_at),
        created_at: item.created_at.clone(),
        modified_at: item.modified_at.clone(),
        fields,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::model::SecretString;

    fn f(key: &str, ftype: FieldType, value: &str, secret: bool) -> ItemField {
        ItemField { key: key.into(), ftype, label: None, value: SecretString::new(value), secret, extra: Default::default() }
    }

    #[test]
    fn payloads_never_carry_secret_values() {
        let mut item = Item::new("login", "Acme");
        item.fields = vec![
            f("username", FieldType::Username, "alice", false),
            f("password", FieldType::Password, "hunter2-SECRET", true),
            f("totp", FieldType::Totp, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ", true),
            f("url", FieldType::Url, "acme.example", false),
        ];
        let json = serde_json::to_string(&detail(&item)).unwrap()
            + &serde_json::to_string(&summary(&item)).unwrap();
        assert!(!json.contains("hunter2"));
        assert!(!json.contains("GEZDGNBV"));
        assert!(json.contains("alice") && json.contains("acme.example"));
        let d = detail(&item);
        assert_eq!(d.fields[2].role, "totp");
        assert!(d.fields[2].totp_valid && !d.fields[2].revealable);
    }
}

#[cfg(test)]
mod vault_tests {
    use super::*;
    use datashield_core::crypto::{Algorithm, KdfSpec};
    use datashield_core::model::SecretString;
    use datashield_core::vault::{self, UnlockError};

    #[test]
    fn a_real_vault_round_trips_through_open_and_overview() {
        let dir = tempfile::tempdir().unwrap();
        let kdf = KdfSpec::Pbkdf2 { hash: datashield_core::crypto::Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(dir.path(), "T", "pw-test", Algorithm::Aes256Gcm, kdf, "default").unwrap();
        let mut it = Item::new("login", "Acme");
        it.favorite = true;
        it.fields.push(ItemField { key: "password".into(), ftype: FieldType::Password, label: None, value: SecretString::new("s3cret-x"), secret: true, extra: Default::default() });
        v.items_mut().push(it);
        v.save().unwrap();
        drop(v);
        assert_eq!(vault::list_vaults(dir.path()), vec!["T".to_string()]);
        assert!(matches!(Vault::open(dir.path(), "T", "wrong"), Err(UnlockError::WrongPassword)));
        let v = Vault::open(dir.path(), "T", "pw-test").unwrap();
        let o = overview(&v);
        assert_eq!(o.items.len(), 1);
        assert_eq!(o.categories[0].id, "login");
        assert!(!serde_json::to_string(&o).unwrap().contains("s3cret"));
    }
}

/// Timing probe over a real data dir (not run by default):
/// `DS_BENCH_HOME=<dir> DS_BENCH_PW=<pw> cargo test -p datashield-gui bench_ -- --ignored --nocapture`
#[cfg(test)]
mod bench {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn bench_real_vault_timings() {
        let Ok(home) = std::env::var("DS_BENCH_HOME") else { return };
        let pw = std::env::var("DS_BENCH_PW").unwrap_or_default();
        let dir = std::path::Path::new(&home).join("UsersVaultData");
        for name in datashield_core::vault::list_vaults(&dir) {
            let t = Instant::now();
            let Ok(v) = Vault::open(&dir, &name, &pw) else { continue };
            println!("[{name}] open {:?}", t.elapsed());
            let t = Instant::now();
            let o = overview(&v);
            println!("[{name}] overview {:?} ({} items, {} fav)", t.elapsed(), o.items.len(), o.items.iter().filter(|i| i.favorite).count());
            let t = Instant::now();
            for it in v.items() {
                let _ = detail(it);
            }
            println!("[{name}] all details {:?}", t.elapsed());
            let t = Instant::now();
            let mut pics = 0;
            for it in v.items() {
                for f in &it.fields {
                    if crate::picture::data_url(f).is_some() {
                        pics += 1;
                    }
                }
            }
            println!("[{name}] decode {pics} pictures {:?}", t.elapsed());
            let t = Instant::now();
            let _ = crate::semantic::item_texts(&v, false);
            println!("[{name}] item_texts {:?}", t.elapsed());
            let t = Instant::now();
            v.save().unwrap();
            println!("[{name}] save {:?}", t.elapsed());
        }
    }
}

#[cfg(test)]
mod bench_pic {
    #[test]
    #[ignore]
    fn bench_big_picture_decode() {
        use base64::Engine;
        let img = image::RgbImage::from_fn(3000, 2400, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8]));
        let mut jpg = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).unwrap();
        let f = datashield_core::model::ItemField {
            key: "photo".into(), ftype: datashield_core::model::FieldType::Image, label: None,
            value: datashield_core::model::SecretString::new(&base64::engine::general_purpose::STANDARD.encode(&jpg)), secret: false, extra: Default::default(),
        };
        let t = std::time::Instant::now();
        assert!(crate::picture::data_url(&f).is_some());
        println!("3000x2400 jpeg ({} KB) -> data url {:?}", jpg.len() / 1024, t.elapsed());
    }
}
