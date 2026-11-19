import { useCallback, useEffect, useRef, useState } from "react";
import { LazyMotion, MotionConfig, domMax } from "motion/react";
import { Dock, useLast } from "./components/Reveal";
import { ease, glide } from "./motion";
import * as m from "motion/react-m";
import { api } from "./api";
import { Access } from "./components/Access";
import { VaultScreen } from "./components/VaultScreen";
import { PixelWipe, type WipeRun } from "./components/Embrace";
import { PrefsProvider, usePrefs } from "./prefs";
import { errorText, t } from "./strings";

// Activity pings to the Rust idle timer are throttled to one every 20 s.
const HEARTBEAT_MS = 20_000;

export default function App() {
  const onError = useCallback(() => {}, []);
  return (
    <PrefsProvider onError={onError}>
      <Shell />
    </PrefsProvider>
  );
}

function Shell() {
  const { prefs } = usePrefs();
  const [confirmExit, setConfirmExit] = useState(false);
  const [open, setOpen] = useState(false);
  // Access <-> vault handoff: the pixel wipe covers the window, the screens
  // swap underneath while it is covered, then it uncovers the new one.
  const [wipe, setWipe] = useState<WipeRun | null>(null);
  const wipeId = useRef(0);
  const openRef = useRef(open);
  openRef.current = open;
  const startWipe = useCallback((kind: WipeRun["kind"], from: DOMRect | null) => {
    setWipe((w) => w ?? { kind, from, id: ++wipeId.current });
  }, []);
  const toAccess = useCallback(() => {
    if (openRef.current) startWipe("lock", null);
  }, [startWipe]);
  const [toast, setToast] = useState<string | null>(null);
  const toastShown = useLast(toast);
  const toastTimer = useRef<number>();
  const lastBeat = useRef(0);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2600);
  }, []);

  // Rust-side lock (idle timer) brings us back to the Access screen;
  // unmounting the vault screen drops every revealed value with it.
  useEffect(() => {
    const p = api.onLocked(toAccess);
    return () => {
      p.then((un) => un());
    };
  }, [toAccess]);

  useEffect(() => {
    if (!open) return;
    const beat = () => {
      const now = Date.now();
      if (now - lastBeat.current < HEARTBEAT_MS) return;
      lastBeat.current = now;
      api.heartbeat().catch(() => {});
    };
    const evs = ["mousemove", "mousedown", "keydown", "wheel"] as const;
    evs.forEach((e) => window.addEventListener(e, beat, { passive: true }));
    return () => evs.forEach((e) => window.removeEventListener(e, beat));
  }, [open]);

  // the browser extension met a login page with no vault open
  // with a vault open it is a toast; on the Access screen a request banner
  const [wake, setWake] = useState<{ host: string; id: number } | null>(null);
  const wakeId = useRef(0);
  useEffect(() => {
    const p = api.onLoginWake((host) => {
      if (openRef.current) notify(t.settings.loginWake(host));
      else setWake({ host, id: ++wakeId.current });
    });
    // the app was started by a datashield://login link before we listened
    api.takeLoginWake().then((host) => {
      if (host && !openRef.current) setWake((w) => w ?? { host, id: ++wakeId.current });
    }, () => {});
    return () => {
      p.then((un) => un());
    };
  }, [notify]);
  const clearWake = useCallback(() => setWake(null), []);
  useEffect(() => { if (open) setWake(null); }, [open]);

  useEffect(() => {
    const p = api.onConfirmExit(() => setConfirmExit(true));
    return () => {
      p.then((un) => un());
    };
  }, []);

  const lock = useCallback(() => {
    toAccess();
    api.lock().catch(() => {});
  }, [toAccess]);

  return (
    <LazyMotion features={domMax} strict>
      <MotionConfig reducedMotion={prefs?.settings.reduceMotion ? "always" : "user"}>
        {open ? (
          <div className="screen">
            <VaultScreen onLock={lock} notify={notify} />
          </div>
        ) : (
          <Access wake={wake} onWakeDone={clearWake} onUnlocked={(_, from) => startWipe("open", from)} />
        )}
        <PixelWipe
          run={wipe}
          onCovered={() => setOpen(wipe?.kind === "open")}
          onDone={() => setWipe(null)}
        />
        <Dock show={!!toast}>
          <m.div className="toast" role="status" layout transition={{ layout: glide }}>
            <m.span key={toastShown ?? ""} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={ease}>{toastShown}</m.span>
          </m.div>
        </Dock>
        <Dock show={confirmExit} z={25}>
          <div className="confirm" role="alertdialog" aria-label={t.settings.confirmTitle}>
            <b>{t.settings.confirmTitle}</b>
            <button className="pill" onClick={() => setConfirmExit(false)}>{t.settings.confirmCancel}</button>
            <button className="pill solid" onClick={() => api.quit().catch((e) => notify(errorText(e)))}>{t.settings.confirmClose}</button>
          </div>
        </Dock>
      </MotionConfig>
    </LazyMotion>
  );
}
