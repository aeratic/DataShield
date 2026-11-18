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
mod edit;
mod favicon;
mod paths;
mod picture;
mod prefs;
mod recent;
mod view;

use datashield_core::model;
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
    /// The vault file picked on the Access screen, waiting for its password.
    picked_vault: Mutex<Option<PathBuf>>,
}

impl AppState {
    fn vault(&self) -> MutexGuard<'_, Option<Vault>> {
        self.vault.lock().unwrap_or_else(|p| p.into_inner())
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
    let path = vault::vault_path(dir, name);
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
            VaultCard { items: s.map(|s| s.items), last_opened: s.map(|s| s.opened), tech: vault_tech(dir, &name), name }
        })
        .collect();
    Ok(VaultList { vaults })
}

/// The one place the master password crosses from the webview. It is wiped
/// here as soon as the key is derived; JS drops it the moment this returns.
#[tauri::command]
async fn unlock(state: State<'_, AppState>, name: String, password: String) -> Result<(), String> {
    let mut password = Zeroizing::new(password);
    let dir = state.dir()?.clone();
    let result = Vault::open(&dir, &name, password.as_str());
    password.zeroize();
    match result {
        Ok(v) => {
            recent::record(&dir, &name, v.items().len());
            state.clip.wipe_now();
            *state.vault() = Some(v);
            state.touch();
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
fn vault_overview(state: State<'_, AppState>) -> Result<view::Overview, String> {
    state.touch();
    let guard = state.vault();
    let vault = guard.as_ref().ok_or(err::LOCKED)?;
    Ok(view::overview(vault))
}

#[tauri::command]
fn item_detail(state: State<'_, AppState>, id: String) -> Result<view::ItemDetail, String> {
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
    with_item(&state, &item_id, |item| {
        let f = item.fields.get(field_index).ok_or(err::NOT_FOUND)?;
        Ok(picture::data_url(f))
    })
}

// ------------------------------------------------------------ editing

fn with_vault_mut<T>(state: &AppState, f: impl FnOnce(&mut Vault) -> Result<T, String>) -> Result<T, String> {
    state.touch();
    let mut guard = state.vault();
    let vault = guard.as_mut().ok_or(err::LOCKED)?;
    f(vault)
}

/// Saves the editor's draft (new or existing item). Untouched secrets come
/// back as `value: null` and keep their stored value. Returns the item id.
#[tauri::command]
fn save_item(state: State<'_, AppState>, draft: edit::Draft) -> Result<String, String> {
    let mut staged = std::mem::take(&mut *state.staged.lock().unwrap_or_else(|p| p.into_inner()));
    let r = with_vault_mut(&state, |v| edit::save_draft(v, draft, &mut staged));
    state.staged.lock().unwrap_or_else(|p| p.into_inner()).extend(staged);
    if r.is_ok() {
        record_count(&state);
    }
    r
}

fn record_count(state: &AppState) {
    if let (Ok(dir), Some(v)) = (state.dir(), state.vault().as_ref()) {
        recent::record(dir, &v.username, v.items().len());
    }
}

#[tauri::command]
fn delete_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    with_vault_mut(&state, |v| edit::delete_item(v, &id))?;
    record_count(&state);
    Ok(())
}

#[tauri::command]
fn set_favorite(state: State<'_, AppState>, id: String, on: bool) -> Result<bool, String> {
    with_vault_mut(&state, |v| edit::set_favorite(v, &id, on))
}

#[tauri::command]
fn categories(state: State<'_, AppState>) -> Result<Vec<edit::CategoryInfo>, String> {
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

fn adopt(state: &AppState, v: Vault) {
    if let Ok(dir) = state.dir() {
        recent::record(dir, &v.username, v.items().len());
    }
    state.clip.wipe_now();
    *state.vault() = Some(v);
    state.touch();
}

/// Creates a vault and opens it. The passwords are wiped here.
#[tauri::command]
async fn create_vault(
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
    adopt(&state, v);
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
async fn import_vault(state: State<'_, AppState>, password: String) -> Result<String, String> {
    let password = Zeroizing::new(password);
    let dir = state.dir()?.clone();
    let source = state.picked_vault.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or(err::NOT_FOUND)?;
    let v = tauri::async_runtime::spawn_blocking(move || edit::import_vault(&dir, &source, &password))
        .await
        .map_err(|e| e.to_string())??;
    *state.picked_vault.lock().unwrap_or_else(|p| p.into_inner()) = None;
    let name = v.username.clone();
    adopt(&state, v);
    Ok(name)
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
    Ok(all_prefs(dir))
}

#[tauri::command]
fn regenerate_login_token(state: State<'_, AppState>) -> Result<AllPrefs, String> {
    let dir = state.dir()?;
    prefs::regenerate_login_token(&prefs::settings_path(dir))?;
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
}

#[tauri::command]
async fn dev_status(state: State<'_, AppState>) -> Result<DevStatus, String> {
    let dir = state.dir()?.clone();
    tauri::async_runtime::spawn_blocking(move || DevStatus {
        data_dir: prefs::base_dir(&dir).display().to_string(),
        agent: prefs::agent_status(&dir),
        model_present: prefs::model_present(&prefs::models_dir(&dir)),
    })
    .await
    .map_err(|e| e.to_string())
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
    };
    tauri::Builder::default()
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
        ])
        .build(tauri::generate_context!())
        .expect("error while building DataShield")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // quitting must not leave a secret on the clipboard
                app.state::<AppState>().lock();
            }
        });
}
