# COMPOSE — component-based Paper markup for the TUI mocks

`compose.py` replaces `paperize.py`. It reads `out/<id>.json`, finds the
components in the character grid, and writes Paper `write_html` markup where
every component is its own named frame. `verify.py` proves the output matches
the grid PNGs pixel for pixel. Both run offline. They make **no Paper calls**.

## Run

```sh
cd tools/paper-ds                        # from the repo root
python3 compose.py                       # all 163 mocks + the Kit -> compose-out/  (~5 s)
python3 compose.py screen.home.wide168   # some mocks (the Kit still uses stats from every mock)
python3 verify.py --jobs 8               # JetBrains Mono check vs ../paper-ds-png-grid/ (~2 min)
python3 verify.py --mode menlo --jobs 8  # the Paper markup as shipped (Menlo), see below
```

`compose.py` options: `--font` (CSS font-family value, default
`var(--font-term)`), `--letter-spacing` (default `-0.0019em`, the Menlo value),
`--block-font` (default `Menlo`), `--max-bytes` (default 19456), `--no-kit`.

Output in `compose-out/`:

| Path | What |
|---|---|
| `<id>/part-NN.html` | Paper writes, each ≤ 19 456 bytes. `part-00` is the empty shell |
| `<id>/manifest.json` | parts (file, bytes, mode, parent, parent_path, components), node count, component list, problems |
| `<id>.html` | the whole screen in one piece (for reading, not for Paper) |
| `kit.html`, `_kit/` | the Kit, whole and in parts. `_kit/kit-recs.json` = the synthetic mocks the Kit is made from |
| `summary.json` | component counts across all mocks |
| `verify-jbm.json`, `verify-menlo.json` | per-mock result: max diff, % pixels changed, parts, pass |
| `_verify/<mode>/` | got / ref / diff PNGs, only for mocks that fail (empty today) |

## Component model

| Component | How it is found | Layer name |
|---|---|---|
| Terminal | one per mock | `Terminal <id>` → child `Grid` (all components sit in Grid) |
| StatusBar | free row starting ` MAESTRO ` or ≥ 50 % `--color-surface-bar` | `StatusBar` |
| TabBar | free row like `  1 Home   2 Dashboard …` | `TabBar` |
| CrumbBar | row 1 of a screen mock when it is not a TabBar | `CrumbBar` |
| Footer | free row of hints (first visible cell is a bold warning key, ≥ 2 keys, muted labels), or the last row of a screen mock | `Footer` |
| Panel | box from corner glyphs, all four sides checked | `Panel/<Variant> · <title>` |
| Row | any other non-empty run of free cells | `Row NN` (NN = grid row) |

Panel variants: `┌┐└┘─│` Inactive, `┏┓┗┛━┃` Focused, `╭╮╰╯` Overlay,
`╔╗╚╝═║` Danger, plain with a dim corner = Disabled. `├ ┤` are allowed on the
sides (separators).

Inside a Panel: `Top` (top edge), `Row 01…` (rows counted from the top edge),
`Bottom`, and nested panels. The top edge holds a `Title` frame (first text
group) and a `Hint` frame (last text group, when there are two or more). The
manifest also records title, hint, title style, border token, col/row/w/h.

Named groups inside any row: `Gauge` (a run of `█▉…▏░` with at least one `░`)
and `StatusChip/<glyph> <token>[ dim]` (one status glyph: `● ◐ ○ ✗ ✓ ✕ ◆ ◇ ⇡ ⊘ ↻ ■`).

Nesting and overlap: a box strictly inside another is its child. A box that
crosses another (a dialog over a dimmed backdrop) stays a sibling. The one
whose glyphs win at the crossing points is on top (drawn later). The box below
loses the covered cells (holes) and its title is read only from what is
visible. This happens in one mock, `screen.guards.compact88` (the bypass
dialog over four dimmed panels); see its manifest `problems`.

Name clashes inside one parent get ` #2`, ` #3`.

### Counts across all 163 mocks

| Type | Count |
|---|---|
| Panel/Inactive | 215 |
| Panel/Focused | 125 |
| Panel/Danger | 23 |
| Panel/Overlay | 21 |
| Panel/Disabled | 10 |
| StatusBar | 56 |
| Footer | 72 |
| CrumbBar | 30 |
| TabBar | 21 |
| Row | 523 |
| StatusChip (glyph boxes) | 1504 |
| Gauge | 218 |

