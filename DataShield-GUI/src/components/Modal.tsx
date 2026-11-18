import { useEffect, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence } from "motion/react";
import * as m from "motion/react-m";
import { ease, glide } from "../motion";

// A centred sheet over a veil: the surface (r18) glides in and out, the veil
// fades. A click on the veil closes it; the content brings its own Cancel.
export function Modal({ open, onClose, label, className, children }: {
  open: boolean; onClose: () => void; label: string; className?: string; children: ReactNode;
}) {
  useEffect(() => {
    if (!open) return;
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [open, onClose]);
  return createPortal(
    <AnimatePresence>
      {open && (
        <m.div key="veil" className="modal-veil" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={ease}
          onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
          <m.div className={`modal${className ? " " + className : ""}`} role="dialog" aria-modal="true" aria-label={label}
            initial={{ opacity: 0, y: 16, scale: 0.97 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 10, scale: 0.98 }}
            transition={{ ...glide, opacity: ease }}>
            {children}
          </m.div>
        </m.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
