import { useEffect, useState, type ReactNode } from "react";
import { api, type BrowserInfo, type DevStatus, type SyncForm, type SyncInfo, type SyncReport } from "../api";
import { usePrefs } from "../prefs";
import { errorText, shortWhen, stamp, t } from "../strings";
import { ModeToggle } from "./ModeToggle";
import { ChangePassword } from "./VaultForms";
import { AutoHeight, Reveal } from "./Reveal";

type Notify = (msg: string) => void;

// The settings page, inside the vault screen. It edits the TUI's
// settings.toml (shared) and gui.toml (desktop only); every change is saved
// at once. Developer rows appear only in Developer mode.
export function SettingsPage({ notify, vault, onBack, screen }: {
  notify: Notify; vault: string; onBack: () => void;
  /** on its own screen: the top bar carries the title and Back */
  screen?: boolean;
}) {
  const { prefs, dev, setGui, setSetting } = usePrefs();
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
          {!screen && <h1>{t.settings.title}</h1>}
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
        <Reveal show={dev} className="st-rev">
            <Row label={t.settings.confirmExit} hint={t.settings.confirmExitHint} dev>
              <Switch on={s.confirmExit} onChange={set("confirm_exit")} />
            </Row>
            <Row label={t.settings.reduceMotion} hint={t.settings.reduceMotionHint} dev>
              <Switch on={s.reduceMotion} onChange={set("reduce_motion")} />
            </Row>
            <Row label={t.settings.dataDir} hint={t.settings.dataDirHint} dev>
              <code className="st-code" title={prefs.dataDir}>{prefs.dataDir}</code>
            </Row>
        </Reveal>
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

      <SyncGroup vault={vault} notify={notify} />

      <Group title={t.settings.browser}>
        <Row label={t.settings.loginAssist} hint={t.settings.loginAssistHint} leaks>
          <Switch on={s.loginAssist} onChange={set("login_assist")} />
        </Row>
        <BrowserRows notify={notify} status={status} />
      </Group>

      <Reveal show={dev}>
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
      </Reveal>

      <Group title={t.settings.semantic}>
        <Row label={t.settings.ragItems} hint={t.settings.ragItemsHint}>
          <Switch on={s.ragItems} onChange={set("rag_items")} />
        </Row>
        <Row label={t.settings.ragMemo} hint={t.settings.ragMemoHint}>
          <Switch on={s.ragMemo} onChange={set("rag_memo")} />
        </Row>
        <Row label={t.settings.model} hint={t.settings.modelHint}>
          {status?.modelPresent ? (
            <span className="st-status ok">{t.settings.modelReady}</span>
          ) : (
            <div className="st-btns">
              <span className="st-status">{t.settings.modelMissing}</span>
              <button className="pill" onClick={() => api.ragDownload().then(() => notify(t.rag.downloading), (e) => notify(errorText(e)))}>{t.rag.download}</button>
            </div>
          )}
        </Row>
      </Group>

      {!screen && (
        <button className="aback st-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
          {t.settings.back}
        </button>
      )}
    </div>
  );
}

/** The toast text of a finished sync round. */
export function syncReportText(r: SyncReport): string {
  switch (r.kind) {
    case "pushed": return t.sync.pushed;
    case "pulled": return t.sync.pulled;
    case "up_to_date": return t.sync.upToDate;
    case "diverged": return t.sync.diverged(r.local ?? 0, r.remote ?? 0);
    default: return t.sync.failedMsg(r.message ?? "");
  }
}

const EMPTY_SYNC: SyncForm = { host: "", user: "", remoteDir: "", keyPath: "", auto: false };