387 panels have a title, 207 a hint, 6 are nested in another panel.

## Markup rules

- Frames only (`div`): `display:flex` rows, `position:absolute` for components
  and panel rows, no margin, grid, table, `display:inline` or spans.
- Component frame: `left = col*8px`, `top = row*16px` (relative to its parent:
  `Grid` or the panel), fixed `width`/`height`. The `Terminal` frame is
  `cols*8 + 24` × `rows*16 + 20` with `padding:10px 12px`, `border-radius:10px`,
  `background:var(--color-terminal-bg)`, `box-sizing:border-box`. `Grid` is
  `cols*8 × rows*16` with `position:relative` (I am not certain Paper needs or
  keeps `position:relative`; it only matters in a browser).
- Each top-level component carries the font itself (`font-family`,
  `font-size:13.33px`, `line-height:16px`, `letter-spacing`,
  `font-variant-ligatures:none`), so a part written later does not depend on
  inherited styles from nodes already in Paper.
- Text: one text node per run of equal style per row, fixed width
  `chars*8px`, `flex-shrink:0`, explicit `color:var(--token)`. Plain spaces join
  the run before them; trailing spaces are cut from the text but kept in the
  width. `white-space:pre` only where a run has leading or double spaces.
- Every glyph outside Latin-1, box drawing (U+2500–257F) and blocks
  (U+2580–259F) gets its own 8px box with `text-align:center`.
- Block runs (`█ ░ ▌ …`) use `font-family:Menlo;letter-spacing:-0.0019em`
  (same as the PNG renderer: separate bars).
- Backgrounds: a frame with `background:var(--token)` around the text nodes.
  It is split where the reference paints a new background over a glyph that
  spills (fallback glyph, box drawing, block, italic). Without that split a few
  pixels differ.
- Colours only `var(--token)`; dim = `color-mix(in srgb, var(--token) 42%, transparent)`.

### Font size and letter-spacing (why 13.33px)

Chrome rounds font sizes to 0.01px, so the old 13.3333px was really 13.33px
(measured: JetBrains Mono 7.998px per char, Menlo 8.0255px). Long runs drifted
up to 0.3px against the per-cell PNGs. Now the markup says `13.33px` (same
result in any engine) and letter-spacing trims the advance to 8px:

| Font | Advance at 13.33px | letter-spacing | Measured per char |
|---|---|---|---|
| Menlo (Paper, `--font-term`) | 8.0255px | `-0.0019em` | 7.99989px |
| JetBrains Mono (offline check) | 7.998px | `0.00015em` | 8.0000px |

Not checked in Paper itself: whether Paper rounds font size and letter-spacing
the same way Chrome does. Check it on the first screen you place (see below).

## Kit

`kit.html` = one frame `Kit` with 12 masters, each a small Terminal built by
the same code path as the screens, so structure and names match:

`Terminal Kit · Terminal`, `· Row`, `· Panel/Inactive`, `· Panel/Focused`,
`· Panel/Overlay`, `· Panel/Danger`, `· Panel/Disabled` (sample title `Title`,
hint `hint`, border and title tokens = the most common real use),
`· StatusBar`, `· TabBar`, `· Footer` (first row of the real spec mocks),
`· StatusChip` (63 chips: every glyph × colour × background seen, dim counts
as a colour), `· Gauge` (most common fill/track tokens).

**Paper has no linked components or instances.** Reuse here means: the same
layer names, the same frame structure and the same tokens as the Kit master.
A change to a Kit master does not spread to screens; a change to a token does.
To reuse a piece by hand, duplicate the Kit node and edit the text.

## Part splitting

Each Paper write must stay under ~20 KB. `part-00` is the shell (`Terminal` +
empty `Grid`, ~400 bytes). Later parts hold whole components and are appended
with insert-children into `parent_path` (a list of layer names from the
Terminal down). A component larger than the limit is written as its frame with
the first rows, and the rest of its rows go into it in the next parts (only
the Kit StatusChip master needs this today).

