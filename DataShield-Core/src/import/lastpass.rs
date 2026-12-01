//! LastPass: `url,username,password,totp,extra,name,grouping,fav`. Secure
//! notes have the url `http://sn`; a typed one starts its `extra` with
//! `NoteType:<kind>` followed by `Key:Value` lines, `Notes:` last and
//! possibly spanning several lines.

use super::{table, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;

pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let (url, extra) = (g("url"), g("extra"));
        let mut it = if url == "http://sn" {
            note(g("name"), extra, b)
        } else {
            let mut it = ItemB::new("login", g("name"));
            it.username(g("username")).password(g("password")).totp(g("totp")).url(url).notes(extra);
            it
        };
        it.folder(g("grouping")).favorite(g("fav") == "1");
        b.push(it);
    }
    Ok(())
}

/// Splits a typed note into `(key, value)` pairs; `Notes` swallows the rest.
fn pairs(extra: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_notes = false;
    for line in extra.lines() {
        if in_notes {
            if let Some((_, v)) = out.last_mut() {
                v.push('\n');
                v.push_str(line);
            }
            continue;
        }
        match line.split_once(':') {
            Some((k, v)) if !k.is_empty() && k.len() <= 40 && !k.starts_with(char::is_whitespace) && !k.starts_with('-') => {
                in_notes = k == "Notes";
                out.push((k.to_string(), v.to_string()));
            }
            _ => {
                if let Some((_, v)) = out.last_mut() {
                    v.push('\n');
                    v.push_str(line);
                }
            }
        }
    }
    out
}

fn note(name: &str, extra: &str, b: &mut ImportBundle) -> ItemB {
    let Some(kind) = extra.strip_prefix("NoteType:").map(|r| r.lines().next().unwrap_or("").trim().to_string()) else {
        let mut it = ItemB::new("note", name);
        it.notes(extra);
        return it;
    };
    let cat = match kind.as_str() {
        "Credit Card" => "credit_card".to_string(),
        "Wi-Fi Password" => "wifi".into(),
        "SSH Key" => "ssh_key".into(),
        "Email Account" => "email".into(),
        "Address" | "Passport" | "Driver's License" | "Social Security" => "identity".into(),
        "Bank Account" => b.category("Bank accounts", "briefcase"),
        "Database" => b.category("Databases", "server"),
        "Server" => b.category("Servers", "server"),
        "Software License" => b.category("Software licences", "bolt"),
        "Membership" => b.category("Memberships", "heart"),
        "Insurance Policy" | "Health Insurance" => b.category("Insurance", "heart"),
        "Instant Messenger" => "account".into(),
        _ => b.category(&kind, "folder"),
    };
    let mut it = ItemB::new(&cat, name);
    let mut exp = (String::new(), String::new());
    for (k, v) in pairs(extra) {
        let v = v.trim();
        let slot: Option<(&str, F)> = match (cat.as_str(), k.as_str()) {
            (_, "NoteType") | (_, "Language") => continue,
            (_, "Notes") => {
                it.notes(v);
                continue;
            }
            ("credit_card", "Name on Card") => Some(("cardholder", F::Text)),
            ("credit_card", "Type") => Some(("brand", F::Text)),
            ("credit_card", "Number") => Some(("number", F::CardNumber)),
            ("credit_card", "Security Code") => Some(("cvv", F::Pin)),
            ("credit_card", "Expiration Date") => {
                exp.0 = v.to_string();
                continue;
            }
            ("wifi", "SSID") => Some(("ssid", F::Text)),
            ("wifi", "Password") => Some(("password", F::Password)),
            ("wifi", "Authentication") => Some(("security", F::Text)),
            ("ssh_key", "Private Key") => Some(("private_key", F::Note)),
            ("ssh_key", "Public Key") => Some(("public_key", F::Note)),
            ("ssh_key", "Passphrase") => Some(("passphrase", F::Password)),
            ("ssh_key", "Hostname") => Some(("host", F::Text)),
            ("email", "Username") => Some(("email", F::Email)),
            ("email", "Password") => Some(("password", F::Password)),
            ("account", "Username") => Some(("username", F::Username)),
            ("account", "Password") => Some(("password", F::Password)),
            ("identity", "Name") | ("identity", "Full Name") => Some(("full_name", F::Text)),
            ("identity", "Date of Birth") => Some(("birth_date", F::Date)),
            ("identity", "Number") => Some(("document_number", F::Text)),
            ("identity", "Expiration Date") => Some(("expires", F::Date)),
            ("identity", "Issued Date") => Some(("issued", F::Date)),
            _ => None,
        };
        match slot {
            Some((key, ft)) if key == "private_key" => {
                it.put_s(key, ft, v, true);
            }
            Some((key, ft)) => {
                it.put(key, ft, v);
            }
            None => {
                let secret = matches!(k.as_str(), "Password" | "PIN" | "Passphrase" | "Security Code" | "Account Number" | "License Key" | "Number");
                it.custom(&k, v, secret);
            }
        }
    }
    if !exp.0.is_empty() {
        // "January,2027"
        let (m, y) = exp.0.split_once(',').unwrap_or(("", exp.0.as_str()));
        let months = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
        let m = months.iter().position(|x| x.eq_ignore_ascii_case(m.trim())).map(|i| (i + 1).to_string()).unwrap_or_else(|| m.to_string());
        it.put("expiry", F::Expiry, &super::expiry(&m, y));
    }
    if cat == "identity" && kind != "Address" {
        it.put("document_type", F::Text, &kind);
    }
    it
}
