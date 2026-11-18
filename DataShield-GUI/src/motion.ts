// Named motion presets (MARKET.md round 4, "Motion tokens"). CSS-only moves
// use the matching variables in styles/tokens.css (--dur-tap, --dur-ease).
import type { Transition } from "motion/react";

export const EASE = [0.2, 0.8, 0.2, 1] as const;

/** hover tints, press scale, copy feedback */
export const tap: Transition = { duration: 0.12, ease: EASE };
/** fades, fields appearing, chip changes */
export const ease: Transition = { duration: 0.22, ease: EASE };
/** vault to centre, shared element row -> detail (~0.55 s, no overshoot) */
export const glide: Transition = { type: "spring", stiffness: 170, damping: 26, mass: 1 };
/** unlock card -> full window, container resizes (~0.7 s) */
export const morph: Transition = { type: "spring", stiffness: 120, damping: 22, mass: 1 };
/** what every move becomes under prefers-reduced-motion */
export const reduced: Transition = { duration: 0.16, ease: "linear" };

/** idle float: sine, 7-11 s per axis, 4-7 px, rotation <= 0.6 deg */
export const drift = { periodMin: 7, periodStep: 1.7, ampMin: 5, rotate: 0.6, parallax: 8 } as const;

/** wrong password: damped, 3 cycles, 10 px, 380 ms */
export const shake = {
  x: [0, -10, 9, -6, 4, -2, 0],
  transition: { duration: 0.38, ease: [0.36, 0.07, 0.19, 0.97] } as Transition,
};

/** stagger between detail fields */
export const STAGGER = 0.02;
