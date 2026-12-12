# DataShield GUI: state of the work and how to pick it up again

Last revised 2026-12-12 (commit 1c51605 on `main`, pushed). Read this before touching the
desktop app after a pause; `README.md` has the run/build commands, `design/v2/DESIGN-SYSTEM.md`
the visual rules. This file is about *where things are* and *why they are that way*.

## 1. What exists

- **Shell**: Tauri 2, crate `datashield-gui` in `src-tauri/` (lib `datashield_gui_lib`), member of the
  root Cargo workspace. Plugins: opener, dialog, deep-link (scheme `datashield`), single-instance.
  Capabilities in `src-tauri/capabilities/default.json`.
- **Frontend**: React 18 + TypeScript + Vite (port 1420), `motion` for animation (LazyMotion domMax),
  plain CSS with tokens (`src/styles/tokens.css` + `src/styles/app.css`, ~1000 lines appended in
  order of work), `corner-shape: squircle` where supported. Every user-visible string lives in
  `src/strings.ts` (en + it). `src/api.ts` is the only place that calls `invoke`; `src/devMock.ts`
  is the browser-only fake backend (password `demo`) used for previews and screenshots.
- **Screens** (`src/components/`): `Access.tsx` (vault cards, unlock, create/import vault, the
  "pick a vault for the extension" banner), `VaultScreen.tsx` (sidebar, search, list, detail),
  `Detail.tsx` (fields rendered in stored order), `Editor.tsx` (field editor + password Generator
  modal), `Settings.tsx` (sections: general, vault, import, browser, developer), `ImportFrom.tsx`,
  `Semantic.tsx` (the "By meaning" toggle + model download flow), `Memo.tsx`, `Categories.tsx`,
  `Overview.tsx`.
- **Pixel aesthetics** (canvas): `Wave.tsx` (background wave, reacts to the `ds:strike` event),
  `Lightning.tsx`, `Embrace.tsx` (the Bayer-dither wipe used when entering a vault: cover 300 ms,
  uncover 340 ms), `WaveBar.tsx` (4 px cells, Bayer frontier, sine shading). **WaveBar is the
  standard look for every loading/progress state** in the product: use it, do not add spinners.
- **Mark**: `Mark.tsx` has `Mark` (flat 2D rhombus, TUI-style, `currentColor`), `MarkGold`
  (faceted gold app-icon rhombus, used top-left on Access) and `AeraticLockup`.
  App icon source: `design/icon/app-icon-1024.png` (+ `app-icon.html`). Extension icons derive
  from it (`extension/icons`, made with `sips`).
- **Localhost API** for the browser extension lives in Core (`datashield_core::api`, feature
  `api`, tiny_http, port 7737, 127.0.0.1 only) and is hosted by `src-tauri/src/server.rs`
  (`ApiHost`: re-reads settings.toml, 300 ms loop draining wake/save, status on/busy/off, retries
  every 3 s if the port is busy). Endpoints: /health, /login/{info,match,fill,claim,wake,totp,save}.
  `agent.json` (holds the admin token: never print it) is written only when `api_token_file` is on.
- **Deep link** `datashield://login?host=<host>` (`src-tauri/src/deeplink.rs`): the extension opens
  the app when it is closed; Access shows a banner; after unlock the page gets its logins.
  The scheme is registered only by the bundled app (`npm run tauri build`), not by `tauri dev`.
- **Import from** other managers: Core `datashield_core::import` (features `import`, `kdbx`), GUI
  commands `import_pick/import_inspect/import_apply` + `import-progress` event. Research and format
  notes in `design/import/RESEARCH.md`; vendor logos in `public/brands/` (see `BRANDS.md`).
- **Semantic search**: fastembed multilingual-e5-small (~487 MB) downloaded on consent to
  `<data dir>/DataShield/models`. Delete with `rm -rf` of that folder to test the flow again.
- **DMG**: `design/dmg/dmg-background.png` rendered by `design/dmg/render.mjs` (playwright);
  window layout in `tauri.conf.json` → `bundle.macOS.dmg`.
- **Extension** (`extension/`): MV3, Chrome + Firefox manifests, `build.sh` → `dist/`, fonts
  bundled, styled like the GUI. Load unpacked from `extension/dist/chrome`.

## 2. Conventions that are not obvious from the code

- Texts never interpolate the vault name where the product is meant ("DataShield", not the vault).
- Vault cards on Access: transparent, heavy blur (48 px). During the enter wipe the chosen card and
  its aura are hidden (`.access.leaving`) so nothing shows through the dither.
- Settings: Appearance and Search live inside General; Sync lives inside Vault.
- Modals use `Modal.tsx` with `.modal-head`, `.modal-actions`; the generator and the model-download
  consent are modals, not inline panels.
- Developer voice = green + mono, only in developer mode content.
- Nothing in commits, comments or published files mentions who or what wrote the code.

## 3. How the work is verified

- Browser mock: `npm run dev` (or `npx vite --port 1420`), open http://localhost:1420, password
  `demo`. Headless Chromium (playwright) screenshots of the mock are the proof for visual work;
  to catch a mid-animation frame, slow `performance.now` in the page.
- `npm run build` (tsc + vite), `cargo test --workspace`. One pre-existing TUI test fails:
  `ui::tests::an_inline_edited_image_row_takes_a_path_and_keeps_the_picture_when_empty`.
- Never develop against real vaults: `export DATASHIELD_HOME=$(mktemp -d)` and the
  `make_test_vault` example (see README). Screenshots use fake data only.
- If `tauri dev` says port 1420 is busy: `lsof -ti :1420 | xargs kill`.

## 4. Open items (as of 2026-12-12)

- Test in the bundled app: deep link from the extension, Access banner, DMG window.
- Test imports against real exports (1Password 1PUX, Bitwarden JSON, KeePass kdbx, CSVs).
- Intel Macs: no DMG yet. ONNX Runtime (feature `rag`) has no prebuilt x86_64-apple-darwin binary,
  so a universal build fails; an Intel build needs the semantic search feature-gated out of the GUI.
- Installers for macOS (arm64), Windows and Linux (deb/rpm/AppImage, x86_64 + arm64) are built by
  `.github/workflows/release.yml` on every `v*` tag (first one: v0.1.4). Linux needs glibc 2.38+.
- Signing + notarization once the Apple Developer account exists (needed for Touch ID too).
- Nice to have: Touch ID unlock (Secure Enclave wraps the master key, opt-in), browser name in the
  deep-link URL, real vendor logos for NordPass/Proton Pass/RoboForm, Bitwarden encrypted JSON,
  KeePass key files, extension store listing.
- Mobile app: study started 2026-12-12 (`docs/MOBILE-STUDY.md`).
