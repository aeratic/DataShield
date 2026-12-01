//! Keeper: the JSON export (`records[]`, typed by `$type`) and the CSV one,
//! which has no header: `Folder,Title,Login,Password,Website Address,Notes,
//! Shared Folder`, then custom fields as name/value pairs.

use super::{expiry, malformed, table, text, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn category(ty: &str, b: &mut ImportBundle) -> String {
    match ty {
        "" | "login" => "login".into(),
        "bankCard" => "credit_card".into(),
        "encryptedNotes" => "note".into(),
        "sshKeys" => "ssh_key".into(),
        "wifiCredentials" => "wifi".into(),
        "passport" | "driverLicense" | "birthCertificate" | "contact" | "address" => "identity".into(),
        "bankAccount" => b.category("Bank accounts", "briefcase"),
        "softwareLicense" => b.category("Software licences", "bolt"),
        "databaseCredentials" => b.category("Databases", "server"),
        "serverCredentials" => b.category("Servers", "server"),
        "membership" => b.category("Memberships", "heart"),
        "healthInsurance" => b.category("Insurance", "heart"),
        _ => b.category("Other", "folder"),
    }
}

/// Is a custom-field name one whose value should be masked?
fn secretish(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["password", "pin", "secret", "securitycode", "cvv", "passphrase", "privatekey", "accountnumber", "licensenumber", "key"].iter().any(|k| n.replace([' ', '_'], "").contains(k))
}

/// One custom field (`"$type:label"` key or a plain name).
fn custom(it: &mut ItemB, key: &str, val: &Value) {
    let (ty, label) = match key.strip_prefix('$') {
        Some(rest) => match rest.split_once(':') {
            Some((t, l)) => (t, l.trim_end_matches(":1").to_string()),
            None => (rest, rest.to_string()),
        },
        None => ("", key.to_string()),
    };
    let label = label.trim();
    match (ty, val) {
        ("oneTimeCode", Value::String(v)) => {
            it.totp(v);
        }
        ("paymentCard", Value::Object(o)) => {
            let g = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("");
            let (m, y) = g("cardExpirationDate").split_once('/').unwrap_or(("", ""));
            it.put("number", F::CardNumber, g("cardNumber")).put("expiry", F::Expiry, &expiry(m, y)).put("cvv", F::Pin, g("cardSecurityCode"));
        }
        ("name", Value::Object(o)) => {
            let full = ["first", "middle", "last"].iter().filter_map(|k| o.get(*k).and_then(|x| x.as_str())).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
            if it.category() == "identity" && !it.has("full_name") {
                it.put("full_name", F::Text, &full);
            } else {
                it.custom(if label.is_empty() { "Name" } else { label }, &full, false);
            }
        }
        ("keyPair", Value::Object(o)) => {
            let g = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("");
            it.put_s("private_key", F::Note, g("privateKey"), true).put("public_key", F::Note, g("publicKey"));
        }
        ("text", Value::String(v)) if label == "cardholderName" => {
            it.put("cardholder", F::Text, v);
        }
        (_, Value::String(v)) => {
            let name = if label.is_empty() { ty } else { label };
            if name == "TFC:Keeper" {
                it.totp(v);
            } else {
                it.custom(name, v, matches!(ty, "secret" | "pinCode" | "password") || secretish(name));
            }
        }
        (_, Value::Object(o)) => {
            let parts: Vec<String> = o.iter().filter_map(|(k, v)| v.as_str().filter(|v| !v.is_empty()).map(|v| format!("{k}: {v}"))).collect();
            it.custom(if label.is_empty() { ty } else { label }, &parts.join("\n"), secretish(ty));
        }
        (_, Value::Array(a)) => {
            for v in a {
                custom(it, key, v);
            }
        }
        _ => {}
    }
}

pub(super) fn json(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = text(bytes);
    let root: Value = serde_json::from_str(&t.0).map_err(malformed)?;
    for r in root.get("records").and_then(|x| x.as_array()).into_iter().flatten() {
        let ty = s(r, "$type");
        let cat = category(ty, b);
        let mut it = ItemB::new(&cat, s(r, "title"));
        it.username(s(r, "login")).password(s(r, "password")).url(s(r, "login_url"));
        if let Some(o) = r.get("custom_fields").and_then(|x| x.as_object()) {
            for (k, v) in o {
                custom(&mut it, k, v);
            }
        }
        let folder = r
            .get("folders")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .map(|f| if s(f, "folder").is_empty() { s(f, "shared_folder") } else { s(f, "folder") })
            .unwrap_or("");
        match ty {
            "passport" => {
                it.put("document_type", F::Text, "Passport");
            }
            "driverLicense" => {
                it.put("document_type", F::Text, "Driver's licence");
            }
            _ => {}
        }
        it.folder(folder).notes(s(r, "notes")).modified(r.get("last_modified").and_then(|t| t.as_i64()).and_then(super::from_unix));
        b.push(it);
    }
    if root.get("records").map(|r| r.as_array().map(|a| a.iter().any(|x| x.get("attachments").is_some())).unwrap_or(false)).unwrap_or(false) {
        b.warn("Attachments are not part of the export and were not imported.");
    }
    Ok(())
}

pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, false)?;
    for row in &t.rows {
        let g = |i: usize| row.get(i).map(|s| s.as_str()).unwrap_or("");
        let mut it = ItemB::new("login", g(1));
        it.username(g(2)).password(g(3)).url(g(4));
        let mut i = 7;
        while i < row.len() {
            let (k, v) = (g(i), g(i + 1));
            if k == "TFC:Keeper" {
                it.totp(v);
            } else {
                it.custom(k, v, secretish(k));
            }
            i += 2;
        }
        let folder = if g(0).is_empty() { g(6) } else { g(0) };
        it.folder(folder).notes(g(5));
        b.push(it);
    }
    Ok(())
}
