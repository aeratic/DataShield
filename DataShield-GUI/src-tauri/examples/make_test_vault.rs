//! Dev helper: writes a demo vault (fake data only) through datashield-core,
//! so the GUI can be exercised without ever touching a real vault.
//!
//!   DATASHIELD_HOME=/tmp/ds-demo DS_DEMO_PASSWORD=... \
//!     cargo run -p datashield-gui --example make_test_vault
//!
//! The vault is named "Demo" (or DS_DEMO_NAME); the password comes from DS_DEMO_PASSWORD and is
//! never printed.

use datashield_core::crypto::{Algorithm, KdfSpec};
use datashield_core::model::{now_rfc3339, FieldType as F, Item, ItemField, SecretString};
use datashield_core::vault::Vault;
use std::path::PathBuf;

fn field(key: &str, ftype: F, value: &str) -> ItemField {
    ItemField {
        key: key.into(),
        secret: ftype.default_secret() || key == "body",
        ftype,
        label: None,
        value: SecretString::new(value),
        extra: Default::default(),
    }
}

fn item(category: &str, label: &str, favorite: bool, fields: Vec<ItemField>) -> Item {
    let mut it = Item::new(category, label);
    it.fields = fields;
    it.favorite = favorite;
    it.modified_at = Some(now_rfc3339());
    it
}

/// A small generated PNG (base64), standing in for a scanned document.
fn demo_picture() -> String {
    use base64::Engine;
    let img = image::RgbImage::from_fn(320, 200, |x, y| image::Rgb([(x * 255 / 320) as u8, (y * 255 / 200) as u8, 160]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    base64::engine::general_purpose::STANDARD.encode(png)
}

fn main() {
    let home = std::env::var_os("DATASHIELD_HOME").filter(|v| !v.is_empty()).expect("set DATASHIELD_HOME to a temp dir");
    let password = std::env::var("DS_DEMO_PASSWORD").expect("set DS_DEMO_PASSWORD");
    let dir = PathBuf::from(home).join("UsersVaultData");
    std::fs::create_dir_all(&dir).unwrap();
    let name = std::env::var("DS_DEMO_NAME").unwrap_or_else(|_| "Demo".into());
    let mut v = Vault::create(&dir, &name, &password, Algorithm::Aes256Gcm, KdfSpec::default(), "default").unwrap();
    let seed = "JBSWY3DPEHPK3PXP";
    let items = vec![
        item("login", "Northwind Bank", true, vec![
            field("username", F::Username, "p.rossi.demo"),
            field("password", F::Password, "demo-Not-A-Real-Pass-42"),
            field("totp", F::Totp, seed),
            field("url", F::Url, "northwind-bank.example"),
            field("notes", F::Note, "Branch in Via Roma. Card reader for transfers is in the desk drawer."),
        ]),
        item("email", "Lumen Mail", true, vec![
            field("email", F::Email, "parzival@lumen.example"),
            field("password", F::Password, "demo-mail-pass"),
            field("url", F::Url, "mail.lumen.example"),
        ]),
        item("credit_card", "Visa ending 4417", true, vec![
            field("cardholder", F::Text, "Paolo Rossi"),
            field("number", F::CardNumber, "4000000000004417"),
            field("expiry", F::Expiry, "08/29"),
            field("cvv", F::Pin, "123"),
        ]),
        item("login", "Atlas Cloud Console", false, vec![
            field("username", F::Username, "admin@atlas.example"),
            field("password", F::Password, "demo-atlas"),
            field("url", F::Url, "console.atlas.example"),
        ]),
        item("note", "Boiler service code", false, vec![field("body", F::Note, "Service code 7741, technician Marco.")]),
        item("login", "Cartaverde Energy", false, vec![
            field("username", F::Username, "p.rossi"),
            field("password", F::Password, "demo-energy"),
            field("url", F::Url, "cartaverde.example"),
        ]),
        item("identity", "Driver's licence", false, vec![
            field("full_name", F::Text, "Paolo Rossi"),
            field("document_number", F::Text, "U1X2Y3Z4"),
            field("expires", F::Date, "2031-04-02"),
        ]),
        item("wifi", "Home Wi-Fi", false, vec![
            field("ssid", F::Text, "Casa-5G"),
            field("password", F::Password, "demo-wifi"),
            field("security", F::Text, "WPA3"),
        ]),
        item("account", "Kestrel Airlines", false, vec![
            field("username", F::Username, "frequent.flyer.2291"),
            field("password", F::Password, "demo-kestrel"),
            field("url", F::Url, "kestrel.example"),
        ]),
        item("api_key", "Orchard Market API", false, vec![
            field("service", F::Text, "Orchard Market"),
            field("api_key", F::Password, "demo-key-0000"),
            field("environment", F::Text, "staging"),
        ]),
        item("identity", "ID card scan (demo)", false, vec![
            field("name", F::Text, "Paolo Rossi"),
            field("front", F::Image, &demo_picture()),
        ]),
    ];
    v.items_mut().extend(items);
    v.save().unwrap();
    println!("demo vault written to {}", dir.display());
}
