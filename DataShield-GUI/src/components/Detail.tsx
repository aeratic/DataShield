import { useEffect, useState, type CSSProperties, type MutableRefObject } from "react";
import * as m from "motion/react-m";
import { createPortal } from "react-dom";
import { api, type CategoryInfo, type FieldView, type ItemDetail } from "../api";
import { Editor } from "./Editor";
import { categoryChip, errorText, fieldLabel, longDate, stamp, t } from "../strings";
import { usePrefs } from "../prefs";
import { TechPanel } from "./ModeToggle";
import { Reveal } from "./Reveal";
import { IconEdit, IconStar, IconStarFilled } from "./Icons";
import { ease } from "../motion";
import { Tile } from "./Tile";

// detail fields rise in one after another, 20 ms apart (see .f in app.css)
const nth = (i: number) => ({ ["--i" as string]: i }) as CSSProperties;

type Notify = (msg: string) => void;

// Revealed values live only in this component's state; it is keyed by item,
// so switching item or locking unmounts it and the values are gone.
export function Detail({ itemId, notify, cats, onChanged, onDirty, saveRef, favorite, onToggleFavorite }: {
  itemId: string; notify: Notify; cats: CategoryInfo[];
  /** the list's flag (the one source of truth) and its toggle */
  favorite: boolean;
  onToggleFavorite: () => void;
  /** after a save (the item id) or a delete (null) */
  onChanged: (id: string | null) => void;
  onDirty: (dirty: boolean) => void;
  saveRef: MutableRefObject<(() => Promise<boolean>) | null>;
}) {
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [editing, setEditing] = useState(false);
  const [rev, setRev] = useState(0);
  const [revealed, setRevealed] = useState<Record<number, string>>({});
  const { dev, prefs } = usePrefs();
  const [model, setModel] = useState<boolean | null>(null);

  useEffect(() => {
    if (!dev) return;
    let live = true;
    api.devStatus().then((s) => live && setModel(s.modelPresent), () => {});
    return () => {
      live = false;
    };
  }, [dev]);

  useEffect(() => {
    let live = true;
    api.detail(itemId).then((d) => live && setItem(d), (e) => notify(errorText(e)));
    return () => {
      live = false;
    };
  }, [itemId, notify, rev]);

  if (!item) return null;

  if (editing) {
    return (
      <Editor item={{ ...item, favorite }} category={item.category} cats={cats} notify={notify} onDirty={onDirty} saveRef={saveRef}
        onCancel={() => setEditing(false)}
        onDone={(id) => {
          setEditing(false);
          setRevealed({});
          if (id) setRev((r) => r + 1);
          onChanged(id);
        }} />
    );
  }

  const by = (role: FieldView["role"]) => item.fields.filter((f) => f.role === role);
  const main = [...by("username"), ...by("password"), ...by("totp")];
  const sites = by("website");
  const notes = by("notes");
  const others = by("other");

  async function toggle(f: FieldView) {
    if (revealed[f.index] !== undefined) {
      setRevealed(({ [f.index]: _gone, ...rest }) => rest);
      return;
    }
    try {
      const v = await api.reveal(item!.id, f.index);
      setRevealed((r) => ({ ...r, [f.index]: v }));
    } catch (e) {
      notify(errorText(e));
    }
  }

  let k = 0;
  const row = (f: FieldView, solidCopy = false) =>
    f.role === "totp" && f.totpValid ? (
      <TotpRow key={f.index} i={k++} itemId={item.id} field={f} notify={notify} />
    ) : (
      <FieldRow key={f.index} i={k++} itemId={item.id} field={f} revealed={revealed[f.index]} onToggle={() => toggle(f)} solidCopy={solidCopy} notify={notify} />
    );

  return (
    <div className="card">
      <m.div className="head" key={item.id} initial={{ opacity: 0, x: -10 }} animate={{ opacity: 1, x: 0 }} transition={ease}>
        <Tile label={item.label} itemId={item.id} site={item.fields.find((f) => f.role === "website")?.value} radius={14} />
        <div style={{ minWidth: 0 }}>
          <h1>{item.label}</h1>
          <div className="meta">
            <span className="chip">{categoryChip(item.category)}</span>
            {favorite && (
              <>
                <span className="star"><IconStarFilled /></span>
                {t.detail.favorite}
              </>
            )}
          </div>
        </div>
        <button className={`dstar${favorite ? " on" : ""}`} aria-pressed={favorite} title={favorite ? t.list.unstar : t.list.star} aria-label={favorite ? t.list.unstar : t.list.star} onClick={onToggleFavorite}>
          {favorite ? <IconStarFilled /> : <IconStar />}
        </button>
        <button className="ghost-btn" onClick={() => setEditing(true)}>
          <IconEdit /> {t.detail.edit}
        </button>
      </m.div>

      {main.length > 0 && (
        <div className="sec">
          <div className="grp">{main.map((f) => row(f, f.role === "password"))}</div>
        </div>
      )}

      {sites.length > 0 && (
        <div className="sec">
          <div className="sk key">{t.detail.website}</div>
          <div className="grp">
            {sites.map((f) => (
              <div className="f" key={f.index} style={nth(k++)}>
                <div className="v">
                  <Reveal show={dev}><span className="lab"><FieldTag field={f} solo always /></span></Reveal>
                  <button className="link" onClick={() => api.openWebsite(item.id, f.index).catch((e) => notify(errorText(e)))}>
                    {f.value}
                  </button>
                </div>
                <div className="act">
                  <button className="pill" onClick={() => api.openWebsite(item.id, f.index).catch((e) => notify(errorText(e)))}>
                    {t.detail.open}
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {notes.map((f) => (
        <div className="sec" key={f.index}>
          <div className="sk key">{f.key === "notes" ? t.detail.notes : fieldLabel(f.key, f.label)}{!f.secret && <FieldTag field={f} />}</div>
          <div className="grp">
            {f.secret ? (
              row(f)
            ) : (
              <div className="f" style={nth(k++)}>
                <div className="v"><div className="val notes pre">{f.value}</div></div>
              </div>
            )}
          </div>
        </div>
      ))}

      {others.length > 0 && (
        <div className="sec">
          <div className="sk key">{t.detail.otherFields}</div>
          <div className="grp">{others.map((f) => row(f))}</div>
        </div>
      )}

      {(item.modified || item.created) && (
        <div className="mod">
          <span>{item.modified ? t.detail.lastModified(longDate(item.modified)) : ""}</span>
          <span>{item.created ? t.detail.created(longDate(item.created)) : ""}</span>
        </div>
      )}

      <TechPanel className="dtech" rows={[
        [t.tech.id, item.id],
        [t.tech.created, stamp(item.createdAt)],
        [t.tech.updated, stamp(item.modifiedAt)],
        [t.tech.semantic, !prefs?.settings.ragItems ? t.tech.notIndexed : model === false ? t.tech.noModel : t.tech.indexed],
      ]} />
    </div>
  );
}

/** Developer mode: the field's stored type and the role the app gave it. */
function FieldTag({ field, solo, always }: { field: FieldView; solo?: boolean; always?: boolean }) {
  const { dev } = usePrefs();
  if (!dev && !always) return null;
  return <span className={`ftag${solo ? " solo" : ""}`}>{field.kind}{field.role !== "other" && field.role !== field.kind ? ` · ${field.role}` : ""}{field.secret ? " · secret" : ""}</span>;
}

function useCopy(itemId: string, index: number, notify: Notify) {
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!done) return;
    const h = setTimeout(() => setDone(false), 1600);
    return () => clearTimeout(h);
  }, [done]);
  const copy = () =>
    api.copy(itemId, index).then(
      () => {
        setDone(true);
        notify(t.detail.copiedToast);
      },
      (e) => notify(errorText(e)),
    );
  return [done, copy] as const;
}

function FieldRow({ i, itemId, field, revealed, onToggle, solidCopy, notify }: {
  i: number; itemId: string; field: FieldView; revealed?: string; onToggle: () => void; solidCopy: boolean; notify: Notify;
}) {
  const [done, copy] = useCopy(itemId, field.index, notify);
  const picture = field.kind === "image";
  const mono = ["password", "pin", "card_number"].includes(field.kind) || field.key.includes("key");
  const multiline = field.kind === "note";
  let body;
  if (picture) body = <Picture itemId={itemId} index={field.index} />;
  else if (!field.secret) body = <div className={`val${multiline ? " pre notes" : ""}`}>{field.value}</div>;
  else if (revealed !== undefined) body = <div className={`val${mono ? " mono" : ""}${multiline ? " pre" : ""}`}>{revealed}</div>;
  else body = <div className="dots" aria-label="hidden">••••••••••••</div>;

  return (
    <div className="f" style={nth(i)}>
      <div className="v">
        <span className="lab">{fieldLabel(field.key, field.label)}<FieldTag field={field} /></span>
        {body}
      </div>
      {!picture && (
        <div className="act">
          {field.secret && field.revealable && (
            <button className="pill" onClick={onToggle}>{revealed !== undefined ? t.detail.hide : t.detail.reveal}</button>
          )}
          <button className={`pill${solidCopy ? " solid" : ""}${done ? " done" : ""}`} onClick={copy}>
            {done ? t.detail.copied : t.detail.copy}
          </button>
        </div>
      )}
    </div>
  );
}

// An image field: fetched on demand (never in the item payload), shown as a
// thumbnail; a click opens it large, a click anywhere outside closes it.
function Picture({ itemId, index }: { itemId: string; index: number }) {
  const [src, setSrc] = useState<string | null | undefined>(undefined);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let live = true;
    api.imageField(itemId, index).then((s) => live && setSrc(s), () => live && setSrc(null));
    return () => {
      live = false;
    };
  }, [itemId, index]);
  if (!src) return <div className="val notes">{t.detail.picture}</div>;
  return (
    <>
      <button className="pic" title={t.detail.pictureOpen} onClick={() => setOpen(true)}>
        <img src={src} alt={t.detail.picture} draggable={false} />
      </button>
      {open && createPortal(
        <div className="lightbox" role="dialog" aria-label={t.detail.picture} title={t.detail.pictureClose} onClick={() => setOpen(false)}>
          <img src={src} alt={t.detail.picture} draggable={false} onClick={(e) => e.stopPropagation()} />
        </div>,
        document.body,
      )}
    </>
  );
}

