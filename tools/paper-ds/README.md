# paper-ds — TUI mock extractor for the Paper design system

Lives in the maestro repo at `tools/paper-ds/`. The scripts only read
`docs/design-system/index.html` and write git-ignored outputs (`out/`,
`compose-out/`, `.tmp/`, the PNG folders); nothing here edits repo code.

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

## Files

| Path | What |
|---|---|
| `extract.py` | index.html → `out/*.json` |
| `paperize.py` | one JSON → Paper write_html markup (superseded by compose.py) |
| `compose.py` | JSON → component-based Paper markup in ≤ 19.5 KB parts + Kit (see COMPOSE.md) |
| `verify.py` | rebuilds compose output from its parts in Chrome and pixel-diffs it against the grid PNGs |
| `render_grid.py` | JSON → exact-grid reference PNGs (`../paper-ds-png-grid/`) |
| `out/` | latest extraction |
| `fonts/` | full JetBrains Mono TTFs (official GitHub repo; includes box-drawing glyphs). Not committed: fetch once into `fonts/` — `JetBrainsMono-Regular/Bold/Italic/BoldItalic.ttf` from the `JetBrains/JetBrainsMono` repo. Only `render_grid.py`/`verify.py` need them |
| `CONTINUE.md` | status and plan for the next agent |
| `../paper-ds-png/` | PNG backups of every mock currently placed in Paper |
