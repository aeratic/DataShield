import { useEffect, useRef } from "react";

// Lightning behind the vault cards: every few seconds a jagged bolt with
// 2-4 forks strikes from the top edge out through another edge, flickers three times and is
// gone. Drawn on a low-resolution canvas scaled up with crisp pixels, so it
// belongs to the same pixel world as the wave. Off under reduced motion.

type Pt = { x: number; y: number };
type Bolt = { main: Pt[]; branches: Pt[][] };

const SCALE = 5; // canvas pixels are this many screen pixels

/** Midpoint displacement whose roughness halves at every level: big kinks
 * first, small ones after, so it reads as lightning and not as scribble. */
function jag(a: Pt, b: Pt, roughness: number, depth: number): Pt[] {
  if (depth === 0) return [a, b];
  const mx = (a.x + b.x) / 2;
  const my = (a.y + b.y) / 2;
  const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
  const nx = -(b.y - a.y) / len;
  const ny = (b.x - a.x) / len;
  const off = (Math.random() - 0.5) * roughness * len;
  const m = { x: mx + nx * off, y: my + ny * off };
  const left = jag(a, m, roughness * 0.55, depth - 1);
  const right = jag(m, b, roughness * 0.55, depth - 1);
  return [...left.slice(0, -1), ...right];
}

/** where a ray from `p` along (dx, dy) leaves the canvas (just past the edge) */
function toEdge(p: Pt, dx: number, dy: number, w: number, h: number): Pt {
  let t = Infinity;
  if (dy > 0) t = Math.min(t, (h + 2 - p.y) / dy);
  if (dx > 0) t = Math.min(t, (w + 2 - p.x) / dx);
  if (dx < 0) t = Math.min(t, (-2 - p.x) / dx);
  return { x: p.x + dx * t, y: p.y + dy * t };
}

/** Every bolt starts on the top edge and ends on an edge: the bottom (60%)
 * or the side it leans towards (40%). 2-4 forks, one or two of them also
 * running out of the frame. */
function makeBolt(w: number, h: number): Bolt {
  const x0 = w * (0.15 + Math.random() * 0.7);
  let end: Pt;
  if (Math.random() < 0.6) {
    const x1 = Math.min(w * 0.95, Math.max(w * 0.05, x0 + (Math.random() - 0.5) * w * 0.35));
    end = { x: x1, y: h + 2 };
  } else {
    const left = Math.random() < (x0 < w / 2 ? 0.75 : 0.25);
    end = { x: left ? -2 : w + 2, y: h * (0.4 + Math.random() * 0.45) };
  }
  const main = jag({ x: x0, y: -2 }, end, 0.42, 4);
  const branches: Pt[][] = [];
  const n = 2 + Math.floor(Math.random() * 3);
  let toEdges = 1 + (Math.random() < 0.35 ? 1 : 0);
  const used = new Set<number>();
  for (let i = 0; i < n; i++) {
    let k = 2 + Math.floor(Math.random() * (main.length - 6));
    while (used.has(k) && k < main.length - 4) k++;
    used.add(k);
    const at = main[k];
    const nxt = main[k + 1];
    const dir = Math.atan2(nxt.y - at.y, nxt.x - at.x);
    const turn = (Math.random() < 0.5 ? -1 : 1) * (0.4 + Math.random() * 0.5);
    let a = dir + turn;
    // forks never climb back up
    a = Math.max(0.2, Math.min(Math.PI - 0.2, a));
    const dx = Math.cos(a), dy = Math.sin(a);
    let tip: Pt;
    if (toEdges > 0 && i >= n - 2) {
      toEdges--;
      tip = toEdge(at, dx, dy, w, h);
    } else {
      const len = h * (0.12 + Math.random() * 0.2);
      tip = { x: at.x + dx * len, y: at.y + dy * len };
    }
    const depth = Math.hypot(tip.x - at.x, tip.y - at.y) > h * 0.35 ? 3 : 2;
    branches.push(jag(at, tip, 0.38, depth));
  }
  return { main, branches };
}

