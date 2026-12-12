# TUI Design System

Reference for anyone (human or AI agent) changing the maestro TUI.
**Rule zero: reuse before you build.** Every section below lists what already
exists. If a need is covered here, use it. If not, check `crates/maestro-tui/src/tui/` once more,
then build the smallest new piece and add it to this doc in the same PR.

This doc is linked to the code. `design_system_doc_names_exist_in_code` in
`tests/tui_design_system.rs` fails CI when a name or path cited here in
backticks no longer exists in `src/`, `crates/` or `tests/`. Rename or delete something? Update this
doc too.

Stack: ratatui + crossterm + tokio. All paths are relative to the repo root.

Visual reference: [design-system/index.html](design-system/index.html) is the
full design system as one HTML page (screen catalog, flow map, color, keymap,
poka-yoke, rollout). Open it in a browser. This doc stays the source of truth
for code names; the page shows how the screens look. How the target design,
this doc and the decisions log fit together: [design-system/README.md](design-system/README.md).

---

## 1. Theme — `crates/maestro-tui/src/tui/theme.rs`

Every color comes from `&Theme`. Screens receive it in `draw(f, area, theme)`.
Never write `Color::Rgb(..)` / `Color::Red` in a screen — the theme handles
presets (`dark`, `light`, `retro`, `high-contrast`, `no-color`), user overrides
from `maestro.toml` (`ThemeConfig { preset, overrides }`), and terminal downgrade
(`ColorCapability::{Basic, Extended, TrueColor}` via `apply_capability`).

Build the startup theme with `Theme::detect(&config.tui.theme)`: `NO_COLOR`
(non-empty) or `TERM=dumb` forces `Theme::no_color()` (every colour `Reset`,
overrides skipped); otherwise preset + overrides + `apply_capability`. Under
`no-color`, meaning must come from modifiers, border type and glyphs — never
from colour alone.

### Color tokens (fields on `Theme`)

