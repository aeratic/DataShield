# Round 4: market analysis and motion proposal

Owner feedback: "sembra troppo scontato e semplice"; item detail reads as a card inside a card; the vault picker should feel alive: vaults float, the chosen one glides to the centre and asks for the password. Mouse-first, fluid, Aeratic, not a 1Password clone.

## 1. Findings

### a) Vault selection and unlock
| App | What it does | Rule to take |
|---|---|---|
| 1Password 8 | Single lock screen; account list only when several accounts; unlock button position shifts with account count; animated logo that "half opens" while waiting for biometrics. Users complain about window jump and inconsistent lock animation. [1][2] | The lock mark itself animates as the progress indicator. Never move the window; animate inside it. |
| Bitwarden desktop | Plain form: email, master password, button. No identity, no motion. | Counter-example: functional but "scontato". |
| Proton Pass | Brand-violet gradient, centred card, account switcher in a dropdown. | Brand colour carries the screen; switcher hidden until needed. |
| Apple Passwords (macOS 15+) | Big centred glyph, one field, Touch ID first; everything else hidden until unlocked. | One decision per screen. Content blurs and fades in only after unlock. |
| Dashlane / Keeper | Centred card on a dimmed hero; Keeper uses a split screen with marketing. | Avoid marketing panes in a desktop vault. |
| Strongbox / KeePassXC | Database list as a table (recent files); unlock opens a sheet over it. | List of vaults = files; good fact (path, last opened) but zero delight. |

Gap in the market: nobody treats the vault picker as a spatial object. Everybody uses a list or a dropdown. A "floating vaults" picker is distinctive and fits Aeratic's pixel-wave identity.

### b) Motion systems worth stealing
- **Apple springs**: SwiftUI's default is a critically damped spring, response 0.55 s, damping fraction 1.0; `snappy` has a small bounce, `smooth` none [3]. Rule: UI moves are critically damped or with bounce <= 0.15; bounce only on direct manipulation.
- **Linear**: 150-200 ms opacity+translate for lists, no bounce, everything interruptible; motion confirms, never decorates.
- **Raycast / Arc**: shared-element transitions (the thing you click becomes the next screen). Arc's "Little Arc" grows from its source. Rule: the clicked object must be the one that travels.
- **Things 3**: an item opens in place, the list around it recedes (scale 0.98, opacity down). Rule: depth by receding the context, not by adding shadows.
- **Family wallet**: everything is one continuous surface that morphs height/width with springs; sheets resize to content. Rule: morph containers, don't swap them.
- **Motion (Framer Motion)**: `layoutId` shared-layout animations, FLIP under the hood; springs ~stiffness 300 / damping 30 as a common base [4][5].

### c) Avoiding "card in a card"
- Linear, Things, Apple Notes: the list is flat (no row borders); hover is a 5-7 % tint with r10; selection is a stronger tint, not a raised card.
- 1Password 8 detail: fields sit directly on the pane separated by hairlines; only the item header has identity (icon, title).
- Rule: **one elevation per pane**. A surface may contain hairline-separated groups, never another bordered and shadowed box. Use dividers or spacing, not borders, inside a raised surface.

### Clichés to avoid
Glassmorphism on every layer; floating particle fields; neon gradients; perpetual bouncy springs; parallax that moves more than ~10 px; 3D card tilt; blur > 20 px on full screens (also expensive in WebKit/WebView2).

## 2. Proposal for DataShield

### Access screen
- Sand background, the Aeratic pixel-wave at ~35 % opacity, slowly drifting (60 s loop) like the site.
- Header: DataShield mark top-left, tiny key "SCEGLI UN VAULT" centred above the cards, title in Archivo 900.
- Vaults are 3-5 tactile tiles (220x260, r22, paper surface, one shadow), each with a big monogram on its own brand colour (plum, ink, gold), name, item count, last opened in mono.
- Idle: each tile drifts on its own Lissajous path (amplitude 4-7 px, period 7-11 s, rotation <= 0.6 deg), phase-shifted so they never move in sync. Mouse parallax: up to 8 px opposite the cursor, depth-weighted, eased with a critically damped spring. Hover: tile lifts 6 px, shadow deepens, the others dim to 0.9.
- Click: the chosen tile glides (spring, "glide") to the centre and grows to a 360 px unlock card; siblings scale to 0.86, fade to 0.0 and blur 4px as they retreat to their sides. The monogram shrinks and moves top-left of the card, name stays; the password field and "Sblocca" pill fade-up 80 ms after the glide settles. A small "Altri vault" ghost link brings everything back (reverse glide).
- Wrong password: horizontal shake (damped, 3 cycles, 10 px, 380 ms), field border in wine, message below. No modal.
- Correct password: the button turns into a progress ring, then the card expands to fill the window (r22 -> window) while its content cross-fades into the vault screen; the wave fades out.

### Vault screen
- Sidebar and list are flat on the background (no borders); only the **detail pane** keeps one surface (paper, r18, one shadow).
- Inside the detail pane the fields become hairline-separated rows on the same surface (no inner bordered box); copy/reveal buttons appear on row hover, always visible on keyboard focus.
- List rows: hover tint 6 %, selected = 10 % tint + 2 px plum left bar; no shadow.
- List -> detail: the selected row's monogram and title share a `layoutId` with the detail header and travel (glide-fast); detail fields stagger in 20 ms each, opacity + 6 px rise.

### Motion tokens
| Token | Value | Use |
|---|---|---|
| `tap` | 120 ms, `cubic-bezier(.2,.8,.2,1)` | hover tints, press scale 0.98, copy feedback |
| `ease` | 220 ms, `cubic-bezier(.2,.8,.2,1)` | fades, fields appearing, chip changes |
| `glide` | spring stiffness 170, damping 26, mass 1 (~0.55 s, no overshoot) | vault to centre, shared-element row -> detail |
| `morph` | spring stiffness 120, damping 22 (~0.7 s) | unlock card -> full window, container resizes |
| `drift` | sine, 7-11 s per axis, amp 4-7 px | idle float only; pauses when the window is hidden |
| `shake` | 380 ms, damped sine 3 cycles, 10 px | wrong password |

Reduced motion: drift and parallax off, glide/morph become 160 ms opacity cross-fades, shake becomes a static wine border + message.

### Libraries
- **Motion (framer-motion) for React**: verdict **yes** for the GUI. `layoutId` gives the tile -> unlock card and row -> detail shared transitions for free, springs are interruptible, `useReducedMotion` built-in. Use `LazyMotion` + `m` + `domAnimation` to keep the cost ~5 kB instead of ~34 kB [5].
- **CSS only**: keep for hover/tap/fade (`tap`, `ease`); not enough for interruptible springs and shared elements.
- **react-spring**: excellent physics but no shared-layout primitive; more code for the same result. Not recommended.
- Tauri note: WKWebView (macOS) and WebView2 handle transforms/opacity on the GPU; avoid animating `filter: blur` on large areas and `box-shadow` (animate a pseudo-element's opacity instead).

## Sources
1. 1Password 8.7 release notes: https://releases.1password.com/mac/8.7
2. 1Password community, window jump on unlock: https://1password.community/discussion/comment/645056
3. Apple, SwiftUI `Animation.default`: https://developer.apple.com/documentation/swiftui/animation/default.md
4. Motion, layout animations: https://motion.dev/docs/react-layout-animations
5. Framer Motion: layout, exits and when CSS wins: https://uithings.com/framer-motion
