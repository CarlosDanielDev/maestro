# CONTINUE — Paper as the TUI design source of truth

Last update: 2026-11-27. Paper file "maestro", Page 1. Rules: no repo edits, no
cargo, no git. Owner method: line-by-line, serial batches. Goal: every mock in
Paper is editable and uses tokens. No PNGs at the end.

## Status

- Done: `extract.py` (163 mocks → `out/*.json`, every colour mapped to a token,
  0 unmapped classes). `paperize.py` (JSON → write_html). README.md.
- Done: PNG backups of every placed mock in `../paper-ds-png/` (165 files).
- Done (offline): `compose.py` — component-based markup (Terminal / StatusBar /
  TabBar / CrumbBar / Footer / Panel ×5 / Row / Gauge / StatusChip), split in
  parts ≤ 19.5 KB, plus `kit.html`. `verify.py` rebuilds every mock from its
  parts and pixel-diffs it: 163/163 mocks + Kit pass, 162 pixel-identical to
  `../paper-ds-png-grid/`. Details: **COMPOSE.md**. `paperize.py` is superseded.
- **Done in Paper (2026-11-27):**
  - **Kit** on 04 Components: all 12 masters, incl. the StatusChip legend
    (all 110 chip rows, `_kit/part-04…07`). The StatusChip frame had shrunk
    to 1028px; it was reset to the markup's 1780px so no row is clipped (the
    Gauge master moved down with it). The 18 PNG spec mocks there are still PNG.
  - **02 Home, Wide 168: editable.** `Terminal screen.home.wide168` sits at
    index 0 of the "Screens" frame; the PNG frame "home · Wide 168 · Busy" is
    deleted. Checked by screenshot (1x + 2x crops) against
    `../paper-ds-png-grid/screen.home.wide168.png`: corners meet their lines,
    columns line up, gauges are separate bars, no wrapped lines, colours match.
    Only difference: status glyphs like `✗` draw in Menlo's shape (the PNG
    uses JetBrains Mono's); same cell, same colour.
  - Home Compact 88 is still the PNG. Every other artboard is still PNG.
- **White-space fix:** Paper's Menlo can be a hair wider than the 8px cell, so
  a text box without `white-space:pre` wrapped. `compose.py` now writes
  `white-space:pre` on every text run. No drift seen after that (right edges of
  the StatusBar and borders match the PNG). Letter-spacing `-0.0019em` needed
  no re-tune.

## Screen variants (owner, 2026-11-27: "also every variation of each screen")

Each screen demo in index.html has a Breakpoint switch (Wide 168 / Regular
120 / Compact 88) and a State/Step/View switch (4–7 options). `extract.py`
now clicks every combination and writes
`out/variant.<screen>.<breakpoint>.<state>.json`:

- **438 variants** (25 screens; Home 12, Session 21, Prompt 15, Project stats 12,
  the others 18 each). All 438 are unique. `variant.<s>.wide-168.<default>` is
  identical to the old `screen.<s>.wide168` (checked for Home, wide and compact).
- The old 163 files are unchanged. `out/` now holds 601 mocks in total.
- Rendered with `render_grid.py` and composed with `compose.py` like the
  others. Check them with `verify.py` (results below, when known).
- Paper layout proposal: one artboard per screen with a grid of its variants.
  Rows = breakpoint, columns = state, each labelled with its combo.
  Wide 168 is 1368px wide, so a screen artboard gets wide (6 states ≈ 6 ×
  1400px). Alternative: one artboard per screen × breakpoint.
- Cost: about 438 × 5 writes ≈ 2,200 Paper writes for the variants alone.
  That needs Paper Pro, or many weeks of free allowance.
- **Not covered yet: mock colour themes.** index.html also switches every mock
  between dark / light / retro / high-contrast / NO_COLOR. In Paper that is a
  token-value swap, not new markup: every mock uses tokens only. Paper tokens
  have no modes, so a theme = a second token set, or a file per theme.
  Needs the owner's call.

## DECISION (lead, 2026-11-27): Menlo, final

- Editable mocks use **Menlo** through the token `--font-term`. Menlo ships
  with macOS, so nobody has to install a font to open the file.
- **Do not switch back to JetBrains Mono**, even after a Paper restart. The
  full JetBrains Mono that was installed in `~/Library/Fonts` is **not
  required** for the Paper file.
- PNG renders (Chrome) still use the full JetBrains Mono from `fonts/`. That
  only matters for re-making PNGs, not for Paper.
- Hold every Paper call until the lead sends "go" (the weekly MCP limit; the
  owner is deciding whether to wait or upgrade).

### First steps on "go" (in order, spend calls sparingly)
1. Delete the leftover "font test" node (inside "Panel ds::panel(...)" on
   04 Components).
2. Optional, one call: apply `png-v4-update.json` so the PNGs in Paper get
   the glyph fix.
3. **Use `compose.py`, not `paperize.py`** (see COMPOSE.md). Write the Kit
   on 04 Components from `compose-out/_kit/` (7 parts, in manifest order).
4. Place ONE screen from `compose-out/screen.home.wide168/` (6 parts:
   `part-00` shell at the PNG's position, then each part inserted into its
   `parent_path`). Screenshot it and compare against the PNG; check a long
   row for drift (letter-spacing). Compare against `../paper-ds-png-grid/`.
   Stop and report.

## Font finding (decided 2026-11-27: use Menlo)

- Paper's "JetBrains Mono" is the Google Fonts build and has **no box-drawing
  glyphs**. Text borders break badly in Paper (tested, screenshot-checked).
- Paper also offers **Menlo** (local macOS font), Fira Code, Source Code Pro,
  IBM Plex Mono and Monaco. SF Mono and DejaVu Sans Mono are not available.
- A side-by-side test in Paper: Menlo draws `┌ ─ ┐ │ ┏ ━ ╔ ═ ╭ ╮` and the
  blocks `█ ░` on its own cell grid, and gauge bars stay separate bars. Fira
  Code also has box glyphs but draws `⊘` and `↻` very wide.
- Even Menlo is off-grid for a few status glyphs (`⏎ ⌃ ⊘ ⣿` came from a
  fallback font; the row ended about 1 cell short over 15 glyphs).
- Decision: token **`--font-term` = Menlo** (created in Paper). Cell = 0.602em
  = **7.83px at 13px**, row 16px. `paperize.py` now uses `var(--font-term)`
  and puts every glyph outside ASCII/Latin, box drawing (U+2500–257F) and
  blocks (U+2580–259F) into its **own 1-cell fixed-width box**
  (`text-align:center`). Every run also has a fixed width, so columns can't
  drift.
- Blocks `█ ░` stay as text in Menlo. That matches the PNG fix: separate bars,
  not merged blocks.
- Not yet screenshot-checked: a full mock rendered by the new `paperize.py`.
  **First job of the next session:** place `out/panels.json` and
  `out/gauges.json`, screenshot them, and compare with the PNGs.

## PNG grid renders — USE THESE (2026-11-27, not yet in Paper)

v4 still had small border defects (owner: "almost all borders misaligned").
Cause: the browser rounds each inline glyph box to a pixel, and the error adds
up along a row, so corners and the vertical line below them were up to ~1px
apart. Fix: `render_grid.py` draws from `out/*.json`. Every character sits in
its own absolutely positioned cell on an integer grid: **cell 8px, row 16px,
font 13.333px** (JetBrains Mono 0.6em = 8px exactly), screenshot at 2x.
Block glyphs `█ ░` use Menlo so stacked bars stay separate. Checked by zoomed
screenshot: `┏`/`┃`, `╔`/`║`, `┐`/`│` meet exactly, on Home and Dashboard.

- PNGs: `../paper-ds-png-grid/` (163 mocks, file = mock id, for example
  `screen.home.wide168.png`). Re-make: `python3 render_grid.py [ids...]`.
- Screen mocks are now 1368×692 (Wide 168) instead of 1336×688. They still
  fit the 1480px artboards (56px padding).
- **To apply in Paper:** `update_styles` with the `updates` array in
  **`png-grid-update.json`** (93 entries; the StatusChip table keeps its v4
  image, since it is a table and not a terminal mock). It replaces
  `png-v4-update.json`.
- `paperize.py` now uses the same grid (cell 8px, font 13.333px, row 16px)
  for the editable version. **Compare editable mocks against
  `paper-ds-png-grid/`**, not v3/v4.

## PNG v4: glyph-cell fix (2026-11-27, superseded by the grid renders)

