import { useEffect, useMemo, useState } from "react";
import { api, type DevStatus, type ItemSummary, type Overview } from "../api";
import { usePrefs } from "../prefs";
import { SettingsPage } from "./Settings";
import { TechPanel } from "./ModeToggle";
import { categoryChip, categoryName, errorText, t } from "../strings";
import { Detail } from "./Detail";
import { CategoryIcon, IconGear, IconGrid, IconLock, IconMemo, IconPlus, IconSearch, IconStar } from "./Icons";
import { Tile, initial, vaultColor } from "./Tile";
import { Mark } from "./Mark";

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

  useEffect(() => {
    api.overview().then(setData, (e) => {
      notify(errorText(e));
      onLock();
    });
  }, [notify, onLock]);

  const favCount = data?.items.filter((i) => i.favorite).length ?? 0;

  const visible = useMemo(() => {
    if (!data) return [];
    let items = data.items;
    if (view.kind === "fav") items = items.filter((i) => i.favorite);
    else if (view.kind === "cat") items = items.filter((i) => i.category === view.id);
    else if (view.kind === "memo") items = [];
    const q = query.trim().toLowerCase();
    if (q) {
      items = items.filter((i) => [i.label, i.subtitle, i.website].some((s) => s?.toLowerCase().includes(q)));
    }
    // displayed order: favorites first in the unfiltered All items view
    if (view.kind === "all" && !q) items = [...items.filter((i) => i.favorite), ...items.filter((i) => !i.favorite)];
    return items;
  }, [data, view, query]);

  // keep a valid selection: the first visible item when the current one is filtered out
  useEffect(() => {
    if (!visible.some((i) => i.id === selected)) setSelected(visible[0]?.id ?? null);
  }, [visible, selected]);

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
  const go = (v: View) => {
    setSettingsOpen(false);
    setView(v);
    setQuery("");
  };

  // Rows stay whole when selected: the detail header animates in on its own
  // (a shared layoutId mounted in both places would blank the row).
  const rowEl = (i: ItemSummary) => {
    const on = i.id === selected;
    return (
    <button key={i.id} className={`r${on ? " sel" : ""}`} onClick={() => setSelected(i.id)}>
      <Tile label={i.label} itemId={i.id} hasSite={!!i.website} />
      <div className="t">
        <b>{i.label}</b>
        {i.subtitle && <span className="sub">{i.subtitle}</span>}
      </div>
      {dev ? <span className="rmeta">{i.category} · {i.id.slice(0, 4)}…{i.id.slice(-2)}</span>
        : <span className="chip">{categoryChip(i.category, data.categories.find((c) => c.id === i.category)?.name)}</span>}
    </button>
    );
  };

  return (
    <>
      <div className="drag" data-tauri-drag-region />
      <div className="win">
        <aside className="side">
          <div className="vault">
            <div className={`av c-${vaultColor(data.name)}`}>{initial(data.name)}</div>
            <div style={{ minWidth: 0 }}>
              <b>{data.name}</b>
              <small>{t.side.personalVault}</small>
            </div>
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
            <div className="nk">{t.side.categories}</div>
            {data.categories.map((c) => (
              <button key={c.id} className={`ni${isOn({ kind: "cat", id: c.id }) ? " on" : ""}`} onClick={() => go({ kind: "cat", id: c.id })}>
                <CategoryIcon id={c.id} />{categoryName(c.id, c.name)}<span className="c">{c.count}</span>
              </button>
            ))}
          </nav>
          <div className="lockhint">{lockHint(prefs?.settings.autolock)}</div>
          {dev && status && (
            <TechPanel className="stech" rows={[
              [t.tech.dataDir, status.dataDir.replace(/^\/Users\/[^/]+/, "~"), status.dataDir],
              [t.tech.api, status.agent.listening ? t.tech.apiOn(status.agent.port) : t.tech.apiOff(status.agent.port)],
              [t.tech.agentFile, status.agent.file ? t.tech.present : t.tech.absent],
            ]} />
          )}
          <div className="foot">
            <button className="btn-lock" onClick={onLock}><IconLock />{t.side.lock}</button>
            <button className={`ibtn${settingsOpen ? " on" : ""}`} title={t.side.settings} aria-label={t.side.settings} aria-pressed={settingsOpen} onClick={() => setSettingsOpen((o) => !o)}><IconGear /></button>
          </div>
        </aside>

        {settingsOpen ? (
          <main className="detail wide">
            <SettingsPage notify={notify} onBack={() => setSettingsOpen(false)} />
          </main>
        ) : (<>
        <section className="list">
          <div className="lh">
            <label className="search">
              <IconSearch />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={t.list.searchIn(data.name)}
                spellCheck={false}
                autoComplete="off"
              />
              <button type="button" className={`toggle${byMeaning ? " on" : ""}`} onClick={() => setByMeaning((b) => !b)} aria-pressed={byMeaning}>
                {t.list.byMeaning}<span className="sw" />
              </button>
            </label>
            <div className="lrow">
              <h2>{title}<small>{view.kind === "memo" ? "" : visible.length}</small></h2>
              <button className="new" disabled title={t.access.soon}><IconPlus />{t.list.newItem}</button>
            </div>
          </div>
          <div className="rows">
            {view.kind === "memo" ? (
              <div className="list-empty">{t.list.memoSoon}</div>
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
          {selectedItem ? (
            <>
              <div className="dbar">
                <span className="crumb">{title}</span>
                <span className="crumb-sep">/</span>
                <span className="crumb on">{selectedItem.label}</span>
              </div>
              <Detail key={selectedItem.id} itemId={selectedItem.id} notify={notify} />
            </>
          ) : (
            <div className="placeholder">
              <Mark size={48} />
              {t.detail.pick}
            </div>
          )}
        </main>
        </>)}
      </div>
    </>
  );
}

function lockHint(autolock?: string): string {
  if (autolock === "off") return t.settings.lockHintOff;
  return t.settings.lockHintMin(autolock === "1m" ? 1 : autolock === "15m" ? 15 : 5);
}
