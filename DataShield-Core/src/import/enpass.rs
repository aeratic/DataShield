//! Enpass: the JSON export (`items[]` with typed `fields[]`) and the CSV
//! one (`Title, label, value, label, value, …, Note` per row).

use super::{from_unix, malformed, table, text, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).map(|x| x.as_i64() == Some(1) || x.as_bool() == Some(true)).unwrap_or(false)
}

fn category(cat: &str, template: &str, b: &mut ImportBundle) -> String {
    match (cat, template) {
        (_, "computer.wifi") | (_, "misc.wifi") => "wifi".into(),
        (_, t) if t.contains("ssh") => "ssh_key".into(),
        (_, "finance.bankaccount") => b.category("Bank accounts", "briefcase"),
        (_, "travel.passport") | (_, "travel.driverlicense") | (_, "identity.default") => "identity".into(),
        ("login", _) | ("password", _) => "login".into(),
        ("creditcard", _) => "credit_card".into(),
        ("note", _) => "note".into(),
        ("identity", _) => "identity".into(),
        ("license", _) => b.category("Software licences", "bolt"),
        ("finance", _) => b.category("Finance", "briefcase"),
        ("travel", _) => b.category("Travel", "globe"),
        ("computer", _) => b.category("Computer", "server"),
        _ => b.category("Other", "folder"),
    }
}

pub(super) fn json(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = text(bytes);
    let root: Value = serde_json::from_str(&t.0).map_err(malformed)?;
    let folders: Vec<(String, String)> = root
        .get("folders")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().map(|f| (s(f, "uuid").to_string(), s(f, "title").to_string())).collect())
        .unwrap_or_default();
    let mut attachments = false;
    for v in root.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
        if flag(v, "trashed") {
            b.skipped += 1;
            continue;
        }
        let cat = category(s(v, "category"), s(v, "template_type"), b);
        let mut it = ItemB::new(&cat, s(v, "title"));
        for f in v.get("fields").and_then(|x| x.as_array()).into_iter().flatten() {
            let ty = s(f, "type");
            if flag(f, "deleted") || ty == "section" || ty.starts_with(".Android") {
                continue;
            }
            let (label, val, sensitive) = (s(f, "label"), s(f, "value"), flag(f, "sensitive"));
            match (cat.as_str(), ty) {
                (_, "username") if !it.has("username") && !it.has("email") => {
                    it.username(val);
                }
                (_, "email") if !it.has("email") => {
                    it.put("email", F::Email, val);
                }
                (_, "password") if !it.has("password") => {
                    it.password(val);
                }
                (_, "totp") => {
                    it.totp(val);
                }
                (_, "url") => {
                    it.url(val);
                }
                ("credit_card", "ccName") => {
                    it.put("cardholder", F::Text, val);
                }
                ("credit_card", "ccNumber") => {
                    it.put("number", F::CardNumber, val);
                }
                ("credit_card", "ccCvc") => {
                    it.put("cvv", F::Pin, val);
                }
                ("credit_card", "ccPin") => {
                    it.put("pin", F::Pin, val);
                }
                ("credit_card", "ccExpiry") => {
                    it.put("expiry", F::Expiry, val);
                }
                ("credit_card", "ccType") => {
                    it.put("brand", F::Text, val);
                }
                ("credit_card", "ccBankname") => {
                    it.put("issuing_bank", F::Text, val);
                }
                ("wifi", _) if label.eq_ignore_ascii_case("ssid") || label.eq_ignore_ascii_case("network name") => {
                    it.put("ssid", F::Text, val);
                }
                _ => {
                    it.custom(label, val, sensitive || matches!(ty, "pin" | "ccCvc" | "ccNumber" | "ccPin" | "ccTxnpassword"));
                }
            }
        }
        attachments |= v.get("attachments").map(|a| a.as_array().map(|x| !x.is_empty()).unwrap_or(false)).unwrap_or(false);
        let folder = v
            .get("folders")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .and_then(|id| folders.iter().find(|(f, _)| Some(f.as_str()) == id.as_str()))
            .map(|(_, n)| n.as_str())
            .unwrap_or("");
        it.folder(folder)
            .notes(s(v, "note"))
            .favorite(flag(v, "favorite"))
            .created(v.get("createdAt").and_then(|t| t.as_i64()).and_then(from_unix))
            .modified(v.get("updated_at").and_then(|t| t.as_i64()).and_then(from_unix));
        b.push(it);
    }
    if attachments {
        b.warn("Attachments are not imported.");
    }
    Ok(())
}

/// Best effort: column 0 the title, the last column the note, label/value
/// pairs in between. A header row (`Title,Field,Value…`) is skipped.
pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, false)?;
    for (n, row) in t.rows.iter().enumerate() {
        if n == 0 && row.first().map(|c| c.eq_ignore_ascii_case("title")).unwrap_or(false) {
            continue;
        }
        let mut it = ItemB::new("login", row.first().map(String::as_str).unwrap_or(""));
        let end = if row.len() % 2 == 0 { row.len() - 1 } else { row.len() };
        let mut i = 1;
        while i + 1 < end {
            let (k, v) = (row[i].as_str(), row.get(i + 1).map(String::as_str).unwrap_or(""));
            match k.to_ascii_lowercase().as_str() {
                "username" | "login" | "e-mail" | "email" => {
                    it.username(v);
                }
                "password" => {
                    it.password(v);
                }
                "url" | "website" => {
                    it.url(v);
                }
                "totp" | "one-time code" => {
                    it.totp(v);
                }
                _ => {
                    it.custom(k, v, false);
                }
            }
            i += 2;
        }
        if row.len() % 2 == 0 {
            it.notes(row.last().map(String::as_str).unwrap_or(""));
        }
        if !it.has("password") && !it.has("url") && !it.has("username") && !it.has("email") {
            it.set_category("note");
        }
        b.push(it);
    }
    Ok(())
}
