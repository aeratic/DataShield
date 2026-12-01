//! KeePass: the KeePass 2 XML export, the CSV of KeePass 2 and KeePassXC,
//! and (with the `kdbx` feature) the `.kdbx` database itself.

use super::{from_iso, from_unix, malformed, table, text, ImportBundle, ImportError, ItemB};
use crate::model::SecretString;
use zeroize::Zeroize;

/// One entry, whatever it was read from.
struct Entry {
    fields: Vec<(String, String, bool)>,
    folder: String,
    tags: String,
    created: Option<String>,
    modified: Option<String>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        for (_, v, _) in &mut self.fields {
            v.zeroize();
        }
    }
}

fn push(e: &Entry, b: &mut ImportBundle) {
    let get = |k: &str| e.fields.iter().find(|(key, _, _)| key == k).map(|(_, v, _)| v.as_str()).unwrap_or("");
    let (user, pass, url) = (get("UserName"), get("Password"), get("URL"));
    let is_note = user.is_empty() && pass.is_empty() && url.is_empty();
    let mut it = ItemB::new(if is_note { "note" } else { "login" }, get("Title"));
    it.username(user).password(pass);
    let otp = get("otp");
    if !otp.is_empty() {
        it.totp(otp);
    } else if !get("TimeOtp-Secret-Base32").is_empty() {
        it.totp(get("TimeOtp-Secret-Base32"));
    } else if !get("TOTP Seed").is_empty() {
        it.totp(get("TOTP Seed"));
    } else if !get("TimeOtp-Secret").is_empty() || !get("TimeOtp-Secret-Hex").is_empty() {
        b.warn("Some KeePass one-time codes use a hex or plain-text secret and were kept as hidden fields.");
    }
    it.url(url);
    for (k, v, protected) in &e.fields {
        if matches!(k.as_str(), "Title" | "UserName" | "Password" | "URL" | "Notes" | "otp" | "TOTP Seed" | "TOTP Settings")
            || k.starts_with("TimeOtp-Length")
            || k.starts_with("TimeOtp-Period")
            || k.starts_with("TimeOtp-Algorithm")
            || k == "TimeOtp-Secret-Base32"
            || k.starts_with("KP2A_URL")
            || k.starts_with("KPEX_")
        {
            if k.starts_with("KP2A_URL") {
                it.url(v);
            }
            continue;
        }
        it.custom(k, v, *protected || k.starts_with("TimeOtp-Secret"));
    }
    it.custom("Tags", &e.tags, false)
        .folder(&e.folder)
        .notes(get("Notes"))
        .created(e.created.clone())
        .modified(e.modified.clone());
    b.push(it);
}

// ------------------------------------------------------------ XML

/// A `<Times>` value: ISO in an XML export, base64 seconds since year 1 inside
/// a KDBX 4.
fn xml_time(s: &str) -> Option<String> {
    from_iso(s).or_else(|| {
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()?;
        let secs = i64::from_le_bytes(raw.get(..8)?.try_into().ok()?);
        from_unix(secs - 62_135_596_800)
    })
}

pub(super) fn xml(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = text(bytes);
    let doc = roxmltree::Document::parse(&t.0).map_err(malformed)?;
    let root = doc.root_element();
    let recycle = root
        .descendants()
        .find(|n| n.has_tag_name("RecycleBinUUID"))
        .and_then(|n| n.text())
        .unwrap_or("")
        .to_string();
    let top = root.children().find(|n| n.has_tag_name("Root")).ok_or_else(|| malformed("no Root"))?;
    for g in top.children().filter(|n| n.has_tag_name("Group")) {
        xml_group(g, "", true, &recycle, b);
    }
    Ok(())
}

fn child_text<'a>(n: roxmltree::Node<'a, 'a>, tag: &str) -> &'a str {
    n.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).unwrap_or("")
}