The owner saw drift on Home (v3): `┐` corners and `│` lines in different
columns. Cause: glyphs missing from JetBrains Mono (`⏎ ▲ ⌃ …`) were drawn by a
fallback font at a different width, so every row that had one shifted. Fix:
before the screenshot, a script wraps every glyph outside ASCII/Latin, box
drawing and blocks in `<i class="cw">` (the mock CSS already makes that a
1ch inline-block). The script is saved as `glyph-cells.js.py`. Checked on Home
by screenshot: corners and verticals line up.

- New PNGs: `../paper-ds-png-v4/` (164 files, same pixel sizes as v3).
- **To apply in Paper:** call `update_styles` with the `updates` array in
  `png-v4-update.json` (93 entries; only the image path changes). Node IDs in
  it were valid on 2026-11-27. If one fails, find the node by its frame's
  layer name. Not applied yet: the Paper limit was still active.
- Same rule for the editable conversion: every off-grid glyph gets its own
  one-cell box (`paperize.py` already does this).

## Paper limit hit (2026-11-27)

Paper answered "Weekly MCP limit reached. It resets in 1 hour. Upgrade to
Paper Pro". Every Paper call fails until it resets.

**Leftover to delete:** a node named **"font test"** inside the
"Panel ds::panel(...)" frame on the "04 Components" artboard. The delete call
hit the limit. Remove it first (find_nodes by name).

Size per mock (new paperize): Home Wide 168 = about 56 KB of markup and about
200 frames (+ text nodes). That is about 19k output tokens for one write_html,
plus the node echo. Plan **2–3 screen mocks per agent context**, or split one
mock into 2–3 writes (rows 0–19, 20–39, …) into the same Terminal frame.

## Earlier blocker note (kept for history)

Paper's "JetBrains Mono" is the Google Fonts build. It has **no box-drawing
glyphs** (`┌ ─ ┐ │ ┏ ━ ╔ ═ ╭ ╮`), and probably not the other terminal glyphs
either (`● ◐ ✗ ⏎ ⌃ █ ░ ⣿ ⊘`). Paper swaps in a fallback font with different
widths. Test: `paperize.py out/panels.json` placed in Paper gave borders that
were badly out of line (horizontals too long, verticals bunched up). The same
markup lines up in Chrome with the full font. So plain text rows can't hold
the cell grid in Paper today.

Options:

- **A (recommended, cheapest):** install the full JetBrains Mono from
  `fonts/` on the owner's Mac (`~/Library/Fonts`), restart Paper, and re-test
  `out/panels.json`. Paper says it reads local fonts too. If a local install
  wins over the Google build, plain text rows work and each mock is about one
  node per row plus one per background run. Needs the owner's OK (a system change).
  Risk: other people opening the file without the font see the broken
  fallback.
- **B (no system change, heavy):** draw the grid from geometry. Detect boxes
  in the JSON (corner chars) → absolute frames with CSS borders (┌ 1px solid
  border-inactive, ┏ 2px border-active, ╭ 1px + radius accent-info, ╔ 3px
  double accent-error). Replace `█`/`░` runs with filled rects. Put every
  remaining non-ASCII glyph in its own 1-cell fixed-width box. Estimate for
  Home: ~350 nodes. Also the only way that is font-proof for everyone.
- C: a mix. Use B for borders and bars (most of the glyphs) and A for the rest.

## Answers for the lead's checklist

- Tokens in markup: inline `style="color:var(--color-accent-warning)"` /
  `background:var(--color-surface-bar)`. Dim = `color-mix(in srgb,
  var(--token) 42%, transparent)` (guide section 2.2). Already used this way on
  every hand-built node. Changing a token in Paper updates those nodes.
- Reuse: the Paper MCP tools have **no component/instance feature**: no
  create_component, no instances. Tool search found nothing like it. Reuse
  means `duplicate_nodes`, or `<x-paper-clone node-id=...>` inside write_html,
  then `set_text_content` / `update_styles`. A clone is a copy, not a link, so
  a change to the source does not spread to the copies. Tokens are the only
  live link.
- Cell size: font 13px, cell 7.8px (JetBrains Mono advance 0.6em), row 16px.

## Plan (Menlo decided; markup from compose.py)

1. Build reusable pieces on "04 Components": write the "Kit" frame from
   `compose-out/_kit/` (Terminal, Row, Panel ×5, StatusBar, TabBar, Footer,
   StatusChip ×63, Gauge). Screens use the same layer names and structure;
   Paper has no linked instances, so tokens are the only live link.
2. Convert by batches of about 5 artboards. Order follows index.html:
   - B1: 04 Components (18 mocks), 02 Home, 02.1, 02.2, 02.3
   - B2: 02.4, 02.5, 02.6, 02.7, 02.8
   - B3: 02.9, 02.10, 02.11, 02.12, 02.13
   - B4: 02.14, 02.15, 02.16, 02.17, 02.18
   - B5: 02.19, 02.20, 02.21, 02.22, 02.23, 02.24
   - B6: add the spec mocks 02.7–02.24 left out earlier (in `out/`, not in Paper yet)
3. Per mock: write `compose-out/<id>/part-00.html` as a sibling right next
   to the PNG node (same parent frame), then insert each later part into its
   `parent_path` (manifest.json). Screenshot both and compare. Then delete the
   PNG node and give the new node the old layer name. Step-by-step: COMPOSE.md.
4. Budget: write_html echoes every created node. Wide 168 screens are
   650–800 nodes in 5–8 writes; Compact 88 about half. Plan about one screen
   pair (Wide + Compact) per agent context, or the 18 Components mocks for
   one agent (`nodes` in each manifest.json).

## Node map (PNG image nodes now in Paper; the image node sits inside a frame named after the mock)

- 04 Components: statusbar, tabs, footers, chips, panels, actionlist,
  attention, fleetTable, gauges, charts, log, toasts, confirm, palette,
  kit.armed, kit.misc, kit.overlays, sizeGuard
- 03 Modifiers, borders & layout: panels
- Every 02.x artboard: "<screen> · default" (Wide 168) and
  "<screen> · Compact 88"; 02.1–02.6 also have one frame per spec mock.

Find nodes by layer name with find_nodes. Node IDs change, so do not trust
old ones.

## Work list

Generated by `python3 worklist.py` (reads `out/_index.json` and
`compose-out/*/manifest.json`; re-run it after `compose.py`). Per line:
artboard, mocks, total parts (Paper writes), total nodes. Theme modes are out
of scope. Done so far: Kit, and `screen.home.wide168` on 02 Home.

### Base artboards (exist in Paper)

- **04 Components** — 18 mocks, 34 parts, 1487 nodes — no compose output: chips (`panels` also on 03; `chips` is the StatusChip table PNG, no grid mock and no compose output; it keeps its v4 image per CONTINUE)
  - `statusbar`, `tabs`, `footers`, `actionlist`, `attention`, `fleetTable`, `gauges`, `charts`, `log`, `toasts`, `confirm`, `palette`, `kit.armed`, `kit.misc`, `kit.overlays`, `sizeGuard`, `panels`, `chips`
- **03 Modifiers, borders & layout** — 1 mocks, 2 parts, 111 nodes
  - `panels`
- **02 Home: Mission Control** — 2 mocks, 9 parts, 916 nodes
  - `screen.home.wide168`, `screen.home.compact88`
- **02.1 Dashboard: operations cockpit** — 6 mocks, 17 parts, 1190 nodes
  - `screen.dashboard.wide168`, `screen.dashboard.compact88`, `dashboard.workList`, `dashboard.pipeline`, `dashboard.prButton`, `dashboard.killConfirm`
- **02.2 Create issue (wizard)** — 6 mocks, 14 parts, 904 nodes
  - `screen.issue_wizard.wide168`, `screen.issue_wizard.compact88`, `issue_wizard.typeToggle`, `issue_wizard.depPicker`, `issue_wizard.reviewStates`, `issue_wizard.createGate`
- **02.3 Create milestone (wizard)** — 6 mocks, 13 parts, 849 nodes
  - `screen.milestone_wizard.wide168`, `screen.milestone_wizard.compact88`, `milestone_wizard.goalsField`, `milestone_wizard.issueRow`, `milestone_wizard.armedCreate`, `milestone_wizard.progress`
- **02.4 Project stats** — 6 mocks, 21 parts, 1821 nodes
  - `screen.project_stats.wide168`, `screen.project_stats.compact88`, `project_stats.kpis`, `project_stats.trend`, `project_stats.risk`, `project_stats.outcomes`
