# Nolivo design system

What the interface does today. Values live in
[`src/styles/tokens.css`](src/styles/tokens.css); component styles in
[`src/styles.css`](src/styles.css). If this file and the code disagree, fix one.

## Direction

A personal digital home, not a dashboard: living, not managing. Refined, calm,
editorial. Balanced dark, compact density, Midnight Lavender. Capture comes
first; organizing is optional. No streaks, scores or counters that ask to be
kept up.

## Color

Dark is the primary experience. Light is designed separately. The default theme
follows the system; a saved choice (`nolivo.theme`) overrides it.

| Token | Use | Dark | Light |
| --- | --- | --- | --- |
| `--bg` | Application and writing area | `#12111a` | `#f6f4f1` |
| `--sidebar-bg` | Navigation | `#191823` | `#efedf2` |
| `--surface` | Inputs, panels, buttons | `#191823` | `#ffffff` |
| `--elevated` | Dialogs, menus, toasts | `#242230` | `#ffffff` |
| `--hover` | Hover, current page | `#2c2939` | `#e8e5ec` |
| `--border` | Separators | `#343140` | `#e5e0ea` |
| `--border-control` | Edges of inputs | `#736d86` | `#8b8597` |
| `--text` | Primary text | `#f3f0f8` | `#262330` |
| `--text-2` | Secondary text | `#b4afbf` | `#67626f` |
| `--text-3` | Muted text, metadata | `#948ea1` | `#6f6a79` |
| `--accent` | Links, focus, current marker | `#b9a0f6` | `#7658b5` |
| `--rose` | The timeline thread's dot only | `#e7a6c3` | `#c0628e` |
| `--success` `--warning` | Saved; caution | `#a6bdaa` `#e8c58c` | `#3f6c4e` `#855a18` |
| `--error` `--info` | Failure and destruction; reserved | `#e49a9a` `#a8b8e8` | `#a8424a` `#5269a8` |

Primary buttons are `#7658b5` with white text in both themes (`--action`, with
hover and active steps). The pale dark-theme lavender is for text and lines.

`src/tokens.test.ts` checks: 4.5:1 for text colors on every background, 3:1 for
input edges, and that the two dark blocks are identical. `--text-disabled` and
`--border` are deliberately exempt.

In light, `--surface` and `--elevated` are the same white: elevation is shown by
border and shadow.

## Typography

| Family | Use |
| --- | --- |
| Inter | Latin interface text |
| IBM Plex Sans Arabic | Arabic, everywhere, including headings |
| Newsreader | Latin headings, entry titles, writing |
| JetBrains Mono | File paths only |

All are bundled. Sizes in px: display 30 (Home greeting only), h1 24, h2 20,
h3 16, body 14, secondary 13, caption 12, micro 11, writing 17, entry title 26.
Arabic raises body to 15, secondary 14, caption 13, micro 12, and loosens line
height (1.65, writing 1.9). No italics: Arabic has none and no italic face is
bundled.

## Space, shape, elevation

- Spacing on 4px: `--s-1` 4, `--s-2` 8, `--s-3` 12, `--s-4` 16, `--s-5` 20,
  `--s-6` 24, `--s-8` 32.
- Heights: button 34, compact 28, mini 24, input 36, nav item 32, toolbar 40.
- Layout: sidebar 224, rail 52, journal list 300, reading measure 44rem.
- Radius: 6 controls, 8 rows and menus, 12 panels and quick capture, 16 dialogs
  and tag pills.
- Separation is by surface step and 1px lines. One shadow, only on things that
  float (dialog, menu, toast).
- Lists are rows, not cards.

## Interaction

| State | Treatment |
| --- | --- |
| Hover | `--hover` fill |
| Active | stronger border; primary buttons darken |
| Selected | lavender tint and border (entry), bar and weight (navigation) |
| Focus | 2px lavender outline; fields also color their border |
| Disabled | `--text-disabled`, no fill |
| Loading | spinner and label |
| Error | message with a retry, or a toast that stays until closed |
| Success | inline "Saved" or a notice with a green edge |

Destructive actions ask first. Cancel has focus, Escape cancels, and the
confirm button names what it does.

## Motion

120ms for hover and focus, 180ms for dialogs, notices and the sidebar, one curve
(`--ease`). 240ms (`--slow`) is defined and unused. With reduced motion, all
transitions and animations are off.

## Components

`Button` (primary, default, quiet, destructive; compact; icon-only needs a
label), `Dialog` (native), `EmptyState` / `LoadingState` / `ErrorState`,
`Sidebar`, `EntryList`. Inputs, selects, textareas, tags, badges, notices and
section headers are CSS classes or element styles, not components. Tooltips are
the native `title`. Icons are Lucide, 14–16px; add `flip-rtl` to directional ones.

## Writing components

- Journal and Notes share one two-pane frame; only the list differs.
- Write/Read is a two-button toggle; the formatting bar shows only in Write.
- Reading mode sets `dir="auto"` on each block; code is always left to right.
- Quick capture is a small modal form: text first, then destination.

## Arabic and RTL

- Use logical properties (`inline-start`), never left or right for layout.
- User text gets `dir="auto"`. In lists it aligns with the interface, so a title
  stays beside its date.
- Empty fields show the placeholder in the interface's direction.
- Date inputs and file paths stay left to right.
- Breakpoints: 52rem window width switches to the rail and one column; 54rem of
  journal width puts Connections beside the writing.

## Decisions challenged

| Earlier proposal | Change | Why |
| --- | --- | --- |
| Dark muted text `#817B8E` | `#948ea1` | 3.8:1 on dialogs |
| Light secondary text `#716C7B` | `#67626f` | 4.4:1 on the sidebar |
| One border color | added `--border-control` | inputs were 1.4:1 |
| Error `#B64B52` | `#a8424a` | 4.4:1 on the sidebar |
| Italic tagline | upright | no italic face; none in Arabic |
| Two taglines | "Your Life. Your Knowledge. Your Archive." only | one identity |
| Arabic at Latin sizes | one step larger | legibility |

## Not built

Custom tooltips, a Markdown editor, user-resizable panes, high-contrast mode.

## Saved pages

The page's own design is shown inside a frame on `--page-surface` (white in both
themes, as a browser would), under a line that says it is a saved copy, with its
address and date. Reader view follows the system's light or dark setting.

## Library

Entry details come first, then file actions, then the viewer. Documents and books
sit on a sheet inside a bordered pane; controls above it use the quiet compact
buttons. A file that cannot be shown always says why and what can still be done.
