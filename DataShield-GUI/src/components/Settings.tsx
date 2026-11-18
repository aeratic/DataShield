import { useEffect, useState, type ReactNode } from "react";
import { api, type DevStatus } from "../api";
import { usePrefs } from "../prefs";
import { t } from "../strings";
import { ModeToggle } from "./ModeToggle";
import { ChangePassword } from "./VaultForms";

type Notify = (msg: string) => void;

// The settings page, inside the vault screen. It edits the TUI's
// settings.toml (shared) and gui.toml (desktop only); every change is saved
// at once. Developer rows appear only in Developer mode.
export function SettingsPage({ notify, onBack }: { notify: Notify; onBack: () => void }) {
  const { prefs, dev, setGui, setSetting, replace } = usePrefs();
  const [status, setStatus] = useState<DevStatus | null>(null);

  useEffect(() => {
    api.devStatus().then(setStatus, () => setStatus(null));
  }, [prefs]);

  if (!prefs) return null;
  const s = prefs.settings;
  const done = (p: Promise<unknown>, msg = t.settings.saved) => p.then(() => notify(msg), () => notify(t.settings.saveFailed));
  const set = (key: string) => (v: boolean | number | string) => done(setSetting(key, v));
  const gui = (key: "theme" | "language") => (v: string) => done(setGui(key, v));

  return (
    <div className="settings">
      <div className="st-head">
        <div>
          <h1>{t.settings.title}</h1>
          <p>{t.settings.tuiNote}</p>
        </div>
        <ModeToggle />
      </div>

      <Group title={t.settings.general}>
        <Row label={t.settings.language} hint={t.settings.languageHint}>
          <Select value={prefs.gui.language} onChange={gui("language")}
            options={[["auto", t.settings.langAuto], ["it", "Italiano"], ["en", "English"]]} />
        </Row>
        <Row label={t.settings.lockDelay} hint={t.settings.lockDelayHint}>
          <Select value={s.autolock} onChange={set("autolock")}
            options={[["1m", "1 min"], ["5m", "5 min"], ["15m", "15 min"], ["off", t.settings.lockOff]]} />
        </Row>
        {dev && (
          <>
            <Row label={t.settings.confirmExit} hint={t.settings.confirmExitHint} dev>
              <Switch on={s.confirmExit} onChange={set("confirm_exit")} />
            </Row>
            <Row label={t.settings.reduceMotion} hint={t.settings.reduceMotionHint} dev>
              <Switch on={s.reduceMotion} onChange={set("reduce_motion")} />
            </Row>
            <Row label={t.settings.dataDir} hint={t.settings.dataDirHint} dev>
              <code className="st-code" title={prefs.dataDir}>{prefs.dataDir}</code>
            </Row>
          </>
        )}
      </Group>

      <Group title={t.pw.group}>
        <Row label={t.pw.change} hint={t.pw.changeHint} wide>
          <ChangePassword notify={notify} />
        </Row>
      </Group>

      <Group title={t.settings.appearance}>
        <Row label={t.settings.theme} hint={t.settings.themeHint}>
          <Segments value={prefs.gui.theme} onChange={gui("theme")}
            options={[["system", t.settings.themeSystem], ["light", t.settings.themeLight], ["dark", t.settings.themeDark]]} />
        </Row>
        <Row label={t.settings.favicons} hint={t.settings.faviconsHint}>
          <Switch on={s.favicons} onChange={set("favicons")} />
        </Row>
      </Group>

      <Group title={t.settings.browser}>
        <Row label={t.settings.loginAssist} hint={t.settings.loginAssistHint} leaks>
          <Switch on={s.loginAssist} onChange={set("login_assist")} />
        </Row>
        {dev && (
          <>
            <Row label={t.settings.installExt} hint={t.settings.installExtHint} dev />
            <Row label={t.settings.loginToken} hint={s.loginTokenSet ? t.settings.loginTokenHint : t.settings.loginTokenNone} dev>
              {s.loginTokenSet && (
                <div className="st-btns">
                  <code className="st-code mask">••••••••••••</code>
                  <button className="pill" onClick={() => api.copyToken("login").then(() => notify(t.settings.tokenCopied), () => notify(t.settings.saveFailed))}>{t.settings.copy}</button>
                  <button className="pill" onClick={() => api.regenerateLoginToken().then((p) => { replace(p); notify(t.settings.regenerated); }, () => notify(t.settings.saveFailed))}>{t.settings.regenerate}</button>
                </div>
              )}
            </Row>
          </>
        )}
      </Group>

      {dev && (
        <Group title={t.settings.agent} dev>
          <Row label={t.settings.apiUnlock} hint={t.settings.apiUnlockHint}>
            <Switch on={s.apiVaultUnlock} onChange={set("api_vault_unlock")} />
          </Row>
          <Row label={t.settings.apiItems} hint={s.ragItems ? t.settings.apiItemsHint : t.settings.apiNeedsRag}>
            <Switch on={s.apiExposeItems} disabled={!s.ragItems} onChange={set("api_expose_items")} />
          </Row>
          <Row label={t.settings.apiMemo} hint={s.ragMemo ? t.settings.apiMemoHint : t.settings.apiNeedsRag}>
            <Switch on={s.apiExposeMemo} disabled={!s.ragMemo} onChange={set("api_expose_memo")} />
          </Row>
          <Row label={t.settings.apiReveal} hint={t.settings.apiRevealHint} leaks>
            <Switch on={s.apiReveal} onChange={set("api_reveal")} />
          </Row>
          <Row label={t.settings.apiTotp} hint={t.settings.apiTotpHint} leaks>
            <Switch on={s.apiTotp} onChange={set("api_totp")} />
          </Row>
          <Row label={t.settings.apiPort} hint={t.settings.apiPortHint}>
            <Stepper value={s.apiPort} min={1024} max={65535} onChange={set("api_port")} />
          </Row>
          <Row label={t.settings.apiTtl} hint={t.settings.apiTtlHint}>
            <Select value={s.apiSessionTtl} onChange={set("api_session_ttl")} disabled={!s.apiVaultUnlock}
              options={[["5m", "5 min"], ["15m", "15 min"], ["1h", "1 h"], ["off", t.settings.lockOff]]} />
          </Row>
          <Row label={t.settings.apiToken} hint={status?.agent.file ? t.settings.apiTokenHint : t.settings.apiTokenNone}>
            {status?.agent.file && (
              <div className="st-btns">
                <code className="st-code mask">••••••••••••</code>
                <button className="pill" onClick={() => api.copyToken("api").then(() => notify(t.settings.tokenCopied), () => notify(t.settings.saveFailed))}>{t.settings.copy}</button>
              </div>
            )}
          </Row>
          <Row label={t.settings.apiTokenFile} hint={t.settings.apiTokenFileHint}>
            <Switch on={s.apiTokenFile} onChange={set("api_token_file")} />
          </Row>
        </Group>
      )}

      <Group title={t.settings.semantic}>
        <Row label={t.settings.ragItems} hint={t.settings.ragItemsHint}>
          <Switch on={s.ragItems} onChange={set("rag_items")} />
        </Row>
        {dev && (
          <>
            <Row label={t.settings.ragMemo} hint={t.settings.ragMemoHint} dev>
              <Switch on={s.ragMemo} onChange={set("rag_memo")} />
            </Row>
            <Row label={t.settings.model} hint={t.settings.modelHint} dev>
              <span className={`st-status${status?.modelPresent ? " ok" : ""}`}>
                {status?.modelPresent ? t.settings.modelReady : t.settings.modelMissing}
              </span>
            </Row>
          </>
        )}
      </Group>

      <button className="aback st-back" onClick={onBack}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
        {t.settings.back}
      </button>
    </div>
  );
}

