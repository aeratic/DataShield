//! SSH sync, per vault, through `datashield_core::sync`: the same sidecar
//! (`<hex>.sync.toml`), the same fields and the same system `ssh` / `sftp`
//! the TUI uses. Only the OPEN vault can sync (reading the remote counter
//! needs its key, which never leaves this process).

use datashield_core::sync::{self, SyncConfig, SyncOutcome};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The editable half of the sidecar (the baseline counter, the re-key flag and
/// the last-sync stamp are kept as they are by [`save`]).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SyncForm {
    pub host: String,
    pub user: String,
    /// Remote directory; empty means the TUI's default `~/.datashield`.
    pub remote_dir: String,
    /// Explicit key; empty = ssh-agent / `~/.ssh/config`.
    pub key_path: String,
    pub auto: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncInfo {
    pub form: SyncForm,
    pub last_synced: Option<String>,
    /// The two system commands a round runs (developer mode shows them).
    pub commands: Vec<String>,
}

pub fn load(dir: &Path, name: &str) -> Option<SyncInfo> {
    let c = SyncConfig::load(dir, name)?;
    Some(SyncInfo {
        commands: c.command_preview(name),
        last_synced: c.last_synced.clone(),
        form: SyncForm { host: c.host, user: c.user, remote_dir: c.remote_dir, key_path: c.key_path, auto: c.auto },
    })
}

/// Writes the sidecar exactly as the TUI's setup form does: host and user are
/// required, an empty directory is `~/.datashield`, and the baseline counter,
/// the pending re-key flag and the last-sync stamp survive a re-setup.
pub fn save(dir: &Path, name: &str, f: SyncForm) -> Result<SyncInfo, String> {
    let (host, user) = (f.host.trim().to_string(), f.user.trim().to_string());
    if host.is_empty() || user.is_empty() {
        return Err("sync_required".into());
    }
    if host.starts_with('-') || user.starts_with('-') || host.contains(char::is_whitespace) || user.contains(char::is_whitespace) {
        return Err("sync_bad_host".into());
    }
    let prev = SyncConfig::load(dir, name);
    let remote_dir = f.remote_dir.trim();
    let cfg = SyncConfig {
        host,
        user,
        remote_dir: if remote_dir.is_empty() { "~/.datashield".into() } else { remote_dir.into() },
        key_path: f.key_path.trim().into(),
        auto: f.auto,
        last_synced: prev.as_ref().and_then(|c| c.last_synced.clone()),
        rekeyed: prev.as_ref().is_some_and(|c| c.rekeyed),
        base_counter: prev.map(|c| c.base_counter).unwrap_or(0),
    };
    cfg.save(dir, name).map_err(|_| "save_failed".to_string())?;
    load(dir, name).ok_or_else(|| "save_failed".into())
}

/// Removes the sidecar: this vault stops syncing (nothing remote is touched).
pub fn remove(dir: &Path, name: &str) -> Result<(), String> {
    match std::fs::remove_file(datashield_core::vault::sync_path(dir, name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("save_failed".into()),
    }
}

/// What a round ended in, for the toast.
#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    /// pushed | pulled | up_to_date | diverged | failed
    pub kind: &'static str,
    /// ssh's own words on a failure (already made actionable by the core).
    pub message: Option<String>,
    pub local: Option<u64>,
    pub remote: Option<u64>,
    pub last_synced: Option<String>,
}

/// Persists the advanced baseline the way the TUI's `poll_sync` does.
pub fn settle(dir: &Path, name: &str, result: &sync::SyncResult) -> Option<String> {
    let reconciled = matches!(result.outcome, SyncOutcome::Pushed | SyncOutcome::Pulled(_) | SyncOutcome::UpToDate);
    let mut cfg = SyncConfig::load(dir, name)?;
    if let Some(base) = result.new_base {
        cfg.base_counter = base;
        cfg.last_synced = Some(datashield_core::model::now_rfc3339());
        if reconciled {
            cfg.rekeyed = false;
        }
        let _ = cfg.save(dir, name);
    }
    cfg.last_synced
}

pub fn report(outcome: &SyncOutcome, last_synced: Option<String>) -> SyncReport {
    let (kind, message, local, remote) = match outcome {
        SyncOutcome::Pushed => ("pushed", None, None, None),
        SyncOutcome::Pulled(_) => ("pulled", None, None, None),
        SyncOutcome::UpToDate => ("up_to_date", None, None, None),
        SyncOutcome::Diverged { local, remote } => ("diverged", None, Some(*local), Some(*remote)),
        SyncOutcome::Failed(e) => ("failed", Some(e.clone()), None, None),
    };
    SyncReport { kind, message, local, remote, last_synced }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(host: &str, user: &str) -> SyncForm {
        SyncForm { host: host.into(), user: user.into(), remote_dir: String::new(), key_path: "~/.ssh/id_ed25519".into(), auto: true }
    }

    #[test]
    fn config_round_trips_through_the_tui_sidecar() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(d.path(), "Demo").is_none());
        let info = save(d.path(), "Demo", form(" vps.example ", "bruno")).unwrap();
        assert_eq!(info.form.host, "vps.example");
        assert_eq!(info.form.remote_dir, "~/.datashield", "the TUI default");
        // the file is the core's SyncConfig: the TUI reads it back unchanged
        let core = SyncConfig::load(d.path(), "Demo").unwrap();
        assert_eq!((core.host.as_str(), core.user.as_str(), core.auto), ("vps.example", "bruno", true));
        assert_eq!(core.key_path, "~/.ssh/id_ed25519");
        assert!(info.commands[0].starts_with("ssh -o BatchMode=yes"));
        assert!(info.commands[0].contains("-i ~/.ssh/id_ed25519 bruno@vps.example true"));
        // the baseline survives a re-setup
        let mut c = core.clone();
        c.base_counter = 41;
        c.last_synced = Some("2026-11-01T10:00:00Z".into());
        c.save(d.path(), "Demo").unwrap();
        let again = save(d.path(), "Demo", SyncForm { remote_dir: "/srv/ds".into(), ..form("vps.example", "bruno") }).unwrap();
        assert_eq!(again.last_synced.as_deref(), Some("2026-11-01T10:00:00Z"));
        assert_eq!(SyncConfig::load(d.path(), "Demo").unwrap().base_counter, 41);
        assert_eq!(again.form.remote_dir, "/srv/ds");
        remove(d.path(), "Demo").unwrap();
        assert!(load(d.path(), "Demo").is_none());
    }

    #[test]
    fn config_refuses_what_ssh_would_misread() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(save(d.path(), "Demo", form("", "bruno")), Err("sync_required".into()));
        assert_eq!(save(d.path(), "Demo", form("-oProxyCommand=x", "bruno")), Err("sync_bad_host".into()));
        assert!(load(d.path(), "Demo").is_none());
    }
}
