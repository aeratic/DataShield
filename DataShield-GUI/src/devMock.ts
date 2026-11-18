// Browser-only preview backend (vite dev outside Tauri). Fake demo data.
import type { ItemDetail, Overview } from "./api";

type F = ItemDetail["fields"][number];
const f = (index: number, key: string, role: F["role"], value: string | null, extra: Partial<F> = {}): F => ({
  index, key, label: null, kind: key, role, secret: value === null, value, revealable: true, totpValid: false, ...extra,
});

const details: ItemDetail[] = [
  { id: "1", label: "Northwind Bank", category: "login", favorite: true, modified: "2026-11-03", created: "2024-03-12", fields: [
    f(0, "username", "username", "p.rossi.demo"), f(1, "password", "password", null),
    f(2, "totp", "totp", null, { revealable: false, totpValid: true }),
    f(3, "url", "website", "northwind-bank.example"),
    f(4, "notes", "notes", "Branch in Via Roma. Card reader for transfers is in the desk drawer."),
  ] },
  { id: "2", label: "Lumen Mail", category: "email", favorite: true, modified: "2026-10-01", created: null, fields: [
    f(0, "email", "username", "parzival@lumen.example"), f(1, "password", "password", null) ] },
  { id: "3", label: "Visa ending 4417", category: "credit_card", favorite: true, modified: null, created: null, fields: [
    f(0, "cardholder", "other", "Paolo Rossi"), f(1, "number", "other", null), f(2, "expiry", "other", "08/29") ] },
  { id: "4", label: "Atlas Cloud Console", category: "login", favorite: false, modified: null, created: null, fields: [
    f(0, "username", "username", "admin@atlas.example") ] },
  { id: "5", label: "Boiler service code", category: "note", favorite: false, modified: null, created: null, fields: [
    f(0, "body", "notes", null) ] },
  { id: "6", label: "Home Wi-Fi", category: "wifi", favorite: false, modified: null, created: null, fields: [
    f(0, "ssid", "other", "Casa-5G"), f(1, "password", "password", null) ] },
];

const overview: Overview = {
  name: "Demo",
  categories: [
    { id: "email", name: null, count: 1 }, { id: "login", name: null, count: 2 },
    { id: "credit_card", name: null, count: 1 }, { id: "note", name: null, count: 1 }, { id: "wifi", name: null, count: 1 },
  ],
  items: details.map((d) => ({
    id: d.id, label: d.label, category: d.category, favorite: d.favorite,
    subtitle: d.fields.find((x) => x.value && x.role !== "notes")?.value ?? null,
    website: d.fields.find((x) => x.role === "website")?.value ?? null,
  })).sort((a, b) => a.label.localeCompare(b.label)),
};

let open = false;
const lockedCbs: (() => void)[] = [];
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const devMock = {
  listVaults: async () => [
    { name: "Demo", items: 6, lastOpened: Math.floor(Date.now() / 1000) - 86400 },
    { name: "Aeratic", items: 58, lastOpened: Math.floor(Date.now() / 1000) - 600 },
    { name: "Famiglia", items: null, lastOpened: null },
  ],
  unlock: async (_n: string, p: string) => { await wait(300); if (p !== "demo") throw "wrong_password"; open = true; },
  lock: async () => { open = false; },
  heartbeat: async () => {},
  overview: async () => { if (!open) throw "locked"; return overview; },
  detail: async (id: string) => details.find((d) => d.id === id)!,
  reveal: async () => "demo-revealed-value",
  copy: async () => {},
  totp: async () => { const s = Math.floor(Date.now() / 1000); return { code: String(482913 + Math.floor(s / 30) % 7).padStart(6, "0"), remaining: 30 - (s % 30) }; },
  openWebsite: async () => {},
  favicon: async () => null,
  imageField: async () => null,
  onLocked: async (cb: () => void) => { lockedCbs.push(cb); return () => {}; },
};
