import { useEffect, useRef } from "react";

// Every progress indicator in the app is this bar (the semantic model's
// download, an import being written…): it fills the box it is put in and
// draws in that box's text colour.

/**
 * A progress bar made of the pixel wave: cells light up left to right as far
 * as `pct`, the frontier dithered, every lit cell shaded by a slow wave.
 * `pct` null: the whole bar breathes, waiting for the first bytes.
 */
export function WaveBar({ pct }: { pct: number | null }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const target = useRef(pct);
  target.current = pct;
  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d")!;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = canvas.getBoundingClientRect();
    const w = Math.round(rect.width), h = Math.round(rect.height);
    canvas.width = w * dpr; canvas.height = h * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const c = 4; // cell size in CSS px
    const cols = Math.ceil(w / c), rows = Math.ceil(h / c);
    const accent = getComputedStyle(canvas).color; // the pill's text colour
    let shown = 0; // eased progress
    let raf = 0;
    const t0 = performance.now();
    const frame = (now: number) => {
      const tt = (now - t0) / 1000;
      const want = target.current === null ? 0.3 + 0.1 * Math.sin(tt * 2) : target.current / 100;
      shown += (want - shown) * 0.08;
      ctx.clearRect(0, 0, w, h);
      for (let j = 0; j < rows; j++)
        for (let i = 0; i < cols; i++) {
          const x = (i + 0.5) / cols;
          const edge = x - shown; // negative: inside the filled part
          const lit = edge < 0 || (edge < 0.08 && BAYER_[(j & 3) * 4 + (i & 3)] > edge / 0.08);
          if (!lit) continue;
          const wave = 0.55 + 0.45 * Math.sin(i * 0.55 - tt * 3 + Math.sin(j * 0.9 + tt) * 1.2);
          ctx.globalAlpha = 0.35 + 0.65 * wave;
          ctx.fillStyle = accent;
          ctx.fillRect(i * c, j * c, c - 0.5, c - 0.5);
        }
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, []);
  return <canvas ref={ref} className="wavebar" aria-hidden="true" />;
}
const BAYER_ = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);