Per screen: 2–8 parts. Largest by nodes: `screen.agent_graph.wide168`,
7 parts, 790 nodes (121 frames + 669 text). Most parts: `screen.guards.wide168`,
8 parts, 686 nodes. Home Wide 168: 6 parts, 661 nodes. All 163 mocks: 481
parts, ~33 700 nodes. Kit: 7 parts, 325 nodes.

## Verification

`verify.py` rebuilds each mock from its parts in a page (`part-00` first,
then each part appended into the node found by `parent_path`, like a Paper
agent would), with `:root` tokens from `render_grid.py` and the JetBrains Mono
TTFs from `fonts/`. Headless Chrome Canary, 2x, crop, Pillow diff against
`../paper-ds-png-grid/<id>.png`. Pass = identical, or no pixel off by more
than 64/255 and under 0.1 % of pixels touched. Kit masters are checked against
`render_grid.py` pages of the same synthetic mocks; the Kit parts are also
rebuilt in Chrome and compared to `kit.html` (DOM must be equal).

Results (2026-11-27):

| Mode | Checked | Pass | Pixel-identical | Worst |
|---|---|---|---|---|
| `jbm` (vs grid PNGs) | 163 mocks + 12 Kit masters + Kit rebuild | 176/176 | 175 | `guards.spendGate`: max 11/255 on 0.0001 % of pixels (antialiasing) |
| `menlo` (Paper markup, Menlo) | same | 176/176 | 147 | max 49/255 on ≤ 0.0017 % of pixels (antialiasing) |

The `menlo` reference is `render_grid.py`'s page with Menlo in place of
JetBrains Mono (rendered on the fly; there are no Menlo PNGs on disk). It
proves the Paper markup (Menlo + `-0.0019em`) keeps every glyph on the 8px
grid in Chrome. It does not prove Paper renders the same.

## How a Paper agent places a screen

Tool names below are from the Paper MCP tool list; check the exact
`write_html` parameters (insert mode name, target id) in the Paper guide
before the first call. I did not call Paper.

1. **Kit, once.** On artboard `04 Components`: write `compose-out/_kit/part-00.html`
   (the empty `Kit` frame). Then for each later part in
   `_kit/manifest.json`: find the parent by walking `parent_path` with
   `find_nodes` / `get_children` (layer names), and insert the part's HTML as
   children of that node. Screenshot and compare with a render of `kit.html`.
2. **Per screen** (one artboard at a time):
   1. Find the PNG image node for the mock (CONTINUE.md "Node map").
   2. Write `compose-out/<id>/part-00.html` into the same artboard, at the
      PNG's position (a sibling next to or over the PNG node). It creates
      `Terminal <id>` with an empty `Grid`.
   3. For `part-01…` in manifest order: find the node at `parent_path`
      (always `Terminal <id>` → `Grid` → …), insert the part as its children.
      One write per part; each is < 19.5 KB.
   4. `get_screenshot` of the new Terminal and of the PNG node; compare
      (borders meet, columns line up, colours right). On the first screen,
      also check the right edge of a long row (e.g. the StatusBar) for drift:
      if text overruns the cell grid, Paper rounds differently and the
      `letter-spacing` value needs a re-tune (`compose.py --letter-spacing`).
   5. If it matches: `delete_nodes` the PNG node, give the Terminal the old
      layer name if the artboard needs it, `finish_working_on_nodes`.
3. Budget: write_html echoes every created node. A Wide 168 screen is
   ~650–800 nodes across 5–8 writes. Plan about one screen pair (Wide +
   Compact) per agent context.

## Limits and open points

- Paper behaviour is untested offline: absolute positioning inside frames,
  `position:relative` on `Grid`, font-size/letter-spacing rounding, `color-mix`.
- Role detection (StatusBar, TabBar, CrumbBar, Footer) is a heuristic tuned
  on today's mocks. Rows inside panels are never given these roles.
- Glyph spill: a few spill pixels (fallback glyphs wider than a cell) are kept
  to match the PNGs exactly; that is a PNG-renderer artifact, not TUI truth.

## Worker recipe

Exact steps for a fresh worker placing one mock in Paper. Proven on Home
Wide 168 and the Kit (2026-11-27). Work list: CONTINUE.md "Work list".

