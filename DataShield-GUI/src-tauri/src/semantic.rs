//! Semantic search ("by meaning") on this computer: the engine, the model
//! cache, the fingerprints and the stored vectors are all
//! `datashield_core::rag`, the very code the TUI runs, so the two apps share
//! one downloaded model (`<data dir>/models`) and one index inside the vault.
//!
//! Shape here: the model download is the core's `RagState` (a detached
//! first-init, progress measured off the cache directory); an index pass is a
//! background thread that embeds what is stale with the vault UNLOCKED from
//! the mutex, then writes the batch with one save (rolled back on failure),
//! exactly like the TUI's `write_rag_vectors`.

use crate::{prefs, AppState};
use datashield_core::rag::{self, Embedded, IndexScope, RagState, RagStatus};
use datashield_core::vault::Vault;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};

/// Emitted when anything the status line shows has changed.
pub const EVT_RAG: &str = "rag-changed";

pub struct Semantic {
    state: Mutex<RagState>,
    models: PathBuf,
    indexing: AtomicBool,
    error: Mutex<Option<String>>,
}

impl Semantic {
    pub fn new(models: PathBuf) -> Semantic {
        Semantic {
            state: Mutex::new(RagState::new(models.clone())),
            models,
            indexing: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }

    fn rag(&self) -> MutexGuard<'_, RagState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn set_error(&self, e: Option<String>) {
        *self.error.lock().unwrap_or_else(|p| p.into_inner()) = e;
    }

    pub fn start_download(&self) {
        self.set_error(None);
        let mut rag = self.rag();
        rag.set_enabled(true);
        rag.start_download();
        rag.sample_download();
    }

    /// Cancel: stop waiting, drop the half-written cache (the worker's next
    /// write then fails into a channel nobody reads).
    pub fn cancel_download(&self) {
        let mut rag = self.rag();
        if !rag.downloading() {
            return;
        }
        rag.abandon_download();
        if !rag.model_present() {
            let repo = self.models.join(format!("models--{}", rag::MODEL_REPO.replace('/', "--")));
            let _ = std::fs::remove_dir_all(repo);
        }
    }

    /// Drops the loaded model (lock): it holds no secrets, but nothing needs
    /// half a gigabyte resident behind a lock screen.
    pub fn unload(&self) {
        self.rag().unload();
    }

