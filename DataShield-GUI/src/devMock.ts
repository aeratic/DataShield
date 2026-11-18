// Browser-only preview backend (vite dev outside Tauri). Fake demo data.
import type { AllPrefs, CategoryInfo, Draft, ItemDetail, Overview, TemplateField, VaultCard, VaultTech } from "./api";

type F = ItemDetail["fields"][number];
const f = (index: number, key: string, role: F["role"], value: string | null, extra: Partial<F> = {}): F => ({
  index, key, label: null, kind: role === "password" ? "password" : role === "website" ? "url" : role === "notes" ? "note" : role === "totp" ? "totp" : "text", role, secret: value === null, value, revealable: true, totpValid: false, ...extra,
});

const details: ItemDetail[] = [
  { id: "1", label: "Northwind Bank", category: "login", favorite: true, modified: "2026-11-03", created: "2024-03-12", createdAt: "2024-03-12T09:14:02Z", modifiedAt: "2026-11-03T18:40:51Z", fields: [
    f(0, "username", "username", "p.rossi.demo"), f(1, "password", "password", null),
    f(2, "totp", "totp", null, { revealable: false, totpValid: true }),
    f(3, "url", "website", "northwind-bank.example"),
    f(4, "notes", "notes", "Branch in Via Roma. Card reader for transfers is in the desk drawer."),
  ] },
  { id: "2", label: "Lumen Mail", category: "email", favorite: true, modified: "2026-10-01", created: null, createdAt: null, modifiedAt: null, fields: [
    f(0, "email", "username", "parzival@lumen.example"), f(1, "password", "password", null) ] },
  { id: "3", label: "Visa ending 4417", category: "credit_card", favorite: true, modified: null, created: null, createdAt: null, modifiedAt: null, fields: [
    f(0, "cardholder", "other", "Paolo Rossi"), f(1, "number", "other", null), f(2, "expiry", "other", "08/29") ] },
  { id: "4", label: "Atlas Cloud Console", category: "login", favorite: false, modified: null, created: null, createdAt: null, modifiedAt: null, fields: [
    f(0, "username", "username", "admin@atlas.example") ] },
  { id: "5", label: "Boiler service code", category: "note", favorite: false, modified: null, created: null, createdAt: null, modifiedAt: null, fields: [
    f(0, "body", "notes", null) ] },
  { id: "6", label: "Home Wi-Fi", category: "wifi", favorite: false, modified: null, created: null, createdAt: null, modifiedAt: null, fields: [
    f(0, "ssid", "other", "Casa-5G"), f(1, "password", "password", null) ] },
];

// the Core's BUILTINS templates (key, type, secret), for the editor preview
const T = (spec: string): TemplateField[] => spec.split(" ").map((x) => {
  const [key, kind, sec] = x.split(":");
  return { key, kind, label: null, secret: sec === "s" };
});
let cats: CategoryInfo[] = [
  ["email", "email:email password:password:s totp:totp:s recovery_email:email url:url notes:note"],
  ["account", "username:username email:email password:password:s url:url totp:totp:s notes:note"],
  ["login", "username:username email:email password:password:s url:url notes:note"],
  ["credit_card", "cardholder:text brand:text number:card_number:s expiry:expiry cvv:pin:s pin:pin:s issuing_bank:text url:url notes:note"],
  ["api_key", "service:text key_id:text api_key:password:s api_secret:password:s environment:text url:url expires:date notes:note"],
  ["note", "body:note:s url:url"],
  ["ssh_key", "host:text port:number username:username private_key:note:s passphrase:password:s public_key:note url:url notes:note"],
  ["wifi", "ssid:text password:password:s security:text url:url notes:note"],
  ["identity", "full_name:text birth_date:date fiscal_code:text:s document_type:text document_number:text:s issued:date expires:date url:url notes:note photo_front:image:s photo_back:image:s"],
].map(([id, spec]) => ({ id, name: null, custom: false, icon: null, template: T(spec) }));
const secrets = new Map<string, string>(); // `${id}:${index}` -> value
const roleOf = (kind: string, key: string): F["role"] =>
  kind === "username" || kind === "email" && key === "email" ? "username" : kind === "password" && key === "password" ? "password"
  : kind === "totp" ? "totp" : kind === "url" ? "website" : kind === "note" ? "notes" : "other";
const today = () => new Date().toISOString().slice(0, 10);

function overviewNow(): Overview {
  const ids = [...cats.filter((c) => !c.custom).map((c) => c.id), ...cats.filter((c) => c.custom).map((c) => c.id)];
  return {
    name: openName,
    categories: ids.map((id) => {
      const c = cats.find((x) => x.id === id)!;
      return { id, name: c.name, custom: c.custom, icon: c.icon, count: details.filter((d) => d.category === id).length };
    }).filter((c) => c.count > 0 || c.custom),
    items: details.map((d) => ({
      id: d.id, label: d.label, category: d.category, favorite: d.favorite,
      subtitle: d.fields.find((x) => x.value && x.role !== "notes")?.value ?? null,
      website: d.fields.find((x) => x.role === "website")?.value ?? null,
    })).sort((a, b) => a.label.localeCompare(b.label)),
  };
}

