import { useEffect, useState, type ReactNode } from "react";
import { AnimatePresence } from "motion/react";
import * as m from "motion/react-m";
import { api, type ImportPicked, type ImportPreview, type ImportReport } from "../api";
import { ease } from "../motion";
import { categoryName, errorText, t } from "../strings";
import { Modal } from "./Modal";
import { TechPanel } from "./ModeToggle";
import { WaveBar } from "./WaveBar";

// Settings › Import from: a grid of the apps DataShield reads exports of;
// a card opens a sheet that walks through export → pick → preview → import.

type Notify = (msg: string) => void;

/** `art`: "color" a full-colour mark, "mono" a one-colour mark drawn in the
 *  text colour (it follows the theme), null a monogram tile (no clean logo). */
type Product = { id: string; name: string; formats: string; art: "color" | "mono" | null };

export const PRODUCTS: Product[] = [
  { id: "1password", name: "1Password", formats: "1PUX · CSV", art: "mono" },
  { id: "bitwarden", name: "Bitwarden", formats: "JSON · CSV", art: "color" },
  { id: "lastpass", name: "LastPass", formats: "CSV", art: "mono" },
  { id: "dashlane", name: "Dashlane", formats: "ZIP · CSV", art: "mono" },
  { id: "keepass", name: "KeePass", formats: "KDBX · XML · CSV", art: "color" },
  { id: "chrome", name: "Chrome", formats: "CSV", art: "mono" },
  { id: "apple", name: "Apple Passwords", formats: "CSV", art: "mono" },
  { id: "firefox", name: "Firefox", formats: "CSV", art: "color" },
  { id: "nordpass", name: "NordPass", formats: "CSV", art: null },
  { id: "protonpass", name: "Proton Pass", formats: "JSON · CSV", art: null },
  { id: "keeper", name: "Keeper", formats: "JSON · CSV", art: "mono" },
  { id: "enpass", name: "Enpass", formats: "JSON · CSV", art: "mono" },
  { id: "roboform", name: "RoboForm", formats: "CSV", art: null },
];

const productName = (id: string | null) => PRODUCTS.find((p) => p.id === id)?.name ?? id ?? "";

function Logo({ p, size = 40 }: { p: Product; size?: number }) {
  const src = `/brands/${p.id}.svg`;
  const style = { width: size, height: size };
  if (p.art === "color") return <span className="imp-logo" style={style}><img src={src} alt="" draggable={false} /></span>;
  if (p.art === "mono") return <span className="imp-logo" style={style}><i style={{ maskImage: `url(${src})`, WebkitMaskImage: `url(${src})` }} /></span>;
  const letters = p.name.split(" ").map((w) => w[0]).join("").slice(0, 2);
  return <span className="imp-logo mono-tile" style={style} aria-hidden="true">{letters}</span>;
}

export function ImportSection({ notify, vault, group }: { notify: Notify; vault: string; group: (title: string, body: ReactNode) => ReactNode }) {
  const [open, setOpen] = useState<Product | null>(null);
  return (
    <>
      {group(t.imp.grpSources, (
        <div className="imp-grid">
          {PRODUCTS.map((p) => (
            <button key={p.id} type="button" className="imp-card" onClick={() => setOpen(p)}>
              <Logo p={p} />
              <span className="imp-name">{p.name}</span>
              <span className="imp-fmt">{p.formats}</span>
            </button>
          ))}
        </div>
      ))}
      <p className="imp-how">{t.imp.how}</p>
      <Modal open={!!open} onClose={() => setOpen(null)} label={open ? t.imp.title(open.name) : ""} className="imp-modal">
        {open && <ImportSheet key={open.id} product={open} vault={vault} notify={notify} onClose={() => setOpen(null)} />}
      </Modal>
    </>
  );
}

type Stage = "start" | "picked" | "preview" | "writing" | "done";

