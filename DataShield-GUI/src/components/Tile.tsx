import { useEffect, useState } from "react";
import * as m from "motion/react-m";
import { api } from "../api";
import { glide } from "../motion";

// Pale monogram tile: first letter in a brand color over a 14% tint.
// When the item has a website and the favicons setting is on, the site's
// icon replaces the letter once the Rust side has it.
const PALETTE = ["#3b6b8f", "#8a4b5e", "#b8862a", "#5d7a5a", "#42505f", "#a45a3c", "#6b5a8a", "#2f6f6a", "#7a6a4f", "#8f3f4f", "#3f5f7f", "#5a6f3f"];

function colorFor(label: string): string {
  let h = 0;
  for (const ch of label) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return PALETTE[h % PALETTE.length];
}

// One request per item per session (the Rust side also dedupes per domain).
const icons = new Map<string, Promise<string | null>>();

function useFavicon(itemId?: string, hasSite?: boolean): string | null {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    setSrc(null);
    if (!itemId || !hasSite) return;
    let live = true;
    let p = icons.get(itemId);
    if (!p) {
      p = api.favicon(itemId).catch(() => null);
      icons.set(itemId, p);
    }
    p.then((s) => live && setSrc(s));
    return () => {
      live = false;
    };
  }, [itemId, hasSite]);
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
// inset; the letter fallback keeps its tinted tile. `layoutId` makes the tile
// travel between the list row and the detail header.
export function Tile({ label, itemId, hasSite, layoutId, radius = 10 }: { label: string; itemId?: string; hasSite?: boolean; layoutId?: string; radius?: number }) {
  const icon = useFavicon(itemId, hasSite);
  return (
    <m.div
      layoutId={layoutId}
      transition={glide}
      className={`tile${icon ? " fav" : ""}`}
      style={{ ["--c" as string]: colorFor(label), borderRadius: radius }}
      aria-hidden="true"
    >
      {icon ? <img src={icon} alt="" draggable={false} /> : initial(label)}
    </m.div>
  );
}
