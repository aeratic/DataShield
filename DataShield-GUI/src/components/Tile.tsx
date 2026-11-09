// Pale monogram tile: first letter in a brand color over a 14% tint.
const PALETTE = ["#3b6b8f", "#8a4b5e", "#b8862a", "#5d7a5a", "#42505f", "#a45a3c", "#6b5a8a", "#2f6f6a", "#7a6a4f", "#8f3f4f", "#3f5f7f", "#5a6f3f"];

function colorFor(label: string): string {
  let h = 0;
  for (const ch of label) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return PALETTE[h % PALETTE.length];
}

export function Tile({ label }: { label: string }) {
  const letter = (label.trim().match(/\p{L}|\p{N}/u)?.[0] ?? "•").toUpperCase();
  return (
    <div className="tile" style={{ ["--c" as string]: colorFor(label) }} aria-hidden="true">
      {letter}
    </div>
  );
}
