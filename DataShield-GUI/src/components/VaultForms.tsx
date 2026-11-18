import { useEffect, useRef, useState, type FormEvent } from "react";
import * as m from "motion/react-m";
import { api, type CryptoChoices } from "../api";
import { errorText, strength, t } from "../strings";
import { usePrefs } from "../prefs";
import { ease } from "../motion";

// Passwords in these forms are read from the input elements at submit time
// and handed straight to Rust; React state only ever holds their strength.

export function StrengthMeter({ level }: { level: number | null }) {
  if (level === null) return <div className="meter" aria-hidden="true"><i /><i /><i /><i /></div>;
  return (
    <div className={`meter l${level}`} role="meter" aria-valuemin={0} aria-valuemax={4} aria-valuenow={level} aria-label={t.strength.label}>
      <i /><i /><i /><i />
      <span>{t.strength.levels[level]}</span>
    </div>
  );
}

function Sel({ value, options, onChange, label }: { value: string; options: [string, string][]; onChange: (v: string) => void; label: string }) {
  return (
    <span className="st-select wide">
      <select value={value} aria-label={label} onChange={(e) => onChange(e.target.value)}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
    </span>
  );
}

export function NewVaultSheet({ onCreated, onCancel }: { onCreated: (name: string) => void; onCancel: () => void }) {
  const { dev } = usePrefs();
  const [level, setLevel] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [choices, setChoices] = useState<CryptoChoices | null>(null);
  const [algorithm, setAlgorithm] = useState("");
  const [kdf, setKdf] = useState("");
  const name = useRef<HTMLInputElement>(null);
  const pw = useRef<HTMLInputElement>(null);
  const confirm = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.cryptoChoices().then((c) => {
      setChoices(c);
      setAlgorithm(c.defaultAlgorithm);
      setKdf(c.defaultKdf);
    }, () => {});
    name.current?.focus();
  }, []);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || !name.current || !pw.current || !confirm.current) return;
    setBusy(true);
    setError(null);
    const vaultName = name.current.value.trim();
    try {
      await api.createVault({
        name: vaultName, password: pw.current.value, confirm: confirm.current.value,
        algorithm: dev ? algorithm || null : null, kdf: dev ? kdf || null : null,
      });
      pw.current.value = "";
      confirm.current.value = "";
      onCreated(vaultName);
    } catch (err) {
      setBusy(false);
      setError(errorText(err));
    }
  }

  return (
    <m.form className="sheet" onSubmit={submit} autoComplete="off" initial={{ opacity: 0, y: 14, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} transition={ease}>
      <div className="key">{t.vaultNew.open}</div>
      <h2>{t.vaultNew.title}</h2>
      <p>{t.vaultNew.lead}</p>
      <label className="fld"><span>{t.vaultNew.name}</span>
        <input ref={name} className="ed-in" spellCheck={false} onInput={() => setError(null)} />
      </label>
      <label className="fld"><span>{t.vaultNew.password}</span>
        <input ref={pw} className="ed-in" type="password" spellCheck={false} autoComplete="new-password"
          onInput={(e) => { setError(null); setLevel(e.currentTarget.value ? strength(e.currentTarget.value) : null); }} />
      </label>
      <StrengthMeter level={level} />
      <label className="fld"><span>{t.vaultNew.confirm}</span>
        <input ref={confirm} className="ed-in" type="password" spellCheck={false} autoComplete="new-password" onInput={() => setError(null)} />
      </label>
      {dev && choices && (
        <div className="sheet-dev">
          <div className="sheet-dev-k">{t.vaultNew.defaults}<span className="st-tag">dev</span></div>
          <label className="fld"><span>{t.vaultNew.cipher}</span>
            <Sel label={t.vaultNew.cipher} value={algorithm} onChange={setAlgorithm} options={choices.algorithms.map((a) => [a.name, a.name])} />
          </label>
          <label className="fld"><span>{t.vaultNew.kdf}</span>
            <Sel label={t.vaultNew.kdf} value={kdf} onChange={setKdf}
              options={choices.kdfs.map((k) => [k.name, k.hardened ? k.name : `${k.name} · ${t.vaultNew.weakKdf}`])} />
          </label>
        </div>
      )}
      <div className="sheet-note">{t.vaultNew.noRecovery}</div>
      <div className={`amsg${error ? " on" : ""}`} role="alert">{error}</div>
      <div className="sheet-btns">
        <button type="button" className="pill" onClick={onCancel} disabled={busy}>{t.vaultNew.cancel}</button>
        <button type="submit" className="pill solid" disabled={busy}>{busy ? t.vaultNew.creating : t.vaultNew.create}</button>
      </div>
    </m.form>
  );
}

