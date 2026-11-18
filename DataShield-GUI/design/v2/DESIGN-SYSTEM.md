# DataShield design system, v2

One system, three layers: **primitives** (the Aeratic palette, never used directly by components) -> **semantic roles** (what a colour means) -> **component tokens** (toggle, tech panel, switch). Everything is in `tokens.css`; `components.html` shows every piece in both themes. This replaces `design/DESIGN-SYSTEM.md`.

The single idea that links it all: **Aeratic is paper and ink; DataShield is the gold rhombus; Developer mode is the green terminal voice.** Each of the three has one colour and one typeface role, and they never swap.

| Layer | Colour | Type | Where |
|---|---|---|---|
| Aeratic (company) | ink #16202b on sand/paper | Archivo 900 | the Æ mark, About, installer |
| DataShield (product) | gold #d9a828 on night #0f141b | Archivo | rhombus mark, app tile, starred items |
| Developer voice | DataShield green #bad797 on ink | IBM Plex Mono | tech panels, dev chips, dev settings |

## 1. Brand

### The DataShield mark
- A rhombus (a square turned 45 degrees), flat gold, slightly rounded joins. It descends from the TUI icon, where it is drawn in pixels; in the GUI it is a clean vector (`mark.svg`, 24 grid, `currentColor`).
- App tile (`mark-gold-on-ink.svg`): night rounded square on the macOS 1024 grid (824 px, r 185), thin gold rim inset 32 px, rhombus at 42 % of the tile. The rim echoes the TUI frame.
- Gold is unified to the Aeratic site gold **#d9a828** (the TUI's warmer pixel gold is a terminal approximation, not a second colour).
- Sizes: 16 (title bar, menus), 24 (headers), 48 (access screen, About). Below 16 use the tile, never a smaller rhombus. Clear space = half the mark's width on every side.
- Colours allowed: gold on transparent (default), ink `--fg` on transparent (monochrome contexts), gold on night (tile). Never green, never plum, never outlined, never rotated, never with a glow.

### Relation to the Æ mark
- Æ is the maker's signature: it appears once per surface at most, small, in ink (About, footer of Settings, installer). It never sits next to the rhombus at the same size: the product leads, the maker signs.
- Lockup when both are needed: rhombus 24 + "DataShield" Archivo 800 20, and below it "by Aeratic" 11/600 tracked 0.16em in `--fg-3`.

## 2. Colour

Light theme "sabbia" and dark theme "notte" follow the OS (`prefers-color-scheme`); `data-theme` forces one.

| Role | Sabbia | Notte | Use |
|---|---|---|---|
| `--bg-window` | #efe9df sand | #0f141b night | window ground |
| `--bg-side` | #e6dfd2 | #0f141b | sidebar |
| `--bg-surface` | #f7f4ee paper | #16202b | the one raised pane |
| `--fg` / `-2` / `-3` | #16202b / #42505f / #6e747b | paper / 82 % / 58 % | text tiers |
| `--accent` | plum #8a4b5e | green #bad797 | selection, links, focus of meaning |
| `--danger` | wine #670626 | rose #e08a9e | delete, wrong password, secret leaves |
| `--star` / `--mark-gold` | #d9a828 | #d9a828 | favourites, brand mark |
| `--ok` / `--warn` | #3f7a4f / #9a7414 | #9fd3a8 / #e6c25c | status only |
| `--solid-bg` / `-fg` | ink / paper | paper / ink | primary button, toast |
| `--line` / `--line-2` | ink 8 % / 13 % | paper 10 % / 20 % | hairlines / control borders |

**Vault accents** (monogram fills, paper letter on top), all from the Aeratic palette: `--vault-plum` #8a4b5e, `--vault-ink-fill` #16202b (#34465a in notte), `--vault-gold` #b8862a (gold darkened so paper reads on it), `--vault-sea` #3b6b8f (celeste darkened), `--vault-moss` #5d7a5a (green darkened). Assigned by name hash; the user can override.

**Developer accent**: `--dev-accent` is #bad797 in notte; in sabbia the same green is too light for text, so text/icons use #4f6b2e and fills use #bad797 with ink text. Green appears only in Developer mode content, plus the dark-theme accent (which is the same DataShield green: in notte the product already speaks a little like a terminal).

## 3. Typography
Archivo for everything the user reads; IBM Plex Mono for every value a machine produced (ids, paths, hashes, TOTP, ciphers, tokens). Mono is the developer voice.