- **02.5 PRD** — 6 mocks, 17 parts, 1239 nodes
  - `screen.prd.wide168`, `screen.prd.compact88`, `prd.sections`, `prd.docstrip`, `prd.confirms`, `prd.states`
- **02.6 Roadmap** — 6 mocks, 20 parts, 1182 nodes
  - `screen.roadmap.wide168`, `screen.roadmap.compact88`, `roadmap.row`, `roadmap.levels`, `roadmap.filter`, `roadmap.history`
- **02.7 Milestone review** — 7 mocks, 21 parts, 1392 nodes
  - `screen.milestone_health.wide168`, `screen.milestone_health.compact88`, `milestone_health.riskRow`, `milestone_health.findings`, `milestone_health.writeBar`, `milestone_health.states`, `milestone_health.healthy`
- **02.8 Issues browser: choosing work for agents** — 6 mocks, 23 parts, 1871 nodes
  - `screen.issue_browser.wide168`, `screen.issue_browser.compact88`, `issue_browser.row`, `issue_browser.preview`, `issue_browser.launch`, `issue_browser.listStates`
- **02.9 Milestones: work a milestone** — 6 mocks, 19 parts, 1399 nodes
  - `screen.milestone_browser.wide168`, `screen.milestone_browser.compact88`, `milestone_browser.msRow`, `milestone_browser.issueRow`, `milestone_browser.preview`, `milestone_browser.plan`
- **02.10 Run a prompt (composer)** — 6 mocks, 18 parts, 1180 nodes
  - `screen.prompt.wide168`, `screen.prompt.compact88`, `prompt.composer`, `prompt.runSettings`, `prompt.launch`, `prompt.history`
- **02.11 Adapt project** — 6 mocks, 17 parts, 1155 nodes
  - `screen.adapt.wide168`, `screen.adapt.compact88`, `adapt.modePicker`, `adapt.runPlan`, `adapt.phases`, `adapt.outcome`
- **02.12 Review PRs** — 6 mocks, 17 parts, 1108 nodes
  - `screen.pr_review.wide168`, `screen.pr_review.compact88`, `pr_review.rows`, `pr_review.mergeGate`, `pr_review.fixDialog`, `pr_review.states`
- **02.13 Status: session views** — 6 mocks, 18 parts, 1388 nodes
  - `screen.session.wide168`, `screen.session.compact88`, `session.header`, `session.switcher`, `session.pause`, `session.states`
- **02.14 Usage: cost, tokens and TurboQuant** — 6 mocks, 19 parts, 1489 nodes
  - `screen.usage.wide168`, `screen.usage.compact88`, `usage.budget`, `usage.quota`, `usage.tq`, `usage.less`
- **02.15 Settings** — 6 mocks, 20 parts, 1678 nodes
  - `screen.settings.wide168`, `screen.settings.compact88`, `settings.fieldRow`, `settings.rail`, `settings.dangerConfirm`, `settings.saveBar`
- **02.16 Teams: entry, Compose, Manage** — 6 mocks, 18 parts, 1210 nodes
  - `screen.team_compose.wide168`, `screen.team_compose.compact88`, `team_compose.card`, `team_compose.shapes`, `team_compose.deleteBlocked`, `team_compose.empty`
- **02.17 Teams: Launch** — 6 mocks, 18 parts, 1044 nodes
  - `screen.team_launch.wide168`, `screen.team_launch.compact88`, `team_launch.teamEntry`, `team_launch.presetCard`, `team_launch.lanes`, `team_launch.cost`
- **02.18 Fleet board** — 6 mocks, 17 parts, 1328 nodes
  - `screen.fleet_board.wide168`, `screen.fleet_board.compact88`, `fleet_board.row`, `fleet_board.titles`, `fleet_board.preview`, `fleet_board.privacy`
- **02.19 Adopt session** — 5 mocks, 14 parts, 878 nodes
  - `screen.adopt_session.wide168`, `screen.adopt_session.compact88`, `adopt_session.row`, `adopt_session.clean`, `adopt_session.confirmLive`
- **02.20 Agent graph** — 6 mocks, 22 parts, 1862 nodes
  - `screen.agent_graph.wide168`, `screen.agent_graph.compact88`, `agent_graph.ladder`, `agent_graph.fileCard`, `agent_graph.teamCard`, `agent_graph.waiting`
- **02.21 Interaction: chat with an agent** — 6 mocks, 18 parts, 1150 nodes
  - `screen.interaction.wide168`, `screen.interaction.compact88`, `interaction.turn`, `interaction.composer`, `interaction.allow`, `interaction.states`
- **02.22 Run loop: queue execution, continuous pause, hollow retry** — 6 mocks, 18 parts, 1198 nodes
  - `screen.run_loop.wide168`, `screen.run_loop.compact88`, `run_loop.row`, `run_loop.decision`, `run_loop.runbar`, `run_loop.hollow`
- **02.23 Diagnostics: gate output, CI error review, call log** — 6 mocks, 18 parts, 1003 nodes
  - `screen.diagnostics.wide168`, `screen.diagnostics.compact88`, `diagnostics.failures`, `diagnostics.sanitize`, `diagnostics.callrow`, `diagnostics.states`
- **02.24 Guards, release notes and small modals** — 6 mocks, 21 parts, 1795 nodes
  - `screen.guards.wide168`, `screen.guards.compact88`, `guards.typedConfirm`, `guards.spendGate`, `guards.healthBar`, `guards.versionRail`

### Variant artboards (NEW — create below the existing rows)

One per screen × breakpoint. States in one row, left → right in this order, each Terminal labelled with its state.

- **02 home · Wide 168 variants** — 4 mocks, 26 parts, 2587 nodes
  - `variant.home.wide-168.busy`, `variant.home.wide-168.first-run`, `variant.home.wide-168.palette-insert`, `variant.home.wide-168.budget-cap-quit`
  - states: Busy → First run → Palette (INSERT) → Budget cap + quit
- **02 home · Regular 120 variants** — 4 mocks, 17 parts, 1655 nodes
  - `variant.home.regular-120.busy`, `variant.home.regular-120.first-run`, `variant.home.regular-120.palette-insert`, `variant.home.regular-120.budget-cap-quit`
  - states: Busy → First run → Palette (INSERT) → Budget cap + quit
- **02 home · Compact 88 variants** — 4 mocks, 14 parts, 1047 nodes
  - `variant.home.compact-88.busy`, `variant.home.compact-88.first-run`, `variant.home.compact-88.palette-insert`, `variant.home.compact-88.budget-cap-quit`
  - states: Busy → First run → Palette (INSERT) → Budget cap + quit
- **02.1 dashboard · Wide 168 variants** — 6 mocks, 28 parts, 2293 nodes
  - `variant.dashboard.wide-168.busy-412-selected`, `variant.dashboard.wide-168.5-restored-prs-armed`, `variant.dashboard.wide-168.kill-407-typed-confirm`, `variant.dashboard.wide-168.cost-sub-view`, `variant.dashboard.wide-168.loading`, `variant.dashboard.wide-168.error-gh-auth-expired`
  - states: Busy · #412 selected → 5 restored PRs · armed → Kill #407 (typed confirm) → Cost sub-view → Loading → Error · gh auth expired
- **02.1 dashboard · Regular 120 variants** — 6 mocks, 23 parts, 1993 nodes
  - `variant.dashboard.regular-120.busy-412-selected`, `variant.dashboard.regular-120.5-restored-prs-armed`, `variant.dashboard.regular-120.kill-407-typed-confirm`, `variant.dashboard.regular-120.cost-sub-view`, `variant.dashboard.regular-120.loading`, `variant.dashboard.regular-120.error-gh-auth-expired`
  - states: Busy · #412 selected → 5 restored PRs · armed → Kill #407 (typed confirm) → Cost sub-view → Loading → Error · gh auth expired
- **02.1 dashboard · Compact 88 variants** — 6 mocks, 19 parts, 1385 nodes
  - `variant.dashboard.compact-88.busy-412-selected`, `variant.dashboard.compact-88.5-restored-prs-armed`, `variant.dashboard.compact-88.kill-407-typed-confirm`, `variant.dashboard.compact-88.cost-sub-view`, `variant.dashboard.compact-88.loading`, `variant.dashboard.compact-88.error-gh-auth-expired`
  - states: Busy · #412 selected → 5 restored PRs · armed → Kill #407 (typed confirm) → Cost sub-view → Loading → Error · gh auth expired
