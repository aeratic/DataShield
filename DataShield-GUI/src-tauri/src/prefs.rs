//! Preferences, in two files next to the vaults directory:
//!
//!   * `settings.toml`: the TUI's own file (`DataShield-TUI/src/settings.rs`).
//!     The GUI reads and writes it as a raw TOML table, touching only the keys
//!     it edits, so every key it does not know (shortcut overrides, backdrop,
//!     anything a newer TUI adds) survives a save. Values are validated against
//!     the TUI's spelling before they are written, so the TUI's typed parser
//!     never meets something it would reject (a rejected file would reset ALL
//!     of the user's TUI preferences to their defaults).
//!   * `gui.toml`: what only the desktop app has (interface mode, light/dark
//!     theme, the "follow the system" language). A separate file, so the TUI's
//!     parser never sees it.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

const SETTINGS_HEADER: &str = "# DataShield TUI — user preferences (edit freely, or use the `settings` page).\n";
const GUI_HEADER: &str = "# DataShield desktop app — interface preferences.\n";

/// The base data directory (parent of `UsersVaultData`).
pub fn base_dir(vaults_dir: &Path) -> PathBuf {
    vaults_dir.parent().unwrap_or(vaults_dir).to_path_buf()
}

pub fn settings_path(vaults_dir: &Path) -> PathBuf {
    base_dir(vaults_dir).join("settings.toml")
}

pub fn gui_path(vaults_dir: &Path) -> PathBuf {
    base_dir(vaults_dir).join("gui.toml")
}

pub fn agent_path(vaults_dir: &Path) -> PathBuf {
    base_dir(vaults_dir).join("agent.json")
}

pub fn models_dir(vaults_dir: &Path) -> PathBuf {
    base_dir(vaults_dir).join("models")
}

fn read_table(path: &Path) -> Table {
    fs::read_to_string(path).ok().and_then(|s| s.parse::<Table>().ok()).unwrap_or_default()
}

fn write_table(path: &Path, header: &str, table: &Table) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let body = toml::to_string_pretty(table).map_err(|e| e.to_string())?;
    // temp + rename: a reader (the TUI) never sees half a file
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, format!("{header}{body}")).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

// ------------------------------------------------------------ settings.toml

/// The TUI settings the GUI shows, with the TUI's defaults.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub lang: String,
    pub autolock: String,
    pub confirm_exit: bool,
    pub reduce_motion: bool,
    pub favicons: bool,
    pub login_assist: bool,
    /// Whether a pairing token exists (the value itself never goes to the webview).
    pub login_token_set: bool,
    pub api_vault_unlock: bool,
    pub api_expose_items: bool,
    pub api_expose_memo: bool,
    pub api_reveal: bool,
    pub api_totp: bool,
    pub api_port: u16,
    pub api_session_ttl: String,
    pub api_token_file: bool,
    pub rag_items: bool,
    pub rag_memo: bool,
}

fn s(t: &Table, k: &str, d: &str) -> String {
    t.get(k).and_then(Value::as_str).unwrap_or(d).to_string()
}
fn b(t: &Table, k: &str, d: bool) -> bool {
    t.get(k).and_then(Value::as_bool).unwrap_or(d)
}

pub fn load(path: &Path) -> Settings {
    let t = read_table(path);
    Settings {
        lang: s(&t, "lang", "en"),
        autolock: s(&t, "autolock", "5m"),
        confirm_exit: b(&t, "confirm_exit", false),
        reduce_motion: b(&t, "reduce_motion", false),
        favicons: b(&t, "favicons", true),
        login_assist: b(&t, "login_assist", false),
        login_token_set: !s(&t, "login_token", "").is_empty(),
        api_vault_unlock: b(&t, "api_vault_unlock", false),
        api_expose_items: b(&t, "api_expose_items", false),
        api_expose_memo: b(&t, "api_expose_memo", false),
        api_reveal: b(&t, "api_reveal", false),
        api_totp: b(&t, "api_totp", false),
        api_port: t
            .get("api_port")
            .and_then(Value::as_integer)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(7737),
        api_session_ttl: s(&t, "api_session_ttl", "15m"),
        api_token_file: b(&t, "api_token_file", false),
        rag_items: b(&t, "rag_items", false),
        rag_memo: b(&t, "rag_memo", false),
    }
}

const BOOLS: &[&str] = &[
    "confirm_exit", "reduce_motion", "favicons", "login_assist", "api_vault_unlock", "api_expose_items",
    "api_expose_memo", "api_reveal", "api_totp", "api_token_file", "rag_items", "rag_memo",
];