    /// What the API server may borrow: the embedder only when it can really
    /// answer (else a `rag` search says `model-not-ready`), and the model tag.
    pub fn engine(&self) -> crate::server::Engine {
        let rag = self.rag();
        crate::server::Engine { embedder: rag.searchable().then(|| rag.embedder()), tag: rag.tag() }
    }
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RagView {
    /// absent | downloading | ready | indexing | failed
    pub state: &'static str,
    pub present: bool,
    pub download_bytes: Option<u64>,
    pub expected_bytes: u64,
    pub error: Option<String>,
    pub items_indexed: usize,
    pub items_total: usize,
    pub memo_indexed: usize,
    pub memo_total: usize,
}

/// The `(id, indexed text)` of every item, with the category names in the
/// TUI's language (`settings.toml` `lang`): the text is what the fingerprint
/// hashes, so it must be spelled exactly as the TUI spells it.
pub fn item_texts(vault: &Vault, italian: bool) -> Vec<(String, String)> {
    rag::item_texts(vault.items(), |id| rag::category_name(italian, id))
}

fn italian(vaults_dir: &Path) -> bool {
    prefs::load(&prefs::settings_path(vaults_dir)).lang == "it"
}

pub fn status(state: &AppState) -> RagView {
    let sem = &state.semantic;
    let (status, bytes, present, tag) = {
        let mut rag = sem.rag();
        rag.sample_download();
        (rag.status.clone(), rag.download_bytes(), rag.model_present(), rag.tag())
    };
    let mut view = RagView {
        state: match status {
            RagStatus::Downloading => "downloading",
            RagStatus::Failed(_) => "failed",
            _ if !present => "absent",
            _ if sem.indexing.load(Ordering::SeqCst) => "indexing",
            _ => "ready",
        },
        present,
        download_bytes: bytes,
        expected_bytes: rag::EXPECTED_MODEL_BYTES,
        error: match &status {
            RagStatus::Failed(f) => Some(f.to_string()),
            _ => sem.error.lock().unwrap_or_else(|p| p.into_inner()).clone(),
        },
        items_indexed: 0,
        items_total: 0,
        memo_indexed: 0,
        memo_total: 0,
    };
    let it = state.dir().map(|d| italian(d)).unwrap_or(false);
    if let Some(v) = state.vault().as_ref() {
        let texts = item_texts(v, it);
        let stored = rag::read_item_vectors(&v.content.extra);
        view.items_total = texts.len();
        view.items_indexed = texts.len() - rag::items_pending(&texts, tag, &stored).len();
        let msgs = datashield_core::memo::messages(&v.content.extra);
        view.memo_total = msgs.iter().filter(|m| !rag::memo_embed_text(m).is_empty()).count();
        view.memo_indexed = view.memo_total - rag::memo_pending(&msgs, tag).len();
    }
    view
}

/// Polls the download worker (every half second, for the whole session).
pub fn spawn_poller(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let state = app.state::<AppState>();
        let outcomes = {
            let mut rag = state.semantic.rag();
            let was = rag.downloading();
            let out = rag.poll();
            if was || !out.is_empty() {
                rag.sample_download();
            }
            (was, out)
        };
        let (was_downloading, outcomes) = outcomes;
        let mut ready = false;
        for o in outcomes {
            match o {
                rag::RagOutcome::ModelReady => ready = true,
                rag::RagOutcome::ModelFailed(f) => state.semantic.set_error(Some(f.to_string())),
                _ => {}
            }
        }
        if was_downloading {
            let _ = app.emit(EVT_RAG, ());
        }
        if ready {
            spawn_reindex(app.clone());
        }
    });
}

/// Starts a background index pass (no-op when one is running, when no index
/// is switched on, or when the model is not here).
pub fn spawn_reindex(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if let Ok(true) = index_once(&state) {
            crate::api_sync(&state);
            let _ = app.emit(EVT_RAG, ());
        }
    });
}

struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// One pass over both scopes. `Ok(true)` when vectors were written.
pub fn index_once(state: &AppState) -> Result<bool, String> {
    let sem = &state.semantic;
    let dir = state.dir()?.clone();
    let settings = prefs::load(&prefs::settings_path(&dir));
    if !settings.rag_items && !settings.rag_memo {
        return Ok(false);
    }
    let (embedder, tag) = {
        let rag = sem.rag();
        if !rag.model_present() || rag.downloading() {
            return Ok(false);
        }
        (rag.embedder(), rag.tag())
    };
    if sem.indexing.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    let _busy = Busy(&sem.indexing);
    let it = settings.lang == "it";
    // 1. what is stale, read under the lock
    let (name, memo_pending, item_pending) = {
        let guard = state.vault();
        let Some(v) = guard.as_ref() else { return Ok(false) };
        let memo_pending = if settings.rag_memo {
            rag::memo_pending(&datashield_core::memo::messages(&v.content.extra), tag)
        } else {
            Vec::new()
        };
        let item_pending = if settings.rag_items {
            rag::items_pending(&item_texts(v, it), tag, &rag::read_item_vectors(&v.content.extra))
        } else {
            Vec::new()
        };
        (v.username.clone(), memo_pending, item_pending)
    };
    if memo_pending.is_empty() && item_pending.is_empty() {
        return Ok(false);
    }
    // 2. embed with the vault free for the user
    let embed = |pending: &[rag::Pending]| -> Result<Vec<Embedded>, String> {
        if pending.is_empty() {
            return Ok(Vec::new());
        }
        // vault text: the copies handed to the model are wiped afterwards
        let plain = zeroize::Zeroizing::new(pending.iter().map(|p| p.text.clone()).collect::<Vec<String>>());
        let vectors = embedder.embed_passages(&plain);
        let vectors = vectors.map_err(|e| e.to_string())?;
        if vectors.len() != pending.len() {
            return Err(rag::RagFault::VectorCount.to_string());
        }
        Ok(pending
            .iter()
            .zip(vectors)
            .map(|(p, vec)| Embedded { id: p.id.clone(), fp: rag::fingerprint(tag, &p.text), vec })
            .collect())
    };
    let memo_vecs = embed(&memo_pending).inspect_err(|e| sem.set_error(Some(e.clone())))?;
    let item_vecs = embed(&item_pending).inspect_err(|e| sem.set_error(Some(e.clone())))?;
    sem.set_error(None);
    // 3. one batched write into the same vault, rolled back on a refused save
    if state.syncing.load(Ordering::SeqCst) {
        return Ok(false); // a sync may replace the content: the next pass redoes it
    }
    let mut guard = state.vault_fresh();
    let Some(v) = guard.as_mut() else { return Ok(false) };
    if v.username != name {
        return Ok(false);
    }
    write_vectors(v, tag, &memo_vecs, &item_vecs)
}

