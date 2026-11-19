import { Wave } from "./Wave";
import { Lightning } from "./Lightning";
import { Embrace } from "./Embrace";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { AnimatePresence, animate, useReducedMotionConfig, type Transition } from "motion/react";
import * as m from "motion/react-m";
import { api, type VaultCard } from "../api";
import { ease, glide, reduced, shake, drift } from "../motion";
import { bytes, errorText, openedText, shortWhen, stamp, t } from "../strings";
import { usePrefs } from "../prefs";
import { ModeToggle, TechPanel } from "./ModeToggle";
import { initial, vaultColor } from "./Tile";
import { AeraticLockup, MarkGold } from "./Mark";
import { IconBrowser, IconX, WhereIcon } from "./Icons";
import { ImportSheet, NewVaultSheet } from "./VaultForms";

// The access screen: vaults float as cards; the chosen one glides to the
// centre and asks for its password (design/round4/access.html).
//
// The master password is read from the input element at submit time and
// handed straight to `unlock`; it never sits in React state, and the field is
// emptied as soon as the call returns.

const noop = () => {};

const fade: Transition = { type: "spring", stiffness: 120, damping: 24 };

type Target = { x: number; y: number; scale: number; opacity: number };

function targets(n: number, sel: number | null, w: number): Target[] {
  const gap = Math.min(268, w * 0.22, n > 1 ? (w - 320) / (n - 1) : 268);
  const mid = (n - 1) / 2;
  let side = -1;
  return Array.from({ length: n }, (_, i) => {
    if (sel === null) {
      const centre = n % 2 === 1 ? i === mid : i % 2 === 0;
      return { x: (i - mid) * gap, y: centre ? -14 : 10, scale: 1, opacity: 1 };
    }
    if (i === sel) return { x: 0, y: -10, scale: 1, opacity: 1 };
    side = i < sel ? -1 : 1;
    return { x: side * Math.min(400, w * 0.31), y: 34, scale: 0.82, opacity: 0 };
  });
}

/** `from` is the chosen card's box, where the pixel wipe to the vault starts */
/** A login request from the browser, shown above the cards. */
export type Wake = { host: string; id: number };

const WAKE_MS = 90_000;

/** "Chrome", "Brave"… from the default browser's platform name, else its family */
function browserName(name: string | null, family: string): string | null {
  const n = (name ?? "").toLowerCase();
  const known: [string, string][] = [["brave", "Brave"], ["edge", "Edge"], ["vivaldi", "Vivaldi"], ["opera", "Opera"], ["arc", "Arc"],
    ["chromium", "Chromium"], ["chrome", "Chrome"], ["firefox", "Firefox"], ["zen", "Zen"], ["librewolf", "LibreWolf"], ["safari", "Safari"]];
  for (const [k, v] of known) if (n.includes(k)) return v;
  return family && family !== "?" ? family : null;
}

function WakeBanner({ wake, onDone }: { wake: Wake | null; onDone: () => void }) {
  const [browser, setBrowser] = useState<string | null>(null);
  const shown = useRef<Wake | null>(null);
  if (wake) shown.current = wake;
  useEffect(() => {
    api.browserInfo().then((b) => setBrowser(browserName(b.name, b.family)), () => {});
  }, []);
  useEffect(() => {
    if (!wake) return;
    const h = setTimeout(onDone, WAKE_MS);
    return () => clearTimeout(h);
  }, [wake, onDone]);
  const w = shown.current;
  return (
    <AnimatePresence>
      {wake && w && (
        <m.div
          key="wake"
          className="awake"
          role="status"
          initial={{ opacity: 0, y: -12, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -8, scale: 0.98 }}
          transition={{ default: glide, opacity: ease }}
        >
          <span className="awake-ic"><IconBrowser /></span>
          <span className="awake-tx">
            <m.b key={w.id} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={ease}>{t.access.wakeAsk(browser ?? t.access.wakeBrowser, w.host)}</m.b>
            <span>{t.access.wakePick}</span>
          </span>
          <button className="awake-x" type="button" aria-label={t.access.wakeDismiss} title={t.access.wakeDismiss} onClick={onDone}><IconX /></button>
        </m.div>
      )}
    </AnimatePresence>
  );
}