function ImportSheet({ product, vault, notify, onClose }: { product: Product; vault: string; notify: Notify; onClose: () => void }) {
  const [stage, setStage] = useState<Stage>("start");
  const [picked, setPicked] = useState<ImportPicked | null>(null);
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [skip, setSkip] = useState(true);
  const [progress, setProgress] = useState<[number, number] | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);

  useEffect(() => {
    const off = api.onImportProgress((done, total) => setProgress([done, total]));
    return () => { off.then((f) => f()); };
  }, []);
  // the typed database password goes away with the sheet
  useEffect(() => () => setPassword(""), []);

  const inspect = (pw: string | null) => {
    setBusy(true);
    setError(null);
    api.importInspect(pw).then((p) => { setPreview(p); setStage("preview"); }, (e) => setError(errorText(e))).finally(() => setBusy(false));
  };

  const choose = () => {
    setError(null);
    api.importPick(product.id).then((p) => {
      if (!p) return;
      setPicked(p);
      setPreview(null);
      setPassword("");
      if (!p.source) { setError(errorText("import_unrecognised")); setStage("picked"); return; }
      setStage("picked");
      if (!p.needsPassword) inspect(null);
    }, (e) => setError(errorText(e)));
  };

  const go = () => {
    if (!preview) return;
    setStage("writing");
    setProgress([0, preview.total]);
    api.importApply(picked?.needsPassword ? password : null, skip).then((r) => {
      setPassword("");
      setReport(r);
      setStage("done");
      notify(t.imp.toast(r.imported));
    }, (e) => { setError(errorText(e)); setStage("preview"); });
  };

  const n = preview ? preview.total - (skip ? preview.duplicates : 0) : 0;
  const pct = progress && progress[1] > 0 ? (progress[0] / progress[1]) * 100 : null;
  const other = picked?.product && picked.product !== product.id ? picked.product : null;

  return (
    <div className="imp-sheet">
      <div className="imp-head">
        <Logo p={product} size={44} />
        <div className="modal-head"><div className="key">{vault}</div><h2>{t.imp.title(product.name)}</h2></div>
      </div>

      <AnimatePresence mode="wait" initial={false}>
        {stage === "done" && report ? (
          <m.div key="done" className="imp-body" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={ease}>
            <div className="imp-report">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg>
              <div>
                <b>{t.imp.imported(report.imported)}</b>
                <span>{[t.imp.skipped(report.skipped), report.categoriesCreated ? t.imp.cats(report.categoriesCreated) : null].filter(Boolean).join(" · ")}</span>
              </div>
            </div>
            <p className="st-lead">{t.imp.doneLead}</p>
            <div className="sheet-btns"><button type="button" className="pill solid" onClick={onClose}>{t.imp.done}</button></div>
          </m.div>
        ) : (
          <m.div key="flow" className="imp-body" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={ease}>
            <p className="st-lead">{t.imp.steps[product.id]}</p>

            <div className="imp-file">
              {picked ? (
                <>
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10A.5.5 0 0 1 7 20z" /><path d="M14 3.5V8h4" /></svg>
                  <span className="imp-fname" title={picked.name}>{picked.name}</span>
                  {picked.format && <span className="chip imp-chip">{picked.format}</span>}
                </>
              ) : <span className="imp-fname dim">{product.formats}</span>}
              <span className="st-fill" />
              <button type="button" className="pill" disabled={busy || stage === "writing"} onClick={choose}>{picked ? t.imp.another : t.imp.choose}</button>
            </div>

            {other && <p className="imp-note">{t.imp.otherProduct(productName(other))}</p>}

            {picked?.needsPassword && stage !== "preview" && stage !== "writing" && (
              <form className="imp-pw" onSubmit={(e) => { e.preventDefault(); if (password) inspect(password); }}>
                <label className="fld">
                  <span>{t.imp.password(productName(picked.product))}</span>
                  <input className="ed-in" type="password" value={password} autoFocus autoComplete="off" onChange={(e) => setPassword(e.target.value)} />
                </label>
                <button type="submit" className="pill solid" disabled={!password || busy}>{busy ? t.imp.reading : t.imp.read}</button>
              </form>
            )}

            {busy && !picked?.needsPassword && <div className="imp-wave thin" title={t.imp.reading}><WaveBar pct={null} /></div>}
            {error && <p className="imp-err" role="alert">{error}</p>}

            {preview && (stage === "preview" || stage === "writing") && (
              <m.div className="imp-preview" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
                <div className="key">{t.imp.willImport(preview.total)}</div>
                <ul className="imp-counts">
                  {preview.counts.map((c) => (
                    <li key={c.id}>
                      <span>{categoryName(c.id, c.name)}{c.new && <em className="chip imp-new">{t.imp.newCategory}</em>}</span>
                      <b>{c.count}</b>
                    </li>
                  ))}
                </ul>
                {preview.duplicates > 0 && (
                  <div className="st-row imp-dupes">
                    <div className="st-text"><b>{t.imp.dupes(preview.duplicates)}</b><span>{t.imp.dupesHint}</span></div>
                    <div className="st-ctl imp-skip">
                      <span>{t.imp.skipDupes}</span>
                      <button type="button" role="switch" aria-checked={skip} aria-label={t.imp.skipDupes} disabled={stage === "writing"} className={`st-switch${skip ? " on" : ""}`} onClick={() => setSkip(!skip)}><span /></button>
                    </div>
                  </div>
                )}
                {(preview.warnings.length > 0 || preview.skipped > 0) && (
                  <ul className="imp-warn">
                    {preview.skipped > 0 && <li>{t.imp.leftOut(preview.skipped)}</li>}
                    {preview.warnings.map((w) => <li key={w}>{w}</li>)}
                  </ul>
                )}
                <TechPanel rows={[
                  ["source", preview.source],
                  ["format", preview.format],
                  ["file", picked?.name ?? ""],
                  ["items", String(preview.total)],
                  ["duplicates", String(preview.duplicates)],
                  ["skipped", String(preview.skipped)],
                  ["warnings", String(preview.warnings.length)],
                ]} />
              </m.div>
            )}

            <div className="sheet-btns">
              <button type="button" className="pill" disabled={stage === "writing"} onClick={onClose}>{t.imp.cancel}</button>
              {stage === "writing" ? (
                <div className="imp-wave" role="progressbar" aria-valuemin={0} aria-valuemax={progress?.[1] ?? 0} aria-valuenow={progress?.[0] ?? 0}
                  aria-label={progress ? t.imp.writing(progress[0], progress[1]) : t.imp.reading} title={progress ? t.imp.writing(progress[0], progress[1]) : undefined}>
                  <WaveBar pct={pct} />
                </div>
              ) : preview && stage === "preview" ? (
                <button type="button" className="pill solid" disabled={n === 0} onClick={go}>{t.imp.go(n)}</button>
              ) : null}
            </div>
          </m.div>
        )}
      </AnimatePresence>
    </div>
  );
}