const CIRC = 2 * Math.PI * 15;

function TotpRow({ i, itemId, field, notify }: { i: number; itemId: string; field: FieldView; notify: Notify }) {
  const [now, setNow] = useState<{ code: string; remaining: number } | null>(null);
  const [done, copy] = useCopy(itemId, field.index, notify);

  useEffect(() => {
    let live = true;
    const tick = () => api.totp(itemId, field.index).then((r) => live && setNow(r), () => live && setNow(null));
    tick();
    const h = setInterval(tick, 1000);
    return () => {
      live = false;
      clearInterval(h);
    };
  }, [itemId, field.index]);

  const code = now?.code ?? "------";
  const remaining = now?.remaining ?? 30;
  return (
    <div className="f" style={nth(i)}>
      <div className="v">
        <span className="lab">{field.key === "totp" ? t.detail.oneTimePassword : fieldLabel(field.key, field.label)}<FieldTag field={field} /></span>
        <div className="otp">{code.slice(0, 3)}<em />{code.slice(3)}</div>
      </div>
      <div className="cd">
        <svg className="ring" width="20" height="20" viewBox="0 0 36 36" aria-hidden="true">
          <circle className="track" cx="18" cy="18" r="15" fill="none" strokeWidth="3" />
          <circle className="prog" cx="18" cy="18" r="15" fill="none" strokeWidth="3" strokeLinecap="round"
            strokeDasharray={CIRC} strokeDashoffset={CIRC * (1 - remaining / 30)} transform="rotate(-90 18 18)" />
        </svg>
        <span>{t.detail.seconds(remaining)}</span>
      </div>
      <div className="act">
        <button className={`pill${done ? " done" : ""}`} onClick={copy}>{done ? t.detail.copied : t.detail.copy}</button>
      </div>
    </div>
  );
}
