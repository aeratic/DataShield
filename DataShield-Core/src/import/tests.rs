//! Every fixture here is synthetic: invented names, `example.com` sites and
//! placeholder secrets.

use super::*;
use std::io::Write;

const SEED: &str = "JBSWY3DPEHPK3PXP";

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in files {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn run(bytes: &[u8], name: &str, expect: Source) -> ImportBundle {
    assert_eq!(detect(bytes, name), Some(expect), "detect {name}");
    parse(expect, bytes, None).unwrap_or_else(|e| panic!("parse {name}: {e}"))
}

fn val<'a>(it: &'a Item, key: &str) -> &'a str {
    it.fields.iter().find(|f| f.key == key).map(|f| f.value.as_str()).unwrap_or("")
}

fn field<'a>(it: &'a Item, key: &str) -> &'a ItemField {
    it.fields.iter().find(|f| f.key == key).unwrap_or_else(|| panic!("no field {key} in {}", it.label))
}

fn keys(it: &Item) -> Vec<&str> {
    it.fields.iter().map(|f| f.key.as_str()).collect()
}

fn by_label<'a>(b: &'a ImportBundle, label: &str) -> &'a Item {
    b.items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no item {label}"))
}

#[test]
fn bitwarden_json_maps_every_type() {
    let json = format!(
        r#"{{"encrypted":false,"folders":[{{"id":"f1","name":"Work"}}],"items":[
        {{"id":"1","folderId":"f1","type":1,"name":"Mail","notes":"hello","favorite":true,
          "fields":[{{"name":"Recovery","value":"abc","type":1}},{{"name":"Linked","value":null,"type":3}}],
          "login":{{"uris":[{{"uri":"https://mail.example.com"}},{{"uri":"https://alt.example.com"}}],"username":"ada","password":"pw1","totp":"otpauth://totp/x?secret={SEED}&issuer=x"}},
          "creationDate":"2021-03-04T05:06:07.000Z","revisionDate":"2022-01-01T00:00:00Z"}},
        {{"id":"2","type":2,"name":"Memo","notes":"secret text","secureNote":{{"type":0}}}},
        {{"id":"3","type":3,"name":"Visa","card":{{"cardholderName":"Ada L","brand":"Visa","number":"4111111111111111","expMonth":"3","expYear":"2030","code":"123"}}}},
        {{"id":"4","type":4,"name":"Me","identity":{{"firstName":"Ada","lastName":"Lovelace","passportNumber":"X123","email":"ada@example.com"}}}},
        {{"id":"5","type":5,"name":"Box","sshKey":{{"privateKey":"-----BEGIN KEY-----","publicKey":"ssh-ed25519 AAA","keyFingerprint":"SHA256:x"}}}},
        {{"id":"6","type":1,"name":"Gone","deletedDate":"2023-01-01T00:00:00Z","login":{{"username":"x","password":"y"}}}}
    ]}}"#
    );
    let b = run(json.as_bytes(), "bitwarden_export.json", Source::BitwardenJson);
    assert_eq!(b.items.len(), 5);
    assert_eq!(b.skipped, 1, "the trashed item is left out");
    let m = by_label(&b, "Mail");
    assert_eq!(keys(m), ["username", "password", "totp", "url", "url_2", "recovery", "folder", "notes"]);
    assert!(field(m, "password").secret && field(m, "totp").secret && field(m, "recovery").secret);
    assert_eq!(val(m, "totp"), SEED);
    assert_eq!(val(m, "folder"), "Work");
    assert!(m.favorite);
    assert_eq!(m.created_at.as_deref(), Some("2021-03-04T05:06:07Z"));
    let n = by_label(&b, "Memo");
    assert_eq!((n.category.as_str(), val(n, "body")), ("note", "secret text"));
    let c = by_label(&b, "Visa");
    assert_eq!((c.category.as_str(), val(c, "expiry"), val(c, "cvv")), ("credit_card", "03/2030", "123"));
    assert!(field(c, "number").secret);
    let i = by_label(&b, "Me");
    assert_eq!((val(i, "full_name"), val(i, "document_number")), ("Ada Lovelace", "X123"));
    let s = by_label(&b, "Box");
    assert_eq!(s.category, "ssh_key");
    assert!(field(s, "private_key").secret);
}

