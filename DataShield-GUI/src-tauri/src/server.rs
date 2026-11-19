//! The localhost API (`datashield_core::api`), hosted by the desktop app so
//! the browser extension and local agents work with the GUI alone.
//!
//! Same rules as the TUI (`DataShield-TUI/src/app.rs`, `sync_api_server`):
//!   * up while login assist or `/unlock` is on, or while an open vault has an
//!     index the user chose to expose; down otherwise;
//!   * the policy and the pairing token are pushed on every sync, read from
//!     `settings.toml` each time, so a switch turned off answers at once;
//!   * `agent.json` (port + admin token, owner-only) exists while the server
//!     is up and `api_token_file` is on, and only the file THIS app wrote is
//!     ever removed;
//!   * a busy port (the TUI already serving) is not an error: nothing starts,
//!     the status says "busy", and a later sync tries again.

use crate::prefs;
use datashield_core::api::{self, ApiEntry, ApiIndex, ApiPolicy, ApiServer, SaveRequest, WakeRequest};
use datashield_core::content_ext::VaultContentExt;
use datashield_core::model::{self, FieldType, Item, ItemField, SecretString};
use datashield_core::rag::{self, Embedder};
use datashield_core::vault::Vault;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// What the semantic engine can lend the server: the embedder (only when it
/// can really answer) and its model tag.
pub struct Engine {
    pub embedder: Option<Arc<dyn Embedder>>,
    pub tag: &'static str,
}

#[derive(Default)]
pub struct ApiHost {
    server: Mutex<Option<ApiServer>>,
    /// `agent.json` was written by this app (and so may be removed by it).
    agent_owned: AtomicBool,
    /// The last start failed: the port is taken (another DataShield).
    busy: AtomicBool,
}

/// "on" (this app serves), "busy" (the port is taken), "off".
pub fn status_word(host: &ApiHost) -> &'static str {
    if host.server().is_some() {
        "on"
    } else if host.busy.load(Ordering::Relaxed) {
        "busy"
    } else {
        "off"
    }
}

fn exposes_items(s: &prefs::Settings) -> bool {
    s.rag_items && s.api_expose_items
}

fn exposes_memo(s: &prefs::Settings) -> bool {
    s.rag_memo && s.api_expose_memo
}

/// The TUI's `Settings::api_server_wanted`.
pub fn wanted(s: &prefs::Settings, vault_open: bool) -> bool {
    (vault_open && (exposes_items(s) || exposes_memo(s))) || s.api_vault_unlock || s.login_assist
}

/// The TUI's `App::api_policy`: the session TTL is read through the
/// `api_vault_unlock` gate, never off the raw key.
pub fn policy(s: &prefs::Settings) -> ApiPolicy {
    let ttl = match s.api_session_ttl.as_str() {
        "5m" => Some(5 * 60),
        "15m" => Some(15 * 60),
        "1h" => Some(60 * 60),
        _ => None,
    };
    ApiPolicy {
        allow_unlock: s.api_vault_unlock,
        allow_reveal: s.api_reveal,
        allow_totp: s.api_totp,
        allow_login: s.login_assist,
        session_ttl: ttl.filter(|_| s.api_vault_unlock).map(Duration::from_secs),
        lang: api::Lang::from_code(&s.lang),
    }
}

/// The TUI's `App::build_api_index`: identifiers, labels, non-secret text and
/// vectors; secrets only behind their own switches.
pub fn build_index(s: &prefs::Settings, vault: Option<&Vault>, engine: &Engine) -> ApiIndex {
    let mut index = ApiIndex::default();
    let Some(vault) = vault else { return index };
    if exposes_memo(s) {
        index.memo = vault
            .content
            .memo_messages()
            .iter()
            .map(|m| ApiEntry {
                id: m.id.clone(),
                ts: Some(m.ts.clone()),
                label: None,
                category: None,
                caption: m.image.as_ref().and_then(|i| i.caption.clone()),
                text: rag::memo_embed_text(m),
                vec: m.vec.clone(),
            })
            .filter(|e| !e.text.is_empty())
            .collect();
    }
    if exposes_items(s) {
        let italian = s.lang == "it";
        let stored = vault.content.item_vectors();
        let fresh = stored.model == engine.tag;
        index.items = crate::semantic::item_texts(vault, italian)
            .into_iter()
            .map(|(id, text)| {
                let item = vault.items().iter().find(|i| i.id == id);
                ApiEntry {
                    label: item.map(|i| i.label.clone()),
                    category: item.map(|i| rag::category_name(italian, &i.category)),
                    vec: fresh.then(|| stored.items.get(&id).map(|(_, v)| v.clone())).flatten(),
                    id,
                    ts: None,
                    caption: None,
                    text,
                }
            })
            .collect();
    }
    index.embedder = engine.embedder.clone();
    if s.api_reveal {
        index.reveal = vault.items().iter().map(api::reveal_item).collect();
    }
    index.vault_open = true;
    if s.login_assist {
        index.logins = api::login_entries(vault.items());
    }
    if s.api_totp {
        index.totps = api::totp_entries(vault.items());
    }
    index
}