- **02.2 issue_wizard · Wide 168 variants** — 6 mocks, 28 parts, 2307 nodes
  - `variant.issue_wizard.wide-168.basics`, `variant.issue_wizard.wide-168.details-on-invalid`, `variant.issue_wizard.wide-168.blocked-by-filter`, `variant.issue_wizard.wide-168.ai-review-per-section-diff`, `variant.issue_wizard.wide-168.preview-todo-lint`, `variant.issue_wizard.wide-168.preview-armed`
  - states: Basics → Details · ⏎ on invalid → Blocked by · filter → AI review · per-section diff → Preview · TODO lint → Preview · armed ⏎
- **02.2 issue_wizard · Regular 120 variants** — 6 mocks, 20 parts, 1376 nodes
  - `variant.issue_wizard.regular-120.basics`, `variant.issue_wizard.regular-120.details-on-invalid`, `variant.issue_wizard.regular-120.blocked-by-filter`, `variant.issue_wizard.regular-120.ai-review-per-section-diff`, `variant.issue_wizard.regular-120.preview-todo-lint`, `variant.issue_wizard.regular-120.preview-armed`
  - states: Basics → Details · ⏎ on invalid → Blocked by · filter → AI review · per-section diff → Preview · TODO lint → Preview · armed ⏎
- **02.2 issue_wizard · Compact 88 variants** — 6 mocks, 18 parts, 1217 nodes
  - `variant.issue_wizard.compact-88.basics`, `variant.issue_wizard.compact-88.details-on-invalid`, `variant.issue_wizard.compact-88.blocked-by-filter`, `variant.issue_wizard.compact-88.ai-review-per-section-diff`, `variant.issue_wizard.compact-88.preview-todo-lint`, `variant.issue_wizard.compact-88.preview-armed`
  - states: Basics → Details · ⏎ on invalid → Blocked by · filter → AI review · per-section diff → Preview · TODO lint → Preview · armed ⏎
- **02.3 milestone_wizard · Wide 168 variants** — 6 mocks, 20 parts, 1934 nodes
  - `variant.milestone_wizard.wide-168.1-goals-insert`, `variant.milestone_wizard.wide-168.2-references`, `variant.milestone_wizard.wide-168.3-plan-ai-loading`, `variant.milestone_wizard.wide-168.3-plan-review-issues`, `variant.milestone_wizard.wide-168.4-create-armed`, `variant.milestone_wizard.wide-168.4-partial-failure`
  - states: 1 Goals (INSERT) → 2 References → 3 Plan · AI loading → 3 Plan · review issues → 4 Create · armed → 4 Partial failure
- **02.3 milestone_wizard · Regular 120 variants** — 6 mocks, 18 parts, 1229 nodes
  - `variant.milestone_wizard.regular-120.1-goals-insert`, `variant.milestone_wizard.regular-120.2-references`, `variant.milestone_wizard.regular-120.3-plan-ai-loading`, `variant.milestone_wizard.regular-120.3-plan-review-issues`, `variant.milestone_wizard.regular-120.4-create-armed`, `variant.milestone_wizard.regular-120.4-partial-failure`
  - states: 1 Goals (INSERT) → 2 References → 3 Plan · AI loading → 3 Plan · review issues → 4 Create · armed → 4 Partial failure
- **02.3 milestone_wizard · Compact 88 variants** — 6 mocks, 15 parts, 1030 nodes
  - `variant.milestone_wizard.compact-88.1-goals-insert`, `variant.milestone_wizard.compact-88.2-references`, `variant.milestone_wizard.compact-88.3-plan-ai-loading`, `variant.milestone_wizard.compact-88.3-plan-review-issues`, `variant.milestone_wizard.compact-88.4-create-armed`, `variant.milestone_wizard.compact-88.4-partial-failure`
  - states: 1 Goals (INSERT) → 2 References → 3 Plan · AI loading → 3 Plan · review issues → 4 Create · armed → 4 Partial failure
- **02.4 project_stats · Wide 168 variants** — 4 mocks, 25 parts, 2376 nodes
  - `variant.project_stats.wide-168.loaded-30-days`, `variant.project_stats.wide-168.progressive-loading`, `variant.project_stats.wide-168.no-sessions-yet-today`, `variant.project_stats.wide-168.github-unavailable`
  - states: Loaded · 30 days → Progressive loading → No sessions yet (today) → GitHub unavailable
- **02.4 project_stats · Regular 120 variants** — 4 mocks, 22 parts, 1887 nodes
  - `variant.project_stats.regular-120.loaded-30-days`, `variant.project_stats.regular-120.progressive-loading`, `variant.project_stats.regular-120.no-sessions-yet-today`, `variant.project_stats.regular-120.github-unavailable`
  - states: Loaded · 30 days → Progressive loading → No sessions yet (today) → GitHub unavailable
- **02.4 project_stats · Compact 88 variants** — 4 mocks, 15 parts, 1373 nodes
  - `variant.project_stats.compact-88.loaded-30-days`, `variant.project_stats.compact-88.progressive-loading`, `variant.project_stats.compact-88.no-sessions-yet-today`, `variant.project_stats.compact-88.github-unavailable`
  - states: Loaded · 30 days → Progressive loading → No sessions yet (today) → GitHub unavailable
- **02.5 prd · Wide 168 variants** — 6 mocks, 33 parts, 3144 nodes
  - `variant.prd.wide-168.mixed-completeness`, `variant.prd.wide-168.new-goal-insert`, `variant.prd.wide-168.pulled-from-github`, `variant.prd.wide-168.explore-sources`, `variant.prd.wide-168.export-armed`, `variant.prd.wide-168.reset-confirm`
  - states: Mixed completeness → New goal (INSERT) → Pulled from GitHub → Explore sources → Export armed → Reset confirm
- **02.5 prd · Regular 120 variants** — 6 mocks, 21 parts, 1959 nodes
  - `variant.prd.regular-120.mixed-completeness`, `variant.prd.regular-120.new-goal-insert`, `variant.prd.regular-120.pulled-from-github`, `variant.prd.regular-120.explore-sources`, `variant.prd.regular-120.export-armed`, `variant.prd.regular-120.reset-confirm`
  - states: Mixed completeness → New goal (INSERT) → Pulled from GitHub → Explore sources → Export armed → Reset confirm
- **02.5 prd · Compact 88 variants** — 6 mocks, 20 parts, 1661 nodes
  - `variant.prd.compact-88.mixed-completeness`, `variant.prd.compact-88.new-goal-insert`, `variant.prd.compact-88.pulled-from-github`, `variant.prd.compact-88.explore-sources`, `variant.prd.compact-88.export-armed`, `variant.prd.compact-88.reset-confirm`
  - states: Mixed completeness → New goal (INSERT) → Pulled from GitHub → Explore sources → Export armed → Reset confirm
- **02.6 roadmap · Wide 168 variants** — 6 mocks, 33 parts, 2582 nodes
  - `variant.roadmap.wide-168.open-first`, `variant.roadmap.wide-168.expanded-blockers`, `variant.roadmap.wide-168.filtered`, `variant.roadmap.wide-168.cached-refreshing`, `variant.roadmap.wide-168.first-load`, `variant.roadmap.wide-168.refresh-failed`
  - states: Open first → Expanded + blockers → Filtered → Cached + refreshing → First load → Refresh failed
- **02.6 roadmap · Regular 120 variants** — 6 mocks, 27 parts, 1679 nodes
  - `variant.roadmap.regular-120.open-first`, `variant.roadmap.regular-120.expanded-blockers`, `variant.roadmap.regular-120.filtered`, `variant.roadmap.regular-120.cached-refreshing`, `variant.roadmap.regular-120.first-load`, `variant.roadmap.regular-120.refresh-failed`
  - states: Open first → Expanded + blockers → Filtered → Cached + refreshing → First load → Refresh failed
- **02.6 roadmap · Compact 88 variants** — 6 mocks, 26 parts, 1475 nodes
  - `variant.roadmap.compact-88.open-first`, `variant.roadmap.compact-88.expanded-blockers`, `variant.roadmap.compact-88.filtered`, `variant.roadmap.compact-88.cached-refreshing`, `variant.roadmap.compact-88.first-load`, `variant.roadmap.compact-88.refresh-failed`
  - states: Open first → Expanded + blockers → Filtered → Cached + refreshing → First load → Refresh failed
