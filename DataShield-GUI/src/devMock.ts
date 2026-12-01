// Browser-only preview backend (vite dev outside Tauri). Fake demo data.
import type { AllPrefs, CategoryInfo, Draft, Hit, ItemDetail, MemoMessage, Overview, RagView, SyncForm, SyncInfo, TemplateField, VaultCard, VaultTech } from "./api";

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
    where: "local",
    modified: Math.floor(Date.now() / 1000) - 3 * 3600,
    tech: { algorithm: "AES-256-GCM", kdf: "Argon2id", kdfParams: "m=64 MiB · t=3 · p=1", version: 4, size: 9852, modified: Math.floor(Date.now() / 1000) - 3 * 3600, path: `~/Library/Application Support/DataShield/UsersVaultData/${openName}.vault` },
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

// ---- memorandum, semantic search, sync, pairing (preview only) ----
const ago = (h: number) => new Date(Date.now() - h * 3600_000).toISOString().replace(/\.\d+Z$/, "Z");
const receipt = "data:image/svg+xml;utf8," + encodeURIComponent(
  `<svg xmlns='http://www.w3.org/2000/svg' width='480' height='320'><rect width='480' height='320' fill='#e6dfd2'/><rect x='150' y='30' width='180' height='260' rx='6' fill='#f7f4ee' stroke='#16202b' stroke-opacity='.15'/>` +
  `<g fill='#16202b' fill-opacity='.55'><rect x='175' y='60' width='130' height='10' rx='3'/><rect x='175' y='90' width='90' height='7' rx='3'/><rect x='175' y='108' width='110' height='7' rx='3'/><rect x='175' y='126' width='70' height='7' rx='3'/><rect x='175' y='230' width='130' height='12' rx='3'/></g></svg>`);
