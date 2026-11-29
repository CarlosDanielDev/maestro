# paper-ds — TUI mock extractor for the Paper design system

Lives in the maestro repo at `tools/paper-ds/`. The scripts only read
`docs/design-system/index.html` and write git-ignored outputs (`out/`,
`compose-out/`, `.tmp/`, the PNG folders); nothing here edits repo code.
The one exception is `presplit/split7.py`, which writes `<mock-id>/`
folders under the current directory.

## What it does

`extract.py` opens `docs/design-system/index.html` in headless Chrome Canary
(the mocks are drawn by JS, so the raw HTML has no text), then writes one JSON
file per terminal mock to `out/`:

- 113 spec mocks (`<pre data-spec=...>`), for example `out/panels.json`
- 25 screen mocks at the default breakpoint, `out/screen.<name>.wide168.json`
- 25 screen mocks at Compact 88, `out/screen.<name>.compact88.json`
  (the script clicks "Compact 88" in every screen demo before it dumps the DOM)
- `out/_index.json`: every id, variant, cols × rows, section number, and
  `untokenized_classes` (CSS classes with no token mapping; empty today)

Each JSON file holds: `id`, `variant`, `section` {id, num, title}, `cols`,
`rows`, and `lines[].spans[]` = {text, fg, bg, bold, dim, italic, underline,
reverse}. `fg` and `bg` are **Paper token names** (for example
`--color-accent-warning`), never hex. The class → token table is at the top of
`extract.py` (`FG`, `REV`, `BG`).

## Prerequisites

- **Python 3** — every script.
- **Pillow** — `pip install pillow`; `render_grid.py` and `verify.py` import PIL.
- **Google Chrome Canary** — `extract.py` drives it headless (the mocks are
  drawn by JS, so a plain HTML read sees nothing).
- **JetBrains Mono TTFs** — `render_grid.py`/`verify.py` expect
  `JetBrainsMono-Regular.ttf`, `JetBrainsMono-Bold.ttf`,
  `JetBrainsMono-Italic.ttf` and `JetBrainsMono-BoldItalic.ttf` in
  `tools/paper-ds/fonts/` (the `@font-face` in `render_grid.py`). Get them
  from the official JetBrains releases: `github.com/JetBrains/JetBrainsMono`
  releases. They are **not committed** to this repo. Without them
  `render_grid.py` falls back **silently** to the system monospace font — no
  error is printed — and the reference PNGs it writes are wrong.

## Re-run (when index.html changes)

```sh
cd tools/paper-ds           # from the repo root
cp -R out out.prev          # keep the old run to diff against
python3 extract.py          # ~1 min; needs Google Chrome Canary installed
diff -r out.prev out        # what changed in the design
```

Options: `--src <path to index.html>` and `--out <dir>`.

## Turn one mock into Paper markup

```sh
python3 paperize.py out/panels.json --name "panels" > /tmp/panels.html
```

For big mocks write in parts: `--empty` prints the Terminal frame with no
rows (write it once), then `--rows 0:20`, `--rows 20:40`, … print bare row
frames to insert into it (`insert-children`).

Prints write_html markup for a "Terminal" frame (one frame per row, one text
run per background, fixed cell widths, colours only as `var(--token)`).
**Known blocker:** see CONTINUE.md. Box-drawing and other non-ASCII glyphs do
not render at cell width in Paper, so this output is not yet usable for
mocks with borders.

## `presplit/split7.py` — the Paper glyph fix

Paper renders box-drawing glyphs wider than one cell, so borders smear. This
script post-processes `compose-out` parts before they go into Paper: runs of
box-drawing characters (`┏┳╋`…) and `━` runs are split into one 8 px-wide
div per cell, and Panel parts get the `--font-term` font style.

```sh
cd tools/paper-ds                       # from the repo root
python3 compose.py                      # compose-out/ must exist first
python3 presplit/split7.py panels screen.home.wide168
```

Reads `tools/paper-ds/compose-out/<mid>/` by default (`--root <dir>`
overrides) and writes the fixed parts to `<mid>/` folders **under the
current directory** — run it from a scratch dir, or the `<mid>/` folders
land wherever you happened to be.

## Files

| Path | What |
|---|---|
| `extract.py` | index.html → `out/*.json` |
| `paperize.py` | one JSON → Paper write_html markup (superseded by compose.py) |
| `compose.py` | JSON → component-based Paper markup in ≤ 19.5 KB parts + Kit (see COMPOSE.md) |
| `verify.py` | rebuilds compose output from its parts in Chrome and pixel-diffs it against the grid PNGs |
| `render_grid.py` | JSON → exact-grid reference PNGs (`../paper-ds-png-grid/`) |
| `presplit/split7.py` | compose-out parts → glyph fix for Paper: box-drawing runs split into 8 px cells, `--font-term` on Panel parts. Writes `<mock-id>/` under the current directory |
| `out/` | latest extraction |
| `fonts/` | full JetBrains Mono TTFs (official GitHub repo; includes box-drawing glyphs). Not committed: fetch once into `fonts/` — `JetBrainsMono-Regular/Bold/Italic/BoldItalic.ttf` from the `JetBrains/JetBrainsMono` repo. Only `render_grid.py`/`verify.py` need them |
| `CONTINUE.md` | status and plan for the next agent |
| `../paper-ds-png/` | PNG backups of every mock currently placed in Paper |