- **02.7 milestone_health · Wide 168 variants** — 6 mocks, 32 parts, 2563 nodes
  - `variant.milestone_health.wide-168.picker-health-overview`, `variant.milestone_health.wide-168.check-running`, `variant.milestone_health.wide-168.findings`, `variant.milestone_health.wide-168.changes-armed-write`, `variant.milestone_health.wide-168.changes-selecting`, `variant.milestone_health.wide-168.write-failed`
  - states: Picker = health overview → Check running → Findings → Changes · armed write → Changes · selecting → Write failed
- **02.7 milestone_health · Regular 120 variants** — 6 mocks, 24 parts, 2078 nodes
  - `variant.milestone_health.regular-120.picker-health-overview`, `variant.milestone_health.regular-120.check-running`, `variant.milestone_health.regular-120.findings`, `variant.milestone_health.regular-120.changes-armed-write`, `variant.milestone_health.regular-120.changes-selecting`, `variant.milestone_health.regular-120.write-failed`
  - states: Picker = health overview → Check running → Findings → Changes · armed write → Changes · selecting → Write failed
- **02.7 milestone_health · Compact 88 variants** — 6 mocks, 19 parts, 1309 nodes
  - `variant.milestone_health.compact-88.picker-health-overview`, `variant.milestone_health.compact-88.check-running`, `variant.milestone_health.compact-88.findings`, `variant.milestone_health.compact-88.changes-armed-write`, `variant.milestone_health.compact-88.changes-selecting`, `variant.milestone_health.compact-88.write-failed`
  - states: Picker = health overview → Check running → Findings → Changes · armed write → Changes · selecting → Write failed
- **02.8 issue_browser · Wide 168 variants** — 6 mocks, 35 parts, 3031 nodes
  - `variant.issue_browser.wide-168.browse-grouped-rendered-preview`, `variant.issue_browser.wide-168.3-selected-queue`, `variant.issue_browser.wide-168.launch-dialog-1189`, `variant.issue_browser.wide-168.launch-already-claimed`, `variant.issue_browser.wide-168.filter-no-results`, `variant.issue_browser.wide-168.loading-from-github`
  - states: Browse · grouped + rendered preview → 3 selected → queue → Launch dialog · #1189 → Launch · already claimed → Filter · no results → Loading from GitHub
- **02.8 issue_browser · Regular 120 variants** — 6 mocks, 27 parts, 2429 nodes
  - `variant.issue_browser.regular-120.browse-grouped-rendered-preview`, `variant.issue_browser.regular-120.3-selected-queue`, `variant.issue_browser.regular-120.launch-dialog-1189`, `variant.issue_browser.regular-120.launch-already-claimed`, `variant.issue_browser.regular-120.filter-no-results`, `variant.issue_browser.regular-120.loading-from-github`
  - states: Browse · grouped + rendered preview → 3 selected → queue → Launch dialog · #1189 → Launch · already claimed → Filter · no results → Loading from GitHub
- **02.8 issue_browser · Compact 88 variants** — 6 mocks, 19 parts, 1495 nodes
  - `variant.issue_browser.compact-88.browse-grouped-rendered-preview`, `variant.issue_browser.compact-88.3-selected-queue`, `variant.issue_browser.compact-88.launch-dialog-1189`, `variant.issue_browser.compact-88.launch-already-claimed`, `variant.issue_browser.compact-88.filter-no-results`, `variant.issue_browser.compact-88.loading-from-github`
  - states: Browse · grouped + rendered preview → 3 selected → queue → Launch dialog · #1189 → Launch · already claimed → Filter · no results → Loading from GitHub
- **02.9 milestone_browser · Wide 168 variants** — 6 mocks, 38 parts, 3208 nodes
  - `variant.milestone_browser.wide-168.browse-v0-33-0-selected`, `variant.milestone_browser.wide-168.issues-status-blockers`, `variant.milestone_browser.wide-168.r-queue-conflicts-explained`, `variant.milestone_browser.wide-168.queue-blockers-deferred`, `variant.milestone_browser.wide-168.launch-dialog-7`, `variant.milestone_browser.wide-168.refresh-one-fetch-failed`
  - states: Browse · v0.33.0 selected → Issues · status + blockers → R · queue, conflicts explained → Queue · blockers deferred → ⏎ · launch dialog (7) → Refresh · one fetch failed
- **02.9 milestone_browser · Regular 120 variants** — 6 mocks, 25 parts, 2509 nodes
  - `variant.milestone_browser.regular-120.browse-v0-33-0-selected`, `variant.milestone_browser.regular-120.issues-status-blockers`, `variant.milestone_browser.regular-120.r-queue-conflicts-explained`, `variant.milestone_browser.regular-120.queue-blockers-deferred`, `variant.milestone_browser.regular-120.launch-dialog-7`, `variant.milestone_browser.regular-120.refresh-one-fetch-failed`
  - states: Browse · v0.33.0 selected → Issues · status + blockers → R · queue, conflicts explained → Queue · blockers deferred → ⏎ · launch dialog (7) → Refresh · one fetch failed
- **02.9 milestone_browser · Compact 88 variants** — 6 mocks, 26 parts, 1646 nodes
  - `variant.milestone_browser.compact-88.browse-v0-33-0-selected`, `variant.milestone_browser.compact-88.issues-status-blockers`, `variant.milestone_browser.compact-88.r-queue-conflicts-explained`, `variant.milestone_browser.compact-88.queue-blockers-deferred`, `variant.milestone_browser.compact-88.launch-dialog-7`, `variant.milestone_browser.compact-88.refresh-one-fetch-failed`
  - states: Browse · v0.33.0 selected → Issues · status + blockers → R · queue, conflicts explained → Queue · blockers deferred → ⏎ · launch dialog (7) → Refresh · one fetch failed
- **02.10 prompt · Wide 168 variants** — 5 mocks, 23 parts, 1892 nodes
  - `variant.prompt.wide-168.empty-history-hint`, `variant.prompt.wide-168.issue-ref-image`, `variant.prompt.wide-168.s-launch-dialog`, `variant.prompt.wide-168.history-recall`, `variant.prompt.wide-168.checks-refs-image-budget`
  - states: Empty + history hint → Issue ref + image → ⌃S launch dialog → History recall → Checks: refs · image · budget
- **02.10 prompt · Regular 120 variants** — 5 mocks, 17 parts, 1199 nodes
  - `variant.prompt.regular-120.empty-history-hint`, `variant.prompt.regular-120.issue-ref-image`, `variant.prompt.regular-120.s-launch-dialog`, `variant.prompt.regular-120.history-recall`, `variant.prompt.regular-120.checks-refs-image-budget`
  - states: Empty + history hint → Issue ref + image → ⌃S launch dialog → History recall → Checks: refs · image · budget
- **02.10 prompt · Compact 88 variants** — 5 mocks, 14 parts, 1014 nodes
  - `variant.prompt.compact-88.empty-history-hint`, `variant.prompt.compact-88.issue-ref-image`, `variant.prompt.compact-88.s-launch-dialog`, `variant.prompt.compact-88.history-recall`, `variant.prompt.compact-88.checks-refs-image-budget`
  - states: Empty + history hint → Issue ref + image → ⌃S launch dialog → History recall → Checks: refs · image · budget
- **02.11 adapt · Wide 168 variants** — 6 mocks, 28 parts, 2247 nodes
  - `variant.adapt.wide-168.1-configure-dry-run`, `variant.adapt.wide-168.1-cached-run-blocked`, `variant.adapt.wide-168.2-analyze-running`, `variant.adapt.wide-168.3-review-armed-write`, `variant.adapt.wide-168.4-result-real-outputs`, `variant.adapt.wide-168.result-looks-wrong`
  - states: 1 Configure · dry run → 1 Cached run · blocked → 2 Analyze · running → 3 Review · armed write → 4 Result · real outputs → Result · looks wrong
- **02.11 adapt · Regular 120 variants** — 6 mocks, 19 parts, 1537 nodes
  - `variant.adapt.regular-120.1-configure-dry-run`, `variant.adapt.regular-120.1-cached-run-blocked`, `variant.adapt.regular-120.2-analyze-running`, `variant.adapt.regular-120.3-review-armed-write`, `variant.adapt.regular-120.4-result-real-outputs`, `variant.adapt.regular-120.result-looks-wrong`
  - states: 1 Configure · dry run → 1 Cached run · blocked → 2 Analyze · running → 3 Review · armed write → 4 Result · real outputs → Result · looks wrong
