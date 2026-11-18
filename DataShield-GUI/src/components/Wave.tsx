import { useEffect, useRef } from "react";

// The Aeratic pixel wave, live: the same fragment shader the site uses, tuned
// to sit quietly behind the vault cards. Light theme grounds on sand, dark on
// night. Reduced motion renders a single frame.

const VS = `attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }`;

const FS = `
  precision highp float;
  uniform vec2 u_res; uniform float u_time; uniform float u_speed; uniform float u_grain;
  uniform float u_warm; uniform float u_pixel; uniform vec3 u_base; uniform vec3 u_tint; uniform float u_tintMix; uniform vec2 u_mouse; uniform float u_mstr; uniform vec2 u_flash; uniform float u_fstr;
  float hash(vec2 q){ return fract(sin(dot(q, vec2(127.1, 311.7))) * 43758.5453123); }
  float noise(vec2 q){
    vec2 i = floor(q); vec2 f = fract(q); vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
  }
  float fbm(vec2 q){
    float v = 0.0; float a = 0.5; mat2 r = mat2(0.8, 0.6, -0.6, 0.8);
    for (int i = 0; i < 5; i++){ v += a * noise(q); q = r * q * 2.0 + vec2(3.7, 1.3); a *= 0.5; }
    return v;
  }
  void main(){
    vec2 uv = gl_FragCoord.xy / u_res;
    vec2 asp = vec2(u_res.x / u_res.y, 1.0);
    vec2 p = uv * asp;
    p = (floor(p * u_pixel) + 0.5) / u_pixel;
    float t = u_time * u_speed;
    vec2 q = vec2(fbm(p * 1.4 + vec2(t * 0.15, -t * 0.08)), fbm(p * 1.4 + vec2(-t * 0.11, t * 0.13) + 5.2));
    float w = fbm(p * 1.6 + q * 1.8 + vec2(0.0, t * 0.1));
    vec2 m = vec2(u_mouse.x * asp.x, u_mouse.y);
    float md = distance(p, m);
    w += u_mstr * 0.28 * exp(-md * md * 7.0);
    float wave = smoothstep(0.35, 0.75, w);
    float h = fbm(p * 0.9 - q * 1.2 + vec2(t * 0.07, t * 0.05) + 9.1);
    float hue = fract(mix(0.82, 1.03, clamp(h * 1.4 - 0.2, 0.0, 1.0)));
    vec3 warm = clamp(abs(mod(hue * 6.0 + vec3(0.0, 4.0, 2.0), 6.0) - 3.0) - 1.0, 0.0, 1.0);
    warm = mix(vec3(0.16, 0.04, 0.10), warm * 0.62, 0.7);
    vec3 base = mix(u_base, u_base * 1.08 + 0.03, uv.y * 0.6);
    vec3 accent = mix(warm, u_tint, u_tintMix);
    vec3 col = mix(base, accent, wave * u_warm);
    col += smoothstep(0.55, 0.9, w) * 0.18 * u_warm;
    // an occasional flash: a soft burst that lights the wave crests around a point
    vec2 fl = vec2(u_flash.x * asp.x, u_flash.y);
    float fd = distance(p, fl);
    float burst = u_fstr * exp(-fd * fd * 3.5) * (0.35 + 0.65 * wave);
    col = mix(col, vec3(0.98, 0.86, 0.55), burst * 0.55);
    col += u_fstr * 0.04;
    float g = mix(hash(gl_FragCoord.xy), hash(gl_FragCoord.xy + floor(u_time * 2.0)), 0.25) - 0.5;
    col += g * u_grain * (0.7 + 0.6 * wave);
    col += (noise(gl_FragCoord.xy * 0.15) - 0.5) * u_grain * 0.5;
    gl_FragColor = vec4(col, 1.0);
  }
`;

const hex = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
const SAND = hex("#efe9df");
const WINE = hex("#670626");
const GREEN = hex("#BAD797");
const lerp = (a: number, b: number, f: number) => a + (b - a) * f;

