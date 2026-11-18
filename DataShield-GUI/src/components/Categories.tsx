import { useEffect, useRef, useState } from "react";
import * as m from "motion/react-m";
import { api, type CategoryCount, type CategoryInfo } from "../api";
import { categoryName, errorText, t } from "../strings";
import { CUSTOM_ICONS, CategoryIcon, IconMore } from "./Icons";
import { ease } from "../motion";

type Notify = (m: string) => void;

/** Sidebar form for a new custom category (or renaming one). */
export function CategoryForm({ notify, onDone, onCancel, edit, sheet }: {
  notify: Notify; onDone: (id: string | null) => void; onCancel: () => void; edit?: CategoryCount;
  /** inside the New category popup: a title, larger icons in one row */
  sheet?: boolean;
}) {
  const [name, setName] = useState(edit?.name ?? "");
  const [icon, setIcon] = useState<string>(edit?.icon ?? "folder");
  const [error, setError] = useState<string | null>(null);
  const submit = async () => {
    try {
      if (edit) {
        await api.renameCategory(edit.id, name, icon);
        notify(t.catEdit.renamed);
        onDone(edit.id);
      } else {
        const id = await api.addCategory(name, icon);
        notify(t.catEdit.created(name.trim()));
        onDone(id);
      }
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <m.div className={`catform${sheet ? " in-sheet" : ""}`} initial={sheet ? false : { opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
      {sheet && <div className="modal-head"><h2>{t.catEdit.add}</h2></div>}
      <input className={`ed-in sm${error ? " err" : ""}`} value={name} placeholder={t.catEdit.name} aria-label={t.catEdit.name} autoFocus spellCheck={false}
        onChange={(e) => { setName(e.target.value); setError(null); }} onKeyDown={(e) => e.key === "Enter" && submit()} />
      {sheet && <div className="key">{t.catEdit.icon}</div>}
      <div className="catform-icons" role="radiogroup" aria-label={t.catEdit.icon}>
        {CUSTOM_ICONS.map((i) => (
          <button key={i} type="button" role="radio" aria-checked={icon === i} aria-label={i} title={i} className={`ibtn${icon === i ? " on" : ""}`} onClick={() => setIcon(i)}>
            <CategoryIcon id={i} />
          </button>
        ))}
      </div>
      {error && <div className="ed-err sm">{error}</div>}
      <div className="catform-btns">
        <button type="button" className="pill" onClick={onCancel}>{t.catEdit.cancel}</button>
        <button type="button" className="pill solid" disabled={!name.trim()} onClick={submit}>{edit ? t.catEdit.save : t.catEdit.create}</button>
      </div>
    </m.div>
  );
}

/** A custom category row with its hover "…" menu: rename, delete (or move then delete). */
export function CategoryMenu({ cat, cats, on, notify, onOpen, onChanged }: {
  cat: CategoryCount; cats: CategoryInfo[]; on: boolean; notify: Notify; onOpen: () => void; onChanged: (gone: boolean) => void;
}) {
  const [menu, setMenu] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const others = cats.filter((c) => c.id !== cat.id);
  const [moveTo, setMoveTo] = useState(others[0]?.id ?? "");
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menu) return;
    const away = (e: MouseEvent) => ref.current && !ref.current.contains(e.target as Node) && (setMenu(false), setConfirm(false));
    window.addEventListener("mousedown", away);
    return () => window.removeEventListener("mousedown", away);
  }, [menu]);

  const remove = async () => {
    try {
      await api.deleteCategory(cat.id, cat.count > 0 ? moveTo : null);
      notify(t.catEdit.deleted);
      setMenu(false);
      onChanged(true);
    } catch (e) {
      notify(errorText(e));
    }
  };

  if (renaming) {
    return <CategoryForm edit={cat} notify={notify} onCancel={() => setRenaming(false)} onDone={() => { setRenaming(false); onChanged(false); }} />;
  }

  return (
    <div className={`ni-wrap${menu ? " open" : ""}`} ref={ref}>
      <button className={`ni${on ? " on" : ""}`} onClick={onOpen}>
        <CategoryIcon id={cat.id} icon={cat.icon} />{categoryName(cat.id, cat.name)}<span className="c">{cat.count}</span>
      </button>
      <button className="ni-more" aria-label={t.catEdit.more} title={t.catEdit.more} onClick={() => { setMenu((x) => !x); setConfirm(false); }}><IconMore /></button>
      {menu && (
        <m.div className="menu" role="menu" initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} transition={ease}>
          <button role="menuitem" className="mi" onClick={() => { setMenu(false); setRenaming(true); }}>{t.catEdit.rename}</button>
          {cat.count > 0 ? (
            <div className="mi-move">
              <span>{t.catEdit.moveTo}</span>
              <span className="st-select">
                <select value={moveTo} onChange={(e) => setMoveTo(e.target.value)} aria-label={t.catEdit.moveTo}>
                  {others.map((c) => <option key={c.id} value={c.id}>{categoryName(c.id, c.name)}</option>)}
                </select>
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg>
              </span>
              {confirm ? (
                <button className="pill danger solid" onClick={remove}>{t.catEdit.deleteReally}</button>
              ) : (
                <button className="pill danger" onClick={() => setConfirm(true)}>{t.catEdit.moveAndDelete}</button>
              )}
            </div>
          ) : confirm ? (
            <button role="menuitem" className="mi danger strong" onClick={remove}>{t.catEdit.deleteReally}</button>
          ) : (
            <button role="menuitem" className="mi danger" onClick={() => setConfirm(true)}>{t.catEdit.delete}</button>
          )}
        </m.div>
      )}
    </div>
  );
}