function saveDraft(draft: Draft): string {
  if (!draft.label.trim()) throw "no_label";
  const old = draft.id ? details.find((d) => d.id === draft.id) : undefined;
  if (draft.id && !old) throw "not_found";
  const id = old?.id ?? String(Date.now());
  const fields: F[] = [];
  const nextSecrets = new Map<number, string>();
  for (const d of draft.fields) {
    const prev = d.orig !== null ? old?.fields.find((f) => f.index === d.orig) : undefined;
    let value = d.image ? "image" : d.value ?? (prev ? (prev.secret ? secrets.get(`${id}:${prev.index}`) ?? "demo-secret" : prev.value ?? "") : "");
    if (d.kind !== "note") value = value.trim();
    if (!value) continue;
    const secret = prev && prev.kind === d.kind ? prev.secret : ["password", "pin", "totp", "card_number", "image"].includes(d.kind) || d.key === "private_key";
    const index = fields.length;
    const key = prev?.key ?? d.key ?? (d.label ?? d.kind).toLowerCase().replace(/[^a-z0-9]+/g, "_");
    if (secret) nextSecrets.set(index, value);
    fields.push(f(index, key, roleOf(d.kind, key), secret ? null : value, { kind: d.kind, label: d.label, secret, revealable: d.kind !== "image" && d.kind !== "totp", totpValid: d.kind === "totp" }));
  }
  [...secrets.keys()].filter((k) => k.startsWith(`${id}:`)).forEach((k) => secrets.delete(k));
  nextSecrets.forEach((v, i) => secrets.set(`${id}:${i}`, v));
  const now = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const next: ItemDetail = {
    id, label: draft.label.trim(), category: draft.category, favorite: draft.favorite, fields,
    modified: old ? today() : null, created: old?.created ?? today(), createdAt: old?.createdAt ?? now, modifiedAt: old ? now : null,
  };
  if (old) details[details.indexOf(old)] = next;
  else details.push(next);
  return id;
}

