# DataShield GUI

The desktop app for DataShield (GPL-3.0-or-later). Tauri 2 shell in `src-tauri/`
(crate `datashield-gui`, a member of the root Cargo workspace) around
`datashield-core`; React 18 + TypeScript frontend in `src/`, built with Vite.

It reads the same vault directory as the TUI:
`<platform data dir>/DataShield/UsersVaultData`, or `$DATASHIELD_HOME/UsersVaultData`.

## Requirements
Rust (stable), Node 20+, npm. On macOS the Xcode command line tools.

## Run
```sh
cd DataShield-GUI
npm install
npm run tauri dev
```

## Try it on a throwaway vault
Never develop against your real vaults. Make a demo vault in a temp dir:
```sh
export DATASHIELD_HOME=$(mktemp -d)
DS_DEMO_PASSWORD=choose-one cargo run -p datashield-gui --example make_test_vault
npm run tauri dev        # same shell, so DATASHIELD_HOME is inherited
```

## Preview in a browser
`npm run dev` and open http://localhost:1420: outside Tauri a fake backend with
demo data is used (password `demo`). It is excluded from production builds.

## Build and test
```sh
cargo build -p datashield-gui      # app crate (debug)
cargo test -p datashield-gui
npm run build                      # type-check + frontend bundle
npm run tauri build                # packaged app
```

## Layout
- `src-tauri/src/lib.rs` commands, vault state, lock and idle auto-lock (10 min)
- `src-tauri/src/view.rs` what the webview may see (no secret values)
- `src-tauri/src/clip.rs` clipboard copy with the 20 s wipe
- `src/strings.ts` every interface string (i18n starts here)
- `src/styles/tokens.css` design tokens (dark theme = token swap)
- `design/` mockups and the design system