impl ApiHost {
    fn server(&self) -> MutexGuard<'_, Option<ApiServer>> {
        self.server.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Starts, stops or refreshes the server to match the settings and the
    /// open vault (`vaults_dir` is where `/unlock` looks and where
    /// `settings.toml`/`agent.json` live next to).
    pub fn sync(&self, vaults_dir: &Path, vault: Option<&Vault>, engine: &Engine) {
        let s = prefs::load(&prefs::settings_path(vaults_dir));
        if !wanted(&s, vault.is_some()) {
            self.busy.store(false, Ordering::Relaxed);
            self.stop(vaults_dir);
            return;
        }
        if self.server().as_ref().is_some_and(|srv| !srv.serves_port(s.api_port)) {
            self.stop(vaults_dir);
        }
        let index = build_index(&s, vault, engine);
        let policy = policy(&s);
        {
            let mut guard = self.server();
            match guard.as_ref() {
                Some(srv) => srv.refresh(index),
                None => match ApiServer::start(s.api_port, index, vaults_dir.to_path_buf(), policy) {
                    Ok(srv) => {
                        self.busy.store(false, Ordering::Relaxed);
                        *guard = Some(srv);
                    }
                    Err(_) => self.busy.store(true, Ordering::Relaxed),
                },
            }
            if let Some(srv) = guard.as_ref() {
                srv.set_policy(policy);
                let token = prefs::login_token(&prefs::settings_path(vaults_dir)).filter(|_| s.login_assist);
                srv.set_login_token(token.as_deref());
            }
        }
        self.sync_agent_file(vaults_dir, s.api_token_file);
    }

    fn sync_agent_file(&self, vaults_dir: &Path, token_file: bool) {
        let path = prefs::agent_path(vaults_dir);
        let guard = self.server();
        match guard.as_ref().filter(|_| token_file) {
            Some(srv) => {
                if api::write_agent_file(&path, srv.port(), srv.token().as_str()) {
                    self.agent_owned.store(true, Ordering::Relaxed);
                }
            }
            None => self.remove_agent_file(&path),
        }
    }