/// Writes both batches with one save (the TUI's `write_rag_vectors`).
pub fn write_vectors(v: &mut Vault, tag: &str, memo_vecs: &[Embedded], item_vecs: &[Embedded]) -> Result<bool, String> {
    let mut slots = Vec::new();
    for e in memo_vecs {
        if let Some(slot) = datashield_core::memo::set_vec(&mut v.content.extra, &e.id, &e.vec, &e.fp) {
            slots.push(slot);
        }
    }
    let item_slot = (!item_vecs.is_empty()).then(|| {
        let live: Vec<String> = v.items().iter().map(|i| i.id.clone()).collect();
        rag::set_item_vectors(&mut v.content.extra, tag, item_vecs, &live)
    });
    if slots.is_empty() && item_slot.is_none() {
        return Ok(false);
    }
    v.content.bump_sync_counter("local");
    if v.save().is_err() {
        for s in &slots {
            datashield_core::memo::restore_vec(&mut v.content.extra, s);
        }
        if let Some(s) = item_slot {
            rag::restore_item_vectors(&mut v.content.extra, s);
        }
        return Err("save_failed".into());
    }
    Ok(true)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub id: String,
    pub snippet: String,
    /// Cosine similarity for a semantic hit; literal hits carry none.
    pub score: Option<f32>,
}

/// Literal search over the Memorandum (accent/case-blind, the core's ranking).
pub fn memo_literal(v: &Vault, query: &str) -> Vec<Hit> {
    let msgs = datashield_core::memo::messages(&v.content.extra);
    let items: Vec<(String, String)> = msgs.iter().map(|m| (m.id.clone(), rag::memo_embed_text(m))).collect();
    rag::search_literal(&items, query)
        .into_iter()
        .take(50)
        .map(|h| Hit { id: h.id, snippet: h.snippet, score: None })
        .collect()
}

/// Ranks `scope` against a query vector.
pub fn rank(v: &Vault, scope: IndexScope, query: &[f32], italian: bool) -> Vec<Hit> {
    const K: usize = 20;
    match scope {
        IndexScope::Memo => {
            let msgs = datashield_core::memo::messages(&v.content.extra);
            rag::search_semantic(&rag::memo_index(&msgs), query, K)
                .into_iter()
                .map(|h| {
                    let snippet = msgs.iter().find(|m| m.id == h.id).map(|m| rag::preview(&rag::memo_embed_text(m))).unwrap_or_default();
                    Hit { id: h.id, snippet, score: Some(h.score) }
                })
                .collect()
        }
        IndexScope::Items => {
            let texts = item_texts(v, italian);
            let stored = rag::read_item_vectors(&v.content.extra);
            rag::search_semantic(&rag::item_index(&texts, &stored), query, K)
                .into_iter()
                .map(|h| {
                    let snippet = texts.iter().find(|(id, _)| *id == h.id).map(|(_, t)| rag::preview(t)).unwrap_or_default();
                    Hit { id: h.id, snippet, score: Some(h.score) }
                })
                .collect()
        }
    }
}