let memo: MemoMessage[] = [
  { id: "m1", ts: ago(50), text: "The spare house keys are under the blue flower pot by the back door.", image: null, indexed: true },
  { id: "m2", ts: ago(49.5), text: "Boiler technician: Marco, comes on Tuesdays.\nCall before 9.", image: null, indexed: true },
  { id: "m3", ts: ago(26), text: "", image: { mime: "image/png", bytes: 40213, caption: "Receipt for the new router" }, indexed: true },
  { id: "m4", ts: ago(2), text: "Il codice del cancello è cambiato, chiedi a Luca.", image: null, indexed: false },
];
const memoPics = new Map<string, string>([["m3", receipt]]);
let staged: string | null = null;
let rag: RagView = { state: "absent", present: false, downloadBytes: null, expectedBytes: 487_352_545, error: null, itemsIndexed: 0, itemsTotal: 6, memoIndexed: 0, memoTotal: 4 };
let ragTimer: ReturnType<typeof setInterval> | null = null;
const ragCbs: (() => void)[] = [];
const ragTick = () => ragCbs.forEach((cb) => cb());
const words = (s: string) => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").split(/[^a-z0-9]+/).filter((w) => w.length > 2);
const SYN: Record<string, string[]> = { chiavi: ["keys", "key"], keys: ["chiavi", "key"], casa: ["house", "home"], bank: ["banca", "money"], soldi: ["bank", "money", "card"], wifi: ["network", "rete"], rete: ["wifi", "network"], caldaia: ["boiler"], cancello: ["gate"] };
function semantic(texts: [string, string][], q: string): Hit[] {
  const qs = new Set(words(q).flatMap((w) => [w, ...(SYN[w] ?? [])]));
  return texts.map(([id, text]) => {
    const ws = words(text);
    const hit = ws.filter((w) => [...qs].some((x) => w.startsWith(x.slice(0, 4)))).length;
    const score = Math.min(0.93, 0.62 + 0.09 * hit + (text.length % 7) / 200);
    return { id, snippet: text.replace(/\s+/g, " ").slice(0, 72) + (text.length > 72 ? "…" : ""), score, hit };
  }).filter((h) => h.hit > 0 || h.score > 0.66).sort((a, b) => b.score - a.score).slice(0, 8).map(({ id, snippet, score }) => ({ id, snippet, score }));
}
const memoText = (m: MemoMessage) => [m.text, m.image?.caption ?? ""].filter((x) => x.trim()).join("\n");
const itemText = (d: ItemDetail) => [d.label, d.category, ...d.fields.flatMap((f) => [f.key, f.value ?? ""])].filter(Boolean).join("\n");
const syncs: Record<string, SyncInfo> = {
  Aeratic: { form: { host: "vps.aeratic.example", user: "bruno", remoteDir: "~/.datashield", keyPath: "", auto: true }, lastSynced: ago(3), commands: [] },
};
const cmds = (f: SyncForm, name: string) => {
  const o = `-o BatchMode=yes -o PasswordAuthentication=no -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new${f.keyPath ? ` -i ${f.keyPath}` : ""}`;
  const hex = [...name].map((c) => c.charCodeAt(0).toString(16)).join("");
  return [`ssh ${o} ${f.user}@${f.host} true`, `sftp ${o} -b - ${f.user}@${f.host}   # get/put ${f.remoteDir.replace(/\/$/, "")}/${hex}.vault`];
};
const mockToken = "3f9c1a7be04d52c8a1f6e9d0b7c4a2e58d13f0c96b7a4e21d8c5f3a09b6e7d14";
let importProduct = "1password";
let progressCbs: ((done: number, total: number) => void)[] = [];
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const devMock = {
  listVaults: async (): Promise<VaultCard[]> => [
    { name: "Demo", items: 6, lastOpened: Math.floor(Date.now() / 1000) - 86400, tech: tech("Demo", "AES-256-GCM", "Argon2id", "m=64 MiB · t=3 · p=1", 5321), sync: !!syncs.Demo, lastSynced: syncs.Demo?.lastSynced ?? null, where: "local" },
    { name: "Aeratic", items: 58, lastOpened: Math.floor(Date.now() / 1000) - 600, tech: tech("Aeratic", "XChaCha20-Poly1305", "scrypt", "N=2^15 · r=8 · p=1", 48211), sync: !!syncs.Aeratic, lastSynced: syncs.Aeratic?.lastSynced ?? null, where: "local" },
    { name: "Famiglia", items: null, lastOpened: null, tech: tech("Famiglia", "AES-256-GCM-SIV", "PBKDF2-SHA256", "600000 iterations", 2210), sync: false, lastSynced: null, where: "local" },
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
  devStatus: async () => ({ dataDir: prefs.dataDir, agent: { file: false, port: prefs.settings.apiPort, listening: false }, modelPresent: rag.present, apiServer: "off" as const }),
  quit: async () => {},
  onConfirmExit: async () => () => {},
  // dispatch `new CustomEvent("ds:wake", { detail: "google.com" })` on window to fake one
  onLoginWake: async (cb: (host: string) => void) => {
    const on = (e: Event) => cb(String((e as CustomEvent).detail ?? "google.com"));
    window.addEventListener("ds:wake", on);
    return () => window.removeEventListener("ds:wake", on);
  },
  takeLoginWake: async () => null,
  onVaultChanged: async () => () => {},
  loginInBrowser: async () => {},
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
  pickImage: async () => { staged = receipt; return { token: "staged-1", preview: receipt, mime: "image/png", bytes: 52_114 }; },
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
    extraVaults.push({ name: v.name.trim(), items: 0, lastOpened: Math.floor(Date.now() / 1000), tech: tech(v.name, v.algorithm ?? "AES-256-GCM", v.kdf ?? "Argon2id", "", 412), sync: false, lastSynced: null, where: "local" });
    open = true; openName = v.name.trim();
  },
  changePassword: async (current: string, next: string, confirm: string) => {
    await wait(300);
    if (current !== "demo") throw "wrong_password";
    if (next.length < 8) throw "password_too_short";
    if (next !== confirm) throw "password_mismatch";
  },
  pickVaultFile: async () => "Archivio.vault",
  memoThread: async () => structuredClone(memo),
  memoSend: async (text: string, imageToken: string | null, caption: string | null) => {
    await wait(120);
    const id = `m${Date.now()}`;
    const image = imageToken && staged ? { mime: "image/png", bytes: 52_114, caption: caption?.trim() || null } : null;
    if (!text.trim() && !image) throw "nothing_to_copy";
    if (image && staged) memoPics.set(id, staged);
    staged = null;
    memo = [...memo, { id, ts: new Date().toISOString().replace(/\.\d+Z$/, "Z"), text: text.trim(), image, indexed: false }];
    rag = { ...rag, memoTotal: memo.length };
    return id;
  },
  memoImage: async (id: string) => memoPics.get(id) ?? null,
  memoCopy: async (id: string) => { if (!memo.some((m) => m.id === id)) throw "not_found"; },
  memoDelete: async (id: string) => { memo = memo.filter((m) => m.id !== id); },
  memoSearch: async (q: string): Promise<Hit[]> => {
    const n = q.trim().toLowerCase();
    if (!n) return [];
    return memo.filter((m) => memoText(m).toLowerCase().includes(n)).map((m) => ({ id: m.id, snippet: memoText(m).replace(/\s+/g, " ").slice(0, 72), score: null }));
  },
  ragStatus: async () => structuredClone(rag),
  ragDownload: async () => {
    rag = { ...rag, state: "downloading", downloadBytes: null, error: null };
    if (ragTimer) clearInterval(ragTimer);
    ragTimer = setInterval(() => {
      const next = (rag.downloadBytes ?? 0) + 41_000_000;
      if (next >= rag.expectedBytes) {
        clearInterval(ragTimer!); ragTimer = null;
        rag = { ...rag, state: "ready", present: true, downloadBytes: null, itemsIndexed: prefs.settings.ragItems ? details.length : 0, itemsTotal: details.length, memoIndexed: prefs.settings.ragMemo ? memo.length : 0, memoTotal: memo.length };
      } else rag = { ...rag, downloadBytes: next };
      ragTick();
    }, 400);
    return structuredClone(rag);
  },
  ragCancel: async () => { if (ragTimer) clearInterval(ragTimer); ragTimer = null; rag = { ...rag, state: "absent", downloadBytes: null }; return structuredClone(rag); },
  ragReindex: async () => {
    if (!rag.present) return;
    rag = { ...rag, itemsIndexed: prefs.settings.ragItems ? details.length : 0, itemsTotal: details.length, memoIndexed: prefs.settings.ragMemo ? memo.length : 0, memoTotal: memo.length };
    memo = memo.map((m) => ({ ...m, indexed: prefs.settings.ragMemo }));
    ragTick();
  },
  semanticSearch: async (q: string, scope: "items" | "memo") => {
    if (!rag.present) throw "model_absent";
    await wait(350);
    return scope === "memo" ? semantic(memo.map((m) => [m.id, memoText(m)]), q) : semantic(details.map((d) => [d.id, itemText(d)]), q);
  },
  onRagChanged: async (cb: () => void) => { ragCbs.push(cb); return () => { const i = ragCbs.indexOf(cb); if (i >= 0) ragCbs.splice(i, 1); }; },
  syncGet: async (name: string) => (syncs[name] ? { ...structuredClone(syncs[name]), commands: cmds(syncs[name].form, name) } : null),
  syncSet: async (name: string, form: SyncForm) => {
    if (!form.host.trim() || !form.user.trim()) throw "sync_required";
    const f = { ...form, host: form.host.trim(), user: form.user.trim(), remoteDir: form.remoteDir.trim() || "~/.datashield" };
    syncs[name] = { form: f, lastSynced: syncs[name]?.lastSynced ?? null, commands: cmds(f, name) };
    return structuredClone(syncs[name]);
  },
  syncRemove: async (name: string) => { delete syncs[name]; },
  syncNow: async () => {
    await wait(1200);
    const s = syncs[openName];
    if (!s) throw "sync_unconfigured";
    s.lastSynced = new Date().toISOString().replace(/\.\d+Z$/, "Z");
    return { kind: "pushed" as const, message: null, local: null, remote: null, lastSynced: s.lastSynced };
  },
  onSynced: async () => () => {},
  revealLoginToken: async () => { if (!prefs.settings.loginTokenSet) throw "nothing_to_copy"; return mockToken; },
  browserInfo: async () => ({ name: "com.brave.Browser", family: "Chrome", storeUrl: null }),
  openStore: async () => {},
  // Settings › Import from: a fake 1Password-style preview, whatever the card
  importPick: async (product: string) => {
    await wait(250);
    const kdbx = product === "keepass";
    importProduct = product;
    return { name: kdbx ? "Passwords.kdbx" : product === "1password" ? "Ada.1pux" : `${product}-export.csv`, source: kdbx ? "keepass_kdbx" : "1password_1pux", product, format: kdbx ? "KDBX" : product === "1password" ? "1PUX" : "CSV", needsPassword: kdbx };
  },
  importInspect: async (password: string | null) => {
    await wait(500);
    if (importProduct === "keepass" && password !== "demo") throw "wrong_password";
    return {
      source: importProduct === "keepass" ? "keepass_kdbx" : "1password_1pux", product: importProduct, format: importProduct === "keepass" ? "KDBX" : "1PUX", total: 214,
      counts: [
        { id: "login", name: null, count: 162, new: false }, { id: "credit_card", name: null, count: 6, new: false },
        { id: "note", name: null, count: 23, new: false }, { id: "identity", name: null, count: 4, new: false },
        { id: "wifi", name: null, count: 3, new: false }, { id: "ssh_key", name: null, count: 2, new: false },
        { id: "software_licences", name: "Software licences", count: 9, new: true }, { id: "bank_accounts", name: "Bank accounts", count: 5, new: true },
      ],
      warnings: ["12 archived items were imported as ordinary items.", "2 passkeys cannot be moved between apps and were left out."],
      duplicates: 7, skipped: 3,
    };
  },
  importApply: async (_password: string | null, skipDuplicates: boolean) => {
    const total = 214;
    for (let done = 0; done <= total; done += 6) { progressCbs.forEach((cb) => cb(Math.min(done, total), total)); await wait(60); }
    progressCbs.forEach((cb) => cb(total, total));
    return { imported: skipDuplicates ? total - 7 : total, skipped: 3 + (skipDuplicates ? 7 : 0), categoriesCreated: 2 };
  },
  onImportProgress: async (cb: (done: number, total: number) => void) => {
    progressCbs.push(cb);
    return () => { progressCbs = progressCbs.filter((x) => x !== cb); };
  },
  importVault: async (password: string) => { await wait(300); if (password !== "demo") throw "wrong_password"; open = true; openName = "Archivio"; return "Archivio"; },
};