/// The value the TUI would accept for `key`, or an error code.
fn validate(key: &str, v: &serde_json::Value) -> Result<Value, String> {
    let bad = || "invalid_setting".to_string();
    if BOOLS.contains(&key) {
        return v.as_bool().map(Value::Boolean).ok_or_else(bad);
    }
    let one_of = |opts: &[&str]| {
        v.as_str().filter(|x| opts.contains(x)).map(|x| Value::String(x.into())).ok_or_else(bad)
    };
    match key {
        "lang" => one_of(&["en", "it"]),
        "autolock" => one_of(&["off", "1m", "5m", "15m"]),
        "api_session_ttl" => one_of(&["5m", "15m", "1h", "off"]),
        "api_port" => v
            .as_u64()
            .filter(|p| (1024..=65535).contains(p))
            .map(|p| Value::Integer(p as i64))
            .ok_or_else(bad),
        _ => Err("unknown_setting".into()),
    }
}

/// Sets one key, preserving everything else in the file. Turning login
/// assist on mints the pairing token if there is none (the TUI does the same).
pub fn set(path: &Path, key: &str, v: &serde_json::Value) -> Result<Settings, String> {
    let value = validate(key, v)?;
    let mut t = read_table(path);
    if key == "login_assist" && value.as_bool() == Some(true) && s(&t, "login_token", "").is_empty() {
        t.insert("login_token".into(), Value::String(new_token()?));
    }
    t.insert(key.into(), value);
    write_table(path, SETTINGS_HEADER, &t)?;
    Ok(load(path))
}

/// A fresh extension pairing token (the old one stops working).
pub fn regenerate_login_token(path: &Path) -> Result<Settings, String> {
    let mut t = read_table(path);
    t.insert("login_token".into(), Value::String(new_token()?));
    write_table(path, SETTINGS_HEADER, &t)?;
    Ok(load(path))
}

/// The pairing token, for the clipboard only.
pub fn login_token(path: &Path) -> Option<String> {
    let t = read_table(path);
    let tok = s(&t, "login_token", "");
    (!tok.is_empty()).then_some(tok)
}

/// 32 random bytes as hex, like the TUI's `api::new_token`.
fn new_token() -> Result<String, String> {
    let bytes = zeroize::Zeroizing::new(datashield_core::crypto::random_bytes(32));
    if bytes.len() != 32 {
        return Err("no_random".into());
    }
    Ok(bytes.iter().map(|x| format!("{x:02x}")).collect())
}

/// Idle auto-lock in seconds for the GUI, from the TUI's `autolock` (None = off).
pub fn autolock_secs(path: &Path) -> Option<u64> {
    match load(path).autolock.as_str() {
        "off" => None,
        "1m" => Some(60),
        "15m" => Some(15 * 60),
        _ => Some(5 * 60),
    }
}

// ------------------------------------------------------------------ gui.toml

#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GuiPrefs {
    /// user | developer
    pub mode: String,
    /// system | light | dark
    pub theme: String,
    /// auto | it | en
    pub language: String,
}

pub fn gui_load(path: &Path) -> GuiPrefs {
    let t = read_table(path);
    let pick = |k: &str, opts: &[&str]| {
        t.get(k).and_then(Value::as_str).filter(|v| opts.contains(v)).unwrap_or(opts[0]).to_string()
    };
    GuiPrefs {
        mode: pick("mode", &["user", "developer"]),
        theme: pick("theme", &["system", "light", "dark"]),
        language: pick("language", &["auto", "it", "en"]),
    }
}

pub fn gui_set(path: &Path, key: &str, value: &str) -> Result<GuiPrefs, String> {
    let opts: &[&str] = match key {
        "mode" => &["user", "developer"],
        "theme" => &["system", "light", "dark"],
        "language" => &["auto", "it", "en"],
        _ => return Err("unknown_setting".into()),
    };
    if !opts.contains(&value) {
        return Err("invalid_setting".into());
    }
    let mut t = read_table(path);
    t.insert(key.into(), Value::String(value.into()));
    write_table(path, GUI_HEADER, &t)?;
    Ok(gui_load(path))
}

// ------------------------------------------------------------- agent status

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    /// `agent.json` exists (the TUI writes it while its server is up and the
    /// token-file setting is on).
    pub file: bool,
    /// Port from `agent.json`, else the configured `api_port`.
    pub port: u16,
    /// Something accepts connections on 127.0.0.1:port.
    pub listening: bool,
}

pub fn agent_port_from_file(path: &Path) -> Option<u16> {
    let text = zeroize::Zeroizing::new(fs::read_to_string(path).ok()?);
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("port")?.as_u64().and_then(|p| u16::try_from(p).ok())
}

/// The admin token from `agent.json`, for the clipboard only.
pub fn agent_token(path: &Path) -> Option<zeroize::Zeroizing<String>> {
    let text = zeroize::Zeroizing::new(fs::read_to_string(path).ok()?);
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("token")?.as_str().filter(|t| !t.is_empty()).map(|t| zeroize::Zeroizing::new(t.to_string()))
}

