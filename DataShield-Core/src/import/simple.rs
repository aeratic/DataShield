//! The flat CSV exports: Chrome / Google Password Manager, Apple Passwords
//! (and Safari), Firefox, NordPass and RoboForm.

use super::{from_unix, host_of, table, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;

/// `name,url,username,password,note`
pub(super) fn chrome(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let url = t.get(row, "url");
        let name = t.get(row, "name");
        let host = host_of(url);
        let mut it = ItemB::new("login", if name.is_empty() { &host } else { name });
        it.username(t.get(row, "username")).password(t.get(row, "password")).url(url).notes(t.get(row, "note"));
        b.push(it);
    }
    Ok(())
}

/// `Title,URL,Username,Password,Notes,OTPAuth`
pub(super) fn apple(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let mut it = ItemB::new("login", t.get(row, "title"));
        it.username(t.get(row, "username"))
            .password(t.get(row, "password"))
            .totp(t.get(row, "otpauth"))
            .url(t.get(row, "url"))
            .notes(t.get(row, "notes"));
        b.push(it);
    }
    Ok(())
}

/// `url,username,password,httpRealm,formActionOrigin,guid,timeCreated,
/// timeLastUsed,timePasswordChanged` (times in milliseconds).
pub(super) fn firefox(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let url = t.get(row, "url");
        if url.starts_with("chrome://") {
            b.skipped += 1;
            continue;
        }
        let mut it = ItemB::new("login", &host_of(url));
        it.username(t.get(row, "username"))
            .password(t.get(row, "password"))
            .url(url)
            .created(t.get(row, "timecreated").parse().ok().and_then(from_unix))
            .modified(t.get(row, "timepasswordchanged").parse().ok().and_then(from_unix));
        b.push(it);
    }
    Ok(())
}

/// NordPass: one CSV for every kind, told apart by `type`.
pub(super) fn nordpass(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let kind = g("type").to_ascii_lowercase();
        let name = g("name");
        let mut it = match kind.as_str() {
            "folder" => {
                b.skipped += 1;
                continue;
            }
            "note" => ItemB::new("note", name),
            "credit_card" => {
                let mut it = ItemB::new("credit_card", name);
                it.put("cardholder", F::Text, g("cardholdername"))
                    .put("number", F::CardNumber, g("cardnumber"))
                    .put("expiry", F::Expiry, g("expirydate"))
                    .put("cvv", F::Pin, g("cvc"))
                    .put("pin", F::Pin, g("pin"))
                    .custom("ZIP code", g("zipcode"), false);
                it
            }
            "identity" => {
                let mut it = ItemB::new("identity", name);
                it.put("full_name", F::Text, g("full_name"))
                    .put("email", F::Email, g("email"))
                    .custom("Phone", g("phone_number"), false)
                    .custom("Address", [g("address1"), g("address2")].join(" ").trim(), false)
                    .custom("City", g("city"), false)
                    .custom("State", g("state"), false)
                    .custom("ZIP code", g("zipcode"), false)
                    .custom("Country", g("country"), false);
                it
            }
            _ => {
                let mut it = ItemB::new("login", name);
                it.username(g("username")).password(g("password")).url(g("url"));
                for extra in g("additional_urls").split([',', '\n']) {
                    it.url(extra.trim().trim_matches(|c| c == '[' || c == ']' || c == '"'));
                }
                it
            }
        };
        custom_fields_json(&mut it, g("custom_fields"), b);
        it.folder(g("folder")).notes(g("note"));
        b.push(it);
    }
    Ok(())
}

/// NordPass `custom_fields`: a JSON array of `{label, type, value}`.
fn custom_fields_json(it: &mut ItemB, raw: &str, b: &mut ImportBundle) {
    if raw.trim().is_empty() {
        return;
    }
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::Array(fields)) => {
            for f in fields {
                let label = f.get("label").and_then(|v| v.as_str()).unwrap_or("");
                let value = f.get("value").and_then(|v| v.as_str()).unwrap_or("");
                let kind = f.get("type").and_then(|v| v.as_str()).unwrap_or("");
                it.custom(label, value, kind == "hidden");
            }
        }
        _ => b.warn("Some NordPass custom fields were not in the expected format and were left out."),
    }
}

/// `Name,Url,MatchUrl,Login,Pwd,Note,Folder,RfFieldsV2` — a row with neither
/// a site nor a login is a Safenote.
pub(super) fn roboform(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let (url, login, pwd) = (g("url"), g("login"), g("pwd"));
        let mut it = if url.is_empty() && login.is_empty() && pwd.is_empty() {
            ItemB::new("note", g("name"))
        } else {
            let mut it = ItemB::new("login", g("name"));
            it.username(login).password(pwd).url(url);
            it
        };
        let rf = if g("rffieldsv2").is_empty() { g("rf_fields") } else { g("rffieldsv2") };
        roboform_fields(&mut it, rf, b);
        it.folder(g("folder")).notes(g("note"));
        b.push(it);
    }
    Ok(())
}

/// RoboForm's extra fields: `name,id,kind,value` quadruples in one cell. The
/// login and password are already in their columns; a `TOTP KEY$` field is the
/// one-time code seed; other filled text fields are kept.
fn roboform_fields(it: &mut ItemB, raw: &str, b: &mut ImportBundle) {
    if raw.trim().is_empty() {
        return;
    }
    let Ok(t) = table::read(raw.as_bytes(), false) else {
        b.warn("Some RoboForm form fields could not be read and were left out.");
        return;
    };
    for row in &t.rows {
        for q in row.chunks(4) {
            let (name, kind, value) = (q.first().map(String::as_str).unwrap_or(""), q.get(2).map(String::as_str).unwrap_or(""), q.get(3).map(String::as_str).unwrap_or(""));
            if name.eq_ignore_ascii_case("TOTP KEY$") {
                it.totp(value);
            } else if !value.is_empty() && value != "*" && kind != "pwd" && Some(value) != it.first_value("username") && Some(value) != it.first_value("email") {
                it.custom(name.trim_end_matches('$'), value, kind == "pwd");
            }
        }
    }
}