#[test]
fn bitwarden_encrypted_json_is_refused() {
    let json = br#"{"encrypted":true,"passwordProtected":true,"salt":"x","data":"y"}"#;
    assert_eq!(detect(json, "x.json"), Some(Source::BitwardenJson));
    assert_eq!(parse(Source::BitwardenJson, json, None).err(), Some(ImportError::Encrypted));
}

#[test]
fn bitwarden_csv() {
    let csv = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
        Social,1,login,Forum,a note,\"PIN: 1234\nColour: blue\",0,https://forum.example.com,ada@example.com,pw,\n\
        ,,note,Diary,dear diary,,,,,,\n";
    let b = run(csv.as_bytes(), "bitwarden.csv", Source::BitwardenCsv);
    let f = by_label(&b, "Forum");
    assert_eq!(keys(f), ["email", "password", "url", "pin", "colour", "folder", "notes"]);
    assert!(f.favorite);
    assert_eq!(by_label(&b, "Diary").category, "note");
}

#[test]
fn onepassword_1pux() {
    let data = format!(
        r#"{{"accounts":[{{"attrs":{{"name":"Ada"}},"vaults":[{{"attrs":{{"name":"Private"}},"items":[
        {{"uuid":"a","favIndex":1,"createdAt":1600000000,"updatedAt":1600000100,"state":"active","categoryUuid":"001",
          "details":{{"loginFields":[{{"value":"ada","name":"username","fieldType":"T","designation":"username"}},{{"value":"pw","name":"password","fieldType":"P","designation":"password"}}],
            "notesPlain":"n1","sections":[{{"title":"2FA","fields":[{{"title":"one-time password","id":"TOTP_1","value":{{"totp":"otpauth://totp/a?secret={SEED}"}}}}]}}]}},
          "overview":{{"title":"Shop","url":"https://shop.example.com","urls":[{{"label":"","url":"https://shop.example.com"}}],"tags":["buy"]}}}},
        {{"uuid":"b","favIndex":0,"createdAt":1600000000,"updatedAt":1600000000,"state":"archived","categoryUuid":"002",
          "details":{{"sections":[{{"title":"","fields":[
            {{"title":"cardholder name","id":"cardholder","value":{{"string":"Ada L"}}}},
            {{"title":"number","id":"ccnum","value":{{"creditCardNumber":"4111111111111111"}}}},
            {{"title":"verification number","id":"cvv","value":{{"concealed":"123"}}}},
            {{"title":"expiry date","id":"expiry","value":{{"monthYear":203004}}}}]}}]}},
          "overview":{{"title":"Card"}}}},
        {{"uuid":"c","favIndex":0,"createdAt":0,"updatedAt":0,"state":"active","categoryUuid":"100",
          "details":{{"sections":[{{"title":"","fields":[{{"title":"license key","id":"reg_code","value":{{"string":"AAAA-BBBB"}}}}]}}]}},
          "overview":{{"title":"Editor"}}}}
    ]}}]}}]}}"#
    );
    let zip = zip_of(&[("export.attributes", "{}"), ("export.data", &data)]);
    let b = run(&zip, "Ada.1pux", Source::OnePasswordPux);
    assert_eq!(b.items.len(), 3);
    let s = by_label(&b, "Shop");
    assert_eq!(keys(s), ["username", "password", "totp", "url", "tags", "folder", "notes"]);
    assert!(s.favorite);
    assert_eq!(s.created_at.as_deref(), Some("2020-09-13T12:26:40Z"));
    let c = by_label(&b, "Card");
    assert_eq!((val(c, "expiry"), val(c, "number"), val(c, "cardholder")), ("04/2030", "4111111111111111", "Ada L"));
    assert!(b.warnings.iter().any(|w| w.contains("archived")));
    let e = by_label(&b, "Editor");
    assert_eq!(e.category, "software_licences");
    assert_eq!(b.categories, vec![NewCategory { id: "software_licences".into(), name: "Software licences".into(), icon: "bolt".into() }]);
}

#[test]
fn onepassword_csv() {
    let csv = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nBank,https://bank.example.com,ada,pw,,true,false,money,\n";
    let b = run(csv.as_bytes(), "1PasswordExport.csv", Source::OnePasswordCsv);
    assert!(b.items[0].favorite);
}

