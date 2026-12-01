//! 1Password: the 1PUX export (a zip holding `export.data`, JSON) and the
//! CSV of 1Password 8 (logins only).

use super::{from_unix, malformed, table, text, zip_entry, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

/// 1Password category codes → DataShield category (built-in id, or a custom
/// category name + icon).
fn category(code: &str, b: &mut ImportBundle) -> String {
    let custom = |b: &mut ImportBundle, name: &str, icon: &str| b.category(name, icon);
    match code {
        "001" | "005" => "login".into(),
        "002" => "credit_card".into(),
        "003" | "006" => "note".into(),
        "004" | "103" | "106" | "108" => "identity".into(),
        "109" => "wifi".into(),
        "111" => "email".into(),
        "112" => "api_key".into(),
        "114" => "ssh_key".into(),
        "100" => custom(b, "Software licences", "bolt"),
        "101" => custom(b, "Bank accounts", "briefcase"),
        "102" => custom(b, "Databases", "server"),
        "104" => custom(b, "Outdoor licences", "globe"),
        "105" => custom(b, "Memberships", "heart"),
        "107" => custom(b, "Reward programs", "cart"),
        "110" => custom(b, "Servers", "server"),
        "113" => custom(b, "Medical records", "heart"),
        "115" => custom(b, "Crypto wallets", "bolt"),
        _ => custom(b, "Other", "folder"),
    }
}

/// A section field id → a built-in key of `cat`, so known values land in the
/// category's own slots.
fn builtin_slot(cat: &str, id: &str) -> Option<(&'static str, F)> {
    Some(match (cat, id) {
        ("credit_card", "cardholder") => ("cardholder", F::Text),
        ("credit_card", "type") => ("brand", F::Text),
        ("credit_card", "ccnum") => ("number", F::CardNumber),
        ("credit_card", "cvv") => ("cvv", F::Pin),
        ("credit_card", "expiry") => ("expiry", F::Expiry),
        ("credit_card", "pin") => ("pin", F::Pin),
        ("credit_card", "bank") => ("issuing_bank", F::Text),
        ("wifi", "network_name") => ("ssid", F::Text),
        ("wifi", "wireless_password") => ("password", F::Password),
        ("wifi", "wireless_security") => ("security", F::Text),
        ("email", "pop_username") => ("email", F::Email),
        ("email", "pop_password") => ("password", F::Password),
        ("api_key", "credential") => ("api_key", F::Password),
        ("api_key", "username") => ("key_id", F::Text),
        ("api_key", "hostname") => ("url", F::Url),
        ("api_key", "expires") => ("expires", F::Date),
        ("ssh_key", "private_key") => ("private_key", F::Note),
        ("identity", "birthdate") | ("identity", "birth_date") => ("birth_date", F::Date),
        ("identity", "number") => ("document_number", F::Text),
        ("identity", "issue_date") => ("issued", F::Date),
        ("identity", "expiry_date") => ("expires", F::Date),
        _ => return None,
    })
}

/// A 1PUX field value: its text, and whether it is concealed.
fn value_of(v: &Value) -> (String, bool, Option<&'static str>) {
    let Some(o) = v.as_object() else { return (String::new(), false, None) };
    let Some((kind, val)) = o.iter().next() else { return (String::new(), false, None) };
    let plain = |x: &Value| x.as_str().map(String::from).unwrap_or_else(|| if x.is_null() { String::new() } else { x.to_string() });
    match kind.as_str() {
        "concealed" | "creditCardNumber" => (plain(val), true, None),
        "totp" => (plain(val), true, Some("totp")),
        "date" => (val.as_i64().and_then(from_unix).map(|d| d[..10].to_string()).unwrap_or_default(), false, None),
        "monthYear" => {
            let n = val.as_i64().unwrap_or(0);
            (if n > 0 { format!("{:02}/{}", n % 100, n / 100) } else { String::new() }, false, None)
        }
        "email" => (s(val, "email_address").to_string(), false, Some("email")),
        "url" => (plain(val), false, Some("url")),
        "address" => {
            let parts: Vec<&str> = ["street", "city", "state", "zip", "country"].iter().map(|k| s(val, k)).filter(|x| !x.is_empty()).collect();
            (parts.join(", "), false, None)
        }
        "sshKey" => (s(val, "privateKey").to_string(), true, Some("ssh")),
        _ => (plain(val), false, None),
    }
}

pub(super) fn pux(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let data = if bytes.starts_with(b"PK") {
        zip_entry(bytes, |n| n == "export.data")?.ok_or_else(|| malformed("no export.data"))?
    } else {
        text(bytes)
    };
    let root: Value = serde_json::from_str(&data.0).map_err(malformed)?;
    drop(data);
    let mut archived = 0;
    for account in root.get("accounts").and_then(|a| a.as_array()).into_iter().flatten() {
        for vault in account.get("vaults").and_then(|v| v.as_array()).into_iter().flatten() {
            let vault_name = vault.get("attrs").map(|a| s(a, "name")).unwrap_or("");
            for v in vault.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
                match s(v, "state") {
                    "archived" => archived += 1,
                    "deleted" => {
                        b.skipped += 1;
                        continue;
                    }
                    _ => {}
                }
                item(v, vault_name, b);
            }
        }
    }
    if archived > 0 {
        b.warn(format!("{archived} archived items were imported as ordinary items."));
    }
    Ok(())
}