export function Wave({ className }: { className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const gl = canvas.getContext("webgl", { antialias: false, alpha: false });
    if (!gl) return;

    const compile = (type: number, src: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      return s;
    };
    const prog = gl.createProgram()!;
    gl.attachShader(prog, compile(gl.VERTEX_SHADER, VS));
    gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(prog);
    gl.useProgram(prog);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, "p");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    const U = (n: string) => gl.getUniformLocation(prog, n);
    const u = { res: U("u_res"), time: U("u_time"), speed: U("u_speed"), grain: U("u_grain"), warm: U("u_warm"), pixel: U("u_pixel"), base: U("u_base"), tint: U("u_tint"), tintMix: U("u_tintMix"), mouse: U("u_mouse"), mstr: U("u_mstr"), flash: U("u_flash"), fstr: U("u_fstr") };

    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    const stillMq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const root = document.documentElement;
    // the app's own theme / reduce-motion settings override the OS
    const isNight = () => (root.dataset.theme ? root.dataset.theme === "dark" : dark.matches);
    const still = { get matches() { return stillMq.matches || root.hasAttribute("data-reduce-motion"); } };

    const resize = () => {
      // half resolution is plenty for a pixelated field and keeps the webview cool
      const dpr = Math.min(window.devicePixelRatio || 1, 2) * 0.5;
      canvas.width = Math.max(1, Math.floor(canvas.clientWidth * dpr));
      canvas.height = Math.max(1, Math.floor(canvas.clientHeight * dpr));
      gl.viewport(0, 0, canvas.width, canvas.height);
    };
    resize();
    window.addEventListener("resize", resize);

    const mouse = [0.5, 0.5];
    const target = [0.5, 0.5];
    let mstr = 0;
    let mstrTarget = 0;
    const onMove = (e: PointerEvent) => {
      target[0] = e.clientX / window.innerWidth;
      target[1] = 1 - e.clientY / window.innerHeight;
      mstrTarget = 1;
    };
    window.addEventListener("pointermove", onMove);

    const start = performance.now();
    let raf = 0;
    // flashes follow the lightning: each bolt sends where it hits, the burst
    // rises in ~90 ms and fades over ~700 ms around that point
    const flash = { x: 0.5, y: 0.5, born: -1 };
    const onStrike = (e: Event) => {
      const d = (e as CustomEvent<{ x: number; y: number }>).detail;
      flash.x = d.x;
      flash.y = 1 - d.y;
      flash.born = performance.now();
    };
    window.addEventListener("ds:strike", onStrike);
    const flashLevel = (now: number) => {
      if (flash.born < 0) return 0;
      const age = now - flash.born;
      if (age < 90) return age / 90;
      return Math.max(0, 1 - (age - 90) / 700);
    };
    const draw = () => {
      const t = (performance.now() - start) / 1000;
      const night = isNight();
      const base = night ? WINE : SAND;
      mouse[0] = lerp(mouse[0], target[0], 0.08);
      mouse[1] = lerp(mouse[1], target[1], 0.08);
      mstrTarget *= 0.985;
      mstr = lerp(mstr, mstrTarget, 0.06);
      gl.uniform2f(u.res, canvas.width, canvas.height);
      gl.uniform1f(u.time, t);
      gl.uniform1f(u.speed, 0.7);
      gl.uniform1f(u.grain, 0.05);
      gl.uniform1f(u.warm, night ? 0.42 : 0.32);
      gl.uniform1f(u.pixel, night ? 44 : 56);
      gl.uniform3f(u.base, base[0], base[1], base[2]);
      gl.uniform3f(u.tint, GREEN[0], GREEN[1], GREEN[2]);
      gl.uniform1f(u.tintMix, night ? 1.0 : 0.0);
      gl.uniform2f(u.mouse, mouse[0], mouse[1]);
      gl.uniform1f(u.mstr, still.matches ? 0 : mstr);
      gl.uniform2f(u.flash, flash.x, flash.y);
      gl.uniform1f(u.fstr, still.matches ? 0 : flashLevel(performance.now()));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    const frame = () => {
      raf = requestAnimationFrame(frame);
      draw();
    };
    const run = () => {
      cancelAnimationFrame(raf);
      if (document.hidden) return;
      if (still.matches) draw();
      else frame();
    };
    run();
    document.addEventListener("visibilitychange", run);
    stillMq.addEventListener("change", run);
    const watch = new MutationObserver(run);
    watch.observe(root, { attributes: true, attributeFilter: ["data-theme", "data-reduce-motion"] });
    dark.addEventListener("change", draw);

    return () => {
      cancelAnimationFrame(raf);
      document.removeEventListener("visibilitychange", run);
      stillMq.removeEventListener("change", run);
      watch.disconnect();
      dark.removeEventListener("change", draw);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("ds:strike", onStrike);
    };
  }, []);

  return <canvas ref={ref} className={className} aria-hidden="true" />;
}
