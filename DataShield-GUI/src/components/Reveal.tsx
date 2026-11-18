import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { AnimatePresence } from "motion/react";
import * as m from "motion/react-m";
import { ease, glide } from "../motion";

// Size changes never jump: blocks that appear or disappear grow and shrink
// their height (glide spring) while their content fades (ease 220 ms).
// MotionConfig turns both into the short linear move under reduced motion.

const grow = { height: glide, opacity: ease };

/** Show/hide a block: height 0 <-> auto, with a fade. */
export function Reveal({ show, children, className, as = "div" }: { show: boolean; children: ReactNode; className?: string; as?: "div" | "li" }) {
  const C = as === "li" ? m.li : m.div;
  return (
    <AnimatePresence initial={false}>
      {show && (
        <C
          key="reveal"
          className={`reveal${className ? " " + className : ""}`}
          initial={{ height: 0, opacity: 0 }}
          animate={{ height: "auto", opacity: 1 }}
          exit={{ height: 0, opacity: 0 }}
          transition={grow}
        >
          {children}
        </C>
      )}
    </AnimatePresence>
  );
}

/** A box whose height follows its content: when the content swaps or grows,
 *  the box glides to the new height instead of snapping. */
export function AutoHeight({ children, className, deps }: { children: ReactNode; className?: string; deps?: unknown }) {
  const inner = useRef<HTMLDivElement>(null);
  const [h, setH] = useState<number | "auto">("auto");
  useLayoutEffect(() => {
    const el = inner.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setH(el.offsetHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, [deps]);
  return (
    <m.div className={`autoh${className ? " " + className : ""}`} initial={false} animate={{ height: h }} transition={{ height: glide }}>
      <div ref={inner}>{children}</div>
    </m.div>
  );
}

/** The last non-null value, so a block that folds away keeps its content
 *  while it shrinks. */
export function useLast<T>(v: T | null | undefined): T | null {
  const r = useRef<T | null>(null);
  if (v !== null && v !== undefined) r.current = v;
  return r.current;
}

/** Bottom-centre bars (toast, confirm): rise in, fall out, and glide to a new
 *  width when their text changes. */
export function Dock({ show, children, z = 20 }: { show: boolean; children: ReactNode; z?: number }) {
  return (
    <AnimatePresence>
      {show && (
        <m.div key="dock" className="dock" style={{ zIndex: z }} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 8 }}
          transition={ease}>
          {children}
        </m.div>
      )}
    </AnimatePresence>
  );
}
