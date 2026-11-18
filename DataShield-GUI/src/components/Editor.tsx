import { useEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import * as m from "motion/react-m";
import { useDragControls } from "motion/react";
import { api, type CategoryInfo, type Draft, type ItemDetail, type PickedImage } from "../api";
import { bytes, categoryName, errorText, fieldLabel, t } from "../strings";
import { CategoryIcon, IconDice, IconDrag, IconEye, IconImage, IconPlus, IconStar, IconStarFilled, IconX } from "./Icons";
import { Tile } from "./Tile";
import { ease, glide } from "../motion";
import { AutoHeight, Reveal, useLast } from "./Reveal";
import { AnimatePresence } from "motion/react";

// The item editor: the detail pane's rows turn into inputs in place.
//
// Secrets: an existing secret starts as `value: null` ("Unchanged") and is
// sent back as null, so Rust keeps the stored value without it ever crossing
// to the webview. "Show" asks for it explicitly (reveal_field), like the
// detail view does. A generated password exists only in its row's input.

type Row = {
  uid: string;
  orig: number | null;
  key: string | null;
  kind: string;
  /** "" = the app's default name for `key` */
  label: string;
  /** null = keep the stored value */
  value: string | null;
  secret: boolean;
  image: PickedImage | null;
  shown: boolean;
};

const KINDS = ["text", "password", "username", "email", "url", "note", "totp", "pin", "phone", "number", "date", "expiry", "card_number", "image"];
const SECRET_KINDS = ["password", "pin", "totp", "card_number", "image"];
let uidSeq = 0;
const uid = () => `r${++uidSeq}`;

function rowsOf(item: ItemDetail | null, cat: CategoryInfo | undefined): Row[] {
  if (item) {
    return item.fields.map((f) => ({
      uid: uid(), orig: f.index, key: f.key, kind: f.kind, label: f.label ?? "",
      value: f.secret || f.kind === "image" ? null : f.value ?? "", secret: f.secret, image: null, shown: false,
    }));
  }
  return (cat?.template ?? [{ key: "notes", kind: "note", label: null, secret: false }]).map((tf) => ({
    uid: uid(), orig: null, key: tf.key, kind: tf.kind, label: tf.label ?? "", value: "", secret: tf.secret, image: null, shown: false,
  }));
}

const snapshot = (label: string, category: string, favorite: boolean, rows: Row[]) =>
  JSON.stringify([label, category, favorite, rows.map((r) => [r.orig, r.kind, r.label, r.value, r.image?.token ?? null])]);

export type EditorProps = {
  item: ItemDetail | null;
  category: string;
  cats: CategoryInfo[];
  notify: (m: string) => void;
  /** after a save (id) or a delete (null) */
  onDone: (id: string | null) => void;
  onCancel: () => void;
  onDirty: (dirty: boolean) => void;
  /** lets the unsaved-changes bar save from outside; resolves true on success */
  saveRef: MutableRefObject<(() => Promise<boolean>) | null>;
  onChangeCategory?: () => void;
};

export function Editor({ item, category: initialCat, cats, notify, onDone, onCancel, onDirty, saveRef, onChangeCategory }: EditorProps) {
  const [label, setLabel] = useState(item?.label ?? "");
  const [category, setCategory] = useState(item?.category ?? initialCat);
  const [favorite, setFavorite] = useState(item?.favorite ?? false);
  const [rows, setRows] = useState<Row[]>(() => rowsOf(item, cats.find((c) => c.id === initialCat)));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const lastError = useLast(error);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const initial = useRef(snapshot(label, category, favorite, rows));
  const dirty = snapshot(label, category, favorite, rows) !== initial.current;
  const nameRef = useRef<HTMLInputElement>(null);

  useEffect(() => onDirty(dirty), [dirty, onDirty]);
  useEffect(() => () => onDirty(false), [onDirty]);
  useEffect(() => {
    if (!item) nameRef.current?.focus();
  }, [item]);

  const patch = (u: string, p: Partial<Row>) => setRows((rs) => rs.map((r) => (r.uid === u ? { ...r, ...p } : r)));

  async function save(): Promise<boolean> {
    if (busy) return false;
    if (!label.trim()) {
      setError(errorText("no_label"));
      nameRef.current?.focus();
      return false;
    }
    const draft: Draft = {
      id: item?.id ?? null, category, label, favorite,
      fields: rows.map((r) => ({
        orig: r.orig, key: r.key, kind: r.kind, label: r.label.trim() || null,
        value: r.image ? null : r.value, image: r.image?.token ?? null,
      })),
    };
    setBusy(true);
    setError(null);
    try {
      const id = await api.saveItem(draft);
      notify(t.editor.saved(label.trim()));
      initial.current = snapshot(label, category, favorite, rows);
      onDone(id);
      return true;
    } catch (e) {
      setError(errorText(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  saveRef.current = save;

  async function remove() {
    if (!item) return;
    try {
      await api.deleteItem(item.id);
      notify(t.editor.deleted(item.label));
      onDone(null);
    } catch (e) {
      setError(errorText(e));
    }
  }

  const builtins = cats.filter((c) => !c.custom);
  const customs = cats.filter((c) => c.custom);
  const catName = (c: CategoryInfo) => categoryName(c.id, c.name);

  return (
    <div className="card editing">
      <m.div className="head" initial={{ opacity: 0, x: -10 }} animate={{ opacity: 1, x: 0 }} transition={ease}>
        <Tile label={label || "?"} itemId={item?.id ?? ""} hasSite={false} radius={14} />
        <div className="ed-title">
          <input ref={nameRef} className="ed-name" value={label} placeholder={t.editor.namePlaceholder} aria-label={t.editor.name}
            spellCheck={false} autoComplete="off" onChange={(e) => { setLabel(e.target.value); setError(null); }} />
          <div className="meta">
            <span className="st-select ed-cat">
              <CategoryIcon id={category} icon={cats.find((c) => c.id === category)?.icon} />
              <select value={category} aria-label={t.editor.category} onChange={(e) => setCategory(e.target.value)}>
                {builtins.map((c) => <option key={c.id} value={c.id}>{catName(c)}</option>)}
                {customs.length > 0 && (
                  <optgroup label={t.editor.yourCategories}>
                    {customs.map((c) => <option key={c.id} value={c.id}>{catName(c)}</option>)}
                  </optgroup>
                )}
                {!cats.some((c) => c.id === category) && <option value={category}>{categoryName(category)}</option>}
              </select>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
            </span>
            <button type="button" className={`ed-star${favorite ? " on" : ""}`} aria-pressed={favorite} title={t.editor.favorite} onClick={() => setFavorite((f) => !f)}>
              {favorite ? <IconStarFilled /> : <IconStar />}{t.editor.favorite}
            </button>
            {!item && onChangeCategory && (
              <button type="button" className="ed-link" onClick={onChangeCategory}>{t.editor.back}</button>
            )}
          </div>
        </div>
        <div className="ed-actions">
          <button className="pill" onClick={onCancel} disabled={busy}>{t.editor.cancel}</button>
          <button className="pill solid" onClick={save} disabled={busy || (!dirty && !!item)}>{busy ? t.editor.saving : t.editor.save}</button>
        </div>
      </m.div>
      <Reveal show={!!error}><div className="ed-err" role="alert">{lastError}</div></Reveal>

      <div className="sec">
        <m.Reorder.Group as="div" axis="y" values={rows} onReorder={setRows} className="grp ed-rows">
          <AnimatePresence initial={false}>
          {rows.map((r) => (
            <EditRow key={r.uid} row={r} itemId={item?.id ?? null} notify={notify}
              onChange={(p) => patch(r.uid, p)} onRemove={() => setRows((rs) => rs.filter((x) => x.uid !== r.uid))} />
          ))}
          </AnimatePresence>
        </m.Reorder.Group>
        <AddField onAdd={(kind, lab) => setRows((rs) => [...rs, {
          uid: uid(), orig: null, key: null, kind, label: lab, value: "", secret: SECRET_KINDS.includes(kind), image: null, shown: false,
        }])} />
      </div>

      {item && (
        <div className="ed-danger">
          {confirmDelete ? (
            <>
              <button className="pill danger solid" onClick={remove}>{t.editor.deleteReally}</button>
              <button className="pill" onClick={() => setConfirmDelete(false)}>{t.editor.deleteKeep}</button>
            </>
          ) : (
            <button className="pill danger" onClick={() => setConfirmDelete(true)}>{t.editor.deleteItem}</button>
          )}
        </div>
      )}
    </div>
  );
}

function EditRow({ row, itemId, notify, onChange, onRemove }: {
  row: Row; itemId: string | null; notify: (m: string) => void; onChange: (p: Partial<Row>) => void; onRemove: () => void;
}) {
  const controls = useDragControls();
  const [gen, setGen] = useState(false);
  const kindName = t.editor.kinds[row.kind] ?? row.kind;
  const defaultName = row.key ? fieldLabel(row.key) : kindName;
  const masked = row.secret && !row.shown && row.kind !== "note";
  const mono = ["password", "pin", "card_number", "totp"].includes(row.kind);

  async function toggleShow() {
    if (row.shown) return onChange({ shown: false });
    if (row.value === null && itemId && row.orig !== null) {
      try {
        const v = await api.reveal(itemId, row.orig);
        onChange({ value: v, shown: true });
      } catch (e) {
        notify(errorText(e));
      }
      return;
    }
    onChange({ shown: true });
  }

  async function pick() {
    try {
      const p = await api.pickImage();
      if (p) onChange({ image: p });
    } catch (e) {
      notify(errorText(e));
    }
  }

  let control;
  if (row.kind === "image") {
    control = (
      <div className="ed-pic">
        {row.image?.preview ? <img src={row.image.preview} alt="" /> : <span className="ed-pic-ph"><IconImage /></span>}
        <span className="ed-pic-t">{row.image ? t.editor.pictureNew(bytes(row.image.bytes)) : row.orig !== null ? t.editor.pictureKept : ""}</span>
        <button type="button" className="pill" onClick={pick}>{row.orig !== null || row.image ? t.editor.replacePicture : t.editor.choosePicture}</button>
      </div>
    );
  } else if (row.kind === "note") {
    control = (
      <textarea className={`ed-in ed-area${row.secret ? " mono" : ""}`} rows={3} value={row.value ?? ""} spellCheck={false}
        placeholder={row.value === null ? t.editor.unchanged : t.editor.valuePlaceholder}
        onChange={(e) => onChange({ value: e.target.value })} />
    );
  } else {
    control = (
      <input className={`ed-in${mono ? " mono" : ""}`} type={masked ? "password" : "text"} value={row.value ?? ""} spellCheck={false} autoComplete="off"
        placeholder={row.value === null ? t.editor.unchanged : row.kind === "totp" ? t.editor.totpHint : t.editor.valuePlaceholder}
        onChange={(e) => onChange({ value: e.target.value })} />
    );
  }

  return (
    <m.Reorder.Item as="div" value={row} dragListener={false} dragControls={controls} className="f ed-row" layout="position"
      initial={{ height: 0, opacity: 0, paddingTop: 0, paddingBottom: 0 }} animate={{ height: "auto", opacity: 1, paddingTop: 12, paddingBottom: 12 }} exit={{ height: 0, opacity: 0, paddingTop: 0, paddingBottom: 0 }}
      transition={{ height: glide, paddingTop: glide, paddingBottom: glide, opacity: ease, layout: glide }} style={{ overflow: "clip" }}>
      <button type="button" className="ed-handle" aria-label={t.editor.dragField} title={t.editor.dragField} onPointerDown={(e) => controls.start(e)}>
        <IconDrag />
      </button>
      <div className="v">
        <input className="ed-lab" value={row.label} placeholder={defaultName} aria-label={t.editor.labelPlaceholder} spellCheck={false}
          onChange={(e) => onChange({ label: e.target.value })} />
        {control}
        <Reveal show={gen} className="ed-genwrap"><Generator onUse={(v) => { onChange({ value: v, shown: true }); setGen(false); }} onClose={() => setGen(false)} notify={notify} /></Reveal>
      </div>
      <div className="act ed-act">
        {row.secret && row.kind !== "image" && row.kind !== "note" && !(row.kind === "totp" && row.value === null) && (
          <button type="button" className="ibtn" title={row.shown ? t.editor.hide : t.editor.show} aria-label={row.shown ? t.editor.hide : t.editor.show} onClick={toggleShow}>
            <IconEye off={row.shown} />
          </button>
        )}
        {row.kind === "password" && (
          <button type="button" className={`pill${gen ? " done" : ""}`} onClick={() => setGen((g) => !g)}><IconDice />{t.editor.generate}</button>
        )}
        <button type="button" className="ibtn" title={t.editor.removeField} aria-label={t.editor.removeField} onClick={onRemove}><IconX /></button>
      </div>
    </m.Reorder.Item>
  );
}

// The generator popover: length and symbols, then one value straight into
// the row that opened it.
function Generator({ onUse, onClose, notify }: { onUse: (v: string) => void; onClose: () => void; notify: (m: string) => void }) {
  const [length, setLength] = useState(20);
  const [symbols, setSymbols] = useState(true);
  const bits = useMemo(() => Math.floor(length * Math.log2(symbols ? 74 : 57)), [length, symbols]);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const away = (e: MouseEvent) => ref.current && !ref.current.contains(e.target as Node) && !(e.target as HTMLElement).closest(".ed-act") && onClose();
    window.addEventListener("mousedown", away);
    return () => window.removeEventListener("mousedown", away);
  }, [onClose]);
  return (
    <m.div ref={ref} className="ed-gen" initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
      <label className="ed-gen-row">
        <span>{t.editor.length}</span>
        <input type="range" min={8} max={64} value={length} onChange={(e) => setLength(Number(e.target.value))} />
        <b className="mono">{length}</b>
      </label>
      <div className="ed-gen-row">
        <span>{t.editor.symbols}</span>
        <button type="button" role="switch" aria-checked={symbols} className={`st-switch${symbols ? " on" : ""}`} onClick={() => setSymbols((s) => !s)}><span /></button>
        <small>{t.editor.bits(bits)}</small>
      </div>
      <button type="button" className="pill solid" onClick={() => api.generatePassword(length, symbols).then(onUse, (e) => notify(errorText(e)))}>
        <IconDice />{t.editor.useIt}
      </button>
    </m.div>
  );
}

function AddField({ onAdd }: { onAdd: (kind: string, label: string) => void }) {
  const [open, setOpen] = useState(false);
  const [kind, setKind] = useState("text");
  const [label, setLabel] = useState("");
  const add = () => {
    onAdd(kind, label.trim() || (t.editor.kinds[kind] ?? kind));
    setLabel("");
    setOpen(false);
  };
  return (
    <AutoHeight className="ed-addbox">
    {!open ? (
      <button type="button" className="ed-add" onClick={() => setOpen(true)}><IconPlus />{t.editor.addField}</button>
    ) : (
    <m.div className="ed-addform" initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
      <span className="st-select">
        <select value={kind} onChange={(e) => setKind(e.target.value)} aria-label={t.editor.category}>
          {KINDS.map((k) => <option key={k} value={k}>{t.editor.kinds[k] ?? k}</option>)}
        </select>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
      </span>
      <input className="ed-in sm" value={label} placeholder={t.editor.labelPlaceholder} onChange={(e) => setLabel(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && add()} autoFocus />
      <button type="button" className="pill solid" onClick={add}>{t.editor.addFieldOf}</button>
      <button type="button" className="ibtn" aria-label={t.editor.cancel} title={t.editor.cancel} onClick={() => setOpen(false)}><IconX /></button>
    </m.div>
    )}
    </AutoHeight>
  );
}

/** The new-item chooser: built-in categories as icon chips, custom ones listed. */
export function CategoryChooser({ cats, onPick, onCancel }: { cats: CategoryInfo[]; onPick: (id: string) => void; onCancel: () => void }) {
  const builtins = cats.filter((c) => !c.custom);
  const customs = cats.filter((c) => c.custom);
  return (
    <div className="card chooser">
      <div className="ch-head">
        <div>
          <div className="key">{t.editor.newTitle}</div>
          <h1>{t.editor.chooseCategory}</h1>
        </div>
        <button className="pill" onClick={onCancel}>{t.editor.cancel}</button>
      </div>
      <div className="ch-grid">
        {builtins.map((c, i) => (
          <m.button key={c.id} className="ch-chip" onClick={() => onPick(c.id)}
            initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ ...ease, delay: i * 0.02 }}>
            <span className="ch-ic"><CategoryIcon id={c.id} /></span>
            {categoryName(c.id, c.name)}
          </m.button>
        ))}
      </div>
      {customs.length > 0 && (
        <div className="sec">
          <div className="sk key">{t.editor.yourCategories}</div>
          <div className="grp">
            {customs.map((c) => (
              <button key={c.id} className="ch-row" onClick={() => onPick(c.id)}>
                <CategoryIcon id={c.id} icon={c.icon} />{categoryName(c.id, c.name)}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
