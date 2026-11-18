import { Reveal } from "./Reveal";
import * as m from "motion/react-m";
import { useReducedMotionConfig } from "motion/react";
import { glide, reduced } from "../motion";
import { usePrefs } from "../prefs";
import { t } from "../strings";

// User / Developer: a pill with two icon-only segments and a sliding thumb.
export function ModeToggle({ className = "" }: { className?: string }) {
  const { prefs, setGui } = usePrefs();
  const reduce = !!useReducedMotionConfig();
  const dev = prefs?.gui.mode === "developer";
  const pick = (mode: "user" | "developer") => {
    if (prefs && prefs.gui.mode !== mode) setGui("mode", mode).catch(() => {});
  };
  return (
    <div className={`seg ${className}`} data-mode={dev ? "dev" : "user"} role="radiogroup" aria-label={t.mode.label}>
      <m.span className="seg-thumb" aria-hidden="true" initial={false} animate={{ x: dev ? 40 : 0 }} transition={reduce ? reduced : glide} />
      <button type="button" role="radio" aria-checked={!dev} className={!dev ? "on" : ""} title={t.mode.user} aria-label={t.mode.user} onClick={() => pick("user")}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <circle cx="12" cy="8.5" r="3.8" /><path d="M4.8 20c.9-3.7 3.8-5.8 7.2-5.8s6.3 2.1 7.2 5.8" />
        </svg>
      </button>
      <button type="button" role="radio" aria-checked={dev} className={dev ? "on" : ""} title={t.mode.developer} aria-label={t.mode.developer} onClick={() => pick("developer")}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M8.5 7.5 4 12l4.5 4.5M15.5 7.5 20 12l-4.5 4.5M13.4 5.5l-2.8 13" />
        </svg>
      </button>
    </div>
  );
}

/** Mono key/value inset for developer details. Grows in with Developer mode and folds away in User mode. */
export function TechPanel({ rows, className = "" }: { rows: [string, string, string?][]; className?: string }) {
  const { dev } = usePrefs();
  return (
    <Reveal show={dev}>
    <dl className={`tech ${className}`}>
      {rows.map(([k, v, full]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd title={full ?? v}><bdi dir="ltr">{v}</bdi></dd>
        </div>
      ))}
    </dl>
    </Reveal>
  );
}