    fn remove_agent_file(&self, path: &Path) {
        if self.agent_owned.swap(false, Ordering::Relaxed) {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Stops the server (if this app runs one) and removes our `agent.json`.
    pub fn stop(&self, vaults_dir: &Path) {
        if let Some(srv) = self.server().take() {
            srv.stop();
        }
        self.remove_agent_file(&prefs::agent_path(vaults_dir));
    }

    /// Whether this app is serving, and on which port.
    #[cfg(test)]
    pub fn port(&self) -> Option<u16> {
        self.server().as_ref().map(|s| s.port())
    }

    /// Whether a sync should retry a start (the port was busy last time).
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    /// What the extension left since the last call: a wake and the saves.
    pub fn drain(&self) -> (Option<WakeRequest>, Vec<SaveRequest>) {
        let guard = self.server();
        match guard.as_ref() {
            Some(srv) => {
                srv.reap_sessions();
                (srv.take_wake(), srv.take_saves())
            }
            None => (None, Vec::new()),
        }
    }

    /// A one-use nonce the extension may claim for `item_id` (empty when
    /// nothing is serving).
    pub fn offer_login(&self, item_id: &str) -> Option<zeroize::Zeroizing<String>> {
        self.server().as_ref().map(|s| s.offer_login(item_id)).filter(|n| !n.is_empty())
    }
}

/// Keeps a login made in the browser (the TUI's `save_browser_login`): an
/// item that already logs in at that site with that username gets its
/// password replaced; otherwise a new `login` item named after the host.
/// Answers whether the vault changed. Rolled back if the save fails.
pub fn save_login(vault: &mut Vault, save: &SaveRequest) -> Result<bool, String> {
    let host = save.host.clone();
    let existing = vault.items().iter().position(|item| {
        model::item_website(item).is_some_and(|site| {
            api::domain_matches(&format!("https://{host}/"), &api::domain_of(site).unwrap_or_default())
        }) && model::item_user_index(item)
            .is_some_and(|i| item.fields[i].value.as_str().eq_ignore_ascii_case(&save.username))
            && model::item_password_index(item).is_some()
    });
    match existing {
        Some(idx) => {
            let item = &mut vault.items_mut()[idx];
            let pi = model::item_password_index(item).expect("checked above");
            if item.fields[pi].value.as_str() == save.password.as_str() {
                return Ok(false);
            }
            let prev = std::mem::replace(&mut item.fields[pi].value, SecretString::new(save.password.as_str()));
            let prev_modified = item.modified_at.replace(model::now_rfc3339());
            vault.content.bump_sync_counter("local");
            if vault.save().is_err() {
                let item = &mut vault.items_mut()[idx];
                item.fields[pi].value = prev;
                item.modified_at = prev_modified;
                return Err("save_failed".into());
            }
        }
        None => {
            let label = host.strip_prefix("www.").unwrap_or(&host).to_string();
            let mut item = Item::new("login", &label);
            let field = |key: &str, ftype: FieldType, value: &str, secret: bool| ItemField {
                key: key.to_string(),
                ftype,
                label: None,
                value: SecretString::new(value),
                secret,
                extra: serde_json::Map::new(),
            };
            if !save.username.is_empty() {
                let ftype = if save.username.contains('@') { FieldType::Email } else { FieldType::Username };
                let key = if ftype == FieldType::Email { "email" } else { "username" };
                item.fields.push(field(key, ftype, &save.username, false));
            }
            item.fields.push(field("password", FieldType::Password, save.password.as_str(), true));
            item.fields.push(field("url", FieldType::Url, &host, false));
            vault.items_mut().push(item);
            vault.content.bump_sync_counter("local");
            if vault.save().is_err() {
                vault.items_mut().pop();
                return Err("save_failed".into());
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_engine() -> Engine {
        Engine { embedder: None, tag: "" }
    }

    /// The GUI's own start path with a temp data dir: `/health` answers on the
    /// configured port, `agent.json` appears (owner-only) and goes on stop.
    #[test]
    fn the_desktop_app_serves_the_api_and_writes_agent_json() {
        let _guard = api::port_guard();
        let base = tempfile::tempdir().unwrap();
        let vaults = base.path().join("UsersVaultData");
        std::fs::create_dir_all(&vaults).unwrap();
        // a free port, picked by the OS and released
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        std::fs::write(
            prefs::settings_path(&vaults),
            format!("login_assist = true\napi_token_file = true\napi_port = {port}\nlogin_token = \"{}\"\n", "ab".repeat(32)),
        )
        .unwrap();
        let host = ApiHost::default();
        host.sync(&vaults, None, &no_engine());
        assert_eq!(host.port(), Some(port));
        assert_eq!(status_word(&host), "on");
        assert_eq!(api::probe(port, "GET", "/health", None, None).0, 200);
        let agent = prefs::agent_path(&vaults);
        assert!(agent.exists(), "agent.json written");
        assert_eq!(prefs::agent_port_from_file(&agent), Some(port));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&agent).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let st = prefs::agent_status(&vaults);
        assert!(st.file && st.listening && st.port == port, "the Settings row reads reachable");
        // the extension's pairing token is accepted, a wrong one is not
        let tok = "ab".repeat(32);
        assert_eq!(api::probe(port, "POST", "/login/info", Some(&tok), Some("{}")).0, 200);
        assert_eq!(api::probe(port, "POST", "/login/info", Some("nope"), Some("{}")).0, 401);
        // a wake with no vault open is queued for the app's drain
        assert_eq!(api::probe(port, "POST", "/login/wake", Some(&tok), Some("{\"origin\":\"https://github.com/login\"}")).0, 200);
        let (wake, saves) = host.drain();
        assert_eq!(wake.map(|w| w.host).as_deref(), Some("github.com"));
        assert!(saves.is_empty());

        // a second app on the same port: no crash, "busy", the first's file stays
        let other = ApiHost::default();
        other.sync(&vaults, None, &no_engine());
        assert_eq!(status_word(&other), "busy");
        other.stop(&vaults);
        assert!(agent.exists(), "the loser leaves the winner's agent.json alone");

        // login assist off: down, and the file goes with it
        std::fs::write(prefs::settings_path(&vaults), format!("api_port = {port}\n")).unwrap();
        host.sync(&vaults, None, &no_engine());
        assert_eq!(status_word(&host), "off");
        assert!(!agent.exists());
        assert!(api::wait_port_closed(port));
    }

    #[test]
    fn a_login_saved_from_the_browser_lands_once_and_updates_the_password() {
        use datashield_core::crypto::{Algorithm, KdfSpec, Pbkdf2Hash};
        let dir = tempfile::tempdir().unwrap();
        let kdf = KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(dir.path(), "T", "pw", Algorithm::Aes256Gcm, kdf, "default").unwrap();
        let save = |pw: &str| SaveRequest {
            host: "www.github.com".into(),
            username: "me@example.com".into(),
            password: zeroize::Zeroizing::new(pw.into()),
        };
        assert!(save_login(&mut v, &save("one")).unwrap());
        assert_eq!(v.items().len(), 1);
        assert_eq!(v.items()[0].label, "github.com");
        assert!(!save_login(&mut v, &save("one")).unwrap(), "same password: nothing written");
        assert!(save_login(&mut v, &save("two")).unwrap());
        assert_eq!(v.items().len(), 1, "updated, not duplicated");
        let pi = model::item_password_index(&v.items()[0]).unwrap();
        assert_eq!(v.items()[0].fields[pi].value.as_str(), "two");
    }
}