#[test]
fn lastpass_csv_with_typed_notes() {
    let csv = "url,username,password,totp,extra,name,grouping,fav\n\
        https://a.example.com,ada,pw,JBSWY3DPEHPK3PXP,remember,Alpha,Work,1\n\
        http://sn,,,,\"NoteType:Credit Card\nLanguage:en-US\nName on Card:Ada L\nType:Visa\nNumber:4111111111111111\nSecurity Code:123\nStart Date:,\nExpiration Date:March,2030\nNotes:line one\nline two\",My card,,0\n\
        http://sn,,,,\"NoteType:Wi-Fi Password\nSSID:Home\nPassword:wifipw\nAuthentication:WPA2\nNotes:\",Home wifi,,0\n\
        http://sn,,,,just text,Plain note,,0\n";
    let b = run(csv.as_bytes(), "lastpass_export.csv", Source::LastPassCsv);
    let a = by_label(&b, "Alpha");
    assert_eq!((val(a, "totp"), val(a, "folder"), val(a, "notes")), (SEED, "Work", "remember"));
    assert!(a.favorite);
    let c = by_label(&b, "My card");
    assert_eq!((c.category.as_str(), val(c, "expiry"), val(c, "notes")), ("credit_card", "03/2030", "line one\nline two"));
    let w = by_label(&b, "Home wifi");
    assert_eq!((w.category.as_str(), val(w, "ssid"), val(w, "security")), ("wifi", "Home", "WPA2"));
    assert_eq!(by_label(&b, "Plain note").category, "note");
}

#[test]
fn dashlane_zip_and_single_csv() {
    let creds = "username,username2,username3,title,password,note,url,category,otpUrl\nada,,,Shop,pw,,https://shop.example.com,Shopping,\n";
    let pay = "type,account_name,account_holder,cc_number,code,expiration_month,expiration_year,routing_number,account_number,country,issuing_bank\n\
        payment_card,Visa,Ada L,4111111111111111,123,7,2031,,,,Bank\nbank,Checking,Ada L,,,,,021000021,000123,US,Bank\n";
    let notes = "title,note\nIdeas,many\n";
    let zip = zip_of(&[("credentials.csv", creds), ("payments.csv", pay), ("securenotes.csv", notes)]);
    let b = run(&zip, "dashlane.zip", Source::DashlaneCsv);
    assert_eq!(b.items.len(), 4);
    assert_eq!(val(by_label(&b, "Visa"), "expiry"), "07/2031");
    assert_eq!(by_label(&b, "Checking").category, "bank_accounts");
    assert!(field(by_label(&b, "Checking"), "account_number").secret);
    let single = run(creds.as_bytes(), "credentials.csv", Source::DashlaneCsv);
    assert_eq!(single.items.len(), 1);
}

#[test]
fn keepass_xml_groups_times_and_recycle_bin() {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<KeePassFile><Meta><RecycleBinUUID>BIN=</RecycleBinUUID></Meta><Root><Group><UUID>ROOT=</UUID><Name>Database</Name>
<Entry><UUID>E1=</UUID><Times><CreationTime>2020-01-02T03:04:05Z</CreationTime><LastModificationTime>2021-01-02T03:04:05Z</LastModificationTime></Times>
<String><Key>Title</Key><Value>Router</Value></String><String><Key>UserName</Key><Value>admin</Value></String>
<String><Key>Password</Key><Value ProtectInMemory="True">pw</Value></String><String><Key>URL</Key><Value>http://192.168.1.1</Value></String>
<String><Key>otp</Key><Value>otpauth://totp/r?secret={SEED}&amp;period=60</Value></String>
<String><Key>Serial</Key><Value ProtectInMemory="True">S-1</Value></String><String><Key>Notes</Key><Value>in the hall</Value></String>
<History><Entry><String><Key>Title</Key><Value>Old</Value></String></Entry></History></Entry>
<Group><UUID>G2=</UUID><Name>Home</Name><Entry><String><Key>Title</Key><Value>Recipe</Value></String><String><Key>Notes</Key><Value>flour</Value></String></Entry></Group>
<Group><UUID>BIN=</UUID><Name>Recycle Bin</Name><Entry><String><Key>Title</Key><Value>Trash</Value></String></Entry></Group>
</Group></Root></KeePassFile>"#
    );
    let b = run(xml.as_bytes(), "export.xml", Source::KeePassXml);
    assert_eq!(b.items.len(), 2);
    assert_eq!(b.skipped, 1);
    let r = by_label(&b, "Router");
    assert_eq!(keys(r), ["username", "password", "totp", "url", "serial", "notes"]);
    assert!(field(r, "serial").secret);
    assert_eq!(r.modified_at.as_deref(), Some("2021-01-02T03:04:05Z"));
    assert!(b.warnings.iter().any(|w| w.contains("non-standard")));
    let n = by_label(&b, "Recipe");
    assert_eq!((n.category.as_str(), val(n, "folder")), ("note", "Home"));
}

