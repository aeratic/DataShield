import type { Overview } from "../api";
import { bytes, categoryName, stamp, t } from "../strings";
import { CategoryIcon, WhereIcon } from "./Icons";
import { TechPanel } from "./ModeToggle";
import { initial, vaultColor } from "./Tile";

const when = (unix: number | null) =>
  unix ? new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).format(new Date(unix * 1000)) : "-";

// What the detail pane shows until the user picks something: a quiet summary
// of the vault, never the first item.
export function VaultOverview({ data, onOpenCategory }: { data: Overview; onOpenCategory: (id: string) => void }) {
  const favs = data.items.filter((i) => i.favorite).length;
  return (
    <div className="card ovw">
      <div className="ovw-head">
        <div className={`av lg c-${vaultColor(data.name)}`}>{initial(data.name)}</div>
        <div style={{ minWidth: 0 }}>
          <div className="key">{t.overview.key}</div>
          <h1>{data.name}</h1>
          <p><WhereIcon where={data.where} size={15} />{t.access.where[data.where]}</p>
        </div>
      </div>

      <dl className="ovw-stats">
        <div><dt>{t.overview.items}</dt><dd>{data.items.length}</dd></div>
        <div><dt>{t.overview.favorites}</dt><dd>{favs}</dd></div>
        <div><dt>{t.overview.modified}</dt><dd className="sm">{when(data.modified)}</dd></div>
      </dl>

      {data.categories.length > 0 && (
        <div className="sec">
          <div className="sk key">{t.overview.categories}</div>
          <div className="ovw-cats">
            {data.categories.map((c) => (
              <button key={c.id} className="ovw-chip" onClick={() => onOpenCategory(c.id)}>
                <CategoryIcon id={c.id} icon={c.icon} />
                {categoryName(c.id, c.name)}
                <span className="c">{c.count}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      <p className="ovw-hint">{data.items.length ? t.overview.hint : t.overview.empty}</p>

      {data.tech && (
        <TechPanel className="dtech" rows={[
          [t.tech.path, data.tech.path.replace(/^\/Users\/[^/]+/, "~"), data.tech.path],
          [t.tech.cipher, data.tech.algorithm],
          [t.tech.kdf, data.tech.kdfParams ? `${data.tech.kdf} · ${data.tech.kdfParams}` : data.tech.kdf],
          [t.tech.format, `v${data.tech.version}`],
          [t.tech.size, bytes(data.tech.size)],
          [t.tech.modified, stamp(data.tech.modified)],
        ]} />
      )}
    </div>
  );
}
