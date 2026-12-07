# amaze GUI: design direction and UX spec

Status: proposal for review (#91). GUI implementation issues (#96 to #106) follow
this document once it is agreed.

## What the app is for

amaze shows how procedural maps come to be. People pick a generator, watch it
carve, change a parameter, and compare. The primary job is **seeing an
algorithm work**; exporting a map is secondary. So the canvas is the product, and
every other surface exists to steer or explain it.

Audience: game developers choosing a generator, students learning the
algorithms, and people who enjoy watching mazes grow. It must work on a laptop,
in a browser tab (WASM, GitHub Pages) and on a phone.

## Identity: the drafting table

The app chrome looks like a cartographer's drafting table: navy ink on cool
vellum, thin ruled edges, and a single highlighter that marks what matters right
now (the solution path, the focused control, the playhead). The maps themselves
are rendered in a *map theme* (TRON neon, GTA2, blueprint, ink), which is
independent of the chrome, so a neon city sits on the same calm table as an ink
labyrinth.

The one memorable thing is the highlighter: it is the only saturated colour in
the chrome, and it always means "this is the route or the current thing". Every
other choice stays quiet.

### Colour tokens (chrome)

| Token | Light | Dark | Use |
|---|---|---|---|
| `vellum` | `#E9EDF2` | `#17202D` | window background, panels |
| `sheet` | `#F7F9FB` | `#1E2938` | raised surfaces: inspector cards, popovers |
| `ink` | `#1F2A44` | `#D6DEE8` | text, icons, strokes |
| `ink-faint` | `#5A6679` | `#8593A8` | secondary text, rulers, disabled |
| `highlighter` | `#F2C230` | `#F2C230` | solution path, focus ring, playhead, selection |
| `frontier` | `#2A9D8F` | `#3FBFAE` | live generation frontier, "running" state |
| `alert` | `#C2413A` | `#E06A60` | errors, unsolvable warnings |

Contrast: `ink` on `vellum` is above 12:1 in both modes; `ink-faint` stays above
4.5:1 for text (light: 4.95:1 on `vellum`, 5.51:1 on `sheet`; dark: 5.26:1 on
`vellum`). The highlighter never carries text; on light vellum it is drawn
with an `ink` outline, so it is not the only cue (colour-blind safe).

### Map themes

Each theme is a palette for map layers (floor, wall, road classes, water, park,
overlay) plus an optional post effect. Themes never restyle the chrome.

- **Blueprint** (default): white lines on `#1D4E89`, grid paper texture.
- **Ink**: `#1F2A44` hatching on paper `#F3EFE6`, walls drawn as brush strokes.
- **TRON neon**: cyan and magenta lines on `#05070D` with bloom.
- **GTA2**: top-down asphalt greys, yellow centre lines, saturated roofs.

### Typography

One family: **Atkinson Hyperlegible** (UI, numbers with tabular figures), with
**Atkinson Hyperlegible Mono** for seeds and CSV-like values only. Chosen for
legibility at small sizes and on projectors, which matters more here than
personality; the personality comes from the highlighter and the maps.

Scale (px, 1.25 ratio): 12 caption, 14 body and controls, 17.5 panel titles,
22 generator name in the inspector. Sentence case everywhere; no all-caps labels.

### Spacing, shape and depth

- 4 px base unit; panel padding 12, control gap 8, section gap 20.
- Radius by hierarchy: 2 px for controls, 6 px for cards and popovers, 0 for the
  canvas and panel edges (they meet the table edge to edge).
- Depth is shown by `sheet` against `vellum` and a 1 px `ink` rule at 12 %
  opacity, not by drop shadows. Popovers get one soft shadow.

### Motion

- Motion answers actions only. Panels slide 160 ms ease-out; popovers fade
  120 ms; zoom eases 200 ms towards the cursor; inertial pan decays over 300 ms.
- Generation animation is content, not decoration, and its speed is user
  controlled (timeline).
- `prefers-reduced-motion` (web) or the in-app toggle disables easing, inertia
  and bloom pulses; animation then steps without tweening.

## Layout

Canvas first. Panels are collapsible and float over the table edges, so the map
can always take the whole window.

```
┌──────────────────────────────────────────────────────────────────────┐
│ ▣ amaze   Recursive backtracker · 22 × 19 · seed 1874   ⌘K  ◐  ⤓    │  top bar (36 px)
├────────────┬─────────────────────────────────────────┬───────────────┤
│ Generators │                                         │ Inspector     │
│ ┌────────┐ │                                         │ Recursive     │
│ │thumb   │ │                                         │ backtracker   │
│ └────────┘ │               CANVAS                    │ Width   [22]  │
│ Mazes      │        (map theme, pan, zoom)           │ Height  [19]  │
│  Backtrack │                                         │ Seed  [1874]⟳ │
│  Wilson    │                          ┌───────────┐  │ Topology [□]  │
│ Dungeons   │                          │ HUD       │  │ ─────────     │
│  BSP …     │                          │ dead ends │  │ How it works  │
│ Cities     │                          │ river …   │  │ (explainer)   │
│  Blocks …  │                          └───────────┘  │               │
├────────────┴─────────────────────────────────────────┴───────────────┤
│ ◀◀ ▶ ▶▶  ──────────●────────────────  step 412 / 1199   1×  ◎ loop  │  timeline (56 px)
└──────────────────────────────────────────────────────────────────────┘
```

- **Left, generator browser** (240 px, collapsible): grouped by kind (mazes,
  dungeons, caves, cities, constraint); each entry has a live 48 px thumbnail
  rendered from a fixed seed. Search filters as you type.
- **Right, inspector** (280 px, collapsible): parameters from the generator
  registry (#93), then an explainer card with a short description and the
  reference link. Parameter changes regenerate live (debounced 150 ms).
- **Bottom, timeline**: play, pause, step, speed, scrub, loop; the playhead uses
  the highlighter. Hidden for generators without steps.
- **HUD**: floating at the canvas's bottom right, metrics from `stats::Texture`,
  chokepoints and isovists; toggled with `H`. Every metric shows a label taken
  from its doc comment, never the raw field name, and no label reuses a generator
  parameter's name. For `stats::Texture`: `dead_end_ratio` is "Dead ends" (share
  of cells), `river` is "Corridor run" (mean run length in cells, so it cannot be
  confused with a generator's river setting), `branching` is "Branch points"
  (share of cells) and `turns_per_step` is "Turns per step".
- **Top bar**: current generator, size and seed (click the seed to copy a share
  link, #104), command palette, theme switch, export.

Narrow screens (under 720 px): panels become bottom sheets; the timeline stays
docked; the generator browser opens from the top bar. See `mockup-mobile.svg`.

## Interaction map

| Action | Mouse / trackpad | Keyboard | Touch |
|---|---|---|---|
| Pan | drag with left or middle button | arrows | one-finger drag |
| Zoom | wheel towards cursor | `+` / `-`, `0` fit | pinch |
| Pick start / goal | click / shift-click a cell | `S` / `G` at hover | long press, then choose |
| Regenerate | `⟳` next to seed | `R` (new seed), `Shift+R` (same seed) | `⟳` |
| Play / pause | timeline | `Space` | timeline |
| Step | timeline | `,` / `.` | timeline |
| Command palette | top bar | `Ctrl/⌘+K` | top bar |
| Toggle panels | edge handles | `[` / `]`, `H` for HUD | swipe sheets |
| Undo / redo seed and params | — | `Ctrl/⌘+Z`, `Shift+Ctrl/⌘+Z` | — |

Existing interactions (pan, zoom, start and end picking) keep working throughout
the overhaul.

## Copy

Plain, sentence case, named by what users see: "Seed", "Show solution",
"Export map". Errors say what happened and what to do: "No path from start to
goal. Pick a goal in the same region, or add loops." Empty canvas: "Pick a
generator on the left to draw your first map."

## Accessibility

AccessKit labels on every control; visible highlighter focus ring; full keyboard
operation; contrast as above; reduced motion respected; overlays never rely on
colour alone (solution path is a thick line, dead ends get a dot glyph).

## Mockups

- `mockup-desktop.svg`: 1440 × 900, blueprint theme, mid-animation.
- `mockup-mobile.svg`: 390 × 844, inspector as a bottom sheet.

## Open questions for review

1. Atkinson Hyperlegible as the only UI family, or a more characterful display
   face for the generator name?
2. Blueprint as the default map theme, or ink?
3. Should the generator thumbnails animate on hover (costly on the web)?