export function ImportSheet({ file, onOpened, onCancel }: { file: string; onOpened: (name: string) => void; onCancel: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pw = useRef<HTMLInputElement>(null);
  useEffect(() => pw.current?.focus(), []);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || !pw.current?.value) return;
    setBusy(true);
    setError(null);
    try {
      const name = await api.importVault(pw.current.value);
      pw.current.value = "";
      onOpened(name);
    } catch (err) {
      if (pw.current) pw.current.value = "";
      setBusy(false);
      setError(errorText(err));
    }
  }
  return (
    <m.form className="sheet" onSubmit={submit} autoComplete="off" initial={{ opacity: 0, y: 14, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} transition={ease}>
      <div className="key">{t.vaultNew.importTitle}</div>
      <h2 className="mono-name">{file}</h2>
      <p>{t.vaultNew.importLead(file)}</p>
      <label className="fld"><span>{t.access.passwordLabel}</span>
        <input ref={pw} className="ed-in" type="password" spellCheck={false} onInput={() => setError(null)} />
      </label>
      <div className={`amsg${error ? " on" : ""}`} role="alert">{error}</div>
      <div className="sheet-btns">
        <button type="button" className="pill" onClick={onCancel} disabled={busy}>{t.vaultNew.cancel}</button>
        <button type="submit" className="pill solid" disabled={busy}>{busy ? t.access.unlocking : t.vaultNew.importGo}</button>
      </div>
    </m.form>
  );
}

/** Settings → Vault → master password: current + new + confirm, inline. */
export function ChangePassword({ notify }: { notify: (m: string) => void }) {
  const [open, setOpen] = useState(false);
  const [level, setLevel] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const cur = useRef<HTMLInputElement>(null);
  const next = useRef<HTMLInputElement>(null);
  const conf = useRef<HTMLInputElement>(null);
  if (!open) return <button className="pill" onClick={() => setOpen(true)}>{t.pw.changeBtn}</button>;
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy || !cur.current || !next.current || !conf.current) return;
    setBusy(true);
    setError(null);
    try {
      await api.changePassword(cur.current.value, next.current.value, conf.current.value);
      notify(t.pw.done);
      setOpen(false);
      setLevel(null);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
      [cur, next, conf].forEach((r) => r.current && (r.current.value = ""));
    }
  }
  return (
    <m.form className="pwform" onSubmit={submit} autoComplete="off" initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
      <label className="fld"><span>{t.pw.current}</span><input ref={cur} className="ed-in" type="password" onInput={() => setError(null)} /></label>
      <label className="fld"><span>{t.pw.next}</span>
        <input ref={next} className="ed-in" type="password" autoComplete="new-password"
          onInput={(e) => { setError(null); setLevel(e.currentTarget.value ? strength(e.currentTarget.value) : null); }} />
      </label>
      <StrengthMeter level={level} />
      <label className="fld"><span>{t.pw.confirm}</span><input ref={conf} className="ed-in" type="password" autoComplete="new-password" onInput={() => setError(null)} /></label>
      <div className={`amsg${error ? " on" : ""}`} role="alert">{error}</div>
      <div className="sheet-btns">
        <button type="button" className="pill" disabled={busy} onClick={() => { setOpen(false); setError(null); setLevel(null); }}>{t.pw.cancel}</button>
        <button type="submit" className="pill solid" disabled={busy}>{busy ? t.pw.applying : t.pw.apply}</button>
      </div>
    </m.form>
  );
}
