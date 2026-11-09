import { useEffect, useRef, useState, type FormEvent } from "react";
import { api } from "../api";
import { errorText, t } from "../strings";
import { IconPlus } from "./Icons";

// The master password is read from the input element at submit time and
// handed straight to `unlock`; it never sits in React state, and the field is
// emptied as soon as the call returns.
export function Access({ onUnlocked }: { onUnlocked: (name: string) => void }) {
  const [vaults, setVaults] = useState<string[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [show, setShow] = useState(false);
  const pwRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.listVaults().then(
      (names) => {
        setVaults(names);
        setSelected(names[0] ?? null);
      },
      (e) => {
        setVaults([]);
        setError(errorText(e));
      },
    );
  }, []);

  useEffect(() => {
    pwRef.current?.focus();
  }, [selected]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const input = pwRef.current;
    if (!input || !selected || !input.value || busy) return;
    setBusy(true);
    setError(null);
    try {
      await api.unlock(selected, input.value);
      input.value = "";
      onUnlocked(selected);
    } catch (err) {
      input.value = "";
      setError(errorText(err));
      setBusy(false);
      input.focus();
    }
  }

  return (
    <div className="stage">
      <div className="drag" data-tauri-drag-region />
      <form className="access-card" onSubmit={submit}>
        <img className="access-mark" src="/aeratic-mark.svg" alt="Aeratic" />
        <h1>{t.access.title}</h1>
        <p className="lead">{t.access.lead}</p>

        <div className="key">{t.access.vaultLabel}</div>
        {vaults && vaults.length === 0 ? (
          <div className="empty-note">{t.access.noVaults}</div>
        ) : (
          <div className="vlist" role="radiogroup" aria-label={t.access.vaultLabel}>
            {(vaults ?? []).map((name) => (
              <button
                type="button"
                key={name}
                role="radio"
                aria-checked={selected === name}
                className={`vrow${selected === name ? " on" : ""}`}
                onClick={() => {
                  setSelected(name);
                  setError(null);
                }}
              >
                <div className="av">{name.charAt(0).toUpperCase()}</div>
                <b>{name}</b>
                <span className="radio" />
              </button>
            ))}
          </div>
        )}

        <div className="key">{t.access.passwordLabel}</div>
        <div className={`pw${error ? " bad" : ""}`}>
          <input
            ref={pwRef}
            type={show ? "text" : "password"}
            placeholder={t.access.passwordPlaceholder}
            autoComplete="off"
            spellCheck={false}
            disabled={!selected || busy}
            onInput={() => error && setError(null)}
            aria-label={t.access.passwordLabel}
          />
          <button type="button" className="pill" onClick={() => setShow((s) => !s)} disabled={!selected}>
            {show ? t.access.hide : t.access.show}
          </button>
        </div>
        <div className="err" role="alert">{error}</div>

        <button className="btn-primary" type="submit" disabled={!selected || busy}>
          {busy ? t.access.unlocking : t.access.unlock}
        </button>
        <button type="button" className="btn-quiet" disabled title={t.access.soon}>
          <IconPlus /> {t.access.newVault} <span className="soon">{t.access.soon}</span>
        </button>
      </form>
    </div>
  );
}