function Group({ title, dev, children }: { title: string; dev?: boolean; children: ReactNode }) {
  return (
    <section className="st-group">
      <div className="key">{title}{dev && <span className="st-tag">dev</span>}</div>
      <div className="grp">{children}</div>
    </section>
  );
}

function Row({ label, hint, dev, leaks, wide, children }: { label: string; hint: string; dev?: boolean; leaks?: boolean; wide?: boolean; children?: ReactNode }) {
  return (
    <div className={`st-row${leaks ? " leaks" : ""}${wide ? " wide" : ""}`}>
      <div className="st-text">
        <b>{label}{dev && <span className="st-tag">dev</span>}{leaks && <span className="chip secret">SECRET LEAVES</span>}</b>
        <span>{hint}</span>
      </div>
      {children && <div className="st-ctl">{children}</div>}
    </div>
  );
}

function Switch({ on, onChange, disabled }: { on: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <button type="button" role="switch" aria-checked={on} disabled={disabled} className={`st-switch${on ? " on" : ""}`} onClick={() => onChange(!on)}>
      <span />
    </button>
  );
}

function Select({ value, options, onChange, disabled }: { value: string; options: [string, string][]; onChange: (v: string) => void; disabled?: boolean }) {
  return (
    <span className="st-select">
      <select value={value} disabled={disabled} onChange={(e) => onChange(e.target.value)}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
    </span>
  );
}

function Segments({ value, options, onChange }: { value: string; options: [string, string][]; onChange: (v: string) => void }) {
  return (
    <div className="st-segs" role="radiogroup">
      {options.map(([v, l]) => (
        <button key={v} type="button" role="radio" aria-checked={v === value} className={v === value ? "on" : ""} onClick={() => v !== value && onChange(v)}>{l}</button>
      ))}
    </div>
  );
}

function Stepper({ value, min, max, onChange }: { value: number; min: number; max: number; onChange: (v: number) => void }) {
  return (
    <div className="st-step">
      <button type="button" aria-label="-" disabled={value <= min} onClick={() => onChange(value - 1)}>−</button>
      <span>{value}</span>
      <button type="button" aria-label="+" disabled={value >= max} onClick={() => onChange(value + 1)}>+</button>
    </div>
  );
}