- **02.11 adapt · Compact 88 variants** — 6 mocks, 16 parts, 1141 nodes
  - `variant.adapt.compact-88.1-configure-dry-run`, `variant.adapt.compact-88.1-cached-run-blocked`, `variant.adapt.compact-88.2-analyze-running`, `variant.adapt.compact-88.3-review-armed-write`, `variant.adapt.compact-88.4-result-real-outputs`, `variant.adapt.compact-88.result-looks-wrong`
  - states: 1 Configure · dry run → 1 Cached run · blocked → 2 Analyze · running → 3 Review · armed write → 4 Result · real outputs → Result · looks wrong
- **02.12 pr_review · Wide 168 variants** — 6 mocks, 31 parts, 2178 nodes
  - `variant.pr_review.wide-168.mixed-pr-states`, `variant.pr_review.wide-168.detail-failing-check`, `variant.pr_review.wide-168.merge-armed`, `variant.pr_review.wide-168.request-changes-armed`, `variant.pr_review.wide-168.empty-5-prs-not-created`, `variant.pr_review.wide-168.error-gh-auth-expired`
  - states: Mixed PR states → Detail · failing check → Merge armed → Request changes · armed → Empty · 5 PRs not created → Error · gh auth expired
- **02.12 pr_review · Regular 120 variants** — 6 mocks, 25 parts, 1743 nodes
  - `variant.pr_review.regular-120.mixed-pr-states`, `variant.pr_review.regular-120.detail-failing-check`, `variant.pr_review.regular-120.merge-armed`, `variant.pr_review.regular-120.request-changes-armed`, `variant.pr_review.regular-120.empty-5-prs-not-created`, `variant.pr_review.regular-120.error-gh-auth-expired`
  - states: Mixed PR states → Detail · failing check → Merge armed → Request changes · armed → Empty · 5 PRs not created → Error · gh auth expired
- **02.12 pr_review · Compact 88 variants** — 6 mocks, 21 parts, 1522 nodes
  - `variant.pr_review.compact-88.mixed-pr-states`, `variant.pr_review.compact-88.detail-failing-check`, `variant.pr_review.compact-88.merge-armed`, `variant.pr_review.compact-88.request-changes-armed`, `variant.pr_review.compact-88.empty-5-prs-not-created`, `variant.pr_review.compact-88.error-gh-auth-expired`
  - states: Mixed PR states → Detail · failing check → Merge armed → Request changes · armed → Empty · 5 PRs not created → Error · gh auth expired
- **02.13 session · Wide 168 variants** — 7 mocks, 36 parts, 3095 nodes
  - `variant.session.wide-168.detail-407-running`, `variant.session.wide-168.output-f-412-scrolled`, `variant.session.wide-168.log-l-412`, `variant.session.wide-168.deps-graph-g`, `variant.session.wide-168.switcher-w-41`, `variant.session.wide-168.run-summary`, `variant.session.wide-168.kill-407-typed`
  - states: Detail · #407 running → Output (f) · #412 scrolled → Log (l) · #412 → Deps graph (g) → Switcher (w) · "41" → Run summary → Kill #407 (typed)
- **02.13 session · Regular 120 variants** — 7 mocks, 32 parts, 2616 nodes
  - `variant.session.regular-120.detail-407-running`, `variant.session.regular-120.output-f-412-scrolled`, `variant.session.regular-120.log-l-412`, `variant.session.regular-120.deps-graph-g`, `variant.session.regular-120.switcher-w-41`, `variant.session.regular-120.run-summary`, `variant.session.regular-120.kill-407-typed`
  - states: Detail · #407 running → Output (f) · #412 scrolled → Log (l) · #412 → Deps graph (g) → Switcher (w) · "41" → Run summary → Kill #407 (typed)
- **02.13 session · Compact 88 variants** — 7 mocks, 26 parts, 1886 nodes
  - `variant.session.compact-88.detail-407-running`, `variant.session.compact-88.output-f-412-scrolled`, `variant.session.compact-88.log-l-412`, `variant.session.compact-88.deps-graph-g`, `variant.session.compact-88.switcher-w-41`, `variant.session.compact-88.run-summary`, `variant.session.compact-88.kill-407-typed`
  - states: Detail · #407 running → Output (f) · #412 scrolled → Log (l) · #412 → Deps graph (g) → Switcher (w) · "41" → Run summary → Kill #407 (typed)
- **02.14 usage · Wide 168 variants** — 6 mocks, 32 parts, 3367 nodes
  - `variant.usage.wide-168.cost-6-live-sessions`, `variant.usage.wide-168.tokens-cache`, `variant.usage.wide-168.tokens-turboquant-focused`, `variant.usage.wide-168.before-any-run`, `variant.usage.wide-168.budget-near-cap`, `variant.usage.wide-168.unpriced-model-stale-quota`
  - states: Cost · 6 live sessions → Tokens · cache → Tokens · TurboQuant focused → Before any run → Budget near cap → Unpriced model · stale quota
- **02.14 usage · Regular 120 variants** — 6 mocks, 29 parts, 2759 nodes
  - `variant.usage.regular-120.cost-6-live-sessions`, `variant.usage.regular-120.tokens-cache`, `variant.usage.regular-120.tokens-turboquant-focused`, `variant.usage.regular-120.before-any-run`, `variant.usage.regular-120.budget-near-cap`, `variant.usage.regular-120.unpriced-model-stale-quota`
  - states: Cost · 6 live sessions → Tokens · cache → Tokens · TurboQuant focused → Before any run → Budget near cap → Unpriced model · stale quota
- **02.14 usage · Compact 88 variants** — 6 mocks, 22 parts, 1547 nodes
  - `variant.usage.compact-88.cost-6-live-sessions`, `variant.usage.compact-88.tokens-cache`, `variant.usage.compact-88.tokens-turboquant-focused`, `variant.usage.compact-88.before-any-run`, `variant.usage.compact-88.budget-near-cap`, `variant.usage.compact-88.unpriced-model-stale-quota`
  - states: Cost · 6 live sessions → Tokens · cache → Tokens · TurboQuant focused → Before any run → Budget near cap → Unpriced model · stale quota
- **02.15 settings · Wide 168 variants** — 6 mocks, 37 parts, 3217 nodes
  - `variant.settings.wide-168.sessions-bypass-row`, `variant.settings.wide-168.search-retry-insert`, `variant.settings.wide-168.edit-list-advanced`, `variant.settings.wide-168.raise-cap-typed-confirm`, `variant.settings.wide-168.review-save-armed`, `variant.settings.wide-168.theme-live-preview`
  - states: Sessions · bypass row → Search "retry" (INSERT) → Edit list · Advanced → Raise cap (typed confirm) → Review & save (armed) → Theme · live preview
- **02.15 settings · Regular 120 variants** — 6 mocks, 25 parts, 2203 nodes
  - `variant.settings.regular-120.sessions-bypass-row`, `variant.settings.regular-120.search-retry-insert`, `variant.settings.regular-120.edit-list-advanced`, `variant.settings.regular-120.raise-cap-typed-confirm`, `variant.settings.regular-120.review-save-armed`, `variant.settings.regular-120.theme-live-preview`
  - states: Sessions · bypass row → Search "retry" (INSERT) → Edit list · Advanced → Raise cap (typed confirm) → Review & save (armed) → Theme · live preview
- **02.15 settings · Compact 88 variants** — 6 mocks, 23 parts, 1781 nodes
  - `variant.settings.compact-88.sessions-bypass-row`, `variant.settings.compact-88.search-retry-insert`, `variant.settings.compact-88.edit-list-advanced`, `variant.settings.compact-88.raise-cap-typed-confirm`, `variant.settings.compact-88.review-save-armed`, `variant.settings.compact-88.theme-live-preview`
  - states: Sessions · bypass row → Search "retry" (INSERT) → Edit list · Advanced → Raise cap (typed confirm) → Review & save (armed) → Theme · live preview
- **02.16 team_compose · Wide 168 variants** — 6 mocks, 28 parts, 2488 nodes
  - `variant.team_compose.wide-168.teams-entry-presets-by-tier`, `variant.team_compose.wide-168.compose-shape-primitive`, `variant.team_compose.wide-168.compose-roles-agent-down`, `variant.team_compose.wide-168.compose-review-save-armed`, `variant.team_compose.wide-168.manage-user-presets`, `variant.team_compose.wide-168.manage-delete-typed-confirm`
  - states: Teams entry · presets by tier → Compose · Shape (primitive) → Compose · Roles (agent down) → Compose · Review & save (armed) → Manage · user presets → Manage · delete (typed confirm)
