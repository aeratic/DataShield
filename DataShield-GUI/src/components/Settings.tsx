import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AnimatePresence } from "motion/react";
import * as m from "motion/react-m";
import { api, type BrowserInfo, type DevStatus, type SyncForm, type SyncInfo, type SyncReport, type VaultWhere } from "../api";
import { usePrefs } from "../prefs";
import { ease } from "../motion";
import { errorText, shortWhen, stamp, t } from "../strings";
import { ModeToggle } from "./ModeToggle";
import { ChangePassword } from "./VaultForms";
import { Modal } from "./Modal";
import { Reveal } from "./Reveal";
import { WhereIcon } from "./Icons";
import { ImportSection, PRODUCTS } from "./ImportFrom";

type Notify = (msg: string) => void;
type Sec = "general" | "appearance" | "vault" | "import" | "search" | "sync" | "browser" | "developer";

// Settings, laid out like a system preferences window: a navigation column
// on the left, one section at a time on the right. It edits the TUI's
// settings.toml (shared) and gui.toml (desktop only); every change is saved
// at once. Developer-only rows all live in the Developer section.

const SECTIONS: Sec[] = ["general", "appearance", "vault", "import", "search", "sync", "browser", "developer"];

const secName = (s: Sec) => ({
  general: t.settings.secGeneral, appearance: t.settings.secAppearance, vault: t.settings.secVault, import: t.settings.secImport,
  search: t.settings.secSearch, sync: t.settings.secSync, browser: t.settings.secBrowser, developer: t.settings.secDeveloper,
})[s];

const secDesc = (s: Sec, vault: string) => ({
  general: t.settings.descGeneral, appearance: t.settings.descAppearance, vault: t.settings.descVault(vault), import: t.settings.descImport(vault),
  search: t.settings.descSearch, sync: t.settings.descSync, browser: t.settings.descBrowser, developer: t.settings.descDeveloper,
})[s];

/** Every row, for the settings search: id, section, words shown. */
function rowIndex(): { id: string; sec: Sec; label: string; hint: string }[] {
  const S = t.settings;
  return [
    { id: "language", sec: "general", label: S.language, hint: S.languageHint },
    { id: "autolock", sec: "general", label: S.lockDelay, hint: S.lockDelayHint },
    { id: "confirmExit", sec: "general", label: S.confirmExit, hint: S.confirmExitHint },
    { id: "reduceMotion", sec: "general", label: S.reduceMotion, hint: S.reduceMotionHint },
    { id: "theme", sec: "appearance", label: S.theme, hint: S.themeHint },
    { id: "favicons", sec: "appearance", label: S.favicons, hint: S.faviconsHint },
    { id: "location", sec: "vault", label: S.location, hint: t.access.where.local },
    { id: "password", sec: "vault", label: t.pw.change, hint: t.pw.changeHint },
    { id: "lockNow", sec: "vault", label: S.lockNow, hint: S.lockNowHint },
    ...PRODUCTS.map((p) => ({ id: `import-${p.id}`, sec: "import" as Sec, label: t.imp.title(p.name), hint: p.formats })),
    { id: "ragItems", sec: "search", label: S.ragItems, hint: S.ragItemsHint },
    { id: "ragMemo", sec: "search", label: S.ragMemo, hint: S.ragMemoHint },
    { id: "model", sec: "search", label: S.model, hint: S.modelHint },
    { id: "syncServer", sec: "sync", label: t.sync.host, hint: S.descSync },
    { id: "syncNow", sec: "sync", label: t.sync.now, hint: t.sync.last },
    { id: "syncAuto", sec: "sync", label: t.sync.auto, hint: t.sync.autoHint },
    { id: "loginAssist", sec: "browser", label: S.loginAssist, hint: S.loginAssistHint },
    { id: "pair", sec: "browser", label: t.pair.row, hint: `${t.pair.hint} ${t.pair.regenerate}` },
    { id: "install", sec: "browser", label: t.pair.install, hint: t.pair.openStore },
    { id: "devMode", sec: "developer", label: S.devMode, hint: S.devModeHint },
    { id: "apiUnlock", sec: "developer", label: S.apiUnlock, hint: S.apiUnlockHint },
    { id: "apiItems", sec: "developer", label: S.apiItems, hint: S.apiItemsHint },
    { id: "apiMemo", sec: "developer", label: S.apiMemo, hint: S.apiMemoHint },
    { id: "apiReveal", sec: "developer", label: S.apiReveal, hint: S.apiRevealHint },
    { id: "apiTotp", sec: "developer", label: S.apiTotp, hint: S.apiTotpHint },
    { id: "apiPort", sec: "developer", label: S.apiPort, hint: S.apiPortHint },
    { id: "apiTtl", sec: "developer", label: S.apiTtl, hint: S.apiTtlHint },
    { id: "apiToken", sec: "developer", label: S.apiToken, hint: S.apiTokenHint },
    { id: "apiTokenFile", sec: "developer", label: S.apiTokenFile, hint: S.apiTokenFileHint },
    { id: "agentFile", sec: "developer", label: S.agentFile, hint: S.agentFileOn },
    { id: "dataDir", sec: "developer", label: S.dataDir, hint: S.dataDirHint },
    { id: "vaultFile", sec: "developer", label: S.vaultFile, hint: S.vaultFileHint },
    { id: "syncCmds", sec: "developer", label: S.grpSyncCmds, hint: S.syncCmdsHint },
  ];
}

