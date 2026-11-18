import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence } from "motion/react";
import * as m from "motion/react-m";
import { ease, glide } from "../motion";
import { Modal } from "./Modal";
import { VaultOverview } from "./Overview";
import { api, type CategoryInfo, type DevStatus, type Hit, type ItemSummary, type Overview, type SyncReport } from "../api";
import { usePrefs } from "../prefs";
import { SettingsPage } from "./Settings";
import { TechPanel } from "./ModeToggle";
import { Dock, Reveal } from "./Reveal";
import { categoryChip, categoryName, errorText, t } from "../strings";
import { Detail } from "./Detail";
import { CategoryChooser, Editor } from "./Editor";
import { CategoryForm, CategoryMenu } from "./Categories";
import { CategoryIcon, IconGear, IconGrid, IconLock, IconMemo, IconPlus, IconSearch, IconStar, IconStarFilled, WhereIcon } from "./Icons";
import { Tile, initial, vaultColor } from "./Tile";
import { MemoPane } from "./Memo";
import { RagGate, RagStatusLine, useRag } from "./Semantic";
import { syncReportText } from "./Settings";

type View = { kind: "all" } | { kind: "fav" } | { kind: "memo" } | { kind: "cat"; id: string };

export function VaultScreen({ onLock, notify }: { onLock: () => void; notify: (m: string) => void }) {
  const [data, setData] = useState<Overview | null>(null);
  const [view, setView] = useState<View>({ kind: "all" });
  const [query, setQuery] = useState("");
  const [byMeaning, setByMeaning] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const { dev, prefs } = usePrefs();
  const [status, setStatus] = useState<DevStatus | null>(null);
  const [cats, setCats] = useState<CategoryInfo[]>([]);
  /** new item: the category popup is open, or its editor is in the pane */
  const [choosing, setChoosing] = useState(false);
  const [creating, setCreating] = useState<null | { category: string }>(null);
  const [dirty, setDirty] = useState(false);
  const [pending, setPending] = useState<null | (() => void)>(null);
  const [rev, setRev] = useState(0);
  const [addingCat, setAddingCat] = useState(false);
  const saveRef = useRef<(() => Promise<boolean>) | null>(null);
  const [rag, setRag] = useRag();
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [searching, setSearching] = useState(false);

  // an automatic sync round (auto-sync on) reports here
  useEffect(() => {
    const off = api.onSynced((r: SyncReport) => {
      notify(syncReportText(r));
      if (r.kind === "pulled") reload();
    });
    return () => { off.then((f) => f()); };
  }, [notify]); // eslint-disable-line react-hooks/exhaustive-deps

  // "By meaning": a semantic search over the items once the model and the
  // items index are there; literal filtering stays the default
  const ragReady = !!rag?.present && !!prefs?.settings.ragItems;
  useEffect(() => {
    const q = query.trim();
    if (!byMeaning || !ragReady || !q) {
      setHits(null);
      return;
    }
    let live = true;
    setSearching(true);
    const h = setTimeout(() => {
      api.semanticSearch(q, "items").then((r) => live && setHits(r), (e) => live && (notify(errorText(e)), setHits([])))
        .finally(() => live && setSearching(false));
    }, 380);
    return () => {
      live = false;
      clearTimeout(h);
    };
  }, [byMeaning, ragReady, query, notify, data]);

  const reload = useCallback(() => {
    api.overview().then(setData, (e) => notify(errorText(e)));
    api.categories().then(setCats, () => {});
  }, [notify]);

  // the unsaved-changes guard: an action that would leave the editor waits
  // for the bar (Save / Discard) when there is something to lose
  const guard = (action: () => void) => {
    if (dirty) setPending(() => action);
    else action();
  };

  // developer footer: data dir + agent API status, refreshed every 5 s
  useEffect(() => {
    if (!dev) return;
    let live = true;
    const poll = () => api.devStatus().then((s) => live && setStatus(s), () => {});
    poll();
    const h = setInterval(poll, 5000);
    return () => {
      live = false;
      clearInterval(h);
    };
  }, [dev]);

  // back to the window (maybe from the TUI, which saves the same file): the
  // Rust side adopts the file's newer content, the list follows
  useEffect(() => {
    const back = () => api.overview().then(setData, () => {});
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, []);

  useEffect(() => {
    api.overview().then(setData, (e) => {
      notify(errorText(e));
      onLock();
    });
    api.categories().then(setCats, () => {});
  }, [notify, onLock]);

  const favCount = data?.items.filter((i) => i.favorite).length ?? 0;

  const visible = useMemo(() => {
    if (!data) return [];
    let items = data.items;
    if (view.kind === "fav") items = items.filter((i) => i.favorite);
    else if (view.kind === "cat") items = items.filter((i) => i.category === view.id);
    else if (view.kind === "memo") items = [];
    const q = byMeaning ? "" : query.trim().toLowerCase();
    if (q) {
      items = items.filter((i) => [i.label, i.subtitle, i.website].some((s) => s?.toLowerCase().includes(q)));
    }
    // displayed order: favorites first in the unfiltered All items view
    if (view.kind === "all" && !query.trim()) items = [...items.filter((i) => i.favorite), ...items.filter((i) => !i.favorite)];
    return items;
  }, [data, view, query, byMeaning]);

  // nothing is selected until the user picks: the pane shows the vault
  // overview; a selection that leaves the list (other category, deleted)
  // goes back to it. A search narrowing the list keeps it.
  useEffect(() => {
    if (selected && !query.trim() && !visible.some((i) => i.id === selected)) setSelected(null);
  }, [visible, selected, query]);

  const toggleFav = useCallback((id: string) => {
    const cur = data?.items.find((i) => i.id === id);
    if (!cur) return;
    const on = !cur.favorite;
    const put = (v: boolean) => setData((d) => d && { ...d, items: d.items.map((i) => (i.id === id ? { ...i, favorite: v } : i)) });
    put(on);
    api.setFavorite(id, on).catch((e) => {
      put(!on);
      notify(errorText(e));
    });
  }, [data, notify]);

  if (!data) return <div className="drag" data-tauri-drag-region />;

  const title =
    view.kind === "all" ? t.side.allItems
    : view.kind === "fav" ? t.side.favorites
    : view.kind === "memo" ? t.side.memorandum
    : categoryName(view.id, data.categories.find((c) => c.id === view.id)?.name);
  const grouped = view.kind === "all" && !query.trim();
  const favs = grouped ? visible.filter((i) => i.favorite) : [];
  const rest = grouped ? visible.filter((i) => !i.favorite) : visible;
  const selectedItem = data.items.find((i) => i.id === selected);
  const isOn = (v: View) => v.kind === view.kind && (v.kind !== "cat" || (view.kind === "cat" && v.id === view.id));
  const go = (v: View) => guard(() => {
    setSettingsOpen(false);
    setCreating(null);
    setChoosing(false);
    setView(v);
    setQuery("");
  });
  const pick = (id: string) => guard(() => {
    setCreating(null);
    setSelected(id);
  });
  const discard = () => {
    const run = pending;
    setPending(null);
    setDirty(false);
    setRev((r) => r + 1);
    run?.();
  };
  const saveThenGo = async () => {
    const run = pending;
    if (await saveRef.current?.()) {
      setPending(null);
      setDirty(false);
      run?.();
    }
  };
  const afterSave = (id: string | null) => {
    setDirty(false);
    reload();
    if (id) setSelected(id);
  };

  // Rows stay whole when selected: the detail header animates in on its own
  // (a shared layoutId mounted in both places would blank the row).
  const rowEl = (i: ItemSummary) => {
    const on = i.id === selected;
    return (
    <div key={i.id} className={`rw${i.favorite ? " fav" : ""}`}>
    <button className={`r${on && !creating ? " sel" : ""}`} onClick={() => pick(i.id)}>
      <Tile label={i.label} itemId={i.id} site={i.website} />
      <div className="t">
        <b>{i.label}</b>
        {i.subtitle && <span className="sub">{i.subtitle}</span>}
      </div>
      {dev ? <span className="rmeta">{i.category} · {i.id.slice(0, 4)}…{i.id.slice(-2)}</span>
        : <span className="chip">{categoryChip(i.category, data.categories.find((c) => c.id === i.category)?.name)}</span>}
    </button>
    <button className="rstar" aria-pressed={i.favorite} title={i.favorite ? t.list.unstar : t.list.star} aria-label={i.favorite ? t.list.unstar : t.list.star}
      onClick={() => toggleFav(i.id)}>
      {i.favorite ? <IconStarFilled /> : <IconStar />}
    </button>
    </div>
    );
  };

  // a semantic hit: the item's row with the passage that matched (and, in
  // developer mode, the cosine score)
  const hitEl = (h: Hit) => {
    const i = data.items.find((x) => x.id === h.id)!;
    return (
      <button key={h.id} className={`r hit${i.id === selected && !creating ? " sel" : ""}`} onClick={() => pick(i.id)}>
        <Tile label={i.label} itemId={i.id} site={i.website} />
        <div className="t">
          <b>{i.label}</b>
          <span className="sub snip">{h.snippet.split("\n").join(" · ")}</span>
        </div>
        {dev && h.score !== null && <span className="rmeta">{t.rag.score} {h.score.toFixed(3)}</span>}
      </button>
    );
  };

  return (
    <>
      <div className="drag" data-tauri-drag-region />
      <AnimatePresence mode="wait" initial={false}>
      {settingsOpen ? (
        <m.div key="settings" className="setwin" initial={{ opacity: 0, y: 14 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }}
          transition={{ ...glide, opacity: ease }}>
          <div className="setbar">
            <button className="aback" onClick={() => setSettingsOpen(false)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
              {t.settings.back}
            </button>
            <h1>{t.settings.title}</h1>
          </div>
          <div className="setbody">
            <SettingsPage screen notify={notify} vault={data.name} onBack={() => setSettingsOpen(false)} />
          </div>
        </m.div>
      ) : (
      <m.div key="vault" className="win" initial={{ opacity: 0, y: -10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }}
        transition={{ ...glide, opacity: ease }}>
        <aside className="side">
          <div className="vault">
            <div className={`av c-${vaultColor(data.name)}`}>{initial(data.name)}</div>
            <b title={data.name}>{data.name}</b>
            <span className="vwhere" title={t.access.where[data.where]} aria-label={t.access.where[data.where]}><WhereIcon where={data.where} size={15} /></span>
          </div>
          <nav className="nav">
            <button className={`ni${isOn({ kind: "all" }) ? " on" : ""}`} onClick={() => go({ kind: "all" })}>
              <IconGrid />{t.side.allItems}<span className="c">{data.items.length}</span>
            </button>
            <button className={`ni${isOn({ kind: "fav" }) ? " on" : ""}`} onClick={() => go({ kind: "fav" })}>
              <IconStar />{t.side.favorites}<span className="c">{favCount}</span>
            </button>
            <button className={`ni memo${isOn({ kind: "memo" }) ? " on" : ""}`} onClick={() => go({ kind: "memo" })}>
              <IconMemo />{t.side.memorandum}
            </button>
            <div className="nk nk-row">
              {t.side.categories}
              <button className="nk-add" title={t.catEdit.add} aria-label={t.catEdit.add} onClick={() => setAddingCat(true)}><IconPlus /></button>
            </div>
            {data.categories.map((c) => c.custom ? (
              <CategoryMenu key={c.id} cat={c} cats={cats} on={isOn({ kind: "cat", id: c.id })} notify={notify}
                onOpen={() => go({ kind: "cat", id: c.id })}
                onChanged={(gone) => { reload(); if (gone && view.kind === "cat" && view.id === c.id) go({ kind: "all" }); }} />
            ) : (
              <button key={c.id} className={`ni${isOn({ kind: "cat", id: c.id }) ? " on" : ""}`} onClick={() => go({ kind: "cat", id: c.id })}>
                <CategoryIcon id={c.id} />{categoryName(c.id, c.name)}<span className="c">{c.count}</span>
              </button>
            ))}
          </nav>
          <RagStatusLine rag={rag} />
          <div className="lockhint">{lockHint(prefs?.settings.autolock)}</div>
          {status && (
            <TechPanel className="stech" rows={[
              [t.tech.dataDir, status.dataDir.replace(/^\/Users\/[^/]+/, "~"), status.dataDir],
              [t.tech.api, status.agent.listening ? t.tech.apiOn(status.agent.port) : t.tech.apiOff(status.agent.port)],
              [t.tech.agentFile, status.agent.file ? t.tech.present : t.tech.absent],
            ]} />
          )}
          <div className="foot">
            <button className="btn-lock" onClick={onLock}><IconLock />{t.side.lock}</button>
            <button className="ibtn" title={t.side.settings} aria-label={t.side.settings} onClick={() => guard(() => { setCreating(null); setChoosing(false); setSettingsOpen(true); })}><IconGear /></button>
          </div>
        </aside>

        {view.kind === "memo" ? (
          <main className="detail wide memo-main">
            <MemoPane notify={notify} rag={rag} setRag={setRag} />
          </main>
        ) : (<>
        <section className="list">
          <div className="lh">
            <div className="lrow">
              <h2>{title}<small>{hits ? hits.length : visible.length}</small></h2>
              <button className="new" onClick={() => guard(() => setChoosing(true))}><IconPlus />{t.list.newItem}</button>
            </div>
            <label className="search">
              <IconSearch />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={view.kind === "all" ? t.list.searchAll : view.kind === "fav" ? t.list.searchFav : t.list.searchCat(title)}
                spellCheck={false}
                autoComplete="off"
              />
              <button type="button" className={`toggle${byMeaning ? " on" : ""}`} onClick={() => setByMeaning((b) => !b)} aria-pressed={byMeaning}>
                {t.list.byMeaning}<span className="sw" />
              </button>
            </label>
            <Reveal show={byMeaning}><RagGate rag={rag} setRag={setRag} scope="items" notify={notify} /></Reveal>
          </div>
          <div className="rows">
            {hits !== null || (searching && byMeaning && query.trim()) ? (
              searching && !hits ? <div className="list-empty">{t.rag.searching}</div>
              : hits && hits.length === 0 ? <div className="list-empty">{t.rag.noHits}</div>
              : (hits ?? []).filter((h) => data.items.some((i) => i.id === h.id)).map((h) => hitEl(h))
            ) : visible.length === 0 ? (
              <div className="list-empty">{query.trim() ? t.list.noMatch : t.list.empty}</div>
            ) : grouped && favs.length > 0 ? (
              <>
                <div className="gk">{t.list.favoritesGroup}</div>
                {favs.map((i) => rowEl(i))}
                <div className="gk">{t.list.azGroup}</div>
                {rest.map((i) => rowEl(i))}
              </>
            ) : (
              visible.map((i) => rowEl(i))
            )}
          </div>
        </section>

        <main className="detail">
          {creating ? (
            <>
              <div className="dbar">
                <span className="crumb">{title}</span>
                <span className="crumb-sep">/</span>
                <span className="crumb on">{t.editor.newTitle}</span>
              </div>
              <Editor key={`new:${creating.category}:${rev}`} item={null} category={creating.category} cats={cats} notify={notify}
                onDirty={setDirty} saveRef={saveRef}
                onChangeCategory={() => guard(() => setChoosing(true))}
                onCancel={() => { setDirty(false); setCreating(null); }}
                onDone={(id) => { setCreating(null); setView({ kind: "all" }); setQuery(""); afterSave(id); }} />
            </>
          ) : selectedItem ? (
            <>
              <div className="dbar">
                <span className="crumb">{title}</span>
                <span className="crumb-sep">/</span>
                <span className="crumb on">{selectedItem.label}</span>
              </div>
              <Detail key={`${selectedItem.id}:${rev}`} itemId={selectedItem.id} notify={notify} cats={cats}
                onDirty={setDirty} saveRef={saveRef} onChanged={afterSave}
                favorite={selectedItem.favorite} onToggleFavorite={() => toggleFav(selectedItem.id)} />
            </>
          ) : (
            <VaultOverview data={data} onOpenCategory={(id) => go({ kind: "cat", id })} />
          )}
        </main>
        </>)}
      </m.div>
      )}
      </AnimatePresence>
      <Modal open={addingCat} onClose={() => setAddingCat(false)} label={t.catEdit.add} className="catsheet">
        <CategoryForm sheet notify={notify} onCancel={() => setAddingCat(false)}
          onDone={(id) => { setAddingCat(false); reload(); if (id) go({ kind: "cat", id }); }} />
      </Modal>
      <Modal open={choosing} onClose={() => setChoosing(false)} label={t.editor.chooseCategory} className="chsheet">
        <CategoryChooser cats={cats} onCancel={() => setChoosing(false)}
          onPick={(category) => { setChoosing(false); setSettingsOpen(false); setCreating({ category }); }} />
      </Modal>
      <Dock show={!!pending}>
        <div className="confirm unsaved" role="alertdialog" aria-label={t.editor.unsaved}>
          <b>{t.editor.unsaved}</b>
          <button className="pill" onClick={() => setPending(null)}>{t.editor.cancel}</button>
          <button className="pill" onClick={discard}>{t.editor.discard}</button>
          <button className="pill solid" onClick={saveThenGo}>{t.editor.save}</button>
        </div>
      </Dock>
    </>
  );
}

function lockHint(autolock?: string): string {
  if (autolock === "off") return t.settings.lockHintOff;
  return t.settings.lockHintMin(autolock === "1m" ? 1 : autolock === "15m" ? 15 : 5);
}