let open = false;
let openName = "Demo";
const extraVaults: VaultCard[] = [];
const tech = (name: string, algorithm: string, kdf: string, kdfParams: string, size: number): VaultTech => ({
  algorithm, kdf, kdfParams, version: 4, size, modified: Math.floor(Date.now() / 1000) - 7200,
  path: `/Users/demo/Library/Application Support/DataShield/UsersVaultData/${[...name].map((c) => c.charCodeAt(0).toString(16)).join("")}.vault`,
});
let prefs: AllPrefs = {
  gui: { mode: "user", theme: "system", language: "auto" },
  settings: {
    lang: "en", autolock: "5m", confirmExit: false, reduceMotion: false, favicons: true, loginAssist: false, loginTokenSet: false,
    apiVaultUnlock: false, apiExposeItems: false, apiExposeMemo: false, apiReveal: false, apiTotp: false,
    apiPort: 7737, apiSessionTtl: "15m", apiTokenFile: false, ragItems: false, ragMemo: false,
  },
  dataDir: "/Users/demo/Library/Application Support/DataShield",
};
try { const g = localStorage.getItem("ds-mock-gui"); if (g) prefs.gui = JSON.parse(g); } catch { /* preview only */ }
const camel = (k: string) => k.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
const lockedCbs: (() => void)[] = [];
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const devMock = {
  listVaults: async (): Promise<VaultCard[]> => [
    { name: "Demo", items: 6, lastOpened: Math.floor(Date.now() / 1000) - 86400, tech: tech("Demo", "AES-256-GCM", "Argon2id", "m=64 MiB · t=3 · p=1", 5321) },
    { name: "Aeratic", items: 58, lastOpened: Math.floor(Date.now() / 1000) - 600, tech: tech("Aeratic", "XChaCha20-Poly1305", "scrypt", "N=2^15 · r=8 · p=1", 48211) },
    { name: "Famiglia", items: null, lastOpened: null, tech: tech("Famiglia", "AES-256-GCM-SIV", "PBKDF2-SHA256", "600000 iterations", 2210) },
    ...extraVaults,
  ],
  unlock: async (n: string, p: string) => { await wait(300); if (p !== "demo") throw "wrong_password"; open = true; openName = n; },
  lock: async () => { open = false; },
  heartbeat: async () => {},
  overview: async () => { if (!open) throw "locked"; return overviewNow(); },
  detail: async (id: string) => { const d = details.find((x) => x.id === id); if (!d) throw "not_found"; return structuredClone(d); },
  reveal: async (id: string, index: number) => secrets.get(`${id}:${index}`) ?? "demo-revealed-value",
  copy: async () => {},
  totp: async () => { const s = Math.floor(Date.now() / 1000); return { code: String(482913 + Math.floor(s / 30) % 7).padStart(6, "0"), remaining: 30 - (s % 30) }; },
  openWebsite: async () => {},
  favicon: async () => null,
  imageField: async () => null,
  onLocked: async (cb: () => void) => { lockedCbs.push(cb); return () => {}; },
  getPrefs: async () => structuredClone(prefs),
  setGuiPref: async (key: string, value: string) => {
    prefs = { ...prefs, gui: { ...prefs.gui, [key]: value } };
    try { localStorage.setItem("ds-mock-gui", JSON.stringify(prefs.gui)); } catch { /* preview only */ }
    return structuredClone(prefs);
  },
  setSetting: async (key: string, value: unknown) => {
    const s = { ...prefs.settings, [camel(key)]: value };
    if (key === "login_assist" && value) s.loginTokenSet = true;
    prefs = { ...prefs, settings: s };
    return structuredClone(prefs);
  },
  regenerateLoginToken: async () => structuredClone(prefs),
  copyToken: async () => {},
  devStatus: async () => ({ dataDir: prefs.dataDir, agent: { file: false, port: prefs.settings.apiPort, listening: false }, modelPresent: false }),
  quit: async () => {},
  onConfirmExit: async () => () => {},
  saveItem: async (draft: Draft) => { await wait(150); return saveDraft(draft); },
  deleteItem: async (id: string) => { const i = details.findIndex((d) => d.id === id); if (i < 0) throw "not_found"; details.splice(i, 1); },
  setFavorite: async (id: string, on: boolean) => { const d = details.find((x) => x.id === id); if (!d) throw "not_found"; d.favorite = on; return on; },
  categories: async () => structuredClone(cats),
  addCategory: async (name: string, icon: string | null) => {
    const id = name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "");
    if (!id) throw "bad_name";
    if (cats.some((c) => c.id === id || c.name?.toLowerCase() === name.trim().toLowerCase())) throw "name_taken";
    cats = [...cats, { id, name: name.trim(), custom: true, icon, template: T("notes:note") }];
    return id;
  },
  renameCategory: async (id: string, name: string, icon: string | null) => {
    if (!name.trim()) throw "bad_name";
    cats = cats.map((c) => (c.id === id ? { ...c, name: name.trim(), icon: icon ?? c.icon } : c));
  },
  deleteCategory: async (id: string, moveTo: string | null) => {
    const users = details.filter((d) => d.category === id);
    if (users.length && !moveTo) throw "category_not_empty";
    users.forEach((d) => (d.category = moveTo!));
    cats = cats.filter((c) => c.id !== id);
  },
  generatePassword: async (length: number, symbols: boolean) => {
    const a = "abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789" + (symbols ? "!#$%&*+-=?@^_~.:;" : "");
    const r = crypto.getRandomValues(new Uint32Array(length));
    return Array.from(r, (x) => a[x % a.length]).join("");
  },
  pickImage: async () => null,
  cryptoChoices: async () => ({
    algorithms: ["AES-256-GCM", "AES-128-GCM", "AES-256-GCM-SIV", "AES-128-GCM-SIV", "ChaCha20-Poly1305", "XChaCha20-Poly1305", "AES-256-EAX", "AES-256-CCM", "AES-256-OCB3", "Ascon-128a", "Deoxys-II-256"].map((name) => ({ name, note: "", hardened: true })),
    kdfs: ["Argon2id", "Argon2i", "Argon2d", "scrypt", "bcrypt-pbkdf", "PBKDF2-SHA256", "PBKDF2-SHA512", "PBKDF2-SHA1", "HKDF-SHA256", "BLAKE3"].map((name) => ({ name, note: "", hardened: !/HKDF|BLAKE3/.test(name) })),
    defaultAlgorithm: "AES-256-GCM", defaultKdf: "Argon2id",
  }),
  createVault: async (v: { name: string; password: string; confirm: string; algorithm: string | null; kdf: string | null }) => {
    await wait(400);
    if (!v.name.trim()) throw "bad_name";
    if (["Demo", "Aeratic", "Famiglia", ...extraVaults.map((x) => x.name)].includes(v.name.trim())) throw "vault_exists";
    if (v.password.length < 8) throw "password_too_short";
    if (v.password !== v.confirm) throw "password_mismatch";
    extraVaults.push({ name: v.name.trim(), items: 0, lastOpened: Math.floor(Date.now() / 1000), tech: tech(v.name, v.algorithm ?? "AES-256-GCM", v.kdf ?? "Argon2id", "", 412) });
    open = true; openName = v.name.trim();
  },
  changePassword: async (current: string, next: string, confirm: string) => {
    await wait(300);
    if (current !== "demo") throw "wrong_password";
    if (next.length < 8) throw "password_too_short";
    if (next !== confirm) throw "password_mismatch";
  },
  pickVaultFile: async () => "Archivio.vault",
  importVault: async (password: string) => { await wait(300); if (password !== "demo") throw "wrong_password"; open = true; openName = "Archivio"; return "Archivio"; },
};