| Token | Spec | Tracking | Use |
|---|---|---|---|
| `--t-display` | 900 30/1.1 | -0.03em | access screen title |
| `--t-title` | 800 22/1.2 | -0.02em | item and pane titles |
| `--t-heading` | 700 17/1.3 | -0.01em | vault names, section heads |
| `--t-body` | 400 14/1.5 | 0 | default |
| `--t-body-strong` | 600 14/1.5 | 0 | row titles, setting names |
| `--t-small` | 400 13/1.45 | 0 | secondary lines, hints |
| `--t-label` | 600 11/1.3 upper | 0.16em | field keys, section labels |
| `--t-mono` | 400 13/1.5 | 0 | values, paths |
| `--t-mono-sm` | 400 12/1.45 | 0 | tech panel |
| `--t-mono-xs` | 500 11/1.4 | 0 | dev chips, row meta |
| `--t-mono-lg` | 500 22/1.2 | 0.08em | TOTP |

## 4. Spacing
4 px base: `--s-1` 4, `--s-2` 8, `--s-3` 12, `--s-4` 16, `--s-5` 20, `--s-6` 24, `--s-8` 32, `--s-10` 40, `--s-12` 48. Inside a pane use 8 to 16; between panes 24; window gutters 32.

## 5. Radii
| Token | px | For |
|---|---|---|
| `--r-ctl` | 8 | icon buttons, small inputs, select, stepper, monogram 32 |
| `--r-row` | 10 | list rows, inputs 40, hover tints |
| `--r-card` | 14 | vault tiles, monogram 44, unlock field 48, images |
| `--r-panel` | 18 | the raised pane, lightbox |
| `--r-xl` | 22 | unlock card, sheets |
| `--r-pill` | 999 | buttons, chips, toggle, switch, toast |
Nested radius = outer minus padding; never put a larger radius inside a smaller one.

## 6. Elevation
- One raised surface per pane (`--bg-surface` + `--shadow-card`). Everything inside it is flat: separation by hairlines (`--line`) and tints, never another card.
- Floating layers only: toast, menus (`--shadow-float`). Vault tiles on the access screen use `--shadow-tile` / `-hi`.
- The tech panel is an **inset**, not a card: tinted ground `--tech-bg`, a 2 px green left rule, no shadow, no border.

## 7. Components
States for all: rest, hover (tint `--hover` or border to `--fg`), pressed (scale 0.98, `tap`), focus-visible (2 px `--focus` ring, 2 px offset), disabled (opacity 0.4, no hover).

- **Button**: pill. Default 40 px, 0 20, 700 14. Small 32 px, 0 14, 13. `solid` (`--solid-bg`), `ghost` (1 px `--line-2`, hover `--fg`), `danger` (wine/rose outline, hover 8 % tint; solid danger only inside a confirm). One solid button per view.
- **Icon button**: 32 square, r8, icon 20, `--fg-3` -> `--fg` on hover.
- **Segmented toggle (Utente / Sviluppatore)**: 32 px tall pill, 3 px padding, two icon-only segments 40 px wide, icons 18. Track `--seg-bg` with 1 px `--seg-border`. A thumb slides under the selected segment with the `glide` spring (CSS stand-in `--ease-glide` 480 ms). Utente: paper thumb, ink icon. Sviluppatore: thumb turns ink (`--seg-thumb-dev`) and the icon turns green: the only moment green enters the chrome. `role="radiogroup"`, each segment `role="radio"` with `aria-label` "Utente"/"Sviluppatore" and a tooltip with the same word. Placement: top-right of the Access screen (24 px from edges) and as the first row in Settings. The choice persists per device. Reduced motion: 160 ms fade.
- **Input**: 40 px, r10, 1 px `--line-2`, ground `--field-bg`; focus border `--fg` + 3 px `--hover` halo; error border `--danger` + 13 px message below. Unlock field 48 px r14 15 px.
- **Row**: 52 px (items) or 36 px (sidebar), r10, no borders; hover `--row-hover`, selected `--row-sel`. Dev mode adds a right-aligned `--t-mono-xs` meta in `--dev-accent` (kind + short id).
- **Chip**: 22 px pill, 600 11. Neutral, accent, outline, star, `SECRET LEAVES` (wine outline, tracked), `dev` (mono, `--dev-accent-soft`).
- **Toast**: 40 px pill, `--solid-bg`, bottom centre, icon + message + optional ghost action; error variant on `--danger`. Auto-dismiss 4 s; copy toasts show the wipe countdown.
- **Lightbox**: night veil 82 %, image r14 centred with its own shadow, close button 32 round top-right, mono caption (name, size) bottom.
- **Settings rows**: min 56 px, title `--t-body-strong` + hint `--t-small`, control right; hairline between rows. Controls: switch 36x20 (ink on in sabbia, green in notte), select 32 r8, stepper 32 r8 with mono value, text input 32 r8 mono. Any setting that lets a secret leave the app gets the `SECRET LEAVES` chip and a 3 px wine left bar.
- **Tech panel** (Developer mode only): `<dl>` two-column grid, keys `--tech-key`, values `--tech-val`, `--t-mono-sm` (`-xs` on vault tiles), padding 12/14, gap 6/16, ground `--tech-bg`, 2 px green left rule, r8 on the right corners. Lives inside the existing surface, last in reading order. Never a nested card, never a shadow.