/// A semantic search: catch the index up first (a message written a second
/// ago must be findable), embed the query, rank. Blocking: worker only.
pub fn search(state: &AppState, scope: IndexScope, query: &str) -> Result<Vec<Hit>, String> {
    let embedder = {
        let rag = state.semantic.rag();
        if !rag.model_present() {
            return Err("model_absent".into());
        }
        rag.embedder()
    };
    let _ = index_once(state);
    let mut q = zeroize::Zeroizing::new(query.trim().to_string());
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let vec = embedder.embed_query(&q).map_err(|e| e.to_string())?;
    q.clear();
    let it = state.dir().map(|d| italian(d)).unwrap_or(false);
    let guard = state.vault();
    let v = guard.as_ref().ok_or("locked")?;
    Ok(rank(v, scope, &vec, it))
}

#[cfg(test)]
mod tests {
    use super::*;
    use datashield_core::rag::{Embedder, MockEmbedder};

    #[test]
    fn model_dir_detection_uses_the_tui_cache_layout() {
        let d = tempfile::tempdir().unwrap();
        let models = prefs::models_dir(&d.path().join("UsersVaultData"));
        assert_eq!(models, d.path().join("models"), "the TUI's <data dir>/models");
        assert!(!rag::is_model_present(&models));
        let snap = models.join("models--intfloat--multilingual-e5-small/snapshots/abc");
        std::fs::create_dir_all(snap.join("onnx")).unwrap();
        for f in ["onnx/model.onnx", "tokenizer.json", "config.json", "special_tokens_map.json"] {
            std::fs::write(snap.join(f), b"x").unwrap();
        }
        assert!(!rag::is_model_present(&models), "a half download is not present");
        std::fs::write(snap.join("tokenizer_config.json"), b"x").unwrap();
        assert!(rag::is_model_present(&models));
        assert!(prefs::model_present(&models), "the settings check agrees");
    }

    #[test]
    fn vectors_land_with_the_tui_fingerprints_and_rank() {
        use datashield_core::crypto::{Algorithm, KdfSpec, Pbkdf2Hash};
        let d = tempfile::tempdir().unwrap();
        let kdf = KdfSpec::Pbkdf2 { hash: Pbkdf2Hash::Sha256, iterations: 1000 };
        let mut v = Vault::create(d.path(), "rag", "a-long-password", Algorithm::Aes256Gcm, kdf, "Vanilla").unwrap();
        crate::memo::send(&mut v, crate::memo::compose("le chiavi sono sotto il tappeto", None, None).unwrap()).unwrap();
        let e = MockEmbedder;
        let tag = e.tag();
        let pending = rag::memo_pending(&datashield_core::memo::messages(&v.content.extra), tag);
        assert_eq!(pending.len(), 1);
        let vecs = e.embed_passages(&[pending[0].text.clone()]).unwrap();
        let emb = vec![Embedded { id: pending[0].id.clone(), fp: rag::fingerprint(tag, &pending[0].text), vec: vecs[0].clone() }];
        assert!(write_vectors(&mut v, tag, &emb, &[]).unwrap());
        assert!(rag::memo_pending(&datashield_core::memo::messages(&v.content.extra), tag).is_empty(), "fresh now");
        let q = e.embed_passages(&["le chiavi sono sotto il tappeto".into()]).unwrap().remove(0);
        let hits = rank(&v, IndexScope::Memo, &q, true);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].score.unwrap() > 0.99);
        assert_eq!(memo_literal(&v, "TAPPETO")[0].id, hits[0].id);
    }
}