#[test]
fn keepass_csv_both_flavours() {
    let xc = "\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\",\"Last Modified\",\"Created\"\n\
        \"Root/Web\",\"Site\",\"ada\",\"pw\",\"https://site.example.com\",\"\",\"\",\"0\",\"2022-05-06T07:08:09Z\",\"2021-05-06T07:08:09Z\"\n";
    let b = run(xc.as_bytes(), "keepassxc.csv", Source::KeePassCsv);
    assert_eq!(val(&b.items[0], "folder"), "Web");
    assert_eq!(b.items[0].created_at.as_deref(), Some("2021-05-06T07:08:09Z"));
    let kp = "\"Account\",\"Login Name\",\"Password\",\"Web Site\",\"Comments\"\n\"Site\",\"ada\",\"pw\",\"https://site.example.com\",\"c\"\n";
    let b = run(kp.as_bytes(), "keepass.csv", Source::KeePassCsv);
    assert_eq!(val(&b.items[0], "notes"), "c");
}

#[cfg(feature = "kdbx")]
#[test]
fn keepass_kdbx_needs_the_password() {
    use ::keepass::{Database, DatabaseKey};
    let mut db = Database::new();
    {
        let mut root = db.root_mut();
        let mut e = root.add_entry();
        e.set_unprotected("Title", "Vaulted");
        e.set_unprotected("UserName", "ada");
        e.set_protected("Password", "pw");
    }
    let mut bytes = Vec::new();
    db.save(&mut bytes, DatabaseKey::new().with_password("demo")).unwrap();
    assert_eq!(detect(&bytes, "db.kdbx"), Some(Source::KeePassKdbx));
    assert_eq!(parse(Source::KeePassKdbx, &bytes, None).err(), Some(ImportError::NeedsPassword));
    assert_eq!(parse(Source::KeePassKdbx, &bytes, Some(&SecretString::new("nope"))).err(), Some(ImportError::WrongPassword));
    let b = parse(Source::KeePassKdbx, &bytes, Some(&SecretString::new("demo"))).unwrap();
    assert_eq!((b.items[0].label.as_str(), val(&b.items[0], "password")), ("Vaulted", "pw"));
}

#[test]
fn browser_csvs() {
    let chrome = "name,url,username,password,note\nexample.com,https://example.com/login,ada,pw,\n";
    let b = run(chrome.as_bytes(), "Chrome Passwords.csv", Source::ChromeCsv);
    assert_eq!(b.items[0].label, "example.com");
    let apple = format!("Title,URL,Username,Password,Notes,OTPAuth\nShop (ada),https://shop.example.com,ada,pw,,otpauth://totp/s?secret={SEED}\n");
    let b = run(apple.as_bytes(), "Passwords.csv", Source::AppleCsv);
    assert_eq!(val(&b.items[0], "totp"), SEED);
    let ff = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\n\
        \"https://www.example.com\",\"ada\",\"pw\",,\"https://www.example.com\",\"{x}\",\"1600000000000\",\"1600000000000\",\"1600000100000\"\n";
    let b = run(ff.as_bytes(), "logins.csv", Source::FirefoxCsv);
    assert_eq!((b.items[0].label.as_str(), b.items[0].created_at.as_deref()), ("example.com", Some("2020-09-13T12:26:40Z")));
}

#[test]
fn nordpass_csv() {
    let csv = "name,url,additional_urls,username,password,note,cardholdername,cardnumber,cvc,pin,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type,custom_fields\n\
        Site,https://site.example.com,,ada,pw,,,,,,,,Web,,,,,,,,,password,\n\
        Card,,,,,,Ada L,4111111111111111,123,,12/30,,,,,,,,,,,credit_card,\n\
        Web,,,,,,,,,,,,,,,,,,,,,folder,\n";
    let b = run(csv.as_bytes(), "nordpass.csv", Source::NordPassCsv);
    assert_eq!(b.items.len(), 2);
    assert_eq!(b.skipped, 1);
    assert_eq!(val(by_label(&b, "Card"), "expiry"), "12/30");
}

