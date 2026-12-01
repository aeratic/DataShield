//! DataShield GUI: the Tauri shell around `datashield-core`.
//!
//! Security shape:
//!   * the unlocked [`Vault`] lives HERE, in a `Mutex<Option<Vault>>`; the
//!     webview never holds it, nor the master password after `unlock` returns;
//!   * list/detail payloads carry non-secret values only (see [`view`]); a
//!     secret crosses to the webview only through `reveal_field`, and to the
//!     clipboard only through `copy_field`;
//!   * locking (button, idle timer, quit) drops the vault, whose derived key
//!     is zeroized by the core types, and wipes the clipboard if it still
//!     holds our copy.

mod clip;
mod deeplink;
mod edit;
mod favicon;
mod fresh;
mod importing;
mod memo;
mod pairing;
mod paths;
mod picture;
mod prefs;
mod recent;
mod semantic;
mod server;
mod syncing;
mod view;

use datashield_core::model::{self, SecretString};
use datashield_core::vault::{self, UnlockError, Vault};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use zeroize::{Zeroize, Zeroizing};

/// Idle time before the vault locks by itself.
/// Idle time before the vault locks by itself: the TUI's `autolock` setting
/// (off / 1 / 5 / 15 min), re-read when the settings page changes it.
const IDLE_LOCK_DEFAULT: u64 = 5 * 60;

/// Emitted to the webview when the vault was locked from the Rust side.
const EVT_LOCKED: &str = "vault-locked";
/// Emitted when the window is asked to close and confirm-on-exit is on.
const EVT_CONFIRM_EXIT: &str = "confirm-exit";

struct AppState {
    vaults_dir: Result<PathBuf, String>,
    vault: Mutex<Option<Vault>>,
    clip: Arc<clip::ClipGuard>,
    last_activity: Mutex<Instant>,
    favicons: Option<Arc<favicon::Favicons>>,
    /// Seconds of idle before auto-lock; 0 = never.
    idle_lock: std::sync::atomic::AtomicU64,
    /// The user confirmed quitting (confirm-on-exit).
    quit_ok: std::sync::atomic::AtomicBool,
    /// Pictures picked for the editor, by one-use token (never sent as bytes).
    staged: Mutex<std::collections::HashMap<String, edit::StagedImage>>,
    /// The export picked in Settings › Import from, and the product the user
    /// chose (it breaks ties between formats with no signature of their own).
    picked_import: Mutex<Option<(PathBuf, String)>>,
    /// The vault file picked on the Access screen, waiting for its password.
    picked_vault: Mutex<Option<PathBuf>>,
    /// Semantic search: the shared model, its download, the index passes.
    semantic: semantic::Semantic,
    /// A sync round is out (an index pass then leaves the vault alone).
    syncing: std::sync::atomic::AtomicBool,
    /// The vault file's mtime when we last read or adopted it (see [`fresh`]).
    disk_seen: Mutex<Option<std::time::SystemTime>>,
    /// The localhost API the browser extension and local agents talk to.
    api: server::ApiHost,
    /// The last login request (host, when) for a webview that was not
    /// listening yet: the app started from a `datashield://login` link.
    pending_wake: Mutex<Option<(String, Instant)>>,
}

impl AppState {
    fn vault(&self) -> MutexGuard<'_, Option<Vault>> {
        self.vault.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The open vault, first catching up with saves another app (the TUI, a
    /// sync from elsewhere) made to the same file.
    fn vault_fresh(&self) -> MutexGuard<'_, Option<Vault>> {
        let mut guard = self.vault();
        if let Some(v) = guard.as_mut() {
            let mut seen = self.disk_seen.lock().unwrap_or_else(|p| p.into_inner());
            fresh::adopt_disk_changes(v, &mut seen);
        }
        guard
    }

    fn touch(&self) {
        *self.last_activity.lock().unwrap_or_else(|p| p.into_inner()) = Instant::now();
    }

    fn idle_for(&self) -> Duration {
        self.last_activity.lock().unwrap_or_else(|p| p.into_inner()).elapsed()
    }

    /// Drops the vault (key zeroized on drop) and wipes our clipboard copy.
    /// Returns whether a vault was open.
    fn lock(&self) -> bool {
        let was_open = self.vault().take().is_some();
        self.staged.lock().unwrap_or_else(|p| p.into_inner()).clear();
        self.clip.wipe_now();
        self.semantic.unload();
        api_sync(self);
        was_open
    }

