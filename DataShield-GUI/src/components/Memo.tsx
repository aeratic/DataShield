import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Hit, type MemoMessage, type PickedImage, type RagView } from "../api";
import { usePrefs } from "../prefs";
import { bytes, errorText, stamp, t } from "../strings";
import { RagGate } from "./Semantic";
import { Reveal, useLast } from "./Reveal";
import { IconSearch } from "./Icons";

type Notify = (m: string) => void;

const dayKey = (iso: string) => {
  const d = new Date(iso);
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
};
function dayLabel(iso: string): string {
  const d = new Date(iso);
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(new Date()) - start(d)) / 86_400_000);
  if (days <= 0) return t.memo.today;
  if (days === 1) return t.memo.yesterday;
  return new Intl.DateTimeFormat(t.locale, { weekday: "long", day: "numeric", month: "long" }).format(d);
}
const hhmm = (iso: string) => new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" }).format(new Date(iso));

/** The Memorandum: a thread of notes to yourself, stored in the vault. */
export function MemoPane({ notify, rag, setRag }: { notify: Notify; rag: RagView | null; setRag: (v: RagView) => void }) {
  const { dev, prefs } = usePrefs();
  const [msgs, setMsgs] = useState<MemoMessage[] | null>(null);
  const [text, setText] = useState("");
  const [pic, setPic] = useState<PickedImage | null>(null);
  const shownPic = useLast(pic);
  const [caption, setCaption] = useState("");
  const [sending, setSending] = useState(false);
  const [query, setQuery] = useState("");
  const [byMeaning, setByMeaning] = useState(false);
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [flash, setFlash] = useState<string | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const load = () => api.memoThread().then(setMsgs, (e) => notify(errorText(e)));
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // new messages pin the view to the bottom (unless a search jump is
  // showing); pictures decoding later grow the thread, so watch its size too
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    if (stick.current) el.scrollTop = el.scrollHeight;
    const inner = el.firstElementChild ?? el;
    const ro = new ResizeObserver(() => {
      if (stick.current) el.scrollTop = el.scrollHeight;
    });
    ro.observe(inner);
    return () => ro.disconnect();
  }, [msgs]);

  const ready = !!rag?.present && !!prefs?.settings.ragMemo;
  const semantic = byMeaning && ready;
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setHits(null);
      return;
    }
    if (byMeaning && !ready) {
      setHits(null);
      return;
    }
    let live = true;
    setSearching(true);
    const h = setTimeout(() => {
      (semantic ? api.semanticSearch(q, "memo") : api.memoSearch(q)).then(
        (r) => live && setHits(r),
        (e) => live && (notify(errorText(e)), setHits([])),
      ).finally(() => live && setSearching(false));
    }, semantic ? 380 : 120);
    return () => {
      live = false;
      clearTimeout(h);
    };
  }, [query, byMeaning, semantic, ready, notify]);

  const send = async () => {
    if (sending || (!text.trim() && !pic)) return;
    setSending(true);
    try {
      await api.memoSend(text, pic?.token ?? null, pic ? caption : null);
      setText("");
      setPic(null);
      setCaption("");
      stick.current = true;
      await load();
    } catch (e) {
      notify(errorText(e));
    } finally {
      setSending(false);
    }
  };

  const jump = (id: string) => {
    setQuery("");
    setHits(null);
    stick.current = false;
    setFlash(id);
    requestAnimationFrame(() => document.getElementById(`memo-${id}`)?.scrollIntoView({ block: "center", behavior: "smooth" }));
    setTimeout(() => setFlash(null), 1800);
  };

  const groups = useMemo(() => {
    const out: { key: string; label: string; items: MemoMessage[] }[] = [];
    for (const m of msgs ?? []) {
      const k = dayKey(m.ts);
      if (out[out.length - 1]?.key !== k) out.push({ key: k, label: dayLabel(m.ts), items: [] });
      out[out.length - 1].items.push(m);
    }
    return out;
  }, [msgs]);

  const byId = useMemo(() => new Map((msgs ?? []).map((m) => [m.id, m])), [msgs]);

  return (
    <div className="memo-pane">
      <div className="memo-head">
        <div>
          <h1>{t.memo.title}</h1>
          <p>{t.memo.lead}</p>
        </div>
        <label className="search memo-search">
          <IconSearch />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t.memo.search} spellCheck={false} autoComplete="off" />
          <button type="button" className={`toggle${byMeaning ? " on" : ""}`} onClick={() => setByMeaning((b) => !b)} aria-pressed={byMeaning}>
            {t.list.byMeaning}<span className="sw" />
          </button>
        </label>
      </div>

      <Reveal show={byMeaning} className="memo-gate"><RagGate rag={rag} setRag={setRag} scope="memo" notify={notify} /></Reveal>

      {hits !== null || (query.trim() && searching) ? (
        <div className="memo-hits">
          <div className="gk">{searching ? t.rag.searching : hits && hits.length ? t.memo.results(hits.length) : semantic ? t.rag.noHits : t.memo.noResults}</div>
          {(hits ?? []).map((h) => {
            const m = byId.get(h.id);
            return (
              <button key={h.id} className="r hit" onClick={() => jump(h.id)}>
                <div className="t">
                  <b className="snip">{h.snippet || (m?.image ? t.memo.imageNote : "")}</b>
                  <span className="sub">{m ? `${dayLabel(m.ts)} · ${hhmm(m.ts)}` : ""}</span>
                </div>
                {dev && h.score !== null && <span className="rmeta">{t.rag.score} {h.score.toFixed(3)}</span>}
              </button>
            );
          })}
          <button className="aback memo-back" onClick={() => setQuery("")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
            {t.memo.closeSearch}
          </button>
        </div>
      ) : (
        <div className="thread" ref={scroller} onWheel={() => {
          // only the user's own scrolling unpins the view from the bottom
          const el = scroller.current;
          if (el) requestAnimationFrame(() => { stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40; });
        }}>
          <div className="thread-in">
          {msgs && msgs.length === 0 && <div className="list-empty">{t.memo.empty}</div>}
          {groups.map((g) => (
            <div key={g.key} className="day">
              <div className="dsep"><span>{g.label}</span></div>
              {g.items.map((m) => (
                <Bubble key={m.id} m={m} flash={flash === m.id} dev={dev} notify={notify}
                  onDeleted={() => { stick.current = false; load(); }} />
              ))}
            </div>
          ))}
          </div>
        </div>
      )}

      <div className="composer">
        <Reveal show={!!pic}>{shownPic && (
          <div className="attach">
            {shownPic.preview && <img src={shownPic.preview} alt="" />}
            <div className="attach-t">
              <span className="ragmeta">{t.memo.pictureOf(shownPic.mime, bytes(shownPic.bytes))}</span>
              <input value={caption} onChange={(e) => setCaption(e.target.value)} placeholder={t.memo.caption} spellCheck={false} />
            </div>
            <button className="ibtn" title={t.memo.removeAttach} aria-label={t.memo.removeAttach} onClick={() => { setPic(null); setCaption(""); }}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
            </button>
          </div>
        )}</Reveal>
        <div className="cbox">
          <button className="ibtn" title={t.memo.attach} aria-label={t.memo.attach} onClick={() => api.pickImage().then((p) => p && setPic(p), (e) => notify(errorText(e)))}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="3" y="5" width="18" height="14" rx="3" /><circle cx="9" cy="10" r="1.6" /><path d="m21 16-5-5-8 8" /></svg>
          </button>
          <textarea value={text} rows={1} placeholder={t.memo.placeholder} spellCheck={false}
            onChange={(e) => {
              setText(e.target.value);
              const el = e.target;
              el.style.height = "auto";
              el.style.height = `${Math.min(el.scrollHeight, 160)}px`;
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                send();
              }
            }} />
          <button className="pill solid csend" disabled={sending || (!text.trim() && !pic)} onClick={send}>{t.memo.send}</button>
        </div>
      </div>
    </div>
  );
}