| Group | Fields | Use for |
|---|---|---|
| Branding | `branding_fg`, `branding_bg` | logo / header brand only |
| Text | `text_primary`, `text_secondary`, `text_muted` | body, labels, hints/disabled |
| Borders | `border_active`, `border_inactive` | use via `styled_block`, not directly. `border_active` is the only focus colour |
| Session status | `status_running`, `status_completed`, `status_errored`, `status_paused`, `status_killed`, `status_queued`, `status_spawning`, `status_stalled`, `status_retrying`, `status_gates_running`, `status_needs_review`, `status_ci_fix` | use via `status_color(status)` |
| Semantic | `accent_success`, `accent_warning`, `accent_error`, `accent_info`, `accent_identifier` | ok / warn / fail / info / issue & PR numbers |
| Gauges | `gauge_low`, `gauge_medium`, `gauge_high`, `gauge_background` | use via gauge helpers |
| Notifications | `notification_critical`, `notification_blocker`, `notification_default` | banners, toasts |
| Keybinds | `keybind_key`, `keybind_label_bg`, `keybind_label_fg` | help / hint bars |
| Selection | `selection_bg`, `selection_fg` | focused list row |
| Titles | `title_accent` | block titles (set by `styled_block`) |
| F-key badges | `fkey_badge_bg`, `fkey_badge_fg` | F-key bar |
| Surfaces (#1247) | `surface_bar`, `surface_overlay` | status bar background; dialog / palette background |
| PR states (#1247) | `status_needs_pr`, `status_conflict` | PR-ready and conflict-fix states (not yet wired into `status_color`) |
| Agent badges (#1346) | `agent_claude`, `agent_codex`, `agent_qwen`, `agent_opencode`, `agent_ollama`, `agent_minimax`, `agent_unknown` | use via `agent_color(agent_id)`; all `Reset` under no-color; not in `ThemeOverrides` |

`border_focused` is retired: `ThemeOverrides` still parses it so old
`maestro.toml` files load, but `Theme` has no such field and nothing draws it.

Dark values for the four v1 tokens (§03): `surface_bar` = `Indexed(236)`,
`surface_overlay` = `Indexed(235)`, `status_needs_pr` = `Blue`,
`status_conflict` = `LightMagenta`.

NO_COLOR snapshots: `snapshot_tests::no_color::no_color_snapshot(|f, theme| ..)`
draws any screen with `Theme::no_color()` and returns the buffer with styles,
so a screen adds its NO_COLOR snapshot in one line. It panics if any cell's
fg, bg or underline colour is not `Reset` (#1346).

Adding a token means touching: `Theme`, `ThemeOverrides`, the five presets,
`from_config`, `apply_capability`, and the `tui.theme.overrides` schema. Prefer an existing token first.

### Helper methods

| Method | Returns | Notes |
|---|---|---|
| `theme.styled_block(title, focused)` | `Block` | **Default panel.** Delegates to `ds::panel::panel`: focused = Thick border in `border_active` + bold, unfocused = Plain in `border_inactive`; centered `[ Title ]` in `title_accent` |
| `theme.styled_block_plain(focused)` | `Block` | Same, no title (`ds::panel::panel_plain`) |
| `theme.stats_block()` | `Block` | Top + bottom border only (stats rows) |
| `theme.status_color(SessionStatus)` | `Color` | Session state color |
| `theme.gauge_color(pct)` | `Color` | Context / usage gauge (high = bad) |
| `theme.compact_gauge_color(pct)` | `Color` | 4-tier variant: green <50, yellow 50–70, orange 70–85, red >85 |
| `theme.milestone_gauge_color(pct)` | `Color` | Inverted: high completion = green |
| `theme.budget_color(u8)` | `Color` | `>= 90` error, else warning |
| `widgets::focused_selection_style(theme)` | `Style` | Focused row: selection colors + bold + reversed (crate-private) |

### Panels, breakpoints, SizeGuard — `crates/maestro-tui/src/tui/ds/` (#1253)

Border type carries the meaning (design `§03 Borders & focus`), so focus
survives NO_COLOR. Use `styled_block` for the two everyday states; call
`ds::panel` directly for overlays and danger.

| Item | For |
|---|---|
| `ds::panel::panel(title, Focus, theme)` / `panel_plain(Focus, theme)` | `Focus::Inactive` Plain · `border_inactive`; `Active` Thick · `border_active` + bold; `Overlay` Rounded · `accent_info`; `Danger` Double · `accent_error`. Double means danger only |
| `ds::breakpoint::Breakpoint::from_area(rect)` | `TooSmall` (< `MIN_SIZE` 80x24) · `Compact` 80–99 · `Regular` 100–149 · `Wide` >= 150 columns |
| `ds::breakpoint::MIN_SIZE` | `(80, 24)` |
| `ds::size_guard::draw(f, area, theme)` | "Terminal too small" screen: the minimum and the current size. `ui::draw` draws it for every mode when `from_area` is `TooSmall`, so no screen needs its own size floor. The `TuiMode` confirms `ConfirmExit`, `ConfirmKill` and `BudgetPreSpawn` are drawn on top of the guard. While the guard is shown, a key goes only to one of those confirms; every other key (global chords included) is ignored, except `Ctrl+C`. Resize events always go through. Confirms that live inside a screen (Settings discard, Fleet board / Adopt picker live confirm) stay hidden, and their keys are ignored |
| `ds::size_guard::is_shown(area)` | The one size test: `ui::draw` uses it to draw the guard, and the run loop uses it (`input_handler::handle_key_under_size_guard`) to swallow keys |
| `ds::fit::ellipsize_line(line, width)` | One styled row that does not fit ends with `…` at `width`, spans keep their style (#1399). The `&str` form is `screens::landing::draw::ellipsize`. Use it on one-row strips (log lines, panel rows, table rows, Settings help lines); dialog body text wraps instead. For a hint row split on two spaces use `screens::prd::fit_hints::fit_hints(hint, width)`: it drops whole hints, so no key is cut mid-word (PRD and Roadmap, #1688) |

Enforced by `screens_use_theme_colors_only` in `tests/tui_design_system.rs`:
any `Color::` (except `Color::Reset`) in a non-test screen file fails CI.
Known debt is allowlisted there (`pr_review/concerns.rs`,
`issue_wizard/draw_diff.rs`). Don't copy it. The allowlist can only shrink:
fix a file, then remove it from the list.

---

## 2. Widgets — `crates/maestro-tui/src/tui/widgets/`

Enforced by `every_widget_is_documented`: every module declared in
`widgets/mod.rs` must be cited here in backticks (its type, `module::item`,
or `widgets/module`; a plain word in prose does not count). A new widget
fails CI until it is added to this section, so check first that no widget
below already does the job.

### Form widgets (settings-style forms)

All share `handle_input(key) -> WidgetAction` and
`draw(f, area, theme, focused[, validation])`. Wrap them in `WidgetKind` to
get enum dispatch, `edit_hint()` for the keybind bar, and
`needs_insert_mode()`.

| Widget | Constructor | For |
|---|---|---|
| `Toggle` | `Toggle::new(label, bool)` | on/off (Space) |
| `TextField` | `TextField::new(label, value)`, `.with_read_only()`, `.value()`, `.set_value(s)` | short single-line setting (Enter to edit). The text is a canonical `Input::single_line`, drawn with `widgets::input::render` (real cursor) and pasted into through `WidgetKind::handle_paste` (#1725). The old `TextInput` (`widgets/text_input.rs`) has no production callers; #973 deletes it |
| `NumberStepper` | `NumberStepper::new(label, value, min, max)`, `.with_step(n)`, `.with_display_divisor(Some(d))` | bounded number (←/→) |
| `Dropdown` | `Dropdown::new(label, options, selected)`, `.selected_value()` | pick one of N (←/→) |
| `ListEditor` | `ListEditor::new(label, items)` | edit a `Vec<String>` |

`WidgetAction`: `None`, `Changed`, `RequestInsertMode`, `RequestNormalMode`.

### Settings schema rows (`screens/settings/draw.rs`, #1278)

| Item | Where | What it does |
|---|---|---|
| `SettingsField::schema` | `screens/settings/types.rs` | The `FieldSchema` a row was built from. `None` for hand-made rows (caveman, bypass toggle, and the rest). |
| `draw_schema_help(f, row, schema, theme)` | `screens/settings/draw.rs` | Draws `  <schema label> · default <value> · <help>` on the line under the control, in `theme.text_muted`. Skipped when the row shows a validation line. |
| `default_text(DefaultValue)` | `screens/settings/draw.rs` | The default as text: `[]` for an empty list, `""` for an empty string. `None` for `Empty` and `Nested`. |

The widget keeps its key as its label, because `widget_by_label` finds widgets by label when saving.

Settings save review (`screens/settings/save_flow.rs`, `draw.rs`, #1278): Ctrl+S opens `SaveReview` (diff of the file on disk against `Config::save_into_str`, drawn with the milestone-health `diff_lines`). Enter arms the `ArmedEnter` and a second Enter within 3s saves; Esc closes; any other key disarms. The cross-entry checks run before the review opens, so a blocked save shows no diff. The diff shows at most 500 lines and says so. A file changed on disk since the screen loaded or last saved it blocks both the review and the armed save (`disk_changed_since_load`, `loaded_text`). `github.auto_merge` is a danger row: its help line starts with `▲`, and Space or Enter on the off row opens a `TypedConfirm` (`CONFIRM`). The value turns on only after the confirm.

Settings search (`screens/settings/mod.rs`, #1278): `sidebar_visible_indices()` keeps a category when its tab label or one of its fields matches the query. `field_matches(field, needle)` checks the widget label (key path inside the table) and the schema label.

### Text input — read this before adding any text field

| Option | Where | Status |
|---|---|---|
| **`Input`** (canonical) | `widgets/input/` — `Input::single_line(cfg)`, `Input::multi_line(cfg)`, `InputConfig::new().placeholder(..).max_len(n).initial(..).clipboard(bool)`; render with `widgets::input::render`; keys enter through `widgets::input::feed`. Bracketed paste always strips ANSI sequences, then goes through the shared paste sanitizer (`wizard_fields::sanitize_paste`; single-line collapses newlines). `.clipboard(true)` turns on `⌃V` paste from the system clipboard (no backend = silent no-op; an image is never saved and shows the one-key notice `image paste not supported here`, `Input::notice`, on the field's last row, #1663). Copy has no chord (`⌃C` is the global exit, #1260): the `⌃K` palette lists `copy input` when the screen's `Screen::focused_input()` has the clipboard on, and copies the whole buffer (`Input::copy_all`) with the copy toast as feedback (`copied N chars` / `clipboard unavailable`; #1648, see `docs/design-system/decisions.md`, 2026-12-03) | Adopted (foundation #963): the launch dialog instructions, team wizard fields, `ds::confirm`, the command palette query, and the free-form prompt composer (#969; clipboard off, the screen keeps ⌃V for image paste), and the Interaction composer (#970: multi-line, clipboard on, `HighlightSet::ALL`; bracketed paste only when typing is accepted; implements `focused_input`, so `⌃K` opens the palette over it and `copy input` copies it, #1657; `None` under End chat, the diff overlay, a teardown, after the end or mid-turn, #1293), the PRD new goal / non-goal row (`screens/prd/edit_row.rs`), the Settings add-entry modal (#972; bracketed paste reaches both through `App::handle_paste`, Settings via `WidgetKind::handle_paste`) and the Settings schema text fields (`TextField`, #1725). **Use this for new fields.** |
| `wizard_fields::TextAreaField` + `WizardFields` | `crates/maestro-tui/src/tui/screens/wizard_fields.rs` | Used by wizards (focus cycle, `insert_sanitized`); keys enter through `widgets::input::feed` |
| Raw `ratatui_textarea::TextArea` + `screens::wrap` | none left: the prompt (#969) and Interaction (#970) composers moved to `Input` | Do not add new sites; use `Input` |

**Never** hand-roll a `String` + cursor. It caused three bugs in a row in #733
(cursor drift on wrap, no scroll, no arrow keys). For wrapping and scroll use
`screens::wrap::{wrap_lines, scroll_offset_for_cursor}`, then place the cursor
with `f.set_cursor_position`.

Enforced by `no_new_hand_rolled_text_input`: a file outside `widgets/input/`
that matches `KeyCode::Char(c)` and pushes or inserts `c` into a string fails
CI. The 12 existing sites are in `HAND_ROLLED_INPUT_ALLOWLIST`. Migrating one
to `Input` means removing it from that list (stale entries fail too). Known
gap: input sent through a helper method (`push_char` in `help.rs`) is not
caught, so review still applies.

Reuse with text input: `clipboard.rs` (copy/paste, image attach),
`issue_refs.rs` (`#NNN` coloring).

Highlight engine (#964): `widgets::input::highlight::highlight(text, theme, HighlightSet)`
returns styled `Vec<Line<'static>>`, one per `\n` line, and keeps every
character (markers stay visible). Layers toggle on their own:
`HighlightSet { refs, mentions, markdown }` (`HighlightSet::ALL` = all on).
Tokens: `#NNN` (via `issue_refs::extract_issue_refs`) and `@name` in
`accent_identifier` + bold; `**bold**`, `*italic*`; `` `code` `` in
`accent_warning`; `# heading` line in `accent_info` + bold; `- ` / `* ` / `+ `
list marker in `text_secondary`; `[text](url)` text in `accent_info` +
underline; markers in `text_muted`. Code spans are literal: no refs or
mentions inside, even with markdown off. Render-only — no site uses it yet.
On an `Input`, opt in with `InputConfig::new().highlight(HighlightSet::ALL)`
(#967): `widgets::input::render` styles the buffer, cuts the styled spans where
the plain wrap cuts, and keeps the cursor from the plain wrap. Not set = plain
text, the same render as before.

### Display widgets

| Widget / fn | For |
|---|---|
| `EmptyState::idle(title, message, hint).render(f, area, theme)` | Empty panel. `hint` must say what to do: `"Press [n] to add one"` |
| `EmptyState::loading(title, message, tick)` | Panel while data loads (braille spinner) |
| `WizardFrame::draw(f, area, theme, WizardFrameHeader{..}, WizardFrameFooter{..}, \|f, body\| ..)` | Multi-step wizard: `Step i/n: label` header, body, footer with validation error + hints. Default hints: `wizard_frame::FOOTER_HINTS` |
| `BrailleSpinner` | Inline spinner |
| `StatsBar::new(StatsBarData, theme)` | Top stats row with marquee overflow |
| `CiMonitorWidget::new(checks, theme).pr_number(n).max_visible_rows(n)` | CI check list |
| `launch_dialog::LaunchDialog` + `launch_dialog::draw(f, area, &dialog, theme)` (`widgets/launch_dialog/`, #1262) | The one dialog before any agent starts (§02.8): what, instructions (canonical `Input`), `LaunchMode` radio (`Autonomous` / `ChatUntilPr` / `ChatOpen`, `flags()` → `(produce_pr, interaction)`, `from_defaults` reads `[behavior.launch]`; 2+ issues offer Autonomous only), SPEND (`ds::money`, `ds::gauge` worst case vs `total_usd`), WHERE (worktree + branch) and the button row. Feed it a `LaunchBudget` every frame (`budget_prespawn::launch_budget(app)`). A projected `Block` from the pre-spawn gate's one-session rule (`LaunchBudget::decision`) disables launch — `⌃S` from any field and `⏎` outside Instructions — and the button row names why; `b` then runs the named fix (`ScreenAction::OpenBudgetSettings`: Settings on the Budget tab) from the Mode stop and stays a plain letter otherwise (and in Instructions); the footer then lists no launch key. In Instructions `⏎` is a newline (#1493); single-issue dialogs draw the readiness line under the issue title (milestone tag + `DOR n/7` from `milestone_health::dor`, seeded by Issues in `open_dialog`). Issues uses it. Run prompt uses the prompt flavour, `LaunchDialog::for_prompt(&text, mode, PromptFlavour { what, branch })` (#1271): no issues, title `Launch prompt session`, the prompt read-only in the Instructions box, focus pinned to Mode (`Tab` does nothing), `⏎`/`⌃S` launch, `Esc` back to edit. Other spawn screens adopt it in their issues |
| `PromptInputScreen` Run settings strip (`screens/prompt_input/draw.rs`, #1271) | Always visible under the composer, what `⌃S` will launch: Issue (`IssueLink::MentionOnly` / `OnePr`, the second only with 2+ `#refs`), Mode (`LaunchMode` label + its consequence line, muted; the launch applies it to the session via `app::helpers::with_launch_flags`, #1662), Agent (agent · model), Where (worktree + branch), Cost (`est ≥ · stops at · left`, `!` in warning colour when less than one cap is left). One focus stop, right after the composer (Composer → Run settings → Attachments): `↑/↓` pick Issue or Mode, `←/→`/Space change it, `⏎` does nothing. Fed each frame by `set_run_context(launch_budget(app), selected_agent_id())`. In the composer `⏎` is a newline and `⌃Z` undoes; `⌃S` opens the dialog; `Esc` keeps the draft on `App::prompt_draft` for the next visit |
| `bypass_indicator::render_line` | The `▲ BYPASS` chip (`BYPASS_CHIP`, reverse warn + bold). Only `ds::status_bar` draws it; no screen draws its own bypass banner |
| `failure_list::failure_lines(&digest, indent, theme)` (`widgets/failure_list.rs`, #1291) | Failure digest from `gates::digest::digest` (§02.23): summary, `FAILURES BY FILE` in output order, first failure open, the rest one line with `:line:col` and lint tag; `✗` test or error, `!` warning (`FailureKind`). Text goes through `sanitize_log`; feed it masked text. No match draws `NO_PARSER`. The Gates view and the CI log use it |

### Roadmap health, groups and fetch errors (`screens/roadmap/health.rs`, `types.rs` `Group`, #1272)

- `Health::of(milestone, today)` gives `Late(days)`, `AtRisk`, `OnTrack`, `NoDate` or `Done`. Health comes only from GitHub data (`due_on`, open and closed counts). `Health::label()` is glyph + word (`✗ late 5d`, `◐ at risk`, `● on track`, `· no date`, `✓ done`). Colour is added by the caller, never used alone.
- `Group::of(milestone)` sorts rows under headings: `── Next up ──`, `── Ready to close ──` (open, no open issues, at least one closed), `── Shipped ──` (closed). `RoadmapScreen::starts_group(idx)` says where a heading goes. Heading rows count in `rendered_row_count` and `focused_rendered_row`.
- `RoadmapEntry::fetch_error` keeps a failed per-milestone issue fetch. The expanded row shows `✗ could not load issues: …` in place of the issue list.
- The header row carries the health legend. A new health state must change `Health`, `label()`, `health_style()` and the legend string in `draw.rs` together.
- `draw` takes `today: NaiveDate` from the caller so snapshots do not depend on the clock.

### Armed-Enter — the only way a screen starts a GitHub write (#1250)

Every GitHub write a screen starts (create, comment, review, merge, label,
re-run) goes through `ArmedEnter` and is drawn with `ArmedBar`. No screen
calls a GitHub write on a single key. Screens adopt it in their own issues.

| Item | Where | For |
|---|---|---|
| `ArmedEnter` | `crates/maestro-tui/src/tui/ds/armed.rs` | Pure state machine, clock passed in: `on_enter(now) -> EnterOutcome` (`Armed` / `Commit` / `Ignored`), `tick(now)`, `disarm()`, `block(reason)`, `reset()`, `finish(Result<(), String>)`, `remaining(now)` |
| `ArmedState` | same | `Blocked(reason)` → `Ready` → `Armed(at)` → `Working` → `Done` / `Failed(fix)` |
| `ARM_WINDOW` | same | The 3 s window, in one place. Second Enter at `<= ARM_WINDOW` commits; later re-arms |
| `ArmedBar::new(&armed, description, now).render(f, area, theme)` | `widgets/armed_bar` | Glyph + word + the exact write (`creates 1 issue in owner/repo`); second line = reason, countdown, or fix. Height `ARMED_BAR_HEIGHT` |
| `ArmedBar::already_written(note)` | `widgets/armed_bar` | A retry of a write that stopped partway (#1284): `note` (`1 of 3 issues already exist`) replaces `nothing written yet` on Ready and follows the armed countdown. Without it the bar is unchanged |

Rules: Blocked is inert (Enter returns `Ignored`), so show the fix in the
reason. On `EnterOutcome::Commit` start the write, then call `finish`.
Any other key or Esc calls `disarm()`; the app tick calls `tick(now)`.
The description is plain text (no GitHub types) and is sanitized by the bar.

### Typed confirm — `crates/maestro-tui/src/tui/ds/confirm.rs` (#1261)

Implements §04 `confirm` and §05 "Killing the wrong agent" of
`docs/design-system/index.html`. Destructive actions ask you to type a
token; `Esc` cancels and is the default.

| Item | For |
|---|---|
| `TypedConfirm::new(title, expected, action, consequences)` | `consequences` = `(label, text)` rows (`("kept", "…")`); an empty label draws the text alone. `action` names `⏎` (`kill`, `enable`). Field = `Input::single_line` (max 16) |
| `handle_key(key) -> ConfirmOutcome` | `Pending` / `Confirmed` / `Cancelled`. `Esc` cancels; `⏎` is inert until `matches()` (typed text == `expected`, case-sensitive); every other key edits the field |
| `render(f, area, theme)` | Centred in `area`, `ds::panel` `Focus::Danger` (Double). Consequences, `Type <token> to confirm:`, the field with `n of m`, then `Esc cancel (default)` and `⏎ <action> (locked)` until it matches |
| counter | `n of m` counts the typed text only while it is a prefix of the token; any wrong letter shows `does not match`, so `CONFIRX` never reads `7 of 7` (#1399) |

Token rule (the #1261 ADR): the issue number for a per-session action
(kill), a word for a global one (bypass: `CONFIRM`). Users today: kill
(`App::open_kill_confirm`, state in `ScreenState::kill_confirm`) and the
bypass warning (`BypassWarningState::confirm`; `tui(running, queued)` is the `⌃B` run-only text, see Guards below; `with_text(title, consequences)` keeps `CONFIRM` with another text). `ui::draw_typed_confirm`
draws both last, over the whole frame. Both modes are text-input modes
(`is_text_input_mode`), so typed `q`, `M`, digits never reach a global key.

Bypass paths (#1411): the pool mode and the `▲ BYPASS` chip are set together.
`setup::setup_app_for_agent` reads the run's agent (`Config::effective_permission_mode_for`)
and calls `App::activate_bypass_from(source)` with `cli`, `config` or `agent <id>`;
Right before every spawn, `App::note_spawn_bypass(id)` lights the chip when
the session's own mode makes it run in bypass (log `mode <name>`, pool
default untouched), also after ⌃B turned the chip off while it was queued. In
Settings, choosing `bypassPermissions` for an agent or a mode is a pending
bypass request like the Sessions row (`settings/tabs/bypass_request.rs`):
`SettingsScreen::bypass_warning()` opens the Settings warning naming the key
it writes, `Esc` puts the last saved value back. Only the Sessions row and
the default agent put the pool in bypass on CONFIRM; a mode or another agent
is staged only (`SettingsScreen::bypass_target_effect` says where it applies:
sessions in that mode, or `maestro run --agent <id>`). A Ctrl+S save never turns
bypass on: `App::refuse_unconfirmed_bypass` keeps the pool out of bypass and
logs why; only a typed CONFIRM turns it on. A save turns bypass off only when
it moved the saved mode off bypass itself (a ⌃B or CLI bypass stays on).

### Hold to confirm — `crates/maestro-tui/src/tui/ds/confirm.rs` (#1260)

Implements §04 `confirm` and §05 "Quitting while agents run". No keyboard
enhancement flags are on, so terminals send no key release: a hold is a run
of key repeats, and a second press inside the window is the fallback.

| Item | For |
|---|---|
| `HoldToConfirm::new(code, mods)` | The hold key (`⌃Q` = `Char('q')` + `CONTROL`). `HOLD` = 0.5 s, `WINDOW` = 2 s |
| `handle_key(&key, now) -> ConfirmOutcome` | First press arms. A second press inside `WINDOW`, or repeats held for `HOLD`, confirm. `Esc` cancels; release events, `⏎` and every other key do nothing |
| `is_armed(now)`, `progress(now)`, `reset()` | Progress is `0` idle, `0.5` armed, up to `1` while held |
| `lines(key, action, now, theme)` | Two rows: the key chip, `hold to <action>`, a 16-cell bar, then `press <key> again` (armed) or `or press <key> twice within 2s` |

User today: Confirm Exit (`input_handler::QUIT_HOLD`, state in
`ScreenState::exit_hold`, drawn last by `ui::draw_typed_confirm`, sized from
its lines). Exit chords: ⌃Q and `q` quit at once when there is no live work.
Live work (`input_handler::has_live_work`) = pool active + queued sessions, a
queue executor that has not finished (also between items or awaiting a
decision), a completion / auto-PR job in flight, or a team run until its
result lands (`TeamWizardScreen::team_run_live`). The question names the most
specific work (`input_handler::live_work_question`). With live work, ⌃Q opens the dialog armed, `q` / ⌃C /
⌃X open it unarmed, and only the hold quits (`y` and `⏎` do nothing). In the
idle dialog `y` and ⌃Q quit. Exit chords ignore key release events. Once per
launch the run loop calls `announce_quit_key` (toast + activity log: ⌃Q quits,
TurboQuant is in Settings); it never blocks a quit. The first ⌃X shows
`⌃Q quits from anywhere`
(`ScreenState::quit_hints`). The hold reads `input_handler::quit_now`:
`ScreenState::quit_clock` when a test injects one, else `Instant::now`. The
TurboQuant on/off toggle is the Settings › TurboQuant › Enabled field
(`navigation::registry::TURBOQUANT_TOGGLE`); no chord toggles it.

### Other shared helpers (`crates/maestro-tui/src/tui/`)

| Module | Item | For |
|---|---|---|
| `keybinding_hints.rs` | `keybinding_hints_spans(fitted, copy_enabled, theme)` | Hint bar with dimmed inactive keys; pre-fit with `navigation::keymap::fit_hints_to_width` |
| `screens/mod.rs` | `sanitize_for_terminal(s)` | **Always** on text from GitHub / git / AI output before rendering |
| `icons.rs` | `icons::get(IconId::..)` | Nerd Font or ASCII icon (respects `tui.ascii_icons` / `MAESTRO_ASCII_ICONS=1`). Never paste raw glyphs |
| `spinner.rs` | `spinner_frame`, `tool_frame`, `spawning_frame`, `idle_pulse`, `animated_activity`, `thinking_activity` | Animation frames from the app tick |
| `marquee.rs` | `MarqueeState`, `visible_slice`, `needs_scroll` | Scroll text that overflows |
| `breadcrumb.rs` | `elide_breadcrumbs(labels, max_width, sep)` | Fit breadcrumb to width |
| `markdown.rs` | `render_markdown(input, theme, width)` | Markdown → `Text` |
| `clipboard_toast.rs` | `draw_copy_toast` | "Copied" confirmation (thin caller of `ds::toast`) |
| `budget_banner.rs` | `draw_budget_banner_if_alerting` | Budget alert banner |
| `gh_auth_warning.rs` | `draw(f, area, theme)`, `line(theme)`, `GH_AUTH_EXPIRED` | The one-line `⊘ gh auth expired · PR create paused · gh auth login, then ⏎ ⏎ on Dashboard` (#1280: the PR pipeline row's armed ⏎ is the retry; `fix:` dropped so it fits 80 columns) drawn on the log row while `App::gh_auth_ok` is false (#1241). Pure draw: the recheck is `app/gh_auth.rs` (one `gh auth status` on the blocking pool, before a PR action is refused), never the draw path |
| `agent_badge.rs` | `agent_label`, `agent_kind_for_id` | Per-agent label and kind; the colour is `theme.agent_color(agent_id)` |

### Shell rows: TabBar, CrumbBar, footer (`crates/maestro-tui/src/tui/ds/`, #1258)

Implements "Shell rules" and §04 `tab_bar` / `key_hints` from
`docs/design-system/index.html`. `ui::draw` lays out every mode as: status
bar, one shell row, main content, activity log, footer. Screens draw none of
these rows.

| Item | For |
|---|---|
| `ds::tab_bar::TABS` | The seven top-level screens: `1 Home` (`Landing`), `2 Dashboard`, `3 Issues`, `4 Milestones`, `5 Roadmap`, `6 Stats`, `7 PRD` |
| `ds::tab_bar::draw(f, area, active, theme)` | The shell row on a tab screen. Active tab is REVERSED + bold (reads under NO_COLOR); `? help` on the right when it fits |
| `ds::tab_bar::tab_for_digit(c)` / `tab_index(mode)` / `tab_label(mode)` | Digit → mode, and "is this mode a tab?" |
| `ds::crumb_bar::draw(f, area, &crumbs, state, theme)` | The shell row inside a flow (any mode that is not a tab): `Home › New issue`, elided with `elide_breadcrumbs`. `state: Option<Line>` is the right-aligned slot (`● unsaved draft` in the issue wizard, fetch age, write state), drawn beside the `Esc back  ? help` hints, which always show |
| `ds::crumb_bar::crumbs(stack, current)` / `crumb_label(mode)` | Crumb labels from the nav stack: tab name for a tab, else `breadcrumb_label` |
| `ds::key_hints::draw(f, area, &hints, pin_quit, theme)` | The footer: `key label` pairs, cut from the end at their drawn width, the quit hint `ds::key_hints::QUIT` pinned right (`pin_quit = false` only in the quit dialog). `QUIT` is `⌃Q quit` (#1260) |
| `ds::key_hints::from_pairs(&[(key, label)])` | A screen's `(key, label)` list as `InlineHint`s, in order |
| `ds::key_hints::draw_dimmed(f, area, &hints, dimmed, pin_quit, theme)` | `draw`, with the hints whose key is in `dimmed` drawn muted + DIM: shown, but they cannot act now. No screen dims a footer hint since #1294 removed the Overview mode (its `Enter` `c` `f` hints were the only ones, #1399); `ui::draw_footer` calls `draw` |
| `ds::bar_row::draw_left_right(f, area, left, right)` | One row with a flush-right part that drops when it does not fit |
| `Screen::footer_hints(&self)` | A screen's footer hints for its current state, most important first. Empty (the default) means the footer shows the mode's `mode_keymap` hints |

Rules: never draw a hint row inside a screen. Return the hints from
`footer_hints`; `screens_draw_no_keybinds_bar` in `tests/tui_design_system.rs`
fails CI on a screen that draws its own. Digits `1`-`7` switch tabs only on a
tab screen with no text field focused (see §3 Keybindings).

### Markdown block and readiness checklist (`crates/maestro-tui/src/tui/ds/`, #1252)

Implements `mdBlock`, `checklistPanel` and `readyStrip` from
`docs/design-system/index.html` (§04 Kit v2, §02.2 Issue wizard).

| Item | For |
|---|---|
| `render_markdown_with(input, theme, width, MarkdownOptions)` | The one markdown renderer with options. `MarkdownOptions::default()` is exactly `render_markdown`. `HeadingStyle::Bare` drops the `#` and draws the heading bold `accent_warning`; `inline_marks` turns `[TODO: x]` into a reversed warn chip (plus a plain space) and `#123` into `accent_identifier` (via `extract_issue_refs`) |
| `ds::md_block::md_block(input, theme, width)` | Preset `MD_BLOCK` (bare headings + inline marks) for wizard previews, critiques and issue bodies. Use this, not a second renderer |
| `ds::checklist::checklist_panel(f, area, title, &[CheckItem], focused, theme)` | Live checklist panel (Wide): `✓ ✗ ! ○` rows (`CheckState::{Ok, Missing, Warn, Pending}`), `n/m ready` on the top-right border |
| `ds::checklist::ready_strip(label, &[CheckItem], compact, width, theme)` | Its one-line form (Regular, Compact): `Draft 3/5 ready   ✗ Acceptance   …`. Lists only `Missing` and `Warn`; `compact` hides notes; cut with `…` at `width` |

Rules: `Pending` (`○`) is for steps not reached yet and is never red.
`ready_count` counts only `Ok` as ready, and every row (also `Pending`) in the
total. Meaning rides on glyph + BOLD/REVERSED, so both read under NO_COLOR.

### Status chip, gauge level, money (`crates/maestro-tui/src/tui/ds/`, #1251)

| Item | Returns | For |
|---|---|---|
| `status_chip::status_chip(status, theme)` | `Span` | `glyph word` for any `SessionStatus`, coloured by `status_color`, except `NeedsPr` (`status_needs_pr`) and `ConflictFix` (`status_conflict`) (#1353); `NeedsReview` / `FailedGates` / `Errored` are bold. Reads the global icon mode |
| `status_chip::status_chip_for_mode(status, theme, nerd_font)` | `Span` | Same, icon mode passed in (use it in tests) |
| `status_chip::status_word(status)` | `&str` | The chip word alone (`needs you`, `PR ready`, `gates failed`, ...) |
| `gauge::gauge_level(ratio)` | `GaugeLevel` | Spend and quota gauges: `< 0.6` `Low`, `0.6` `Medium`, `0.8` `High`, `>= 1.0` `Critical`. NaN / negative = `Low` |
| `GaugeLevel::style(theme)` | `Style` | `gauge_low` / `gauge_medium` / `gauge_high`; `Critical` = `gauge_high` + BOLD |
| `money::money(Option<f64>)` | `String` | The only dollar formatter: `$12.40`, `$0.00`, `<$0.01` under one cent, `$?` for `None` (unpriced). NaN, negatives, `-0.0` print `$0.00` (via `sanitize_cost`) |
| `money::money_total(spent, unpriced)` | `String` | A total over sessions where `unpriced` have an unknown cost (#1755): plain `money` when all are priced, `$?` when nothing priced was spent, `$6.42 + $?` when both. Never `$0.00` for spend maestro cannot price. The status bar and the Home budget chip use it |

Chip glyphs are `IconId::Chip*` in `crates/maestro-core/src/icons.rs` (Unicode with an ASCII fallback such as `[E]`). Context gauges do **not** use `gauge_level`: they keep the 50% / 70% thresholds that match the overflow actions (`compact_gauge_color`). Existing gauges and `format!("${:.2}")` call sites move to these helpers in the screen issues, not here.

### Status bar — `crates/maestro-tui/src/tui/ds/status_bar.rs` (#1257)

The one state-only row at the top of every mode (design `§04 StatusBar`,
Shell rules). `ui::draw` draws it for every screen, so no screen draws
budget, bypass or update state of its own. No key hints and no actions here.

| Item | For |
|---|---|
| `status_bar::StatusModel` | Plain data the bar shows: version, `FleetCounts`, spent / cap, `unpriced` (sessions with an unknown cost, #1755), quota badges, TurboQuant, `untrusted`, `bypass`, `update`, `continuous` (`(done, attempted)` while a continuous run is active) |
| `FleetCounts::from_sessions(sessions)` | Takes `(status, Place)` per session (`App::sessions_by_place`: `Active`, `Queued`, or `Kept` = a record in the finished list). `● run` (spawning, running, gates, CI / conflict fix, retry; active only: queued counts as wait, kept in the total only) · `◐ wait` (needs review, PR ready, interactive) · `✗ fail` (gates failed, errored). Empty pool shows `○ no agents` |
| `status_bar::draw(f, area, &model, theme)` / `draw_for_mode(.., nerd_font)` | One row on `surface_bar`. Left: brand, fleet, budget (`money_total` + `gauge_level`: `$? spent` / `$6.42 + $?/50` with unpriced sessions), `CONTINUOUS: n/m done` (reverse info + bold, only while a run is active), quota, `TQ:ON`. Right: `▲ BYPASS`, `UNTRUSTED`, `↑ <version> u` |
| `status_bar::segments(&model, width, theme, nerd_font)` | The `(left, right)` spans after dropping. Whole segments drop, never a cut value: update first, then TurboQuant, quota, the continuous chip, budget, fleet. A queued update drops last (#1489). Brand, `▲ BYPASS` and `UNTRUSTED` never drop |
| `status_bar::pinned_width(&model, nerd_font)` | Columns of the safety chips; an overlay on the bar row (upgrade progress) stays left of them |

Rules: `UNTRUSTED` shows exactly when `App.workspace_trusted` is false. The
update notice has one place: the `↑ <version> u` chip (the activity log line
carries no version). Breadcrumbs and key hints are not part of this row.

`StatusModel.update` is a `status_bar::UpdateChip` (#1267): `Available(version)`
draws `↑ <version> u`; `Queued { after }` draws `↑ queued · after N agents`
(`after 1 agent`, `until idle` at 0) and has no `u` hint. An available chip
drops first; a queued one drops last (#1489), so it shows at 80x24. The queued state is `UpgradeState::Queued`; "busy" is
`input_handler::has_live_work`, never a copy.

### Sub-tabs, filter chips, KPI tile, tree prefix (`crates/maestro-tui/src/tui/ds/`, #1256)

Implements `subTabs`, `filterChips`, `kpiTile` and `treePrefix` from
`docs/design-system/index.html` (§04 Kit v2). Screens adopt them in their own issues.

| Item | Returns | For |
|---|---|---|
| `sub_tabs::sub_tabs(&[SubTab], active, theme)` | `Line` | Sub-view strip: `d Detail   f Output   v Gates ✗`. `SubTab { key, label, badge }`; the key is bold `keybind_key`, the badge `text_muted`; the active tab is REVERSED + bold. `active` out of range = none active |
| `filter_chips::filter_chips(&[FilterChip], width, theme)` | `Line` | Active filters ` label:tui ✕ `, REVERSED with a bold value. Chips that do not fit `width` collapse into a muted `+n` (`n` = hidden chips); the line never passes `width` |
| `kpi_tile::kpi_tile(f, area, &KpiTile, theme)` / `kpi_tile_for_mode(.., nerd_font)` | — | One KPI in a panel, height `KPI_TILE_HEIGHT` (4). `KpiState::Ready { value, delta, spark, context }`: bold value, `KpiDelta { text, trend }` with `Trend::{Up, Down, Flat}` glyph `↑ ↓ =` (ASCII `^ v =`), a ratatui `Sparkline` of the last 6 (tile < 26 wide) or 12 points, and one muted context line. `KpiState::Empty { reason }` draws the reason (`no runs yet`), never a fake `0` |
| `tree_prefix::tree_prefix(last_path, ascii)` | `String` | Tree row prefix, three columns per level: `├─ `, `└─ `, `│  ` (ASCII `|- `, `` `- ``, `|  `). `last_path[i]` = the ancestor at level `i` is a last child; the final entry is the row. Empty path = root, no prefix |

Rules: meaning rides on REVERSED / BOLD and glyphs, so every piece reads under
NO_COLOR. The delta colour is neutral: whether up is good depends on the metric,
so say it in the context line.

### Toast (`crates/maestro-tui/src/tui/ds/toast.rs`, #1254)

Implements `toast` from `docs/design-system/index.html` §04 (Components, Kit v2). The one toast: never draw a second banner.

| Item | For |
|---|---|
| `Toast::new(Severity, message)` / `Toast::undoable(message, undo)` | Build a toast. `Severity::{Success, Info, Warn, Error}`. An undoable toast is a success toast with a `^Z undo` countdown for `UNDO_WINDOW` (5 s) |
| `App::push_toast(toast, now)` | Show it. Success / info live 3 s, warn 6 s, error stays until `Esc`. One toast is visible: a newer one replaces the older, errors queue (at most 5; a sixth drops the oldest, #1382) |
| `ToastUndo` | `Box<dyn FnOnce(&mut App)>`: what `Ctrl+Z` runs. Which actions get one is each screen's call |
| `ds::toast::draw(f, area, &ToastView, theme)` / `draw_for_mode(.., nerd_font)` | Rounded `surface_overlay` box at the bottom right of `area`, above its last row; glyph + severity word (`ok`, `info`, `warn`, `error`) in the severity colour, bold. `ui::draw` draws `app.toasts` after every screen, so screens never call it |

Message text goes through `sanitize_for_terminal` inside `draw`. Glyphs and
the countdown bar come from `icons::get_for_mode` (`CheckCircle`, `DotFill`,
`Warning`, `XCircle`, `GaugeFilled`, `GaugeEmpty`), so ASCII mode works.

### Command palette (`crates/maestro-tui/src/tui/ds/palette.rs`, #1255)

Implements `palette` from `docs/design-system/index.html` §04 and the §06
`⌃K` row. `⌃K` opens it on any screen, except while a text field has focus
(the field keeps `⌃K`) or a modal is up. #1657: a focused canonical `Input`
(`Screen::focused_input`) gives `⌃K` to the palette, even in Insert mode.

| Item | For |
|---|---|
| `registry::actions_on(bindings, mode)` | The actions reachable on a screen: Global plus its screen block, one binding per action (the first chord), hidden aliases and `⌃K` left out. The palette lists these; Help (#1398) can read the same list |
| `registry::PALETTE_COMMANDS` / `PaletteCommand` | `(label, command, Option<(key, screen)>)`: commands with no global key, declared next to the bindings (`network`; #1265: `TurboQuant dashboard` (`Q` on Dashboard), `Settings (session-complete modal)` (#1678: renamed so `sett` finds Settings), `review concerns`; #1280: `retry PR (Dashboard PR pipeline)` opens the Dashboard on the first pending PR row and writes nothing; #1648: `copy input`, kept only when the focused `Input` has the clipboard on, see `App::palette_keep_copy_input`). Declared in `registry_palette.rs`. the key is shown at the right of the row only on its screen |
| `palette::entries(bindings, mode, disabled)` | One `Entry` per action, then the palette-only commands. `disabled` takes the entry's `Run` and returns the reason it cannot run (`review concerns` with no review); it shows with `⊘` and ⏎ does nothing |
| `palette::fuzzy_hits(query, label)` | Case-insensitive subsequence match; the hit indices are drawn `UNDERLINED` |
| `PaletteState` (`app.palette`) | The open palette: a canonical `Input` query (keys go through `feed`), the selection. `handle_key` returns `Outcome::{Open, Close, Run}`; `draw` dims the whole frame, then draws the Rounded box on `surface_overlay` with an `INSERT` chip |

⏎ closes the palette and runs the entry: a tab opens its screen, any other
binding goes through `handle_key` as its own key, so a destructive one
still asks first. A new binding in `registry()` shows up with no palette
edit. While open the palette counts as text input (`is_text_input_mode`)
and blocks the log drawer; a quit chord closes it.

### Activity log pane and log drawer (`crates/maestro-tui/src/tui/ds/log_drawer.rs`, #1263)

Implements the Activity log row of "Shell rules" in `docs/design-system/index.html`. The pane is drawn only on Home, Dashboard and the session Overview; other screens draw no log row. Decision: `docs/design-system/decisions.md` (2026-11-17).

| Item | For |
|---|---|
| `ActivityLog::take_alerts()` | WARN/ERR entries since the last call. `ui::draw` turns them into toasts (`App::push_toast`) when neither the pane nor the drawer is visible, and drops them when one is. Screens never call it |
| `ActivityLog::drawer_open` | The drawer state. `Ctrl+L` opens it (`handle_global_shortcuts`). While shown it is modal: `handle_key` swallows every key except `Ctrl+L` / `Esc` (close) and the quit chords before it (`Ctrl+C`, `Ctrl+X`, `ConfirmExit`); the footer shows only `Esc Close log  ⌃L close` |
| `ui::log_drawer_blocked(app)` / `ui::log_drawer_shown(app)` | Under the help overlay or a modal (`ConfirmExit`, `ConfirmKill`, `BudgetPreSpawn`, `QueueExecution`, `QueueConfirmation`, `CompletionSummary`, `ContinuousPause`, `HollowRetry`, `AdaptFollowUp`, `CiErrorReview`, `SessionSwitcher`, `BypassWarning`) or a confirm inside a screen (Settings discard, Interaction End chat, Adopt picker / Fleet board live confirm) the drawer is hidden but stays open, and `Ctrl+L` / `Esc` go to the modal. It comes back when the modal closes |
| `ds::log_drawer::draw(f, area, rows, &log, theme, nerd_font)` | Rounded `Focus::Overlay` box on `surface_overlay`, the last `rows` rows of `area` (clamped), local time. `ui::draw` passes the main area and `tui.layout.activity_log_height` (same rows as the pane) |
| `ActivityLog::draw_block_in_zone(.., block, ..)` | The log lines inside a caller's block (the drawer's overlay panel) |

The Interaction composer clears its input with `Ctrl+G` (`Ctrl+U` stays ratatui-textarea's undo). Rules: log a WARN/ERR to tell the user something went wrong off the log screens; do not also push a toast for the same event. Interaction and session views keep their own transcript; they are not the Activity pane.

### Needs-you queue and terminal title (`crates/maestro-tui/src/tui/ds/attention.rs`, #1259)

Implements `AttentionQueue` (`ds::attention_queue`) from `docs/design-system/index.html` §04, the Needs-you panel of §02 Home, and the §05 "Missing an agent that waits on you" title count. Decision: `docs/design-system/decisions.md` (2026-11-17, Needs-you queue).

| Item | For |
|---|---|
| `attention::rank(&AttentionInput)` | Pure ranking over plain data (`SessionSignal`, `doctor_failures`, `gh_auth_lost`, `BudgetSignal`, `QuotaSignal`); no `App` needed. `AttentionKind::{Error, NeedsReview, NeedsPr, Resource}` in that order: gates failed / errored sessions, failed doctor checks and lost gh auth, then review, then PR ready, then budget and quota. Kind first, then the oldest `since`; undated items after dated ones; ties keep input order |
| `AttentionItem` | `kind`, `subject` (`Subject::Session { id, issue, status }`, `DoctorCheck`, `GhAuth`, `Budget`, `Quota`), one sanitized `reason`, the `action` word (always on `⏎`), `since` |
| `attention::draw(f, area, items, QueueView, theme, nerd_font)` | `Needs you (n)` panel (`ds::panel`, Thick when focused). Row: chip (`status_chip` for sessions; `✗ doctor`, `✗ gh auth`, `⚠ budget`, `⚠ quota`), subject, reason (cut with `…`), age, `⏎ action`. The selected row uses the focused selection style. Empty: `Nothing needs you. Start something: i f a` plus a key line when `fleet_busy` is false; `All clear. Agents are working.` when true |
| `attention::terminal_title(n)` | `maestro`, or `(n) maestro` when `n > 0` |
| `attention::exit_title()` | `maestro`: written by the quit restore in `tui::run`, so no stale count stays in the shell tab |
| `App::attention()` / `App::attention_input()` | The queue from App state: pool sessions, the Home doctor warnings, `gh_auth_ok`, the budget enforcer when it alerts, quota windows at 80% or more |
| `App::sync_terminal_title(out)` | Writes the title only when it changed. The run loop calls it after each draw |

Rules: one action per row, always `⏎` (no per-row letters; `p` already means PRD on Home). The panel and the `⏎` jump are live on Home since #1264: see "Home Mission Control and Fleet table" below.

### Home Mission Control and Fleet table (`screens/home/mission/`, `ds/fleet_table.rs`, #1264)

Implements `§02 Home: Mission Control` of `docs/design-system/index.html` (the mock's home layout and its Actions, Fleet, quota panel, quota strip and Milestone drawings). `TuiMode::Landing` draws it; the Release Console no longer draws on Home. Decision: `docs/design-system/decisions.md` (2026-11-17, Home Mission Control). The Needs-you panel and its `⏎` jump from the section above are live here.

| Item | For |
|---|---|
| `screens::home::mission::draw(f, area, &MissionView, &mut MissionControl, bp, theme, nerd_font)` | Wide: Actions + Milestone · Needs you / Fleet · Budget & quota (the rest of the right column is the Insight slot). Regular: right column drops, quota is a one-row strip on top. Compact: strip / Needs you / Fleet, Actions by key only. `bp` is the terminal's breakpoint (the body is shorter than 24 rows at 80x24). The Activity pane under it stays the shell's |
| `App::mission_view(now)` / `MissionView` | Plain data Home draws: ranked `attention`, `FleetRow`s for every pool session, `fleet_busy`, budget rows (`spend` vs the global cap, then each fresh quota window), `MilestoneCard`, `ActionGate`, `now` |
| `ACTION_GROUPS` / `actions()` | RUN `d f a` · PLAN `i m r p h` · INSIGHT `s t S` (`S` Settings, the Dashboard's letter, #1678). Labels and targets come from the landing `MENU_ITEMS`, so the letters stay the same. Quit is not an action (global `q`) |
| `disabled_reason(key, &ActionGate)` | `i m h` → `gh signed out` when `gh_auth_ok` is false; `h` → `no milestones yet` once stats loaded with no open milestone (unknown is not "no"). A disabled row draws its key and label muted + DIM with `⊘` on the right, and one `⊘ key reason` line under the groups. Its letter and `⏎` on it do nothing |
| `MissionControl` (`ScreenState.mission_control`) / `handle_key` | Needs you has focus on open. `Tab` / `BackTab` switch Needs you ⇄ Actions (not on Compact), `j k ↑ ↓` move, `⏎` runs the row, letters run actions from any panel, `n` release notes |
| `mission::dispatch::dispatch_input(app, event)` | Home keys, routed like the PRD screen. `⏎` on a session row opens the Dashboard with that session marked by id (`dashboard.list.selected = WorkKey::Session(id)`, #1509; the rebuild keeps it while the session is listed); doctor / gh auth / budget / quota rows open Dashboard. Ctrl / Alt chords are ignored here |
| `ds::fleet_table::draw(f, area, &[FleetRow], compact, theme, nerd_font)` | `Fleet (n)` panel: `STATUS ISSUE TITLE MODEL CONTEXT COST TIME`, Compact `STATUS ISSUE TITLE CTX COST`. Chip via `status_chip_for_mode`, cost via `money` (`$?` unpriced), context with its 50% / 70% steps. Empty: `No agents yet. i new issue` |
| `ds::gauge::bar(ratio, width, nerd_font)` | `(filled, empty)` cells from `GaugeFilled` / `GaugeEmpty` (`▓░`, ASCII `#-`); ratio clamped to `0..=1`, NaN empty. Colour the filled part with `gauge_level(ratio).style(theme)` |

Rules: no key hints in Home panel titles (they live in the footer: `Enter Open  j/k Move  Tab Next panel`). Home draws no logo after the first run (#1279) and no link chart (`home_no_decoration_after_first_run` guards it). Full-app Home snapshots leave session times unset so they do not depend on the clock.

### Home Insight column and first-run logo (`screens/home/mission/insight.rs`, #1279)

Implements the What's new card of `§02 Home: Mission Control` (`whatsNew()` in `docs/design-system/index.html`) and finding 5 ("Big logo only on first run"). Decision: `docs/design-system/decisions.md` (2026-11-20, Home What's new and first-run logo).

| Item | For |
|---|---|
| `MissionView.whats_new` / `WhatsNew { version, items }` | The card's data. `WhatsNew::installed()` reads up to four highlights of `CARGO_PKG_VERSION` from the embedded CHANGELOG; `App.whats_new` holds it, so tests set a fixed card and snapshots do not change with CHANGELOG.md |
| `insight::whats_new(f, area, &WhatsNew, theme)` | Wide only, under Budget & quota: `What's new v<version>`, one ` + text` line per highlight (cut with `…`), then ` n all notes` (the key is not in the title). No highlights: ` No notes for v<version>.` Sized to its lines |
| `MissionView.first_run` / `App.first_run` | `true` when no `maestro-state.json` existed at start (`commands::dashboard::is_first_run`); every quit saves the state file, so later runs are `false` |
| `insight::first_run_logo(f, area, theme, nerd_font) -> Rect` | First run only: the landing logo (`landing::draw::header_for_width`) and `v<version>` on top of Home, when 24 body rows are left under it; returns the area Mission Control gets. A short terminal skips the logo |

Rules: the Throughput and Change mix cards of the design are not drawn yet (no measured throughput source); the network chart stays off Home, and palette `network` opens Network diagnostics (`screens/network/`, #1491): it opens `measuring`, then shows the reachability, `gh round trip` and auth rows the `gh` probe measured (#1610), each value or `not measured` (see the 2026-12-01 and 2026-12-02 Network diagnostics entries in `docs/design-system/decisions.md`). Tests: `snapshot_tests/home_insight.rs`.

### Wizard frame and stepper (`widgets/wizard_frame.rs`, `ds/stepper.rs`, #1274)

Implements the shared wizard frame of `docs/design-system/index.html` §02.2 (Create issue) and §02.3 (Create milestone), reused by §02.11 Adapt and the team wizards: `stepper()` and `field()` with errors on the bottom border. Decision: `docs/design-system/decisions.md` (2026-11-21, Shared wizard frame).

| Item | For |
|---|---|
| `ds::stepper::stepper_line(Steps { labels, current, errors, skipped }, row_width, room, theme)` / `ds::stepper::draw(f, area, steps, theme)` | One-row progress: `✓ Goals ─ ✗ References ─ ● Plan ─ ○ Create` (done, error, current, ahead; an error wins). `skipped` (#1757): steps before `current` that did not run, drawn `○`; wizards pass `&[]`. A `current` past the last label means the flow is over: the collapsed form is the glyph track alone. When the row is below `COLLAPSE_BELOW` (100) columns, or the labels do not fit in `room` (the row minus a state slot), `Step 3/4 · Plan   ✓✗●○   next Create`, fitted with `ds::fit::ellipsize_line` (ends in `…`, never a silent cut) |
| `WizardFrame::draw_stepped(f, area, theme, WizardStepHeader { steps, current, errors, state }, Option<WizardChecklist { title, items }>, \|f, body\| ..)` | The new frame: stepper row with the `state` span flush right (`● draft saved 12s ago`, a writes ledger; each wizard owns its draft). The stepper gets only the room left of the state, so it collapses before the state is dropped, body, and the checklist. No footer row: hints come from `Screen::footer_hints`, errors sit on field borders |
| `wizard_frame::layout(area, bp, has_checklist) -> WizardLayout` | The frame's rects. With a checklist: Wide splits the body `[Fill(1), Length(CHECKLIST_WIDTH = 42)]` for a `ds::checklist::checklist_panel`; Regular and Compact add one `ds::checklist::ready_strip` row under the stepper instead (notes hidden on Compact) |
| `wizard_frame::field_block(label, focused, error, theme)` | A form field's block: `theme.styled_block` (Plain / Thick on focus); an error turns the border `accent_error` and puts ` ✗ message ` on the bottom border |

Rules: `WizardFrame::draw` (3-row `Step i/n: label` header, footer error + hints) stays as the compatibility path until each wizard migrates (#1281–#1284); new wizard code uses `draw_stepped`. The CrumbBar stays the shell row drawn by `ui::draw`, so the frame shows its state on the stepper row. The new types are re-exported from `widgets` next to the old ones. Tests: `ds/stepper.rs`, `widgets/wizard_frame_tests.rs` (`stepper_{wide,collapsed}`, `wizard_frame_checklist_wide_only`, `wizard_field_error_border`, full-screen `wizard_frame_compact_80x24` and `wizard_frame_wide_checklist`).

### Dashboard cockpit (`screens/dashboard/`, #1280)

Implements `§02.1 Dashboard: operations cockpit` of `docs/design-system/index.html` (its work list, session detail and PR detail drawings). `TuiMode::Dashboard` draws it; every route to the old session grid lands here (#1294 removed the `TuiMode::Overview` alias; `App::new` starts on Dashboard, `commands::dashboard` asks for Landing). Decision: `docs/design-system/decisions.md` (2026-11-21, Dashboard cockpit).

| Item | For |
|---|---|
| `WorkList::rebuild(sessions, open_prs, pending)` / `WorkKey` / `Group` | One list, three groups: Sessions (pool order; `FailedGates` and `Errored` stay here), PR pipeline (open PRs under CI polling by number, then the restored `PendingPr`s), Finished · this run (`Completed`, `Killed`). The selection is a `WorkKey`, not an index; it falls back to the first row when its key is gone. Headers are not stops for `j k ↑ ↓` |
| `pipeline_stage(status)` | `(current, failed)` step of `run ─ gates ─ push ─ PR ─ CI`; the detail draws it with `ds::stepper::stepper_line` (a failed step is `✗` + `accent_error`; Compact gets `Step n/N`) |
| `ScreenState::dashboard` (`screens::dashboard::Dashboard`) | Rows, selection, the armed `⏎` of a pending PR row (`ArmedEnter` + `armed_for`), and a test clock |
| `dashboard::dispatch::dispatch_input(app, event)` | Taken before `HomeScreen`, whose letters (`QUICK_ACTIONS`, `n`, `R`) still answer the rest. `j k ↑ ↓` move; `⏎` opens a session's Detail, an open PR's PR list, or arms a pending PR (second `⏎` within `ARM_WINDOW` runs `App::trigger_manual_pr_retry`); `X` opens the TypedConfirm kill (`App::open_kill_confirm`, live sessions only); `l` the session log; `D` dismisses finished sessions, but on a pending PR row `D D` drops that entry (`Dashboard::drop`, a `ds::confirm::HoldToConfirm`; `App::drop_pending_pr` saves the state at once, #1844); `e` opens the CI Error Review while a check fails (taken in `handle_global_shortcuts`). Any other key disarms, also keys that never reach the screen (`dispatch::note_key`, first thing in `handle_key`: tab digits, overlays, chords); `Esc` while armed only disarms. Every move copies the marked session into `PanelView::selected` (`usize::MAX` on a PR row), so Detail opened with `⏎` kills (`X` / F10), goes full screen (`f` / F3) and copies (`c`) the session it shows |
| `pr_lock_reason(pending)` | `PermanentlyFailed`, `Retrying` (a create is running) and `RetryScheduled` (one is queued) rows are `Blocked` (Enter inert, the bar says why), so ⏎ ⏎ never starts a second `gh pr create`. A signed-out gh does not lock: the retry is the gh call that turns `gh_auth_ok` back on; the detail says to run `gh auth login` |
| `app::pr_retry::pending_pr_keys(p)` / `pending_pr_retry_allowed(p)` | #1844: the one string a pending PR offers, `⏎ ⏎ retry · D D drop` or `D D drop`. The row tail, the detail `keys` line, the restore log line and the footer (`dispatch::pr_row_footer`) all read it; `pr_lock_reason` is `None` exactly when it offers the retry. `pr_retry::is_deterministic_pr_error` marks GitHub refusals a retry cannot change (`No commits between`, …): such an entry starts `PermanentlyFailed` and is never retried |
| `dashboard::draw::draw(f, area, &view, &mut dash, bp, theme, nerd_font)` | View strip (`o Ops` drawn; `c t` open the Cost and Token screens; `g` muted until the Deps view), then Work list + detail: Wide 66 / Regular 58 columns beside it, Compact stacked. Rows reuse `status_chip_for_mode`, `money`, `ellipsize_line`; overflow shows `↓ n more` on the bottom border. The Activity pane under it stays the shell's |
| `pending_chip(status, theme, nerd_font)` / `ci_chip(checks, ..)` | PR rows: `◐ needs retry`, `○ auto-retry`, `↻ retrying`, `✗ stopped` (chip icons, so ASCII mode works); open PRs `◆ CI running`, `↯ CI failing`, `✓ CI passed` |

Rules: kill is `X` + TypedConfirm here and in Detail, `k` is "up" here. The ⌃K palette has `retry PR (Dashboard PR pipeline)` (opens this screen on the first pending PR row) and `agent graph (Deps › files)` (#1292: opens the Deps files lens, also `g g`; off with `views.agent_graph_enabled = false`). The launcher's `s Status` is gone (it opened this screen). A GitHub write from this screen goes through the armed bar (`ArmedBar` with `pr_write_description`). The registry block (`Scope::Screen(TuiMode::Dashboard)`) feeds the footer. Not drawn yet: the Cost, Tokens and Deps sub-views, the PR pipeline header's retry-all, Tab focus into the detail, `r` re-run gates and `v` gate output (they keep their old keys or come with their own issues). Tests: `screens/dashboard/rows_tests.rs`, `screens/dashboard/dispatch_tests.rs`, `screens/dashboard/reach_tests.rs`, `snapshot_tests/dashboard_cockpit.rs`.

### Session screen (`screens/session/`, #1288)

Implements `§02.13 Status: session views` of `docs/design-system/index.html` (screen, header, sub-view strip, switcher). Decision: `docs/design-system/decisions.md` (2026-11-24, Session screen).

| Item | For |
|---|---|
| `TuiMode::Session { id, view: SessionView }` | One screen for one session. `SessionView::{Detail, Output, Log, Gates, Events}` (strip order in `SessionView::ALL`, key lookup `SessionView::for_key`). Build it as `TuiMode::Session { id, view: SessionView::X }` (#1294 removed the old `Detail(id)` / `Fullscreen` / `LogViewer` / `GateOutputViewer` / `CallLog` constructors); patterns match `TuiMode::Session { view: SessionView::X, .. }` |
| `screens::session::draw(f, app, id, view, area, theme, tick)` | Header (3 rows), strip (1 row), then the view body: `detail::draw_detail_with_claims`, `fullscreen::draw_fullscreen`, `log_viewer::draw_log_viewer`, `gate_output_viewer::draw_gate_output_viewer`, `call_log::draw::draw_call_log`. A session gone from the pool says so (`Esc back`); Log still reads the file |
| `screens::session::header(s, now, frame_width, width, theme, nerd_font)` | The Dashboard detail pane's first lines, word for word: status chip · model · elapsed · cost · retry, the title, `PIPELINE` stepper. It calls the pane's own `dashboard::detail::session_header` and `stepper`; `session_header_matches_dashboard_pane` draws both |
| `screens::session::strip(view, session, theme)` | `ds::sub_tabs` with `d f l v e`; Gates badge `✗` when a gate failed, Events badge = call count |
| `screens::session::open_view(app, id, view)` | Strip key: switch the view in place (no nav push, so `Esc` goes back to the opener) and reset that view's scroll |
| `screens::session::output::OutputScroll` | Output follows the tail; any scroll up stops it (the view stays on its row while output lands), `End` (or scrolling back to the tail) follows again. The border says `following` or `n rows below · End follows` |
| `session_switcher::SessionSwitcher { selected: Option<Uuid>, filter_text }` | `w`: typing filters at once (issue #, title, prompt, status), `Backspace` deletes, `↑ ↓` move; rows ranked by urgency (failed, needs review, PR / CI / conflict fix, running, done). The selection is an id: kept while it matches, none while it is filtered out |

Rules: every session view takes every key (`input_handler::handle_session`); nothing falls through to the Overview keys, whose targets are a list position. Detail: `X` kills the session on screen (TypedConfirm), `c` copies its last reply, `w` switcher; F3 / F10 and copy read the shown id through `App::focused_session_id` (the panel selection only off the session screen). Events: `End` follows (was `f`, now the Output key). Gates: `Esc` returns to the completion summary when one is open, else back; the hint says which (`q` is never "back", it is the global quit). Registry: each view is its own `Scope::Screen` (`Scope::encloses` compares the view), the strip keys are hidden `Action::OpenView` bindings (the strip shows them). Tests: `screens/session/tests.rs`, `session_switcher_tests.rs`, `app/types.rs` `session_views_round_trip_the_nav_stack`.

### Milestones tab and Run queue (`screens/milestone.rs`, `screens/run_queue.rs`, #1269)

Implements `§02.9 Milestones: work a milestone` of `docs/design-system/index.html` (milestone row, issue row with status chip, Run this milestone card, Run queue). Decision: `docs/design-system/decisions.md` (2026-11-24, Milestones run plan).

| Item | For |
|---|---|
| `milestone_plan::plan_milestone(issues, known, claimed, per_session_cap_usd)` | The one plan behind the START column, the issue levels, the card and the Run queue: `work::run_plan` over the fetched bodies (`parse_blocked_by`, `files_to_modify_from_body`). Claims are the `maestro:in-progress` label plus `claimed` (live sessions, `run_queue::live_claims`). `fetch_milestones` lists the open milestones, then looks up each blocker the open-only lists did not return (`unfetched_blockers`, `resolve_blockers`; every fetch, no cache reuse); fresh lists win over looked-up copies. A closed blocker is satisfied; a failed lookup stays unknown, and `owner/repo#5` is `OtherRepo`: `run_plan` holds the issue as blocked outside |
| `MilestonePlan::readiness(n)` / `start_count()` | `IssueReadiness` per open issue (`Ready`, `Waits`, `BlockedOutside`, `Claimed`, `Unknown`); START counts wave 1, what `⏎` in the Run queue launches |
| `MilestoneScreen::set_milestones(entries, failed, per_session_cap_usd)` / `set_claimed(live)` / `plan_for(n)` | Replaces the list and plans each milestone once per fetch (`data_handler` calls it; the fetch also fills `issue_cache`). A milestone whose issue fetch failed has no plan and shows `issues not loaded (…); r retries`; a cycle shows `not planned:` with its members. `ui.rs` feeds `set_claimed` every frame (plans again only on change), and the Run queue opens on `plan_for`, so START and the Run queue never disagree |
| `milestone_rows::milestone_row` / `issue_row` / `summary` / `run_card` / `legend` | One row per milestone: name, an `accent_info` bar (`ds::gauge::bar`, dropped below `BAR_MIN_WIDTH` columns), `done/total`, `n ready` (`0 ready` muted). Issue rows: `readiness_chip` (chip icons, ASCII fallback; `row_line` fits a row with a right note), number, title, the blocker on the right (`ellipsize_line`). The card says what `R` would do |
| `run_queue::RunQueue` in `QueueConfirmationScreen::from_run` | `R` returns `ScreenAction::PlanRun`; `run_queue::open_run_queue` plans and opens it. Summary sentence, `WAVE n` / `NEEDS A DECISION` / `DEFERRED` groups with a reason per row, run bar with the worst case (`ds::money`). `⏎` opens the shared `launch_dialog` on wave 1; its confirm is the only spend step (one issue `LaunchSession`, several `LaunchQueue`, `Ctrl+U` unified). `Esc` goes back, nothing launched |
| `LaunchDialog::footer_hints()` | The dialog's footer hints, shared by Issues and the Run queue |

Rules: `R` never spawns. Only wave 1 launches from the Run queue: a later wave needs its blockers merged first, so it is planned again with `R`. The Run queue's dialog is a text surface (`desired_input_mode` is `Insert` while it is open). Not built yet: Space include/defer, `+ −` at once, `g` go to blocker, the detail panel, Tab focus Milestones → Issues → Preview, the DoR strip in the preview. Tests: `screens/milestone_plan_tests.rs`, `screens/run_queue_tests.rs`, `snapshot_tests/milestone_run_plan.rs`.

### Usage views: Cost and Tokens (`screens/dashboard/usage.rs`, `screens/dashboard/cost.rs`, `screens/dashboard/tokens/view.rs`, #1289)

Implements `§02.14 Usage: cost, tokens and TurboQuant` of `docs/design-system/index.html` (Reimagined: view strip, KPI row, Spend by session, Budget, TurboQuant savings; Implementation). Decision: `docs/design-system/decisions.md` (2026-11-24, Usage views). This section supersedes the cockpit row above that says `c t` open the old screens.

| Item | For |
|---|---|
| `usage::View::{Ops, Cost, Tokens}` in `Dashboard::view` | The Dashboard body. `o c t` switch it (`dispatch`, registry block, hidden from the footer because the view strip shows them); `Esc` in Cost / Tokens goes back to Ops first. The Work list selection (`WorkList::selected`) is shared, so `⏎ X l` act on the same session in every view. Cost and Tokens list no PR rows: entering them moves a PR selection to a session (`WorkList::keep_on_session`), `j k` step session rows only (`move_session`), so `⏎` never arms a hidden PR row. `navigate_to(Dashboard)` opens Ops; going back returns to the last view (`usage::navigate_target`) |
| `usage::open_view(app, view)` / `usage::open_agent_graph(app)` | `navigate_to(TuiMode::Dashboard)` then the view: F4 / F5, `$` / `t` and ⌃K land on Cost or Tokens (#1294 removed the `CostDashboard` / `TokenDashboard` / `AgentGraph` aliases, `screens/dashboard/open.rs`). The TurboQuant mode is removed; the ⌃K `TurboQuant (Dashboard › Tokens)` entry opens Tokens |
| `usage::Usage` (in `DashboardView::usage`) | What the views read, filled by `dispatch::split` from state and config only: `total_cost`, `[budget]`, `start_time` (scope line `this run · since 10:00 UTC`), TurboQuant on/bits, quota badges and source. `Dashboard::wall` pins the clock in tests |
| `usage::budget_thresholds(&BudgetConfig)` | The Budget panel's "What happens" list (alert = `total × alert_threshold_pct`, per-session cap, total cap), worded after `App::check_budget`. Never literals |
| `usage::draw_budget` / `budget_height` | Spent of cap on a `ds::gauge::bar` (0.6 / 0.8 / 1.0), the three thresholds (`← now` once crossed), the cap note and the unpriced count. No `[budget]` says no cap applies |
| `usage::draw_session_table(.., tail, ..)` | A Usage table over the Work list's session rows (Ops `row_line` + `mark`, group headers), a right-aligned column header, and the empty state (`○ Nothing has run yet` · `start work from 1 Home`) |
| `quota_panel::draw` / `quota_panel::height` (#1497) | Quota windows under Budget in Cost, from `Usage::quota_windows` (`App::quota_providers`, the windows the refresh holds; no fetch in draw). Wide and Regular: a bordered panel with a gauge per window; Compact: a borderless one-line-per-provider strip. Off, not measured and not reported are words, never 0%. Stale is muted and says `stale` |
| `usage::draw_kpis` / `usage::ready` | `ds::kpi_tile` row: Wide 4, Regular 3, Compact 2 tiles. A tile with nothing to show uses `KpiState::Empty` with its reason |
| `cost::draw` | KPI (Spent, Rate = spend ÷ time this run, To cap, Sessions with `running · failed · avg`), Spend by session (model, share, cost, cost against the per-session cap, elapsed from 100 columns; unpriced reads `$?` and `no cap`), Budget at 58 / 48 columns, stacked on Compact |
| `tokens::view::draw` | KPI (Tokens + in / out / cache, Cache hit, TurboQuant, Spent: under it `+ $? from N unpriced` like the Cost tile, via `SpendFacts::unpriced_ctx`), Per-Provider Usage (`tokens::draw_rollup_top`, the quota injection seam that `draw_token_dashboard_with_quota_and_badges` and its tests share), Tokens by session on `draw_session_table` (kept selection marked), and `turboquant_dashboard::draw_turboquant_panel` |
| `turboquant_dashboard::{classify_savings, savings_of, draw_turboquant_panel}` | `✓ measured` (fork handoffs) and `~ estimate` (a ceiling, or `would save` when off) are separate rows, never one total; the formula is printed; on/off is `TURBOQUANT_TOGGLE` |

Rules: every dollar on these views is `ds::money` (`usage_money_formatting` scans every `$` over a NaN / negative / `-0.0` fixture); rates are `$/MTok`. Not drawn yet: Spend less, the By model rule, the burn-rate sparkline, `b` / `,` / `r` keys and a per-view Activity pane rule (the shell still draws it). Tests: `snapshot_tests/usage.rs`, `snapshot_tests/usage_keys.rs`, `snapshot_tests/usage_money.rs`, `snapshot_tests/cost_dashboard.rs`, `snapshot_tests/turboquant_dashboard.rs`.

---

### Teams overview, preset card, Compose (`widgets/preset_card.rs`, `screens/team_wizard/`, #1286)

Implements `docs/design-system/index.html` §02.16 (Teams: entry, Compose, Manage). Decision: `docs/design-system/decisions.md` (2026-11-24, Teams overview).

| Item | For |
|---|---|
| `preset_card::draw_preset_card(f, area, theme, &team, &health, focused)` | One team preset on a card (shared with Teams Launch, §02.17): name + tier chip in the title (`tier_word`: `BUILT-IN` / `USER` / `PROJECT`, always the word), shape on the right border, the shape as a flow (unbound role in error, down agent in warning), one row per role with agent and health (`● ok`, `✗ down`, `? not checked`, `✗ unbound · launch fails here`), unused bindings dimmed, the L2 row, how a TUI launch runs it today, and `prompt tokens only ≈ $x/issue` (`prompt_estimate`, also Launch's plan estimate: the roles the shape runs; `+ $?` when one of them has an unpriced agent). Names pass `sanitize_for_terminal` |
| `preset_card::readiness(&team, &health) -> (CheckState, String)` / `readiness_glyph` | One readiness word per preset: `✗ no <role>`, `! <agent> down`, `○ health not checked`, `✓ ready`. A seeded cache entry (`SEEDED_HEALTH_MESSAGE`, `AgentHealth::checked` false) is not a check, so it never reads `ok` or `ready` |
| `Primitive::dispatched_roles()` (`maestro-core` `orchestration/types.rs`) | The roles a shape's machine really runs. `roles_to_bind(primitive)` = dispatched roles, then any `required_roles()` the launch preflight still checks; Compose binds these and skips Roles when the list is empty |

Rules: the Teams Home is the overview (presets by tier, readiness, the selected card); `c` / `l` / `m` start the flows. Compose uses `WizardFrame::draw_stepped` with four steps (`ComposeStep::ALL`) and a Draft checklist; its keys come from `Screen::footer_hints`. Review & save shows the exact path and TOML (`compose_preview`, keys sorted, written byte for byte); when that file is already on disk (`compose_target_exists`) the name border and the bar say `replaces <path>`; the write refuses when the file appeared, changed or vanished since it armed (`write_if_unchanged`) above an `ArmedBar` named for the file (`ArmedBar::to("disk")`; the default place is GitHub): ⏎ arms, ⏎ within `ARM_WINDOW` writes, Esc or an edit disarms. The armed guard is metadata (mtime + size) read again just before the write, so a small check→write window stays (#1495): a change that lands between that read and the `std::fs::write` is overwritten — the window is named here, not closed. Saved / Failed live on `ComposePayload::save`, not as steps. The name is the canonical `Input` and reports `InputMode::Insert`, so letters never reach global keys. The keys are a `TeamWizard` block in `registry_screens.rs` (`j` / `k`, `c` / `l` / `m`, `Enter`).

### Teams Launch (`screens/team_wizard/` `draw_launch.rs`, `launch_plan.rs`, `launch_cost.rs`, #1290)

Implements `docs/design-system/index.html` §02.17 (Teams: Launch). Decision: `docs/design-system/decisions.md` (2026-11-24, Teams Launch).

| Item | For |
|---|---|
| `LaunchStep::{Team, Input, Plan}` + `LaunchPhase::{Editing, Dialog, Executing, Launched, Failed}` | Three steps on `WizardFrame::draw_stepped` with a Preflight checklist (Team, Input, Pre-flight, Something will run). The dialog, the run and its result are phases, never steps |
| `build_plan_preview` (`launch_plan.rs`) | The Scheduler only expands the picked issues with their open same-milestone blockers; `work::run_plan` plans that set: `PlanPreview.levels` are its waves, `deferred` its holds, `worst_case_usd` its bound. Only the waves dispatch (`launch_dispatch`), so a held issue never runs |
| `launch_cost::cost_lines(&plan, &budget, theme)` / `Cost::of` | The cost line: `worst case ▓▓░ $15.00 (3 × $5.00 cap) · $38.00 left now` (the launch dialog's words and gauge), `! … over the budget left` when it is, `worst case unknown` with no per-session cap, and `estimate not available` (no run history). The prompt-token figure is never drawn on Launch |
| `TeamWizardScreen::set_launch_budget(LaunchBudget)` | Fed each frame from `budget_prespawn::launch_budget`, the launch dialog's source |
| `issue_input` (canonical `Input::single_line`) | Input › Find issue: `#n` or `n`, open matches by number prefix (`autocomplete_candidates`), `↑↓` + `Enter` pick, `⌃V` pastes. Reports `InputMode::Insert`; walked in `input_handler_text_input_tests` |

Rules: Plan `Enter` only opens the dialog; one `Enter` there launches, unless the pre-spawn gate projects a `Block` (locked, as the shared dialog) or the worst case is over the budget left (locked too, #1448: the dialog names worst case, budget left and the way out; only `Esc`). The plan rebuilds when new issue data lands; blockers come from `milestone_plan::meta` (`## Blocked By`), and an unknown blocker holds its issue. Nothing opens it while pre-flight fails or every issue is held (`Nothing will run · every issue is held back`). Seeded health warns, a real failure blocks (#1495, owner decision 2026-11-29): an agent the dispatcher seeded before any real check (`available`, `AgentHealth::checked` false) renders `? not checked (seeded) · <agents>` on Plan & launch and does not block — nothing in the TUI runs a real check to replace the seed; an agent a real check reported `available: false` on blocks with `Agent <id> unhealthy: …`. Errors show on the step's border after a refused `Enter`, never on entry (`LaunchPayload::error`). Idea inbox is drawn `⊘` and cannot be chosen. Keys come from `Screen::footer_hints` (`draw_launch::footer_hints`); `r` (re-plan a failed launch) is in the `TeamWizard` registry block. This supersedes the #1286 note that Launch's plan uses `prompt_estimate`.

### Run loop and decision card (`screens/run_loop/`, `widgets/decision_card.rs`, #1287)

Implements `§02.22 Run loop: queue execution, continuous pause, hollow retry` of `docs/design-system/index.html` (Reimagined, Live run row, Decision card, Run bar, Hollow evidence, Poka-yoke). Decision: `docs/design-system/decisions.md` (2026-11-24, Run loop).

| Item | For |
|---|---|
| `decision_card::DecisionCard { title, tag, sections: Vec<Section>, options: Vec<DecisionOption { label, note, cost: Cost }>, selected, later }` | Every "the loop stopped and needs you" moment. `handle_key` → `DecisionAction::{Pick(i), Confirm(i), Evidence, Later, None}`: `↑↓ j k` pick, `⏎` confirms the picked option, `v` evidence, `Esc` later (only when `later`; a continuous pause has none). `r s a` are not bound. `Cost::Free` prints `$0.00`, `Cost::Paid { est, cap }` prints `est ≥ $0.50 · stops at $5.00`. The first option is the default and never spends outside the plan. `draw` fills a panel, `draw_dialog` centres it over the screen |
| `run_loop::draw(f, app, area, theme)` / `draw::draw_view(f, &RunView, area, theme, nerd)` | The `QueueExecution` and `ContinuousPause` screen: summary line (`● live` / `‖ held` / `◐ needs you` / `✓ finished`, `Esc back · keeps running` on the queue), Run order (state glyph + word, number, title, cost; `row_line` from the run plan), the decision card while one waits, the Run bar (running, not started, spent in `ds::gauge` colours, `worst case $x (approved $y)`, `h` / `S` while they work) |
| `RunView::from_app(app)` | What the screen draws, read every frame from the run the mode shows: `ContinuousPause` from `ContinuousModeState` only, `QueueExecution` from `QueueExecutor` only; the card's pick from `RunLoopState::choice_for(issue)`; `Flavour::{Queue, Continuous}`, `Phase::{Live, Held, Waiting(n), Finished}`. Worst case: finished rows at their cost, the rest at `[budget] per_session_usd` |
| `run_loop::RunLoopState { choice, kill_unstarted, stop }` / `StopDialog` | The picked option and `S` "Stop the run?" (`ds::confirm::TypedConfirm`, drawn by `ui::draw_typed_confirm`): `↑↓` drain ↔ kill, type `stop` to drain or the running count to kill (as `X` does). A text surface (`is_text_input_mode`) |
| `QueueExecutor::set_held` / `stop` (`maestro-core`) | `h` holds: `advance_queue_and_launch` starts nothing while held. `stop` finishes the run once nothing runs; not-started items stay `Pending` |
| `hollow_retry::HollowRetryScreen` + `HollowEvidence` | The hollow dialog: the four `detect_hollow_completion` checks, attempts, Skip (default, `ScreenAction::SkipHollow`, sets `hollow_dismissed`) and Retry (`RetryHollow`, which also marks the source session: `Completed` has no transition, #890; see decisions.md). The keys that do not decide (`↑↓`, `v`, `Esc`) never set it. `Esc` puts the session in `ScreenState::hollow_later`: the dialog does not reopen on its own this run |

Rules: the run loop takes every key (`input_handler::handle_mode_keys` → `run_loop::input::handle`). Its keys are hidden `QueueExecution` / `ContinuousPause` / `HollowRetry` registry blocks; the Run bar and the card draw them only while they work. Not built yet: row selection, `⏎` / `p` / `X` / `o` on a row, `Tab`, the `#969 now` detail panel, waves, the docked RUN header and toast, "Stop continuous mode", the Run finished card (a finished queue still opens the completion summary). Each mode reads only its own run (`ContinuousPause` the continuous state, `QueueExecution` the executor). A pick is kept per card (`RunLoopState::choice_for(issue)`); stop, later and a new queue drop it. A held or stopped queue gets no auto-retry; Kill before the running session exists drops it on arrival (`App::drop_killed_queue_session`). Tests: `screens/run_loop/tests.rs`, `screens/run_loop/tests_safety.rs`, `screens/hollow_retry_tests.rs`, `widgets/decision_card.rs`.

### Deps view and its Files lens (`screens/dashboard/deps.rs`, `agent_graph/`, #1292)

Implements `docs/design-system/index.html` §02.20 (Agent graph → Deps files lens). Decision: `docs/design-system/decisions.md` (2026-11-24, Agent graph as the Deps files lens).

| Item | For |
|---|---|
| `usage::View::Deps`, `deps::Lens { Issues, Files }`, `deps::Column` | `g` opens Deps, `g` again switches issues ⇄ files (`deps::press_g`); `Dashboard::deps` keeps the lens, the focused column and the selected file. `deps::lens(dash, enabled)` is the lens drawn: files only while `views.agent_graph_enabled` is on. |
| `agent_graph::model::build_graph(&sessions, &file_claims) -> FilesGraph` | One row per agent, one per repo-relative file (`repo_relative_key`, worktrees merged); edits from the claims and `conflict_history`, reads from `files_touched`. Files sort CONTESTED (2+ editors) · EDITED · READ ONLY, then by barycenter. |
| `agent_graph::ladder::draw(..)` | Agents left (Work list chip + `#n` + `✎n`), Braille S-curve edges (selection `border_active`, contested `accent_warning`, rest `text_muted`; reads not drawn), files right (`2✎ ✗ conflict`, path cut in the middle). Compact: no canvas, files list their editors. |
| `agent_graph::file_card` | The one detail panel: File (holder, editors, readers, conflict) or Agent (status, role, files; the role sprite on Wide, coloured by status). |
| `agent_graph::conflict_toast` (`App::raise_conflict_toast`, `App::conflict_toast_key`) | The first conflict of a (file, agent) pair raises a sticky error `ds::toast` (`file held by #407 · #409 edits it too`, no key named: the toast is drawn on every screen); later edits only log. While it is the visible toast on a tab screen (no modal, no text field), `⌃P` pauses the agent without the claim (`App::pause_session`: a failed SIGSTOP is never recorded Paused and the toast says why; `⌃Z` resumes) and `⌃O` opens Deps › files on the file. Chords scoped to the seven tab screens (hidden bindings: Help lists them there, the palette does not), shown first in the footer only while they act (`conflict_toast::footer`). Under the `pause` / `kill` policies only `⌃O` is offered. Prompts are bounded and `Esc` forgets the dismissed one. |

Rules: the ⌃K Agent graph entry calls `usage::open_agent_graph` (in `screens/dashboard/open.rs`): Dashboard › Deps › files, or the Dashboard when the flag is off. Deps takes every key it gets (nothing reaches the launcher letters); `X` acts only on a drawn agent row. Its footer is `deps::footer` (only the keys of the drawn lens and column). Every colour is a `Theme` token: `screens_use_theme_colors_only` scans `agent_graph/` too. Tests: `screens/dashboard/deps_tests.rs`, `agent_graph/model_tests.rs`, `app/conflict_toast_tests.rs`, `snapshot_tests/files_lens.rs`.

### Guards: bypass warning, budget gate, Code health, Release notes (#1276)

Implements `docs/design-system/index.html` §02.24.

| Item | For |
|---|---|
| `App::request_bypass_toggle` | `⌃B`: off is one key; on **always** opens the warning, also after a typed CONFIRM this run. `bypass_warning_acknowledged` is not read on the TUI path |
| `BypassWarningState::tui(running, queued)` | The `⌃B` text: `What it turns off` (Claude's permission prompts, `bypassPermissions`; the review step), `What stays` (running sessions keep their mode, queued ones get bypass, `maestro.toml` not written, workspace trust), `Turns off when`. `new()` = `tui(0, 0)` |
| `budget_prespawn::gate_view(app, id)` → `GateView` | The gate's numbers from `[budget]` and the projector: `spent`, `next`, `after()`, `worst()` (spent + one per-session cap), `left()`, `blocked` (the gate's own Block) |
| `budget_prespawn::draw_gate(f, app, id, area, theme)` / `draw(f, &GateView, cap_what, area, theme)` | `BLOCK` / `WARN` chip + `#n would pass the budget cap` / `would use n% of the budget`, SPEND rows (`ds::money`, `ds::gauge` spent bar), `at cap` = the Usage "What happens" line (`usage::budget_thresholds`), keys row. Block: `ds::panel` Danger; Warn: Overlay |
| `budget_prespawn::chord(key)` | `S` spawn (Warn only; locked on Block), `b` Settings › Budget (Esc comes back to the gate), `n` drop. No `y` / `s` / case twins |
| `App::open_code_health()` | ⌃K `code health`: `TuiMode::Sanitize` on a `SanitizeScreen::with_status(SCANNING)` screen and `TuiCommand::ScanCodeHealth` (local `RustScanner` on `.`, no AI, free); the result arrives as `TuiDataEvent::CodeHealthScanned` → `App::finish_code_health` |
| `ReleaseNotesScreen::with_source(md)` | Release notes over a given changelog (tests use a fixture, so a release never moves the snapshot). Re-wraps on resize |

Tests: `snapshot_tests/guards.rs` (`bypass_warning`, `budget_gate_block`, `release_notes`, `palette_opens_code_health`), `app/bypass_ctrl_b_tests.rs` (`bypass_warning_always_on_tui`), `app/budget_tests.rs` (`budget_gate_spawn_locked_on_block`), `app/budget_gate_keys_tests.rs`.

### Issue wizard (`screens/issue_wizard/`, #1282)

Implements `docs/design-system/index.html` §02.2 Create issue (Reimagined; Screen components: Type control, Blocked-by picker, Create gate; Poka-yoke; Implementation). First wizard on `WizardFrame::draw_stepped`. Decision: `docs/design-system/decisions.md` (2026-11-24, Issue wizard in five steps).

| Item | For |
|---|---|
| `IssueWizardStep::STEPPER` · `stepper_index()` | The five steps `Basics · Details · Blocked by · AI review · Preview`. `Creating`, `Complete`, `Failed` stay states and sit on Preview's stepper slot. Context and TypeSelect are gone; the issue type is the stepper's state slot |
| Type row (`type_focused`) | One NORMAL-mode stop between Title and Overview on Basics (Tab order Title → Type → Overview): `← f` Feature, `→ b` Bug, and a line on what Bug adds |
| `validation_errors() -> Vec<(FieldId, Cow<str>)>` · `touched` · `checklist_rows()` | Every error at once: `field_block` borders (touched fields only), the `Draft` checklist (`ds::checklist`, future-step fields `○`), the stepper `✗`, and `try_advance` (⏎ focuses the first invalid field). Required: Title (`util::validate_title`), Overview, Expected Behavior, Acceptance Criteria (`*` on their labels) |
| `issue_wizard::lint::placeholders(&payload)` | The create gate's lint over the 8 text fields (`[TODO:`); also the checklist row `No [TODO] placeholders` |
| Create gate (`gate.rs`, `draw_gate.rs`) | `ds::armed::ArmedEnter` + `widgets::armed_bar`: Blocked while `validation_errors()` has an error or a placeholder is left (`lint::total`, the same count as the checklist; ⏎ goes to the first problem), else ⏎ arms and ⏎ within 3 s calls `begin_create`. Esc or any other key disarms; Esc on Failed goes back to the gate (no one-key retry). Clock injected (`set_clock_for_test`) |
| Blocked-by filter (`deps.rs`, `draw_deps.rs`) | `/` types into a `TextAreaField` (INSERT, via `widgets::input::feed`) that narrows `dep_visible()` by `#number`, title or label; `dep_checked` is never touched, and the `Selected n` chips list every checked issue, filtered out or not. Esc in the filter clears the text, never the selection |
| `Decision` · `improve_sections.rs` | AI improve per section (`FieldId::ALL` order): `j k` section, `↑↓` scroll inside it (wrapped; `↓ n more rows` when cut), `a` accept, `d` keep mine, ⏎ merges only `Accepted` (undecided keeps your text), `r` re-runs the AI call (paid), each row flags the proposal's `[TODO:` count. Only the 8 text fields merge, so `parse_improve_response`'s trusted seats never move |

Rules: Preview's body is `ds::md_block` (TODO chips). The footer is `Screen::footer_hints` per focused element. Keys are declared once, in the registry IssueWizard block (Help reads it); `keybindings()` holds only `Shift+Enter`. AI review: `i` improve and `r` run or retry are paid AI calls (entering the step sends nothing, #1454), `e` revise, `s` skip. Esc on Basics with a typed draft asks first (`LEAVE_WINDOW`, `ds::confirm::WINDOW`). Tests: `screens/issue_wizard/flow_tests.rs` (`issue_create_blocked_by_placeholder`, `issue_create_armed`, `blocked_by_filter_keeps_selection`, `ai_review_per_section_accept`, `issue_create_blocked_by_an_empty_required_field`, `esc_on_basics_with_a_draft_asks_before_closing`, `ai_diff_scrolls_inside_the_focused_section`, `blocked_by_round_trips_through_the_body`), `snapshot_tests/issue_wizard.rs` (`issue_wizard_basics_wide`, `issue_wizard_basics_compact_80x24`, `issue_wizard_ai_review_idle`), `screens/issue_wizard/flow_guard_tests.rs` (`entering_ai_review_spends_nothing`, `review_key_queues_one_review`).

### Create milestone wizard (`screens/milestone_wizard/`, #1284)

Implements `§02.3 Create milestone (wizard)` of `docs/design-system/index.html` (Reimagined: Stepper, Proposed issues, Create gate, Result; Implementation: Steps, Review, Create, Progress and partial failure). Decision: `docs/design-system/decisions.md` (2026-11-24, Create milestone in four phases).

| Item | For |
|---|---|
| `MilestoneWizardStep::phase() -> WizardPhase` | The nine-variant state machine stays (tests use it); the stepper shows four phases `Goals · References · Plan · Create` on `WizardFrame::draw_stepped`. Non-goals is part of Goals, AI structuring is Plan's loading state, creating / done / failed are states of Create. A planning failure marks Plan `✗`, a write failure Create `✗` |
| `milestone_wizard::stranded(issues) -> Vec<(issue, blockers)>` | Selected issues whose blocker is deselected or out of range: drawn `[!] … needs deselected "title"`, the reason on the Proposed issues border, `⏎` refused and focus moved to the first one. A loop of selected blockers (`level_buckets` cannot place it) blocks too. Nothing is dropped silently |
| `create_arm: ArmedEnter` + `ArmedBar` | Create is armed: `⏎` arms (`creates 1 milestone + N issues`, `iteration` on Azure DevOps), `⏎` within 3 s writes. Any other key, Esc included, only disarms |
| `MilestoneCreationResult::Partial { milestone_number, issue_numbers, not_created, error }` | An issue create that fails after the milestone exists returns `Partial` (never `Err`): Failed lists the milestone (created / already existed), `issues created: #…`, `issues already there: #…` and `○ not created: …`. The written numbers stay on the plan (`AiGeneratedPlan::written`), so `r` → Create says `k of N issues exist` · `creates N−k issues · reuses milestone #M and k issues`, and the retry reuses them by number |
| `writes_ledger()` | The stepper's state slot: `nothing written yet`, `armed · nothing written yet`, `writing…`, `k of N issues written`, `N issues written` |
| `milestone_wizard::duplicates(issues) -> Vec<(repeat, first)>` (#1455) | Selected issues whose title is equivalent (`util::titles_equivalent`, the provider's own match) to an earlier selected one: drawn `[!] … planned twice`, the border reads `"title" is planned twice · drop one with x`, `⏎` stays on Plan and focuses the first repeat, so `x` drops the marked row. A deselected issue never blocks. Without it the provider reuses the first issue for the second title and one issue is lost silently |

Rules: keys come from `Screen::footer_hints` (`draw::footer_hints`) and are declared in the registry `MilestoneWizard` block (j k a x r ⏎); no new keys. A write in flight takes no keys (`writing… wait`). The AI planner runs only on `⏎` on AI structuring (entering the step spends nothing); `tick_milestone_wizard_hooks` queues the plan and the create. Errors sit on the field / panel border (`field_block`). Not built (see the decision): Goals + Non-goals on one screen, `c` / `b` stranded fixes, `e` / `t` title edits, `R` re-plan, the Draft checklist, progress events per item, retry of only the remaining items. Tests: `milestone_wizard/create_tests.rs`, `snapshot_tests/milestone_wizard.rs` (`milestone_wizard_plan`, `milestone_wizard_create`).

### Adapt run: Stop after, This run will, Review (`screens/adapt/`, #1281)

Implements `docs/design-system/index.html` §02.11 (Adapt project: Stop after picker, RunPlan, the Review pause). Decision: `docs/design-system/decisions.md` (2026-11-24, Adapt as a predictable run).

| Item | For |
|---|---|
| `adapt::StopAfter { Scan, Analysis, Plan, Full }` (`stop_after.rs`) | One radio for the old Dry Run / Scan Only / No Issues toggles. `apply(&self, &mut AdaptWizardConfig)` sets those booleans, so `complete_*`, `AdaptConfig` and the CLI flags do not change. `Plan` (dry run) is the default. `label()` / `consequence()` draw it; `Full run` is always `accent_warning`. |
| `stop_after::run_plan(&cfg, remote)` | "This run will": `(heading, line)` pairs for READ · SEND TO CLAUDE · WRITE LOCALLY · CREATE ON REMOTE · COST, from the code paths the option enables. No money figure: the `claude --print` calls are not in the budget, and the line says so. Also feeds the Review "Will write" list. |
| `AdaptStep::Review` + `AdaptScreen::review: ArmedEnter` (`draw_run::draw_review`) | A non-dry run pauses after Plan with the plan tree, the "Will write" list and a `widgets::armed_bar`; ⏎ arms, ⏎ within 3 s resumes at Scaffolding (or Materializing when the scaffold is cached). Esc disarms, then leaves (plan cached). A cached plan never resumes straight into a write: ⏎ on Configure goes to Review. |
| `AdaptScreen::cancel` (`CancellationToken`) | `RepoMaterializer::with_cancel` checks it before every milestone, issue and the tech-debt issue. Esc while Scaffolding / Materializing stops after the item in flight and stays on screen; the result says `‖ Stopped by Esc` over what was written. |
| `AdaptResults::cache_path(root)` | The cache is `<project>/.maestro/adapt-cache.json`, never the CWD; tests use a temp dir. |

Rules: the PRD is kept in `results.prd_content` and written (`write_contained`, no symlink follow) only in the `RunAdaptScaffold` arm, after Review. Keys are declared as hidden `AdaptWizard` bindings in `registry_screens.rs`. Compact (80–99 columns, measured on the frame): the form takes the rows it needs (options one line each, only the chosen consequence) and the plan is one wrapped line per heading. The cache reloads from the chosen Project on every Project edit; `x x` clears it only on Stop after (`x` is a letter on Project and Model); Space never types. A failed create keeps what was written: `materializer::PartialMaterialize` rides in the `anyhow::Error`, `AdaptScreen::fail_materialize` keeps it and the Failed screen lists it. Retry and every new run get a fresh cancel token; dropping the screen while it writes cancels, and a write in flight counts as live work for ⌃Q / ⌃C (`input_handler::adapt_write_live`). Failed opens at its top (`set_error` resets the scroll) and scrolls with `j` / `k`. Tests: `screens/adapt/run_tests.rs`, `snapshot_tests/adapt.rs` (`handle_key` + `ui::draw`: `adapt_configure_80x24`, `adapt_configure_wide`, `adapt_review_80x24`, `adapt_review_wide`, Review ⏎ ⏎ → `RunAdaptScaffold`), `stop_after.rs`, `materializer.rs` (`adapt_cancel_between_items`, `adapt_failed_create_keeps_what_was_written`).

### Project stats sections (`screens/project_stats/`, #1273)

Each part of the Stats screen has its own state: `Section<T>` is `Loading`, `Ready { value, fetched_at }` or `Failed { reason }`, built from a result with `Section::from_result`. The screen applies each part with `apply_local` / `apply_milestones` / `apply_issues`, and `start_refresh()` runs when the tab is opened again (cached `Ready` parts stay, `Failed` parts go back to `Loading`).

| Item | Returns | For |
|---|---|---|
| `Section::{Loading, Ready, Failed}` (`screens/project_stats/types.rs`) | — | One independently loaded part. A failed part shows the reason and "Reopen this tab to retry."; it never shows a `0` |
| `age_label(fetched_at, now)` (`screens/project_stats/mod.rs`) | `String` | Cached data age in a panel title: `just now`, `3m ago`, `2h ago`, `3d ago` |
| `risk_of(&MilestoneProgress, now)` (`screens/project_stats/risk.rs`) | `MilestoneRisk` | `AtRisk` (`! at risk`), `OnTrack` (`✓ on track`) or `NoDue` (`○ no due`). Compares open-per-day still needed with closed-per-day so far |

Rules: a part with no value draws its own skeleton line while loading. The risk verdict keeps its glyph and word, so it reads under NO_COLOR.

### Issues browser rows: state, readiness, groups, query (`screens/issue_browser/`, #1268)

| Piece | What it does |
|---|---|
| `IssueQuery::parse(text)` / `matches(issue)` (`issue_browser/query.rs`) | The `/` filter: words match the title, `label:x` matches a label exactly, `ms:N` a milestone number, `#N` an issue number. A token that does not parse is a plain word |
| `row::row_state(running, blocked, in_progress, pr_open)` / `RowState` (`issue_browser/row.rs`) | One state per row, most urgent wins: `● running` (a running session holds it; a queued one does not) · `⊘ blocked` (a declared blocker is in the open list) · `◇ in progress` (`maestro:in-progress` label) · `⇡ PR open` · `○ free`. The glyph and the word both draw, so NO_COLOR reads |
| `row::readiness(issue)` | `(sections present, sections required)` from `dor::check_issue`, drawn as `✓ 7/7` or `! 3/7` |
| `resume::live_session_for_issue(sessions, n)` / `running_issues(sessions)` (`issue_browser/resume.rs`) | What `⏎` on a row does. Any live session on the issue (queued ones too) wins over the launch dialog: an interactive one reopens its chat; a one-shot one opens the Fleet board on its row, with a status line that says `running` or `queued`. `running_issues` is the set behind `●` and uses the same holder rule (`holds_issue`), so a row and `⏎` cannot disagree |
| `ListLine` / `list_lines()` (`issue_browser/list.rs`) | Milestone group headers (`milestone #N · n shown`, `no milestone · n shown`) above their rows. Groups are contiguous and sorted by milestone, no milestone last |

Row columns, dropped as the pane narrows: state glyph, `#n`, title (always), labels at ≥ 100 cells, milestone at ≥ 70, readiness always, state word at ≥ 80. Rows and the preview's metadata line are built on data events (`set_issues`, `set_running_issues`), not in `draw`. The preview shows title, labels, a `milestone · blocked by · ready n/7 · state` line, then the body through `ds::md_block` (bare headings).

Rules: a row never shows a state it cannot prove. `⇡ PR open` has no source in the app yet, so the screen never sets it.

---

### Review PRs: groups, merge gate, armed writes (`screens/pr_review/`, #1277)

| Item | Where | For |
|---|---|---|
| `PrGroup`, `group_of(pr, sessions)` | `screens/pr_review/groups.rs` | List groups in display order: Ready to merge · Needs you · Waiting on CI · From maestro (stale) · From others. A PR that is not maestro's (fork, or no session has its `pr_number`) never groups by its checks: a same-repo `[Maestro]`-titled one is From maestro (stale), any other is From others (#1692). `set_prs` sorts the list by group, so `j`/`k` follow the screen |
| `merge_gate(pr)`, `MergeBlocker`, `check_failed`, `check_running` | `crates/maestro-core/src/provider/merge_gate.rs` | The one merge gate: draft, conflict, failed check, running check. The list uses the same check helpers |
| `PrCheck`, `PrCheck::run_id()` | `crates/maestro-core/src/provider/types.rs` | One check from `statusCheckRollup`; the run id comes from `detailsUrl` |
| `MergeDialog`, `PrModal`, `merge_block_reason`, `blocked_reason` | `screens/pr_review/modal.rs` | `M` merge dialog. A PR with no session (`session_for_pr` is `None`) is blocked first, then the merge gate. A blocked gate starts the armed state as `Blocked`, so Enter does nothing (#1608, #1692) |
| `SessionLink`, `session_for_pr` | `screens/pr_review/session.rs` | Joins a same-repo PR to the session whose `pr_number` equals the PR number (model, cost, worktree). Fork PRs never join. The branch name never decides it (#1608) |
| `draw_gate::{session_line, checks_line, gate_line, draw_modal, list_state_label}` | `screens/pr_review/draw_gate.rs` | Detail lines for session, checks and merge gate; the armed bar for an open dialog; the list row's CI word plus `conflict` / `changes requested` in every group. The list row cuts a long title, never this state (#1692) |

Rules:
- Every GitHub write on this screen is armed. Comment and review POST: first Enter arms (the confirm sits in the error line), second Enter posts. Re-run (`R`) and merge (`M`): the dialog opens, then Enter arms and Enter commits.
- Merge never starts while the gate blocks. It is squash-merged with `--match-head-commit` on the head SHA the dialog showed, so a later push fails the merge.
- A failed review POST re-arms the form (`submit_armed.reset()`), so the user can retry.
- One write runs at a time: while it is in flight, other writes and edits to the form wait. A status line under the border says what is running or why a write did not start. A merged PR leaves the detail. Only the rules here apply: a dialog that is blocked stays blocked on every key (`ArmedEnter::disarm`).

---

### Fleet board: project groups and background scan (`screens/fleet_board/`, #1275)

| Item | Where | What it does |
|---|---|---|
| `rows::group_by_project(rows, indices, current_repo)` | `screens/fleet_board/rows.rs` | Keeps each project's rows in one run. The current repo's run comes first; the others follow in the order of their first row: under the activity sort that is their newest row, under stale-first their stalest. `draw` puts a header line before each run |
| `scan::run_scan` + `TuiCommand::ScanFleet` | `screens/fleet_board/scan.rs` | The transcript walk (`scan_transcripts_batched`) runs on `spawn_blocking`. It sends `TuiDataEvent::FleetScanRows` (a full row snapshot after each project folder) and `FleetScanDone`, both tagged with the scan id. The board drops any event whose id is not its own, so a re-open never mixes two scans |
| `Scanning transcripts…` header | `screens/fleet_board/draw.rs` | Drawn above the rows while the scan runs. The empty board says `Scanning…` until the first rows arrive |
| Filter field | `widgets/input/` (`Input::single_line`) | The canonical input, placeholder `repo or title`. Plain letters type into it, so the board stays in Insert mode |

Rules: the Fleet board scans on open and never on a timer (#1067). A snapshot from a scan that is no longer open is dropped, and so is a snapshot that arrives after the board closed. The privacy note (#1092) is unchanged: it shows while an external or adopted row is listed.

### Milestone review: findings by severity, Changes, stale guard (`screens/milestone_health/`, #1283)

Implements part of `§02.7 Milestone review` of `docs/design-system/index.html` (Findings, Changes, write bar, stale guard). Decision: `docs/design-system/decisions.md` (2026-12-01, Milestone review Changes step).

| Item | For |
|---|---|
| `milestone_health::generate_patch_with(milestone, issues, anomalies, accepted: &[bool])` (maestro-core `patch.rs`) | The patch with only the accepted changes. `accepted[i]` pairs with `anomalies[i]` (missing = accepted); a skipped anomaly keeps its original placement. `generate_patch` is the all-accepted call. `patch::is_selectable(a)` says which anomalies get a Space toggle |
| `milestone_health::write::write_if_unchanged(client, number, expected, description) -> WriteOutcome` (maestro-core) | The one write, behind the stale guard: reads the live description first and returns `Stale` (no PATCH) when it is not the text the check diffed |
| `format::{Severity, anomaly_finding, dor_finding}` | Findings grouped `✗ BLOCKERS · ! WARNINGS · ○ NOTICES` with a fix tag (`✓ patch fixes`, `◐ patch lists`, `✎ edit issue`, `· manual`); drawn by `review_draw::draw_findings` |
| `HealthStep::Changes { changes, cursor, armed: ArmedEnter, .. }` + `changes::{changes_for, write_description}` | Replaces Patch + Confirm: `[■] always` layout row, `[✓]`/`[ ]` per change (Space), the diff, and an `ArmedBar` naming the count. Blocked when the patch changes nothing |

Rules: the only write is `TuiCommand::PatchMilestoneDescription { expected, .. }`, run through `write_if_unchanged`. Esc in Changes disarms, then goes back to Findings from cache. Labels say "Milestone review". Tests: `milestone_health::patch` (`patch_with_accepted_subset`), `milestone_health::write` (`milestone_review_stale_guard`), `state/tests/review.rs` (`milestone_review_armed_write`), `snapshot_tests/milestone_review.rs` (`milestone_review_{findings,changes}`).

### Interaction chat: tool rows, turn cost, End chat (`screens/interaction/`, #1293)

Implements part of §02.21 of `docs/design-system/index.html`. The rounded
per-turn cards stay (see `docs/design-system/decisions.md`, 2026-12-03).

| Item | For |
|---|---|
| `TurnRecord::tools` / `ToolCall { name, arg, status }` / `ToolStatus` | One row per tool call inside the agent card, after its text: `✓` ok, `✗` error, the live spinner frame while it runs, `·` + `(no result)` when the turn ended first. `arg` is the command preview, file path or subagent name. Filled by `interaction_turn_fold::fold_tool_event` from `StreamEvent::ToolUse` / `ToolResult`. No tool-use id reaches the stream, and Claude results carry no tool name, so a result settles the oldest running call of its tool, else the oldest running call (results come back in call order) |
| `TurnRecord::cost_usd` | The cost the provider reported on `Completed`, drawn on the card's bottom border as `╰─ reported $0.42 ──╯`. "reported", because whether Claude's number is per turn or a running total on `--resume` is not verified. `None` when the provider reported 0 or nothing (the PTY transport always reports 0): no cost is shown, never an estimate |
| `InteractionScreen::end_chat_confirm` | `Ctrl+W` End chat: the shared `TypedConfirm` with the issue number as the token, in every mode (replaces the `y/N` modal and the RC4 double `y`). Rows: `lost` worktree, its path, local branch, unpushed and uncommitted work; `kept` "PR #N and its remote branch", or "the remote branch, if pushed (no PR was created)". No trusted worktree: "nothing is deleted". Drawn by the screen over itself |

Rules: `TurnRecord` fields are `serde(default)`, so older state files load.
The composer stays locked while a turn streams (the one-queued-message
design is #1665). Paste and `focused_input` share one check
(`composer_blocked`): nothing reaches the composer, and the ⌃K palette
gets no field, under the End chat dialog, the diff overlay, a teardown,
after the session ended, or while a turn streams.

## 3. Screens — `crates/maestro-tui/src/tui/screens/`

### Contract

```rust
pub trait Screen: KeymapProvider {
    fn handle_input(&mut self, event: &Event, mode: InputMode) -> ScreenAction;
    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme);
    fn desired_input_mode(&self) -> Option<InputMode> { None }
}
pub trait KeymapProvider { fn keybindings(&self) -> Vec<KeyBindingGroup>; }
```

Screens never mutate the app. They return a `ScreenAction`
(`None`, `Push(TuiMode)`, `Pop`, `LaunchSession(..)`, `UpdateConfig(..)`, …
see `screens/mod.rs`). Add a new variant only when no existing one fits.

Big screens are folders: `mod.rs` (state + `impl Screen`), `draw.rs`,
`input.rs`, tests. Keep files under 500 lines (see `docs/RUST-GUARDRAILS.md`).

### Adding a new screen — wiring checklist

The compiler catches most of these, one file at a time. **Two do not.**

1. `screens/<name>/mod.rs` — struct, `impl Screen`, `impl KeymapProvider`.
2. `screens/mod.rs` — `pub mod <name>;` + `pub use`.
3. `app/types.rs` — `TuiMode::<Variant>`, `breadcrumb_label` arm, `ScreenState.<name>_screen: Option<..>`, add variant to `all_variants_return_non_empty_breadcrumb_label` test.
4. `screen_dispatch.rs` — input arm, `ScreenAction::Push` construct arm, `Pop` teardown arm.
5. `ui.rs` — the per-variant **draw arm** in `draw()`, and the `&dyn Screen` match lower down. ⚠️ `draw()` has a `_` fallback: missing arm = screen renders **blank**, build still passes, snapshot tests still pass.
6. `navigation/mode_hints.rs` — `mode_keymap` arm `(label, FKeyVis, &[InlineHint])`.
7. `snapshot_tests/mod.rs` — `mod <name>;`. ⚠️ An unregistered test file compiles and runs **zero** tests.

### Keybindings

Handled **before** any screen by `handle_global_shortcuts` in
`crates/maestro-tui/src/tui/input_handler.rs`. A screen binding these never sees the key:

| Key | Action | Note |
|---|---|---|
| `Ctrl+Q` | Quit (opens Confirm Exit while agents run) | always |
| `Ctrl+B` | Toggle bypass mode | always |
| `Ctrl+X` | Exit | always |
| `F1`, `?` | Help overlay | `?` skipped in text-input mode |
| `F2`…`F12` | Mode F-key table (`mode_keymap`) | consumed even if inactive |
| `1`-`7` | Switch tab (`ds::tab_bar::TABS`, in `tab_key_target`) | only on a tab screen, not in text-input mode. Overview keeps `1`-`9` for session detail |
| `Ctrl+Z` | Run the visible toast's undo | only while an undo toast is visible; else the screen gets it |
| `Esc` | Dismiss the visible error toast | only while an error toast is visible; else the screen gets it |
| `Ctrl+L` | Open / close the log drawer (`ds::log_drawer`) | every screen, unless a modal hides the drawer (#1263) |
| `Esc` | Close the log drawer | only while the drawer is shown; else the screen gets it |

Text-input mode is one check: `is_text_input_mode` in `input_handler.rs`
(#1377). It is true when the active screen reports `InputMode::Insert`, in
`PromptInput`, `SessionSwitcher` and `Settings`, while the help overlay search
is active, while a PRD field is edited and while a Roadmap label or assignee
filter is edited. Every global bare-key handler asks it: the upgrade keys
`u` / `n` / `Esc` (bare only), the run loop's `y` restart
(`is_restart_key`, bare only), `q`, `?`, `A`, `e` and
the `1`-`7` tab switch. A new text field whose screen does not report `Insert`
must be added there; `global_bare_keys_never_fire_on_any_text_input_surface`
in `input_handler_text_input_tests.rs` walks every surface, so add it to
that list too.

Before adding a key: grep `handle_global_shortcuts`. In text-input screens
plain letters are typed, so use a free `Ctrl+letter` (e.g. `Ctrl+W`) and
catch it before forwarding to the editor. Declare every key in
`keybindings()` so it shows in help.

Conventions: `j/k` or arrows move, `Enter` open/confirm, `Esc` back,
`Tab` cycle focus, `Space` toggle.

### Keymap registry — `crates/maestro-tui/src/tui/navigation/registry.rs` (#1248)

Implements §06 Keymap and §07 "Keymap registry" of
`docs/design-system/index.html`. It declares keys; it does not dispatch them.
`handle_global_shortcuts` and the mode handlers still run the keys, and a
screen moves into the registry one at a time.

| Item | For |
|---|---|
| `Binding::new(chord, scope, action, danger, label)` | One declared key. `.hidden()` keeps an alias (`↑` next to `k`) out of the footer; `.exception(why)` documents a case-rule exception |
| `Chord::key(code)` / `Chord::ctrl(c)` / `Chord::label()` | The key, and the text a hint shows (`⌃K`, `Enter`, `G`) |
| `Scope::Global` / `Scope::Screen(mode)` / `Scope::Panel(mode, name)` | Where it applies. Global ⊃ Screen ⊃ Panel (`Scope::encloses`); a screen matches its mode with any payload |
| `Danger::Safe` / `Danger::Destructive` | Drives the case rules |
| `registry()` | Every binding: the §06 Global table, the other keys `handle_global_shortcuts` takes before screens (`⌃L ⌃B ⌃X ⌃C` and Shift `A`), then one block per registered screen (`LogViewer`, `SessionSummary`, Milestones `r` reload / `R` plan run; #1265, #1269; Dashboard work list, #1280) |
| `check(bindings)` | The rules as `Violation`s: `Duplicate` (same chord twice in one scope), `Shadow` (an inner scope reuses an enclosing scope's chord), `LowercaseDestructive` (destructive on a bare lowercase letter), `UppercaseSafe` (safe on a bare uppercase letter with no `.exception`). Ctrl chords, digits and symbols skip the case rules |
| `footer_hints(mode)` | The footer hints of a registered screen, in registry order; `mode_keymap` uses them in place of its own list |

`keymap_is_poka_yoke_clean` runs `check(registry())` and must stay empty.
To register a screen: add its block to `registry()`, give its `mode_keymap`
arm an empty hint list, and keep the test green. Do not redeclare a Global
key (`Esc` back, `/` filter) in a screen: that is a `Shadow`. The §06 rows
`⌃K` opens the command palette (#1255, below) and `⌃Q` quits (#1260).

The per-screen blocks live in `navigation/registry_screens.rs` (#1240;
`registry.rs` hit the 400-line cap). A screen with no `Screen` impl and no
keys of its own must still take every key in `handle_secondary_mode_keys`,
or the key falls through to `handle_overview_keys`, whose `k` / `p` / `r` /
`D` act on the hidden Overview selection. Fullscreen (`handle_fullscreen`:
`j k ↑ ↓` scroll, `Esc` back) does so; the Agent graph is now the Deps
files lens, whose keys are `screens::dashboard::deps::handle_key` (#1292). Their blocks are `.hidden()`, so the footer
stays the `mode_keymap` list with the Global `Esc Back` in it, and the ⌃K
palette lists only Global entries there. Fullscreen scroll is
`ScreenState::output_scroll` (`OutputScroll`, #1288): it follows the tail
until a scroll up, `End` follows again; reset when Output opens.

Help (`?`) is built from the registry (#1398, `navigation/registry_help.rs`):

| Item | For |
|---|---|
| `global_help_group()` | The Global scope as the "Global keys" Help group, all of `keymap::global_keybindings()`. One row per (scope, action, label); aliases share the row (`? / F1`, `⌃Q / ⌃X / ⌃C / q`); hidden bindings are listed too. No digit rows |
| `tab_help_group()` | The digit rows (`1  Home` … `7  PRD`), added only on the seven tab screens |
| `screen_help_group(mode)` | The registry rows of `mode`'s screen (and panels) as "This screen"; `None` for a mode with no block |
| `is_global(chord)` | True for a Global chord, so a screen's own Help list leaves it to the Global group (Dashboard drops `Q M u q`) |
| `keymap::mode_help_groups(mode)` | What `mode_keymap` appends after the Global group: the screen block and the tab rows on a tab screen (#1294 removed the Overview-only Help block) |
| `help::shown_groups(groups)` | What Help draws: a Global row is left out when the screen's own rows name one of its keys (the screen takes it first: `Tab` cycles the view on Overview) |

A Help description is the registry `label`; only `Quit`, `Palette` and
`RunAll` add a short detail (`registry_help::detail`). Home's
action rows come from `home::mission::actions()`, Dashboard's from
`QUICK_ACTIONS`. `help_lists_every_registry_binding_for_mode` fails when a
registry key has no Help row; `help_never_gives_one_key_two_actions` fails
when one key has two meanings on a screen.

---

## 4. UX rules

- **Visible feedback for async work.** Show it on the screen, not only in the
  activity log: `⟳ Syncing…` while running, `✓ Synced Ns ago` (keep 5–10 s),
  `⚠ Failed: <reason>`. Over ~200 ms → spinner or `EmptyState::loading`.
- **Empty states say what to do**: key + outcome, never just `(empty)`.
- **First entry** to a feature screen: one-line "what is this" intro.
- **Destructive actions** need a confirm step (see `queue_confirmation.rs`,
  `bypass_warning.rs`). Killing or an action with a big blast radius uses
  `ds::confirm::TypedConfirm` (§2 "Typed confirm").
- **Small terminals**: test narrow sizes; fit hints with
  `fit_hints_to_width`, elide breadcrumbs, marquee long text.
- **ASCII mode** must work: icons only through `icons::get`.

---

## 5. Testing TUI changes

Snapshot tests with `insta` + `ratatui::backend::TestBackend` live in
`crates/maestro-tui/src/tui/snapshot_tests/` (helpers: `test_terminal()`, `make_session(..)`,
`make_gh_issue(..)` in `snapshot_tests/mod.rs`).

```rust
let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
let theme = Theme::dark();
terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
insta::assert_snapshot!(terminal.backend());
```

- New snapshots: `INSTA_UPDATE=always cargo test <name>`, review, commit the `.snap`.
- Verify gate: `INSTA_UPDATE=no cargo test`. Delete any `*.snap.new`.
- Snapshots call `screen.draw()` directly — they do **not** prove the
  `ui.rs` draw arm exists. Run the app once for a new screen.
- Editing the current version's `### Added` bullets in `CHANGELOG.md` breaks
  the `landing_welcome_*` snapshots (the landing screen `include_str!`s it).

---

## 6. Before you finish a TUI change

- [ ] Colors from `Theme` only; panels from `styled_block`.
- [ ] Reused an existing widget/helper from §2 (or added the new one to this doc).
- [ ] Text input built on `Input` / `TextArea`, not a `String`.
- [ ] External text through `sanitize_for_terminal`.
- [ ] No clash with global keys; new keys in `keybindings()`.
- [ ] Empty, loading, and error states are visible and actionable.
- [ ] New screen: all 7 wiring steps, incl. `ui.rs` draw arm and snapshot `mod`.
- [ ] `cargo fmt --check && cargo clippy -- -D warnings -A dead_code && cargo test` green.

### PRD doc strip, section health and the PRD confirms (#1270)

| Item | Where | For |
|---|---|---|
| `PrdSection::health(prd, now) -> SectionHealth` | `screens/prd/health.rs` | `Complete` / `Thin` / `Empty` per §02.5: Vision under 80 chars is thin; Goals 1 or 2 is thin; Current State is thin when the last pull is older than 24 h; Timeline with no dates is thin |
| `doc_strip::health_span(health, theme)` | `screens/prd/doc_strip.rs` | The one glyph and colour for a health level (`✓` `!` `○`). The doc strip and the section list both use it |
| `doc_strip::draw_doc_strip(...)` | `screens/prd/doc_strip.rs` | The PRD header: file path, six glyphs, `n/6 complete`, then the sync and save chips. Replaces the counts header |
| `prd_confirms::open_reset` / `handle_key` | `screens/prd_confirms.rs` | `[R]` opens `ds::confirm::TypedConfirm` (word `reset`). While it is open it takes every key. Confirm copies `prd.toml` to `prd.toml.bak` first; a failed copy stops the reset |
| `prd_confirms::request_export` | `screens/prd_confirms.rs` | `[e]`: writes at once when PRD.md is absent or matches the last export; otherwise the first `⏎` arms `ArmedEnter`, the second within `ARM_WINDOW` writes. Any other key disarms. The bar is `widgets::armed_bar` above the body |

Rules: the reset word is text input (`input_handler::is_text_input_mode` is true while the confirm is open), so letters never reach global keys. Pull results set `Prd::synced_at`; the file write waits for the next save.
