import { Reveal, useLast } from "./Reveal";
import { useEffect, useRef, useState } from "react";
import { Modal } from "./Modal";
import { WaveBar } from "./WaveBar";
import { api, type RagView } from "../api";
import { usePrefs } from "../prefs";
import { errorText, t } from "../strings";

/** The shared model's status, refreshed on Rust events and while busy. */
export function useRag(): [RagView | null, (v: RagView) => void] {
  const [rag, setRag] = useState<RagView | null>(null);
  useEffect(() => {
    let live = true;
    const pull = () => api.ragStatus().then((r) => live && setRag(r), () => {});
    pull();
    const off = api.onRagChanged(pull);
    return () => {
      live = false;
      off.then((f) => f());
    };
  }, []);
  // a download or an index pass changes the numbers every second or so
  const busy = rag?.state === "downloading" || rag?.state === "indexing";
  useEffect(() => {
    const h = setInterval(() => api.ragStatus().then(setRag, () => {}), busy ? 700 : 4000);
    return () => clearInterval(h);
  }, [busy]);
  return [rag, setRag];
}

const MB = (b: number) => Math.round(b / 1_000_000);

/**
 * What "By meaning" needs before it can answer: the model (download offer,
 * progress, cancel) and the index switch for this scope. Renders nothing
 * when the search can run.
 */
export function RagGate({ rag, setRag, scope, notify }: {
  rag: RagView | null; setRag: (v: RagView) => void; scope: "items" | "memo"; notify: (m: string) => void;
}) {
  const { prefs, setSetting } = usePrefs();
  if (!rag || !prefs) return null;
  const on = scope === "items" ? prefs.settings.ragItems : prefs.settings.ragMemo;
  if (rag.state === "downloading") {
    const pct = rag.downloadBytes === null ? null : Math.min(99, Math.floor((rag.downloadBytes * 100) / rag.expectedBytes));
    return (
      <div className="ragp">
        <b>{t.rag.downloading}</b>
        <div className="ragbar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
          <i className={pct === null ? "indet" : ""} style={pct === null ? undefined : { width: `${pct}%` }} />
        </div>
        <div className="ragrow">
          <span className="ragmeta">{rag.downloadBytes === null ? t.rag.starting : t.rag.progress(MB(rag.downloadBytes), MB(rag.expectedBytes))}</span>
          <button className="pill" onClick={() => api.ragCancel().then(setRag, (e) => notify(errorText(e)))}>{t.rag.cancel}</button>
        </div>
      </div>
    );
  }
  if (!rag.present) {
    const failed = rag.state === "failed";
    return (
      <div className="ragp">
        <b>{failed ? t.rag.failed : t.rag.panelTitle}</b>
        <span>{t.rag.panelLead(MB(rag.expectedBytes))}</span>
        {failed && rag.error && <code className="ragerr">{rag.error}</code>}
        <div className="ragrow">
          <span />
          <button className="pill solid" onClick={async () => {
            // downloading IS the opt-in: switch this scope's index on with it
            if (!on) await setSetting(scope === "items" ? "rag_items" : "rag_memo", true).catch(() => {});
            api.ragDownload().then(setRag, (e) => notify(errorText(e)));
          }}>{failed ? t.rag.retry : t.rag.download}</button>
        </div>
      </div>
    );
  }
  if (!on) {
    return (
      <div className="ragp">
        <span>{scope === "items" ? t.rag.needIndex : t.rag.needMemoIndex}</span>
        <div className="ragrow">
          <span />
          <button className="pill solid" onClick={() => setSetting(scope === "items" ? "rag_items" : "rag_memo", true)
            .then(() => api.ragReindex(), () => notify(t.settings.saveFailed))}>{t.rag.enableNow}</button>
        </div>
      </div>
    );
  }
  return null;
}

