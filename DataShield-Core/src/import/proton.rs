//! Proton Pass: the JSON export (`Proton Pass/data.json`, alone or zipped)
//! and the CSV one. The PGP-encrypted export is refused with a hint.

use super::{from_iso, from_unix, malformed, table, text, zip_entry, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

pub(super) fn json(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let data = if bytes.starts_with(b"PK") {
        if zip_entry(bytes, |n| n.ends_with(".pgp"))?.is_some() {
            return Err(ImportError::Encrypted);
        }
        zip_entry(bytes, |n| n.ends_with("data.json"))?.ok_or_else(|| malformed("no data.json"))?
    } else {
        text(bytes)
    };
    if data.0.trim_start().starts_with("-----BEGIN PGP") {
        return Err(ImportError::Encrypted);
    }
    let root: Value = serde_json::from_str(&data.0).map_err(malformed)?;
    drop(data);
    if root.get("encrypted").and_then(|e| e.as_bool()) == Some(true) {
        return Err(ImportError::Encrypted);
    }
    let vaults = root.get("vaults").and_then(|v| v.as_object()).ok_or_else(|| malformed("no vaults"))?;
    let mut passkeys = 0;
    for vault in vaults.values() {
        let vault_name = s(vault, "name");
        for v in vault.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
            if v.get("state").and_then(|x| x.as_u64()) == Some(2) {
                b.skipped += 1;
                continue;
            }
            let d = v.get("data").cloned().unwrap_or(Value::Null);
            let meta = d.get("metadata").cloned().unwrap_or(Value::Null);
            let c = d.get("content").cloned().unwrap_or(Value::Null);
            let name = s(&meta, "name");
            let mut it = match s(&d, "type") {
                "login" => {
                    let mut it = ItemB::new("login", name);
                    it.username(s(&c, "itemUsername"));
                    if s(&c, "itemEmail") != s(&c, "itemUsername") {
                        it.put("email", F::Email, s(&c, "itemEmail"));
                    }
                    it.password(s(&c, "password")).totp(s(&c, "totpUri"));
                    for u in c.get("urls").and_then(|u| u.as_array()).into_iter().flatten() {
                        it.url(u.as_str().unwrap_or(""));
                    }
                    passkeys += c.get("passkeys").and_then(|p| p.as_array()).map(|a| a.len()).unwrap_or(0);
                    it
                }
                "alias" => {
                    let mut it = ItemB::new("login", name);
                    it.put("email", F::Email, s(v, "aliasEmail"));
                    b.warn("Aliases were imported as their email address; the forwarding stays in Proton.");
                    it
                }
                "creditCard" => {
                    let mut it = ItemB::new("credit_card", name);
                    let exp = s(&c, "expirationDate");
                    let exp = match exp.split_once('-') {
                        Some((y, m)) if y.len() == 4 => format!("{m}/{y}"),
                        _ => exp.to_string(),
                    };
                    it.put("cardholder", F::Text, s(&c, "cardholderName"))
                        .put("number", F::CardNumber, s(&c, "number"))
                        .put("expiry", F::Expiry, &exp)
                        .put("cvv", F::Pin, s(&c, "verificationNumber"))
                        .put("pin", F::Pin, s(&c, "pin"));
                    it
                }
                "identity" => {
                    let mut it = ItemB::new("identity", name);
                    let full = if s(&c, "fullName").is_empty() {
                        [s(&c, "firstName"), s(&c, "middleName"), s(&c, "lastName")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
                    } else {
                        s(&c, "fullName").to_string()
                    };
                    it.put("full_name", F::Text, &full).put("birth_date", F::Date, s(&c, "birthdate"));
                    if !s(&c, "passportNumber").is_empty() {
                        it.put("document_type", F::Text, "Passport").put_s("document_number", F::Text, s(&c, "passportNumber"), true);
                    } else if !s(&c, "licenseNumber").is_empty() {
                        it.put("document_type", F::Text, "Driver's licence").put_s("document_number", F::Text, s(&c, "licenseNumber"), true);
                    }
                    it.put_s("fiscal_code", F::Text, s(&c, "socialSecurityNumber"), true);
                    let skip = ["fullName", "firstName", "middleName", "lastName", "birthdate", "passportNumber", "licenseNumber", "socialSecurityNumber"];
                    if let Some(o) = c.as_object() {
                        for (k, val) in o {
                            if let Some(v) = val.as_str().filter(|_| !skip.contains(&k.as_str())) {
                                it.custom(&title_case(k), v, false);
                            }
                        }
                        for key in ["extraPersonalDetails", "extraAddressDetails", "extraContactDetails", "extraWorkDetails"] {
                            extra_fields(&mut it, c.get(key));
                        }
                        for sec in c.get("extraSections").and_then(|x| x.as_array()).into_iter().flatten() {
                            extra_fields(&mut it, sec.get("sectionFields"));
                        }
                    }
                    it
                }
                "sshKey" => {
                    let mut it = ItemB::new("ssh_key", name);
                    it.put_s("private_key", F::Note, s(&c, "privateKey"), true).put("public_key", F::Note, s(&c, "publicKey"));
                    sections(&mut it, &c);
                    it
                }
                "wifi" => {
                    let mut it = ItemB::new("wifi", name);
                    let sec = match c.get("security").and_then(|x| x.as_u64()) {
                        Some(1) => "WPA",
                        Some(2) => "WPA2",
                        Some(3) => "WPA3",
                        Some(4) => "WEP",
                        _ => "",
                    };
                    it.put("ssid", F::Text, s(&c, "ssid")).password(s(&c, "password")).put("security", F::Text, sec);
                    sections(&mut it, &c);
                    it
                }
                "custom" => {
                    let cat = b.category("Other", "folder");
                    let mut it = ItemB::new(&cat, name);
                    sections(&mut it, &c);
                    it
                }
                _ => ItemB::new("note", name),
            };
            extra_fields(&mut it, d.get("extraFields"));
            it.folder(vault_name)
                .notes(s(&meta, "note"))
                .favorite(v.get("pinned").and_then(|p| p.as_bool()).unwrap_or(false))
                .created(v.get("createTime").and_then(|t| t.as_i64()).and_then(from_unix))
                .modified(v.get("modifyTime").and_then(|t| t.as_i64()).and_then(from_unix));
            b.push(it);
        }
    }
    if passkeys > 0 {
        b.warn(format!("{passkeys} passkeys cannot be moved between apps and were left out."));
    }
    Ok(())
}

fn title_case(k: &str) -> String {
    let mut out = String::new();
    for (i, ch) in k.chars().enumerate() {
        if i == 0 {
            out.extend(ch.to_uppercase());
        } else if ch.is_uppercase() {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn sections(it: &mut ItemB, c: &Value) {
    for sec in c.get("sections").and_then(|x| x.as_array()).into_iter().flatten() {
        extra_fields(it, sec.get("sectionFields"));
    }
}

/// `[{fieldName, type: text|hidden|timestamp|totp, data: {content|totpUri|timestamp}}]`
fn extra_fields(it: &mut ItemB, fields: Option<&Value>) {
    for f in fields.and_then(|x| x.as_array()).into_iter().flatten() {
        let data = f.get("data").cloned().unwrap_or(Value::Null);
        match s(f, "type") {
            "totp" => {
                it.totp(s(&data, "totpUri"));
            }
            "hidden" => {
                it.custom(s(f, "fieldName"), s(&data, "content"), true);
            }
            "timestamp" => {
                let ts = data.get("timestamp").and_then(|t| t.as_i64().or_else(|| t.get("seconds").and_then(|x| x.as_i64())));
                let day = ts.and_then(from_unix).map(|d| d[..10].to_string()).unwrap_or_default();
                it.custom(s(f, "fieldName"), &day, false);
            }
            _ => {
                it.custom(s(f, "fieldName"), s(&data, "content"), false);
            }
        }
    }
}

/// `type,name,url,email,username,password,note,totp,createTime,modifyTime,vault`
pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let mut it = match g("type") {
            "note" => ItemB::new("note", g("name")),
            "creditCard" | "identity" | "custom" | "sshKey" | "wifi" => {
                b.warn("Cards, identities and other typed items need the JSON export: the CSV only carries their name and note.");
                ItemB::new("note", g("name"))
            }
            _ => ItemB::new("login", g("name")),
        };
        it.username(g("username"));
        if g("email") != g("username") {
            it.put("email", F::Email, g("email"));
        }
        it.password(g("password")).totp(g("totp"));
        for u in g("url").split(',') {
            it.url(u);
        }
        it.folder(g("vault")).notes(g("note")).created(from_iso(g("createtime"))).modified(from_iso(g("modifytime")));
        b.push(it);
    }
    Ok(())
}
