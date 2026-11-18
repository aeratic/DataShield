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
    <div className={`seg ${className}`} role="radiogroup" aria-label={t.mode.label}>
      <m.span className="seg-thumb" aria-hidden="true" initial={false} animate={{ x: dev ? 36 : 0 }} transition={reduce ? reduced : glide} />
      <button type="button" role="radio" aria-checked={!dev} className={!dev ? "on" : ""} title={t.mode.user} aria-label={t.mode.user} onClick={() => pick("user")}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <circle cx="12" cy="8" r="3.6" /><path d="M5 20c1.2-3.6 4-5.2 7-5.2s5.8 1.6 7 5.2" />
        </svg>
      </button>
      <button type="button" role="radio" aria-checked={dev} className={dev ? "on" : ""} title={t.mode.developer} aria-label={t.mode.developer} onClick={() => pick("developer")}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="m8.5 7.5-5 4.5 5 4.5M15.5 7.5l5 4.5-5 4.5" />
        </svg>
      </button>
    </div>
  );
}

/** Mono key/value inset for developer details. Renders nothing in User mode. */
export function TechPanel({ rows, className = "" }: { rows: [string, string, string?][]; className?: string }) {
  const { dev } = usePrefs();
  if (!dev) return null;
  return (
    <dl className={`tech ${className}`}>
      {rows.map(([k, v, full]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd title={full ?? v}><bdi dir="ltr">{v}</bdi></dd>
        </div>
      ))}
    </dl>
  );
}
