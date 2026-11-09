//! Where the vaults live. The SAME directory the TUI uses
//! (`DataShield-TUI/src/paths.rs`), so both apps see the same vaults:
//! `<platform data dir>/DataShield/UsersVaultData`, or
//! `$DATASHIELD_HOME/UsersVaultData` when that variable is set and non-empty.

use std::path::PathBuf;

pub fn vaults_dir() -> Result<PathBuf, String> {
    let base = match std::env::var_os("DATASHIELD_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => directories::ProjectDirs::from("", "", "DataShield")
            .ok_or_else(|| "no data directory on this platform".to_string())?
            .data_dir()
            .to_path_buf(),
    };
    let dir = base.join("UsersVaultData");
    create_private_dir(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[cfg(unix)]
fn create_private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

#[cfg(not(unix))]
fn create_private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}
