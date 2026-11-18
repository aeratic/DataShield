// The only door to the Rust side. Payloads carry non-secret values; a secret
// arrives only from revealField (to show it) and never from anything else.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ItemSummary = {
  id: string;
  label: string;
  category: string;
  subtitle: string | null;
  website: string | null;
  favorite: boolean;
};
export type CategoryCount = { id: string; name: string | null; count: number };
export type Overview = { name: string; categories: CategoryCount[]; items: ItemSummary[] };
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
export type VaultCard = { name: string; items: number | null; lastOpened: number | null; tech: VaultTech | null };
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
export type DevStatus = { dataDir: string; agent: { file: boolean; port: number; listening: boolean }; modelPresent: boolean };
export type TotpNow = { code: string; remaining: number };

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
};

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
};

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// In a plain browser (vite dev without Tauri) a fake backend with demo data
// lets the interface be previewed. It is never part of a production build.
let impl: Api = tauriApi;
if (!inTauri && import.meta.env.DEV) {
  impl = (await import("./devMock")).devMock;
}

export const api = impl;
