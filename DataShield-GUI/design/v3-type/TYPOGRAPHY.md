# DataShield GUI: typography v3

## Current pairing (Archivo + IBM Plex Mono)
- Good: Archivo is the Aeratic voice (site, wordmark). At 800-900 it is dense and recognisable.
- Flat: Archivo was used for *everything*, including 13-14 px body text. Its grotesk 400 is narrow-ish and mechanical at small sizes on macOS, there is no italic loaded, and every level is "the same face, different weight", so the app reads uniform. Plex Mono is solid but corporate and wide; TOTP codes look like a terminal, not a product.

## Candidates (all SIL OFL 1.1, self-hostable variable woff2)
| | A. Archivo + Instrument Sans + Geist Mono | B. Archivo + Geist + Geist Mono | C. Archivo + Figtree + JetBrains Mono |
|---|---|---|---|
| Brand fit with Aeratic | high: Instrument Sans is a sharper, slightly condensed grotesk that sits next to Archivo without competing | medium: Geist is very "Vercel", neutral, recognisable as someone else's | medium: Figtree is friendly/rounded, softer than the brand |
| Legibility 13-14 px macOS | very good, open apertures, wdth axis | very good | very good |
| Numbers (TOTP) | Geist Mono: tabular, slashed zero, 0/O 1/l/I distinct | same | JetBrains Mono: excellent but wide and "IDE" |
| Italian diacritics | full (latin + latin-ext) | full | full |
| Weight range | text 400-700 + real italic, wdth 75-100 | 100-900, no italic on GF | 300-900 + italic |
| Size (latin+ext, woff2) | Instrument 158 KB (with italic) + Geist Mono 38 KB | ~70 + 38 KB | ~50 + ~90 KB |

Archivo itself stays as the variable font with the width axis (wdth 62-125), so "Archivo Expanded" for kickers comes from the same file (176 KB latin+ext).

## Choice: A
Archivo carries the brand (wordmark, titles, vault names, kickers in semi-expanded caps); Instrument Sans carries reading text with real italics and a crisper rhythm than Archivo 400; Geist Mono gives codes a modern, compact, tabular character with slashed zero. Three voices, one family resemblance (all grotesk), clear hierarchy.

## Roles
| Role | Face | Size / weight / leading | Tracking |
|---|---|---|---|
| Wordmark ÆRATIC (Access bottom signature) | Archivo | 900 19-20px / 1 | -0.01em |
| "by" before the wordmark | Geist Mono | 600 11px | 0.22em |
| Access kicker, field labels, section keys (`--t-label`) | Archivo semi-expanded, uppercase | 600 10.5px / 1.3 | 0.14em |
| Access headline (`--t-display`) | Archivo | 900 30-40px / 1.05 | -0.025em |
| Vault names on cards, sidebar vault (`--t-heading`) | Archivo | 700 16px / 1.25 | -0.01em |
| List header, detail title, settings title (`--t-title`) | Archivo | 800 22px / 1.15 | -0.015em |
| Monograms / tiles / stats | Archivo | 800-900 | -0.02em |
| List row title (`--t-body-strong`) | Instrument Sans | 600 14px / 1.45 | -0.003em |
| Row subtitle, meta, toasts, help text (`--t-small`) | Instrument Sans | 400 12.5px / 1.45 | 0 |
| Field values, notes, settings rows, modals body (`--t-body`) | Instrument Sans (italic for emphasis) | 400 14px / 1.5 | 0 |
| Mono values: password, user/paths (`--t-mono`) | Geist Mono | 400 13px / 1.5, tabular, slashed zero | 0 |
| TOTP (`--t-mono-lg`) | Geist Mono | 500 24px / 1.15, tabular | 0.06em |
| Tech panels, chips, counters (`--t-mono-sm/xs`) | Geist Mono | 400-500 11-12px / 1.4-1.5 | 0 |

Styleboard: `type.html` (light/dark PNGs alongside). Fonts in `public/fonts/` with their OFL texts.