fn xml_group(g: roxmltree::Node, path: &str, top: bool, recycle: &str, b: &mut ImportBundle) {
    let name = child_text(g, "Name");
    if !recycle.is_empty() && child_text(g, "UUID") == recycle {
        b.skipped += g.descendants().filter(|n| n.has_tag_name("Entry") && !n.ancestors().any(|a| a.has_tag_name("History"))).count();
        return;
    }
    // the root group's name is the database's: it is not a folder
    let here = if top { String::new() } else if path.is_empty() { name.to_string() } else { format!("{path}/{name}") };
    for c in g.children() {
        if c.has_tag_name("Entry") {
            let times = c.children().find(|n| n.has_tag_name("Times"));
            let mut e = Entry {
                fields: Vec::new(),
                folder: here.clone(),
                tags: child_text(c, "Tags").replace(';', ", "),
                created: times.and_then(|t| xml_time(child_text(t, "CreationTime"))),
                modified: times.and_then(|t| xml_time(child_text(t, "LastModificationTime"))),
            };
            for s in c.children().filter(|n| n.has_tag_name("String")) {
                let key = child_text(s, "Key").to_string();
                let v = s.children().find(|n| n.has_tag_name("Value"));
                let value = v.and_then(|v| v.text()).unwrap_or("").to_string();
                let protected = v.map(|v| v.attribute("ProtectInMemory") == Some("True") || v.attribute("Protected") == Some("True")).unwrap_or(false);
                e.fields.push((key, value, protected));
            }
            if c.children().any(|n| n.has_tag_name("Binary")) {
                b.warn("Attachments are not imported.");
            }
            push(&e, b);
        } else if c.has_tag_name("Group") {
            xml_group(c, &here, false, recycle, b);
        }
    }
}

// ------------------------------------------------------------ CSV

/// KeePassXC: `Group,Title,Username,Password,URL,Notes,TOTP,Icon,Last
/// Modified,Created`; KeePass 2: `Account,Login Name,Password,Web Site,Comments`.
pub(super) fn csv(bytes: &[u8], b: &mut ImportBundle) -> Result<(), ImportError> {
    let t = table::read(bytes, true)?;
    for row in &t.rows {
        let g = |c: &str| t.get(row, c);
        let pick = |a: &str, z: &str| if g(a).is_empty() { g(z).to_string() } else { g(a).to_string() };
        let group = g("group");
        let folder = group.strip_prefix("Root/").or_else(|| (group == "Root").then_some("")).unwrap_or(group).to_string();
        let e = Entry {
            fields: vec![
                ("Title".into(), pick("title", "account"), false),
                ("UserName".into(), pick("username", "login name"), false),
                ("Password".into(), g("password").to_string(), true),
                ("URL".into(), pick("url", "web site"), false),
                ("Notes".into(), pick("notes", "comments"), false),
                ("otp".into(), g("totp").to_string(), true),
            ],
            folder,
            tags: String::new(),
            created: from_iso(g("created")),
            modified: from_iso(g("last modified")),
        };
        push(&e, b);
    }
    Ok(())
}

// ------------------------------------------------------------ KDBX

#[cfg(feature = "kdbx")]
pub(super) fn kdbx(bytes: &[u8], password: Option<&SecretString>, b: &mut ImportBundle) -> Result<(), ImportError> {
    use keepass::{error::DatabaseOpenError, Database, DatabaseKey};
    let pw = password.map(|p| p.as_str()).filter(|p| !p.is_empty()).ok_or(ImportError::NeedsPassword)?;
    let key = DatabaseKey::new().with_password(pw);
    let db = Database::open(&mut std::io::Cursor::new(bytes), key).map_err(|e| match e {
        DatabaseOpenError::Key(_) => ImportError::WrongPassword,
        e => malformed(e),
    })?;
    let recycle = db.meta.recyclebin_uuid.map(keepass::db::GroupId::from);
    fn walk(g: keepass::db::GroupRef<'_>, path: &str, top: bool, recycle: Option<keepass::db::GroupId>, b: &mut ImportBundle) {
        if Some(g.id()) == recycle {
            b.skipped += g.entries().count();
            return;
        }
        let here = if top { String::new() } else if path.is_empty() { g.name.clone() } else { format!("{path}/{}", g.name) };
        for e in g.entries() {
            let ts = |t: Option<chrono::NaiveDateTime>| t.and_then(|t| from_unix(t.and_utc().timestamp()));
            let mut entry = Entry {
                fields: Vec::new(),
                folder: here.clone(),
                tags: e.tags.join(", "),
                created: ts(e.times.creation),
                modified: ts(e.times.last_modification),
            };
            for (k, v) in &e.fields {
                entry.fields.push((k.clone(), v.get().clone(), v.is_protected()));
            }
            push(&entry, b);
        }
        for c in g.groups() {
            walk(c, &here, false, recycle, b);
        }
    }
    walk(db.root(), "", true, recycle, b);
    Ok(())
}

#[cfg(not(feature = "kdbx"))]
pub(super) fn kdbx(_: &[u8], _: Option<&SecretString>, _: &mut ImportBundle) -> Result<(), ImportError> {
    Err(ImportError::Unsupported)
}