/** Settings → Sync: the open vault's SSH endpoint (the TUI's sidecar). */
function SyncGroup({ vault, notify }: { vault: string; notify: Notify }) {
  const { dev } = usePrefs();
  const [info, setInfo] = useState<SyncInfo | null | undefined>(undefined);
  const [form, setForm] = useState<SyncForm | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.syncGet(vault).then(setInfo, () => setInfo(null));
  }, [vault]);
  if (info === undefined) return null;
  const edit = (k: keyof SyncForm) => (v: string | boolean) => setForm((f) => ({ ...(f ?? EMPTY_SYNC), [k]: v }));
  const save = () => form && api.syncSet(vault, form).then((i) => { setInfo(i); setForm(null); notify(t.sync.saved); }, (e) => notify(errorText(e)));
  const now = () => {
    setBusy(true);
    api.syncNow().then((r) => {
      notify(syncReportText(r));
      api.syncGet(vault).then(setInfo, () => {});
    }, (e) => notify(errorText(e))).finally(() => setBusy(false));
  };
  return (
    <Group title={t.sync.group}>
      <AutoHeight>
      {form ? (
        <>
          <Row label={t.sync.host} hint={t.sync.hostHint}><TextInput value={form.host} onChange={edit("host")} placeholder="vps.example.com" /></Row>
          <Row label={t.sync.user} hint={t.sync.userHint}><TextInput value={form.user} onChange={edit("user")} placeholder="me" /></Row>
          <Row label={t.sync.dir} hint={t.sync.dirHint}><TextInput value={form.remoteDir} onChange={edit("remoteDir")} placeholder="~/.datashield" /></Row>
          <Row label={t.sync.key} hint={t.sync.keyHint}><TextInput value={form.keyPath} onChange={edit("keyPath")} placeholder="~/.ssh/id_ed25519" /></Row>
          <Row label={t.sync.auto} hint={t.sync.autoHint}><Switch on={form.auto} onChange={edit("auto")} /></Row>
          <div className="st-row st-actions">
            {info && <button className="pill danger" onClick={() => api.syncRemove(vault).then(() => { setInfo(null); setForm(null); notify(t.sync.removed); }, (e) => notify(errorText(e)))}>{t.sync.remove}</button>}
            <span className="st-fill" />
            <button className="pill" onClick={() => setForm(null)}>{t.editor.cancel}</button>
            <button className="pill solid" onClick={save}>{t.sync.save}</button>
          </div>
        </>
      ) : info ? (
        <>
          <Row label={`${info.form.user}@${info.form.host}`} hint={t.sync.lead(vault)}>
            <button className="pill" onClick={() => setForm({ ...info.form })}>{t.detail.edit}</button>
          </Row>
          <Row label={t.sync.last} hint={info.lastSynced ? `${t.sync.synced(shortWhen(info.lastSynced))} · ${stamp(info.lastSynced)}` : t.sync.never}>
            <button className={`pill solid${busy ? " busy" : ""}`} disabled={busy} onClick={now}>{busy ? t.sync.syncing : t.sync.now}</button>
          </Row>
          <Reveal show={dev} className="st-rev">
            <div className="st-row st-cmds">
              <dl className="tech">
                {info.commands.map((c, i) => <div key={i}><dt>{i === 0 ? "probe" : "sftp"}</dt><dd title={c}>{c}</dd></div>)}
              </dl>
            </div>
          </Reveal>
        </>
      ) : (
        <Row label={t.sync.notSet} hint={t.sync.lead(vault)}>
          <button className="pill" onClick={() => setForm({ ...EMPTY_SYNC })}>{t.sync.setUp}</button>
        </Row>
      )}
      </AutoHeight>
    </Group>
  );
}

/** Settings → Browser: pairing (token + port), regenerate, install. */
function BrowserRows({ notify, status }: { notify: Notify; status: DevStatus | null }) {
  const { prefs, replace } = usePrefs();
  const [token, setToken] = useState<string | null>(null);
  const [browser, setBrowser] = useState<BrowserInfo | null>(null);
  useEffect(() => {
    api.browserInfo().then(setBrowser, () => {});
  }, []);
  // a shown token goes away by itself after a while
  useEffect(() => {
    if (!token) return;
    const h = setTimeout(() => setToken(null), 30_000);
    return () => clearTimeout(h);
  }, [token]);
  if (!prefs) return null;
  const s = prefs.settings;
  return (
    <>
      <Row label={t.pair.row} hint={s.loginTokenSet ? t.pair.hint : t.settings.loginTokenNone} wide={s.loginTokenSet}>
        {s.loginTokenSet && (
          <div className="pair">
            <div className="pair-line">
              <code className={`st-code${token ? "" : " mask"}`}>{token ?? "••••••••••••••••••••••••"}</code>
              <button className="pill" onClick={() => token ? setToken(null) : api.revealLoginToken().then(setToken, (e) => notify(errorText(e)))}>{token ? t.pair.hide : t.pair.show}</button>
              <button className="pill" onClick={() => api.copyToken("login").then(() => notify(t.settings.tokenCopied), (e) => notify(errorText(e)))}>{t.pair.copy}</button>
            </div>
            <div className="pair-line">
              <span className="pair-k">{t.pair.port}</span>
              <code className="st-code">{s.apiPort}</code>
              <span className={`st-status${status?.agent.listening ? " ok" : ""}`}>{status?.agent.listening ? t.pair.listening : t.pair.notListening}</span>
            </div>
            <span className="pair-note">{t.pair.apiNeeded}</span>
          </div>
        )}
      </Row>
      <Reveal show={s.loginTokenSet} className="st-rev">
        <Row label={t.pair.regenerate} hint={t.pair.regenerateHint}>
          <button className="pill" onClick={() => api.regenerateLoginToken().then((p) => { replace(p); setToken(null); notify(t.settings.regenerated); }, () => notify(t.settings.saveFailed))}>{t.pair.regenerate}</button>
        </Row>
      </Reveal>
      <Row label={t.pair.install} hint={browser?.storeUrl ? t.pair.installStore(browser.family) : t.pair.installLocal}>
        <div className="st-btns">
          <span className="st-status" title={browser?.name ?? undefined}>
            {browser && browser.family !== "?" ? `${t.pair.browser}: ${browser.family}` : t.pair.unknownBrowser}
          </span>
          {browser?.storeUrl && <button className="pill" onClick={() => api.openStore().catch((e) => notify(errorText(e)))}>{t.pair.openStore}</button>}
        </div>
      </Row>
    </>
  );
}

function TextInput({ value, onChange, placeholder }: { value: string; onChange: (v: string) => void; placeholder?: string }) {
  return <input className="st-input" value={value} placeholder={placeholder} spellCheck={false} autoComplete="off" autoCapitalize="off" onChange={(e) => onChange(e.target.value)} />;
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
