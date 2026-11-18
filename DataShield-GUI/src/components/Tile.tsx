import { memo, useEffect, useState } from "react";
import { api } from "../api";

// Pale monogram tile: first letter in a brand color over a 14% tint.
// When the item has a website and the favicons setting is on, the site's
// icon replaces the letter once the Rust side has it.
const PALETTE = ["#3b6b8f", "#8a4b5e", "#b8862a", "#5d7a5a", "#42505f", "#a45a3c", "#6b5a8a", "#2f6f6a", "#7a6a4f", "#8f3f4f", "#3f5f7f", "#5a6f3f"];

function colorFor(label: string): string {
  let h = 0;
  for (const ch of label) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return PALETTE[h % PALETTE.length];
}

// Favicons: one request per DOMAIN per session, never blocking a render.
// The settled URL is kept in a plain Map, so a row that mounts again (list
// switch, search, the detail header) paints its icon in the first frame.
const pending = new Map<string, Promise<string | null>>();
const settled = new Map<string, string | null>();

export function siteDomain(site?: string | null): string | null {
  if (!site) return null;
  const s = site.trim().toLowerCase().replace(/^[a-z][a-z0-9+.-]*:\/\//, "");
  const host = s.split(/[/?#]/)[0].split("@").pop()!.split(":")[0].replace(/^www\./, "");
  return host || null;
}

/** Forget every icon (vault locked, favicons setting changed). */
export function clearFavicons() {
  pending.clear();
  settled.clear();
}

function useFavicon(itemId?: string, site?: string | null): string | null {
  const domain = itemId ? siteDomain(site) : null;
  const [src, setSrc] = useState<string | null>(() => (domain ? settled.get(domain) ?? null : null));
  useEffect(() => {
    if (!domain || !itemId) {
      setSrc(null);
      return;
    }
    if (settled.has(domain)) {
      setSrc(settled.get(domain)!);
      return;
    }
    let live = true;
    let p = pending.get(domain);
    if (!p) {
      p = api.favicon(itemId).catch(() => null).then((u) => {
        settled.set(domain, u);
        return u;
      });
      pending.set(domain, p);
    }
    p.then((u) => live && setSrc(u));
    return () => {
      live = false;
    };
  }, [domain, itemId]);
  return src;
}

// Vault monograms (access cards, sidebar): solid brand colours, paper letter.
const VAULT_COLORS = ["plum", "ink", "gold", "sea", "moss"] as const;
export type VaultColor = (typeof VAULT_COLORS)[number];

export function vaultColor(name: string): VaultColor {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return VAULT_COLORS[h % VAULT_COLORS.length];
}

export function initial(label: string): string {
  return (label.trim().match(/\p{L}|\p{N}/u)?.[0] ?? "•").toUpperCase();
}

// With a favicon the icon IS the tile: same size, same radius, cover, no
// inset; the letter fallback keeps its tinted tile. A plain element: rows are
// many, and a motion component per row costs on every list switch.
export const Tile = memo(function Tile({ label, itemId, site, radius = 10 }: { label: string; itemId?: string; site?: string | null; radius?: number }) {
  const icon = useFavicon(itemId, site);
  return (
    <div className={`tile${icon ? " fav" : ""}`} style={{ ["--c" as string]: colorFor(label), borderRadius: radius }} aria-hidden="true">
      {icon ? <img src={icon} alt="" draggable={false} decoding="async" /> : initial(label)}
    </div>
  );
});