#[test]
fn proton_json_zip_and_csv() {
    let data = format!(
        r#"{{"version":"1.0","userId":"u","encrypted":false,"vaults":{{"s1":{{"name":"Personal","items":[
        {{"itemId":"i1","state":1,"pinned":true,"createTime":1600000000,"modifyTime":1600000100,"data":{{"type":"login",
          "metadata":{{"name":"Shop","note":"n"}},"extraFields":[{{"fieldName":"Code","type":"hidden","data":{{"content":"42"}}}}],
          "content":{{"itemEmail":"ada@example.com","itemUsername":"","password":"pw","urls":["https://shop.example.com"],"totpUri":"otpauth://totp/s?secret={SEED}","passkeys":[]}}}}}},
        {{"itemId":"i2","state":2,"data":{{"type":"note","metadata":{{"name":"Trashed","note":"x"}},"content":{{}}}}}},
        {{"itemId":"i3","state":1,"data":{{"type":"wifi","metadata":{{"name":"Home","note":""}},"content":{{"ssid":"Home","password":"w","security":2}}}}}}
    ]}}}}}}"#
    );
    let zip = zip_of(&[("Proton Pass/data.json", &data)]);
    let b = run(&zip, "Proton Pass_export.zip", Source::ProtonJson);
    assert_eq!((b.items.len(), b.skipped), (2, 1));
    let s = by_label(&b, "Shop");
    assert!(s.favorite);
    assert_eq!(keys(s), ["email", "password", "totp", "url", "code", "folder", "notes"]);
    assert_eq!(val(by_label(&b, "Home"), "security"), "WPA2");
    let csv = "type,name,url,email,username,password,note,totp,createTime,modifyTime,vault\nlogin,Site,https://site.example.com,,ada,pw,,,1600000000,1600000000,Personal\n";
    let b = run(csv.as_bytes(), "Proton Pass_export.csv", Source::ProtonCsv);
    assert_eq!(val(&b.items[0], "folder"), "Personal");
}

#[test]
fn proton_pgp_is_refused() {
    let pgp = b"-----BEGIN PGP MESSAGE-----\nabc\n-----END PGP MESSAGE-----\n";
    assert_eq!(detect_for(pgp, "export.pgp", Some("protonpass")), Some(Source::ProtonJson));
    assert_eq!(parse(Source::ProtonJson, pgp, None).err(), Some(ImportError::Encrypted));
}

#[test]
fn keeper_csv_needs_the_hint_and_json_is_typed() {
    let csv = format!("Work,Server,root,pw,https://srv.example.com,a note,,TFC:Keeper,otpauth://totp/k?secret={SEED},Port,22\n");
    assert_eq!(detect_for(csv.as_bytes(), "export.csv", Some("keeper")), Some(Source::KeeperCsv));
    let b = parse(Source::KeeperCsv, csv.as_bytes(), None).unwrap();
    let s = &b.items[0];
    assert_eq!(keys(s), ["username", "password", "totp", "url", "port", "folder", "notes"]);
    let json = r#"{"shared_folders":[],"records":[
        {"uid":"r1","title":"Card","$type":"bankCard","custom_fields":{"$paymentCard":{"cardNumber":"4111111111111111","cardExpirationDate":"05/2029","cardSecurityCode":"321"},"$text:cardholderName":"Ada L"},"folders":[{"folder":"Money"}]},
        {"uid":"r2","title":"Site","login":"ada","password":"pw","login_url":"https://site.example.com","notes":"","custom_fields":{"$oneTimeCode":"otpauth://totp/x?secret=JBSWY3DPEHPK3PXP"}}]}"#;
    let b = run(json.as_bytes(), "keeper.json", Source::KeeperJson);
    let c = by_label(&b, "Card");
    assert_eq!((c.category.as_str(), val(c, "expiry"), val(c, "cardholder"), val(c, "folder")), ("credit_card", "05/2029", "Ada L", "Money"));
    assert_eq!(val(by_label(&b, "Site"), "totp"), SEED);
}

