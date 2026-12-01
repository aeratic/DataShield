//! Bitwarden: the unencrypted JSON export (every item type) and the CSV one
//! (logins and secure notes).

use super::{expiry, from_iso, malformed, table, text, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub(super) fn json(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = text(bytes);
    let root: Value = serde_json::from_str(&t.0).map_err(malformed)?;
    if root.get("encrypted").and_then(|e| e.as_bool()) == Some(true) {
        return Err(ImportError::Encrypted);
    }
    let folders: Vec<(String, String)> = root
        .get("folders")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().map(|f| (s(f, "id").to_string(), s(f, "name").to_string())).collect())
        .unwrap_or_default();
    let collections: Vec<(String, String)> = root
        .get("collections")
        .and_then(|f| f.as_array())
        .map(|a| a.iter().map(|f| (s(f, "id").to_string(), s(f, "name").to_string())).collect())
        .unwrap_or_default();
    let items = root.get("items").and_then(|i| i.as_array()).ok_or_else(|| malformed("no items"))?;
    let mut passkeys = 0;
    for v in items {
        if v.get("deletedDate").map(|d| !d.is_null()).unwrap_or(false) {
            b.skipped += 1;
            continue;
        }
        let name = s(v, "name");
        let ty = v.get("type").and_then(|t| t.as_u64()).unwrap_or(1);
        let mut it = match ty {
            1 => {
                let mut it = ItemB::new("login", name);
                let l = v.get("login").cloned().unwrap_or(Value::Null);
                it.username(s(&l, "username")).password(s(&l, "password")).totp(s(&l, "totp"));
                for u in l.get("uris").and_then(|u| u.as_array()).into_iter().flatten() {
                    it.url(s(u, "uri"));
                }
                passkeys += l.get("fido2Credentials").and_then(|f| f.as_array()).map(|a| a.len()).unwrap_or(0);
                it
            }
            2 => ItemB::new("note", name),
            3 => {
                let c = v.get("card").cloned().unwrap_or(Value::Null);
                let mut it = ItemB::new("credit_card", name);
                it.put("cardholder", F::Text, s(&c, "cardholderName"))
                    .put("brand", F::Text, s(&c, "brand"))
                    .put("number", F::CardNumber, s(&c, "number"))
                    .put("expiry", F::Expiry, &expiry(s(&c, "expMonth"), s(&c, "expYear")))
                    .put("cvv", F::Pin, s(&c, "code"));
                it
            }
            4 => {
                let i = v.get("identity").cloned().unwrap_or(Value::Null);
                let full = ["title", "firstName", "middleName", "lastName"]
                    .iter()
                    .map(|k| s(&i, k))
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut it = ItemB::new("identity", name);
                it.put("full_name", F::Text, &full);
                if !s(&i, "passportNumber").is_empty() {
                    it.put("document_type", F::Text, "Passport").put_s("document_number", F::Text, s(&i, "passportNumber"), true);
                } else if !s(&i, "licenseNumber").is_empty() {
                    it.put("document_type", F::Text, "Driver's licence").put_s("document_number", F::Text, s(&i, "licenseNumber"), true);
                }
                it.put_s("fiscal_code", F::Text, s(&i, "ssn"), true)
                    .put("email", F::Email, s(&i, "email"))
                    .custom("Phone", s(&i, "phone"), false)
                    .custom("Username", s(&i, "username"), false)
                    .custom("Company", s(&i, "company"), false);
                let addr = ["address1", "address2", "address3"].iter().map(|k| s(&i, k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                it.custom("Address", &addr, false)
                    .custom("City", s(&i, "city"), false)
                    .custom("State", s(&i, "state"), false)
                    .custom("Postal code", s(&i, "postalCode"), false)
                    .custom("Country", s(&i, "country"), false);
                if !s(&i, "passportNumber").is_empty() && !s(&i, "licenseNumber").is_empty() {
                    it.custom("Licence number", s(&i, "licenseNumber"), true);
                }
                it
            }
            5 => {
                let k = v.get("sshKey").cloned().unwrap_or(Value::Null);
                let mut it = ItemB::new("ssh_key", name);
                it.put_s("private_key", F::Note, s(&k, "privateKey"), true)
                    .put("public_key", F::Note, s(&k, "publicKey"))
                    .custom("Fingerprint", s(&k, "keyFingerprint"), false);
                it
            }
            _ => {
                b.warn("Some Bitwarden items of a newer type were imported as notes.");
                ItemB::new("note", name)
            }
        };
        for f in v.get("fields").and_then(|f| f.as_array()).into_iter().flatten() {
            match f.get("type").and_then(|t| t.as_u64()).unwrap_or(0) {
                3 => {} // linked: a pointer to another field, no value of its own
                ty => {
                    it.custom(s(f, "name"), s(f, "value"), ty == 1);
                }
            }
        }
        let folder = folders.iter().find(|(id, _)| id == s(v, "folderId")).map(|(_, n)| n.as_str()).unwrap_or("");
        it.folder(folder);
        for cid in v.get("collectionIds").and_then(|c| c.as_array()).into_iter().flatten() {
            if let Some((_, n)) = collections.iter().find(|(id, _)| Some(id.as_str()) == cid.as_str()) {
                it.folder(n);
            }
        }
        it.notes(s(v, "notes"))
            .favorite(v.get("favorite").and_then(|f| f.as_bool()).unwrap_or(false))
            .created(from_iso(s(v, "creationDate")))
            .modified(from_iso(s(v, "revisionDate")));
        b.push(it);
    }
    if passkeys > 0 {
        b.warn(format!("{passkeys} passkeys cannot be moved between apps and were left out."));
    }
    if items.iter().any(|v| v.get("attachments").is_some()) {
        b.warn("Attachments are not part of the export and were not imported.");
    }
    Ok(())
}

/// `folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,
/// login_password,login_totp` (organisation exports: `collections` in place of
/// `folder`, no `favorite`).
pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let mut it = if g("type") == "note" { ItemB::new("note", g("name")) } else { ItemB::new("login", g("name")) };
        it.username(g("login_username")).password(g("login_password")).totp(g("login_totp"));
        for u in g("login_uri").split(',') {
            it.url(u);
        }
        // custom fields: one `name: value` per line
        for line in g("fields").lines() {
            match line.split_once(": ") {
                Some((k, v)) => it.custom(k, v, false),
                None => it.custom("Field", line, false),
            };
        }
        let folder = if g("folder").is_empty() { g("collections") } else { g("folder") };
        it.folder(folder).notes(g("notes")).favorite(g("favorite") == "1");
        b.push(it);
    }
    Ok(())
}