function Bubble({ m, flash, dev, notify, onDeleted }: { m: MemoMessage; flash: boolean; dev: boolean; notify: Notify; onDeleted: () => void }) {
  const [asking, setAsking] = useState(false);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const h = setTimeout(() => setCopied(false), 1600);
    return () => clearTimeout(h);
  }, [copied]);
  return (
    <div id={`memo-${m.id}`} className={`bub${flash ? " flash" : ""}${asking ? " asking" : ""}`}>
      <div className="bbody">
        {m.image && <MemoPicture id={m.id} mime={m.image.mime} size={m.image.bytes} />}
        {m.image?.caption && <div className="bcap">{m.image.caption}</div>}
        {m.text && <div className="btext">{m.text}</div>}
        <div className="btime">
          {hhmm(m.ts)}
          {dev && <code>{m.id.slice(0, 8)} · {stamp(m.ts)} · {m.indexed ? "vec" : "no vec"}</code>}
        </div>
      </div>
      <div className="bact">
        {asking ? (
          <>
            <span>{t.memo.deleteAsk}</span>
            <button className="pill" onClick={() => setAsking(false)}>{t.editor.cancel}</button>
            <button className="pill danger" onClick={() => api.memoDelete(m.id).then(() => { notify(t.memo.deleted); onDeleted(); }, (e) => notify(errorText(e)))}>{t.memo.delete}</button>
          </>
        ) : (
          <>
            <button className={`pill${copied ? " done" : ""}`} onClick={() => api.memoCopy(m.id, t.memo.imageNote).then(() => { setCopied(true); notify(t.detail.copiedToast); }, (e) => notify(errorText(e)))}>
              {copied ? t.detail.copied : t.memo.copy}
            </button>
            <button className="pill" onClick={() => setAsking(true)}>{t.memo.delete}</button>
          </>
        )}
      </div>
    </div>
  );
}

function MemoPicture({ id, mime, size }: { id: string; mime: string; size: number }) {
  const [src, setSrc] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    // decoded only when the bubble comes on screen
    const el = ref.current;
    if (!el) return;
    let live = true;
    const io = new IntersectionObserver((es) => {
      if (es.some((e) => e.isIntersecting)) {
        io.disconnect();
        api.memoImage(id).then((s) => live && setSrc(s), () => {});
      }
    });
    io.observe(el);
    return () => {
      live = false;
      io.disconnect();
    };
  }, [id]);
  return (
    <>
      <button ref={ref} className="pic bpic" title={t.detail.pictureOpen} onClick={() => src && setOpen(true)}>
        {src ? <img src={src} alt={t.detail.picture} draggable={false} /> : <span className="bpic-ph">{t.memo.pictureOf(mime, bytes(size))}</span>}
      </button>
      {open && src && createPortal(
        <div className="lightbox" role="dialog" aria-label={t.detail.picture} title={t.detail.pictureClose} onClick={() => setOpen(false)}>
          <img src={src} alt={t.detail.picture} draggable={false} onClick={(e) => e.stopPropagation()} />
        </div>,
        document.body,
      )}
    </>
  );
}