pub fn agent_status(vaults_dir: &Path) -> AgentStatus {
    let file_port = agent_port_from_file(&agent_path(vaults_dir));
    let port = file_port.unwrap_or_else(|| load(&settings_path(vaults_dir)).api_port);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listening = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(150)).is_ok();
    AgentStatus { file: file_port.is_some(), port, listening }
}

/// The TUI's check (`rag::is_model_present`): every file fastembed needs is in
/// some snapshot of `models--intfloat--multilingual-e5-small`.
pub fn model_present(models: &Path) -> bool {
    let repo = models.join("models--intfloat--multilingual-e5-small");
    let Ok(snaps) = fs::read_dir(repo.join("snapshots")) else { return false };
    const NEEDED: [&str; 5] =
        ["onnx/model.onnx", "tokenizer.json", "config.json", "special_tokens_map.json", "tokenizer_config.json"];
    snaps.flatten().any(|e| NEEDED.iter().all(|f| e.path().join(f).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TUI_FILE: &str = r#"# DataShield TUI — user preferences
lang = "it"
theme = "brass"
backdrop = "auto"
show_logo = false
some_future_key = 42
api_port = 7738

[shortcut_overrides]
add_item = "off"
delete_item = "x"
"#;

    #[test]
    fn settings_round_trip_keeps_unknown_keys_and_tables() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        fs::write(&p, TUI_FILE).unwrap();
        let s0 = load(&p);
        assert_eq!(s0.lang, "it");
        assert_eq!(s0.api_port, 7738);
        assert!(s0.favicons, "missing key -> TUI default");

        let s1 = set(&p, "favicons", &json!(false)).unwrap();
        assert!(!s1.favicons);
        set(&p, "autolock", &json!("15m")).unwrap();
        set(&p, "api_port", &json!(17737)).unwrap();

        let t: Table = fs::read_to_string(&p).unwrap().parse().unwrap();
        assert_eq!(t["theme"].as_str(), Some("brass"));
        assert_eq!(t["backdrop"].as_str(), Some("auto"));
        assert_eq!(t["show_logo"].as_bool(), Some(false));
        assert_eq!(t["some_future_key"].as_integer(), Some(42));
        assert_eq!(t["shortcut_overrides"]["delete_item"].as_str(), Some("x"));
        assert_eq!(t["autolock"].as_str(), Some("15m"));
        assert_eq!(t["api_port"].as_integer(), Some(17737));
        assert_eq!(autolock_secs(&p), Some(15 * 60));
    }

    #[test]
    fn settings_refuse_what_the_tui_would_reject() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        assert!(set(&p, "autolock", &json!("10m")).is_err());
        assert!(set(&p, "lang", &json!("fr")).is_err());
        assert!(set(&p, "favicons", &json!("yes")).is_err());
        assert!(set(&p, "login_token", &json!("abc")).is_err(), "not settable from the webview");
        assert!(set(&p, "api_port", &json!(80)).is_err());
        assert!(!p.exists(), "nothing written on a refusal");
    }

    #[test]
    fn login_assist_mints_a_token_once_and_regenerates() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        let s = set(&p, "login_assist", &json!(true)).unwrap();
        assert!(s.login_assist && s.login_token_set);
        let first = login_token(&p).unwrap();
        assert_eq!(first.len(), 64);
        set(&p, "login_assist", &json!(false)).unwrap();
        set(&p, "login_assist", &json!(true)).unwrap();
        assert_eq!(login_token(&p).unwrap(), first, "kept");
        regenerate_login_token(&p).unwrap();
        assert_ne!(login_token(&p).unwrap(), first);
    }

    #[test]
    fn gui_toml_defaults_round_trip_and_validation() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("gui.toml");
        assert_eq!(gui_load(&p), GuiPrefs { mode: "user".into(), theme: "system".into(), language: "auto".into() });
        gui_set(&p, "mode", "developer").unwrap();
        let g = gui_set(&p, "theme", "dark").unwrap();
        assert_eq!(g.mode, "developer");
        assert_eq!(g.theme, "dark");
        assert!(gui_set(&p, "theme", "neon").is_err());
        assert!(gui_set(&p, "nope", "x").is_err());
        // garbage falls back to defaults
        fs::write(&p, "mode = 3\ntheme = [").unwrap();
        assert_eq!(gui_load(&p).mode, "user");
    }

    #[test]
    fn agent_file_port_is_read_without_exposing_the_token() {
        let d = tempfile::tempdir().unwrap();
        let vaults = d.path().join("UsersVaultData");
        fs::create_dir_all(&vaults).unwrap();
        assert!(!agent_status(&vaults).file);
        fs::write(agent_path(&vaults), r#"{"port":7739,"token":"secret"}"#).unwrap();
        let st = agent_status(&vaults);
        assert!(st.file);
        assert_eq!(st.port, 7739);
        assert!(!serde_json::to_string(&st).unwrap().contains("secret"));
        assert_eq!(agent_token(&agent_path(&vaults)).unwrap().as_str(), "secret");
    }
}