- **02.16 team_compose · Regular 120 variants** — 6 mocks, 21 parts, 1806 nodes
  - `variant.team_compose.regular-120.teams-entry-presets-by-tier`, `variant.team_compose.regular-120.compose-shape-primitive`, `variant.team_compose.regular-120.compose-roles-agent-down`, `variant.team_compose.regular-120.compose-review-save-armed`, `variant.team_compose.regular-120.manage-user-presets`, `variant.team_compose.regular-120.manage-delete-typed-confirm`
  - states: Teams entry · presets by tier → Compose · Shape (primitive) → Compose · Roles (agent down) → Compose · Review & save (armed) → Manage · user presets → Manage · delete (typed confirm)
- **02.16 team_compose · Compact 88 variants** — 6 mocks, 18 parts, 1214 nodes
  - `variant.team_compose.compact-88.teams-entry-presets-by-tier`, `variant.team_compose.compact-88.compose-shape-primitive`, `variant.team_compose.compact-88.compose-roles-agent-down`, `variant.team_compose.compact-88.compose-review-save-armed`, `variant.team_compose.compact-88.manage-user-presets`, `variant.team_compose.compact-88.manage-delete-typed-confirm`
  - states: Teams entry · presets by tier → Compose · Shape (primitive) → Compose · Roles (agent down) → Compose · Review & save (armed) → Manage · user presets → Manage · delete (typed confirm)
- **02.17 team_launch · Wide 168 variants** — 6 mocks, 29 parts, 2451 nodes
  - `variant.team_launch.wide-168.team-preset-cards`, `variant.team_launch.wide-168.input-milestone-readiness`, `variant.team_launch.wide-168.input-find-issue-by-title`, `variant.team_launch.wide-168.plan-stages-honest-cost`, `variant.team_launch.wide-168.launch-over-budget`, `variant.team_launch.wide-168.result-partly-launched`
  - states: Team · preset cards → Input · milestone readiness → Input · find issue by title → Plan · stages, honest cost → Launch · over budget → Result · partly launched
- **02.17 team_launch · Regular 120 variants** — 6 mocks, 26 parts, 1770 nodes
  - `variant.team_launch.regular-120.team-preset-cards`, `variant.team_launch.regular-120.input-milestone-readiness`, `variant.team_launch.regular-120.input-find-issue-by-title`, `variant.team_launch.regular-120.plan-stages-honest-cost`, `variant.team_launch.regular-120.launch-over-budget`, `variant.team_launch.regular-120.result-partly-launched`
  - states: Team · preset cards → Input · milestone readiness → Input · find issue by title → Plan · stages, honest cost → Launch · over budget → Result · partly launched
- **02.17 team_launch · Compact 88 variants** — 6 mocks, 20 parts, 1479 nodes
  - `variant.team_launch.compact-88.team-preset-cards`, `variant.team_launch.compact-88.input-milestone-readiness`, `variant.team_launch.compact-88.input-find-issue-by-title`, `variant.team_launch.compact-88.plan-stages-honest-cost`, `variant.team_launch.compact-88.launch-over-budget`, `variant.team_launch.compact-88.result-partly-launched`
  - states: Team · preset cards → Input · milestone readiness → Input · find issue by title → Plan · stages, honest cost → Launch · over budget → Result · partly launched
- **02.18 fleet_board · Wide 168 variants** — 6 mocks, 27 parts, 2524 nodes
  - `variant.fleet_board.wide-168.by-project-external-row`, `variant.fleet_board.wide-168.flat-pool-session`, `variant.fleet_board.wide-168.filter-insert`, `variant.fleet_board.wide-168.privacy-first-open`, `variant.fleet_board.wide-168.scanning`, `variant.fleet_board.wide-168.empty`
  - states: By project · external row → Flat · pool session → Filter (INSERT) → Privacy · first open → Scanning → Empty
- **02.18 fleet_board · Regular 120 variants** — 6 mocks, 25 parts, 2160 nodes
  - `variant.fleet_board.regular-120.by-project-external-row`, `variant.fleet_board.regular-120.flat-pool-session`, `variant.fleet_board.regular-120.filter-insert`, `variant.fleet_board.regular-120.privacy-first-open`, `variant.fleet_board.regular-120.scanning`, `variant.fleet_board.regular-120.empty`
  - states: By project · external row → Flat · pool session → Filter (INSERT) → Privacy · first open → Scanning → Empty
- **02.18 fleet_board · Compact 88 variants** — 6 mocks, 18 parts, 1302 nodes
  - `variant.fleet_board.compact-88.by-project-external-row`, `variant.fleet_board.compact-88.flat-pool-session`, `variant.fleet_board.compact-88.filter-insert`, `variant.fleet_board.compact-88.privacy-first-open`, `variant.fleet_board.compact-88.scanning`, `variant.fleet_board.compact-88.empty`
  - states: By project · external row → Flat · pool session → Filter (INSERT) → Privacy · first open → Scanning → Empty
- **02.19 adopt_session · Wide 168 variants** — 6 mocks, 26 parts, 2030 nodes
  - `variant.adopt_session.wide-168.list-preview`, `variant.adopt_session.wide-168.this-repo-filtering`, `variant.adopt_session.wide-168.adopt-confirm`, `variant.adopt_session.wide-168.not-adoptable-explained`, `variant.adopt_session.wide-168.nothing-found`, `variant.adopt_session.wide-168.preview-focused`
  - states: List + preview → This repo, filtering → Adopt confirm → Not adoptable, explained → Nothing found → Preview focused
- **02.19 adopt_session · Regular 120 variants** — 6 mocks, 20 parts, 1804 nodes
  - `variant.adopt_session.regular-120.list-preview`, `variant.adopt_session.regular-120.this-repo-filtering`, `variant.adopt_session.regular-120.adopt-confirm`, `variant.adopt_session.regular-120.not-adoptable-explained`, `variant.adopt_session.regular-120.nothing-found`, `variant.adopt_session.regular-120.preview-focused`
  - states: List + preview → This repo, filtering → Adopt confirm → Not adoptable, explained → Nothing found → Preview focused
- **02.19 adopt_session · Compact 88 variants** — 6 mocks, 16 parts, 1124 nodes
  - `variant.adopt_session.compact-88.list-preview`, `variant.adopt_session.compact-88.this-repo-filtering`, `variant.adopt_session.compact-88.adopt-confirm`, `variant.adopt_session.compact-88.not-adoptable-explained`, `variant.adopt_session.compact-88.nothing-found`, `variant.adopt_session.compact-88.preview-focused`
  - states: List + preview → This repo, filtering → Adopt confirm → Not adoptable, explained → Nothing found → Preview focused
- **02.20 agent_graph · Wide 168 variants** — 6 mocks, 35 parts, 3639 nodes
  - `variant.agent_graph.wide-168.live-fleet-contested-file`, `variant.agent_graph.wide-168.agent-412-selected`, `variant.agent_graph.wide-168.team-run-pipeline`, `variant.agent_graph.wide-168.conflict-just-recorded`, `variant.agent_graph.wide-168.empty-idle-fleet`, `variant.agent_graph.wide-168.ascii-icons-no-canvas`
  - states: Live fleet · contested file → Agent #412 selected → Team run (pipeline) → Conflict just recorded → Empty · idle fleet → ASCII icons (no Canvas)
- **02.20 agent_graph · Regular 120 variants** — 6 mocks, 30 parts, 2753 nodes
  - `variant.agent_graph.regular-120.live-fleet-contested-file`, `variant.agent_graph.regular-120.agent-412-selected`, `variant.agent_graph.regular-120.team-run-pipeline`, `variant.agent_graph.regular-120.conflict-just-recorded`, `variant.agent_graph.regular-120.empty-idle-fleet`, `variant.agent_graph.regular-120.ascii-icons-no-canvas`
  - states: Live fleet · contested file → Agent #412 selected → Team run (pipeline) → Conflict just recorded → Empty · idle fleet → ASCII icons (no Canvas)
- **02.20 agent_graph · Compact 88 variants** — 6 mocks, 21 parts, 1446 nodes
  - `variant.agent_graph.compact-88.live-fleet-contested-file`, `variant.agent_graph.compact-88.agent-412-selected`, `variant.agent_graph.compact-88.team-run-pipeline`, `variant.agent_graph.compact-88.conflict-just-recorded`, `variant.agent_graph.compact-88.empty-idle-fleet`, `variant.agent_graph.compact-88.ascii-icons-no-canvas`
  - states: Live fleet · contested file → Agent #412 selected → Team run (pipeline) → Conflict just recorded → Empty · idle fleet → ASCII icons (no Canvas)