    fn set_idle_lock(&self, secs: Option<u64>) {
        self.idle_lock.store(secs.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
    }

    fn idle_limit(&self) -> Option<Duration> {
        match self.idle_lock.load(std::sync::atomic::Ordering::Relaxed) {
            0 => None,
            s => Some(Duration::from_secs(s)),
        }
    }

    fn dir(&self) -> Result<&PathBuf, String> {
        self.vaults_dir.as_ref().map_err(|e| e.clone())
    }
}

/// Error codes the frontend turns into words (see `src/strings.ts`).
mod err {
    pub const LOCKED: &str = "locked";
    pub const NOT_FOUND: &str = "not_found";
    pub const WRONG_PASSWORD: &str = "wrong_password";
    pub const UNREADABLE: &str = "unreadable";
    pub const NOTHING: &str = "nothing_to_copy";
    pub const NO_CLIPBOARD: &str = "no_clipboard";
    pub const NOT_REVEALABLE: &str = "not_revealable";
}

fn with_item<T>(state: &AppState, id: &str, f: impl FnOnce(&model::Item) -> Result<T, String>) -> Result<T, String> {
    state.touch();
    let guard = state.vault();
    let vault = guard.as_ref().ok_or(err::LOCKED)?;
    let idx = vault.find_by_id(id).ok_or(err::NOT_FOUND)?;
    f(&vault.items()[idx])
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultList {
    vaults: Vec<VaultCard>,
}

/// One card on the access screen: the name plus what this app saw the last
/// time it opened that vault (see [`recent`]); never anything from inside it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultCard {
    name: String,
    items: Option<usize>,
    last_opened: Option<u64>,
    /// Plaintext header + file metadata, for the developer panel.
    tech: Option<VaultTech>,
    /// SSH sync is configured for this vault (sidecar present).
    sync: bool,
    /// RFC 3339 of the last successful sync, from the sidecar.
    last_synced: Option<String>,
    /// Where the vault lives: "local" today; "cloud" and "org" later.
    #[serde(rename = "where")]
    location: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultTech {
    algorithm: String,
    kdf: String,
    /// e.g. "m=64 MiB · t=3 · p=1"; empty for a KDF without parameters.
    kdf_params: String,
    version: u32,
    size: u64,
    modified: Option<u64>,
    path: String,
}

fn kdf_params(spec: Option<datashield_core::crypto::KdfSpec>) -> String {
    use datashield_core::crypto::KdfSpec as K;
    match spec {
        Some(K::Argon2 { m_cost_kib, t_cost, p_cost, .. }) => {
            let m = if m_cost_kib % 1024 == 0 { format!("{} MiB", m_cost_kib / 1024) } else { format!("{m_cost_kib} KiB") };
            format!("m={m} · t={t_cost} · p={p_cost}")
        }
        Some(K::Scrypt { log_n, r, p }) => format!("N=2^{log_n} · r={r} · p={p}"),
        Some(K::Pbkdf2 { iterations, .. }) => format!("{iterations} iterations"),
        Some(K::BcryptPbkdf { rounds }) => format!("{rounds} rounds"),
        _ => String::new(),
    }
}

fn vault_tech(dir: &std::path::Path, name: &str) -> Option<VaultTech> {
    vault_tech_at(&vault::vault_path(dir, name))
}

fn vault_tech_at(path: &std::path::Path) -> Option<VaultTech> {
    let path = path.to_path_buf();
    let h = vault::header_tech(&path)?;
    let meta = std::fs::metadata(&path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    Some(VaultTech {
        algorithm: h.algorithm,
        kdf: h.kdf_name,
        kdf_params: kdf_params(h.kdf),
        version: h.version,
        size: meta.len(),
        modified,
        path: path.display().to_string(),
    })
}

#[tauri::command]
fn list_vaults(state: State<'_, AppState>) -> Result<VaultList, String> {
    let dir = state.dir()?;
    let seen = recent::load(dir);
    let vaults = vault::list_vaults(dir)
        .into_iter()
        .map(|name| {
            let s = seen.get(&name);
            let sc = datashield_core::sync::SyncConfig::load(dir, &name);
            VaultCard {
                items: s.map(|s| s.items),
                last_opened: s.map(|s| s.opened),
                tech: vault_tech(dir, &name),
                sync: sc.is_some(),
                last_synced: sc.and_then(|c| c.last_synced),
                location: "local",
                name,
            }
        })
        .collect();
    Ok(VaultList { vaults })
}

/// The one place the master password crosses from the webview. It is wiped
/// here as soon as the key is derived; JS drops it the moment this returns.
#[tauri::command]
async fn unlock(app: AppHandle, state: State<'_, AppState>, name: String, password: String) -> Result<(), String> {
    let mut password = Zeroizing::new(password);
    let dir = state.dir()?.clone();
    let result = Vault::open(&dir, &name, password.as_str());
    password.zeroize();
    match result {
        Ok(v) => {
            recent::record(&dir, &name, v.items().len());
            state.clip.wipe_now();
            *state.disk_seen.lock().unwrap_or_else(|p| p.into_inner()) = fresh::stamp(&v);
            *state.vault() = Some(v);
            state.touch();
            after_open(&app, &state);
            Ok(())
        }
        Err(UnlockError::WrongPassword) => Err(err::WRONG_PASSWORD.into()),
        Err(UnlockError::Corrupted(_)) => Err(err::UNREADABLE.into()),
    }
}

#[tauri::command]
fn lock(state: State<'_, AppState>) {
    state.lock();
}

/// Called by the webview on user activity (throttled) to hold off auto-lock.
#[tauri::command]
fn heartbeat(state: State<'_, AppState>) {
    state.touch();
}

#[tauri::command]
async fn vault_overview(state: State<'_, AppState>) -> Result<VaultOverview, String> {
    state.touch();
    let (base, path) = {
        let guard = state.vault_fresh();
        let vault = guard.as_ref().ok_or(err::LOCKED)?;
        (view::overview(vault), vault.path.clone())
    };
    let tech = vault_tech_at(&path);
    Ok(VaultOverview { modified: tech.as_ref().and_then(|t| t.modified), base, location: "local", tech })
}

/// The list payload plus what the vault overview pane shows about the file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VaultOverview {
    #[serde(flatten)]
    base: view::Overview,
    #[serde(rename = "where")]
    location: &'static str,
    /// Unix seconds of the vault file's last write.
    modified: Option<u64>,
    tech: Option<VaultTech>,
}

#[tauri::command]
async fn item_detail(state: State<'_, AppState>, id: String) -> Result<view::ItemDetail, String> {
    with_item(&state, &id, |item| Ok(view::detail(item)))
}

/// Explicit request to SEE a secret value. TOTP seeds and pictures refuse.
#[tauri::command]
fn reveal_field(state: State<'_, AppState>, id: String, index: usize) -> Result<String, String> {
    with_item(&state, &id, |item| {
        let f = item.fields.get(index).ok_or(err::NOT_FOUND)?;
        if clip::is_totp_field(f) || f.ftype == model::FieldType::Image {
            return Err(err::NOT_REVEALABLE.into());
        }
        Ok(f.value.as_str().to_string())
    })
}

#[tauri::command]
fn copy_field(state: State<'_, AppState>, id: String, index: usize) -> Result<(), String> {
    let payload = with_item(&state, &id, |item| {
        if item.fields.get(index).is_some_and(|f| f.ftype == model::FieldType::Image) {
            return Err(err::NOT_REVEALABLE.into());
        }
        clip::copy_payload(item, index, unix_now()).ok_or_else(|| err::NOTHING.to_string())
    })?;
    state.clip.copy(payload).map_err(|_| err::NO_CLIPBOARD.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TotpNow {
    code: String,
    remaining: u64,
}

/// The live one-time code (derived, expires in 30 s: showing it is the point).
#[tauri::command]
fn totp_code(state: State<'_, AppState>, id: String, index: usize) -> Result<TotpNow, String> {
    // reading a code is not activity: a detail left open must still auto-lock
    let guard = state.vault();
    let vault = guard.as_ref().ok_or(err::LOCKED)?;
    let item = &vault.items()[vault.find_by_id(&id).ok_or(err::NOT_FOUND)?];
    let f = item.fields.get(index).ok_or(err::NOT_FOUND)?;
    let (code, remaining) = datashield_core::totp::code_now(f.value.as_str()).ok_or(err::NOT_FOUND)?;
    Ok(TotpNow { code, remaining })
}

/// Opens a website field in the default browser. The URL is read here, from
/// the vault, so the webview cannot ask us to open anything else.
#[tauri::command]
fn open_website(app: AppHandle, state: State<'_, AppState>, id: String, index: usize) -> Result<(), String> {
    let url = with_item(&state, &id, |item| {
        let f = item.fields.get(index).ok_or(err::NOT_FOUND)?;
        if f.secret || f.value.is_empty() {
            return Err(err::NOT_FOUND.into());
        }
        Ok(model::website_url(f.value.as_str()))
    })?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// The favicon of an item's website as a `data:image/png` URL, or `None`
/// (setting off, no website, nothing found). The domain comes from the vault,
/// not the webview; the disk/network work runs on a blocking worker.
#[tauri::command]
async fn favicon(state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    let domain = with_item(&state, &id, |item| {
        Ok(model::item_website(item).and_then(|w| favicon::domain_of(&w)))
    })?;
    let (Some(domain), Some(cache)) = (domain, state.favicons.clone()) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || cache.get(&domain))
        .await
        .map_err(|e| e.to_string())
}

/// An image field's picture as a `data:` URL (PNG/JPEG, at most 1600 px on
/// the long side). Never part of the detail payload.
#[tauri::command]
async fn image_field(state: State<'_, AppState>, item_id: String, field_index: usize) -> Result<Option<String>, String> {
    // copy the field out and decode with the vault FREE: a large photo takes
    // a while, and holding the lock meanwhile froze every other command
    let field = with_item(&state, &item_id, |item| {
        let f = item.fields.get(field_index).ok_or(err::NOT_FOUND)?;
        Ok(model::ItemField { key: f.key.clone(), ftype: f.ftype.clone(), label: None, value: model::SecretString::new(f.value.as_str()), secret: f.secret, extra: Default::default() })
    })?;
    tauri::async_runtime::spawn_blocking(move || picture::data_url(&field)).await.map_err(|e| e.to_string())
}

// ------------------------------------------------------------ editing

fn with_vault_mut<T>(state: &AppState, f: impl FnOnce(&mut Vault) -> Result<T, String>) -> Result<T, String> {
    state.touch();
    let r = {
        let mut guard = state.vault_fresh();
        let vault = guard.as_mut().ok_or(err::LOCKED)?;
        f(vault)
    };
    // whatever changed, the extension and the agents see it at once
    api_sync(state);
    r
}

/// Starts, stops or refreshes the API server to match the settings and the
/// open vault (see [`server`]). Cheap enough for every mutation.
pub(crate) fn api_sync(state: &AppState) {
    let Ok(dir) = state.dir() else { return };
    let engine = state.semantic.engine();
    let guard = state.vault();
    state.api.sync(dir, guard.as_ref(), &engine);
}

/// Emitted with `{host}` when a login page in the browser found no vault open.
const EVT_LOGIN_WAKE: &str = "login-wake";
/// Emitted when the vault changed from outside the webview (a browser save).
const EVT_VAULT_CHANGED: &str = "vault-changed";

#[derive(Serialize, Clone)]
struct LoginWake {
    host: String,
}

/// A login page asked for a vault (API wake or `datashield://login` link):
/// the window comes forward and the webview is told. The request is also
/// kept for a webview that is still loading (`take_login_wake`).
fn login_wake(app: &AppHandle, host: String) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
    if let Ok(mut p) = app.state::<AppState>().pending_wake.lock() {
        *p = Some((host.clone(), Instant::now()));
    }
    let _ = app.emit(EVT_LOGIN_WAKE, LoginWake { host });
}

/// Every `datashield://login?host=…` URL among `urls` that is well formed.
fn deep_links<'a>(app: &AppHandle, urls: impl IntoIterator<Item = &'a str>) {
    for u in urls {
        if let Some(host) = deeplink::login_host(u) {
            login_wake(app, host);
        }
    }
}

/// The login request the webview may have missed while loading, if it is
/// less than 90 s old; taken once.
#[tauri::command]
fn take_login_wake(state: State<'_, AppState>) -> Option<String> {
    let mut p = state.pending_wake.lock().ok()?;
    match p.take() {
        Some((host, at)) if at.elapsed() < Duration::from_secs(90) => Some(host),
        _ => None,
    }
}

/// Drains what the browser extension left (every 300 ms): a wake brings the
/// window forward and tells the webview; a save goes into the open vault
/// through the ordinary mutation path. A busy port is retried now and then,
/// so the app takes over when the TUI that held it quits.
fn spawn_api_tick(app: AppHandle) {
    std::thread::spawn(move || {
        let mut n: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(300));
            n = n.wrapping_add(1);
            let state = app.state::<AppState>();
            if state.api.is_busy() && n % 10 == 0 {
                api_sync(&state);
            }
            let (wake, saves) = state.api.drain();
            if let Some(w) = wake {
                login_wake(&app, w.host);
            }
            let mut changed = false;
            for save in saves {
                let r = {
                    let mut guard = state.vault_fresh();
                    match guard.as_mut() {
                        Some(v) => server::save_login(v, &save),
                        None => Ok(false),
                    }
                };
                changed |= r.unwrap_or(false);
            }
            if changed {
                record_count(&state);
                after_change(&app, &state);
                api_sync(&state);
                let _ = app.emit(EVT_VAULT_CHANGED, ());
            }
        }
    });
}