### What Developer mode reveals
| Place | Adds |
|---|---|
| Vault tile (Access) | cipher, KDF + params, format version, file name + size |
| Item rows | kind + short id |
| Item detail | field type after each value; tech panel with id, created, modified, kind |
| Settings | "Sviluppatore" group: MCP server, API tokens, logs, export JSON |
User mode never shows mono except for values the user owns (TOTP, paths they chose).

## 8. Iconography
Hand-drawn inline SVG, 24 grid, stroke 1.8, round caps and joins, no fills (except the brand mark). Sizes 20 (in controls) and 24 (headers); 18 inside the 32 toggle. Colour = `currentColor`.

User (Utente):
```svg
<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8.5" r="3.8"/><path d="M4.8 20c.9-3.7 3.8-5.8 7.2-5.8s6.3 2.1 7.2 5.8"/></svg>
```
Developer (Sviluppatore):
```svg
<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 7.5 4 12l4.5 4.5M15.5 7.5 20 12l-4.5 4.5M13.4 5.5l-2.8 13"/></svg>
```

## 9. Motion (from round 4)
| Token | Value | Use |
|---|---|---|
| `tap` | 120 ms `--ease` | hover, press 0.98, copy |
| `ease` | 220 ms `--ease` | fades, chips, panel reveal |
| `glide` | spring 170/26/1 (~0.55 s, no overshoot); CSS `--ease-glide` 480 ms | toggle thumb, vault to centre, row -> detail |
| `morph` | spring 120/22 | unlock card -> window, container resize |
| `drift` | sine 7-11 s, 4-7 px | idle tiles only |
| `shake` | 380 ms, 3 cycles, 10 px | wrong password |
Developer content enters with `ease` (opacity + 4 px rise) while the container morphs its height; it never pops. Reduced motion: no drift/parallax, springs become 160 ms cross-fades, shake becomes a static wine border.

## 10. Accessibility
- Contrast (WCAG): ink on sand 14.6:1, `--fg-2` on sand 7.2:1, `--fg-3` #6e747b on paper 4.6:1 (AA). Paper on night 16.5:1, `--fg-3` notte 58 % ≈ 6.4:1. Plum on paper 6.4:1. Wine on paper 12.9:1, rose on night 7.2:1. Green #bad797 on night 11.9:1; dev text #4f6b2e on paper 5.8:1. Paper on every vault fill ≥ 4.5:1 (gold fill darkened to #b8862a for 3.1:1 large-text only, letter is 900 weight ≥ 14 px bold).
- Focus: 2 px `--focus` (ink / paper) outline, 2 px offset, follows the element radius; never removed.
- Icon-only controls always carry `aria-label` and a tooltip. Colour is never the only signal (secret leaves has text, errors have messages).

## 11. Copy tone
- Italian first, English mirrors it. Short, plain, second person informal (tu), no exclamation marks, no jargon in User mode.
- Verbs on buttons: "Sblocca", "Copia", "Salva", "Elimina vault". Confirmations state the consequence: "Password copiata · si cancella tra 30 s".
- Errors say what and what next: "Password errata. Riprova."
- Developer mode may use technical terms verbatim and lowercase in mono (`argon2id`, `xchacha20poly1305`, ISO timestamps).
- Mode names: Utente / Sviluppatore (EN: User / Developer).