- **02.21 interaction · Wide 168 variants** — 6 mocks, 36 parts, 2605 nodes
  - `variant.interaction.wide-168.mid-turn-tools-drafting-next`, `variant.interaction.wide-168.agent-asks-push-denied`, `variant.interaction.wide-168.composing-a-reply`, `variant.interaction.wide-168.pr-opened-chat-stays-open`, `variant.interaction.wide-168.x-end-chat-unpushed-work`, `variant.interaction.wide-168.starting-first-turn`
  - states: Mid-turn · tools · drafting next → Agent asks · push denied → Composing a reply → PR opened · chat stays open → X end chat (unpushed work) → Starting · first turn
- **02.21 interaction · Regular 120 variants** — 6 mocks, 25 parts, 1585 nodes
  - `variant.interaction.regular-120.mid-turn-tools-drafting-next`, `variant.interaction.regular-120.agent-asks-push-denied`, `variant.interaction.regular-120.composing-a-reply`, `variant.interaction.regular-120.pr-opened-chat-stays-open`, `variant.interaction.regular-120.x-end-chat-unpushed-work`, `variant.interaction.regular-120.starting-first-turn`
  - states: Mid-turn · tools · drafting next → Agent asks · push denied → Composing a reply → PR opened · chat stays open → X end chat (unpushed work) → Starting · first turn
- **02.21 interaction · Compact 88 variants** — 6 mocks, 20 parts, 1326 nodes
  - `variant.interaction.compact-88.mid-turn-tools-drafting-next`, `variant.interaction.compact-88.agent-asks-push-denied`, `variant.interaction.compact-88.composing-a-reply`, `variant.interaction.compact-88.pr-opened-chat-stays-open`, `variant.interaction.compact-88.x-end-chat-unpushed-work`, `variant.interaction.compact-88.starting-first-turn`
  - states: Mid-turn · tools · drafting next → Agent asks · push denied → Composing a reply → PR opened · chat stays open → X end chat (unpushed work) → Starting · first turn
- **02.22 run_loop · Wide 168 variants** — 6 mocks, 36 parts, 2797 nodes
  - `variant.run_loop.wide-168.queue-wave-1-of-2-live`, `variant.run_loop.wide-168.s-stop-mid-wave`, `variant.run_loop.wide-168.hollow-run-retry`, `variant.run_loop.wide-168.continuous-paused`, `variant.run_loop.wide-168.queue-finished`, `variant.run_loop.wide-168.docked-waits-for-you`
  - states: Queue · wave 1 of 2 live → S · stop mid-wave → Hollow run · retry? → Continuous · paused → Queue finished → Docked · waits for you
- **02.22 run_loop · Regular 120 variants** — 6 mocks, 29 parts, 2464 nodes
  - `variant.run_loop.regular-120.queue-wave-1-of-2-live`, `variant.run_loop.regular-120.s-stop-mid-wave`, `variant.run_loop.regular-120.hollow-run-retry`, `variant.run_loop.regular-120.continuous-paused`, `variant.run_loop.regular-120.queue-finished`, `variant.run_loop.regular-120.docked-waits-for-you`
  - states: Queue · wave 1 of 2 live → S · stop mid-wave → Hollow run · retry? → Continuous · paused → Queue finished → Docked · waits for you
- **02.22 run_loop · Compact 88 variants** — 6 mocks, 23 parts, 1638 nodes
  - `variant.run_loop.compact-88.queue-wave-1-of-2-live`, `variant.run_loop.compact-88.s-stop-mid-wave`, `variant.run_loop.compact-88.hollow-run-retry`, `variant.run_loop.compact-88.continuous-paused`, `variant.run_loop.compact-88.queue-finished`, `variant.run_loop.compact-88.docked-waits-for-you`
  - states: Queue · wave 1 of 2 live → S · stop mid-wave → Hollow run · retry? → Continuous · paused → Queue finished → Docked · waits for you
- **02.23 diagnostics · Wide 168 variants** — 6 mocks, 33 parts, 2578 nodes
  - `variant.diagnostics.wide-168.gate-output-v-412-3-failing-tests`, `variant.diagnostics.wide-168.gate-output-clippy-after-a-re-run`, `variant.diagnostics.wide-168.ci-error-review-pr-544`, `variant.diagnostics.wide-168.launch-ci-fix-cost-confirm`, `variant.diagnostics.wide-168.ai-fix-ready-push-armed-proposed`, `variant.diagnostics.wide-168.call-log-e-slow-and-costly-calls`
  - states: Gate output (v) · #412 3 failing tests → Gate output · clippy after a re-run → CI error review · PR #544 → Launch CI fix · cost confirm → AI fix ready · push armed (proposed) → Call log (e) · slow and costly calls
- **02.23 diagnostics · Regular 120 variants** — 6 mocks, 22 parts, 2182 nodes
  - `variant.diagnostics.regular-120.gate-output-v-412-3-failing-tests`, `variant.diagnostics.regular-120.gate-output-clippy-after-a-re-run`, `variant.diagnostics.regular-120.ci-error-review-pr-544`, `variant.diagnostics.regular-120.launch-ci-fix-cost-confirm`, `variant.diagnostics.regular-120.ai-fix-ready-push-armed-proposed`, `variant.diagnostics.regular-120.call-log-e-slow-and-costly-calls`
  - states: Gate output (v) · #412 3 failing tests → Gate output · clippy after a re-run → CI error review · PR #544 → Launch CI fix · cost confirm → AI fix ready · push armed (proposed) → Call log (e) · slow and costly calls
- **02.23 diagnostics · Compact 88 variants** — 6 mocks, 21 parts, 1450 nodes
  - `variant.diagnostics.compact-88.gate-output-v-412-3-failing-tests`, `variant.diagnostics.compact-88.gate-output-clippy-after-a-re-run`, `variant.diagnostics.compact-88.ci-error-review-pr-544`, `variant.diagnostics.compact-88.launch-ci-fix-cost-confirm`, `variant.diagnostics.compact-88.ai-fix-ready-push-armed-proposed`, `variant.diagnostics.compact-88.call-log-e-slow-and-costly-calls`
  - states: Gate output (v) · #412 3 failing tests → Gate output · clippy after a re-run → CI error review · PR #544 → Launch CI fix · cost confirm → AI fix ready · push armed (proposed) → Call log (e) · slow and costly calls
- **02.24 guards · Wide 168 variants** — 6 mocks, 34 parts, 2690 nodes
  - `variant.guards.wide-168.bypass-warning-b`, `variant.guards.wide-168.budget-pre-spawn-block`, `variant.guards.wide-168.code-health-sanitize`, `variant.guards.wide-168.release-notes`, `variant.guards.wide-168.next-steps-adaptfollowup`, `variant.guards.wide-168.next-steps-launch`
  - states: Bypass warning (⌃B) → Budget pre-spawn · block → Code health (Sanitize) → Release notes → Next steps (AdaptFollowUp) → Next steps · launch
- **02.24 guards · Regular 120 variants** — 6 mocks, 29 parts, 2212 nodes
  - `variant.guards.regular-120.bypass-warning-b`, `variant.guards.regular-120.budget-pre-spawn-block`, `variant.guards.regular-120.code-health-sanitize`, `variant.guards.regular-120.release-notes`, `variant.guards.regular-120.next-steps-adaptfollowup`, `variant.guards.regular-120.next-steps-launch`
  - states: Bypass warning (⌃B) → Budget pre-spawn · block → Code health (Sanitize) → Release notes → Next steps (AdaptFollowUp) → Next steps · launch
- **02.24 guards · Compact 88 variants** — 6 mocks, 22 parts, 1681 nodes
  - `variant.guards.compact-88.bypass-warning-b`, `variant.guards.compact-88.budget-pre-spawn-block`, `variant.guards.compact-88.code-health-sanitize`, `variant.guards.compact-88.release-notes`, `variant.guards.compact-88.next-steps-adaptfollowup`, `variant.guards.compact-88.next-steps-launch`
  - states: Bypass warning (⌃B) → Budget pre-spawn · block → Code health (Sanitize) → Release notes → Next steps (AdaptFollowUp) → Next steps · launch

Totals: base 165 mocks / 483 parts / 33827 nodes; variants 438 mocks / 1859 parts / 150599 nodes.
