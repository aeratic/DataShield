import { useCallback, useEffect, useRef, useState } from "react";
import { LazyMotion, MotionConfig, domMax } from "motion/react";
import * as m from "motion/react-m";
import { api } from "./api";
import { Access } from "./components/Access";
import { VaultScreen } from "./components/VaultScreen";

// Activity pings to the Rust idle timer are throttled to one every 20 s.
const HEARTBEAT_MS = 20_000;

export default function App() {
  const [open, setOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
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
    const p = api.onLocked(() => setOpen(false));
    return () => {
      p.then((un) => un());
    };
  }, []);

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

  const lock = useCallback(() => {
    setOpen(false);
    api.lock().catch(() => {});
  }, []);

  return (
    <LazyMotion features={domMax} strict>
      <MotionConfig reducedMotion="user">
        {open ? (
          <m.div className="screen" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.45, delay: 0.05, ease: [0.2, 0.8, 0.2, 1] }}>
            <VaultScreen onLock={lock} notify={notify} />
          </m.div>
        ) : (
          <Access onUnlocked={() => setOpen(true)} />
        )}
        {toast && <div className="toast" role="status">{toast}</div>}
      </MotionConfig>
    </LazyMotion>
  );
}