fn item(v: &Value, vault_name: &str, b: &mut ImportBundle) {
    let ov = v.get("overview").cloned().unwrap_or(Value::Null);
    let d = v.get("details").cloned().unwrap_or(Value::Null);
    let cat = category(s(v, "categoryUuid"), b);
    if s(v, "categoryUuid") == "006" {
        b.warn("Documents were imported without their files: a 1PUX keeps them apart from the item data.");
    }
    let mut it = ItemB::new(&cat, s(&ov, "title"));
    for lf in d.get("loginFields").and_then(|l| l.as_array()).into_iter().flatten() {
        let val = s(lf, "value");
        match s(lf, "designation") {
            "username" => {
                it.username(val);
            }
            "password" => {
                it.password(val);
            }
            _ => {
                let ft = s(lf, "fieldType");
                if ft == "P" {
                    it.custom(s(lf, "name"), val, true);
                } else if !matches!(ft, "B" | "C" | "R" | "S" | "I") {
                    it.custom(s(lf, "name"), val, false);
                }
            }
        }
    }
    it.password(s(&d, "password"));
    it.url(s(&ov, "url"));
    for u in ov.get("urls").and_then(|u| u.as_array()).into_iter().flatten() {
        it.url(s(u, "url"));
    }
    for sec in d.get("sections").and_then(|x| x.as_array()).into_iter().flatten() {
        for f in sec.get("fields").and_then(|x| x.as_array()).into_iter().flatten() {
            let (val, concealed, hint) = value_of(f.get("value").unwrap_or(&Value::Null));
            if val.is_empty() {
                continue;
            }
            let id = s(f, "id");
            let title = s(f, "title");
            match hint {
                Some("totp") => {
                    it.totp(&val);
                    continue;
                }
                Some("ssh") if cat == "ssh_key" => {
                    it.put_s("private_key", F::Note, &val, true);
                    if let Some(pk) = f.get("value").and_then(|x| x.get("sshKey")).and_then(|k| k.get("metadata")).map(|m| s(m, "publicKey")) {
                        it.put("public_key", F::Note, pk);
                    }
                    continue;
                }
                _ => {}
            }
            if let Some((key, ft)) = builtin_slot(&cat, id).filter(|(k, _)| !it.has(k)) {
                it.put(key, ft, &val);
            } else if cat == "identity" && matches!(id, "firstname" | "lastname" | "fullname" | "name") && !it.has("full_name") {
                let first = sec_value(sec, "firstname");
                let last = sec_value(sec, "lastname");
                let full = if id == "fullname" || id == "name" { val.clone() } else { format!("{first} {last}").trim().to_string() };
                it.put("full_name", F::Text, &full);
            } else if cat == "identity" && matches!(id, "firstname" | "lastname") {
                // already folded into the full name
            } else if hint == Some("url") {
                it.url(&val);
            } else {
                let label = if title.is_empty() { id } else { title };
                it.custom(label, &val, concealed);
            }
        }
    }
    if s(v, "categoryUuid") == "103" {
        it.put("document_type", F::Text, "Driver's licence");
    } else if s(v, "categoryUuid") == "106" {
        it.put("document_type", F::Text, "Passport");
    }
    let tags: Vec<&str> = ov.get("tags").and_then(|t| t.as_array()).into_iter().flatten().filter_map(|t| t.as_str()).collect();
    it.custom("Tags", &tags.join(", "), false);
    it.folder(vault_name)
        .notes(s(&d, "notesPlain"))
        .favorite(v.get("favIndex").and_then(|f| f.as_i64()).unwrap_or(0) > 0)
        .created(v.get("createdAt").and_then(|t| t.as_i64()).and_then(from_unix))
        .modified(v.get("updatedAt").and_then(|t| t.as_i64()).and_then(from_unix));
    b.push(it);
}

fn sec_value(sec: &Value, id: &str) -> String {
    sec.get("fields")
        .and_then(|x| x.as_array())
        .and_then(|a| a.iter().find(|f| s(f, "id") == id))
        .map(|f| value_of(f.get("value").unwrap_or(&Value::Null)).0)
        .unwrap_or_default()
}

/// `Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes`
pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let mut it = ItemB::new("login", g("title"));
        it.username(g("username"))
            .password(g("password"))
            .totp(g("otpauth"))
            .url(g("url"))
            .custom("Tags", g("tags"), false)
            .notes(g("notes"))
            .favorite(g("favorite").eq_ignore_ascii_case("true"));
        b.push(it);
    }
    Ok(())
}