export function Access({ onUnlocked, wake = null, onWakeDone }: { onUnlocked: (name: string, from: DOMRect | null) => void; wake?: Wake | null; onWakeDone?: () => void }) {
  const reduce = !!useReducedMotionConfig();
  const { dev } = usePrefs();
  const [vaults, setVaults] = useState<VaultCard[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [leaving, setLeaving] = useState(false);
  /** the New vault / Open file sheet over the cards */
  const [sheet, setSheet] = useState<null | "new" | { file: string }>(null);
  const [width, setWidth] = useState(() => window.innerWidth);
  const pwRef = useRef<HTMLInputElement>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  const bodies = useRef<(HTMLDivElement | null)[]>([]);
  const selRef = useRef<number | null>(null);
  selRef.current = sel;

  useEffect(() => {
    api.listVaults().then(setVaults, (e) => {
      setVaults([]);
      setLoadError(errorText(e));
    });
  }, []);

  useEffect(() => {
    const onResize = () => setWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // Idle drift (own Lissajous path per card) and mouse parallax, written
  // straight to each card body; off under reduced motion.
  useEffect(() => {
    if (reduce || !vaults?.length) return;
    let mx = 0, my = 0, pmx = 0, pmy = 0, last = performance.now(), raf = 0;
    const phase = vaults.map(() => [Math.random() * 6.28, Math.random() * 6.28]);
    const onMove = (e: MouseEvent) => {
      mx = e.clientX / window.innerWidth - 0.5;
      my = e.clientY / window.innerHeight - 0.5;
    };
    const frame = (now: number) => {
      const dt = Math.min(0.032, (now - last) / 1000);
      last = now;
      const tt = now / 1000;
      pmx += (mx - pmx) * Math.min(1, dt * 4);
      pmy += (my - pmy) * Math.min(1, dt * 4);
      const s = selRef.current;
      bodies.current.forEach((el, i) => {
        if (!el) return;
        const idle = s === null ? 1 : s === i ? 0.35 : 0;
        const px = drift.periodMin + i * drift.periodStep, py = 9 + i * 1.3, amp = drift.ampMin + i;
        const [p1, p2] = phase[i] ?? [0, 0];
        const dx = idle * (Math.sin((tt * 6.28) / px + p1) * amp - pmx * (drift.parallax + i * 3));
        const dy = idle * (Math.cos((tt * 6.28) / py + p2) * amp * 0.8 - pmy * (6 + i * 2));
        const rot = idle * Math.sin((tt * 6.28) / (px + 3) + p1) * drift.rotate;
        el.style.transform = `translate3d(${dx.toFixed(2)}px,${dy.toFixed(2)}px,0) rotate(${rot.toFixed(3)}deg)`;
      });
      raf = requestAnimationFrame(frame);
    };
    window.addEventListener("mousemove", onMove, { passive: true });
    raf = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("mousemove", onMove);
      bodies.current.forEach((el) => el && (el.style.transform = ""));
    };
  }, [reduce, vaults]);

  // the password row opens once the glide has (nearly) settled
  useEffect(() => {
    if (sel === null) return setOpen(false);
    const h = setTimeout(() => {
      setOpen(true);
      pwRef.current?.focus();
    }, reduce ? 0 : 320);
    return () => clearTimeout(h);
  }, [sel, reduce]);

  function pick(i: number) {
    if (sel !== null || leaving) return;
    setError(null);
    setSel(i);
  }

  function release() {
    if (busy || leaving) return;
    if (pwRef.current) pwRef.current.value = "";
    setError(null);
    setSel(null);
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const input = pwRef.current;
    if (!input || sel === null || !vaults || !input.value || busy) return;
    const name = vaults[sel].name;
    setBusy(true);
    setError(null);
    try {
      await api.unlock(name, input.value);
      input.value = "";
      setLeaving(true);
      onUnlocked(name, bodies.current[sel]?.getBoundingClientRect() ?? null);
    } catch (err) {
      input.value = "";
      setBusy(false);
      setError(errorText(err));
      if (!reduce && wrapRef.current) animate(wrapRef.current, { x: shake.x }, shake.transition);
      input.focus();
    }
  }

  function enter(name: string) {
    setLeaving(true);
    onUnlocked(name, null);
  }

  async function openFile() {
    try {
      const file = await api.pickVaultFile();
      if (file) setSheet({ file });
    } catch (e) {
      setLoadError(errorText(e));
    }
  }

  const list = vaults ?? [];
  const tg = targets(list.length, sel, width);
  const focus = sel !== null;

  return (
    <div className={`access${focus || sheet ? " focus" : ""}${sheet ? " sheeted" : ""}${leaving ? " leaving" : ""}`}>
      <div className="drag" data-tauri-drag-region />
      <Wave className="wave" />
      <Lightning className="bolts" />
      <div className="vignette" />
      <Embrace className="embrace" target={sel !== null ? bodies.current[sel] ?? null : null} on={sel !== null && !sheet} />
      <div className="brand" aria-label={t.appName}>
        <MarkGold size={32} />
      </div>
      <AeraticLockup className="asig" />
      <ModeToggle className="amode" />

      <div className="akey akey-top">{t.access.key}</div>
      <WakeBanner wake={leaving ? null : wake} onDone={onWakeDone ?? noop} />
      {vaults && list.length === 0 && <p className="anote">{loadError ?? t.access.noVaults}</p>}

      {list.map((v, i) => {
        const chosen = sel === i;
        // on unlock the card stays put: the pixel wipe takes it from there
        const target = tg[i];
        const transition: Transition = reduce ? reduced : { default: glide, opacity: fade };
        const color = vaultColor(v.name);
        return (
          <m.div
            key={v.name}
            className={`vcard${chosen ? " sel" : ""}${chosen && open ? " open" : ""}`}
            style={{ zIndex: chosen ? 3 : 1, pointerEvents: focus && !chosen ? "none" : undefined }}
            initial={reduce ? { ...tg[i], opacity: 0 } : { ...tg[i], y: tg[i].y + 40, opacity: 0 }}
            animate={target}
            transition={transition}
            onClick={() => pick(i)}
          >
            <div className="vbody" ref={(el) => (bodies.current[i] = el)}>
              <div className="vwhere" title={t.access.where[v.where ?? "local"]} aria-label={t.access.where[v.where ?? "local"]}>
                <WhereIcon where={v.where ?? "local"} />
              </div>
              <div className={`vmono c-${color}`}>{initial(v.name)}</div>
              <div className="vname">{v.name}</div>
              <div className="vmeta">
                <span>{v.items !== null ? t.access.items(v.items) : ""}</span>
                <span>{openedText(v.lastOpened)}</span>
              </div>
              {v.sync && (
                <div className="vmeta vsync">
                  <span className="syncd"><i />{v.lastSynced ? t.sync.synced(shortWhen(v.lastSynced)) : t.sync.never}</span>
                </div>
              )}
              <div className={`vtechwrap${dev && v.tech && !chosen ? " on" : ""}`} aria-hidden={!dev}>
                <div>
              {v.tech && (
                <TechPanel className="vtech" rows={[
                  [t.tech.cipher, v.tech.algorithm],
                  [t.tech.kdf, v.tech.kdf],
                  ...(v.tech.kdfParams ? [[t.tech.params, v.tech.kdfParams] as [string, string]] : []),
                  [t.tech.format, `v${v.tech.version}`],
                  [t.tech.size, bytes(v.tech.size)],
                  [t.tech.modified, stamp(v.tech.modified)],
                  [t.tech.path, v.tech.path.replace(/^.*[\\/]/, "…/"), v.tech.path],
                ]} />
              )}
                </div>
              </div>
              <div className="unlock">
                <div>
                  <div className="uwrap" ref={chosen ? wrapRef : undefined}>
                    {chosen && (
                      <form className={`afield${error ? " err" : ""}`} autoComplete="off" onSubmit={submit}>
                        <svg viewBox="0 0 24 24" aria-hidden="true">
                          <rect x="5" y="10.5" width="14" height="10" rx="2.5" />
                          <path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5" />
                        </svg>
                        <input
                          ref={pwRef}
                          type="password"
                          placeholder={t.access.passwordPlaceholder}
                          aria-label={t.access.passwordLabel}
                          autoComplete="off"
                          spellCheck={false}
                          disabled={busy}
                          onInput={() => error && setError(null)}
                        />
                        <button className={`go${busy ? " busy" : ""}`} type="submit" aria-label={busy ? t.access.unlocking : t.access.unlock}>
                          <span>{t.access.unlock}</span>
                          <i className="spin" />
                        </button>
                      </form>
                    )}
                    <div className={`amsg${error ? " on" : ""}`} role="alert">{error}</div>
                    <div className="arow">
                      <button
                        className="aback"
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          release();
                        }}
                      >
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
                        {t.access.back}
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </m.div>
        );
      })}

      <div className="addv">
        <button className="aghost" onClick={() => setSheet("new")}>{t.vaultNew.open}</button>
        <button className="aghost" onClick={openFile}>{t.access.openFile}</button>
      </div>
      <AnimatePresence>
        {sheet && (
          <m.div key={sheet === "new" ? "new" : "file"} className="sheet-wrap" initial={{ opacity: 1 }} animate={{ opacity: 1 }} exit={{ opacity: 0, scale: 0.98 }} transition={ease}>
            {sheet === "new"
              ? <NewVaultSheet onCancel={() => setSheet(null)} onCreated={enter} />
              : <ImportSheet file={sheet.file} onCancel={() => setSheet(null)} onOpened={enter} />}
          </m.div>
        )}
      </AnimatePresence>
    </div>
  );
}
