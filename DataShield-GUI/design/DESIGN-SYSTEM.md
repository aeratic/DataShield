# DataShield GUI design system

Derived from the Aeratic site (`AERATIC/app/globals.css`, `AERATIC/app/[lang]/layout.tsx`). Tokens live in `tokens.css`. Items tagged **[CHOSEN]** have no site equivalent.

## Principles
- Warm paper and ink, not grey SaaS. No new hues: only ink, cream, paper, sand, plum, gold, green, celeste, wine, DataShield green (#BAD797).
- Heavy Archivo titles (900, negative tracking), calm 15px body, tiny tracked keys (11-12px, 600, 0.22em) for labels.
- Pills for actions, soft 10px rows for lists, 2px ink top rule to open a section (site `.dsp-pillar`, `.credo-in`).
- Keyboard first: every primary action shows its key in a `kbd`.

## Theme
- Light: background sand #efe9df, surface paper #f2f0ea, text ink #16202b / #22303f / #42505f, accent plum #8a4b5e.
- Dark: from the DataShield product page `.dsp-dark` and `.term`: background #0f141b, surface #16202b, text paper with 0.82 / 0.62 / 0.45 alpha, accent #BAD797. Primary button inverts to paper on ink (site `.dsp-dark .btn-ink`).
- Status [CHOSEN]: ok/warn are site green/gold darkened for AA on light; danger is wine #670626 (light) and #e08a9e (dark).

## Type
Archivo 400/500/600/700/900, IBM Plex Mono 400/500/600 (Google Fonts). Scale 11/12/13/14/15/17/20/22/26. App body 14px [CHOSEN, site body is 15]. Mono for codes, TOTP, paths, commands.

## Shape and depth
Radii: 999 pill, 4 focus, 6 code/kbd, 8 icon button, 10 row/input, 14 card/avatar large, 18 panel/command box, 22 window. Borders 1px hairline, 2px for section rules and active markers. Shadows: button, menu, window as in tokens. Glass `blur(18px) saturate(1.3)` only on floating layers (toast, menus). Motion: `cubic-bezier(.2,.8,.2,1)`, 150-220ms, honour reduced motion.

## Components
- **Button**: pill, 44px, 0 22px, 15px/700. `btn-ink` primary, `btn-ghost` 1px border. Small [CHOSEN]: 32px, 0 14px, 13px.
- **Icon button**: 6px pad, r8, muted until hover (site `.ibox-copy`).
- **Input** [CHOSEN]: 40px, r10, 1px line, ink border on focus. Unlock password 48px r14.
- **Row** (sidebar, menus): 36px, r10, hover tint 6-7%, active bold + 10% tint (site `.menu-item`).
- **Chip**: 22px pill, 11px/600. Outline status chip from `.doc-status`.
- **Switch** [CHOSEN]: 36x20 pill, ink when on.
- **Secret-leaves flag**: wine outlined pill "SECRET LEAVES" + 3px wine left bar on the row. Mandatory on any setting that lets a secret leave the app.
- **Command box**: `.ibox` style: night surface, r18, tabs with 2px DataShield green underline, copy button.
- **Monogram** [CHOSEN]: r8 32px, 900 weight, paper on a brand color.
- **Icons** [CHOSEN]: site uses hand-drawn inline SVG, no icon library. Use 24-grid, 1.8 stroke, round caps, 16px.

## Layout
Window 1200x760, min 900. Top bar 56px, sidebar 232px, list/detail split 1 : 1.15.