#[test]
fn enpass_json_and_csv() {
    let json = r#"{"folders":[{"uuid":"f","title":"Fun"}],"items":[
        {"uuid":"1","title":"Game","category":"login","template_type":"login.default","favorite":1,"createdAt":1600000000,"updated_at":1600000100,"note":"gg","folders":["f"],"trashed":0,
         "fields":[{"label":"Username","type":"username","value":"ada","sensitive":0},{"label":"Password","type":"password","value":"pw","sensitive":1},
                   {"label":"Security","type":"section","value":""},{"label":"Old","type":"text","value":"x","deleted":1},{"label":"PIN","type":"pin","value":"0042","sensitive":1}]},
        {"uuid":"2","title":"Car","category":"misc","template_type":"misc.vehicle","fields":[{"label":"Plate","type":"text","value":"AB123"}]}]}"#;
    let b = run(json.as_bytes(), "enpass.json", Source::EnpassJson);
    let g = by_label(&b, "Game");
    assert_eq!(keys(g), ["username", "password", "pin", "folder", "notes"]);
    assert!(g.favorite && field(g, "pin").secret);
    assert_eq!(val(g, "pin"), "0042", "leading zeros survive");
    assert_eq!(by_label(&b, "Car").category, "other");
    let csv = "\"Title\",\"Field\",\"Value\",\"Field\",\"Value\",\"Note\"\n\"Site\",\"Username\",\"ada\",\"Password\",\"pw\",\"n\"\n";
    let b = run(csv.as_bytes(), "enpass.csv", Source::EnpassCsv);
    assert_eq!((val(&b.items[0], "username"), val(&b.items[0], "notes")), ("ada", "n"));
}

#[test]
fn roboform_csv() {
    let csv = "Name,Url,MatchUrl,Login,Pwd,Note,Folder,RfFieldsV2\n\
        Site,https://site.example.com,https://site.example.com,ada,pw,,/Web,\"TOTP KEY$,,txt,JBSWY3DPEHPK3PXP\"\n\
        Safe note,,,,,the text,/,\n";
    let b = run(csv.as_bytes(), "RoboForm Export.csv", Source::RoboFormCsv);
    let s = by_label(&b, "Site");
    assert_eq!((val(s, "totp"), val(s, "folder")), (SEED, "Web"));
    assert_eq!(by_label(&b, "Safe note").category, "note");
}

#[test]
fn unknown_files_are_not_guessed() {
    assert_eq!(detect(b"a,b,c\n1,2,3\n", "x.csv"), None);
    assert_eq!(detect(b"{\"hello\":1}", "x.json"), None);
    assert_eq!(detect(b"\x89PNG....", "x.png"), None);
}

#[test]
fn self_dupes_dropped_vault_dupes_reported_and_apply_merges() {
    let csv = "name,url,username,password,note\nShop,https://shop.example.com,ada,pw,\nShop,https://shop.example.com,ada,pw,\nOther,https://o.example.com,bob,pw2,\n";
    let b = run(csv.as_bytes(), "c.csv", Source::ChromeCsv);
    assert_eq!((b.items.len(), b.skipped), (2, 1));
    let mut content = VaultContent::default();
    let mut existing = Item::new("login", "shop");
    existing.fields.push(ItemField { key: "username".into(), ftype: FieldType::Username, label: None, value: SecretString::new("ADA"), secret: false, extra: Default::default() });
    existing.fields.push(ItemField { key: "url".into(), ftype: FieldType::Url, label: None, value: SecretString::new("https://www.shop.example.com/x"), secret: false, extra: Default::default() });
    content.items.push(existing);
    let dup = duplicates(&b, &content.items);
    assert_eq!(dup, vec![0]);
    let mut seen = Vec::new();
    let r = apply(b, &mut content, &dup, "x_icon", |d, t| seen.push((d, t)));
    assert_eq!(r, ApplyReport { imported: 1, skipped: 2, categories_created: 0 });
    assert_eq!(content.items.len(), 2);
    assert_eq!(seen.last(), Some(&(2, 2)));
}

#[test]
fn apply_reuses_a_custom_category_of_the_same_name() {
    let mut b = ImportBundle::new(Source::LastPassCsv);
    let id = b.category("Bank accounts", "briefcase");
    let mut it = ItemB::new(&id, "Checking");
    it.custom("Account number", "1", true);
    b.push(it);
    let mut content = VaultContent::default();
    content.categories.push(model::CategoryDef { id: "banks".into(), name: "bank accounts".into(), fields: vec![], created_at: None, extra: Default::default() });
    let r = apply(b, &mut content, &[], "x_icon", |_, _| {});
    assert_eq!(r.categories_created, 0);
    assert_eq!(content.items[0].category, "banks");
}
