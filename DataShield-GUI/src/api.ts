// The only door to the Rust side. Payloads carry non-secret values; a secret
// arrives only from revealField (to show it) and never from anything else.
import { invoke as rawInvoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ItemSummary = {
  id: string;
  label: string;
  category: string;
  subtitle: string | null;
  website: string | null;
  favorite: boolean;
};
export type CategoryCount = { id: string; name: string | null; count: number; custom: boolean; icon: string | null };
export type Overview = {
  name: string; categories: CategoryCount[]; items: ItemSummary[];
  /** where the vault lives, unix seconds of its last write, file facts (developer) */
  where: VaultWhere; modified: number | null; tech: VaultTech | null;
};
export type FieldRole = "username" | "password" | "totp" | "website" | "notes" | "other";
export type FieldView = {
  index: number;
  key: string;
  label: string | null;
  kind: string;
  role: FieldRole;
  secret: boolean;
  value: string | null;
  revealable: boolean;
  totpValid: boolean;
};
export type ItemDetail = {
  id: string;
  label: string;
  category: string;
  favorite: boolean;
  modified: string | null;
  created: string | null;
  /** raw RFC 3339 timestamps (developer panel) */
  createdAt: string | null;
  modifiedAt: string | null;
  fields: FieldView[];
};
/** An access-screen card: what this app recorded the last time it opened the vault. */
export type VaultTech = {
  algorithm: string; kdf: string; kdfParams: string; version: number; size: number; modified: number | null; path: string;
};
export type VaultCard = {
  name: string; items: number | null; lastOpened: number | null; tech: VaultTech | null;
  /** SSH sync configured, and the RFC 3339 of its last success */
  sync: boolean; lastSynced: string | null;
  /** where the vault lives: on this computer, in an Aeratic account, in an organization */
  where: VaultWhere;
};
export type VaultWhere = "local" | "cloud" | "org";
/** One Memorandum message. A photo carries metadata only; its picture comes from memoImage. */
export type MemoMessage = {
  id: string; ts: string; text: string;
  image: { mime: string; bytes: number; caption: string | null } | null;
  indexed: boolean;
};
/** A search hit; `score` only for a semantic one. */
export type Hit = { id: string; snippet: string; score: number | null };
export type RagView = {
  state: "absent" | "downloading" | "ready" | "indexing" | "failed";
  present: boolean; downloadBytes: number | null; expectedBytes: number; error: string | null;
  itemsIndexed: number; itemsTotal: number; memoIndexed: number; memoTotal: number;
};
/** The editable half of the TUI's sync sidecar (same fields). */
export type SyncForm = { host: string; user: string; remoteDir: string; keyPath: string; auto: boolean };
export type SyncInfo = { form: SyncForm; lastSynced: string | null; commands: string[] };
export type SyncReport = {
  kind: "pushed" | "pulled" | "up_to_date" | "diverged" | "failed";
  message: string | null; local: number | null; remote: number | null; lastSynced: string | null;
};
export type BrowserInfo = { name: string | null; family: string; storeUrl: string | null };
export type GuiPrefs = { mode: "user" | "developer"; theme: "system" | "light" | "dark"; language: "auto" | "it" | "en" };
/** The TUI's settings.toml, as the GUI shows it (tokens never included). */
export type Settings = {
  lang: string; autolock: "off" | "1m" | "5m" | "15m"; confirmExit: boolean; reduceMotion: boolean; favicons: boolean;
  loginAssist: boolean; loginTokenSet: boolean;
  apiVaultUnlock: boolean; apiExposeItems: boolean; apiExposeMemo: boolean; apiReveal: boolean; apiTotp: boolean;
  apiPort: number; apiSessionTtl: "5m" | "15m" | "1h" | "off"; apiTokenFile: boolean;
  ragItems: boolean; ragMemo: boolean;
};
export type AllPrefs = { gui: GuiPrefs; settings: Settings; dataDir: string };
/** The export picked in Settings › Import from (the path stays on the Rust side). */
export type ImportPicked = { name: string; source: string | null; product: string | null; format: string | null; needsPassword: boolean };
export type ImportPreview = {
  source: string; product: string; format: string; total: number;
  /** per category; `name` set for a custom category (new: the import creates it) */
  counts: { id: string; name: string | null; count: number; new: boolean }[];
  warnings: string[]; duplicates: number; skipped: number;
};
export type ImportReport = { imported: number; skipped: number; categoriesCreated: number };
export type DevStatus = { dataDir: string; agent: { file: boolean; port: number; listening: boolean }; modelPresent: boolean; apiServer: "on" | "busy" | "off" };
export type TotpNow = { code: string; remaining: number };
/** One slot of a category's template (metadata only). */
export type TemplateField = { key: string; kind: string; label: string | null; secret: boolean };
export type CategoryInfo = { id: string; name: string | null; custom: boolean; icon: string | null; template: TemplateField[] };
/** An editor row sent back to Rust. `value: null` keeps the stored value (an untouched secret). */
export type DraftField = { orig: number | null; key: string | null; kind: string; label: string | null; value: string | null; image: string | null };
export type Draft = { id: string | null; category: string; label: string; favorite: boolean; fields: DraftField[] };
export type PickedImage = { token: string; preview: string | null; mime: string; bytes: number };
export type CryptoChoice = { name: string; note: string; hardened: boolean };
export type CryptoChoices = { algorithms: CryptoChoice[]; kdfs: CryptoChoice[]; defaultAlgorithm: string; defaultKdf: string };
export type NewVault = { name: string; password: string; confirm: string; algorithm: string | null; kdf: string | null };

type Api = {
  listVaults(): Promise<VaultCard[]>;
  unlock(name: string, password: string): Promise<void>;
  lock(): Promise<void>;
  heartbeat(): Promise<void>;
  overview(): Promise<Overview>;
  detail(id: string): Promise<ItemDetail>;
  reveal(id: string, index: number): Promise<string>;
  copy(id: string, index: number): Promise<void>;
  totp(id: string, index: number): Promise<TotpNow>;
  openWebsite(id: string, index: number): Promise<void>;
  favicon(id: string): Promise<string | null>;
  imageField(id: string, index: number): Promise<string | null>;
  onLocked(cb: () => void): Promise<UnlistenFn>;
  getPrefs(): Promise<AllPrefs>;
  setGuiPref(key: keyof GuiPrefs, value: string): Promise<AllPrefs>;
  /** key in settings.toml spelling (snake_case) */
  setSetting(key: string, value: boolean | number | string): Promise<AllPrefs>;
  regenerateLoginToken(): Promise<AllPrefs>;
  copyToken(which: "login" | "api"): Promise<void>;
  devStatus(): Promise<DevStatus>;
  quit(): Promise<void>;
  onConfirmExit(cb: () => void): Promise<UnlistenFn>;
  /** a login page in the browser found no vault open */
  onLoginWake(cb: (host: string) => void): Promise<UnlistenFn>;
  /** a login request the webview missed while loading (app opened by a datashield:// link) */
  takeLoginWake(): Promise<string | null>;
  /** the vault changed from outside the webview (a login saved from the browser) */
  onVaultChanged(cb: () => void): Promise<UnlistenFn>;
  /** offers this item's login to the browser extension and opens its site */
  loginInBrowser(id: string): Promise<void>;
  saveItem(draft: Draft): Promise<string>;
  deleteItem(id: string): Promise<void>;
  setFavorite(id: string, on: boolean): Promise<boolean>;
  categories(): Promise<CategoryInfo[]>;
  addCategory(name: string, icon: string | null): Promise<string>;
  renameCategory(id: string, name: string, icon: string | null): Promise<void>;
  deleteCategory(id: string, moveTo: string | null): Promise<void>;
  /** A fresh password, for the editor input that asked only. */
  generatePassword(length: number, symbols: boolean): Promise<string>;
  /** Native file dialog on the Rust side; the picture is staged there. */
  pickImage(): Promise<PickedImage | null>;
  cryptoChoices(): Promise<CryptoChoices>;
  createVault(v: NewVault): Promise<void>;
  changePassword(current: string, next: string, confirm: string): Promise<void>;
  /** Native file dialog; returns the file name only. */
  pickVaultFile(): Promise<string | null>;
  importVault(password: string): Promise<string>;
  /** Settings › Import from: native dialog, detection with the product as a hint. */
  importPick(product: string): Promise<ImportPicked | null>;
  importInspect(password: string | null): Promise<ImportPreview>;
  importApply(password: string | null, skipDuplicates: boolean): Promise<ImportReport>;
  onImportProgress(cb: (done: number, total: number) => void): Promise<UnlistenFn>;
  memoThread(): Promise<MemoMessage[]>;
  /** text and/or a picture staged by pickImage */
  memoSend(text: string, imageToken: string | null, caption: string | null): Promise<string>;
  memoImage(id: string): Promise<string | null>;
  memoCopy(id: string, imageNote: string): Promise<void>;
  memoDelete(id: string): Promise<void>;
  memoSearch(query: string): Promise<Hit[]>;
  ragStatus(): Promise<RagView>;
  ragDownload(): Promise<RagView>;
  ragCancel(): Promise<RagView>;
  ragReindex(): Promise<void>;
  semanticSearch(query: string, scope: "items" | "memo"): Promise<Hit[]>;
  onRagChanged(cb: () => void): Promise<UnlistenFn>;
  syncGet(name: string): Promise<SyncInfo | null>;
  syncSet(name: string, form: SyncForm): Promise<SyncInfo>;
  syncRemove(name: string): Promise<void>;
  syncNow(): Promise<SyncReport>;
  onSynced(cb: (r: SyncReport) => void): Promise<UnlistenFn>;
  revealLoginToken(): Promise<string>;
  browserInfo(): Promise<BrowserInfo>;
  openStore(): Promise<void>;
};

// Development builds log every round trip slower than 30 ms, with its
// command name (never its arguments), to spot what makes the app wait.
const invoke: typeof rawInvoke = import.meta.env.DEV
  ? (async (cmd: string, args?: Record<string, unknown>) => {
      const t0 = performance.now();
      try {
        return await rawInvoke(cmd, args);
      } finally {
        const ms = performance.now() - t0;
        if (ms > 30) console.debug(`[ipc] ${cmd} ${ms.toFixed(1)} ms`);
      }
    }) as typeof rawInvoke
  : rawInvoke;

const tauriApi: Api = {
  listVaults: () => invoke<{ vaults: VaultCard[] }>("list_vaults").then((r) => r.vaults),
  unlock: (name, password) => invoke("unlock", { name, password }),
  lock: () => invoke("lock"),
  heartbeat: () => invoke("heartbeat"),
  overview: () => invoke("vault_overview"),
  detail: (id) => invoke("item_detail", { id }),
  reveal: (id, index) => invoke("reveal_field", { id, index }),
  copy: (id, index) => invoke("copy_field", { id, index }),
  totp: (id, index) => invoke("totp_code", { id, index }),
  openWebsite: (id, index) => invoke("open_website", { id, index }),
  favicon: (id) => invoke("favicon", { id }),
  imageField: (id, index) => invoke("image_field", { itemId: id, fieldIndex: index }),
  onLocked: (cb) => listen("vault-locked", cb),
  getPrefs: () => invoke("get_prefs"),
  setGuiPref: (key, value) => invoke("set_gui_pref", { key, value }),
  setSetting: (key, value) => invoke("set_setting", { key, value }),
  regenerateLoginToken: () => invoke("regenerate_login_token"),
  copyToken: (which) => invoke("copy_token", { which }),
  devStatus: () => invoke("dev_status"),
  quit: () => invoke("quit_app"),
  onConfirmExit: (cb) => listen("confirm-exit", cb),
  onLoginWake: (cb) => listen<{ host: string }>("login-wake", (e) => cb(e.payload.host)),
  onVaultChanged: (cb) => listen("vault-changed", cb),
  loginInBrowser: (id) => invoke("login_in_browser", { id }),
  saveItem: (draft) => invoke("save_item", { draft }),
  deleteItem: (id) => invoke("delete_item", { id }),
  setFavorite: (id, on) => invoke("set_favorite", { id, on }),
  categories: () => invoke("categories"),
  addCategory: (name, icon) => invoke("add_category", { name, icon }),
  renameCategory: (id, name, icon) => invoke("rename_category", { id, name, icon }),
  deleteCategory: (id, moveTo) => invoke("delete_category", { id, moveTo }),
  generatePassword: (length, symbols) => invoke("generate_password", { length, symbols }),
  pickImage: () => invoke("pick_image"),
  cryptoChoices: () => invoke("crypto_choices"),
  createVault: (v) => invoke("create_vault", { ...v }),
  changePassword: (current, next, confirm) => invoke("change_password", { current, new: next, confirm }),
  pickVaultFile: () => invoke("pick_vault_file"),
  importVault: (password) => invoke("import_vault", { password }),
  importPick: (product) => invoke("import_pick", { product }),
  importInspect: (password) => invoke("import_inspect", { password }),
  importApply: (password, skipDuplicates) => invoke("import_apply", { password, skipDuplicates }),
  onImportProgress: (cb) => listen<{ done: number; total: number }>("import-progress", (e) => cb(e.payload.done, e.payload.total)),
  memoThread: () => invoke("memo_thread"),
  memoSend: (text, imageToken, caption) => invoke("memo_send", { text, imageToken, caption }),
  memoImage: (id) => invoke("memo_image", { id }),
  memoCopy: (id, imageNote) => invoke("memo_copy", { id, imageNote }),
  memoDelete: (id) => invoke("memo_delete", { id }),
  memoSearch: (query) => invoke("memo_search", { query }),
  ragStatus: () => invoke("rag_status"),
  ragDownload: () => invoke("rag_download"),
  ragCancel: () => invoke("rag_cancel"),
  ragReindex: () => invoke("rag_reindex"),
  semanticSearch: (query, scope) => invoke("semantic_search", { query, scope }),
  onRagChanged: (cb) => listen("rag-changed", cb),
  syncGet: (name) => invoke("sync_get", { name }),
  syncSet: (name, form) => invoke("sync_set", { name, form }),
  syncRemove: (name) => invoke("sync_remove", { name }),
  syncNow: () => invoke("sync_now"),
  onSynced: (cb) => listen<SyncReport>("vault-synced", (e) => cb(e.payload)),
  revealLoginToken: () => invoke("reveal_login_token"),
  browserInfo: () => invoke("browser_info"),
  takeLoginWake: () => invoke("take_login_wake"),
  openStore: () => invoke("open_store"),
};

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// In a plain browser (vite dev without Tauri) a fake backend with demo data
// lets the interface be previewed. It is never part of a production build.
let impl: Api = tauriApi;
if (!inTauri && import.meta.env.DEV) {
  impl = (await import("./devMock")).devMock;
}

export const api = impl;
