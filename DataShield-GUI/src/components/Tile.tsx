import { useEffect, useState } from "react";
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

export function Tile({ label, itemId, hasSite }: { label: string; itemId?: string; hasSite?: boolean }) {
  const icon = useFavicon(itemId, hasSite);
  const letter = (label.trim().match(/\p{L}|\p{N}/u)?.[0] ?? "•").toUpperCase();
  return (
    <div className={`tile${icon ? " fav" : ""}`} style={{ ["--c" as string]: colorFor(label) }} aria-hidden="true">
      {icon ? <img src={icon} alt="" draggable={false} /> : letter}
    </div>
  );
}
