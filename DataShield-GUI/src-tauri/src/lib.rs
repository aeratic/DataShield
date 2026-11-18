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
mod favicon;
mod paths;
mod picture;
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
const IDLE_LOCK: Duration = Duration::from_secs(10 * 60);

/// Emitted to the webview when the vault was locked from the Rust side.
const EVT_LOCKED: &str = "vault-locked";

struct AppState {
    vaults_dir: Result<PathBuf, String>,
    vault: Mutex<Option<Vault>>,
    clip: Arc<clip::ClipGuard>,
    last_activity: Mutex<Instant>,
    favicons: Option<Arc<favicon::Favicons>>,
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
        self.clip.wipe_now();
        was_open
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
}

#[tauri::command]
fn list_vaults(state: State<'_, AppState>) -> Result<VaultList, String> {
    let dir = state.dir()?;
    let seen = recent::load(dir);
    let vaults = vault::list_vaults(dir)
        .into_iter()
        .map(|name| {
            let s = seen.get(&name);
            VaultCard { items: s.map(|s| s.items), last_opened: s.map(|s| s.opened), name }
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
        if state.vault().is_some() && state.idle_for() >= IDLE_LOCK && state.lock() {
            let _ = app.emit(EVT_LOCKED, ());
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let vaults_dir = paths::vaults_dir();
    let favicons = vaults_dir.as_ref().ok().map(|d| Arc::new(favicon::Favicons::new(d)));
    let state = AppState {
        favicons,
        vaults_dir,
        vault: Mutex::new(None),
        clip: Arc::new(clip::ClipGuard::default()),
        last_activity: Mutex::new(Instant::now()),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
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
