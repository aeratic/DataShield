import { useEffect, useRef } from "react";

// Pixel effects on the wave's own grid: cells are window height / 56 (sand)
// or / 44 (night), anchored bottom-left exactly like the shader's
// `floor(p * u_pixel)`, so every pixel drawn here sits on a wave pixel.
//
// - Embrace: a dithered aura that grows out from behind the chosen vault card,
//   breathes while the password is asked, and dissolves on back / unlock.
// - PixelWipe: the access <-> vault handoff, ground-coloured cells switching
//   on and off across the window.
//
// Ordered (Bayer 4x4) dithering decides which cells are lit, never blur.

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);
const bayer = (i: number, j: number) => BAYER[(j & 3) * 4 + (i & 3)];

const root = () => document.documentElement;
const darkMq = () => window.matchMedia("(prefers-color-scheme: dark)");
export const isNight = () => (root().dataset.theme ? root().dataset.theme === "dark" : darkMq().matches);
export const reducedMotion = () =>
  window.matchMedia("(prefers-reduced-motion: reduce)").matches || root().hasAttribute("data-reduce-motion");

/** wave cell in CSS px, and the grid offset so cells line up with the shader */
function grid(w: number, h: number) {
  const c = h / (isNight() ? 44 : 56);
  const cols = Math.ceil(w / c) + 1;
  const rows = Math.ceil(h / c) + 1;
  return { c, cols, rows, oy: h - rows * c }; // row 0 at the top, last row flush with the bottom
}

/** signed distance from a point to a rounded rect (negative inside) */
function sdRound(px: number, py: number, r: DOMRect, rad: number) {
  const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
  const qx = Math.abs(px - cx) - r.width / 2 + rad;
  const qy = Math.abs(py - cy) - r.height / 2 + rad;
  const ox = Math.max(qx, 0), oy = Math.max(qy, 0);
  return Math.hypot(ox, oy) + Math.min(Math.max(qx, qy), 0) - rad;
}

const hash = (i: number, j: number, s: number) => {
  const v = Math.sin(i * 127.1 + j * 311.7 + s) * 43758.5453;
  return v - Math.floor(v);
};

/** fill one wave cell snapped to device pixels, so neighbours never leave a seam */
function cell(ctx: CanvasRenderingContext2D, x: number, y: number, c: number) {
  const k = Math.min(window.devicePixelRatio || 1, 2);
  const x0 = Math.round(x * k) / k, y0 = Math.round(y * k) / k;
  const x1 = Math.round((x + c) * k) / k, y1 = Math.round((y + c) * k) / k;
  ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
}

const smooth = (t: number) => t * t * (3 - 2 * t);

function fit(canvas: HTMLCanvasElement) {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = window.innerWidth, h = window.innerHeight;
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { ctx, w, h };
}

/* ------------------------------------------------------------------ */

/**
 * The aura behind the selected card. `target` is the card body; `on` grows
 * it (≈0.5 s), off dissolves it (≈0.3 s). Reduced motion: a static ring.
 */
export function Embrace({ target, on, className }: { target: HTMLElement | null; on: boolean; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const state = useRef({ target, on });
  state.current = { target, on };

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    let raf = 0;
    let grow = 0;
    let last = performance.now();
    let rect: DOMRect | null = null;
    const seed = Math.random() * 100;

    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const { target: el, on } = state.current;
      const still = reducedMotion();
      if (el && on) rect = el.getBoundingClientRect();
      // grow in ~0.5 s, dissolve in ~0.3 s; reduced motion jumps
      grow = still ? (on ? 1 : 0) : Math.max(0, Math.min(1, grow + (on ? dt / 0.5 : -dt / 0.3)));
      const { ctx, w, h } = fit(canvas);
      ctx.clearRect(0, 0, w, h);
      if (grow <= 0 || !rect) {
        raf = on ? requestAnimationFrame(frame) : 0;
        return;
      }
      const night = isNight();
      const { c, cols, rows, oy } = grid(w, h);
      const g = smooth(grow);
      const t = now / 1000;
      // slow breath, 5.5 s period
      const breath = still ? 1 : 0.86 + 0.14 * Math.sin(t * 1.14);
      const reach = c * (0.8 + 4.6 * g) * breath;
      const [outer, inner] = night ? ["186, 215, 151", "245, 240, 226"] : ["138, 75, 94", "154, 116, 20"];
      const amax = night ? 0.12 : 0.17;
      const i0 = Math.max(0, Math.floor((rect.left - reach - c) / c));
      const i1 = Math.min(cols, Math.ceil((rect.right + reach + c) / c));
      const j0 = Math.max(0, Math.floor((rect.top - reach - c - oy) / c));
      const j1 = Math.min(rows, Math.ceil((rect.bottom + reach + c - oy) / c));
      for (let j = j0; j < j1; j++) {
        for (let i = i0; i < i1; i++) {
          const x = i * c, y = oy + j * c;
          const d = sdRound(x + c / 2, y + c / 2, rect, 30);
          if (d < -c * 0.6 || d > reach) continue;
          // falloff from the card edge outwards; the threshold mixes the
          // ordered pattern with a slowly drifting per-cell hash, so the
          // edge frays like the wave instead of reading as a checkerboard
          const v = 1 - Math.max(0, d) / reach;
          const hs = hash(i, j, seed);
          const drift = still ? 0 : 0.18 * Math.sin(t * 0.7 + hs * 6.28);
          const th = 0.45 * bayer(i, j) + 0.55 * hs + drift;
          if (v * 1.05 < th) continue;
          // a sparse brighter seam right at the card edge
          const near = d < c * 0.5 && hs > 0.55;
          const a = amax * (near ? 0.7 : 0.25 + 0.75 * v) * g;
          ctx.fillStyle = `rgba(${near ? inner : outer}, ${a.toFixed(3)})`;
          cell(ctx, x, y, c);
        }
      }
      raf = requestAnimationFrame(frame);
    };

    // run while on or still fading out
    const kick = () => {
      if (!raf) {
        last = performance.now();
        raf = requestAnimationFrame(frame);
      }
    };
    kick();
    const id = window.setInterval(() => (state.current.on || grow > 0) && kick(), 120);
    return () => {
      cancelAnimationFrame(raf);
      window.clearInterval(id);
    };
  }, []);

  return <canvas ref={ref} className={className} aria-hidden="true" />;
}