0. **Once per session:** load the Paper tools (`write_html`, `get_children`,
   `find_nodes`, `get_screenshot`, `get_node_info`, `update_styles`,
   `delete_nodes`, `move_nodes`, `finish_working_on_nodes`), then call
   `get_guide({topic:"paper-mcp-instructions"})`. The Paper file id is not
   stored in this repo. Work on the Paper file the owner has open: the Paper
   MCP tools use it when `fileId` is omitted. If a script needs the id, export
   `PAPER_FILE_ID` locally from the owner's copy (it is in the file's Paper
   link). The repo secret `PAPER_FILE_ID` is write-only — only GitHub Actions
   can read it — so it is not a place to look the id up. Page 1.
   Node ids change between sessions: always look them up by layer name.
1. **Find the target.** `find_nodes` / `get_children` by layer name: the
   artboard (e.g. "02 Home: Mission Control"), then its frame "Screens" (or
   the frame that holds the mock), then the PNG frame for the mock (e.g.
   "home · Wide 168 · Busy"). Note the PNG frame's **parent** and **index**.
2. **Shell.** Write `compose-out/<id>/part-00.html` with mode
   `insert-children` into the **same parent as the PNG frame**. It creates
   `Terminal <id>` with an empty child `Grid`. Note the Grid's node id.
3. **Parts.** For `part-01 … part-NN` in `manifest.json` order: one
   `write_html` per file, mode `insert-children`, target = the node at the
   part's `parent_path` (for screens always `Terminal <id>` → `Grid`; for the
   Kit StatusChip rows `Kit` → `Terminal Kit · StatusChip` → `Grid`). Paste
   the file content **verbatim** (`cat` it, copy it exactly, keep every space
   and every `&#x27;` entity). One file per call.
4. **Never regenerate parts mid-screen.** `compose.py` re-packs part
   boundaries on every run, so a fresh `part-03` may not follow the
   `part-02` already in Paper. If you must re-run `compose.py`, delete the
   whole `Terminal <id>` and start again from part-00.
5. **Compare.** `get_screenshot` of `Terminal <id>` at scale 1, then scale 2
   on 2–3 panels with corners (pick a Focused `┏┓┗┛` panel and a long
   Inactive one). Read `../paper-ds-png-grid/<id>.png` as an image. Check:
   every corner meets its line, columns line up, gauges are separate bars,
   no wrapped text, colours right, right edge of the StatusBar and of long
   borders not past the PNG's. Known, accepted difference: status glyphs
   (`✗ ◐ ⇡ …`) draw in Menlo's shape; same cell and colour.
6. **Fix** only the broken component: `update_styles` on its nodes, or delete
   that one component frame and re-write it from the part file that holds it
   (see `components` in the manifest). Re-check.
7. **Swap.** Only when it matches: `delete_nodes` the PNG frame, then
   `move_nodes` the Terminal to the PNG frame's old index in the same parent.
   No caption needed (the PNG frame's caption goes with it).
8. Check the artboard and any fixed-height frame still fit (a frame can come
   out shorter than the markup says: the Kit StatusChip frame was 1028px
   instead of 1780px and clipped rows; fix with `update_styles` height).
9. `finish_working_on_nodes` with the artboard ids you touched.
10. Update CONTINUE.md "Status" (what is done, any mismatch left).

Lessons and values:

- **white-space:pre on every text run.** Paper's Menlo can be a hair wider
  than the 8px cell; a fixed-width text box without `white-space:pre`
  wrapped to two lines. `compose.py` now puts it on every run (the "only
  where a run has leading or double spaces" rule above is out of date).
- **Letter-spacing:** `-0.0019em` with Menlo at `13.33px` (and on the Menlo
  block runs). No re-tune needed so far: Home Wide 168's right edges match.
- An empty `<div>` spacer becomes a Paper "Rectangle" node. That is fine.
- **Budget:** a Wide 168 screen is ~650–800 nodes in 5–8 writes, and every
  `write_html` echoes all created nodes back, so the context fills fast.
  Plan **1–2 screens per worker** (a Compact 88 is about half a Wide 168).
  Node and part totals per artboard are in CONTINUE.md "Work list".
