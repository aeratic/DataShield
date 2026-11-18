// Preferences as a React context: gui.toml (mode, theme, language) and the
// TUI's settings.toml. Any component can ask `usePrefs().dev`.
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api, type AllPrefs, type GuiPrefs } from "./api";
import { setLanguage } from "./strings";

type Ctx = {
  prefs: AllPrefs | null;
  dev: boolean;
  setGui: (key: keyof GuiPrefs, value: string) => Promise<void>;
  setSetting: (key: string, value: boolean | number | string) => Promise<void>;
  replace: (p: AllPrefs) => void;
};

const PrefsContext = createContext<Ctx>({
  prefs: null,
  dev: false,
  setGui: async () => {},
  setSetting: async () => {},
  replace: () => {},
});

export const usePrefs = () => useContext(PrefsContext);

function applyTheme(theme: GuiPrefs["theme"]) {
  const root = document.documentElement;
  if (theme === "light" || theme === "dark") root.dataset.theme = theme;
  else delete root.dataset.theme;
}

export function PrefsProvider({ children, onError }: { children: ReactNode; onError: (e: unknown) => void }) {
  const [prefs, setPrefs] = useState<AllPrefs | null>(null);

  const replace = useCallback((p: AllPrefs) => {
    setLanguage(p.gui.language);
    applyTheme(p.gui.theme);
    document.documentElement.toggleAttribute("data-reduce-motion", p.settings.reduceMotion);
    setPrefs(p);
  }, []);

  useEffect(() => {
    api.getPrefs().then(replace, onError);
  }, [replace, onError]);

  const setGui = useCallback(
    (key: keyof GuiPrefs, value: string) => api.setGuiPref(key, value).then(replace),
    [replace],
  );
  const setSetting = useCallback(
    (key: string, value: boolean | number | string) => api.setSetting(key, value).then(replace),
    [replace],
  );

  return (
    <PrefsContext.Provider value={{ prefs, dev: prefs?.gui.mode === "developer", setGui, setSetting, replace }}>
      {children}
    </PrefsContext.Provider>
  );
}