/* ------------------------------------------------------------------ */

export type WipeKind = "open" | "lock";
export type WipeRun = { kind: WipeKind; from: DOMRect | null; id: number };

/** cover 300 ms, uncover 340 ms: whole handoff 640 ms */
export const WIPE_COVER = 300;
export const WIPE_UNCOVER = 340;
const SPREAD = 0.22; // how far the dithered frontier is spread

/**
 * The handoff wipe. `open`: ground-coloured cells switch on outward from the
 * card until the window is covered (`onCovered`, the screens swap under it),
 * then switch off outward from the same place, revealing the vault.
 * `lock`: the reverse, cells come in from the edges and leave towards the
 * centre. Reduced motion: a 160 ms crossfade through the ground colour.
 */
export function PixelWipe({ run, onCovered, onDone }: { run: WipeRun | null; onCovered: () => void; onDone: () => void }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const cbs = useRef({ onCovered, onDone });
  cbs.current = { onCovered, onDone };

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas || !run) return;
    const still = reducedMotion();
    const cover = still ? 80 : WIPE_COVER;
    const uncover = still ? 80 : WIPE_UNCOVER;
    const start = performance.now();
    let covered = false;
    let raf = 0;

    const { w, h } = fit(canvas);
    const night = isNight();
    const ground = night ? "103, 6, 38" : "239, 233, 223";
    const edge = night ? "186, 215, 151" : "138, 75, 94";
    const { c, cols, rows, oy } = grid(w, h);
    // per-cell order key in [0, 1]: when this cell switches
    const from = run.from ?? new DOMRect(w / 2 - 1, h / 2 - 1, 2, 2);
    const keys = new Float32Array(cols * rows);
    let max = 1;
    const dists = new Float32Array(cols * rows);
    for (let j = 0; j < rows; j++)
      for (let i = 0; i < cols; i++) {
        const d = Math.max(0, sdRound(i * c + c / 2, oy + j * c + c / 2, from, run.from ? 30 : 1));
        dists[j * cols + i] = d;
        max = Math.max(max, d);
      }
    for (let k = 0; k < keys.length; k++) {
      const i = k % cols, j = (k / cols) | 0;
      const n = dists[k] / max;
      const order = run.kind === "open" ? n : 1 - n;
      keys[k] = order * (1 - SPREAD) + bayer(i, j) * SPREAD;
    }
    // the system ease (0.2, 0.8, 0.2, 1) is close to a quadratic ease-out here
    const out = (x: number) => 1 - (1 - x) * (1 - x);

    const frame = () => {
      const now = performance.now();
      const { ctx } = fit(canvas);
      ctx.clearRect(0, 0, w, h);
      const age = now - start;
      if (still) {
        const a = age < cover ? age / cover : Math.max(0, 1 - (age - cover) / uncover);
        ctx.fillStyle = `rgba(${ground}, ${a})`;
        ctx.fillRect(0, 0, w, h);
      } else {
        const covering = age < cover;
        const p = covering ? out(age / cover) : out(Math.min(1, (age - cover) / uncover));
        for (let j = 0; j < rows; j++)
          for (let i = 0; i < cols; i++) {
            const k = keys[j * cols + i];
            // covering: lit once p passes k; uncovering: lit until p passes k
            const lit = covering ? k <= p : k > p;
            if (!lit) continue;
            // the frontier carries a faint accent, so the wipe reads as pixels
            const front = Math.abs(k - p) < 0.06;
            ctx.fillStyle = `rgb(${ground})`;
            cell(ctx, i * c, oy + j * c, c);
            if (front) {
              ctx.fillStyle = `rgba(${edge}, ${night ? 0.2 : 0.1})`;
              cell(ctx, i * c, oy + j * c, c);
            }
          }
      }
      if (!covered && age >= cover) {
        covered = true;
        cbs.current.onCovered();
      }
      if (age >= cover + uncover) {
        ctx.clearRect(0, 0, w, h);
        cbs.current.onDone();
        return;
      }
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [run]);

  return <canvas ref={ref} className={`pixwipe${run ? " on" : ""}`} aria-hidden="true" />;
}