/** The quiet sidebar line (developer mode adds the index counts). */
export function RagStatusLine({ rag }: { rag: RagView | null }) {
  const { prefs, dev } = usePrefs();
  const wanted = !!prefs && (prefs.settings.ragItems || prefs.settings.ragMemo);
  const visible = !!rag && !!prefs && (wanted || rag.state === "downloading") && !(!rag.present && rag.state === "absent");
  const last = useLast(visible ? rag : null);
  return (
    <div className="ragwrap">
      <Reveal show={visible}>{last && <RagLine rag={last} dev={dev} />}</Reveal>
    </div>
  );
}

function RagLine({ rag, dev }: { rag: RagView; dev: boolean }) {
  const text =
    rag.state === "downloading" ? t.rag.statusDownloading(rag.downloadBytes ? Math.min(99, Math.floor((rag.downloadBytes * 100) / rag.expectedBytes)) : 0)
    : rag.state === "indexing" ? t.rag.statusIndexing
    : rag.state === "failed" ? t.rag.statusFailed
    : t.rag.statusReady;
  return (
    <div className={`ragline ${rag.state}`} title={rag.error ?? undefined}>
      <i />
      <span>{text}</span>
      <Reveal show={dev && rag.present} className="ragcode"><code>{t.rag.counts(rag.itemsIndexed, rag.itemsTotal, rag.memoIndexed, rag.memoTotal)}</code></Reveal>
    </div>
  );
}

/* ------------------------------------------------------------------ */

/**
 * The "By meaning" switch beside the search field. Green when the model is
 * here, grey when it is not: a click then opens the offer to download it.
 * While the model downloads the pill itself is the progress bar, filled with
 * the pixel wave; once the model is in, the pill comes back, green.
 */
export function MeaningToggle({ on, setOn, rag, setRag, notify }: {
  on: boolean; setOn: (v: boolean) => void; rag: RagView | null; setRag: (v: RagView) => void; notify: (m: string) => void;
}) {
  const { prefs, setSetting } = usePrefs();
  const [asking, setAsking] = useState(false);
  const present = !!rag?.present;
  const downloading = rag?.state === "downloading";
  const indexed = !!prefs?.settings.ragItems;

  // the pill was a bar: once the model is in, that is the moment to switch on
  const was = useRef(downloading);
  useEffect(() => {
    if (was.current && !downloading && present) setOn(true);
    was.current = downloading;
  }, [downloading, present, setOn]);

  async function start() {
    setAsking(false);
    if (!indexed) await setSetting("rag_items", true).catch(() => {});
    api.ragDownload().then(setRag, (e) => notify(errorText(e)));
  }

  function click() {
    if (downloading) return;
    if (!present) return setAsking(true);
    if (!indexed) setSetting("rag_items", true).then(() => api.ragReindex(), () => notify(t.settings.saveFailed));
    setOn(!on);
  }

  const pct = downloading ? (rag!.downloadBytes === null ? null : Math.min(99, Math.floor((rag!.downloadBytes * 100) / rag!.expectedBytes))) : null;
  const failed = rag?.state === "failed";
  return (
    <>
      <button type="button" className={`toggle${on && present ? " on" : ""}${present ? " ready" : " dim"}${downloading ? " dl" : ""}`}
        onClick={click} aria-pressed={on && present} title={downloading ? t.rag.statusDownloading(pct ?? 0) : undefined}>
        {downloading ? <WaveBar pct={pct} /> : <>{t.list.byMeaning}<span className="sw" /></>}
      </button>
      <Modal open={asking} onClose={() => setAsking(false)} label={t.rag.panelTitle} className="rag-modal">
        <div className="modal-head"><h2>{failed ? t.rag.failed : t.rag.panelTitle}</h2></div>
        <p className="rag-lead">{t.rag.panelLead(MB(rag?.expectedBytes ?? 490_000_000))}</p>
        {failed && rag?.error && <code className="ragerr">{rag.error}</code>}
        <div className="modal-actions">
          <button type="button" className="pill" onClick={() => setAsking(false)}>{t.rag.cancel}</button>
          <button type="button" className="pill solid" onClick={start}>{failed ? t.rag.retry : t.rag.accept}</button>
        </div>
      </Modal>
    </>
  );
}