const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

export function SettingsPage({ notify, vault, where, path, onBack, onLock }: {
  notify: Notify; vault: string; where: VaultWhere; path: string | null; onBack: () => void; onLock: () => void;
}) {
  const { prefs, dev, setGui, setSetting } = usePrefs();
  const [sec, setSec] = useState<Sec>("general");
  const [query, setQuery] = useState("");
  const [flash, setFlash] = useState<string | null>(null);
  const [status, setStatus] = useState<DevStatus | null>(null);
  const [sync, setSync] = useState<SyncInfo | null | undefined>(undefined);
  const main = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.devStatus().then(setStatus, () => setStatus(null));
  }, [prefs]);
  useEffect(() => {
    api.syncGet(vault).then(setSync, () => setSync(null));
  }, [vault]);

  // the toast moves bottom-left, over the navigation, while settings are open
  useEffect(() => {
    document.documentElement.setAttribute("data-settings", "");
    return () => document.documentElement.removeAttribute("data-settings");
  }, []);

  // a search hit was picked: bring its row into view and mark it briefly
  useEffect(() => {
    if (!flash) return;
    const h1 = window.setTimeout(() => {
      main.current?.querySelector(`[data-row="${flash}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" });
    }, 260);
    const h2 = window.setTimeout(() => setFlash(null), 1800);
    return () => { clearTimeout(h1); clearTimeout(h2); };
  }, [flash]);

  const index = useMemo(rowIndex, [prefs?.gui.language]);
  const q = fold(query.trim());
  const hits = q ? index.filter((r) => fold(`${r.label} ${r.hint} ${secName(r.sec)}`).includes(q)) : [];
  const hitSecs = new Set(hits.map((h) => h.sec));

  if (!prefs) return null;
  const s = prefs.settings;
  const done = (p: Promise<unknown>, msg = t.settings.saved) => p.then(() => notify(msg), () => notify(t.settings.saveFailed));
  const set = (key: string) => (v: boolean | number | string) => done(setSetting(key, v));
  const gui = (key: "theme" | "language") => (v: string) => done(setGui(key, v));

  const go = (to: Sec, row?: string) => {
    setQuery("");
    setSec(to);
    main.current?.scrollTo({ top: 0 });
    if (row) setFlash(row);
  };

  const R = (p: Omit<RowProps, "flash">) => <Row {...p} flash={flash === p.id} />;

  let body: ReactNode;
  if (q) {
    body = hits.length === 0 ? <p className="st-none">{t.settings.findNone}</p> : (
      SECTIONS.filter((x) => hitSecs.has(x)).map((x) => (
        <Group key={x} title={secName(x)}>
          {hits.filter((h) => h.sec === x).map((h) => (
            <button key={h.id} className="st-row st-hit" onClick={() => go(h.sec, h.id)}>
              <div className="st-text"><b>{h.label}</b><span>{h.hint}</span></div>
              <svg className="st-go" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
            </button>
          ))}
        </Group>
      ))
    );
  } else if (sec === "general") {
    body = (
      <>
        <Group title={t.settings.grpInterface}>
          {R({ id: "language", label: t.settings.language, hint: t.settings.languageHint, children:
            <Select value={prefs.gui.language} onChange={gui("language")} options={[["auto", t.settings.langAuto], ["it", "Italiano"], ["en", "English"]]} /> })}
        </Group>
        <Group title={t.settings.grpLocking}>
          {R({ id: "autolock", label: t.settings.lockDelay, hint: t.settings.lockDelayHint, children:
            <Select value={s.autolock} onChange={set("autolock")} options={[["1m", "1 min"], ["5m", "5 min"], ["15m", "15 min"], ["off", t.settings.lockOff]]} /> })}
        </Group>
        <Group title={t.settings.grpWindow}>
          {R({ id: "confirmExit", label: t.settings.confirmExit, hint: t.settings.confirmExitHint, children: <Switch on={s.confirmExit} onChange={set("confirm_exit")} /> })}
          {R({ id: "reduceMotion", label: t.settings.reduceMotion, hint: t.settings.reduceMotionHint, children: <Switch on={s.reduceMotion} onChange={set("reduce_motion")} /> })}
        </Group>
      </>
    );
  } else if (sec === "appearance") {
    body = (
      <Group title={t.settings.grpLook}>
        {R({ id: "theme", label: t.settings.theme, hint: t.settings.themeHint, children:
          <Segments value={prefs.gui.theme} onChange={gui("theme")} options={[["system", t.settings.themeSystem], ["light", t.settings.themeLight], ["dark", t.settings.themeDark]]} /> })}
        {R({ id: "favicons", label: t.settings.favicons, hint: t.settings.faviconsHint, children: <Switch on={s.favicons} onChange={set("favicons")} /> })}
      </Group>
    );
  } else if (sec === "vault") {
    body = <VaultSection notify={notify} vault={vault} where={where} onLock={onLock} R={R} />;
  } else if (sec === "import") {
    body = <ImportSection notify={notify} vault={vault} group={(title, children) => <Group title={title}>{children}</Group>} />;
  } else if (sec === "search") {
    body = (
      <>
        <Group title={t.settings.grpIndexes}>
          {R({ id: "ragItems", label: t.settings.ragItems, hint: t.settings.ragItemsHint, children: <Switch on={s.ragItems} onChange={set("rag_items")} /> })}
          {R({ id: "ragMemo", label: t.settings.ragMemo, hint: t.settings.ragMemoHint, children: <Switch on={s.ragMemo} onChange={set("rag_memo")} /> })}
        </Group>
        <Group title={t.settings.grpModel}>
          {R({ id: "model", label: t.settings.model, hint: t.settings.modelHint, children: status?.modelPresent ? (
            <span className="st-status ok">{t.settings.modelReady}</span>
          ) : (
            <div className="st-btns">
              <span className="st-status">{t.settings.modelMissing}</span>
              <button className="pill" onClick={() => api.ragDownload().then(() => notify(t.rag.downloading), (e) => notify(errorText(e)))}>{t.rag.download}</button>
            </div>
          ) })}
        </Group>
      </>
    );
  } else if (sec === "sync") {
    body = <SyncSection vault={vault} notify={notify} info={sync} setInfo={setSync} R={R} />;
  } else if (sec === "browser") {
    body = (
      <>
        <Group title={t.settings.grpAccess}>
          {R({ id: "loginAssist", label: t.settings.loginAssist, hint: t.settings.loginAssistHint, leaks: true, children: <Switch on={s.loginAssist} onChange={set("login_assist")} /> })}
        </Group>
        <BrowserRows notify={notify} status={status} R={R} />
      </>
    );
  } else {
    body = (
      <>
        <Group title={t.settings.grpMode}>
          {R({ id: "devMode", label: t.settings.devMode, hint: t.settings.devModeHint, children: <ModeToggle /> })}
        </Group>
        <Reveal show={!dev}><p className="st-none">{t.settings.devOff}</p></Reveal>
        <Reveal show={dev}>
          <Group title={t.settings.grpApi}>
            {R({ id: "apiUnlock", label: t.settings.apiUnlock, hint: t.settings.apiUnlockHint, children: <Switch on={s.apiVaultUnlock} onChange={set("api_vault_unlock")} /> })}
            {R({ id: "apiItems", label: t.settings.apiItems, hint: s.ragItems ? t.settings.apiItemsHint : t.settings.apiNeedsRag, children: <Switch on={s.apiExposeItems} disabled={!s.ragItems} onChange={set("api_expose_items")} /> })}
            {R({ id: "apiMemo", label: t.settings.apiMemo, hint: s.ragMemo ? t.settings.apiMemoHint : t.settings.apiNeedsRag, children: <Switch on={s.apiExposeMemo} disabled={!s.ragMemo} onChange={set("api_expose_memo")} /> })}
            {R({ id: "apiReveal", label: t.settings.apiReveal, hint: t.settings.apiRevealHint, leaks: true, children: <Switch on={s.apiReveal} onChange={set("api_reveal")} /> })}
            {R({ id: "apiTotp", label: t.settings.apiTotp, hint: t.settings.apiTotpHint, leaks: true, children: <Switch on={s.apiTotp} onChange={set("api_totp")} /> })}
            {R({ id: "apiPort", label: t.settings.apiPort, hint: t.settings.apiPortHint, children: <Stepper value={s.apiPort} min={1024} max={65535} onChange={set("api_port")} /> })}
            {R({ id: "apiTtl", label: t.settings.apiTtl, hint: t.settings.apiTtlHint, children:
              <Select value={s.apiSessionTtl} onChange={set("api_session_ttl")} disabled={!s.apiVaultUnlock} options={[["5m", "5 min"], ["15m", "15 min"], ["1h", "1 h"], ["off", t.settings.lockOff]]} /> })}
            {R({ id: "apiToken", label: t.settings.apiToken, hint: status?.agent.file ? t.settings.apiTokenHint : t.settings.apiTokenNone, children: status?.agent.file ? (
              <div className="st-btns">
                <code className="st-code mask">••••••••••••</code>
                <button className="pill" onClick={() => api.copyToken("api").then(() => notify(t.settings.tokenCopied), () => notify(t.settings.saveFailed))}>{t.settings.copy}</button>
              </div>
            ) : undefined })}
            {R({ id: "apiTokenFile", label: t.settings.apiTokenFile, hint: t.settings.apiTokenFileHint, children: <Switch on={s.apiTokenFile} onChange={set("api_token_file")} /> })}
            {R({ id: "agentFile", label: t.settings.agentFile, hint: status?.agent.file ? t.settings.agentFileOn : t.settings.agentFileOff, children:
              <span className={`st-status${status?.agent.file ? " ok" : ""}`}>{status?.agent.file ? t.tech.present : t.tech.absent}</span> })}
          </Group>
          <Group title={t.settings.grpFiles}>
            {R({ id: "dataDir", label: t.settings.dataDir, hint: t.settings.dataDirHint, children: <code className="st-code path" title={prefs.dataDir}>{prefs.dataDir}</code> })}
            {path && R({ id: "vaultFile", label: t.settings.vaultFile, hint: t.settings.vaultFileHint, children: <code className="st-code path" title={path}>{path}</code> })}
          </Group>
          {sync && (
            <Group title={t.settings.grpSyncCmds}>
              <div className="st-row st-cmds" data-row="syncCmds">
                <dl className="tech">
                  {sync.commands.map((c, i) => <div key={i}><dt>{i === 0 ? "probe" : "sftp"}</dt><dd title={c}>{c}</dd></div>)}
                </dl>
              </div>
            </Group>
          )}
        </Reveal>
      </>
    );
  }

  const view = q ? "find" : sec;
  return (
    <div className="stw">
      <aside className="st-nav">
        <button className="aback st-backbtn" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
          {t.settings.back}
        </button>
        <label className="st-find">
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>
          <input value={query} placeholder={t.settings.find} aria-label={t.settings.find} spellCheck={false} autoComplete="off"
            onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setQuery("")} />
          {query && (
            <button type="button" className="st-clear" aria-label={t.settings.clearFind} onClick={() => setQuery("")}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17" /></svg>
            </button>
          )}
        </label>
        <nav className="st-secs">
          {SECTIONS.map((x) => (
            <button key={x} className={`st-sec${!q && sec === x ? " on" : ""}${q && !hitSecs.has(x) ? " dim" : ""}`} onClick={() => go(x)}>
              <SecIcon s={x} />{secName(x)}
              {x === "developer" && dev && <i className="st-dot" aria-hidden="true" />}
            </button>
          ))}
        </nav>
      </aside>
      <div className="st-main" ref={main}>
        <AnimatePresence mode="wait" initial={false}>
          <m.div key={view} className="settings" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 0 }} transition={ease}>
            <header className="st-head">
              <h1>{q ? t.settings.findResults(query.trim()) : secName(sec)}</h1>
              {!q && <p>{secDesc(sec, vault)}</p>}
            </header>
            {body}
          </m.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

type RowFn = (p: Omit<RowProps, "flash">) => ReactNode;

function VaultSection({ notify, vault, where, onLock, R }: { notify: Notify; vault: string; where: VaultWhere; onLock: () => void; R: RowFn }) {
  const [pw, setPw] = useState(false);
  return (
    <>
      <Group title={t.settings.grpThisVault}>
        {R({ id: "location", label: vault, hint: t.access.where[where], children:
          <span className="st-where"><WhereIcon where={where} size={18} /></span> })}
      </Group>
      <Group title={t.settings.grpAccess}>
        {R({ id: "password", label: t.pw.change, hint: t.pw.changeHint, children: <button className="pill" onClick={() => setPw(true)}>{t.pw.changeBtn}</button> })}
        {R({ id: "lockNow", label: t.settings.lockNow, hint: t.settings.lockNowHint, children: <button className="pill" onClick={onLock}>{t.settings.lockNowBtn}</button> })}
      </Group>
      <Modal open={pw} onClose={() => setPw(false)} label={t.pw.change}>
        <div className="modal-head"><div className="key">{vault}</div><h2>{t.pw.change}</h2></div>
        <ChangePassword notify={notify} onClose={() => setPw(false)} />
      </Modal>
    </>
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
function SyncSection({ vault, notify, info, setInfo, R }: {
  vault: string; notify: Notify; info: SyncInfo | null | undefined; setInfo: (i: SyncInfo | null) => void; R: RowFn;
}) {
  const [form, setForm] = useState<SyncForm | null>(null);
  const [busy, setBusy] = useState(false);
  if (info === undefined) return null;
  const now = () => {
    setBusy(true);
    api.syncNow().then((r) => {
      notify(syncReportText(r));
      api.syncGet(vault).then(setInfo, () => {});
    }, (e) => notify(errorText(e))).finally(() => setBusy(false));
  };
  const auto = (v: boolean) => info && api.syncSet(vault, { ...info.form, auto: v }).then((i) => { setInfo(i); notify(t.settings.saved); }, (e) => notify(errorText(e)));
  return (
    <>
      <Group title={t.settings.grpServer}>
        {info ? (
          <>
            {R({ id: "syncServer", label: `${info.form.user}@${info.form.host}`, hint: info.form.remoteDir || "~/.datashield", children:
              <button className="pill" onClick={() => setForm({ ...info.form })}>{t.settings.syncOpen}</button> })}
            {R({ id: "syncNow", label: t.sync.last, hint: info.lastSynced ? `${t.sync.synced(shortWhen(info.lastSynced))} · ${stamp(info.lastSynced)}` : t.sync.never, children:
              <button className={`pill solid${busy ? " busy" : ""}`} disabled={busy} onClick={now}>{busy ? t.sync.syncing : t.sync.now}</button> })}
            {R({ id: "syncAuto", label: t.sync.auto, hint: t.sync.autoHint, children: <Switch on={info.form.auto} onChange={auto} /> })}
          </>
        ) : (
          R({ id: "syncServer", label: t.sync.notSet, hint: t.sync.lead(vault), children:
            <button className="pill" onClick={() => setForm({ ...EMPTY_SYNC })}>{t.sync.setUp}</button> })
        )}
      </Group>
      <Modal open={!!form} onClose={() => setForm(null)} label={t.settings.syncTitle} className="st-modal">
        {form && <SyncSheet vault={vault} form={form} setForm={setForm} configured={!!info} notify={notify} setInfo={setInfo} />}
      </Modal>
    </>
  );
}

function SyncSheet({ vault, form, setForm, configured, notify, setInfo }: {
  vault: string; form: SyncForm; setForm: (f: SyncForm | null) => void; configured: boolean; notify: Notify; setInfo: (i: SyncInfo | null) => void;
}) {
  const edit = (k: keyof SyncForm) => (v: string | boolean) => setForm({ ...form, [k]: v });
  const save = () => api.syncSet(vault, form).then((i) => { setInfo(i); setForm(null); notify(t.sync.saved); }, (e) => notify(errorText(e)));
  const remove = () => api.syncRemove(vault).then(() => { setInfo(null); setForm(null); notify(t.sync.removed); }, (e) => notify(errorText(e)));
  const F = (k: "host" | "user" | "remoteDir" | "keyPath", label: string, hint: string, ph: string) => (
    <label className="fld">
      <span>{label}</span>
      <input className="ed-in mono" value={form[k]} placeholder={ph} spellCheck={false} autoComplete="off" autoCapitalize="off" onChange={(e) => edit(k)(e.target.value)} />
      <em className="fld-hint">{hint}</em>
    </label>
  );
  return (
    <form className="st-sheet" onSubmit={(e) => { e.preventDefault(); save(); }}>
      <div className="modal-head"><div className="key">{vault}</div><h2>{t.settings.syncTitle}</h2></div>
      <p className="st-lead">{t.sync.lead(vault)}</p>
      <div className="st-pair2">
        {F("host", t.sync.host, t.sync.hostHint, "vps.example.com")}
        {F("user", t.sync.user, t.sync.userHint, "me")}
      </div>
      {F("remoteDir", t.sync.dir, t.sync.dirHint, "~/.datashield")}
      {F("keyPath", t.sync.key, t.sync.keyHint, "~/.ssh/id_ed25519")}
      <div className="st-row">
        <div className="st-text"><b>{t.sync.auto}</b><span>{t.sync.autoHint}</span></div>
        <div className="st-ctl"><Switch on={form.auto} onChange={edit("auto")} /></div>
      </div>
      <div className="sheet-btns">
        {configured && <button type="button" className="pill danger" onClick={remove}>{t.sync.remove}</button>}
        <span className="st-fill" />
        <button type="button" className="pill" onClick={() => setForm(null)}>{t.editor.cancel}</button>
        <button type="submit" className="pill solid">{t.sync.save}</button>
      </div>
    </form>
  );
}

/** Settings → Browser: pairing (token + port, in a sheet), regenerate, install. */
function BrowserRows({ notify, status, R }: { notify: Notify; status: DevStatus | null; R: RowFn }) {
  const { prefs, replace } = usePrefs();
  const [token, setToken] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [browser, setBrowser] = useState<BrowserInfo | null>(null);
  useEffect(() => {
    api.browserInfo().then(setBrowser, () => {});
  }, []);
  // a shown token goes away by itself after a while, and when the sheet closes
  useEffect(() => {
    if (!token) return;
    const h = setTimeout(() => setToken(null), 30_000);
    return () => clearTimeout(h);
  }, [token]);
  useEffect(() => { if (!open) setToken(null); }, [open]);
  if (!prefs) return null;
  const s = prefs.settings;
  const up = !!status?.agent.listening;
  return (
    <>
      <Group title={t.settings.grpExtension}>
        {R({ id: "pair", label: t.pair.row, hint: s.loginTokenSet ? t.settings.pairReady(s.apiPort, up) + (status?.apiServer === "busy" ? ` · ${t.settings.pairOther}` : "") : t.settings.loginTokenNone, children:
          <button className="pill" disabled={!s.loginTokenSet} onClick={() => setOpen(true)}>{t.settings.pairOpen}</button> })}
        {R({ id: "install", label: t.pair.install, hint: browser?.family === "Safari" ? t.pair.safari : browser?.storeUrl ? t.pair.installStore(browser.family) : t.pair.installLocal, children: (
          <div className="st-btns">
            <span className="st-status" title={browser?.name ?? undefined}>
              {browser && browser.family !== "?" ? browser.family : t.pair.unknownBrowser}
            </span>
            {browser?.storeUrl && browser.family !== "Safari" && <button className="pill" onClick={() => api.openStore().catch((e) => notify(errorText(e)))}>{t.pair.openStore}</button>}
          </div>
        ) })}
      </Group>
      <Modal open={open} onClose={() => setOpen(false)} label={t.pair.row} className="st-modal">
        <div className="modal-head"><div className="key">{t.settings.secBrowser}</div><h2>{t.pair.row}</h2></div>
        <p className="st-lead">{t.pair.hint}</p>
        <div className="pair">
          <span className="pair-k">token</span>
          <div className="pair-line">
            <code className={`st-code grow${token ? "" : " mask"}`}>{token ?? "••••••••••••••••••••••••"}</code>
            <button className="pill" onClick={() => token ? setToken(null) : api.revealLoginToken().then(setToken, (e) => notify(errorText(e)))}>{token ? t.pair.hide : t.pair.show}</button>
            <button className="pill" onClick={() => api.copyToken("login").then(() => notify(t.settings.tokenCopied), (e) => notify(errorText(e)))}>{t.pair.copy}</button>
          </div>
          <span className="pair-k">{t.pair.port}</span>
          <div className="pair-line">
            <code className="st-code">{s.apiPort}</code>
            <span className={`st-status${up ? " ok" : ""}`}>{up ? t.pair.listening : t.pair.notListening}</span>
          </div>
          <span className="pair-note">{t.pair.apiNeeded}</span>
        </div>
        <div className="st-row st-regen">
          <div className="st-text"><b>{t.pair.regenerate}</b><span>{t.pair.regenerateHint}</span></div>
          <div className="st-ctl">
            <button className="pill danger" onClick={() => api.regenerateLoginToken().then((p) => { replace(p); setToken(null); notify(t.settings.regenerated); }, () => notify(t.settings.saveFailed))}>{t.pair.regenerate}</button>
          </div>
        </div>
        <div className="sheet-btns">
          <button className="pill solid" onClick={() => setOpen(false)}>{t.settings.pairDone}</button>
        </div>
      </Modal>
    </>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="st-group">
      <div className="key">{title}</div>
      <div className="grp">{children}</div>
    </section>
  );
}

type RowProps = { id: string; label: string; hint: string; leaks?: boolean; flash?: boolean; children?: ReactNode };

function Row({ id, label, hint, leaks, flash, children }: RowProps) {
  return (
    <div className={`st-row${leaks ? " leaks" : ""}${flash ? " flash" : ""}`} data-row={id}>
      <div className="st-text">
        <b>{label}{leaks && <span className="chip secret">SECRET LEAVES</span>}</b>
        <span>{hint}</span>
      </div>
      {children && <div className="st-ctl">{children}</div>}
    </div>
  );
}

function SecIcon({ s }: { s: Sec }) {
  const d: Record<Sec, ReactNode> = {
    general: <><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1" /></>,
    appearance: <><circle cx="12" cy="12" r="8.5" /><path d="M12 3.5a8.5 8.5 0 0 1 0 17z" fill="currentColor" stroke="none" /></>,
    vault: <><rect x="4" y="4.5" width="16" height="15" rx="2.5" /><circle cx="12" cy="12" r="3.2" /><path d="M12 8.8V7M12 17v-1.8" /></>,
    import: <><path d="M12 3.5v10M8 9.5l4 4 4-4" /><path d="M4.5 14.5v3a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3" /></>,
    search: <><circle cx="11" cy="11" r="6.5" /><path d="m20 20-4.2-4.2M8.5 11h5M11 8.5v5" /></>,
    sync: <><path d="M19.5 9A7.5 7.5 0 0 0 6 6.6L4.5 8M4.5 15A7.5 7.5 0 0 0 18 17.4l1.5-1.4" /><path d="M4.5 4v4h4M19.5 20v-4h-4" /></>,
    browser: <><rect x="3.5" y="4.5" width="17" height="15" rx="2.5" /><path d="M3.5 9h17M7 6.8h.01M9.5 6.8h.01" /></>,
    developer: <path d="M8.5 7.5 4 12l4.5 4.5M15.5 7.5 20 12l-4.5 4.5M13.4 5.5l-2.8 13" />,
  };
  return <svg className="st-ic" viewBox="0 0 24 24" aria-hidden="true">{d[s]}</svg>;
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
