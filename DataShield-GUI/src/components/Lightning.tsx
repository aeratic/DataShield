import { useEffect, useRef } from "react";

// Lightning behind the vault cards: every few seconds a jagged bolt with a
// couple of branches strikes from the top edge, flickers three times and is
// gone. Drawn on a low-resolution canvas scaled up with crisp pixels, so it
// belongs to the same pixel world as the wave. Off under reduced motion.

type Pt = { x: number; y: number };
type Bolt = { main: Pt[]; branches: Pt[][] };

const SCALE = 2; // canvas pixels are this many screen pixels

function jag(a: Pt, b: Pt, roughness: number, depth: number): Pt[] {
  if (depth === 0) return [a, b];
  const mx = (a.x + b.x) / 2;
  const my = (a.y + b.y) / 2;
  const len = Math.hypot(b.x - a.x, b.y - a.y);
  const nx = -(b.y - a.y) / len;
  const ny = (b.x - a.x) / len;
  const off = (Math.random() - 0.5) * roughness * len;
  const m = { x: mx + nx * off, y: my + ny * off };
  const left = jag(a, m, roughness, depth - 1);
  const right = jag(m, b, roughness, depth - 1);
  return [...left.slice(0, -1), ...right];
}

function makeBolt(w: number, h: number): Bolt {
  const x0 = w * (0.15 + Math.random() * 0.7);
  const x1 = x0 + (Math.random() - 0.5) * w * 0.25;
  const y1 = h * (0.45 + Math.random() * 0.45);
  const main = jag({ x: x0, y: -2 }, { x: x1, y: y1 }, 0.32, 6);
  const branches: Pt[][] = [];
  const n = 1 + Math.floor(Math.random() * 3);
  for (let i = 0; i < n; i++) {
    const at = main[2 + Math.floor(Math.random() * (main.length - 6))];
    const dir = Math.random() < 0.5 ? -1 : 1;
    const end = { x: at.x + dir * (10 + Math.random() * 30), y: at.y + 20 + Math.random() * 50 };
    branches.push(jag(at, end, 0.4, 4));
  }
  return { main, branches };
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
      const halo = isNight ? "217, 168, 40" : "138, 75, 94"; // gold on night, plum on sand
      const core = isNight ? "245, 240, 226" : "22, 32, 43";
      ctx.lineCap = "square";
      ctx.lineJoin = "miter";
      // halo
      ctx.strokeStyle = `rgba(${halo}, ${0.22 * a})`;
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
        cancelAnimationFrame(raf);
        raf = requestAnimationFrame(draw);
        // a second bolt right after, now and then, like real storms
        if (Math.random() < 0.3) {
          window.setTimeout(() => {
            bolt = makeBolt(canvas.width, canvas.height);
            born = performance.now();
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