/// The TUI's `l` key: offers this item's login to the browser extension (a
/// one-use nonce, claimable for two minutes from that site) and opens the
/// site with the nonce in the URL fragment.
#[tauri::command]
fn login_in_browser(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let site = with_item(&state, &id, |item| {
        if model::item_password_index(item).is_none() {
            return Err(err::NOTHING.to_string());
        }
        model::item_website(item).map(|s| s.to_string()).ok_or_else(|| err::NOT_FOUND.to_string())
    })?;
    let dir = state.dir()?;
    if !prefs::load(&prefs::settings_path(dir)).login_assist {
        return Err("login_assist_off".into());
    }
    api_sync(&state);
    let nonce = state.api.offer_login(&id).ok_or("api_not_running")?;
    let base = model::website_url(&site);
    let base = base.split('#').next().unwrap_or(&base).to_string();
    let url = format!("{base}#dsl={}", nonce.as_str());
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Saves the editor's draft (new or existing item). Untouched secrets come
/// back as `value: null` and keep their stored value. Returns the item id.
#[tauri::command]
fn save_item(app: AppHandle, state: State<'_, AppState>, draft: edit::Draft) -> Result<String, String> {
    let mut staged = std::mem::take(&mut *state.staged.lock().unwrap_or_else(|p| p.into_inner()));
    let r = with_vault_mut(&state, |v| edit::save_draft(v, draft, &mut staged));
    state.staged.lock().unwrap_or_else(|p| p.into_inner()).extend(staged);
    if r.is_ok() {
        record_count(&state);
        after_change(&app, &state);
    }
    r
}

fn record_count(state: &AppState) {
    if let (Ok(dir), Some(v)) = (state.dir(), state.vault().as_ref()) {
        recent::record(dir, &v.username, v.items().len());
    }
}

#[tauri::command]
fn delete_item(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    with_vault_mut(&state, |v| edit::delete_item(v, &id))?;
    record_count(&state);
    after_change(&app, &state);
    Ok(())
}

#[tauri::command]
fn set_favorite(state: State<'_, AppState>, id: String, on: bool) -> Result<bool, String> {
    with_vault_mut(&state, |v| edit::set_favorite(v, &id, on))
}

#[tauri::command]
async fn categories(state: State<'_, AppState>) -> Result<Vec<edit::CategoryInfo>, String> {
    with_vault_mut(&state, |v| Ok(edit::categories(v)))
}

#[tauri::command]
fn add_category(state: State<'_, AppState>, name: String, icon: Option<String>) -> Result<String, String> {
    with_vault_mut(&state, |v| edit::add_category(v, &name, icon.as_deref()))
}

#[tauri::command]
fn rename_category(state: State<'_, AppState>, id: String, name: String, icon: Option<String>) -> Result<(), String> {
    with_vault_mut(&state, |v| edit::rename_category(v, &id, &name, icon.as_deref()))
}

#[tauri::command]
fn delete_category(state: State<'_, AppState>, id: String, move_to: Option<String>) -> Result<(), String> {
    with_vault_mut(&state, |v| edit::delete_category(v, &id, move_to.as_deref()))
}

/// A fresh random password, returned only to the editor input that asked.
/// It is not stored anywhere until the user saves the item.
#[tauri::command]
fn generate_password(state: State<'_, AppState>, length: usize, symbols: bool) -> Result<String, String> {
    state.vault().as_ref().ok_or(err::LOCKED)?;
    state.touch();
    Ok(edit::generate_password(length, symbols).to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PickedImage {
    token: String,
    preview: Option<String>,
    mime: String,
    bytes: u64,
}

/// Opens the native file dialog HERE (the webview never names a path), reads
/// and checks the picture and stages it for the next `save_item`.
#[tauri::command]
async fn pick_image(app: AppHandle, state: State<'_, AppState>) -> Result<Option<PickedImage>, String> {
    use tauri_plugin_dialog::DialogExt;
    state.vault().as_ref().ok_or(err::LOCKED)?;
    let dialog = app.dialog().file().add_filter("Images", &["png", "jpg", "jpeg", "gif"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let img = tauri::async_runtime::spawn_blocking(move || edit::import_image(&path))
        .await
        .map_err(|e| e.to_string())??;
    let token = datashield_core::model::new_uuid_v4();
    let out = PickedImage { token: token.clone(), preview: edit::staged_preview(&img), mime: img.mime.into(), bytes: img.bytes };
    state.staged.lock().unwrap_or_else(|p| p.into_inner()).insert(token, img);
    Ok(Some(out))
}

// ------------------------------------------------------------ vaults

#[tauri::command]
fn crypto_choices() -> edit::CryptoChoices {
    edit::crypto_choices()
}

fn adopt(app: &AppHandle, state: &AppState, v: Vault) {
    if let Ok(dir) = state.dir() {
        recent::record(dir, &v.username, v.items().len());
    }
    state.clip.wipe_now();
    *state.vault() = Some(v);
    state.touch();
    after_open(app, state);
}

/// Creates a vault and opens it. The passwords are wiped here.
#[tauri::command]
async fn create_vault(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: String,
    confirm: String,
    algorithm: Option<String>,
    kdf: Option<String>,
) -> Result<(), String> {
    let (password, confirm) = (Zeroizing::new(password), Zeroizing::new(confirm));
    let dir = state.dir()?.clone();
    let v = tauri::async_runtime::spawn_blocking(move || {
        edit::create_vault(&dir, &name, &password, &confirm, algorithm.as_deref(), kdf.as_deref())
    })
    .await
    .map_err(|e| e.to_string())??;
    adopt(&app, &state, v);
    Ok(())
}

#[tauri::command]
async fn change_password(state: State<'_, AppState>, current: String, new: String, confirm: String) -> Result<(), String> {
    let (current, new, confirm) = (Zeroizing::new(current), Zeroizing::new(new), Zeroizing::new(confirm));
    state.touch();
    let mut guard = state.vault();
    let vault = guard.as_mut().ok_or(err::LOCKED)?;
    edit::change_password(vault, &current, &new, &confirm)
}

/// Native dialog for a vault file elsewhere on disk; remembers the path here
/// and gives the webview only its file name.
#[tauri::command]
async fn pick_vault_file(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().add_filter("DataShield vault", &["vault"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    *state.picked_vault.lock().unwrap_or_else(|p| p.into_inner()) = Some(path);
    Ok(Some(name))
}

/// Imports the picked file into the data directory (the TUI's import) and
/// opens it. Returns the vault's name.
#[tauri::command]
async fn import_vault(app: AppHandle, state: State<'_, AppState>, password: String) -> Result<String, String> {
    let password = Zeroizing::new(password);
    let dir = state.dir()?.clone();
    let source = state.picked_vault.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or(err::NOT_FOUND)?;
    let v = tauri::async_runtime::spawn_blocking(move || edit::import_vault(&dir, &source, &password))
        .await
        .map_err(|e| e.to_string())??;
    *state.picked_vault.lock().unwrap_or_else(|p| p.into_inner()) = None;
    let name = v.username.clone();
    adopt(&app, &state, v);
    Ok(name)
}

// ------------------------------------------------------------ import from

/// Emitted while an import is written: `{done, total}`.
const EVT_IMPORT_PROGRESS: &str = "import-progress";

#[derive(Serialize, Clone)]
struct ImportProgress {
    done: usize,
    total: usize,
}

/// Native dialog for another password manager's export; remembers the path
/// here and tells the webview the file name and the detected format.
#[tauri::command]
async fn import_pick(app: AppHandle, state: State<'_, AppState>, product: String) -> Result<Option<importing::Picked>, String> {
    use tauri_plugin_dialog::DialogExt;
    state.vault().as_ref().ok_or(err::LOCKED)?;
    let dialog = app.dialog().file().add_filter("Export", &["csv", "json", "1pux", "zip", "xml", "kdbx", "pgp"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let (p, prod) = (path.clone(), product.clone());
    let info = tauri::async_runtime::spawn_blocking(move || importing::pick_info(&p, Some(&prod)))
        .await
        .map_err(|e| e.to_string())??;
    *state.picked_import.lock().unwrap_or_else(|p| p.into_inner()) = Some((path, product));
    Ok(Some(info))
}

fn picked_import(state: &AppState) -> Result<(PathBuf, String), String> {
    state.picked_import.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or_else(|| importing::code::NOTHING_PICKED.into())
}

/// Reads the picked export (off the UI thread) and previews it against the
/// open vault: counts per category, warnings, likely duplicates.
#[tauri::command]
async fn import_inspect(state: State<'_, AppState>, password: Option<String>) -> Result<importing::Preview, String> {
    state.touch();
    let password = password.map(SecretString::new);
    let (path, product) = picked_import(&state)?;
    let bundle = tauri::async_runtime::spawn_blocking(move || importing::bundle(&path, Some(&product), password.as_ref()))
        .await
        .map_err(|e| e.to_string())??;
    let guard = state.vault_fresh();
    let vault = guard.as_ref().ok_or(err::LOCKED)?;
    Ok(importing::preview(&bundle, vault))
}

/// Parses the picked export again and merges it into the vault through the
/// ordinary mutation path, reporting progress as `import-progress`.
#[tauri::command]
async fn import_apply(app: AppHandle, password: Option<String>, skip_duplicates: bool) -> Result<datashield_core::import::ApplyReport, String> {
    let password = password.map(SecretString::new);
    let report = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (path, product) = picked_import(&state)?;
        let bundle = importing::bundle(&path, Some(&product), password.as_ref())?;
        let total = bundle.items.len();
        let _ = app.emit(EVT_IMPORT_PROGRESS, ImportProgress { done: 0, total });
        let emit = |done, total| {
            let _ = app.emit(EVT_IMPORT_PROGRESS, ImportProgress { done, total });
        };
        let report = with_vault_mut(&state, |v| importing::apply(v, bundle, skip_duplicates, emit))?;
        *state.picked_import.lock().unwrap_or_else(|p| p.into_inner()) = None;
        if report.imported > 0 {
            record_count(&state);
            after_change(&app, &state);
            let _ = app.emit(EVT_VAULT_CHANGED, ());
        }
        Ok::<_, String>(report)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(report)
}

// ------------------------------------------------------------ preferences

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AllPrefs {
    gui: prefs::GuiPrefs,
    settings: prefs::Settings,
    /// Where settings.toml lives (shown in developer mode).
    data_dir: String,
}

fn all_prefs(dir: &std::path::Path) -> AllPrefs {
    AllPrefs {
        gui: prefs::gui_load(&prefs::gui_path(dir)),
        settings: prefs::load(&prefs::settings_path(dir)),
        data_dir: prefs::base_dir(dir).display().to_string(),
    }
}

#[tauri::command]
fn get_prefs(state: State<'_, AppState>) -> Result<AllPrefs, String> {
    Ok(all_prefs(state.dir()?))
}

#[tauri::command]
fn set_gui_pref(state: State<'_, AppState>, key: String, value: String) -> Result<AllPrefs, String> {
    let dir = state.dir()?;
    prefs::gui_set(&prefs::gui_path(dir), &key, &value)?;
    // a fixed language is the TUI's language too
    if key == "language" && value != "auto" {
        prefs::set(&prefs::settings_path(dir), "lang", &serde_json::Value::String(value))?;
        api_sync(&state);
    }
    Ok(all_prefs(dir))
}

#[tauri::command]
fn set_setting(state: State<'_, AppState>, key: String, value: serde_json::Value) -> Result<AllPrefs, String> {
    let dir = state.dir()?;
    let path = prefs::settings_path(dir);
    prefs::set(&path, &key, &value)?;
    if key == "autolock" {
        state.set_idle_lock(prefs::autolock_secs(&path));
    }
    api_sync(&state);
    Ok(all_prefs(dir))
}

#[tauri::command]
fn regenerate_login_token(state: State<'_, AppState>) -> Result<AllPrefs, String> {
    let dir = state.dir()?;
    prefs::regenerate_login_token(&prefs::settings_path(dir))?;
    api_sync(&state);
    Ok(all_prefs(dir))
}

/// Copies a token to the clipboard (timed wipe); its value never reaches the
/// webview. `which`: "login" (extension pairing) or "api" (agent.json).
#[tauri::command]
fn copy_token(state: State<'_, AppState>, which: String) -> Result<(), String> {
    let dir = state.dir()?;
    let tok = match which.as_str() {
        "login" => prefs::login_token(&prefs::settings_path(dir)).map(Zeroizing::new),
        "api" => prefs::agent_token(&prefs::agent_path(dir)),
        _ => None,
    }
    .ok_or(err::NOTHING)?;
    state.clip.copy(tok).map_err(|_| err::NO_CLIPBOARD.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DevStatus {
    data_dir: String,
    agent: prefs::AgentStatus,
    model_present: bool,
    /// "on" (this app serves the API), "busy" (another DataShield holds the
    /// port), "off".
    api_server: &'static str,
}

#[tauri::command]
async fn dev_status(state: State<'_, AppState>) -> Result<DevStatus, String> {
    let dir = state.dir()?.clone();
    let api_server = server::status_word(&state.api);
    tauri::async_runtime::spawn_blocking(move || DevStatus {
        api_server,
        data_dir: prefs::base_dir(&dir).display().to_string(),
        agent: prefs::agent_status(&dir),
        model_present: prefs::model_present(&prefs::models_dir(&dir)),
    })
    .await
    .map_err(|e| e.to_string())
}

// ------------------------------------------------------------ memorandum

/// After an unlock: index what is stale, and pull when auto-sync is on.
fn after_open(app: &AppHandle, state: &AppState) {
    api_sync(state);
    semantic::spawn_reindex(app.clone());
    auto_sync(app, state);
}

/// After every local mutation: re-index, and push when auto-sync is on.
fn after_change(app: &AppHandle, state: &AppState) {
    semantic::spawn_reindex(app.clone());
    auto_sync(app, state);
}

#[tauri::command]
async fn memo_thread(state: State<'_, AppState>) -> Result<Vec<memo::MemoView>, String> {
    state.touch();
    let guard = state.vault();
    Ok(memo::thread(guard.as_ref().ok_or(err::LOCKED)?))
}

/// Sends a text and/or a picture staged by `pick_image`. Returns the new id.
#[tauri::command]
fn memo_send(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    image_token: Option<String>,
    caption: Option<String>,
) -> Result<String, String> {
    let text = Zeroizing::new(text);
    let staged = match image_token {
        Some(tok) => Some(state.staged.lock().unwrap_or_else(|p| p.into_inner()).remove(&tok).ok_or(err::NOT_FOUND)?),
        None => None,
    };
    let image = staged.as_ref().map(|s| (s.b64.as_str().to_string(), s.mime, s.bytes));
    let msg = memo::compose(&text, image, caption).ok_or(err::NOTHING)?;
    let id = with_vault_mut(&state, |v| memo::send(v, msg))?;
    after_change(&app, &state);
    Ok(id)
}

#[tauri::command]
async fn memo_image(state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    let guard = state.vault();
    Ok(memo::image_url(guard.as_ref().ok_or(err::LOCKED)?, &id))
}

/// Copies one message (words, else caption, else `image_note`), timed wipe.
#[tauri::command]
fn memo_copy(state: State<'_, AppState>, id: String, image_note: String) -> Result<(), String> {
    state.touch();
    let payload = {
        let guard = state.vault();
        memo::copy_payload(guard.as_ref().ok_or(err::LOCKED)?, &id, &image_note).ok_or(err::NOTHING)?
    };
    state.clip.copy(payload).map_err(|_| err::NO_CLIPBOARD.to_string())
}

#[tauri::command]
fn memo_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    with_vault_mut(&state, |v| memo::delete(v, &id))?;
    after_change(&app, &state);
    Ok(())
}

/// Literal search over the thread (the default search).
#[tauri::command]
fn memo_search(state: State<'_, AppState>, query: String) -> Result<Vec<semantic::Hit>, String> {
    let query = Zeroizing::new(query);
    let guard = state.vault();
    Ok(semantic::memo_literal(guard.as_ref().ok_or(err::LOCKED)?, &query))
}

// ------------------------------------------------------------ semantic search

#[tauri::command]
async fn rag_status(state: State<'_, AppState>) -> Result<semantic::RagView, String> {
    Ok(semantic::status(&state))
}

#[tauri::command]
fn rag_download(state: State<'_, AppState>) -> semantic::RagView {
    state.semantic.start_download();
    semantic::status(&state)
}

#[tauri::command]
fn rag_cancel(state: State<'_, AppState>) -> semantic::RagView {
    state.semantic.cancel_download();
    semantic::status(&state)
}

/// Re-runs an index pass (after an index switch was turned on).
#[tauri::command]
fn rag_reindex(app: AppHandle) {
    semantic::spawn_reindex(app);
}

/// `scope`: "items" | "memo". Runs on a worker (a cold model takes seconds).
#[tauri::command]
async fn semantic_search(app: AppHandle, query: String, scope: String) -> Result<Vec<semantic::Hit>, String> {
    let query = Zeroizing::new(query);
    let scope = if scope == "memo" { datashield_core::rag::IndexScope::Memo } else { datashield_core::rag::IndexScope::Items };
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.touch();
        semantic::search(&state, scope, &query)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ------------------------------------------------------------ ssh sync

#[tauri::command]
fn sync_get(state: State<'_, AppState>, name: String) -> Result<Option<syncing::SyncInfo>, String> {
    Ok(syncing::load(state.dir()?, &name))
}

#[tauri::command]
fn sync_set(state: State<'_, AppState>, name: String, form: syncing::SyncForm) -> Result<syncing::SyncInfo, String> {
    syncing::save(state.dir()?, &name, form)
}

#[tauri::command]
fn sync_remove(state: State<'_, AppState>, name: String) -> Result<(), String> {
    syncing::remove(state.dir()?, &name)
}

/// One sync round for the OPEN vault, exactly the TUI's: snapshot the key and
/// counters, run ssh/sftp on a worker, persist the baseline, adopt a pull.
fn run_sync(app: &AppHandle) -> Result<syncing::SyncReport, String> {
    use std::sync::atomic::Ordering;
    let state = app.state::<AppState>();
    let dir = state.dir()?.clone();
    let (cfg, key, path, name, local, fp) = {
        let guard = state.vault();
        let v = guard.as_ref().ok_or(err::LOCKED)?;
        let cfg = datashield_core::sync::SyncConfig::load(&dir, &v.username).ok_or("sync_unconfigured")?;
        (cfg, v.key_material(), v.path.clone(), v.username.clone(), v.content.sync_counter(), v.content.content_fingerprint())
    };
    if state.syncing.swap(true, Ordering::SeqCst) {
        return Err("sync_busy".into());
    }
    let result = datashield_core::sync::run_open_vault_sync(&cfg, &key, &path, &name, local, &fp, &dir);
    drop(key);
    let last = syncing::settle(&dir, &name, &result);
    let mut pulled = false;
    if let Some(content) = result.pulled_content {
        let mut guard = state.vault();
        if let Some(v) = guard.as_mut().filter(|v| v.username == name) {
            v.content = content;
            pulled = true;
        }
    }
    state.syncing.store(false, Ordering::SeqCst);
    if pulled {
        record_count(&state);
        api_sync(&state);
        semantic::spawn_reindex(app.clone());
    }
    Ok(syncing::report(&result.outcome, last))
}

#[tauri::command]
async fn sync_now(app: AppHandle) -> Result<syncing::SyncReport, String> {
    tauri::async_runtime::spawn_blocking(move || run_sync(&app)).await.map_err(|e| e.to_string())?
}

/// Emitted with a [`syncing::SyncReport`] when an automatic round ends.
const EVT_SYNCED: &str = "vault-synced";

/// The TUI's auto-sync: when this vault opted in, a round runs in the
/// background after unlock and after every change.
fn auto_sync(app: &AppHandle, state: &AppState) {
    let auto = match (state.dir(), state.vault().as_ref()) {
        (Ok(dir), Some(v)) => datashield_core::sync::SyncConfig::load(dir, &v.username).is_some_and(|c| c.auto),
        _ => false,
    };
    if !auto {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Ok(report) = run_sync(&app) {
            let _ = app.emit(EVT_SYNCED, report);
        }
    });
}

// ------------------------------------------------------------ browser extension

/// The pairing token, SHOWN on an explicit click (the extension's popup needs
/// it typed or pasted). Copy goes through `copy_token` (timed wipe).
#[tauri::command]
fn reveal_login_token(state: State<'_, AppState>) -> Result<String, String> {
    prefs::login_token(&prefs::settings_path(state.dir()?)).ok_or_else(|| err::NOTHING.to_string())
}

#[tauri::command]
async fn browser_info(state: State<'_, AppState>) -> Result<pairing::BrowserInfo, String> {
    let base = prefs::base_dir(state.dir()?);
    tauri::async_runtime::spawn_blocking(move || pairing::detect(&base)).await.map_err(|e| e.to_string())
}

/// Opens the store page `ui.toml` names for the default browser (read here:
/// the webview cannot ask us to open anything else).
#[tauri::command]
async fn open_store(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let base = prefs::base_dir(state.dir()?);
    let info = tauri::async_runtime::spawn_blocking(move || pairing::detect(&base)).await.map_err(|e| e.to_string())?;
    let url = info.store_url.ok_or(err::NOT_FOUND)?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// The user confirmed closing the window (confirm-on-exit).
#[tauri::command]
fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.quit_ok.store(true, std::sync::atomic::Ordering::SeqCst);
    app.exit(0);
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn spawn_idle_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let state = app.state::<AppState>();
        let Some(limit) = state.idle_limit() else { continue };
        if state.vault().is_some() && state.idle_for() >= limit && state.lock() {
            let _ = app.emit(EVT_LOCKED, ());
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let vaults_dir = paths::vaults_dir();
    let favicons = vaults_dir.as_ref().ok().map(|d| Arc::new(favicon::Favicons::new(d)));
    let idle = vaults_dir.as_ref().map(|d| prefs::autolock_secs(&prefs::settings_path(d))).unwrap_or(Some(IDLE_LOCK_DEFAULT));
    let models = vaults_dir.as_ref().map(|d| prefs::models_dir(d)).unwrap_or_else(|_| PathBuf::from("models"));
    let state = AppState {
        idle_lock: std::sync::atomic::AtomicU64::new(idle.unwrap_or(0)),
        quit_ok: std::sync::atomic::AtomicBool::new(false),
        favicons,
        vaults_dir,
        vault: Mutex::new(None),
        clip: Arc::new(clip::ClipGuard::default()),
        last_activity: Mutex::new(Instant::now()),
        staged: Mutex::new(Default::default()),
        picked_vault: Mutex::new(None),
        picked_import: Mutex::new(None),
        disk_seen: Mutex::new(None),
        semantic: semantic::Semantic::new(models),
        syncing: std::sync::atomic::AtomicBool::new(false),
        api: server::ApiHost::default(),
        pending_wake: Mutex::new(None),
    };
    let mut builder = tauri::Builder::default();
    // first plugin: a second launch (on Linux / Windows that is how a
    // `datashield://` link arrives) hands its arguments to this instance
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let links: Vec<&str> = argv.iter().map(String::as_str).filter(|a| a.starts_with("datashield://")).collect();
            if links.is_empty() {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            // the deep-link plugin also sees these and fires on_open_url;
            // links are handled there, a plain relaunch just focuses
        }));
    }
    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .on_window_event(|window, event| {
            // confirm-on-exit (the TUI's `confirm_exit`): hold the close and
            // let the webview ask; `quit_app` then closes for real
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<AppState>();
                let ask = !state.quit_ok.load(std::sync::atomic::Ordering::SeqCst)
                    && state.dir().map(|d| prefs::load(&prefs::settings_path(d)).confirm_exit).unwrap_or(false);
                if ask {
                    api.prevent_close();
                    let _ = app.emit(EVT_CONFIRM_EXIT, ());
                }
            }
        })
        .setup(|app| {
            spawn_idle_watch(app.handle().clone());
            semantic::spawn_poller(app.handle().clone());
            api_sync(&app.state::<AppState>());
            spawn_api_tick(app.handle().clone());
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let handle = app.handle().clone();
                if let Ok(Some(urls)) = app.deep_link().get_current() {
                    deep_links(&handle, urls.iter().map(|u| u.as_str()));
                }
                let h = handle.clone();
                app.deep_link().on_open_url(move |event| {
                    deep_links(&h, event.urls().iter().map(|u| u.as_str()));
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_vaults,
            unlock,
            lock,
            heartbeat,
            vault_overview,
            item_detail,
            reveal_field,
            copy_field,
            totp_code,
            open_website,
            favicon,
            image_field,
            get_prefs,
            set_gui_pref,
            set_setting,
            regenerate_login_token,
            copy_token,
            dev_status,
            quit_app,
            save_item,
            delete_item,
            set_favorite,
            categories,
            add_category,
            rename_category,
            delete_category,
            generate_password,
            pick_image,
            crypto_choices,
            create_vault,
            change_password,
            pick_vault_file,
            import_vault,
            import_pick,
            import_inspect,
            import_apply,
            memo_thread,
            memo_send,
            memo_image,
            memo_copy,
            memo_delete,
            memo_search,
            rag_status,
            rag_download,
            rag_cancel,
            rag_reindex,
            semantic_search,
            sync_get,
            sync_set,
            sync_remove,
            sync_now,
            reveal_login_token,
            browser_info,
            open_store,
            login_in_browser,
            take_login_wake,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DataShield")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // quitting must not leave a secret on the clipboard
                let state = app.state::<AppState>();
                state.lock();
                if let Ok(dir) = state.dir() {
                    state.api.stop(dir);
                }
            }
        });
}
