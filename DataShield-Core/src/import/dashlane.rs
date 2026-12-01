//! Dashlane: a zip of CSVs (`credentials.csv`, `securenotes.csv`,
//! `payments.csv`, `ids.csv`, `personalInfo.csv`), or one of those CSVs on its
//! own. Each file is recognized by its header.

use super::{expiry, table, zip_entries, ImportBundle, ImportError, ItemB};
use crate::model::FieldType as F;

pub(super) fn parse(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    if bytes.starts_with(b"PK") {
        let files = zip_entries(bytes, |n| n.to_ascii_lowercase().ends_with(".csv"))?;
        for (name, body) in &files {
            if !one(body.0.as_bytes(), b)? {
                b.warn(format!("{} was not recognised and was left out.", name.rsplit('/').next().unwrap_or(name)));
            }
        }
        Ok(())
    } else if one(bytes, b)? {
        Ok(())
    } else {
        Err(ImportError::Unrecognised)
    }
}

/// Reads one Dashlane CSV; `false` when its header is not one we know.
fn one(bytes: &[u8], b: &mut ImportBundle) -> Result<bool, ImportError> {
    let t = table::read(bytes, true)?;
    let has = |c: &str| t.col(c).is_some();
    if has("username2") || (has("title") && has("password") && has("url")) {
        for row in &t.rows {
            let g = |c: &str| t.get(row, c);
            let mut it = ItemB::new("login", g("title"));
            it.username(g("username"));
            for alt in ["username2", "username3"] {
                it.custom("Alternative username", g(alt), false);
            }
            let otp = if g("otpurl").is_empty() { g("otpsecret") } else { g("otpurl") };
            it.password(g("password")).totp(otp).url(g("url")).folder(g("category")).notes(g("note"));
            b.push(it);
        }
    } else if has("cc_number") || has("account_holder") {
        for row in &t.rows {
            let g = |c: &str| t.get(row, c);
            let label = if g("name").is_empty() { g("account_name") } else { g("name") };
            let mut it = if g("type") == "bank" {
                let cat = b.category("Bank accounts", "briefcase");
                let mut it = ItemB::new(&cat, label);
                it.custom("Account holder", g("account_holder"), false)
                    .custom("Account number", g("account_number"), true)
                    .custom("Routing number", g("routing_number"), false)
                    .custom("Bank", g("issuing_bank"), false)
                    .custom("Country", g("country"), false);
                it
            } else {
                let mut it = ItemB::new("credit_card", label);
                it.put("cardholder", F::Text, g("account_holder"))
                    .put("number", F::CardNumber, g("cc_number"))
                    .put("expiry", F::Expiry, &expiry(g("expiration_month"), g("expiration_year")))
                    .put("cvv", F::Pin, g("code"))
                    .put("issuing_bank", F::Text, g("issuing_bank"));
                it
            };
            it.notes(g("note"));
            b.push(it);
        }
    } else if has("place_of_issue") || (has("number") && has("issue_date")) {
        for row in &t.rows {
            let g = |c: &str| t.get(row, c);
            let doc = match g("type") {
                "passport" => "Passport",
                "driver_license" => "Driver's licence",
                "id_card" => "ID card",
                "social_security" => "Social security",
                "tax_number" => "Tax number",
                other => other,
            };
            let mut it = ItemB::new("identity", if g("name").is_empty() { doc } else { g("name") });
            it.put("full_name", F::Text, g("name"))
                .put("document_type", F::Text, doc)
                .put_s("document_number", F::Text, g("number"), true)
                .put("issued", F::Date, g("issue_date"))
                .put("expires", F::Date, g("expiration_date"))
                .custom("Place of issue", g("place_of_issue"), false)
                .custom("State", g("state"), false);
            b.push(it);
        }
    } else if has("first_name") || has("date_of_birth") || has("item_name") && has("phone_number") {
        for row in &t.rows {
            let g = |c: &str| t.get(row, c);
            let full = [g("title"), g("first_name"), g("middle_name"), g("last_name")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ");
            let label = if !g("item_name").is_empty() { g("item_name") } else if !full.is_empty() { &full } else { g("type") };
            let mut it = ItemB::new("identity", label);
            it.put("full_name", F::Text, &full)
                .put("birth_date", F::Date, g("date_of_birth"))
                .custom("Place of birth", g("place_of_birth"), false)
                .put("email", F::Email, g("email"))
                .custom("Phone", g("phone_number"), false)
                .custom("Address", g("address"), false)
                .custom("City", g("city"), false)
                .custom("ZIP code", g("zip"), false)
                .custom("State", g("state"), false)
                .custom("Country", g("country"), false)
                .custom("Job title", g("job_title"), false)
                .url(g("url"));
            b.push(it);
        }
    } else if has("title") && has("note") {
        for row in &t.rows {
            let mut it = ItemB::new("note", t.get(row, "title"));
            it.folder(t.get(row, "category")).notes(t.get(row, "note"));
            b.push(it);
        }
    } else {
        return Ok(false);
    }
    Ok(true)
}