/** the point the bolt "hits": far down its path, inside the frame */
function strikePoint(b: Bolt, w: number, h: number) {
  const p = b.main[Math.floor(b.main.length * 0.78)];
  return { x: Math.min(1, Math.max(0, p.x / w)), y: Math.min(1, Math.max(0, p.y / h)) };
}

export function Lightning({ className }: { className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    const dark = window.matchMedia("(prefers-color-scheme: dark)");

    const resize = () => {
      canvas.width = Math.max(1, Math.floor(canvas.clientWidth / SCALE));
      canvas.height = Math.max(1, Math.floor(canvas.clientHeight / SCALE));
    };
    resize();
    window.addEventListener("resize", resize);

    let raf = 0;
    let timer = 0;
    let bolt: Bolt | null = null;
    let born = 0;
    // flicker envelope over ~520 ms: three pulses, the first the brightest
    const envelope = (age: number) => {
      if (age < 70) return age / 70;
      if (age < 130) return 1 - (age - 70) / 60 * 0.8;
      if (age < 190) return 0.2 + (age - 130) / 60 * 0.6;
      if (age < 300) return 0.8 - (age - 190) / 110 * 0.7;
      if (age < 360) return 0.1 + (age - 300) / 60 * 0.4;
      if (age < 520) return 0.5 - (age - 360) / 160 * 0.5;
      return 0;
    };

    const path = (pts: Pt[]) => {
      ctx.beginPath();
      ctx.moveTo(pts[0].x, pts[0].y);
      for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i].x, pts[i].y);
      ctx.stroke();
    };

    const draw = () => {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      if (!bolt) return;
      const age = performance.now() - born;
      const a = envelope(age);
      if (a <= 0) { bolt = null; return; }
      const night = dark.matches || document.documentElement.dataset.theme === "dark";
      const theme = document.documentElement.dataset.theme;
      const isNight = theme === "dark" || (theme !== "light" && night);
      const halo = isNight ? "186, 215, 151" : "138, 75, 94"; // DataShield green on wine, plum on sand
      const core = isNight ? "245, 240, 226" : "22, 32, 43";
      ctx.lineCap = "square";
      ctx.lineJoin = "miter";
      // halo
      ctx.strokeStyle = `rgba(${halo}, ${0.18 * a})`;
      ctx.lineWidth = 2;
      path(bolt.main);
      for (const b of bolt.branches) path(b);
      // core
      ctx.strokeStyle = `rgba(${core}, ${0.85 * a})`;
      ctx.lineWidth = 1;
      path(bolt.main);
      ctx.strokeStyle = `rgba(${core}, ${0.5 * a})`;
      for (const b of bolt.branches) path(b);
      raf = requestAnimationFrame(draw);
    };

    const strike = () => {
      if (!still.matches && !document.hidden) {
        bolt = makeBolt(canvas.width, canvas.height);
        born = performance.now();
        // the wave lights up where it hits (Wave listens)
        window.dispatchEvent(new CustomEvent("ds:strike", { detail: strikePoint(bolt, canvas.width, canvas.height) }));
        cancelAnimationFrame(raf);
        raf = requestAnimationFrame(draw);
        // a second bolt right after, now and then, like real storms
        if (Math.random() < 0.3) {
          window.setTimeout(() => {
            bolt = makeBolt(canvas.width, canvas.height);
            born = performance.now();
            window.dispatchEvent(new CustomEvent("ds:strike", { detail: strikePoint(bolt, canvas.width, canvas.height) }));
          }, 260 + Math.random() * 300);
        }
      }
      timer = window.setTimeout(strike, 6000 + Math.random() * 9000);
    };
    timer = window.setTimeout(strike, 2500 + Math.random() * 4000);

    return () => {
      window.clearTimeout(timer);
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", resize);
    };
  }, []);

  return <canvas ref={ref} className={className} aria-hidden="true" />;
}
