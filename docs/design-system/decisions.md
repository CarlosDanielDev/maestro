# TUI design decisions and learnings

Dated decisions about the TUI design, newest first. Add an entry in the same
PR when the code must differ from [index.html](index.html), or when a session
learns something the design did not foresee. Session-end summaries still go
to the repo `MEMORY.md`; for TUI design, `MEMORY.md` only links here.

## Entry template

Copy this block to the top of the entries (below this template), newest
first. One entry per decision.

```markdown
## YYYY-MM-DD — <short title>

- **What:** the decision or learning, in one or two sentences.
- **Why:** the reason or the evidence.
- **Section:** the `index.html` section it touches (for example `§02.14 Usage`).
- **Rejected:** the alternative not chosen, and why.
- **Source:** issue / PR / session (for example `#1238`).
```

---

## 2026-12-11 — Chat first turns use `build_interaction_prompt`, not the proposed `build_issue_prompt_attended`

- **What:** the attended prompt for Interactive first turns ships as `PromptBuilder::build_interaction_prompt` in `prompts.rs`. It ends with the interactive notice instead of the "unattended … Do NOT use AskUserQuestion" paragraph. The no-config fallback is `Issue::interactive_prompt`. Two paths use it: the Chat launch (`build_interaction_launch_prompt`) and a unified multi-issue launch in Chat mode (`UnifiedIssues` with `interaction = true`). One-shot runs keep `build_issue_prompt` and the unattended text.
- **Why:** #1758. The name says which session it is for (Interaction), the same word the launch builder and `SessionMode::Interactive` use. Both builders share one private body (`issue_prompt_with_notice`), so only the closing notice differs.
- **Section:** `§02.21` Interaction: chat with an agent, Implementation list (`prompts.rs` bullet).
- **Rejected:** `build_issue_prompt_attended` (the target's proposed name: "attended" appears nowhere else in the code); a `bool` or mode enum on the public `build_issue_prompt` (every one-shot caller would have to pass it, and there are only two notices).
- **Source:** #1758, PR #1819.

---

## 2026-12-07 — Ctrl+L does not open the log drawer over the Activity pane screens

- **What:** `log_drawer_shown` is false whenever the screen already draws the Activity pane (Home/Dashboard), and `Ctrl+L` there raises an Info toast (`Activity log is already on screen`) instead of opening a second log box.
- **Why:** #1701 — the drawer was documented for screens without the pane, but the `drawer_open && !blocked` check let it draw a duplicate `Activity Log` over the pane's own.
- **Section:** `§03` overlays / log drawer (`ds::log_drawer`); no widget or token change.
- **Rejected:** focusing or enlarging the pane on Ctrl+L (needs pane-focus state that does not exist; the issue allows "focus or toast" — the toast is the minimal visible feedback); silently ignoring the key (no visible feedback).
- **Source:** #1701.

## 2026-12-07 — Budget box omits the "What happens" header when no threshold row fits

- **What:** the Budget · this run panel draws its `What happens` header only when at least one threshold row fits under it (`inner.height >= 4`); in a short box it shows `Spent`, the bar and the first threshold row instead of an orphaned header.
- **Why:** #1689 — at 80x24 the box was 5 rows tall: the header announced a list that was never shown.
- **Section:** `§02.14 Usage` (Budget panel).
- **Rejected:** giving the panel more rows at short sizes (steals rows from Spend by session and still cannot fit the whole list).
- **Source:** `#1689`.


## 2026-12-07 — Release Notes opens on the newest release; empty `[Unreleased]` sections are dropped

- **What:** the Release Notes screen opens scrolled to the first `## [x.y.z]` heading instead of the top of the file, and version sections whose body is only blank lines (an empty `[Unreleased]`) are not rendered at all. `Home` still jumps to the file start.
- **Why:** #1687. At 80x24 the first screen was the CHANGELOG preamble and an empty `[Unreleased]`; the notes for the running version sat below the fold.
- **Section:** `§02` content screens (Release Notes draw); no widget or token change.
- **Rejected:** filtering in `render_markdown` (would change every markdown caller); scrolling only, without hiding the empty section (the `[Unreleased]` heading with nothing under it still reads as broken content).
- **Source:** #1687.

## 2026-12-07 — Help search with no match says so, and says Help is scoped to the mode

- **What:** when a Help search query matches no binding, the overlay now draws `No match for "<query>" in <Mode> help` plus a hint that the search covers the current mode's keys only, instead of leaving an empty list.
- **Why:** #1690 — searching `interact` on Home filtered the list to nothing and showed only the search line; Interaction is a separate mode with its own help, so the empty panel gave no signal.
- **Section:** `§02.14 Usage` (Help overlay).
- **Rejected:** making Help search global (out of scope per the issue); a generic "no matches" without the scope hint (does not explain why nothing was found).
- **Source:** #1690.

## 2026-12-03 — Interaction: tool rows and reported cost inside the cards, End chat is a TypedConfirm on ⌃W; the queue moves to #1665

- **What:** each agent card lists its tool calls, one row each (`✓` ok, `✗` error, spinner while running, `·` `(no result)` if the turn ended first), and a finished turn shows the provider's number on its bottom border, labelled `reported $0.42`. `⌃W` opens End chat, the shared `TypedConfirm` with the issue number, in every mode; `y`/`N` and the RC4 double `y` are gone. The composer keeps the #970 lock while a turn streams.
- **Why:** #1293. Cost: only real data, so a provider that reports 0 shows no cost, and the label says `reported` because whether Claude's `Completed` cost on `--resume` is per turn or a running total is not verified (the parser reads the result's `cost_usd`, `session/parser.rs`).
- **Section:** `§02.21 Interaction` (transcript, End chat dialog).
- **Differs from the target:** the rounded per-turn cards stay (the target moves to the Session Output row format, folds finished turns into one `▸ n tool calls` row, and adds a cost rule with time, tools and ctx%); keys stay `⏎` send / `⌃W` End chat (the target uses `⌃S` send and `X` End chat from a transcript focus); no `▲` wrote-outside or `⊘` denied rows (the stream has no signal for either yet); the End chat rows come from the worktree path and branch, not from git (`EndPreview` is still proposed), so the issue number is asked even when everything is pushed; rows use `lost` / `kept` because the dialog's label slot is 6 columns and `deleted` does not fit.
- **Learned (queue split to #1665):** three judge rounds on PR #1660 showed the one-queued-message design needs provider signals this PR cannot add small: `Completed` arrives before the run returns and binds the conversation id (sending then starts a fresh conversation on turn 1); waiting for the run to end freezes the chat when an agent leaves a background child (headless returns only after the process and stdout close, #1139); and every subprocess provider sends a synthetic `Completed { cost_usd: 0.0 }` when stdout closes with no result line, so a crashed run looks completed. The lock stays until #1665.
- **Rejected:** interrupting the running turn (loses work); widening `TypedConfirm` labels (changes the kill and bypass dialogs).
- **Source:** #1293, PR #1660, #1665.

## 2026-12-03 — ⌃K opens the palette from a focused `Input`; the field loses ⌃K kill-to-end-of-line

- **What:** when the active screen's focused field is the canonical `Input` (`Screen::focused_input` is `Some`), ⌃K opens the palette even in Insert mode, so `copy input` is reachable. Today that is only the Interaction composer. Text fields that are not the canonical `Input` (the prompt screen, wizards, filters, typed confirms) keep their own ⌃K. Only ⌃K changes: letters such as `q` still type into the field, and the global chords stay as they are. Inside such an `Input`, ⌃K no longer deletes to the end of the line. `ratatui-textarea` 0.9.4 has no other key for it (⌃J deletes to the start of the line), so kill-to-end-of-line is gone there; there is no replacement key in this change.
- **Why:** owner decision (2026-12-03, #1657): the #1648 and #970 entries record that `copy input` could not be reached, because the composer is always Insert and the field kept ⌃K. Reaching the palette from the field is worth more than a readline shortcut most users do not know.
- **Section:** §04 `palette` / §06 ⌃K, and the canonical `Input` row of `docs/tui-design-system.md`.
- **Learned:** this replaces the "Learned" line of the #1648 entry below: a screen does not need to leave Insert mode to offer `copy input`; returning the field from `focused_input` is enough. The prompt screen (#969) keeps `clipboard(false)` and no `focused_input`, so ⌃K there still goes to the field; turning it on is a later issue.
- **Rejected:** a new kill-to-end key in `Input` (no issue asked for one, and every free chord is taken or eaten by the terminal); opening ⌃K over every text field (would also take ⌃K from fields that are not `Input` and have no `copy input`).
- **Source:** #1657.

## 2026-12-03 — Copy from an `Input` is the ⌃K palette's `copy input`; there is no copy chord

- **What:** the ⌃K palette lists `copy input` only when the active screen's focused `Input` (`Screen::focused_input`, default `None`) has `InputConfig::clipboard(true)`. ⏎ copies the whole buffer through the `Input`'s clipboard writer and shows the copy toast: `copied N chars`, `nothing to copy` for an empty field, or `clipboard unavailable` with no backend (never a panic, and never arboard's own error text). ⌃C stays the global exit chord. This closes the "copy key is open" item of the #966 entry below.
- **Why:** council 3/3 (#1648): ⌃⇧C and ⌘C are usually eaten by the terminal, ⌥C types `ç` on a default macOS, and ⌃Y means paste in emacs and readline. A palette command needs no new key and keeps #1260.
- **Section:** §04 `palette` / §06 ⌃K, and the canonical `Input` row of `docs/tui-design-system.md`.
- **Learned:** ⌃K does not open while a field is in Insert mode (the field keeps ⌃K), so the user leaves the field with Esc first. A screen that opts in (#968–#972) must keep the field as its `focused_input` in Normal mode; a screen that is always in text mode (`PromptInput`) cannot reach `copy input` until that rule changes. No screen opts in yet, so the row shows nowhere today.
- **Rejected:** a copy chord (see Why); letting a focused `Input` take ⌃C before the exit chord (breaks #1260); opening ⌃K over a typing field (changes the field's own ⌃K, out of scope).
- **Source:** #1648.

## 2026-12-03 — The Landing `w` Link panel says `not measured` once and the Internet chart draws no shape

- **What:** after `w` (state `Measuring` or `Last`), the Link panel on Home shows two lines: `not measured` and `Home has no link probe`. The `state measuring` / `last sample` and `sample live` / `held` lines and the four `not measured` rows are gone. The Internet chart draws only its midline, in every state; the fixed `UPLOAD` / `DOWNLOAD` sample shapes and their tick shift are removed. Standby is unchanged (`press [w] measure`).
- **Why:** #1638: after #1609 the panel said `measuring` / `live` next to `not measured`, and the chart moved fixed shapes by tick. The owner's rule is to show only what was measured, and Home has no link probe. The #1632 `gh` probe runs only on the Network diagnostics screen and measures latency and auth, not throughput, so the Landing chart does not use it.
- **Section:** the flow-map node `start.network` in `docs/design-system/index.html` (Internet panel `w measure`).
- **Differs from the target:** the target draws upload and download bars in the Internet panel and live rates in Link. Neither has a real source, so the frame stays and the content says `not measured`. This replaces the "Internet wave is unchanged" line of the 2026-12-02 #1609 entry below.
- **Rejected:** keeping the shapes and hiding them behind a future measured-value type (no probe to feed it yet; speculative); removing the `w` key or the panels (the design keeps the frame, and `w` still gives visible feedback).
- **Source:** #1638 (W33 judge note on PR #1624).

## 2026-12-03 — The canonical `Input` has a copy path, but the app never sends it ⌃C; the copy key is open

- **What:** `Input` with `InputConfig::clipboard(true)` copies the whole buffer to the system clipboard on ⌃C and pastes on ⌃V (`widgets/input/clipboard.rs`, unit-tested by calling `Input::input` directly). In the running app ⌃C never reaches it: ⌃C is the global exit chord, handled first in `input_handler.rs` (`handle_exit_chord`, #1260) and pinned by `ctrl_c_does_not_trigger_copy_path`. So a site that turns the flag on gets ⌃V paste, and ⌃C still opens Confirm Exit. No site turns the flag on yet.
- **Why:** #966 asked for ⌃C copy, but #1260 owns ⌃C for every screen. Changing the global chord, or picking a new copy key, is the owner's call, not this issue's.
- **Section:** Widgets — canonical `Input` in `docs/tui-design-system.md`.
- **Rejected:** letting a focused `Input` take ⌃C before the exit chord (breaks #1260 and its test); inventing a new copy key here (owner's call). ~~**Open for the owner:** which key copies from an `Input`~~ — closed by #1648: no key, the ⌃K palette's `copy input` (entry above).
- **Source:** #966 (PR #1647 judge).

## 2026-12-02 — Fleet board: Enter on an external row opens the adopt confirm on every row; `y` adopts

- **What:** Enter on an external (transcript) row never adopts, stale or live. It opens the adopt confirm, the same one the Adopt picker uses. Only `y`/`Y` adopts; any other key cancels. The live warning shows only inside the quiet period. The footer shows `y Adopt` / `Esc Cancel` while the confirm is open. The flow map's as-built entry (`fleet_board` to `adopt_session`) now reads `⏎ then y`.
- **Why:** #1611. The board adopted a stale row on one Enter, while the picker asks first. A session adopt is hard to undo, and the board mixes pool and external rows.
- **Section:** `§02.18` Fleet board (`index.html`, "Fleet board never adopts on its own") and the flow map in `index.html`.
- **ADR (option a):** always confirm on the board. Rejected: keeping a one-key adopt for stale rows as a speed path.
- **Differs from the target:** nothing. The target already says the board never adopts on its own.
- **Source:** #1611, PR #1625.

## 2026-12-02 — `/` filter and ⌃S commit are bound per screen, not Global

- **What:** §06 Global means one meaning everywhere. `/` filter and ⌃S commit are no longer Global. They are bound per screen (Roadmap, Issue Browser, Settings, the run-queue confirm), and Help lists them only on the screens that handle them. The Issue Wizard (Blocked-by step) and the Interaction diff review list their own `/` row. The ⌃K palette lists neither key on any screen: its rows come from footer-visible bindings, and making these footer-visible would replace those screens' own footers. Accepted for now; a palette-only flag is the follow-up if the palette needs them.
- **Why:** #1615. Global `/` and ⌃S showed in Help on Home and other screens where they did nothing.
- **Section:** `§06` Global keys, and the Help overlay.
- **Rejected:** (b) a per-screen predicate that hides the Global rows in Help. It duplicates the screen blocks and can drift from them. Also rejected: footer-visible registry rows, because the registry footer replaces a screen's own footer hints.
- **Source:** #1615.

## 2026-12-02 — Review PRs trusts a PR only when it is same-repo and a session's pr_number; every other PR is From others

- **What:** a PR is maestro's only when it is same-repo (`isCrossRepository` false, now fetched by `gh`) and a pool session has its `pr_number`. The head branch name is never used. A PR that is not maestro's goes to "From others" whatever its checks say, including a failed check, a running check, no checks, requested changes or a dirty merge state. Same-repo human PRs also land in "From others" now, because they have no session.
- **Why:** #1608. The branch name is free text from the PR author. A fork PR on `maestro/issue-N` was grouped Ready to merge and joined to a session (model, cost, worktree). Requiring same-repo and a `pr_number` match closes that. Checking "not ours" first keeps a fork's CI state from making it look like the user's to act on.
- **Section:** `§02.12` Review PRs, the list groups and the session line in the detail.
- **ADR (option a):** same-repo plus `pr_number` match with a pool session. Rejected: checking `headRepositoryOwner` equals the repo owner (still trusts any collaborator's branch); a signature on the branch (more machinery than needed). Cost: a maestro PR opened on another machine, or by a run whose session is gone, shows in "From others".
- **Differs from the target:** `index.html` (around lines 2323 and 11414) joins the session "by head branch `maestro/issue-N`". The code no longer does. This is deliberate, and the target should be updated when the design is next revised.
- **Source:** #1608, PR #1614.

---

## 2026-12-01 — Adopt picker: Enter opens the confirm on every row; the live warning shows only on live rows

- **What:** Enter never adopts. It opens the adopt confirm on every row, and only `y` adopts. The confirm names the folder. The live warning appears only when the transcript is inside the quiet period. One function, `session::adopt::adoptability`, gives the verdict for `create_adopted_session`. The picker does not call it yet, because the picker has no pool.
- **Why:** #1285: §02.19 wants a confirm before an adopt, and one shared verdict keeps a row from saying adoptable when create refuses.
- **Section:** `§02.19` Adopt session.
- **Differs from the target:** (1) the target asks for `⏎ ⏎` (armed, 3s) on live rows; the picker uses one `y`, as it did for live rows before. (2) The confirm names only the folder. The target's CONTINUES, SPEND, WHERE and permission lines need data the picker does not load, and are not built. (3) `adoptability` gives a refusal reason, but the picker does not draw it on each row yet, and rows are not grouped by repo.
- **Rejected:** keeping a direct adopt for stale rows (the target and #1285 both say Enter must not adopt). Two checks, one for display and one for create: they drift, and a row can say adoptable when create refuses.
- **Source:** #1285.

## 2026-12-01 — One Run summary draws both paths; keys and dismissal unchanged, follow-up needed

- **What:** the completion overlay is gone. `TuiMode::CompletionSummary` draws the Run summary renderer (`session_summary::draw_session_summary`, title "Run summary (N sessions)" or "(1 session)"), full area, the same renderer `TuiMode::SessionSummary` uses. Sessions that failed, have gate failures or an error start expanded, and a retained worktree shows its path. Every session with a PR shows its link on its own line, because no key expands a row there. The completion path draws no selection marker or expand icon. The footer keys follow the path: success or failed-gates keys, built by `ui::completion_footer_spans`.
- **Why:** #1496 asks for one Run summary for both paths. The overlay and the `S` screen drew the same session list twice.
- **Section:** `§02.13 Run summary` (`docs/design-system/index.html`).
- **Differs from target 02.13: keys and dismissal unchanged, follow-up needed.** (1) The two modes still exist, and their keys and dismiss rules are unchanged: the completion path still dismisses on any key except `j k o ↑↓`, and failed gates keep their own key set. The one key set and Esc-only dismissal are not built. (2) The KPI, wall-clock timeline and ranked next-steps layout of §02.13 is not built. (3) The merge-conflict suggestions list moved into the renderer unchanged.
- **Rejected:** the full §02.13 screen with one key set in this PR. It changes key handling and about twenty input tests, and the issue does not name the keys. It needs an owner decision first.
- **Source:** #1496.

---

## 2026-11-21 — Shared launch dialog: the gate's Block locks Enter; the gate stays for every spawn

- **What:** `widgets/launch_dialog/` replaces the Issues launch overlay (two checkboxes) with the §02.8 dialog: what · instructions · MODE radio · SPEND · WHERE · button row. `LaunchMode::flags()` maps to the existing `produce_pr` / `interaction`; `[behavior.launch]` picks the first mode (`(_, false)` is Autonomous). The SPEND block is the pre-spawn gate's own rule (`BudgetEnforcer::check_pre_spawn` with the `DefaultBudgetProjector` floor, 10% of `per_session_usd`, for one session against the spend so far, as `App::pre_spawn_decision` checks each spawn alone): a projected `Block` disables `Enter` and names the reason; `Warn` adds a `!` line and still launches. The standalone pre-spawn modal stays at spawn time. With 2+ issues only Autonomous is offered (the chat modes read `single issue only`): those launches go to the queue or one unified session, which never open the chat, so the dialog must not promise one. SPEND names the model the launch resolves (`resolve_model_and_mode` with the selected agent).
- **Why:** #1262: one dialog for one decision, and the dialog must never say "go" when the gate would say Block. Spend can move between the dialog and the real spawn (queued sessions start later), so the gate at spawn time stays the enforcement point.
- **Section:** `§02.8` Issues browser, "Launch dialog `widgets::launch_dialog` shared".
- **Differs from the target:** `Enter` still launches from the instructions field and `Shift+Enter` is the newline (the target makes `Enter` a newline there and adds `⌃S`); changing that is a key change for every launch path, not this issue. The lock is the gate's projected Block, not `worst case > left` (that would lock launches the gate allows); worst case is shown as a gauge. No `b` fix key on the lock: the line names `[budget] total_usd` in Settings. No milestone / DOR line, no running-session lock and no `from <base>` on WHERE: the browser has no pool, DOR or base-branch data. The dialog starts 3 columns in at 80 wide so the list's Nerd Font cursor glyph (often drawn two cells wide) never covers its left border. Consequence words are shortened to fit 80 columns whole (`opens the chat; stays open after a PR until quit`). `Space` also cycles the mode, as it toggled the checkboxes before.
- **Rejected:** keeping the separate modal as the only budget step (the dialog would state numbers nothing enforces at the moment of choice); skipping the gate for dialog launches with `budget_skip_once` (a queued session could then start past the cap: Block must stay Block).
- **Source:** #1262.

## 2026-12-01 — Issues rows: what differs from 02.8 (#1268)

- **What:** (1) Groups are by milestone number only (`milestone #32`), not milestone title: `Issue` carries no title. `g` does not cycle group / label / none. (2) The `⇡ PR open` state is in the precedence table and tested, but the screen never sets it: no source of open PRs per issue exists in the app (`pending_prs` holds failed PR retries). (3) Compact (< 100 cols) keeps the layout the user configured (vertical or horizontal split); it does not stack the preview under the list. Columns drop by width instead. (4) The `/` query parses words, `label:`, `ms:` and `#n`. `is:` and `@user` are not parsed. (5) The preview header is title, labels and one metadata line; the design's chip row is plain text. (6) `⏎` on a row acts on any live pool session holding the issue, not only an interactive one (02.8 "Launch locked"). An interactive session reopens its chat; a one-shot one opens the Fleet board on its row. The launch dialog opens only when no live session holds the issue. (7) Rows and readiness are precomputed on `set_issues` and `set_running_issues`, not in `draw`.
- **Why:** (1) the issue fetch has no milestone title and a second fetch is out of scope. (2) a PR glyph that never shows is better than one that lies; the source is a follow-up. (3) the split is a user layout setting. (6) a second agent on one branch is the trust-critical bug in #1268. (7) `draw` runs every tick and `dor::check_issue` parses each body.
- **Section:** `§02.8 Issues browser` (rows, state glyph, preview, readiness).
- **Rejected:** computing rows inside `draw` (parses every body on every tick); fetching milestone titles now (new API call, out of scope); a PR glyph driven by `pending_prs` (wrong meaning).
- **Source:** #1268.

## 2026-11-17 — Agent badge colours are theme tokens, not user overrides

- **What:** seven flat `Theme` fields (`agent_claude` … `agent_unknown`), read through `Theme::agent_color(agent_id)`. The four coloured presets share today's colours; no-color sets them all to `Reset`. They are not in `ThemeOverrides`, as before.
- **Why:** NO_COLOR must draw no colour, and the theme is the one place colours live. Flat fields match every other token, so `apply_capability` and the Debug-based preset tests cover them unchanged.
- **Section:** `§03 Color tokens` (no-color preset: "All colours Reset").
- **Rejected:** a nested `AgentColors` struct (breaks the one-value-per-field preset tests); a `no_color` flag checked inside `agent_color` (a second source of truth); adding overrides now (config and schema scope, not asked).
- **Source:** #1346.

## 2026-11-17 — The footer pins `q quit` until #1260

- **What:** the footer's pinned quit hint is `q quit`, not the design's `⌃Q quit`. It lives in one const, `ds::key_hints::QUIT`.
- **Why:** today `⌃Q` toggles TurboQuant and `q` opens the quit dialog (outside text input). A hint must name the key that does the thing. #1260 makes ⌃Q quit and changes that one const.
- **Section:** `Shell rules`, `§04 Components` (`key_hints`).
- **Rejected:** printing `⌃Q quit` now (wrong key on main until #1260); rebinding ⌃Q in #1258 (#1260 owns it).
- **Source:** #1258 (orchestrator decision), #1260.

## 2026-11-16 — Shell rows: the footer replaces the F-key bar; digits only on tab screens

- **What:** (1) The bottom F-key bar is gone; that row is now the one `ds::key_hints` footer. F-keys still work and are listed in help (`?` / F1). (2) Digits `1`-`7` switch tabs only on the seven tab screens, never in a flow (CrumbBar) and never while a text field has focus; on Milestones this shadows the old `1` / `2` sub-tab keys (`Tab` still switches). (3) The TabBar and CrumbBar right side say `? help`, not `⌃K palette`, because the palette does not exist yet. (4) The footer pins `q quit`, not the `⌃Q quit` the design and #1258 name: until #1260 lands `⌃Q` toggles TurboQuant and `q` quits (outside text input). The pin is one const, `ds::key_hints::QUIT`; #1260 changes it. (5) Footer hints are cut at their drawn width; `fit_hints_to_width` is not used because it counts bytes and the `[k] label` form, and dropped `Esc Back` from Settings at 80 columns. (6) `›` and `⌃Q` are literal characters, like the existing `↑/↓` hints; they are text, not Nerd Font icons.
- **Why:** "one footer" in Shell rules; inside wizards digits are content (issue numbers); a key hint must not advertise a key that does nothing.
- **Section:** `Shell rules`, `§04 Components` (`tab_bar`, `key_hints`), `§02.2 Issue wizard` (CrumbBar).
- **Rejected:** printing `⌃Q quit` before #1260 (the hint would name a key that toggles TurboQuant); rebinding ⌃Q here (#1260 owns it); keeping the F-key bar under the footer (two hint rows); digits as global keys (they would eat issue numbers in wizards); changing `fit_hints_to_width` (the status bar, owned by #1257, uses it).
- **Source:** #1258.

## 2026-11-16 — toast: bottom right, ASCII-safe, one at a time

- **What:** `ds::toast` draws bottom right (the design), not top right (the #1254 text), and shows one toast at a time instead of two stacked: a newer toast replaces the older, errors queue. The glyph is followed by the severity word (`ok`, `info`, `warn`, `error`). Glyphs come from existing `IconId`s (`CheckCircle`, `DotFill`, `Warning`, `XCircle`) and the countdown bar from `GaugeFilled` / `GaugeEmpty`, not the kit's `✓ · ! ✗` and `▰▱`; the key is written `^Z`, not `⌃Z`. The kit's per-toast right-side action (`l view log`, `⏎ fix`) is not built yet. The clipboard toast moved from the status row to the same bottom-right box.
- **Why:** the issue asks for glyph + word so a toast reads under NO_COLOR; "one visible" is the issue's test hint. ASCII mode must work and raw glyphs are not allowed (same call as `ArmedBar`). Bottom right keeps the status row free for #1257.
- **Section:** `§04 Components` (`toast`, Kit v2 `toast`), `§05 Losing a reversible action`.
- **Rejected:** top right (covers the status bar and its banners); two stacked toasts (no caller needs it yet); new `IconId`s for `!` and `·` (more surface for no new meaning).
- **Source:** #1254.

## 2026-11-16 — armedBar keys and glyphs are ASCII-safe

- **What:** `ArmedBar` writes the key as the word `Enter`, not `⏎`, and takes its state glyphs from `icons::get` (`Warning`, `Play`, `Hourglass`, `Sync`, `CheckCircle`, `XCircle`) instead of the kit's `⊘ ⏎ ⣾ ✓ ✗`. It has no countdown bar: the seconds left are printed. The border colour follows the state; the border is the standard `styled_block` panel border, not the kit's per-state plain / thick / double. The state label is bold text, not the kit's reversed chip, and the working / done lines are fixed words (`writing to GitHub…`, `written to GitHub`) instead of a caller-set action word; the write itself is always in the caller's description.
- **Why:** the design system rule is "never paste raw glyphs" and ASCII mode must work; no `IconId` exists for `⏎` or `⊘`. The printed seconds carry the same meaning as the bar.
- **Section:** `§04 Components` (Kit v2 `armedBar`).
- **Rejected:** raw kit glyphs (break ASCII mode); a new `IconId` (out of scope, `icons.rs` is owned by #1251 this wave).
- **Source:** #1250. Follow-ups: `IconId::Enter` for `⏎`; a reversed chip and a caller-set action word when a screen adopts the bar and needs them.
- **Resolved (#1357):** the key part is done. `IconId::Enter` exists (`⏎` with Nerd Font, `Enter` in ASCII mode) and `ArmedBar` draws every key label through it, so ASCII mode still reads `Enter`. The reversed chip and the caller-set action word stay open.

## 2026-11-16 — md_block and checklist: where #1252 differs from the mocks

- **What:** (1) `ds::checklist` counts `○` (Pending) rows in the `n/m` total; the `checklistPanel` / `readyStrip` mocks leave "optional" rows out. (2) `#ref` in `ds::md_block` uses `accent_identifier`, not the info colour of the `md()` mock, and detection is `extract_issue_refs` (`#1` to `#999999999`, not after a letter), not the mock's `#\d{2,5}\b`, so `#1` is a ref here. (3) The `✓ ✗ ! ○` glyphs are plain characters, with no `IconId` ASCII fallback yet. (4) `checklist_panel` draws with `theme.styled_block`, which is `ds::panel` since #1253: plain border (thick when focused), as the mock, but a centred `[ Draft ]` title where the mock's `E.block` has a left-aligned ` Draft `. Bare headings (bold `accent_warning`) and the plain space after the TODO chip match the mock.
- **Why:** (1) a `○` row is a required item of a later step; leaving it out would show `3/3 ready` on a draft that is not ready. (2) the issue (#1252) names `accent_identifier`; one ref detector for prompt input and markdown keeps the two from disagreeing, and single-digit issues exist. (3) `crates/maestro-core/src/icons.rs` was owned by #1251 in this wave. (4) the title style belongs to `ds::panel`; changing it for one panel would fork the panel look.
- **Section:** `§04 Kit v2` (`mdBlock`, `readyStrip`), `§02.2 Issue wizard` (Draft checklist), `§03 Borders & focus`.
- **Rejected:** excluding `○` from the total (overstates readiness); a second `#\d{2,5}` regex for markdown only; adding `IconId` variants here (file owned by another agent this wave); a custom left-aligned title block for the checklist.
- **Source:** #1252 (PR #1349, judge nits).

## 2026-11-16 — Keys are swallowed while the SizeGuard is shown

- **What:** below 80x24, a key goes only to a `TuiMode` confirm drawn on top of the guard (`ConfirmExit`, `ConfirmKill`, `BudgetPreSpawn`). Every other key is ignored, global chords included (`Ctrl+Q`, `Ctrl+B`, `Ctrl+X`, `q`, F-keys, the upgrade-restart `y`), except `Ctrl+C`. Resize events are never swallowed. The check sits at the single input dispatch point (the run loop, before the upgrade check and `handle_key`) and uses `ds::size_guard::is_shown`, the same size test as `ui::draw`.
- **Why:** the guard hides the screen, so any key would act unseen: Settings discard (`Esc`, `y`), the Fleet board / Adopt picker live-session adopt (`y`), the QueueConfirmation launch (`Enter`), HollowRetry, BypassWarning. Swallowing keys covers these and any future screen at once.
- **Section:** `§04 SizeGuard`, `§05 Poka-yoke catalog` (Terminal too small).
- **Rejected:** drawing every screen-level confirm over the guard (it needs a per-screen hook and still leaves non-confirm keys acting unseen). Owner decision.
- **Source:** #1253 (judge finding on PR #1352).

## 2026-11-16 — The #1157 home check moves to 80x24; 60x15 now pins the SizeGuard

- **What:** `home_small_terminal` keeps a 60x15 snapshot, which now shows the SizeGuard (`home_screen_60x15_shows_the_size_guard`). The #1157 home layout checks (labels whole or ending in `…`, one activity-log row) move to 80x24, the smallest size still laid out (`home_screen_80x24_keeps_labels_and_a_log_row`).
- **Why:** §03 puts every terminal below 80x24 behind the SizeGuard, so the home layout no longer exists at 60x15. The #1157 guarantees still apply at the floor.
- **Section:** `§03 Layout grid & breakpoints`, `§04 SizeGuard`.
- **Rejected:** moving the test to 80x24 alone, because it would drop the pin on what a 60x15 terminal shows; exempting the home from the guard.
- **Source:** #1253 (review note from the wave orchestrator).

## 2026-11-16 — ds::panel, Breakpoint and SizeGuard differ from the spec in four small ways

- **What:** (1) `Breakpoint::from_area` returns a `TooSmall` variant, not `Option<Breakpoint>` with `None`. (2) `Focus` has four variants; `Disabled` is not added. (3) The SizeGuard shows `width 72/80` and `height 12/24` as text, with no gauge bars, and writes `80 x 24` with an ASCII `x`. (4) The SizeGuard drops the "or ⌃Q to quit safely" line.
- **Why:** (1) and (2) follow issue #1253 as written. (3) a fixed-width bar does not fit the small windows the guard exists for, and the shared gauge is #1251's; ASCII needs no icon fallback. (4) today `Ctrl+Q` toggles TurboQuant, so the hint would be false until the keymap issue moves quit there.
- **Section:** `§03 Borders & focus`, `§03 Layout grid & breakpoints`, `§04 SizeGuard`, `§07 Breakpoints and the Home layout`.
- **Rejected:** `Option<Breakpoint>` (the issue names the four-class enum); adding the quit hint now (it would name the wrong key).
- **Source:** #1253.

## 2026-11-16 — Status chips: FailedGates gets its own glyph; context gauges keep 50/70

- **What:** `ds::status_chip` draws `FailedGates` as `⊠ gates failed` (ASCII `[!]`), not `✗` like `Errored`. `ds::gauge::gauge_level` (0.6 / 0.8 / 1.0) is for spend and quota only; context gauges keep 50% / 70%.
- **Why:** every status needs its own glyph so a chip reads without colour and without the word being fully visible (#1251 asks for 16 distinct glyphs). Context thresholds match the commit nudge at 50% and the auto-fork at 70% in `context_overflow.rs`; moving them to 60 / 80 would warn after the action already happened.
- **Section:** `§04 Components` (StatusChip, Gauge), `§07 ratatui implementation`.
- **Rejected:** the shared `✗` for both error statuses (two statuses, one glyph); one threshold set for every gauge (context would disagree with its own overflow actions).
- **Source:** #1251.

## 2026-11-14 — Release Console landing and UX Spine sidebar are superseded

- **What:** the redesign wins over two logged decisions: the one-landing Release Console renderer (#1218) and the UX Spine sidebar chain (#826-#835). Both are superseded by `index.html`.
- **Why:** the redesign replaces the landing with Home: Mission Control and defines the navigation the UX Spine chain was building toward.
- **Section:** `§01 Audit of the v0.31.6 landing screen`, `§02 Home: Mission Control`, `§09 Code findings & open questions`.
- **Rejected:** keeping the Release Console as the landing, or finishing #826-#835 as specced.
- **Source:** #1238 (poka-yoke, owner-delegated).

## 2026-11-14 — D1: budget at 100% pauses, never kills

- **What:** when the total budget cap is reached, maestro blocks new spawns and pauses running agents. Paused agents resume with `maestro resume`. maestro never kills agents because of the cap.
- **Why:** killing a running agent loses its work; pausing keeps it resumable.
- **Section:** `§02.14 Usage: cost, tokens and TurboQuant`, `§05 Poka-yoke catalog`.
- **Rejected:** killing running agents at the cap.
- **Source:** #1238 (poka-yoke D1).

## 2026-11-14 — D2: a confirmed quit pauses, never kills

- **What:** a confirmed quit pauses running agents and saves them as resumable with `maestro resume`. No `kill_all` on a normal exit; kill stays an explicit, typed action.
- **Why:** quitting the TUI should not destroy agent work.
- **Section:** `§05 Poka-yoke catalog`, `§02.24 Guards, release notes and small modals`.
- **Rejected:** `kill_all` on normal exit.
- **Source:** #1238 (poka-yoke D2).

## 2026-11-14 — D3: team waves advance on finish, not on spawn

- **What:** the next wave starts only when every issue of the previous wave has finished. Today's spawn-gated advance is a bug.
- **Why:** a wave depends on the work of the wave before it; spawning is not finishing.
- **Section:** `§02.17 Teams: Launch`, `§02.22 Run loop`.
- **Rejected:** advancing the wave once its agents have spawned (current behavior).
- **Source:** #1238 (poka-yoke D3).

## 2026-11-14 — #833 `new_ux` gates only Home Mission Control

- **What:** the `new_ux` flag (#833) is narrowed to gate only the new Home Mission Control, as a safe rollback during phase 2. #833 stays open.
- **Why:** one flag over one screen keeps the rollback simple.
- **Section:** `§02 Home: Mission Control`, `§08 Rollout & verification`.
- **Rejected:** a flag that gates the whole redesign.
- **Source:** #1238.

## 2026-11-14 — Milestone "TUI Redesign" for new work

- **What:** every new epic and leaf of the redesign goes in a new milestone, "TUI Redesign". "v0.32.0 — UX Spine" and the milestones of existing issues are not changed.
- **Why:** keeps the redesign trackable without rewriting history.
- **Section:** `§08 Rollout & verification`.
- **Rejected:** moving existing issues into the new milestone.
- **Source:** #1238.

## 2026-11-14 — `github.auto_merge` is a danger setting

- **What:** `github.auto_merge` is marked ▲ danger in Settings. Turning it on needs a typed confirmation.
- **Why:** auto-merge removes the human check between "CI green" and "merged".
- **Section:** `§02.15 Settings`, `§02.12 Review PRs`.
- **Rejected:** a plain toggle.
- **Source:** #1238.

## 2026-11-14 — Radial agent graph is removed

- **What:** the radial agent graph is removed: `ConcentricLayout`, its tests, and the palette entry "Agent graph (radial)" are deleted. The files lens is the only graph.
- **Why:** one graph view instead of two.
- **Section:** `§02.20 Agent graph`.
- **Rejected:** keeping the radial view next to the files lens.
- **Source:** #1238.

## 2026-11-14 — Cache lives in `.maestro/cache/`

- **What:** the TUI cache lives in `.maestro/cache/`, listed in `.gitignore`.
- **Why:** cached data must never be committed.
- **Section:** `§02.6 Roadmap`, `§09 Code findings & open questions`.
- **Rejected:** not recorded.
- **Source:** #1238.

## 2026-11-14 — Single-pass and verdict teams allowed from the TUI

- **What:** single-pass and verdict teams can be launched from the TUI, behind a typed confirmation that states roles are not routed yet.
- **Why:** the user can run them today, but must know role routing is not live.
- **Section:** `§02.16 Teams: entry, Compose, Manage`, `§02.17 Teams: Launch`.
- **Rejected:** hiding these team types until role routing ships.
- **Source:** #1238.

## 2026-11-14 — TurboQuant toggle lives in Settings

- **What:** the TurboQuant toggle lives in Settings › TurboQuant, not in the palette. ⌃Q is quit only.
- **Why:** one key, one meaning.
- **Section:** `§02.15 Settings`, `§06 Keymap`.
- **Rejected:** a palette entry or a ⌃Q binding for TurboQuant.
- **Source:** #1238.

## 2026-11-14 — No per-edit session hook; CI design-drift check enforces

- **What:** no per-edit PreToolUse hook (the logged rejection in `MEMORY.md` stands). Enforcement is `scripts/check-design-drift.sh` in CI, which blocks the merge instead of reminding.
- **Why:** a PreToolUse hook is Claude-only and noisy per edit; the CI check is provider-neutral and runs where merges happen.
- **Section:** this directory (see [README.md](README.md)).
- **Rejected:** a Claude-only PreToolUse hook. Revisit a SessionStart pointer hook only if two consecutive PRs ship design drift the CI script missed.
- **Source:** #1238.

## 2026-11-14 — §09 remainder: undo, `maestro:ready`, `due_on`

- **What:** ⌃Z undoes only reversible local actions announced by a toast. Milestone-wizard issues are NOT labelled `maestro:ready` by default (the gatekeeper decides). `due_on` comes from GitHub REST `due_on` (Azure `finishDate`).
- **Why:** answers the open questions left in §09.
- **Section:** `§09 Code findings & open questions`, `§02.3 Create milestone (wizard)`.
- **Rejected:** not recorded.
- **Source:** #1238.

## 2026-11-16 — Theme tokens v1: `border_focused` kept parsing, preset values outside dark

- **What:** `border_focused` stays in `ThemeOverrides` (parsed, ignored) and is removed from the runtime `Theme`; focus uses `border_active`. Light, retro and high-contrast values for the four new tokens come from the `--t-bar`, `--t-pn`, `--t-bl` and `--t-mg` mock palette in `index.html` (light and dark-ANSI presets keep named colours for the status tokens). `status_needs_pr` / `status_conflict` exist but `status_color` still maps `NeedsPr` / `ConflictFix` to the old fields until a screen issue moves them.
- **Why:** deleting the key would break loading of existing `maestro.toml` files; §03 gives only dark values; rewiring `status_color` changes colours on every screen and is screen-issue scope.
- **Section:** `§03 Color tokens`.
- **Rejected:** deleting `border_focused` from config; inventing new hues for light/retro.
- **Source:** #1247.

## 2026-11-16 — NoColor known gap: agent badge colours bypass the theme (RESOLVED 2026-11-17, #1346)

- **What:** under `NO_COLOR` / `TERM=dumb` / `preset = "no-color"`, the agent badge still draws colour, because `agent_color` in `crates/maestro-tui/src/tui/agent_badge.rs` returns hard-coded colours (e.g. `Color::LightYellow` for Claude) instead of reading `&Theme`. The first NO_COLOR snapshot (`overview::panel_view_single_running_session_no_color_snapshot`) pins this as one `fg: LightYellow` cell.
- **Why:** routing agent colours through the theme is screen/widget scope, not part of the token issue. The snapshot keeps the leak visible until it is fixed.
- **Section:** `§03 Color tokens` (no-color preset: "All colours Reset").
- **Rejected:** fixing `agent_badge.rs` inside #1247 (scope); making `no_color_snapshot` assert no colour now (it would fail on this known gap and block the harness).
- **Follow-up:** a new issue to route `agent_color` through the theme (Reset under NoColor). The badge already carries the agent's name as text, so no meaning is lost.
- **Source:** #1247 (judge finding on PR #1345).
- **Resolved:** #1346 moved the colours into `Theme` as seven `agent_*` tokens read through `Theme::agent_color(agent_id)`; the no-color preset sets them all to `Reset`, and `agent_badge::agent_color` is gone. `no_color_snapshot` now panics on any non-`Reset` fg, bg or underline colour, and the overview NO_COLOR snapshot has no colour left.

## 2026-11-16 — StatusBar: one row, chips replace the banners

- **What:** `ds::status_bar` is one row with no border. The `▲ BYPASS` banner overlay is gone (the chip replaces it, no coexistence). An available update is only the `↑ <version> u` chip; the "New version X available" banner arm is removed and the activity-log line no longer names the version. Downloading / restart / failed upgrade states keep their banner, drawn left of the pinned safety chips. Drop order is update, TurboQuant, quota, continuous-run chip, budget, fleet; the issue's "update then quota" order wins over the mock, where the update chip never drops. Uptime, RAM and `MOD:` are not in the bar. `CONTINUOUS: n/m done` stays as a chip only while a continuous run is active (owner decision on PR #1360): it drops after quota and before budget, because run progress is live state you act on while quota is a slower signal, and money and fleet counts matter more. It is reverse `accent_info` + bold, so it reads under NO_COLOR; `TQ:ON` stays (pinned by the #1162 header test, and the mock shows TurboQuant). Fleet `run` also counts CI fix, conflict fix and retry; `wait` also counts interactive sessions (the chat section counts its turn as `◐ wait`).
- **Why:** the shell rule puts state in one place; two places for one fact is what the redesign removes. The upgrade progress states carry prompts (`[y]/[n]`) that are not state, so they stay until the upgrade issue.
- **Section:** `§04 StatusBar`, `Shell rules`, `§08` metric "Places the update notice appears".
- **Rejected:** keeping the bypass banner during a migration (two places for one fact); width breakpoints instead of greedy dropping (a long quota badge would still overflow); mode chip (`NORMAL` / `INSERT`) — no App state for it yet.
- **Known gap:** the budget alert banner (`draw_budget_banner_if_alerting`) still overlays the bar row and can hide the safety chips while it shows; it is outside #1257's ownership.
- **Source:** #1257.

## 2026-11-16 — Kit v2 pieces: `+n` overflow, three-column tree, no loading/error tile yet

- **What:** `ds::filter_chips` ends with `+n` (hidden count) instead of the mock's `…`. `ds::tree_prefix` uses three columns per level (`├─ `, `└─ `, `│  `, blank under a last ancestor) instead of the mock's two (`├ `, `│ `), and has no `▾ ▸` expander. `ds::kpi_tile` ships the ready and empty forms only; the delta is drawn in a neutral colour.
- **Why:** the issue asks for `+n` and for `├─ └─ │`; a count tells how much is hidden, `…` does not. Blank space under a last ancestor is what makes nested levels read right. The issue lists value, delta, sparkline, context and the empty reason; loading and error forms wait for the Stats screen issue that fetches the data. Up is good for some metrics and bad for others, so colour by direction would lie half the time.
- **Section:** `§04 Kit v2` (`subTabs`, `filterChips`, `kpiTile`, `treePrefix`), Stats KpiTile caption.
- **Rejected:** `…` overflow (hides the count); a `│ ` rail at every ancestor level (wrong under last children); green-up / red-down delta.
- **Source:** #1256.

## 2026-11-17 — Activity log: pane on Home and Dashboard, drawer elsewhere; `activity_log_height` sizes both

- **What:** `ui::draw` draws the Activity pane only on Home (`Landing`), Dashboard and the session `Overview` (merged into Dashboard by the design), and under a modal on top of one of them (`ConfirmExit`, `ConfirmKill`, `BudgetPreSpawn`). Every other screen gets the rows back. There, each new WARN/ERR entry raises a `ds::toast` (`[label] message`; warn 6 s, error sticky), and `Ctrl+L` toggles the log drawer (`ds::log_drawer`): a Rounded `Focus::Overlay` box on `surface_overlay` over the bottom of the main area. While shown, the drawer is modal: it swallows every key except `Ctrl+L` and `Esc` (both close it) and the quit chords that already bypass screens (`Ctrl+C`, `Ctrl+X`, the `ConfirmExit` routing), and the footer shows only `Esc Close log  ⌃L close`. `tui.layout.activity_log_height` is kept and sizes both the pane and the drawer (same percentage, same 10..=50 clamp). The Interaction composer's "clear input" moves from `Ctrl+L` to `Ctrl+G`.
- **Why:** answers the §02.15 open question "Is `activity_log_height` still needed with the log drawer?": removing the key would break existing configs silently, and one key for "how tall is the log" is enough. Toasts keep WARN/ERR interrupting once the pane is gone; Info stays in the log only. Entries shown in the pane or the open drawer raise no toast, so switching tabs does not replay old warnings.
- **Section:** `Shell rules` (Activity log row), `§02.15 Settings` open question, `§02.21 Interaction` composer key table (`⌃L` global log drawer, `⌃U` clear).
- **Rejected:** `Ctrl+U` for clear input, which §02.21 (Interaction) proposes: the composer is a `tui_textarea::TextArea`, and `Ctrl+U` is its built-in undo (tui-textarea 0.7 `input`), so catching it would silently drop undo. `Ctrl+G` is free in tui-textarea's default keys (it uses `Ctrl+A B C D E F H J K M N P R U V W X Y`) and in maestro's globals and Interaction keys (`Ctrl+Q B X C Z L`, `Ctrl+W P D`). Also rejected: removing `activity_log_height` (silent break); a drawer of fixed height (a second knob for the same thing); exempting the Interaction screen from `Ctrl+L` (the design makes `⌃L` global; two meanings for one chord).
- **Modals:** under the help overlay, the modal and confirm modes `ConfirmExit`, `ConfirmKill`, `BudgetPreSpawn`, `QueueExecution`, `QueueConfirmation`, `CompletionSummary`, `ContinuousPause`, `HollowRetry`, `AdaptFollowUp`, `CiErrorReview`, `SessionSwitcher`, `BypassWarning`, and the confirms inside a screen (Settings discard, Interaction quit, Adopt picker / Fleet board live confirm), the open drawer is hidden, not closed, and `Ctrl+L` / `Esc` go to the modal. Hiding keeps the user's choice without hooks on every mode change; closing would lose it. Drawing over them could hide part of a confirm that still takes keys (the BudgetPreSpawn spend confirm takes `y`/`n`). Owner decision on PR #1366: the drawer is modal while shown. Rejected: a per-popup block list only — it is never complete (every new popup or in-screen confirm would have to be added), so a key could still fire something hidden under the drawer.
- **Known gap:** the notification banner (`draw_notification_banner`) still draws in the pane's rows, so it is hidden on screens without the pane, as it already was when `d` hides the log. The gh-auth banner has the same limit, but the auth loss also logs an ERR, which now raises a sticky toast.
- **Source:** #1263.

## 2026-11-17 — Needs-you queue: kind first, age second; title live before the Home panel

- **What:** `ds::attention` ranks by kind (error > waiting on you > ready to ship > resource), then by age (oldest first); same-age items keep input order. Failed doctor checks and lost gh auth rank with errors; a failed `gh auth` doctor check is dropped when the lost-auth row is shown, so the fact appears once. The row has no title column of its own: the issue title leads the reason (`auth-refactor · completion gates failed`). The idle empty state keeps the issue's line `Nothing needs you. Start something: i f a` and adds the mock's key line under it. Quota notices start at 80% of the busiest window (the `High` gauge level). The terminal title `(n) maestro` is written from the run loop after each draw, only when it changes.
- **Why:** an old failure must still beat a new review request (ADR stub in #1259). Plain inputs keep `rank` testable without an `App`. One title write per change avoids sending an escape sequence every frame.
- **Section:** `§04 AttentionQueue`, `§02 Home: Mission Control` (Needs you), `§05` "Missing an agent that waits on you".
- **Rejected:** age across all kinds (a new failure could sit under an old PR); per-row action letters (`p` collides with PRD on Home).
- **Known gap:** the panel is not on Home yet and `⏎` does not jump (Home layout issue). `CiFix` / `ConflictFix` sessions are not rows (an agent is working on them). Claim conflicts are not rows: the claim-conflict module acts on the clash (warn / pause / kill) and keeps no list to read. On quit, the normal terminal restore in `tui::run` writes `exit_title()` (`maestro`, no count) through `write_exit_title`, so the shell tab keeps no stale `(n)`. Plain `maestro` was chosen over an empty title: what a terminal does with an empty title varies (some may restore the shell title, others show a blank tab), while `maestro` reads the same everywhere and many shell setups set their own title at the prompt anyway. The upgrade restart path (owned by #1377) does not; the new process sets the title again. A panic skips it (maestro has no panic hook that restores the terminal).
- **Source:** #1259.

## 2026-11-17 — Home Mission Control replaces the Release Console on Home

- **What:** `TuiMode::Landing` draws Mission Control (`screens/home/mission/`): Needs you (focused on open), the Fleet table (`ds::fleet_table`), Actions grouped RUN · PLAN · INSIGHT with `⊘` + reason for disabled ones, Budget & quota and the Milestone card, at Wide / Regular / Compact. The Release Console, logo and network chart no longer draw on Home; `LandingScreen` stays for its state and the help entry. The Activity region is the shell's Activity pane under Home (full width, `ui::draw`), not a pane inside the center column. `⏎` on a session row opens the session `Overview` with that session selected, because today's `Dashboard` (`HomeScreen`) has no session rows; doctor, gh auth, budget and quota rows open `Dashboard`. Wide keeps the right column under Budget & quota empty as the Insight slot. The Actions keep the old letters and labels (`r` Roadmap, `p` PRD, not the mock's `5` / `7`, which are tab digits). Disabled reasons today: `gh signed out` (`i m h`) and `no milestones yet` (`h`).
- **Why:** §01 counts ~17 decoration rows at 60 rows on the old Home; the ADR stub in #1264 recommends replacing the landing renderer rather than keeping the console as a Wide-only panel. Reusing the shell's Activity pane keeps one log renderer and the #1226 / #1263 height rules. Overview is where a session row is selectable until the Dashboard redesign (operate epic) lands.
- **Section:** `§01 Audit of the v0.31.6 landing screen`, `§02 Home: Mission Control`, `§03 Layout grid & breakpoints`.
- **Rejected:** keeping the Release Console as Home's Wide-only panel (keeps the decoration rows on the default screen); drawing a second Activity pane inside the center column (two log renderers); an `IconId` for `⊘` (the glyph is drawn as-is, like the `▌` marker); the `new_ux` flag of #833 (no such flag exists in the code yet; this PR does not add it).
- **Known gap:** the "which model routing picks" row of Budget & quota, Milestone next issues / blockers, and the Adopt `no outside sessions` reason are not drawn (no cheap data source on Home today). Hints are not in panel titles (`f full board`, `o details`, `h review` of the mock) because the shell rules keep hints in the footer. The Fleet panel takes the leftover height of its column.
- **Source:** #1264.

## 2026-11-17 — Home `⏎` on a session row opens the session Overview

- **What:** `⏎` on a Needs-you session row (gates failed, errored, needs review, PR ready) opens `TuiMode::Overview` with that session selected and highlighted: `PanelView::reveal(index)` sets `selected` and a one-shot `pending_reveal`; the next Overview draw turns it into a grid position (page, row, column) with the layout it draws with (`GridState::select_index`). Setting `selected` alone was not enough: Overview highlights from `grid_state`. The issue said "lands on Dashboard with that session selected"; the test keeps its name `home_enter_attention_opens_dashboard_row`.
- **Why:** today's `TuiMode::Dashboard` (`HomeScreen`) has no session rows, so nothing there can be selected. Overview is the session grid that #1263 already treats as part of the Dashboard. When the Dashboard redesign (operate epic) adds session rows, the jump moves there.
- **Section:** `§02 Home: Mission Control` (Needs you), `§02.1 Dashboard: operations cockpit`.
- **Rejected:** pushing `Dashboard` with no selection (the operator lands on a menu and must find the session again); `Detail(id)` (skips the fleet context and is not part of the Dashboard). Computing the grid position in the key handler from `crossterm::terminal::size()` (the arrow keys' layout): the Overview draws in the body area, not the whole terminal, so page and row could differ.
- **Source:** #1264.

## 2026-11-17 — Pre-spawn budget gate wired in production; Block offers only `n`

- **What:** `App::install_budget(&[budget])` builds the `BudgetEnforcer` and a `DefaultBudgetProjector(per_session_usd, DEFAULT_FLOOR_PCT = 0.10)` together. Startup (`setup.rs`) and config reload (`screen_dispatch.rs`) both call it, so the gate and the modal's projected total use the same numbers. On Block (`spent + projected ≥ total_usd`), `y` and `s` do nothing and the modal footer reads `[n]o over the cap, cannot spawn`; Warn keeps `[y]es [n]o [s]kip`.
- **Why:** the projector was only set by `with_budget_projector` in tests, so the gate never fired for users (§09 Budget row). A `y` that spawns past the cap would make Block the same as Warn; a footer that offers a key that does nothing is a lie.
- **Section:** `§02.24 Guards, release notes and small modals` (modes table row `BudgetPreSpawn`, audit row 5, Implementation "Budget gate": "`S` → spawn (rejected on Block)"), `§09 Code findings & open questions` (Budget row: "the budget projector is only set in tests").
- **Rejected:** wiring only in `setup.rs` (config reload would rebuild the enforcer and leave a projector from the old `per_session_usd`); a new `[budget]` key for the floor (no request for it; 0.10 is the value the projector tests use). The §02.24 queue-and-toast redesign (`Esc` keep, `d` drop, `b` settings) is not part of this change.
- **Known gap:** the status-bar hints for `BudgetPreSpawn` (`navigation/mode_hints.rs`) still list `y Proceed` / `s Skip-once` on Block; that file is owned by the keymap work (#1248) in this wave.
- **Source:** #1243.

## 2026-11-17 — Keymap registry declares keys; dispatch stays where it is

- **What:** `navigation::registry` declares bindings (`Chord`, `Scope`, `Action`, `Danger`, label) and `check` encodes the §06 rules (no duplicate in a scope, no inner key shadowing an outer one, no destructive bare lowercase letter, no safe bare uppercase letter without a documented exception). It holds the §06 Global table, the keys `handle_global_shortcuts` takes today (`⌃L ⌃B ⌃X ⌃C`, Shift `Q M C P`, the Shift ones as documented exceptions until the globals issue retires them) and two screens, Log viewer and Session summary. Their footers now come from the registry: `j Down  k Up  g Top  G Bottom` and `j Down  k Up  Enter Expand`. `Esc Back` left those two footers because `Esc` is a Global key and the crumb bar already shows `Esc back`; `j/k` is now two hints because the registry has one binding per chord.
- **Why:** the ADR stub in #1248: rewriting dispatch for every mode in one PR is the big-bang the rollout avoids. A declaration checked by a test catches collisions now; screens move one at a time.
- **Section:** `§06 Keymap`, `§07 ratatui implementation` ("Keymap registry: collisions fail the build"), `§04` keymap registry.
- **Rejected:** dispatching keys from the registry in this PR (touches every handler); the `Reversible` danger level of the §07 sketch (the issue asks for `Safe | Destructive`; add it when a rule needs it); a confirm-step check (`requires_confirm` needs dispatch to know about the registry); merging `j`/`k` into one `j/k` hint (would need leaked or owned strings for a `&'static` hint key).
- **Known gap:** `⌃K` and `⌃Q` are declared as §06 targets; today `⌃K` is unbound and `⌃Q` toggles TurboQuant (#1260). `Shift+P` is declared `Destructive` (a GitHub write) but has no confirm step. F2–F12 are not declared (they come from the mode F-key table).
- **Source:** #1248.

## 2026-11-17 — Teams Launch Executing step lists waves; a wave waits for the previous one to finish

- **What:** `run_team` starts wave n+1 only when every session of wave n is terminal (`TeamLauncher::wait_until_terminal`, `team_verdict`). Paused, stalled and retrying sessions keep the next wave waiting; a killed, errored, hollow or gates-failed session fails the wave and skips the waves after it (`skip_reason: wave n failed: #N …`). The Executing step (`team_wizard/launch_waves.rs`) draws one line per wave: `Wave n  #a #b  finished | running | waiting on wave n-1`, fed by `TuiDataEvent::TeamWaveStarted`. Without a plan it keeps the old `Dispatching team run…` state.
- **Why:** waves exist because later issues depend on earlier ones; starting them on spawn ran dependents on a base without their blocker's work (#1246). The flow map edge `wave spawned → next wave starts (bug)` becomes `wave finished → next wave`.
- **Section:** `§02.17 Teams: Launch` (result panel, "spawned ≠ finished"), flow map node `team.waves`.
- **Rejected:** having the TUI push terminal transitions into the runner per session (the runner already owns the level loop, so a completion wait per spawned session is simpler); drawing waves with `status_chip` (that chip is for a `SessionStatus`, a wave is not one).
- **Known gap:** the Launched step still reads `Team run dispatched.`; it now shows only after the last wave finished. The per-issue result panel of §02.17 is not drawn yet. If the fetched issue never becomes a pool session (for example a launch guard refuses it), the wave waits until the user cancels.
- **Waits with no end of their own:** a wave can hold forever on a Paused session (only a resume or a kill moves it), a Stalled session past its retries (only a kill), or a NeedsPr session whose PR retries ran out (it cannot even be killed today). `Esc` on Executing is the way out: it cancels the run (`run_team_until` + `CancellationToken`), starts no later wave, aborts the tasks still spawning or waiting, leaves running sessions alone (kill them from the Dashboard), and lands on Launch Failed with `cancelled by user while waiting on wave n`. The footer reads `Waves run in order   [Esc] cancel run`. A failed wave's banner now reads its `skip_reason` (`wave n failed: #N …; k downstream issue(s) skipped`), and the terminal-state banner wraps so long reasons are not cut.
- **Rejected (Esc):** Esc leaves the wizard while the run goes on (no screen would show the waves or offer a cancel); aborting only the outer task handle (the per-issue tasks would be orphaned and could still spawn).
- **Source:** #1246.

## 2026-11-18 — Interaction quit modal says what `y` removes

- **What:** the `Ctrl+W` modal on the Interaction screen now reads, one fact per line: `Quit interaction? Removes worktree`, the worktree path, `and local branch <branch>.`, `Unpushed commits are lost; any remote branch or PR stays.`, `Press y to quit, N to keep working.` With no trusted worktree root it reads `Quit interaction? No isolated worktree, so nothing is removed.` The copy comes from `InteractionScreen::quit_modal_lines`, which checks the same empty-`worktree_root` test as `begin_quit_teardown`. The RC4 "Unpushed work will be LOST" second-`y` line keeps its words. Lines wrap (`Wrap { trim: true }`) and the modal height follows the wrapped row count, so at the 80x24 floor a long path wraps instead of being cut, and so does the RC4 line. The width is measured in display columns.
- **Why:** the old text said the worktree was "kept for manual inspection", but `y` wiped the worktree and deleted the local branch (#1242). A confirm that promises the opposite of what happens is the worst kind of dialog.
- **Section:** `§09 Code findings & open questions` (Interaction audit row 1: "The dialog promises the opposite of what happens"), `§02.21` End chat dialog ("deleted / lost / kept" rows).
- **Rejected:** keeping the worktree on quit (teardown on quit is the designed behaviour, #941, and kept worktrees leak disk); building the §02.21 End chat TypedConfirm dialog now (it belongs to the redesigned Interaction screen, out of scope here).
- **Rejected (layout):** one long line per sentence (cut at 80 columns, and a real `<repo>/.maestro/worktrees/issue-N` path pushed the branch off the modal even at 120).
- **Known gap:** the modal is still `Ctrl+W` + `y` and does not read git for the real unpushed-commit count; the §02.21 dialog replaces it. With no trusted root, a `produce_pr` session with no PR still gets the RC4 "Unpushed work will be LOST" line on the first `y`, although nothing is wiped; that line is out of scope here.
- **Source:** #1242.

## 2026-11-18 — TypedConfirm for kill and the bypass warning

- **What:** `ds::confirm::TypedConfirm` (Double border, `Input::single_line`, `Esc` default, `⏎` inert until the typed text equals the token). Kill from the Dashboard asks for the session's issue number (a session with no issue: the first 8 characters of its id); `y`/`n` are now plain text. The bypass warning (`⌃B`) asks for `CONFIRM` then `⏎`, replacing the hand-rolled field that cancelled on the first wrong letter and confirmed on the last right one. The `ConfirmKill` footer comes from the registry (`Enter kill`); `Esc` is the Global back. Both dialogs are drawn last, over the whole frame (`ui::draw_typed_confirm`): inside the content row the activity log cut them at 80x24.
- **Why:** design §05 "Killing the wrong agent" / "Confirming by reflex". The number proves you kill the session you mean; a word only proves intent, so it is kept for global actions (the #1261 ADR stub). Making both modes text-input modes also fixed a live bug: the global `Shift+M` ate the `M` of `CONFIRM`, so the bypass warning could not be confirmed.
- **Section:** `§02.13 Status: session views` (Dashboard "Kill confirm `ds::confirm::TypedConfirm`", spec `dashboard.killConfirm`), `§02.15 Settings` ("Danger confirm"), `§04` `confirm`.
- **Rejected:** typing the word `KILL` for kill (proves intent only); a `y` that still kills (a reflex key); keeping the prefix-check field in `bypass_warning.rs` (hand-rolled input, no backspace).
- **Known gap:** the key is still `k`, not the target `X` (not in #1261). The kill dialog does not show status, elapsed time, cost, the worktree path or the edited-file count from the spec; it says what `pool.kill_session` keeps and loses in plain words. The mode chip does not switch to `INSERT` while typing. The bypass text keeps the run-only wording of `⌃B`; the §02.15 Settings variant (file write, `⌃B` safer) belongs to #1239.
- **Source:** #1261.

## 2026-11-18 — Settings bypass toggle opens the existing bypass warning

- **What:** turning the Settings › Sessions bypass row on no longer stages `sessions.permission_mode = "bypassPermissions"`. The row stays pending and `App::process_pending_settings_bypass` opens the existing `BypassWarning` screen with Settings text, every time (even after ⌃B was acknowledged this run, because Settings writes the committed `maestro.toml`). Typing `CONFIRM` then ⏎ stages the value and turns bypass on through `confirm_bypass_activation("settings (typed CONFIRM)")`; `Esc` or a wrong letter turns the row back off and stages nothing. `App::answer_settings_bypass` (one additive check in `bypass_dispatch.rs`) answers a pending Settings request; the ⌃B branches are unchanged, so there is one warning and one activation function.
- **Unanswered warning:** a pending Settings request belongs to the warning it opened. If that warning is left through a global chord, ⌃B turns the pending row back off before it opens its own warning (so a ⌃B CONFIRM is logged as `tui` and stages nothing), and coming back to Settings closes the stale warning and turns the row off. A row that was already staged on is not touched.
- **Why:** two paths reached the same dangerous state with two different protections (#1239, §09 Settings row, §06 `Ctrl+B` row "Settings must route through it too").
- **Section:** `§02.15 Settings` (row 2 of the audit, poka-yoke row "Turning on bypass for the whole repo by reflex", Implementation "Log the bypass source as settings (typed CONFIRM)").
- **Differs from the target:** §02.15 says confirming only stages the change. Here the confirm also turns bypass on for this run, like ⌃B, so the one activation function writes the audit line (owner to decide; see the PR). The dialog is #1261's `TypedConfirm` through `BypassWarningState::with_text`: title `DANGER: enable bypass for every future session?`, rows `writes sessions.permission_mode to maestro.toml (committed)`, `scope every future session after Ctrl+S; this run now`, `or Ctrl+B turns it on for this run only`. ⌃B keeps `new()` (`THIS session only`).
- **Rejected:** removing the toggle from Settings (it is the documented sole UI for `sessions.permission_mode`); a second warning inside Settings (two doors again); routing through `request_bypass_toggle` as is (it turns bypass off when it is on and skips the warning after the first ack).
- **Source:** #1239.

## 2026-11-18 — The queue reads each item's own session; hollow is a failure; dependent picks do not start

- **What:** every session that enters the pool for the running queue item's issue is recorded on that item (`QueueExecutor::set_session_id`, called from `add_session`, so an auto-retry moves the record to the new attempt). `App::settle_queue_item` reads the outcome from that session only: `Completed` and not hollow (or a satisfied consultation) advances the queue; anything else marks the item failed, and the Queue overlay shows `#N failed — choose action` with `[r] Retry  [s] Skip  [a] Abort`. No recorded session yet (the issue is still being fetched) is not an outcome; a failed fetch of the running item's issue fails the item, so the overlay offers the decision instead of waiting forever. The hollow-retry modal does not open for the session the queue is still deciding on (the running item's, or the failed item's awaiting r/s/a); when the queue takes that decision it sets `hollow_dismissed`, so a retry does not reopen the modal. Any other session, even a manual one on a queue issue, keeps the modal. LaunchQueue builds its work items from the fetch cache or the Issues browser list (`App::lookup_issue`), so `Blocked-by` reaches the dependency graph; when two selected issues depend on each other nothing starts, the user stays on Queue confirmation, and an error toast reads `Queue not started: Issue #B depends on #A, both are selected`.
- **Why:** §02.22 Run loop finding 1 and "Hollow ≠ done": the outcome came from `pool.all_sessions().last()` (any session added last), so a hollow run, or the previous item's result, advanced the queue and spent money on work that depends on it. With real bodies, the old "launch all at once" fallback would have run a dependent before its blocker.
- **Section:** `§02.22 Run loop` (audit row 1, Implementation "Hollow ≠ done"), `§09 Code findings & open questions` (Run loop row).
- **Rejected:** opening the hollow modal on top of the queue (its `[r]` spawns a retry the executor never sees, so the item stays stuck or runs twice); ordering dependent picks topologically (that is the run-plan rewrite, out of scope here); keeping the parallel fallback (it ignores `Blocked-by`).
- **Known gap:** the queue still waits for every pool session (`all_done`) and runs one item at a time; the slot-based loop is the run-plan issue. A session for the running item's issue started outside the queue (by hand) is also recorded on the item; telling them apart needs the launch to carry a queue tag.
- **Source:** #1244.

## 2026-11-18 — ⌃Q quits; every exit chord goes through Confirm Exit with a hold

- **What:** `ds::confirm::HoldToConfirm` (repeat-or-double-tap, `HOLD` 0.5 s, `WINDOW` 2 s; release events, `⏎` and other keys are inert). ⌃Q and `q` quit at once when there is no live work; with live work (pool active + queued sessions, an unfinished queue executor, also between items or awaiting a decision, a completion / auto-PR job in flight, or a team run until its result lands) they open Confirm Exit, and only holding ⌃Q (or pressing it again inside 2 s) quits — `y` and `⏎` do nothing, `Esc` and `n` stay. In the idle dialog `y` and ⌃Q quit. ⌃C and ⌃X always open Confirm Exit, also under the SizeGuard (⌃C used to quit there). Exit chords ignore key release events. The ⌃Q TurboQuant toggle is gone: once per launch, before the first frame, a toast and an activity-log line say that ⌃Q quits and that TurboQuant is in Settings › TurboQuant; the first ⌃Q is never swallowed (owner decision on the #1410 review). The first ⌃X shows `⌃Q quits from anywhere`. The footer pin is `⌃Q quit`. The popup is sized from its lines and drawn last over the whole frame, so the question and the key row show at 80x24 on Home and Dashboard (B1/B2 of #1394).
- **Why:** design §05 "Quitting through an alias" / "Quitting while agents run", §06 `⌃Q`, §09 "⌃X/⌃C quit with no confirm".
- **Section:** `§04` `confirm` (`ds::confirm::{HoldToConfirm, TypedConfirm}`), `§05` poka-yoke rows, `§06` Global keymap.
- **Differs from the target:** the hold key is ⌃Q, not `Q` (`Q` is the global TurboQuant dashboard key; reusing it inside the dialog would shadow it in the registry). The title stays `Confirm Exit` (the crumb names it) and the dialog says `N session(s) still running. Exit anyway?` instead of "Quitting pauses them": the pause-and-resume exit is #1266. The notice is kept per launch, not persisted, so it shows on every launch. With no sessions the dialog names the work: `A queue is waiting for your decision.`, `A team run is between waves.`, else `A queue or PR job is still running.` (then `Exit anyway?`). An issue fetch in flight for a manual launch (`spawn_issue_fetch`) is not counted: it sets no App state. The idle dialog keeps the old `[y]es [n]o` row.
- **Rejected:** true hold via key-release events (needs `KeyboardEnhancementFlags::REPORT_EVENT_TYPES`, which many terminals ignore); letting ⌃C twice quit (people mash ⌃C); persisting the notice flag (needs a state-file write outside this issue); a first ⌃Q that only shows the hint (it swallowed the quit; owner rejected it).
- **Source:** #1260.

## 2026-11-18 — Dashboard Quick Actions scroll to the selection

- **What:** the Dashboard Quick Actions panel (`screens/home/draw.rs`) draws only the rows that fit and scrolls so the selected row is always drawn: `offset = screens::wrap::scroll_offset_for_cursor(selected_action, inner height)`, the existing helper the prompt and issue-browser inputs use. Hidden rows show on the bottom border: `↑ N more` on the left, `↓ N more` on the right, in `text_muted`. At 80x24 the panel shows 6 of 13 rows; after `j`×12 it shows `c t Q S u q` with `q Quit` highlighted and `↑ 7 more`. Enter still runs `selected_action`, which is now always the drawn, highlighted row.
- **Why:** #1396 (smoke test B3/R5 at `de407c5e`): `j` moved the selection onto rows below the panel, nothing looked selected, and Enter ran a hidden row (Confirm Exit, Update, Settings). `S`, `Q`, `t`, `u` were never visible at 80 columns.
- **Section:** `§02.1 Dashboard` ("The Quick Actions list is deleted, not moved"). The target removes this list (#1280); until then it must not run hidden rows. The marker follows the target's overflow rule (`↓ n more` on the border, §02.1 Work list and the Issues list). `↑` goes on the bottom border too, because the top border holds the title and has no room at 80 columns.
- **Rejected:** `List` + `ListState` (the ADR stub's pick): the markers change the block before render, but `ListState` only knows its offset after render, and the panel already ellipsizes labels by hand. Marker rows inside the panel (they cost one or two of the 6 rows at 80x24). A stored, sticky offset on `HomeScreen` (the stateless pin-to-bottom offset is enough for 13 rows and needs no new state).
- **Source:** #1396.

## 2026-11-18 — gh auth comes back without a restart

- **What:** `App::gh_auth_ok` turns true again. Any gh call that succeeds (issue, milestone and PR fetches, a submitted PR review, a Shift+P retry that opens its PR) flips it back and logs `GitHub authentication restored.` once. A PR action that would be refused for lost auth first runs one `gh auth status` (`app/gh_auth.rs`, on the blocking pool, inside the completion job, at most 5 s; a slower answer counts as signed out and the `gh` child is killed) and goes ahead when gh is signed in again. While false, the log row draws `⊘ gh auth expired · PR create paused · fix: gh auth login, then Shift+P` (`tui/gh_auth_warning.rs`) instead of the old "GitHub CLI not authenticated" banner.
- **Why:** #1241, §09 Dashboard row 10: one auth error locked PR work for the life of the process.
- **Section:** `§05` "PR action while gh is signed out", `§09` Dashboard row 10, flow-map node "gh auth expired · PR rows ⊘".
- **Differs from the target:** there are no PR rows on the Dashboard yet (#1277), so only the header line shows the state. The target's `⏎` recheck key is not wired; the fix names `Shift+P`, the existing retry key. The line still sits on the activity-log row (moving it is the status bar issue).
- **Rejected:** a recheck on every gh call (a subprocess per call; the ADR stub's latency concern); a recheck on draw (blocks the render loop); a new `RepoProvider::auth_status` trait method (every fake provider would need it; a closure probe is enough).
- **Source:** #1241.

## 2026-11-18 — ratatui 0.30 port: ratatui-textarea, Shift+Tab, agent-graph pixels

- **What:** ratatui 0.29 → 0.30, crossterm 0.28 → 0.29, and `tui-textarea` 0.7 → `ratatui-textarea` 0.9 (same `TextArea` API; `cursor()` now returns `DataCursor`, read back as `(row, col)`). Three behaviour fixes keep the screens as they were: (1) `widgets::input::feed` is the one key mapping every editor uses to feed a `TextArea` (the canonical `Input` and the seven sites that still hold a raw `TextArea`); it drops Shift+Tab, so Shift+Tab never types and screens keep it for moving focus back; (2) `agent_graph::render::floor_shift` moves edges and node boxes half a grid pixel so they land on the same cell as in 0.29; (3) nothing else. One snapshot changes: the landing Internet chart midline moves one braille dot down.
- **Why:** ratatui-textarea maps crossterm `BackTab` to Shift+Tab, and its default keymap inserts a tab for it (tui-textarea 0.7 mapped it to `Key::Null`), so Shift+Tab typed spaces into the milestone goal field. ratatui 0.30's canvas `Painter::get_point` rounds to the nearest pixel (0.29 floored), but `ctx.print` labels still floor: without the shift, 24 agent-graph snapshots moved, file labels got a one-cell gap to their edge (the #569 regression) and flat edges stepped a row. The landing midline sits at y = 0, an exact .5 tie on that chart, so it rounds one dot down; the chart still reads the same.
- **Section:** `§02.20 Agent graph` (edges touch their file labels), `§02.21 Interaction` and `§02.3 Create milestone` (composer and wizard key handling). No visual target changes.
- **Rejected:** accepting the 24 agent-graph snapshot changes (brings back the #569 gap); snapping node positions to cell centres (tried: labels placed by `place_label` then drift, more snapshots changed); staying on ratatui 0.29 until tui-textarea ships a 0.30 build (blocks Dependabot, and tui-textarea moved to ratatui-textarea); keeping two ratatui copies with `deny.toml` skips (types do not match, it does not build).
- **Source:** #1413.

## 2026-11-18 — Help overlay scroll stops at the end; key column fits the longest key

- **What:** the Help overlay (`tui/help.rs`) measures its wrapped content with `Paragraph::line_count` at the inner width it draws with, clamps the scroll to `rows - inner height`, and writes the clamped value back into `HelpOverlayState`, so `j` / `PgDn` stop with the footer `[j/k] Scroll  [/] Search  [?/F1/Esc] Close` on the last row and one `k` moves up at once. The key column is per mode: the longest key + 2, capped at a third of the inner width; a key longer than the cap gets one space. On Landing the longest key is `^Q / q / Ctrl+c / ^X` (20), so the column is 22 (was a fixed 16) and `d/f/a/i/m/r/p/h/s/t` no longer runs into `Run an action`.
- **Why:** #1397 (smoke test B4/B5 at `de407c5e`): `j` scrolled the box to blank, and a 19-character key touched its description.
- **Section:** `§06 keymap` (flow-map node `start.help`, "Help (? / F1)"). No visual target changes; the Help content itself is #1398.
- **Unstable feature:** the row count comes from `Paragraph::line_count`, behind the ratatui feature `unstable-rendered-line-info` (no new crate, `Cargo.lock` unchanged). Real wrapping is needed: at 80 columns `Shift+P  Manually retry PR creation for selected session` is wider than the 70-column inner box and wraps to a second row, so a plain `lines.len()` would stop the scroll one row early per wrapped line. If a ratatui bump renames or changes it, `help_scroll_clamps_to_content_end` (80x24 and 80x27) goes red.
- **Rejected:** a fixed 16 column with a forced separator (the column stays ragged for long keys); drawing Help without `Wrap` and using the plain line count (long descriptions get cut off at the border); counting rows by `width / inner width` by hand (word wrap breaks earlier, so the clamp would drift from what is drawn).
- **Source:** #1397.

## 2026-11-18 — ⌃K command palette over the keymap registry

- **What:** `ds::palette` (new): `⌃K` opens a 64x12 Rounded box on `surface_overlay` over a dimmed frame (`Modifier::DIM` on every cell), titled `Command palette` with an `INSERT` chip, a `›` query row (canonical `Input`), the matches and a `⏎ run ↑↓ pick Esc close · N of M commands` row. Entries are `registry::actions_on(registry(), mode)` (Global plus the screen block, first chord per action, `⌃K` itself left out) and `registry::PALETTE_COMMANDS`. ⏎ replays the entry's chord through `handle_key`; tabs push their screen. `network` shows an info toast `Network diagnostics: not built yet`.
- **Why:** #1255; design §04 `palette`, §06 `⌃K`, §08 phase 4. The ADR stub's recommendation (registry plus a short palette-only list declared next to it) is taken: one list, already held to `keymap_is_poka_yoke_clean`.
- **Section:** `§04` CommandPalette (`#c-palette`), `§06` Global keymap.
- **Differs from the target:** the module is `ds::palette`, as the design names it, not `widgets/palette.rs` from the issue (#829 was closed unbuilt, so that file never existed). No nucleo dependency and no modal stack (#829 and #830 were closed as not planned): a plain subsequence match in registry order, and the palette is one `Option` on `App` like `help_state`. Rows show the registry label and key; the mock's per-entry description column shows only `asks to confirm` for destructive entries or the disabled reason, because the registry has no descriptions. Only `concerns` has a disabled reason today (no review pending). Inside a text field `⌃K` stays the field's, as the issue says; design §02 (Run prompt) keeps `⌃K` global even there. `network` has no view to open: Home is Mission Control and the old landing Internet chart is not drawn and draws synthetic numbers, so the command says so instead of showing made-up rates. The TabBar right side still says `? help` (the #1258 shell-rows entry, point 3); switching it to `⌃K palette` is a follow-up, `tab_bar.rs` is outside this change.
- **Rejected:** a palette-owned command list (drifts from the registry); a palette handler per action (replaying the chord keeps one dispatch); nucleo (a dependency for ~25 short labels); showing the synthetic landing network rates as diagnostics.
- **Source:** #1255.

## 2026-11-18 — Every bypass path shows the chip; a Settings save never turns bypass on

- **What:** one value sets the pool mode and the `▲ BYPASS` chip on every path. `maestro run` passes its resolved agent into setup (`setup_app_for_agent`) instead of resetting the pool afterwards; the log names the source (`cli`, `config`, `agent <id>`). A mode with its own `permission_mode = "bypassPermissions"` turns the chip on when its session is added and logs `mode <name>`. Settings › Providers: setting an agent's Permission Mode to `bypassPermissions` opens the same Settings bypass warning as the Sessions row (#1239, same `with_text`); `Esc` puts the agent's last saved value back and stages nothing. A Ctrl+S save never turns bypass on and never sets the warning as acknowledged; when it asks for bypass with no CONFIRM in that flow, the pool stays out of bypass and the log says so. A save turns bypass off only when the save itself moves the mode off bypass; a bypass turned on with ⌃B or `--bypass-review` stays on after an unrelated save, pool included.
- **Why:** the chip and the pool drifted on three paths (#1411); bypass auto-accepts every review concern and the repo is public.
- **Section:** `§02.24 Guards` (bypass), `§02.15 Settings` ("Danger confirm"), status bar `▲ BYPASS` chip.
- **Judge round:** the pool is in bypass only after a pool-level source (CLI, config, ⌃B or Settings CONFIRM for the Sessions row or the default agent). A save keeps bypass only when the pool was already in bypass, so a chip lit by a mode never puts the pool in bypass. Settings › Modes goes through the same pending request and typed CONFIRM. The warning's `writes` row names the key Ctrl+S writes (`sessions`, `agents.<id>` or `modes.<id>` `.permission_mode`), then `to maestro.toml (committed)`. A confirm for a mode or a non-default agent stages only that entry: the pool stays out and the log says `Bypass staged for …`; the warning title and scope say so.
- **Spawn time:** the chip check runs right before every spawn (`App::note_spawn_bypass`, called from `try_enter_prespawn_gate`, the budget proceed path and the first interaction turn), so a mode-bypass session that was queued when ⌃B turned bypass off lights the chip again when it starts.
- **Rejected:** a sync check after each path (ADR option b: three paths had already drifted); turning the pool to bypass for a mode (widens bypass to every session); clamping a mode's bypass to the pool mode (drops a documented config feature without an owner decision).
- **Source:** #1411.

## 2026-11-19 — `u` queues the upgrade while agents run; the chip shows it

- **What:** `u` on the update chip downloads at once only when there is no live work. With live work (`input_handler::has_live_work`, the #1260 quit check: pool sessions, an unfinished queue, a completion or PR job, a team run between waves) it sets `UpgradeState::Queued` and the chip reads `↑ queued · after N agents` (`after 1 agent`; `until idle` when the work left is not an agent). Only `u` unqueues (with a log line); `Esc` hides an available chip but leaves a queued upgrade queued. A version check that lands while queued keeps it queued. Each `check_completions` tick, after promotion, starts a queued upgrade once there is no live work, with an info toast `Fleet idle: upgrading to <version>`.
- **Why:** #1267; design §05 "Upgrading mid-run" (Control, motion-step) and §06 `u` "Upgrade (queued while agents run)". A restart under running agents cuts their work off.
- **Section:** `§05` Poka-yoke catalog, `§06` keymap `u`, flow map `start.update → start.upgrade` ("upgrade (queued until idle)").
- **Differs from the target:** the queued chip keeps the update chip's drop rule (#1257: it drops first), so at 80 columns with the fleet and budget shown it is not drawn; the activity log line says the upgrade is queued.
- **Rejected:** blocking `u` while busy (loses the intent, as the ADR stub says); a second idle check for the upgrade (would drift from the quit path's).
- **Source:** #1267.

## 2026-11-19 — v0.34.0 judge follow-ups: one status colour, Critical resource chips, Block footer, title restore

- **What:** (1) `ds::toast` keeps at most 5 error toasts waiting; a newer error drops the oldest. (2) `Theme::status_color` maps `NeedsPr` / `ConflictFix` to the v1 tokens `status_needs_pr` / `status_conflict`, so the chip (`ds::status_chip`, which now just calls `status_color`) and the older rows draw one colour per state. (3) The Needs-you budget / quota chips use `GaugeLevel::Critical` (high + bold) once spent / at 100% of a window, High below. (4) On a budget **Block** the footer shows only `n Cancel` (plus the `⌃Q quit` pin): `y` / `s` do nothing there since #1243. Warn keeps `y Proceed  n Cancel  s Skip-once`. (5) The first terminal-title write pushes the shell's title (XTWINOPS `CSI 22;0 t`); quit writes `maestro`, then pops it (`CSI 23;0 t`), so a terminal with a title stack gets the shell's title back and one without keeps `maestro`.
- **Why:** #1382 (judge notes on #1359, #1363, #1381, #1385).
- **Section:** `§04` `#c-toast`, `#c-chip`, `#c-attention`; `§04 ds::key_hints` footer.
- **Differs from the issue:** the landing "compact console" item is already true on main: #1383 made Home Mission Control (no Release Console), and it fits at 80x27; the test now checks 80x27 and 80x28. The "`q quit` under the log drawer" item is already true: since #1260 the pin is `⌃Q quit`, and ⌃Q quits with the drawer open (`log_drawer_open` snapshot shows `Esc Close log   ⌃L close … ⌃Q quit`).
- **Rejected:** a per-mode Block entry in `navigation/mode_hints.rs` (its keymap is per `TuiMode`, it cannot see Warn vs Block; the footer already overrides hints per state for Confirm Exit); a budget Block that fails the first interaction turn in the chat instead of opening the gate modal (two gate UIs for one rule).
- **Source:** #1382.

## 2026-11-19 — Fullscreen and Agent graph take their own keys

- **What:** `handle_secondary_mode_keys` gets a `Fullscreen` arm (`j` / `k` / `↓` / `↑` scroll the output, `Esc` back) and an `AgentGraph` arm (`g` back to the panels, `Esc` back). Both consume every other key, so none reaches `handle_overview_keys`: `k` no longer opens Confirm Kill for the hidden grid selection, and `p` / `r` / `D` / `Enter` / `d` / arrows do nothing there. Fullscreen scroll is rows above the tail (`ScreenState::fullscreen_scroll`, 0 = follow the tail), clamped at draw time and reset when Fullscreen opens. Both keysets are declared in the registry (`navigation/registry_screens.rs`, new `Action::TogglePanels`).
- **Why:** #1240; design §09 smoke finding 1 ("Fullscreen has no key handler … `k` opens `ConfirmKill`") and the §09 UX row "Pressing `k` to scroll and opening a kill dialog".
- **Section:** `§09` Status / session views (Fullscreen row), `§06` keymap.
- **Differs from the target:** the target Output sub-view (`OutputViewState { offset, follow, open }`, `PgUp PgDn Home End`, the whole transcript) is the operate epic (#1288) and out of scope; this keeps `last_message` and adds only `j k ↑ ↓`. The registry blocks are `.hidden()`: a visible block would make `footer_hints` replace the footer and drop the Global `Esc Back` (Global keys are not redeclared in a screen), which `agent_graph_mode_hints_include_esc_back_and_g_panels` guards. `Tab` on these screens no longer jumps to Overview (it came from the Overview fall-through); `Esc` still goes back.
- **Rejected:** `handle_overview_keys` checking the mode (the defect is the dispatch, and every new mode would need another check); arms in `handle_mode_keys` as the issue hints (they run before `handle_global_shortcuts`, so `?`, F-keys, `Q`, `⌃L` would stop working on these screens).
- **Source:** #1240.

## 2026-11-19 — The budget cap and a confirmed quit pause agents; `maestro resume` brings them back

- **What:** at 100% of `[budget].total_usd`, `check_budget` no longer sets `running = false`. It calls `SessionPool::pause_all(BudgetCap)`: every Running session gets SIGSTOP **and** `transition_to(Paused, BudgetCap)` (the old `pause_all` sent SIGSTOP with no status change, so `p` left the row on Running). New spawns wait at the existing pre-spawn gate (Block at the cap). The log line says `GLOBAL BUDGET REACHED: $x/$y — n paused, new spawns wait · raise the cap, then r resumes`; `r` (resume_all) now moves Paused back to Running. Every exit runs `save_on_exit` → `App::pause_for_exit` instead of `kill_all`: Running and Paused sessions stop their agent process and are saved as Paused with their worktree path; a session parked at the pre-spawn gate (Queued), Spawning, Stalled and Retrying keep their status (resume already restarts those); the queue is saved as Queued. The exit summary ends with `n paused · resume with maestro resume`. At the cap the Needs-you budget row reads `n paused · raise cap, then r resumes` instead of `$x of $y spent` (38 columns, so it is drawn whole in the 40-column reason at 80 wide); `BudgetSignal` carries `paused`. `maestro resume` now picks Paused sessions and restores them with the same id, worktree and agent conversation id; the pool reuses a kept worktree instead of failing `git worktree add`. `--once` has no operator to raise the cap: the loop ends at the cap and exits non-zero with `n session(s) paused · resume with maestro resume`.
- **Why:** #1266 (poka-yoke, decided 2026-11-14): the cap and the quit destroyed running work.
- **Judge round (#1422):** a session the cap cannot SIGSTOP (no pid: MiniMax and Ollama report none; non-unix builds) is never shown Paused: its turn is cancelled and it is recorded Errored (`BudgetCap`), which keeps its worktree; the log says `n paused, m stopped`. A manual `p` leaves such a session running. The exit records statuses and saves state **before** any agent is stopped, and before the terminal teardown; the upgrade restart saves the same way. `maestro resume` keeps the id and recorded worktree for every status it restarts (Queued, Spawning, Stalled, Retrying, Errored, Paused), and refuses a session whose worktree is on disk but not recorded instead of running it in the main checkout. A plain `maestro` / `maestro run` launch keeps saved Paused sessions in the pool's finished list, so its state saves do not drop them; the launch hint counts Paused. The exit summary names sessions quit had to kill (`killed at quit (cannot pause): …`). `ds/attention.rs` hit the 400-line cap, so `pad`/`age` moved to `ds/attention_fmt.rs` (no behaviour change).
- **Judge round 2 (#1422):** a cap-stopped session (Errored with reason `BudgetCap`) is never auto-retried (`RetryPolicy::may_retry` refuses it): a retry would spend past the cap, and it ran in the main checkout while finalizing the original tore down its worktree and branch. The sweep finalizes it like any non-retryable Errored session, so the worktree is kept, and the path is recorded on the session for `maestro resume`. `r` does not resume a session paused by a quit or restart (its turn was cancelled). After a failed upgrade restart the log says `Restart failed after the agents were stopped and saved · quit, then run maestro resume`. The cap row counts only this run's Paused sessions (the ones `r` can resume). GatesRunning, NeedsPr and NeedsReview are left alone at quit (no process, cannot be Killed) instead of getting a wrong "Killed at quit" line. The exit has one save, and the agents stop only after it (`save_then`). If that save fails, the run exits non-zero: `could not save maestro state at exit (…): n paused agent(s) are not recorded for maestro resume; their worktrees are kept under .maestro/worktrees`. The upgrade restart never execs over a failed save. `r` resumes a Paused session only while its turn is live (a cap pause followed by a failed restart cancelled it). A plain launch keeps an earlier run's cap-stopped records (Errored + `BudgetCap`, worktree recorded) as well as its Paused ones, so `maestro resume` still finds them.
- **Section:** flow-map nodes `budget.cap` ("Cap reached → spawns wait"), `dash.near_cap`, `exit` ("Exit: agents paused, resumable"); `§02.24` (decided open questions); quit dialog in `c-confirm`.
- **Differs from the target:** agents do not stay alive across the exit (ADR on #1266: a stopped process outside maestro is invisible and leaks). The process is stopped; resume restarts it in the kept worktree, on `--resume <agent session id>` when one was bound (today that id binds at the end of a turn, so a quit mid-first-turn restarts the prompt in the same worktree). Interactive, CiFix and ConflictFix sessions are still killed at exit: their status cannot become Paused and `maestro resume` does not pick them up.
- **Rejected:** leaving SIGSTOPped agents running after maestro exits (orphans); keeping `kill_all` on the exit path for non-cap quits (kills work the operator did not choose to kill); a new spawn guard for the cap (the pre-spawn gate already blocks at the cap).
- **Source:** #1266.

## 2026-11-19 — Help is built from the keymap registry

- **What:** Help (`?`) lists every registry key with its registry name. `navigation/registry_help.rs` turns `registry()` into Help rows, one per (scope, action, label), aliases joined (`? / F1`, `⌃Q / ⌃X / ⌃C / q`), hidden aliases included. `keymap::global_keybindings()` is only the registry "Global keys" group (no digit rows). `mode_keymap` appends `keymap::mode_help_groups(mode)`: the screen's registry block, the digit tab rows (`1  Home` … `7  PRD`) on the seven tab screens only, and the hand-written Overview keys (`Enter`, `1-9` session jump, Views, Session Control, Scrolling, `S / F2`) on Overview only. `help::shown_groups` leaves out a Global row when the screen's own rows name one of its keys, so no key has two meanings on one screen (`Tab` cycles the view on Overview). Home's letters are one row each from `home::mission::actions()` (`t  Teams`), not `d/f/a/i/m/r/p/h/s/t  Run an action`; Dashboard's come from `QUICK_ACTIONS` minus the Global chords (`Q M u q`), Actions first so `S  Settings` is on the first page at 80x24. The Home Help title reads `Home`.
- **Why:** #1398 (80-column smoke finding B9): the hand-written lists drifted (Dashboard missed seven letters; ⌃B, ⌃L, `Q` were not in Help; Home showed `1-9`). Judge round: the Overview rows showed on every screen (`t / F5` next to `t  Teams` on Home, `S / F2` next to `S  Settings` on Dashboard), and the registry's tab rows showed on Overview, where digits open a session.
- **Section:** `§06` Keymap, `§07` "Keymap registry".
- **ADR:** (a) generate Help from the registry, not (b) hand-written lists plus a coverage test: (b) keeps two lists that a new binding must both touch. Descriptions are the registry labels; `Quit` and `TurboquantDashboard` add one detail each (`asks first while work is live`, `dashboard; on/off in Settings › TurboQuant › Enabled`). The ⌃K palette keeps `actions_on` (one command per action, visible only); Help needs every chord, so it reads `registry()` directly with the same scope rule.
- **Differs from the target:** `/team` finds a row on Home (`t  Teams`) but not on Dashboard: no key there opens Teams, and Help does not invent one. The registry still declares `1`-`7` as Global; Help shows them only where `tab_key_target` dispatches them. `/` and `⌃S` are listed on every screen although some screens do not dispatch them (registry Global, out of scope). Home's `Tab  Switch Needs you / Actions` row stays (Compact has no Actions panel; layout is not this issue).
- **Rejected:** `KeyBinding` with owned `String` fields (touches every `KeymapProvider`); rows cached in a `LazyLock` instead, like `footer_hints`. Last-row-wins de-duplication (the Global "back" would replace a wizard's own `Esc` text).
- **Source:** #1398.

## 2026-11-19 — Text at 80 columns: `…` for one-row strips, wrap for dialog text; no `-0`; Overview empty state; confirm counter

- **What:** (1) The Cost gauge label uses `ds::money` and a sanitized total, so no sessions reads `$0.00 / $50.00 (0%)`, never `$-0.00 (-0%)`. The `-0.0` came from `MaestroState::update_total_cost`: an empty `f64` sum is `-0.0` in current Rust; it now adds `0.0`. (2) One-row strips end with `…` (`ds::fit::ellipsize_line`, new): activity log lines, Project Stats Issues/Sessions rows, the Milestones title row, the Session Costs rows. The PRD hint row drops whole hints from the end (`[R] reset  [Esc] back` at 80 columns; `Esc back` stays in the CrumbBar). The Session Costs Title column shrinks (at most 45) so `Cost  Status  Elapsed` fit; rows use the header's separators and a status wider than 10 ends with `…`. The Milestones gauge bar takes what its label leaves, so `24/26 issues (92%)` is whole. The Dashboard header marquee ends its window with `…` while more text waits to the right. (3) Launch-dialog option sentences wrap under their first column (`unified_pr_toggle::checkbox_rows` sizes the row). (4) Overview with no sessions uses `EmptyState`: `No agents are running.` / `Esc back to the Dashboard, then i Issues or r Prompt to start one.`; the footer dims `Enter Detail`, `c Copy`, `f Full`, `g Graph` (`ds::key_hints::draw_dimmed`). (5) The typed-confirm counter counts the matching prefix; a wrong letter reads `does not match`.
- **Why:** #1399 (80-column smoke test B6, B7, B8, R3, R7).
- **Section:** `§02.14` money; `§04` `key_hints`, `confirm`, `EmptyState`; the shell footer rules.
- **Differs from the issue:** the Overview empty state names `Esc` then `i` / `r`, not `3` or `r` directly: Overview is a flow, so digits there open a session (`1`-`9`), and `r` there resumes paused agents. Dimmed hints, not hidden: `navigation/keymap.rs` tests pin the Overview hint list. The PRD welcome banner row is still cut at 80 columns; it is not in the B7 table.
- **Rejected:** ellipsizing the launch-dialog sentences (the dialog has rows to spare; a cut option sentence hides what the toggle does); hiding the session hints (they tell what Overview does once a session exists); a second `&str` ellipsis helper (`ellipsize_line` cuts spans; the `&str` case keeps `landing::draw::ellipsize`).
- **Source:** #1399.

## 2026-11-19 — A quit saves Interactive, CiFix and ConflictFix sessions; Confirm Exit names what it still ends

- **What:** `SessionPool::pause_for_exit` keeps the status of Interactive, CiFix and ConflictFix sessions (like Queued and Stalled) and records their worktree path; `maestro resume` picks them up and restores each one in its own kept worktree with its agent session id, agent, `session_mode` (plus turns and the Produce-PR choice) and CI / conflict fix context, so it comes back as the same kind of session. The one kind a quit still ends is an adopted conversation (`adopted_cwd` set): it runs in its transcript's cwd, never a worktree, so resume cannot bring it back. While one is open, the live-work Confirm Exit shows a red line under the question, `Quit ends (no resume): S-1a2b3c4d, #12` (at most four labels, then `+N`, so it fits at 80x24), before the quit. `maestro resume` never picks an adopted conversation.
- **Why:** #1423: these sessions were killed at quit and the work in flight was lost; the exit summary named them only after the quit.
- **Section:** quit dialog in `c-confirm`; flow-map node `exit` ("Exit: agents paused, resumable").
- **Differs from the target:** this supersedes the #1266 entry's "Interactive, CiFix and ConflictFix sessions are still killed at exit". An adopted conversation is still ended at quit; its transcript stays, so it can be adopted again.
- **Rejected:** resuming adopted conversations in their original cwd (resume restarts through the pool, which always gives a worktree; running in the transcript cwd can be the main checkout); moving these statuses to Paused (no valid transition, and a Paused row reads as SIGSTOPped).
- **Judge round (#1426):** a chat that was waiting for the user at quit comes back the same way: `restore_session` keeps it Interactive and `App::add_session` registers it with `SessionPool::restore_idle_chat` in its kept worktree, so no turn is sent and nothing is spent until the user types. A quit never records `.` (a chat that fell back to the main checkout) as a worktree, and `restore_session` refuses a recorded path that is not `<repo>/.maestro/worktrees/<slug>` (or is on disk but not a git worktree), and a chat with no recorded worktree. A plain `maestro` / `maestro run` launch keeps only part of what `maestro resume` picks up (`keep_saved_resumable`): Paused, Interactive, CiFix and ConflictFix records, and Queued / Spawning / Stalled / Retrying / cap-stopped (Errored + `BudgetCap`) ones with a recorded worktree; never an adopted conversation. It drops a crashed Running first turn, an Errored record below the cap, and a Queued / Spawning / Stalled / Retrying / cap-stopped record with no recorded worktree, though `maestro resume` would pick those up (#1508). An upgrade restart runs the same command line again (`restart_with_same_args`), so it keeps what that command keeps.
- **Judge round 3 (#1426, after #1424 merged):** `select_first_turn` lets an idle chat (status Interactive) through with no first-turn note, with or without an agent session id (codex, minimax, ollama, opencode and qwen never return one): it comes back waiting, so nothing re-runs. `cmd_resume` keeps every saved record a later `maestro resume` could pick up (Running, Paused, Spawning, Queued, Stalled, Errored, Retrying, CiFix, ConflictFix or Interactive, never an adopted conversation) and this run does not restore, with or without a recorded worktree (`plan_resume` → `SessionPool::keep_saved`, #1487), so a skipped first-turn session, a crashed Running first turn and an Errored record below the cap are still in state for a later resume; finished records (Completed, Killed, ...) are not kept. `keep_saved_resumable` also keeps Spawning records with a worktree. An idle chat whose worktree is gone is refused at resume (`this chat's worktree is gone`) instead of failing on the next message.
- **Source:** #1423.

## 2026-11-20 — Home What's new card and first-run logo

- **What:** Wide Home fills the Insight slot under Budget & quota with a What's new card: `What's new v<installed version>`, one ` + text` line per CHANGELOG highlight (up to four, cut with `…`), then ` n all notes`. Home draws the big logo and version on top only on the first run (no `maestro-state.json` when `maestro` started) and only when 24 body rows stay under it.
- **Why:** #1279: the Release Console content had to land somewhere after #1264; finding 5 keeps the logo for `firstRun` only.
- **Section:** `§02` Home `whatsNew()`, finding 3 and 5; `§08` phase 2 card.
- **Differs from the target:** the design puts `n all notes` in the card's title row; Home's rule (#1264) is no key hints in panel titles, so it is the card's last line. Throughput and Change mix are not drawn: Throughput needs a measured source; this issue's done-when names only What's new. The design's `firstRun` Home shows no logo; this follows finding 5 ("Big logo only on first run") instead. Network diagnostics is not built: the old landing chart's numbers come from `network_rates(tick)`, a formula, and the owner's rule is never to show synthetic numbers as real; palette `network` keeps its toast.
- **ADR:** Network diagnostics as a crumb screen (shell stays, Esc returns) is still the recommended shape for when a real probe exists; not built here.
- **Rejected:** reading the CHANGELOG in `App::mission_view` on every frame (the card is built once in `App::new`, and tests can set a fixed one); a `first_run` flag stored inside the state file (the file's existence already says it, and every quit writes it); drawing the logo in the Insight column (it is Wide only, and the logo is the first-run welcome on every width that has the rows).
- **Source:** #1279.

## 2026-11-20 — Overview grid keys use the drawn area; Compact Home footer drops `Tab`

- **What:** (1) The Overview draw stores its body rect in `PanelView::drawn_area`; the arrow and `[` / `]` keys build their `GridLayout` from it (`PanelView::grid_layout`), not from `crossterm::terminal::size()`. Every Overview draw also re-maps `panel_view.selected` into the drawn layout (`PanelView::sync_to_layout`), so after a key, an added or dismissed session, or a resize, the highlighted panel is the session that `Enter`, `f`, `k`, `l` and `c` act on. The selection is still a flat index: when a queued session is promoted, the pool reorders and the index can point at another session (highlight and target still agree; selection by id is the target design, not this issue). The draw also clamps a stale page, so a `D` on a later page cannot slice past the end. (2) `GridState::select_index` takes the session count and clamps the index to the last session, so a too-large index cannot push the page past the end and panic the draw. (3) The footer leaves out hints whose key does nothing (`mode_hints::hidden_hint_keys`): on Home at Compact (no Actions panel) `Tab Next panel` is gone.
- **Why:** #1384: the keys used a full-terminal layout and the draw a body layout. At 80x24 with 5 sessions the body fits one row, the terminal three, so `Down` selected #103 while no panel was highlighted.
- **Section:** `§02.1` Overview grid (`ui.rs, panels.rs`); `§00` footer rule "Hints live only in the footer, for the focused context".
- **Differs from the target:** none; the grid itself is unchanged (the target merges Overview into Dashboard, out of scope). Help drops the same hidden keys, so Home's `Tab  Switch Needs you / Actions` row is gone at Compact.
- **Rejected:** dimming `Tab` like the #1399 session keys (a dimmed hint still says the key will work later; on Compact it never does); computing the layout in the key handler from a copy of the `ui::draw` row split (two places to keep in step); storing the whole `GridLayout` (it depends on the session count, which can change between draw and key).
- **Source:** #1384.

## 2026-11-20 — Shift `Q` `M` `C` `P` are no longer globals; Milestones `r` reloads

- **What:** `handle_global_shortcuts` no longer takes `Q`, `M` or `C`, and takes `P` only on Overview. `Q` reaches Dashboard's own quick action (`Q  TurboQuant Savings`) and `M` reaches Dashboard's `M  Review Milestone`, which the globals had eaten. The session-complete modal is a Settings row (Theme › `modal_on_complete`, schema field in `TUI_FIELDS`), saved only by Settings' ⌃S, so no other key writes the config file. The ⌃K palette has a command per retired action (`TurboQuant dashboard` `Q`, `session-complete modal (Settings)`, `review concerns`, `retry PR` `P`); `review concerns` is off with no review pending, `retry PR` off outside Overview, and `retry PR` runs `P` through `handle_key`. Help's `⌃K` row reads `palette — TurboQuant, modal Settings, retry PR`, so `/turbo` and `/setting` still find them. On Milestones `r` reloads (`FetchMilestones`, drained in `dispatch_to_active_screen`) and run-all is `R` (registry: Milestones `r` Safe, `R` Destructive); 2+ issues still open the queue review first. The concerns-ready log line says `⌃K review concerns`.
- **Why:** #1265: the Shift globals fired from almost every screen (§09 "Dashboard M writes maestro.toml"), and `r` meant reload everywhere except Milestones, where it spawned agents.
- **Section:** `§06` Keymap; `§09` Dashboard; Milestones (tab 4, `r` "was run-all").
- **ADR:** retire all four at once, not one per screen issue: they share one dispatcher block and one registry block, and the palette entries are the migration path.
- **Differs from the target:** the target puts TurboQuant in a Dashboard Tokens view, concerns in each PR's Reviews panel and PR retry as an armed ⏎ on Dashboard PR rows (02.1, 02.12); those screens do not exist yet, so `P` stays on Overview (no confirm, as before) and the rest are palette commands. `R` on a milestone with one open issue still launches it directly (the run plan behind `R` is the milestones issue). `A` (next agent) stays the last Shift global.
- **Rejected:** a `Q`/`C` key on another screen (no screen owns them yet); a "Palette commands" Help group (one `⌃K` key with five actions breaks `help_never_gives_one_key_two_actions`); a visible Overview registry block for `P` (it would replace the Overview footer).
- **Judge round (#1431):** Milestones Help has one row each for `r` (`reload`) and `R` (`run all — asks first for 2+ open issues`): the screen's own list drops them, the registry rows stay. The palette shows a command's key only on the screen where that key works (`Q` on Dashboard, `P` on Overview); `PALETTE_COMMANDS` is `(label, command, Option<(key, screen)>)`. The `⌃K` Help row reads `palette — TurboQuant; on/off in Settings`. The recovery hints name Overview: `gh auth login, then Shift+P on Overview` (the `fix:` word is dropped so the line fits 80 columns) and `AUTH_RECOVERY_HINT`.
- **Source:** #1265.

## 2026-11-21 — Shared wizard frame: stepper, checklist column, errors on field borders

- **What:** `ds::stepper` draws the one-row wizard progress (`✓` done, `●` current, `○` ahead, `✗` errors) and collapses to `Step n/N · Label` + a dot track below 100 columns or when the labels do not fit. `WizardFrame::draw_stepped` lays out the stepper row (state slot on its right), the body, and the Draft checklist: a 42-column `checklist_panel` on Wide, a `ready_strip` row on Regular and Compact. `wizard_frame::field_block` puts a validation error on the field's bottom border (`✗ message`, `accent_error` border) instead of the footer line.
- **Why:** #1274: five flows (issue, milestone, adapt, team compose, team launch) need one frame before their own issues (#1281–#1284) migrate them.
- **Section:** `§02.2` Create issue, `§02.3` Create milestone (`stepper()`, `field()`, `checklistPanel`, `readyStrip`); reused by `§02.11`, `§02.16`, `§02.17`.
- **ADR:** extend `WizardFrame`, not a second frame: one frame is the rule. The extension is a new method and header type (`draw_stepped`, `WizardStepHeader`) beside the old `draw`, because adding `steps`/`current` fields to `WizardFrameHeader` would break the five struct literals in wizard files that this issue does not own; `draw` is the compatibility path until each wizard migrates.
- **Differs from the target:** the design puts `● draft saved 12s ago` on the CrumbBar's right. The CrumbBar is the shell row drawn by `ui::draw` (#1258) with no per-screen state yet, so the frame puts the state on the stepper row's right (where the design shows the key choice so far). Moving it into the CrumbBar needs a `Screen` hook for the crumb state slot; not built here. The frame has no footer row: hints come from `Screen::footer_hints` (#1258 rule). The bottom-border error is centered like the panel title.
- **Rejected:** `ds::wizard_frame` as a new `ds` module (a second frame type next to `WizardFrame`); drawing a CrumbBar inside the frame (a second crumb row under the shell's); `Focus::Danger` (Double border) for a field error (Double means a destructive confirm).
- **Judge round (#1433):** the collapsed stepper ends with `ds::fit::ellipsize_line`, so a long label at 80 columns ends in `…` instead of a silent cut. `stepper_line` takes the row width (for the 100-column rule) and the room beside the state slot (for the fit), so `● draft saved` is never dropped by a full stepper that only fits the whole row. The CrumbBar state slot stays as recorded above.
- **Source:** #1274.

## 2026-11-21 — Dashboard cockpit; Overview is an alias

- **What:** `TuiMode::Dashboard` draws the §02.1 cockpit (`screens/dashboard/`): a Work list (Sessions · PR pipeline · Finished · this run, one selection kept as a key) and the selected row's detail (session: status, model, elapsed, cost, retries, worktree, pipeline stepper, gates, context · cost, output tail; pending PR: attempts, kept errors, the exact `gh pr create` behind the armed bar; open PR: its CI checks). `⏎ ⏎` within 3 s on a pending PR row queues the create (`trigger_manual_pr_retry`); `X` kills through the TypedConfirm; `k` is up. `TuiMode::Overview` is an alias: `ui::draw` rewrites it to Dashboard before drawing, so the panel grid is no longer shown. Shift+P (which acted on the grid selection) is retired in the same PR: its registry binding, the Overview footer hint and the global handler are gone, and the ⌃K `retry PR` entry now opens the Dashboard on the first pending PR row (it writes nothing). The recovery hints (`AUTH_RECOVERY_HINT`, the gh auth line, the restored-PRs log line) name the Dashboard row.
- **Why:** #1280: restored pending PRs were only a log sentence and `P` needed a session that is gone after a restart; checking one agent took 2–4 screen hops.
- **Section:** `§02.1` Dashboard: operations cockpit (`workList`, `sessionDetail`, `prDetail`, `killDialog`).
- **ADR:** Overview becomes an alias for one release (not a second Dashboard view): one place draws the work, and every old route still lands somewhere sensible. The grid code and the other Overview key handlers stay until the cleanup chore removes them with the alias; a key that does nothing is not left bound, so `P` goes now.
- **Differs from the target:** the launcher letters of the old Dashboard (`i m M r a p c t Q S u n R`) still work, because this wave keeps every Dashboard key; `r` is still Run Prompt, not re-run gates. Not built: the Cost, Tokens and Deps sub-views (`c t` open the old screens, `g` is muted), the PR pipeline header's retry-all, Tab focus into the detail, `v` gate output, `D` drop. The pipeline stepper is `ds::stepper::stepper_line` (#1274), so Compact shows the `Step n/N` form. A signed-out gh does not lock PR rows (the design locks them): `gh_auth_ok` turns true only after a gh call works, so a lock would never open; the detail tells you to run `gh auth login`. The old home module is not renamed: `HomeScreen` still holds the project stats Home reads and the launcher letters; the rename goes with the cleanup chore.
- **Rejected:** drawing the Dashboard in Overview while Overview keeps its own keys (the same screen with two key sets; `k` would kill on one and move on the other); a mode rewrite at every `tui_mode = Overview` site (twenty sites in four files owned by other issues); keeping `P` on the Dashboard (a GitHub write on one key, which the armed rule forbids).
- **Judge round (#1435):** Detail opened from the Work list acts on the session it shows: the Dashboard copies its marked session into `PanelView::selected` on every key and draw, so the Overview-era Detail keys (`X` / F10 kill, `f` / F3, `c`) target it; Detail kill is `X` like the list (was `k`). The keys only Overview had stay reachable: `e` CI Error Review runs on the Dashboard (same guard, a failing check), `D` dismisses finished sessions, and the Agent graph is the ⌃K `agent graph` entry. A `Retrying` or `RetryScheduled` row is locked like a stopped one, so ⏎ ⏎ never races a running create. `dispatch::note_key` disarms on every key that is not the Dashboard's own ⏎ / Esc (tab switch, overlay, chord). The launcher's `s Status` is removed (it opened this screen). The alias still runs in `ui::draw` only: the Overview key tests set the mode directly and press keys, and the run loop draws before every key; the cleanup chore moves it with the grid code.
- **Source:** #1280.

## 2026-11-24 — Session screen: one mode, five views

- **What:** `TuiMode::Session { id, view }` replaces `Detail`, `Fullscreen`, `LogViewer`, `GateOutputViewer` and `CallLog`; the old names are `const fn` constructors. The screen draws the Dashboard pane's header (status · model · elapsed · cost · retry, title, pipeline), the `d f l v e` strip (`ds::sub_tabs`), and the old view renderer as the body. Output follows the tail until a scroll up and `End` follows again. The switcher (`w`) filters as you type, ranks by urgency and keeps its selection by id. Fullscreen's own header box is gone (the session header replaces it).
- **Why:** #1288: five modes drew one session with different keys, and Detail's keys acted on the Overview grid position, not the session on screen.
- **Section:** `§02.13` Status: session views (Reimagined: CrumbBar, sub-view strip, header, Output; Switcher; Implementation).
- **ADR:** keep the legacy variants as constructors for one release, not delete them: many `navigate_to` callers in files other issues own construct them, and constructors keep those lines unchanged; only pattern matches had to move. The cleanup chore removes the constructors.
- **Differs from the target:** the header reuses the pane's own functions (`dashboard::detail::session_header`, moved out of `session()`, and `stepper`), so they cannot drift. Not built: the Run summary merge (session summary + completion overlay), call-log rows inside Output (Output still renders `last_message`), per-session `OutputViewState`, the strip's liveness and `n of m` position, `[ ]` previous/next, `p` pause, `y` copy, `r` re-run gates, the Log kind chips and local times. Gates and Events show their existing views (the summary form). Breadcrumb labels keep the old names (`Fullscreen`, `Logs`, `Gate Output`, `Call Log`). Moving off a row past the tail with `j` also follows again, beside `End`.
- **Rejected:** deleting the five variants (every caller would change in one PR across files owned by four issues); one `Scope` for all session views (Detail's `X` kill would land in Output's block, which must have none); `selected: None` on every typed key as in the design sketch (the issue asks to keep the selection by id).
- **Judge round (#1440):** F3 and F10 read the shown session through `App::focused_session_id` (Session mode → its `id`, else the panel selection), so after `w` → another session, or a Log / Gates / hollow-retry entry, they never act on the Dashboard's marked row; the F-bar state follows the same id. Gates shows `[Esc] back to summary` only with a summary open (no `q`). Events' empty state says `Esc` goes back (the strip does not push Detail). The switcher cuts prompts on chars. Detail's `w` and `c` are in the registry.
- **Source:** #1288.

## 2026-11-24 — Milestones run plan: START count, plan levels, `R` → Run queue → launch dialog

- **What:** the Milestones list draws one row per milestone (name · `accent_info` bar · `done/total` · `n ready`) with a legend row; the issue list groups the selected milestone by `work::run_plan` wave (`LEVEL n`, then `HELD`, then `CLOSED`) with a readiness chip and the blocker on the right, under a summary line and a "Run this milestone" card. The preview renders the body with `ds::md_block` under a facts line (chip · level · blocked by · files). `R` returns `ScreenAction::PlanRun` and opens the Run queue inside `QueueConfirmationScreen` (`run_queue::RunQueue`): the summary sentence, `WAVE n` / `NEEDS A DECISION` / `DEFERRED` groups, and a run bar with the worst case. `⏎` opens the shared launch dialog on wave 1. Every milestone fetch fills `issue_cache`.
- **Why:** #1269: `R` launched one session per open issue, in GitHub order, with no plan, no claim check and no cost; the list spent three rows per milestone and showed no status.
- **Section:** `§02.9` Milestones: work a milestone (milestone row, issue row with status chip, Run queue, launch dialog).
- **ADR:** `R` opens a plan screen, then the shared dialog, rather than a confirm dialog: the plan shows waves, held issues and the worst case before the only spend step, and the dialog stays the one place that confirms spend. The plan is `work::run_plan`; this PR adds no planner.
- **Differs from the target:** `⏎` launches wave 1 only, not every wave: `LaunchQueue` refuses issues that depend on each other (#1244), and a later wave needs its blockers merged first, so the run bar says to plan again with `R` once wave 1 merges (the live run loop is its own issue). A blocker that no fetch returned is taken as closed (the fetch lists every open issue of every open milestone; reading it as open would hold every issue whose blocker merged). START counts the label claim only; the Run queue also counts live sessions. This supersedes the #1265 note that `R` on one open issue launches directly: it now opens the plan too. Not built: Space include/defer, `+ −`, `g`, the Why-here detail panel, the compact `‹ v0.33.0 ›` selector, Tab focus Milestones → Issues → Preview (`1 2 J K` stay), the DoR strip, the `! cached` mark on a failed fetch. The unified-PR toggle is kept (the target hides it): wave 1 issues are independent, so one unified session is valid.
- **Rejected:** a second planner on the screen (the issue says use `run_plan`); launching every wave through `LaunchQueue` (it errors on dependent issues and nothing starts); reading the plan's blockers from `issue_cache` (a cached issue may have closed since, and START and the Run queue would differ).
- **Judge round (#1438):** a blocker that no fetch returned is no longer taken as closed: it stays unknown, so `run_plan` holds its issue (`⊘ #n (not fetched)`) and it never reaches START or wave 1. The fetch keeps a per-milestone error (`TuiDataEvent::Milestones` carries `Result<Vec<Issue>, String>` per milestone; `unwrap_or_default` is gone), and a failed milestone shows `issues not loaded (…); r retries`, `? ready`, and `R` toasts instead of opening. START uses the same claims as the Run queue (label + live sessions, fed every frame) and counts wave 1 only; an issue pushed to a later wave for a shared file shows `waits`. A cycle shows `not planned:` with its members; `R` toasts and opens nothing. The `CLOSED` group and chip are gone (the fetch lists open issues only). This replaces the "taken as closed" and "START counts the label claim only" notes above.
- **Judge round 2 (#1438):** the list is `--state open`, so a merged blocker was always "not fetched" and its issue never ran. The fetch task now looks up each blocker the list did not return (`milestone_plan::unfetched_blockers` + `resolve_blockers`, one `get_issue` each, at most 4 at a time and 50 per fetch, off the draw path; past the cap the issues stay held and the activity log says how many) and sends them in `MilestoneFetch::blockers`; they enter `issue_cache`, and a blocker the cache already has as closed is not looked up again. Closed → satisfied, open → held as blocked outside with its milestone, lookup failed → held as `not fetched`.
- **Judge round 3 (#1438):** the fetch no longer reuses closed blockers from `issue_cache` (a reopened blocker stayed closed forever, and the cache is saved): every missing blocker is looked up on every fetch (`milestone_plan::fetch_milestones`, still 4 at a time, 50 per fetch). Fresh lists always win: the plan's known set and the cache take the looked-up blockers first and the milestone lists last. A cross-repository ref (`owner/repo#5`) is never read as this repository's `#5`: the issue is held as blocked by another repo (`IssueReadiness::OtherRepo`).
- **Judge round 4 (#1438):** the local Blocked By parser finds the header and the section end exactly like `dag::parse_blocked_by` (`##` + any whitespace, words split on spaces, tabs or NBSP); only the cross-repository split is its own. The preview's facts line shows a cross-repository blocker as written (`acme/sdk#5 (other repo)`), not as `#5`.
- **Source:** #1269.

## 2026-11-24 — Usage views: Dashboard › Cost and Dashboard › Tokens

- **What:** The Cost and Token screens are Dashboard views (`usage::View`, `o c t`, `Esc` back to Ops) that share the Work list selection. Cost: KPI row (Spent, Rate, To cap, Sessions), Spend by session in Work list order, Budget with "What happens" from `budget_thresholds(&BudgetConfig)`. Tokens: KPI row (Tokens with its in / out / cache split, Cache hit, TurboQuant, Spent), Per-Provider Usage + Tokens by session (Work list order, kept selection marked), and the TurboQuant panel. Where the old numbers went: the Aggregate panel's Input / Output / Cache totals and hit ratio are the Tokens tiles (cache R and W summed); the old Cost screen's running / errored counts and average cost are the Sessions tile's context (`2 running · 1 failed · avg $1.60`, failed = Errored + FailedGates, average over priced sessions); per-session elapsed is the Spend by session `TIME` column from 100 columns. Not kept: the Completed count (the Sessions tile says `n done`, which also counts Killed). `TuiMode::TurboquantDashboard` is removed; `CostDashboard` / `TokenDashboard` are aliases (`App::navigate_to`, `ui::draw`). Every dollar is `ds::money`, `$/kT` became `$/MTok`.
- **Why:** #1289: three screens answered one question, printed `$-0.00` / `$0.0000`, did not name their scope and never said what the cap does.
- **Section:** `§02.14` Usage: cost, tokens and TurboQuant (Reimagined, Screen components: `usage::budget_panel`, `usage::tq_panel`; Implementation).
- **ADR:** two views, not three screens: Cost says how much, Tokens says why, over the same sessions; TurboQuant is a token metric, so it is a tile and a panel in Tokens.
- **Differs from the target:** the view enum is `usage::View`, not `DashboardView::{Ops, Cost, Tokens, Deps}`: `DashboardView` already names the Dashboard's data borrow (#1280), and Deps is not built. The "What happens" words follow today's `App::check_budget` (#1266): at the cap running agents pause and new spawns wait; the design's "all agents killed, maestro exits" is no longer true. Rate is spend ÷ time since `start_time`, not a 30-minute ring buffer (no per-turn ledger exists). Spend by session follows the Work list order so `j k` and the kept selection match Ops; it is not cost-sorted and unpriced rows do not sort first. Not built: Quota windows, Spend less, By model, cumulative chart, `b` / `,` / `r`, the Compact budget strip. The Activity pane under the views is still the shell's (`ui.rs`). The scope line is UTC so every machine and snapshot reads the same. The `c t Q` launcher letters are gone (`c t` are view keys; TurboQuant has no screen), and the Dashboard footer does not list `o c t` because the view strip shows them.
- **Rejected:** keeping `TurboquantDashboard` as an alias (its only job was a screen that no longer exists; the ⌃K entry is the route); cost-sorted rows (the kept selection would jump between rows when switching views); one TurboQuant total (it added measured and estimated savings).
- **Judge round (#1439):** the Usage views list no PR rows, so their keys never act on one: entering Cost or Tokens moves a PR selection to the first session (or to nothing), `j k` there step over session rows only, so `⏎` there never arms a PR write without its bar on screen. The Dashboard opens on Ops when you go to it (tab `2`, ⌃K, any `navigate_to`), and returns to the last view when you come back (`Esc` from a screen opened there). The TurboQuant tile uses the panel's word (`would save` while off). The dead Cost / Token footer hints and Tab-cycle entries are gone.
- **Source:** #1289.

## 2026-11-24 — Teams overview, preset card, Compose in four steps with an armed write

- **What:** the Team Wizard Home is the Teams overview: every preset grouped `BUILT-IN · USER · PROJECT` with its shape and readiness (`✓ ready`, `✗ no triager`, `! minimax down`, `○ unchecked`), the selected preset's `preset_card` beside the list, and a TIERS line with the precedence. `↑↓ j k` select; `c` / `l` / `m` still start Compose / Launch / Manage. Compose moves to `WizardFrame::draw_stepped` with four steps (Start from · Shape · Roles · Review & save) and a Draft checklist; Saved / Failed are states of the write bar (`ComposePayload::save`, an `ArmedEnter`). Review & save shows the name (canonical `Input`, error or `! replaces …` on its border), the tier radio, `Will write <path>` with every TOML line, and the armed bar: ⏎ arms, ⏎ within 3 s writes exactly that text, Esc or an edit disarms, a failed write re-arms on ⏎. The name field reports `InputMode::Insert`. `ArmedBar::to(place)` names where a write lands (`Write to disk`, `written to disk`); the default stays GitHub. The overview keys and ⏎ are a `TeamWizard` registry block; Launch and Manage give the shell footer only `Enter` / `Esc`, their step hints stay in `WizardFrame::draw`'s footer. `Primitive::dispatched_roles()` is new in core; Roles lists the dispatched roles plus any `required_roles()` the preflight checks, and is skipped when that list is empty.
- **Why:** #1286: the entry was a centred c / l / m menu with no list of presets; Save wrote on the first ⏎ without showing the file (§02.16 findings 1, 4, 5); Roles listed roles the shape never runs.
- **Section:** `§02.16` Teams: entry, Compose, Manage ("Reimagined", Preset card, Implementation, Verification).
- **ADR (cost on the card):** the card shows `prompt tokens only ≈ $x/issue` (the `cost.rs` formula, `+ $?` for an unpriced agent) and no worst-case bound: the per-session cap is not plumbed into the wizard, and the formula is labelled as what it is until run history exists. Rejected: dropping the number (the only cost signal while choosing agents) and showing it as a run estimate.
- **Differs from the target:** `required_roles()` still drives validation, preflight and cost, so built-in presets that bind the wrong role keep passing validation (finding 1 is shown on the overview, not fixed); delegating it to `dispatched_roles()` would break `default-researcher`, `default-docs` and `issue-sanitizer` and needs its own issue. Not built: the Start panel and recent team runs on the overview, ⏎ to launch the selected preset, `x` extend, `/` filter, `r` reload, the Shape explanation panel, the Roles bindings table (`←→` in place; `Space` still binds), the live card in the Compose checklist column, real health checks (the cache is still seeded), Manage's typed delete and dependents check, and keeping `extends` on edit. The card is full height (no "What <shape> does" panel under it yet). The path on the Will write title is the absolute path.
- **Rejected:** keeping `SaveSuccess` / `SaveFailed` as steps (the design makes them bar states); writing through `Loader::write_*` (its `HashMap` binding order is random, so the file could differ from what was shown); a second name check (the wizard's `validate_save_name` is stricter than the loader's and runs again right before the write).
- **Judge round (#1437):** the only health producer seeds every agent `available` with `seeded (real health check pending)`, so a seeded entry is marked `AgentHealth::checked = false` (`SEEDED_HEALTH_MESSAGE`; a test pins it to the literal in `screen_dispatch.rs`). The card shows `? not checked`, readiness `○ health not checked`, and Roles heads its list `Agents · health not checked`; `● ok` / `✓ ready` / `! down` appear only for a real result. The overwrite warning checks the file the write targets (`compose_target_exists`, the previewed path on disk), not the merged preset list, so it also works after a failed load and names the user file when a project preset of the same name wins the list. The estimate prices `dispatched_roles()` with the `cost.rs` coefficients and flags `+ $?` only for those roles. Tests get no preset dirs by default. The TeamWizard registry block declares every footer key with one label each (`l`: `launch (home) · agent → (Roles)`); Tab and Esc stay Global, because a screen block may not shadow them.
- **Judge round 2 (#1437):** arming records the target file's state (`armed_target`: absent, or modified time + length). The second ⏎ creates a new file with `create_new`, and replaces a file only if it is unchanged; otherwise the bar shows `FAILED` with `<file> appeared / changed / was removed since you armed`, and the next ⏎ arms again against the new state. Launch's plan uses `preset_card::prompt_estimate` × issues, so the card and the plan show one estimate (an unbound role is no longer priced at the claude rate).
- **Source:** #1286.

## 2026-11-24 — Gate logs and failure digest: Gates view and CI log

- **What:** command gates keep stdout + stderr, secret-masked (`redact_secrets`), the last 64 KiB on failing results (`truncate_log`), with `command` and `duration_ms`; the full masked text goes to `.maestro/logs/gates/<worktree>/<gate>.log` (`log_path`). The four fields are `#[serde(default)]` on `GateResultEntry`, so old state files load. Completion and gate retry store every gate, not only failures. `gates::digest::digest` groups cargo test and rustc / clippy failures by file. The `v Gates` view draws a `GATES` rail (result, command, duration), then per failing gate its digest (`widgets/failure_list.rs`, first failure open), `OUTPUT TAIL` (last 20 lines) and the log path. The CI error review popup draws the same digest above its log, which is now masked and sanitized.
- **Why:** #1291: gates kept 200 bytes of stderr and dropped stdout, so the gate page could not name a failing test.
- **Section:** `§02.23` Diagnostics (Gate storage, Failure digest, Gates rail and Output panel).
- **ADR:** 64 KiB tail in state, full log on disk: the state file stays bounded per gate, the digest needs only the tail, and the disk log keeps everything for `less`.
- **Differs from the target:** no keys yet: `m` grouped ↔ raw, `⏎` open / close, `↑↓` between failures, `Tab` rail ↔ output, `g` go to file and `←→` gate need `input_handler.rs`, owned by another issue this wave; the view still scrolls with `j k`, and the raw text is the `OUTPUT TAIL` under the digest. The rail is rows, not a side column, and lists no RUN / RUNS / NEXT. The log file is keyed by the worktree name (the runner gets no session id). No generic `path:line:col` parser. ANSI is not stripped (finding 8 is its own fix); gate output has no colour when piped. The in-content hint line stays.
- **Rejected:** full output in state (64 KiB per gate per run is the cap the open question asks about); logs inside the worktree (the success path commits the worktree, a log would ship in the PR); a second sanitizer.
- **Source:** #1291.

## 2026-11-24 — Teams Launch in three steps with run_plan waves and the exact worst case

- **What:** Launch has three steps (Team · Input · Plan & launch) on `WizardFrame::draw_stepped` with a Preflight checklist; the dialog, run and result are `LaunchPhase`s. Team lists the presets in overview order with readiness and draws `preset_card` beside the list from 100 columns. Input lists four kinds with one line each (Idea inbox `⊘`, not choosable) and a Find issue field on the canonical `Input` (the digit buffer is gone, and `launch.rs` left `HAND_ROLLED_INPUT_ALLOWLIST`). Plan shows the stage line (`one session per issue on <agent> (implementer only)`, picked like `Scheduler::agent_for_issue`), `run_plan`'s waves as lanes with the per-session cap, auto-added blockers marked, NOT INCLUDED with each hold's reason, and the cost line. Plan `Enter` opens the dialog (WHAT, TEAM, WHERE, the same cost line); `Enter` there dispatches exactly the waves' issues. `r` on a failed launch returns to the plan.
- **Why:** #1290: eight one-item steps, a digits-only buffer and `≈ $0.0000 (rough estimate, ±50%)` right before money is spent (§02.17 findings 1, 2, 5, 7).
- **Section:** `§02.17` Teams: Launch (Reimagined, Screen components: Run plan lanes + launch bar, Cost line; Implementation).
- **ADR (wave gating):** wave n+1 starts when wave n has finished, not when it has spawned: the runner already gates on terminal states (#1246), the copy says so, and it matches the run loop decision. Rejected: gating on spawn (the plan's order would not hold at run time).
- **Differs from the target:** the dialog is drawn in the wizard body, not the shared `widgets/launch_dialog` (team sessions take no instructions or mode, and that widget is owned elsewhere); it has no `w wave 1 only`. The estimate always reads `not available` (no per-team run history exists). Find issue matches by number only (`issue_metas` has no titles), shows no milestone, status or claim, and a typed number that is not in the cache is still accepted; with no data it is held by `run_plan` (`? no issue data yet`). `run_plan` gets no claims and no file lists here, so it neither holds claimed issues nor splits file overlaps. The preflight no longer fails the whole run for an issue blocked outside: `run_plan` holds that issue and the rest launch (`PreflightBlock::OpenExternalDep` is removed). Not built: team cards with purpose and cost history, `/` filter, the milestone readiness list (WILL RUN / NOT INCLUDED with Space / `a` / `[ ]`), Space defer and `+ −` on Plan, the result list per issue, `⏎` to Dashboard, the launch ledger, the one-line ready strip below Wide (the frame's ready strip is used).
- **Rejected:** a second planner (the Scheduler's levels); dispatching the picked issues and letting the Scheduler re-expand (the run could differ from the plan); keeping `estimated_cost_usd` beside the bound (it understates a run by two to three orders of magnitude).
- **Judge round (#1442):** the wizard's issue data now carries blockers: the Issues fetch maps each issue with `milestone_plan::meta` (the Milestones reader of `## Blocked By`, cross-repository refs included), so `run_plan` sees real edges. A blocker the fetch did not return stays unknown and its issue is held (`⊘ blocked by #n (no issue data, state unknown)`; never called open). The Issues list is open issues only, so an issue whose blocker already closed is held too until a lookup of missed blockers exists (Milestones does one in its own fetch; the wizard's fetch path is not this issue's file). A picked issue the cache has as closed is listed `✓ already closed` and never planned. The dialog goes through the shared dialog's pre-spawn gate: a projected `Block` locks it (`⊘ over the cap … raise [budget] total_usd`); when the worst case is over the budget left, the dialog is locked the same way (superseded by #1448; it used to arm, `Enter` twice within 3 s). New issue data rebuilds a plan on screen and sends an open dialog back to the plan, so what dispatches is what was shown.
- **Source:** #1290.

## 2026-11-24 — Run loop: one screen for the queue, continuous pause and hollow run

- **What:** `QueueExecution` and `ContinuousPause` draw `screens/run_loop/` instead of the two overlays (deleted from `ui.rs`). Run order rows with a live state, one `widgets::decision_card` when the loop waits, a Run bar with spend against the approved worst case. `h` holds the queue (`QueueExecutor::set_held`: nothing new starts, the running session finishes; `h` again resumes and starts the next item). `S` opens "Stop the run?", a `TypedConfirm`: drain (type `stop`, default) or kill (`↓`, type the running count; kills as `X` does). Both call `QueueExecutor::stop`. The hollow dialog is the decision card: the four checks, attempts, Skip (default, `$0.00`) and Retry (priced). Only Skip sets `hollow_dismissed`; `Esc` decides later (`ScreenState::hollow_later`).
- **Why:** #1287: §02.22 findings 3, 4, 8 and 9: no way to stop a queue, single-key paid retries with no price, `Esc` dropping the hollow decision for good, an overlay hiding the sessions you pay for.
- **Section:** `§02.22` Run loop (Reimagined; Screen components: Live run row, Decision card, Run bar, Hollow evidence; Poka-yoke; Keymap).
- **ADR:** keep the one-at-a-time executor; the scheduler with `next_ready()` and `max_parallel` is the executor issue. This issue is presentation and controls, and a hold / stop on one running item is the same contract the scheduler will keep.
- **Differs from the target:** the queue runs one item at a time, so there are no waves and "running" is 0 or 1. The card's choices are Skip and Retry; the old `a` Abort became `S` stop. `r s a` on a card only toast "pick with ↑↓, ⏎ confirms". A continuous pause has no "later": `Esc` does nothing there (leaving would strand the paused loop with no prompt), and "Stop continuous mode" needs a `continuous` stop that does not exist yet. A finished or stopped queue still opens the completion summary (no Run finished card). Retry on the hollow dialog still marks the source session handled: `Completed` has no valid transition, so without it the dialog reopens for the source on the next tick (#890). `hollow_later` is in memory, like `hollow_dismissed`; there is no Needs-you row to reopen it yet. Not built: row selection and row keys, `Tab`, the detail panel, the docked Dashboard header and toast, the unattended-spend line.
- **Rejected:** one `TypedConfirm` token for both stop options (the kill would need no extra step); keeping `Esc` = dismiss on the hollow dialog (finding 8); a new `TuiMode` for the run loop (the two modes already route every caller and test).
- **Judge round (#1443):** each mode reads its own run: `ContinuousPause` draws and decides from `continuous_mode` only, every other run loop mode from the queue executor only (a finished queue stays in the app after its run, so a continuous pause used to draw it and route its keys). A pick belongs to one card (`RunLoopState::choice` is `(issue, option)`), so any other card opens on Skip; `S` stop, `Esc` later and a new queue drop the pick. Stop › Kill while the running item has no session yet says `Kill the 1 starting: it never runs`, and `add_session` drops that session when it arrives (`drop_killed_queue_session`): the item fails and the stopped run finishes. A held or stopped queue starts no auto-retry of its running item (`RetryPolicy` is skipped for it in `check_completions`); the errored item settles and the card asks. `j k` are declared in the registry blocks. Still open: `Esc` "decide later" on the hollow dialog has no way back to the decision inside one run (no Needs-you row); the Stop dialog's `kept` row also shows under Kill, and a killed session's worktree is torn down like `X`.
- **Source:** #1287.

## 2026-11-24 — Agent graph as the Files lens of Dashboard Deps

- **What:** the radial `TuiMode::AgentGraph` view is gone (its layout, renderer, label placement, animation, empty state and their tests); the ⌃K `agent graph` entry now opens Deps › files (`agent graph (Deps › files)`). Dashboard has a fourth view, Deps (`g`), with two lenses: `issues` (the existing dependency tree, `dep_graph::draw_dep_graph`) and `files` (`agent_graph::ladder`). `g` on Deps switches the lens; the strip shows `lens issues · files g switch` and `N live · M files edited · K contested`. `TuiMode::AgentGraph` is an alias that opens Deps › files, still gated by `views.agent_graph_enabled` (off: the files chip reads `⊘ off in [views]` and `g` stays on issues). A new conflict raises a sticky toast; on the tab screens its `⌃P` pauses the agent without the claim and `⌃O` shows the file (see the judge rounds below).
- **Why:** #1292: the radial picture keyed files by raw worktree paths (two agents on one file never met), counted reads as touches, used 14 hard-coded colours, and its only entry (`g` on Overview) went away when Overview merged into the Dashboard.
- **Section:** `§02.20` Agent graph ("Where it lives — decision", "Reimagined", Ladder, Conflict toast, Poka-yoke).
- **ADR:** second lens of Deps, not a separate view: one place answers "how does the work relate", `g` keeps its muscle memory, and no fifth view letter is added.
- **Differs from the target:** not built: `m` (read edges and the READ ONLY rows; the column shows `+ n read only`), the team card and team headers, File events, `,` on a file, `p` / `X` from a file row, the "who edited after and when" and policy lines of the file card, and the `EmptyState::idle` variant (the empty lens is one line). Read paths are made repo-relative with `Session::worktree_path`, which is only set on some sessions; edits always come from the claims, which are repo-relative. The issues lens is the old Dependency Graph panel as is. Agent rows are spread over the file column height, without a team grouping.
- **Rejected:** keeping the radial view next to the lens (two graphs to explain); a fifth Dashboard letter; one picture of issues and files (planned blocked-by and live edits are different nodes and times); making `p` on the toast global without checking the visible toast (a hidden or queued toast must never act).
- **Source:** #1292.
- **Judge round (#1444):** the toast keys are `⌃P` / `⌃O` (not `p` / `⏎`, which screens already use) and act only on a tab screen with no modal and no text field, so the budget pre-spawn modal, confirms and dialogs keep their keys. One toast per (file, agent): `FileClaimManager::claim` returns Conflict on every later edit, which used to queue a new sticky error each time and push unseen errors out of the queue. `ManagedSession::pause` now returns `Err` when SIGSTOP fails, and the toast says why instead of recording Paused. The Overview `g Graph` hint is gone.
- **Judge round 2 (#1444):** `⌃P` is Interaction's pushup, and the toast is drawn on every screen, so the toast text names no key: `⌃P` / `⌃O` are scoped to the seven tab screens (registry) and shown first in their footer only while they act (`conflict_toast::footer`). The Help two-action check covers Interaction and the Session screen and reads `Ctrl+P` and `⌃P` as one key.

## 2026-11-24 — Guards say what they guard: bypass always asks, the budget gate states the money, Code health in the palette

- **What:** `⌃B` opens the typed-CONFIRM warning every time it turns bypass on (off stays one key); the warning lists `What it turns off` (Claude's permission prompts, `bypassPermissions`; the review step), `What stays` (running sessions keep their mode, queued ones will get bypass, `maestro.toml` is not written, workspace trust) and `Turns off when`. The budget gate names the session, shows a `BLOCK` / `WARN` chip, SPEND rows (spent of cap with money left, next turn, after, worst case = spent + one per-session cap) and the Usage cap line word for word; keys are `S` spawn (Warn only, locked on Block), `b` Settings › Budget (`Esc` comes back to the gate), `n` drop. ⌃K `code health` opens `TuiMode::Sanitize` (shown as Code health) and runs the local scan in the background. Release notes takes its changelog as input and re-wraps on resize.
- **Why:** #1276, §02.24 audit rows 1, 3, 6, 8, 10: the warning hid half of what it turns on and was a one-time hint; `y` / `s` / case twins spawned; Code health was unreachable; the notes kept the first width.
- **Section:** `§02.24 Guards, release notes and small modals` (Reimagined: Bypass warning, Budget gate, Code health; Keymap rows `⌃B`, Budget gate `S` / `b`).
- **ADR:** always warn on a TUI bypass, not honour the acknowledged flag: the flag turned a control into a one-time hint, and the cost of one more CONFIRM is low next to permission prompts turned off by reflex. `bypass_warning_acknowledged` stays for its existing readers but no longer skips the warning.
- **Differs from the target:** the gate still opens over the screen during promotion (no `‖ waiting on budget` queue row or toast) and `Esc` does nothing, because a dismissed gate would strand the promoted session; `d` drop with `⌃Z` undo is not built (`n` drops, as before). The dialog does not name queued sessions by number (it counts them). Code health has no `A` AI pass, no filter, no selection and no `File on GitHub` armed bar (proposed in the target); it scans `.` like `maestro sanitize`. Release notes has no version rail, `[ ]` stepping or Migration-first order. Next steps (AdaptFollowUp) is unchanged. The Warn frame is the Overlay colour (`accent_info`), not `accent_warning`.
- **Rejected:** `Esc` = keep queued (strands the session in a pool slot); a synchronous scan in the palette handler (freezes the UI); scanning in the key test (slow, reads the repo).
- **Source:** #1276.
- **Judge round (#1449):** `b` remembers the parked session (`App::budget_gate_return`). After every key (`input_handler::handle_key` → `App::restore_budget_gate`), once Settings is left by any route (`Esc`, a ⌃K jump, a tab key) the gate opens again over the current screen while the session is still parked (Queued in a pool slot), so it is never stranded with nothing to answer it. It never opens while a text field, the palette or a typed confirm has the keys (`is_text_input_mode`), nor over the bypass warning, the kill confirm or Confirm Exit (its ⌃Q hold included); a session that started or left the pool is forgotten. A key test drives `n` (drops only the shown session).
- **Judge round 2 (#1449):** `b` leaves the gate on the back stack (so `Esc` in Settings returns to it), and a later back step could reopen the gate for a session that had already started, where `S` spawned it again. Now every gate entry whose session is no longer parked (Queued in its pool slot) is dropped from the back stack after each key and when the gate is answered, and the gate answers only a parked session: otherwise it closes with a toast and spawns nothing. `ManagedSession::spawn` in core is not changed (other callers spawn from other states); the gate's spawn is its only path here. Nits: below 80x24 `b` is not offered and does nothing (Settings would be hidden by the SizeGuard); the gate shows an `OK` chip and `now fits the budget` once the decision is Allow (e.g. after `b` raised the cap); the bypass warning's `Turns off when` names Settings; the Code health keymap title is `Code health`.

## 2026-11-24 — Issue wizard in five steps with a lint-gated armed create

- **What:** the issue wizard draws `WizardFrame::draw_stepped`: `Basics · Details · Blocked by · AI review · Preview` (Context and TypeSelect removed; `Creating`, `Complete`, `Failed` are states on Preview), the issue type in the stepper's state slot, the `Draft` checklist (Wide column, strip below) fed by `validation_errors()`, errors on the touched fields' borders, `*` on required labels, and Expected Behavior now required. Preview renders the body with `ds::md_block` above an `ArmedBar`: blocked while `validation_errors()` has an error or `lint::placeholders` finds a `[TODO:` (⏎ goes to the first problem), else ⏎ arms and ⏎ within 3 s creates. The Blocked-by picker gets a `/` filter (number, title, labels) with the selection pinned as `Selected n` chips. AI improve is decided per section (`a` accept, `d` keep mine, ⏎ merges the accepted ones; `↑↓` scroll inside the focused section, and a cut says `↓ n more rows`).
- **Why:** #1282: §02.2 findings 1, 2, 3, 4, 5 and 6: placeholders one ⏎ from GitHub, all-or-nothing AI accept, a flat unfiltered blocker list, one footer error, Expected Behavior documented as required but never checked, ten "steps" of which three are states.
- **Section:** `§02.2` Create issue (Reimagined; Screen components: Type control, Blocked-by picker, Create gate; Poka-yoke; Keymap; Implementation).
- **ADR (lint vs strip):** block create while any `[TODO:` is left and say so on the gate, with ⏎ jumping to the first one. Stripping would hide the missing fact and still ship a thin issue; the improve prompt now asks the model to keep the user's text when a fact is unknown, but the lint stays the control.
- **Differs from the target:** the Type row sits between Title and Overview (Tab order Title → Type → Overview), not above Title, so ⇧Tab from Title still wraps to Overview as every other text surface expects. Failed has no `r`: Esc goes back to the gate (a retry is ⏎ ⏎ too). Esc on Basics with a typed draft asks first (a second Esc within 2 s closes, any other key keeps the draft); with no autosave the draft is still dropped on that second Esc. Not built: draft autosave and the `draft saved` state, `n` next placeholder and `l` toggle `maestro:ready` on Preview, `o` open the created issue, `e` edit a section, Esc on the AI diff keeping the proposal (it still discards it), the critique markdown renderer and the verdict chip, the Wide context panel per step, the Title byte counter, `⌥⏎` newline, match highlight in the picker.
- **Rejected:** stripping placeholders on create (hides missing facts); keeping `accept_improve` as a whole-payload replace next to the per-section merge (two ways to accept); a second Blocked By parser for the picker (the filter only matches text, the written `## Blocked By` stays `render_body_markdown`'s).
- **Judge round (#1450):** Help had two lists (the screen's `keybindings()` and the registry block) with different text for `Enter`, `Space`, `a`, `d`; the registry is now the one source and `keybindings()` lists only `Shift+Enter`. Every shown key is declared, one meaning each: `r` re-runs the failed or shown AI call (paid), revise moved to `e`, `R` is gone (`r` retries the review), `s` skips to Preview. The gate also runs `validation_errors()`, so an accepted AI section that empties a required field blocks create. Gate, checklist and section rows count placeholders the same way (`lint::total`, occurrences). The picked blockers round-trip through `render_body_markdown` and `dag::parse_blocked_by`.
- **Judge round 2 (#1450):** `r` after a failed review clears the error (`retry_ai_review`) so the step-entry hook queues exactly one `LaunchAiReview`; it used to set the spinner with no call sent. The lint skips the bug-only fields of a Feature (`FieldId::is_written_for`), since `render_body_markdown` never writes them. While an AI call runs the footer shows only `e`, `s`, `Esc`. Still open (old code, not this PR): the critique call starts on entering AI review, not on a key.
- **Source:** #1282.

## 2026-11-24 — Create milestone in four phases with stranded issues blocked and an armed create

- **What:** the milestone wizard draws `WizardFrame::draw_stepped` with four phases (`MilestoneWizardStep::phase()`: Goals · References · Plan · Create) and the writes ledger in the state slot; `MilestoneWizardStep` keeps its nine variants. On Plan, `stranded()` lists selected issues whose blocker is deselected (or out of range); they draw `[!]` with the blocker's title, the reason sits on the panel border, and `⏎` stays on Plan and focuses the first one. A loop of selected blockers blocks too. Create is an `ArmedEnter` write drawn by `ArmedBar` (`creates 1 milestone + N issues`): `⏎` arms, `⏎` within 3 s writes, any other key disarms. `materialize_plan_with_client` returns `MilestoneCreationResult::Partial` when an issue create fails after the milestone exists, with the numbers written and the titles not written; Failed shows both.
- **Why:** #1284: §02.3 findings 1 (one-key bulk write), 2 (deselecting drops dependents silently), 4 (a partial failure loses the created numbers) and 6 (`Step 1/9`).
- **Section:** `§02.3` Create milestone (wizard): Reimagined (Stepper, Proposed issues, Create gate, Result), Implementation (Steps, Review, Create, Progress and partial failure).
- **ADR (stranded fork):** block and show, never auto-include. Auto-including a deselected blocker would change the plan behind the operator's back; blocking keeps the plan what they chose, names the missing blocker, and the existing `a` / `x` fix it.
- **Differs from the target:** Goals and Non-goals are still two screens (both in the Goals phase). No `c` / `b` stranded fixes (the hint says `a` / `x`), no `e` / `t` title edits, no `R` re-plan, no Draft checklist or execution contract panel, no per-item progress events (`Creating issue 0/N…` stays), and `r` re-runs the whole plan (title matching in `create_issue` reuses issues that exist) instead of only the remaining items. The Creation order is `level_buckets`, not `work::run_plan`: the proposed issues have no numbers yet, and `level_buckets` is the exact order `materialize_plan_with_client` writes in. The armed state is reset when the write returns (Complete / Failed are wizard steps), not `finish`ed. The planning-failure `r` path (finding 5) is unchanged.
- **Rejected:** auto-including blockers (above); keeping `Err(String)` for a partial create (the numbers would be lost again); a second planner for the Creation order.
- **Reachability fix:** `tick_wizard_step_hooks` returned early unless the mode was the issue wizard, so its milestone block never ran: the wizard never queued `LaunchAiPlanning` or `CreateMilestoneWithIssues`. The milestone block is now `tick_milestone_wizard_hooks`, called first. Since this makes spend and writes reachable, the planner runs only on an explicit `⏎` on AI structuring (entering the step spends nothing), and one armed confirm queues one create.
- **Source:** #1284.
- **Judge round (#1451):** a write in flight takes no keys (`Materializing` swallows Esc and ⏎ and says `writing… wait`), so a second create can never start beside the first. A partial create stores what it wrote on the plan (`AiGeneratedPlan::written`: the milestone number and plan index → issue number); the retry reuses those by number, never by title, and creates only the rest. Create then says so: the ledger reads `k of N issues exist`, and the bar reads `creates N−k issues · reuses milestone #M and k issues`. `Partial` carries `milestone_existed` and `existed`, so Failed says created versus already there. j k a x r and ⏎ are a `MilestoneWizard` registry block, and the screen is in the Help two-action check. After a planning failure, Esc goes back to AI structuring (no spend), and `r` or ⏎ there runs the planner again.

## 2026-11-24 — Adapt as a predictable run

- **What:** Adapt's Configure step is Project · Stop after · Model. `StopAfter { Scan, Analysis, Plan, Full }` replaces the three toggles and sets the same `scan_only` / `no_issues` / `dry_run`; Plan · dry run is the default. A "This run will" panel beside the form lists what the chosen option reads, sends to Claude, writes, creates and costs, and changes with the radio. A non-dry run stops at a new `AdaptStep::Review` (plan tree, Will write list, `ArmedBar`); only ⏎ ⏎ within 3 s queues the scaffold. The PRD is written in the Scaffold arm, not at Consolidate, so a dry run writes nothing but the resume cache, which is removed at Complete. The cache lives under the project's `.maestro/`. Esc while writing cancels a token the materializer checks between items.
- **Why:** #1281: §02.11 findings 3 (one key creates N issues you never read), 4 (Esc hid writes instead of stopping them), 5 (a dry run wrote `docs/PRD.md`), 6 (three toggles for one decision) and 1 (a CWD cache from tests).
- **Section:** `§02.11` Adapt project (Reimagined 4, 5, 9, 10; Screen components StopAfterPicker, RunPlan; Implementation: Stop after, Review pause, Cache, Progress and cancel).
- **ADR (default Stop after):** Plan · dry run, not Full. A first run should show what it would write before it can write; Full is one radio step away and still pauses at Review. Rejected: Full by default (the most dangerous option on one key).
- **Differs from the target:** not the shared wizard frame yet (no CrumbBar, stepper, writes ledger chip or Preflight checklist; the Review title says `○ nothing written yet`). No `CacheKey` / `⊘ CANNOT RESUME` card, no outcome classifier, no phase timings, no model picker, no `e` path editing, no per-issue include/exclude or `d` at Review. Cancel reaches the materializer, not `run_claude_print`: Esc in the read-only phases still pops and drops their result (no write happens there). The Review "Will write" lines are the run plan's, not a per-item manifest with reuse counts.
- **Rejected:** a second set of flags in `AdaptConfig` (the CLI and the `complete_*` chain stay as they are); `Arc<AtomicBool>` for cancel (the core already exports `CancellationToken`).
- **Source:** #1281.
- **Judge round (#1452):** Configure fits 80×24: Compact is measured on the frame (the content area is always under 24 rows), the form takes its own height with one line per option, and the plan is one wrapped line per heading (snapshot `adapt_configure_80x24`). A failed create no longer drops the partial list: `RepoMaterializer` returns `PartialMaterialize { written, source }` inside the error, and the Failed screen lists the files, milestones and issues written before it; the Review copy now says "a failed create stops the run; the result lists what was created". The cache is loaded from the chosen Project and reloaded on every Project edit, so a cache from `.` never resumes for another folder. Retry and every new run get a fresh cancel token (an old Esc no longer stops a retry), and dropping the screen mid-write cancels it. `x x` is offered and accepted only on Stop after; Space no longer types into Project or Model. The screen tests go through `handle_key` + `ui::draw`, including Review ⏎ ⏎ → `RunAdaptScaffold`. An Adapt write in flight (Scaffolding / Materializing) is live work: ⌃Q / ⌃C open Confirm Exit with "An Adapt run is still writing. Exit anyway?" (`input_handler::adapt_write_live`). Still open: the outcome classifier (created / nothing to do / looks wrong / failed) is a follow-up.

## 2026-11-26 — Teams Launch never starts a run above the budget left

- **What:** the Teams Launch dialog is locked when the worst case (`Cost::of`: sessions × per-session cap) is over the budget left, the same as on the pre-spawn gate's projected `Block`. `launch_block_reason` names both locks and the way out (`⊘ worst case $15.00 is over the $8.00 left · pick fewer issues or raise [budget] total_usd in Settings`); no `Enter` (single, double, held) launches, the footer shows only `Esc back to plan`. The dialog's `ArmedEnter` is gone. The Plan's cost warning now reads `launch is locked until it fits` instead of `the total cap can stop this run`.
- **Why:** #1448: owner rule "never launch above the budget left"; two Enters within 3 s started a run the cap would stop.
- **Section:** `§02.17` Teams, "Launch dialog" and "Cost line".
- **ADR (lock vs armed confirm):** lock. An armed confirm still spends above the budget left on a fast double key; a lock with the reason and the way out keeps the rule with no new state. Rejected: keeping the arm with a longer window (still a launch above the budget left).
- **Differs from the target:** the target's over-budget dialog arms; here it is locked. "wave 1 only" is not offered as a way out (out of scope for #1448), so the dialog does not name it.
- **Source:** #1448.

## 2026-11-26 — Issue wizard AI review starts only on `r`

- **What:** entering the AI review step sends no call. The step shows an idle state (what the review checks, `a paid AI call (claude --print)`, `r runs the review`) and `r` queues exactly one `LaunchAiReview`; `r` after a failure re-runs it the same way. `s` skip, `e` revise and ⏎ next work with no call. The idle footer drops `i improve`, which does nothing before a critique.
- **Why:** #1454: owner rule "no unasked spend". The step-entry hook queued the paid critique as soon as the step was entered (left open by #1450).
- **Section:** `§02.2` Create issue (Screen components: AI review states; Keymap `r`; Metrics "Meanings of `r` on AI review: 1").
- **ADR (which key):** `r` = "run the paid AI call", for the first run and for a retry, so `r` keeps one meaning. A new letter would give two keys for one action. Rejected: start on ⏎ (⏎ is "next" on every step), auto-start with a confirm (still a call nobody asked for).
- **Differs from the target:** the target's review states have no idle state (loading starts on entry); this adds one. `s` skip stays (the target removes it).
- **Source:** #1454.

## 2026-11-26 — Kill and Stop dialogs say the worktree is deleted

- **What:** the Dashboard kill dialog (`X`) and the run loop "Stop the run?" dialog no longer list the worktree as kept. Kill reads `gone   the worktree and branch maestro/<slug>` and `lost   N uncommitted files, the turn in progress` (the count is `git status --porcelain --untracked-files=all` in the session's worktree, counted once when the dialog opens, never per frame; `uncommitted files (count unknown)` when git cannot tell, so it never reads as nothing lost). `kept` is the transcript. Stop › Kill shows the same rows (`App::kill_teardown_rows`); Stop › Drain shows `gone   its worktree, once it completes`, and `kept` lists opened PRs, labels written and failed runs' worktrees.
- **Why:** #1456. `pool.finalize` tears a Killed (or Completed) session down on the next tick: `git worktree remove --force` and a force delete of the local branch. Only FailedGates and Errored keep their worktree. The old text promised the opposite on a destructive action.
- **Section:** `§02.1` Dashboard kill dialog (`dashboard.killDialog`) and `§02.22` Run loop ("Stop the run?", "kept either way"). The label/row form follows the `§02.21` End chat dialog, which already says `deleted … worktree / local branch`.
- **ADR (change the text, not the teardown):** the dialog states what the code does. Keeping the worktree on Kill is a behaviour change out of scope here (the issue says so); a dialog that tells the truth is the fix that cannot lose work by surprise.
- **Differs from the target:** the target's kill dialog says `kept   <worktree> · <branch>` and `transcript and the N edited files`; that is not what happens, so the code differs. The label is `gone`, not `deleted`: `ds::confirm` labels are 7 columns wide. Not built: the count of commits not pushed (the branch row says the branch goes).
- **Rejected:** keeping the worktree on Kill (out of scope); a second "kill" teardown path for the dialog to describe (the dialog reads the one `finalize` path).
- **Source:** #1456.
- **Judge round (#1468):** the `gone` and uncommitted rows show only when the session's worktree is the path teardown removes (`.maestro/worktrees/<session_slug>`); a session in `.` (an interaction whose worktree failed, so the main checkout) shows only `lost   the turn in progress`. `X` on a session with no `Killed` transition (Errored, GatesRunning, NeedsPr) opens no dialog and shows a toast `… Kill cannot stop it, nothing changes`; Stop › Kill on one says `skips  it is <status>: Kill leaves it as it is`. The Stop rows are checked at 80x24.

## 2026-11-26 — Kill keeps a branch with unpushed commits

- **What:** session teardown (`pool.finalize` → `GitWorktreeManager::remove` → `wipe_worktree_keeping_unpushed`) still removes the worktree, but deletes the local branch `maestro/<slug>` only when `unique_commit_count` is `Some(0)`: no commit on it that another local branch, remote-tracking branch or tag lacks (`git rev-list --count refs/heads/<b> --not --exclude=<b> --branches --remotes --tags`, local refs only). The Kill dialog and Stop › Kill read the same count once, when the dialog opens. `0` reads `gone   the worktree and branch maestro/<slug>` as before; `N` reads `gone   the worktree` and `kept   branch maestro/<slug>, N unpushed commit(s)`; unknown (git cannot count) reads `kept   branch maestro/<slug> if it has unpushed commits`, because teardown keeps a branch it cannot count.
- **Why:** #1469, owner rule "no lost work". #1468 made the dialog say the branch goes; the commits on it were still lost.
- **Section:** `§02.1` Dashboard kill dialog (`dashboard.killDialog`) and `§02.22` Run loop ("Stop the run?"). The target's kill dialog already has a `kept … branch` row.
- **ADR (where the guard lives):** a keep-unpushed variant of the guarded `wipe_worktree`, used only by the session pool teardown. The interaction quit and orphan cleanup keep `wipe_worktree` as is: the quit modal already says unpushed commits are lost and asks twice, so keeping the branch there would make that text false. Rejected: guarding `wipe_worktree` for every caller (changes the interaction quit without its dialog), `--not --remotes` alone (the issue's hint): with no remote, or an unpushed `main`, every branch reads as holding work and is never deleted, though deleting it loses nothing.
- **Differs from the target:** the target shows the branch as kept on every Kill; here it is kept only when it holds work.
- **Source:** #1469.

## 2026-11-26 — The merged TuiMode aliases and the UX Spine sidebar scaffold are removed

- **What:** `TuiMode::Overview`, `AgentGraph`, `CostDashboard` and `TokenDashboard` are gone, and so are the `Detail(id)` / `Fullscreen` / `LogViewer` / `GateOutputViewer` / `CallLog` constructors (callers build `TuiMode::Session { id, view }`). Every route to the old grid is `TuiMode::Dashboard`; Cost, Tokens and the Agent graph open through `usage::open_view` / `usage::open_agent_graph` (`screens/dashboard/open.rs`). The draw-time rewrite (`route_overview_alias`, `usage::route_alias`), the dead Overview draw arm, its footer hints and dimming (`inactive_hint_keys`), and its Help block (`overview_keybindings`) are deleted. `navigation/sidebar_state.rs` (UX Spine scaffold, no call sites) is deleted. `App::new` starts on Dashboard; `commands::dashboard` asks for Landing, and `--once` (no screen) skips the "not on Dashboard" check of `completion_ready`, so both boot paths do what they did.
- **Why:** #1294, the cleanup after the redesign (#1280, #1288, #1289, #1292). The aliases were drawn as Dashboard before any key, so their own arms were dead code.
- **Section:** Screen catalog (TuiMode table, "merged into"), "Dashboard absorbs Overview", `§02.13` Session, `§02.14` Usage views, `§02.20` Deps.
- **ADR (remove now vs after one release):** remove now. Nothing saves a `TuiMode` (the nav stack lives in memory and no state or config file names a mode), and no user-visible key or label named an alias, so a release of grace protects nothing; the only saved field tied to an old mode, `[views] agent_graph_enabled`, still loads and still gates Deps › files (`legacy_mode_state_loads`). Rejected: waiting one release (the issue's recommendation), because it keeps dead code with no user it protects.
- **Differs from the target:** three crumb bars drawn by tests that press keys before any draw read `Dashboard › …` instead of `Overview › …` (at runtime the first draw already made it Dashboard). From Home, `⏎` on a Needs-you session row now opens the Dashboard on Ops; before, the alias kept the last Dashboard view, where the row might not be shown.
- **Source:** #1294.

## 2026-11-26 — The Kill dialog's git count has a timeout and lists ignored files apart

- **What:** the count in the Kill dialog (`X`) and Stop › Kill is now `git --no-optional-locks status --porcelain --untracked-files=all --ignored=matching`. Changed and untracked files stay in `lost   N uncommitted files, the turn in progress` (one per file). Git-ignored files get their own row, `also   M ignored files or folders, deleted`, shown only when M > 0; an ignored folder (`target/`, `node_modules/`) counts once. Git gets 500 ms; past that it is killed and the lost row reads `lost   uncommitted files (count unknown), turn in progress`, as for a worktree git cannot read (no `also` row then).
- **Why:** #1471. The count ran with no timeout in the key handler, so a stuck git froze the TUI; teardown (`git worktree remove --force`) deletes ignored files, but no row said so.
- **Section:** `§02.1` Dashboard kill dialog (`dashboard.killDialog`) and `§02.22` Run loop ("Stop the run?").
- **ADR (a separate row, folders counted once):** a worktree with a cargo build holds tens of thousands of ignored files; adding them to the uncommitted count reads "lost 24,000 files", true but scary and useless. A separate `also` row says they go without calling build output lost work. Rejected: one combined count (`--ignored` with `-uall` lists every file in `target/`), and `--ignored` without `-uall` (it also folds untracked folders, so the uncommitted count would drop).
- **Differs from the target:** the target's kill dialog has no file count and no ignored row.
- **Source:** #1471.

## 2026-11-26 — Create milestone blocks two selected issues with the same title

- **What:** on Plan, a selected issue whose title is equivalent under `util::titles_equivalent` (trimmed, inner spaces collapsed, ASCII case ignored: the match `create_issue` uses) to an earlier selected issue blocks advancing to Create. `duplicates()` lists each repeat with the first issue of that title; the repeat row draws `[!] … planned twice`, the Proposed issues border reads `"title" is planned twice · drop one with x` (the first issue's title, cut at 30 characters), and `⏎` stays on Plan and focuses the first repeat, like a stranded issue. `x` on it clears the block.
- **Why:** #1455: `create_issue` reuses an existing issue by title, so the second planned issue became the first one, silently, and its Blocked By edges pointed at it.
- **Section:** `§02.3` Create milestone (wizard): Create gate (`⊘ CREATE BLOCKED` lists invalid titles among its causes), Proposed issues (the stranded `[!]` row).
- **ADR (where to stop it):** block on Plan with the existing `x` fix, never rename or merge. Auto-suffixing a title would write text the operator did not choose; merging two issues would drop one of them. Rejected: a second check in `begin_materialization` (Create is only reachable through Plan, and a retry reuses by number), and a planner-side dedupe (the AI can still return two equal titles, and the operator must see it).
- **Differs from the target:** no title edit (`e` / `t` are not built), so the only fix is `x`. Only the repeat is marked, not the first issue of the title, so `x` on any marked row keeps one issue per title.
- **Source:** #1455.

## 2026-11-27 — The status bar counts only live sessions as running; Kill on a kept record says why it does not act

- **What:** `FleetCounts::from_sessions` takes `(status, kept)` per session from `App::sessions_with_kept`, `kept` when the session is a record in the pool's finished list (no process runs it; active and queued sessions are never kept); `● run` counts a running-like status (spawning, running, gates, CI / conflict fix, retry) only when it is not kept. A kept record still counts in the total, and in wait / fail as before. `X` (Dashboard and Session) on a record no process runs (in the pool, not active, not queued) opens no Kill dialog; a toast says `<label> is a saved record, not running: Kill has nothing to stop`.
- **Why:** #1507. Since #1487 `maestro resume` keeps a crashed `Running` first turn in the finished list, so the bar showed phantom running agents, and Kill on its row opened a dialog whose `⏎` did nothing (`pool.kill_session` acts on active sessions only).
- **Section:** `§04 StatusBar` (fleet counts) and `§02.1` Dashboard kill dialog (`dashboard.killDialog`).
- **ADR (explain vs hide Kill):** `X` stays and explains in a toast, the same way `X` already explains an Errored session. Rejected: hiding `X` on such rows (the key hint would change per row and a silent key reads as broken), and rewriting the kept record's status to something not running (that changes what resume keeps, out of scope).
- **Differs from the target:** the target has no kept records, so it shows no such toast.
- **Source:** #1507.

## 2026-11-27 — Digit and Home jumps resolve by session id; the F6 grid keys are gone

- **What:** on the Dependency graph (F6), a digit `1`–`9` opens the Nth session row the Dashboard work list shows (Sessions, then Finished, as last drawn), by id; a row dismissed since then opens nothing and an Info toast says `Row N was dismissed: nothing to open`. `⏎` on a Home Needs-you session marks that `WorkKey::Session(id)` on the Dashboard directly; `PanelView::reveal` / `pending_reveal` / `apply_reveal` / `grid_layout` / `drawn_area` are removed. The arrows and `[` `]` on F6 no longer move `panel_view.grid_state`, which F6 never draws.
- **Why:** #1509, after #1486. A pool index was taken at the key and read back later (at the next draw, or against pool order); a session that finished in between moved it onto another session, and pool order differs from the rows shown once a session finished.
- **Section:** `§02.1` Dashboard work list (the marked row); Home Needs you (`⏎` opens the Dashboard on that session).
- **ADR (rows as last drawn):** the digit reads the work list the Dashboard last drew, the rows the user saw, not a fresh rebuild from the pool. Rejected: rebuilding the rows on F6 (it would count a session the user never saw), and keeping the index with a resync at draw (the gap between key and draw is the bug).
- **Differs from the target:** none; the target has no digit jump or grid on the Dependency graph.
- **Source:** #1509.

## 2026-11-27 — On the Adapt Project and Model fields `j` and `k` are letters; only the arrows move

- **What:** on Adapt Configure, `j` and `k` type into Project (field 0) and Model (field 2); `↓` / `↑` move focus from every field. Stop after (field 1, a select) keeps `j` / `k` as move keys. The Configure footer shows `↑↓ Navigate` (was `j/k Navigate`); Help shows `Down` / `Up` on a text field and `j/Down` / `k/Up` on Stop after.
- **Why:** #1540. The move arm matched before the text arms, so `~/work/kyte` read `~/work/yte` and `haiku` lost its `k`; the same bug made `cache_follows_the_project_field` fail when the random tempdir ended in `j` or `k`.
- **Section:** `§02.11` Adapt project, Keymap (Configure row: "Moving and typing no longer share a mode").
- **ADR (per-field guard now, Input widget later):** a guard per field is the smallest fix and ends the flaky test too. Rejected for now: moving both fields to the canonical `Input` widget (`widgets::input::feed()`), the real cure for the class, filed as #1542 (milestone #62).
- **Differs from the target:** the target lists `↑↓ j k` for Configure; `j` / `k` move only on Stop after, because on the text fields they are letters.
- **Source:** #1540.

## 2026-11-27 — A queued fix counts as wait; the mascot conducts only for an active session

- **What:** `FleetCounts::from_sessions` takes `(status, Place)` per session from `App::sessions_by_place` (`Active`, `Queued`, or `Kept`; it replaces `App::sessions_with_kept`). `● run` counts a running-like status only for an active session; a queued one (a CI or conflict fix waiting for a slot) counts as `◐ wait`; a kept one counts in the total only. The Dashboard mascot reads the same places: a `Running` / `Spawning` status makes it conduct only on an active session; kept `Completed` / `Errored` records still make it happy or show the error.
- **Why:** #1515, after #1507. A queued fix has no process yet, and a kept `Running` record made the mascot say "Conducting" with no agent at work: both were false UI.
- **Section:** `§04 StatusBar` (`#c-statusbar`, fleet counts) and the Dashboard mascot panel.
- **ADR (drop running-like, not every kept record):** the mascot drops only a running status off an active session. Rejected: dropping every kept record (finished sessions live in that list, so the mascot would never be happy or show an error again).
- **Differs from the target:** none; the target has no queue or kept records.
- **Source:** #1515.

## 2026-11-27 — Kill on a queued session removes it from the queue

- **What:** `X` on a queued session (`Place::Queued`) opens the typed confirm titled `Remove session <label> from the queue?` with `⏎ remove`; its rows read `It has not started: no agent to stop.`, `gone   its place in the queue: it never starts`, `kept   every file: no worktree is touched`, `kept   its record, marked killed`. `⏎` runs `pool.kill_session`, which now calls the new `pool.dequeue(id)`: the session leaves the queue and is kept as a `Killed` record, never spawned, its worktree untouched. The run loop's Stop › Kill reads the same rows (`App::kill_teardown_rows`) and the same `kill_session`, so a running item still waiting for a slot leaves the queue too; a kept record there reads `skips   it is a saved record, not running: Kill leaves it as it is`.
- **Why:** #1514, after #1507. `pool.kill_session` acted on active sessions only, so `⏎` on a queued session wrote "Session not found or already finished" to the activity log and nothing else: a shown key that did nothing.
- **Section:** `§05` "Killing the wrong agent" (the typed kill confirm); the run loop Stop dialog.
- **ADR (dequeue, not a toast):** the owner chose dequeue on 2026-11-27: the user wants the session gone, and a toast (as for kept records, #1507) leaves no action. The record stays as `Killed` rather than vanishing, so its history and the run loop's outcome read the same as any kill. Rejected: the toast, and dropping the session from the pool (its saved state would be lost and a run-loop item would have no outcome to settle on).
- **Differs from the target:** the target has no queue, so it shows no remove-from-queue dialog.
- **Source:** #1514.

## 2026-11-27 — Confirm Exit names a queued upgrade; `y` over live work opens Confirm Restart; the queued chip keeps its place

- **What:** while there is live work, Confirm Exit adds `Upgrade to <v> is queued: it will not install if you quit.` (`UpgradeState::Queued`) or `Upgrade to <v> is installed: quit, then start maestro to use it.` (`ReadyToRestart`). `y` on the READY banner with live work opens Confirm Restart: the same popup (Danger focus) titled `Confirm Restart`, `N session(s) still running. Restart anyway?`, `Restart starts <v>; agents pause for maestro resume.`, and a hold on `y` (`input_handler::RESTART_HOLD`; hold, or press twice within the window). Confirmed, it returns `KeyAction::Restart` and the run loop runs the same `save_and_restart` as the idle `y`. The breadcrumb ends in `Confirm Restart` and the footer shows `y hold to restart  Esc stay`. `Esc` / `n` stay; `⌃Q` turns it into the armed quit hold. With no live work `y` restarts as before; `y` inside Confirm Exit is never the restart key. In the status bar a queued update chip drops last: TurboQuant, quota, the continuous chip, budget and fleet drop before it (an available chip still drops first). At 80x24 with 3 running agents it shows `↑ queued · after 3 agents`.
- **Why:** #1489. A quit dropped a queued upgrade without a word, `y` restarted over running agents without asking, and at 80 columns the queued chip was the first thing to go. The banner says `Restart now? [y]es`, so its confirm must restart, not quit.
- **Section:** `§04 StatusBar` (`#c-statusbar`, drop order) and `§04 Confirm dialogs` (`#c-confirm`, hold-to-confirm).
- **ADR (name it, never install on quit):** quit and Confirm Exit name the upgrade and restart with live work opens the same confirm (owner, 2026-11-27). Rejected: installing the queued upgrade on quit (an action and a spend nobody asked for), and a Confirm Restart whose hold quits (the banner promises a restart).
- **Differs from the target:** the target's Confirm Exit has no upgrade line and no restart variant, and its StatusBar does not say which chip wins space.
- **Source:** #1489.

## 2026-11-27 — Confirm Restart's footer shows `⌃Q quit`

- **What:** the Confirm Restart footer reads `y hold to restart  ⌃Q quit  Esc stay` (was `y hold to restart  Esc stay`). Pressing the shown `⌃Q` turns the dialog into the armed quit hold, whose footer reads `⌃Q hold to quit  Esc stay` as before. Confirm Exit's footer is unchanged.
- **Why:** #1557, judge of PR #1553. `⌃Q` already worked in Confirm Restart but was not shown, so a user who opened the restart by mistake could not see the way to quit.
- **Section:** `§04 Confirm dialogs` (`#c-confirm`, hold-to-confirm) and the footer key hints.
- **ADR (show it, label `quit`):** the owner chose to show `⌃Q` between the `y` hold and `Esc` (2026-11-27): the way out should be visible and it keeps Confirm Restart and Confirm Exit consistent. The label is `quit`, not `hold to quit`: here `⌃Q` only switches to the quit hold, which Confirm Exit's own footer then names. Rejected: leaving it hidden (`Esc` then `⌃Q` also quits, but nothing says so).
- **Differs from the target:** the target has no Confirm Restart variant.
- **Source:** #1557.

## 2026-11-27 — The upgrade banner clears the status bar text under it

- **What:** `draw_upgrade_banner` renders `Clear` over its area (the status bar row left of the pinned safety chips), then its spans with the bar's `surface_bar` background. The cells after the text are blank, so the Ready-to-restart row reads ` READY  v9.8.7 installed!  Restart now? [y]es  [n]o` with nothing after it (was `[n]o0 spent │ TQ:OFF`). BYPASS and UNTRUSTED stay on the right, as before.
- **Why:** #1560, found by the #1557 implementer. The banner drew only its spans, so every cell after its last span kept the status bar text already drawn there.
- **Section:** `§04 StatusBar` (`#c-statusbar`): the pinned safety chips stay visible.
- **ADR (Clear the area):** `Clear`, then the spans: it is the ratatui widget for hiding what is under a widget and needs no width math. Rejected: padding the line with spaces to the area width. Unpinned chips such as `TQ:OFF` sit inside the banner area, so they are hidden while a banner shows; only BYPASS and UNTRUSTED are pinned.
- **Differs from the target:** the target has no upgrade banner.
- **Source:** #1560.

## 2026-11-27 — Kill ends a session waiting for its PR, and its dialog says no agent runs

- **What:** `NeedsPr` can now move to `Killed` (`SessionStatus::valid_transitions`), so `X` on a session waiting for its PR opens the typed kill confirm instead of the "Kill cannot stop it" toast. Its rows read `No agent runs: it is waiting for its PR.`; the `lost` row drops "the turn in progress" (`lost   nothing uncommitted`, `lost   1 uncommitted file`, or `lost   nothing: no agent runs` in the main checkout); the `gone` / `kept` worktree and branch rows are the usual teardown rows. Kill cancels the issue's PR retry (`App::cancel_pr_retry` drops its `pending_prs` entries, scheduled and manual-wait), so no PR opens later and no CI poll, CI fix agent or auto-merge follows a killed session; when a retry was pending the dialog says `gone   its PR retry: no PR is opened`.
- **Why:** #1500. Since #1468 the dialog said NeedsPr could not be killed, so a session stuck without its PR had no way out; and the usual rows (`Stops the agent now.`, "the turn in progress") would be false for it.
- **Section:** `§05` "Killing the wrong agent" (the typed kill confirm).
- **ADR (state machine, not a dialog special case):** the owner chose to add `Killed` to `NeedsPr => [...]` (2026-11-27), one rule for one transition. Rejected: forcing the kill in the dialog while the state machine forbids it. Quit does not change (owner, 2026-11-27): `quit_ends` excludes NeedsPr, so an adopted NeedsPr session is kept as NeedsPr at quit and Confirm Exit does not list it; only `X` kills it.
- **Differs from the target:** the target has no NeedsPr session or PR retry row.
- **Source:** #1500.

## 2026-11-27 — Removing a queued retry child from the queue removes the worktree its parent left it

- **What:** `pool.dequeue` (Kill on a queued session) now tears down the worktree a finished retry parent handed its queued child (`hand_worktree_to_retry`), through the same `WorktreeManager::remove` that `finalize_at` uses, so the branch is kept when it holds unpushed commits (#1469). It does this only when no other active or queued session shares the slug (`SessionPool::dequeue_tears_down`); a session resumed with its own worktree (#1266) keeps it. The Kill dialog for that child reads `gone   its place in the queue: it never starts`, then the usual teardown rows (`gone   the worktree and its branch`, or `kept   its branch, N unpushed commits`, and `lost   N uncommitted file(s)`, counted once when the dialog opens). Every other queued session still reads `kept   every file: no worktree is touched`.
- **Why:** #1556, judge of PR #1554. A dequeued child never reached `finalize_at`, so the handed worktree and its branch stayed on disk, and the startup orphan scan does not list worktrees git tracks.
- **Section:** `§05` "Killing the wrong agent" (the typed kill confirm).
- **ADR (dequeue tears down):** option (a) of the issue: the user asked to remove the session, and a leftover the user must find is a silent leak. The pool remembers which queued children were handed a worktree, so a queued session's own worktree path alone never makes dequeue delete files. Rejected: (b) keep the worktree and tell the user to run `maestro clean --stale`.
- **Judge follow-up (PR #1569):** `⏎` keeps what the dialog showed: the dialog's answer is stored when it opens (`ScreenState::kill_teardown_shown`, cleared on Esc) and `pool.dequeue_as_shown` removes the worktree only when the dialog said so and the pool still agrees. A worktree kept against the pool's new answer raises a Warn toast (`… its worktree was kept, as the dialog said: <path>`); a teardown git did not do raises an Error toast (`… git could not remove its worktree: <path>`), not only a log line.
- **Differs from the target:** the target has no queued-session or retry-child dialog.
- **Source:** #1556.

## 2026-11-27 — Startup reports untracked worktree dirs in one sticky toast that says where to look

- **What:** at launch, the dirs under `.maestro/worktrees/` that git does not track are kept. One `ds::toast` error toast (sticky until `Esc`) is on the first frame: `N untracked dir(s) kept · check: ls .maestro/worktrees`, or `untracked dir kept: .maestro/worktrees/<name>` for one dir whose name is plain ASCII and whose whole line fits the toast in either icon mode (57 message cells at 80 columns, the `[X]` ASCII icon being the wider one). The full list and the exact `rm -rf .maestro/worktrees/<name>` command per dir (run from the repo root; single-quoted when the shell would split the name) go to `maestro.log`, and `maestro run --once`, which draws no screen, prints them as `warning: <line>` to stderr. Nothing goes to the activity log. A failed orphan scan (#1559) gives `orphan worktree scan failed · see maestro.log`, with the error in maestro.log and on stderr. To be on the first frame, `App::push_first_frame_toast` runs `announce_quit_key` itself (the ⌃Q line is still logged; the run loop's call is then a no-op) and drops its info toast (`ToastQueue::drop_transient`), because a live info toast hides every error toast. This happens only on a launch that has a notice, and the way to quit stays on screen: the footer pins `⌃Q quit` on every screen.
- **Shown record:** an empty `.maestro-orphan-shown` file in each dir, written for all the notice's dirs when `Esc` dismisses it (`App::ack_startup_orphans` from `toast_esc`), or when `--once` printed it. The notice is about the folder as a whole, so one `Esc` is seen for all. A quit, a dropped toast or a conflict prompt's key that pops it records nothing, so the notice comes back next launch. A dir removed by hand and made again has no marker and is shown again. A symlinked dir is never written to, so it is shown on every launch.
- **Why:** #1563. An untracked dir is an orphan by definition, and `git worktree remove` cannot remove it, so the old startup step removed nothing and told no one.
- **Owner change (2026-11-28):** the issue asked for the exact remove command on screen. The owner changed it to the exact place to look on screen, with the commands in maestro.log. 80x24 has no room: the toast is one row of at most 72 cells, so one command per toast was cut off for real names (judge of PR #1570, round 1). With the default config the ⌃L log drawer has about 3 free rows and does not scroll, so commands in the drawer were not all visible either, while `Esc` recorded every dir as seen (round 2).
- **Section:** `§04 Toast` (`#c-toast`): "Error toasts carry the fix, not just the failure."
- **ADR (option b, never delete; error severity; marker in the dir):** the owner chose (b) via council (2026-11-27): never remove an untracked dir at startup, because "safe to delete" cannot be proven for untracked files and a delete cannot be undone. The toast is an error because only error toasts are sticky and dismissed with `Esc`, which is the acknowledgement; the word `error` is a cost we accept. A line in the Activity pane alone was rejected: below 40 rows Landing shows only the newest line (judge of PR #1562). The marker sits in the dir rather than in the state file: it adds one empty file and never overwrites (`create_new`), and removing the dir removes the record. A state record keyed by inode was rejected: a filesystem such as ext4 can give a freed inode number to the next new dir, so a recreated dir can match the old record. Rejected: (a) remove when safe and report.
- **Differs from the target:** the target has no startup orphan notice.
- **Source:** #1563.

## 2026-11-29 — Launch preflight warns on seeded health (owner decision, round 2); the compose check→write window is named

- **What:** Teams Launch preflight treats a seeded cache entry (`available` true, message `SEEDED_HEALTH_MESSAGE`, `AgentHealth::checked` false) as not checked, not as a failure: Plan & launch renders one warning line `? not checked (seeded) · <agents>` and Launch still goes ahead; a real `available: false` result still blocks with `Agent <id> unhealthy: …` exactly as before (#1495, owner decision 2026-11-29: warn, do not block). `docs/tui-design-system.md` (Teams overview, preset card, Compose rules) also names the compose check→write window: `write_if_unchanged` re-reads metadata just before writing, and a change landing between that read and the `std::fs::write` is overwritten — named, not closed.
- **Why:** round 1 blocked on the seed, but nothing in the TUI ever runs a real check — the only producer (`populate_team_wizard_data`) seeds every agent — so `checked` was always false and every real Teams Launch was blocked forever (judge FAIL on PR #1587). The target shows seeded health as `not checked (seeded)` warn next to an OK budget, with the launch going ahead (`docs/design-system/index.html` §teamPreflight, §inputPreflight, §planPreflight). Blocking would only be safe if a real check could clear it; none exists.
- **Section:** `§02.16`/`§02.17` (Teams: Compose, Launch) of `docs/design-system/index.html`; `docs/tui-design-system.md` Teams overview/preset card/Compose and Teams Launch sections.
- **ADR:** warning (not blocking) because no production path can clear a block — a real check that would replace the seed does not exist yet, so the owner chose flag-over-block (2026-11-29); naming the check→write window in docs instead of closing it because closing it (content hash, lock or atomic rename) is a behaviour change no Done-when item asks for. Rejected: blocking on seeded entries (no real check exists in the TUI, so it would block every launch — the round-1 bug) and silently skipping unchecked entries (the original bug — preflight passing on no information).
- **Differs from the target:** the checklist keeps its four rows and `Pre-flight` reads `✓` for warnings-only (it tracks blockers); the warn lives in the plan body line and on the preset card. The target's separate `Agent health` warn checklist row was not built — restructuring the checklist rows is not this issue's scope.
- **Source:** #1495.

## 2026-11-29 — The wizard CrumbBar slot says "unsaved draft" until autosave ships

- **What:** the CrumbBar state slot in the issue wizard reads `● unsaved draft` (dot in `accent_success`, text in `text_secondary`), shown only while `IssueWizardScreen::draft_is_dirty()` is true, next to the unchanged `Esc back  ? help` hints — the slot no longer replaces them.
- **Why:** #1492, judge of PR #1586 round 1. The design's slot (`● draft saved 12s ago`) depends on "(proposed autosave)" (index.html:618) which does not exist yet: leaving the wizard drops the draft (`ScreenAction::Pop` sets `issue_wizard_screen = None`) on the same screen that says "Esc again closes and drops this draft", so "draft saved" was a false promise. The CrumbBar shows `● unsaved draft` until autosave ships in its own issue.
- **Section:** `§02.2` CrumbBar ("Shell rules": state slot on the right) and the `?` help hint kept beside the draft state (index.html:6653).
- **ADR (truthful label now):** the owner chose (2026-11-29) the truthful label now; real autosave comes later in its own issue. Rejected: showing "draft saved" without saving (false promise — a blocking owner rule).
- **Differs from the target:** the target shows `● draft saved 12s ago` (proposed autosave); here the draft is memory-only and the hints stay beside the slot at every width (both fit at 80 columns).
- **Source:** #1492.

## 2026-11-29 — The launch dialog launches with ⌃S, Enter is a newline in Instructions, and `b` opens the budget fix

- **What:** keys follow the §02.8 keymap table: `⌃S` launches from any focus stop, `⏎` inside the Instructions field is a newline (plain, Shift or Ctrl — the launch chord from there is `⌃S` only), `⏎` outside Instructions launches. While the pre-spawn gate projects a `Block`, `b` is reserved: it returns `LaunchAction::OpenBudgetFix` and both host screens (Issues, Run queue) turn that into `ScreenAction::OpenBudgetSettings` (Settings, Budget tab, where `[budget] total_usd` is raised); the dialog stays open and the per-frame budget feed unlocks it when the cap moves. `b` acts outside the Instructions field only (there it types the letter, and the banner reads `⊘ Tab to Mode, then b raises [budget] total_usd`). The banner names the key (`⊘ press b to raise [budget] total_usd in Settings`); while locked the footer drops `⌃S Launch` and `Enter Launch` (they do nothing) and shows `b Fix budget` first, so it survives 80 columns; the footer follows focus (`Enter New line` in Instructions, `Enter Launch` on the Mode stop; the `Shift+Enter` hint is gone). Single-issue dialogs draw the readiness line under the issue title: milestone tag + `· ✓ DOR n/7` or `· ! DOR n/7`, from `milestone_health::dor::check_issue` section counts, seeded by Issues in `open_dialog` from the full issue it already holds.
- **Why:** #1493. `widgets/launch_dialog/mod.rs` claimed "Enter launches from any focus stop", so a newline press in Instructions could spend money; the design (§02.8, PR #1434) names `⌃S` as the launch chord and the fix key on the banner; the milestone/readiness line was never drawn.
- **Section:** `§02.8` "Launch dialog" (comp + keymap table, `launchDialogKit`).
- **ADR (reuse the budget gate's `b` pattern, readiness as a seeded struct):** both `b` keys for a budget block land on Settings › Budget: one shared `screen_dispatch::open_budget_settings` (push Settings, `jump_to_tab(Budget)`) serves the pre-spawn gate and the dialog, reached from the hosts through one `ScreenAction::OpenBudgetSettings`, so one mental model covers both money blocks. Readiness is a `LaunchReadiness { milestone, dor }` the caller seeds (`set_readiness`), not a full `Issue` in the dialog — the dialog's issue list stays `(number, title)` pairs and Run queue (no issue bodies) simply draws no line. Rejected: `LaunchDialog::new` taking full `Issue`s — a wider API rippling through both hosts and their tests for one row.
- **Differs from the target:** the milestone word is the tag `#34`, not the name (`msName`) — `IssueBrowserScreen` has milestone numbers only, so a name would be a lookup the screen does not have; the Run queue's dialog draws no readiness rows (its plan carries no issue bodies). The readiness `✓ DOR n/7` counts missing sections only (not weak acceptance criteria or weak Blocked By), a known limit.
- **Source:** #1493.

## 2026-11-30 — The Fleet board names its privacy cost in one line, only while an external or adopted row is rendered

- **What:** the Fleet board draws one muted line directly under the filter line — `Reads your real local ~/.claude history.` — while at least one rendered (filter-passing) row is `External` or `Adopted`. A managed-only board, an empty board and a no-match filter draw no note. The line is a note, not a filter: the row set, the scan and every other rendered line are unchanged (the rows area is one line shorter to make room). The README Fleet-board bullet carries the same note.
- **Why:** #1092 (audit finding 2 of §02.18, HIGH): the board shows real first prompts from every project on the machine as soon as it opens, with no notice, so a screen share or screenshot leaks private work. External and adopted rows are the ones built from `~/.claude` transcripts, so the note tracks exactly when such a row is on the board.
- **Section:** `§02.18` Fleet board (`docs/design-system/index.html`), audit finding 2 and "Reimagined" item 3 (privacy notice).
- **ADR (owner, #1092 orchestrator addendum 2026-11-30):** the note shows ONLY when an external/adopted row is rendered; a managed-only board shows no note, because an always-on note is noise. Rejected: the design's first-open-only notice (it can be dismissed and the leak keeps happening on every later open) and an always-on note (noise on the common managed-only board).
- **Differs from the target:** the target's notice is first-open only and says what is read, that nothing leaves the machine, and that `m` hides prompts; this ships only the conditional "what is read" line — mask levels are their own scope, and "nothing leaves the machine" stays out of the one-liner because the note must fit one row beside the filter.
- **Source:** #1092.

## 2026-11-30 — The PRD doc strip and section health ship first; reset and export use the confirm widgets

- **What:** the PRD header is a one-row doc strip: `.maestro/prd.toml`, six health glyphs (`✓` complete, `!` thin, `○` empty), `n/6 complete`, then the existing save and sync chips. Each section row in the list shows its glyph before its label. `[R]` opens a `TypedConfirm` (word `reset`) that writes `.maestro/prd.toml.bak` before it removes the file. `[e]` writes at once when `PRD.md` is absent or is the file maestro wrote last; over any other file, the first `⏎` arms an `ArmedEnter` and a second `⏎` within 3 s writes.
- **Why:** #1270 (Done-when items 1 to 4). Reset destroys hand-written goals and stakeholders, so it gets the typed control. Export over a hand-written `PRD.md` silently replaces it, so it gets the armed control.
- **Section:** `§02.5` PRD (`docs/design-system/index.html`): "Doc strip", "Export confirm", "Poka-yoke on this screen".
- **ADR (three sentences):** Reset uses the typed confirm, because it destroys local work and the typed word is the control for destruction. Export uses armed-Enter, because it overwrites a file outside maestro's own store and the armed bar shows the file before the second press. Rejected: armed-Enter for reset (one double-press is the same mistake the old `R R` made).
- **Differs from the target:** not built yet, and kept out of this PR: the two-line section rows with summaries, the Next steps panel, the wide Sources and Export preview columns, the Explore layout inside the PRD shell, the pull-result toast with undo, the `Esc` draft keep, and the 10-second save chip becoming persistent. The `synced_at` field is set on pull but is written to disk only on the next save, so pull age does not survive a restart yet. The `.bak` is one file: a second reset overwrites the first backup.
- **Source:** #1270.

## 2026-11-30 — Project stats loads in three independent sections; the milestone risk verdict uses due date and pace

- **What:** the Stats screen keeps its current layout, but each part (Issues, Milestones, and local Sessions / Recent activity) has its own `Section::{Loading, Ready, Failed}` state. Local data draws on the first frame, before any GitHub call. A failed part says why and how to retry, and the other parts keep their data. Milestone rows gain a RISK column: `! at risk`, `✓ on track` or `○ no due`. When the tab is opened again, cached sections keep their data and show their age in the panel title (`Issues · 3m ago`), and failed sections fetch again.
- **Why:** #1273. The audit (§02.4 findings 1 and 2) found one full-screen spinner that waited for all six GitHub calls, and a failed call that became a real-looking `0`. A milestone has no risk signal without its due date.
- **Section:** `§02.4` Project stats, audit findings 1 and 2, "Reimagined" item 3 (milestones by risk), and the MilestoneRiskTable rules (`! at risk`, `◐ stale`, `✓ on track`, `○ no due`).
- **ADR (pace = closed per day since creation vs open per day until due):** a milestone is at risk when the open issues per day still needed to finish by the due date are more than the closed issues per day so far. Without a creation date the pace is unknown, so the row counts as on track. An overdue milestone with open issues is at risk. Rejected: the due date alone, which cannot tell a slipping milestone from one that is simply far from due. Rejected: wiring `r` now for retry, because the keymap change is its own issue; retry happens when the tab is opened again.
- **Differs from the target:** not built here, because they are outside #1273's Done-when: the KPI strip, the throughput chart, the outcomes panel, the spend breakdown and the `p` period key. Also not built: the `◐ stale` rule (it needs a version parse of the milestone title), the 15s timeout that marks a hung section `Failed` (a hung call still shows Loading), and the neutral bar colour (the bars still use `milestone_gauge_color`). The Recent activity empty hint said `Press [r] to launch one.` although Stats has no `r` binding; #1691 replaced it (see the 2026-12-07 entry). The target removes the box. The cache lives while the app runs; it is not saved to disk.
- **Source:** #1273.

## 2026-11-30 — Roadmap shows schedule health, groups and kept fetch errors; the rest of 02.6 waits for its own issues

- **What:** Roadmap (#1272) adds `Health::of` (glyph + word per row, legend in the header row), three groups with headings (Next up, Ready to close, Shipped), and keeps a per-milestone issue fetch error on the row (`✗ could not load issues: …`). Milestone gains `due_on` (serde default, from GitHub's milestone JSON). `draw` takes `today` from the caller.
- **Why:** the Remaining list of #1272 named four items: health, the Ready-to-close group, kept fetch errors, and screen snapshots at 150 and 80 columns. Health needs a due date. No `due_on` existed on `main` when this was written, so this change adds it; the stats and milestone review issues that share it must reuse this field, not add a second one.
- **Section:** `§02.6` Roadmap, "Reimagined" (groups, health column) and "Screen components" (MilestoneRow health) of `docs/design-system/index.html`.
- **ADR (group by state, not by position):** a milestone is Ready to close only when it is open, has no open issues, and has at least one closed issue. An open milestone with no issues at all stays in Next up, because nothing is finished and the row should not say "ready". Rejected: putting every open milestone with zero open issues in Ready to close (an empty milestone would look finished).
- **Differs from the target:** (1) Next up keeps newest-first order (descending semver); the target says nearest version first. Changing it changes an existing test, so it waits for its own issue. (2) Shipped rows are not collapsed to one summary row with a sparkline; they keep one row each. (3) The legend is one line in the header row, not a legend row inside the panel; there is no detail panel, due-date column, blocked count or critical path yet. (4) Health has no ASCII fallback. These are the open items of the remaining 02.6 work, not this change.
- **Source:** #1272.

## 2026-12-01 — Settings rows draw the schema label, default and help on a line under the control

- **What:** each schema-backed Settings row keeps its widget, which still shows the dotted key. A second line under it reads `  <schema label> · default <value> · <help>` in muted text. Hand-made rows are unchanged.
- **Why:** #1278 (Done-when item 1). The schema already had label, default and help; the rows did not draw them.
- **Section:** `§02.15` Settings, "Setting row" and "Help line underneath".
- **ADR (keep the key as the widget label):** the save path finds widgets by label (`widget_by_label`), so changing the label to the schema label would break saving. The schema label moves to the help line for now. The full row (marker, state, kind, unit, range) waits for the Inspector and marker work.
- **Differs from the target:** no state marker (● ✗ !), no kind marker (▲ ↻), no unit or range text, and the label is not the primary text. Help is dropped when a validation line is shown, because that line takes the slot.
- **Source:** #1278.

## 2026-12-01 — Settings search matches every field by key path and schema label; a category with a hit stays in the rail

- **What:** the Settings search keeps a category when its tab label or one of its fields matches the query (case-insensitive). A field matches on its key path (the widget label inside its table) or its schema label. Categories with no hit are hidden, not dimmed.
- **Why:** #1278 (Done-when item 2). A search for `overflow_threshold` found nothing, because it only looked at category names.
- **Section:** `§02.15` Settings, "Search" and "Category rail".
- **ADR (search the fields, keep the old rule for names):** a query that is a category name still finds that category, so the old behaviour stays. Fields are added to the same match, so one query can find a setting in any category.
- **Differs from the target:** no dimming (categories are hidden), no hit counts in the rail, no `/` focus field, and the key path is relative to its table (no `sessions.` prefix). The "Tab = rail ↔ settings" change waits for the layout work.
- **Source:** #1278.

## 2026-12-01 — Ctrl+S reviews the TOML diff; an armed Enter writes it

- **What:** Ctrl+S in Settings opens a review: a line diff from the file on disk to what the save would write, built by the comment-preserving writer (`Config::save_into_str`). The first Enter (or Ctrl+S) arms the save and the bar names the file. The second within 3s writes. Esc closes the review, and any other key disarms. The cross-entry checks run first, so a blocked save shows the banner, not a diff.
- **Why:** #1278 (Done-when item 3). Ctrl+S wrote at once, so one reflexive key saved changes the user had not seen.
- **Section:** `§02.15` Settings, "Review changes (⌃S)" and "Save" in the audit.
- **ADR (diff the real writer's output against disk):** the diff is `save_into_str(disk_text)` against `disk_text`, not a re-serialised config. Only the writer's output shows which comments and key order survive, so the review shows the change that will land.
- **Differs from the target:** no effect column (live, restart, new sessions), no "not in this save" section, no grouping by table, and no pending-changes panel. The diff is one flat list. The diff shows at most 500 lines (the milestone-health cap) and a notice says so.
- **Source:** #1278.

## 2026-12-01 — A file changed on disk since load blocks the Settings save

- **What:** the screen keeps the file text it loaded (or last saved). Before the review opens, and again before the armed save writes, a different file on disk refuses the save with `"<path> changed on disk since it was loaded; reload Settings before saving"`. The file is left as it is.
- **Why:** #1278 (Done-when item 4). Saving over an edit made outside Settings drops that edit.
- **Section:** `§02.15` Settings, "Review changes (⌃S)" and the save-state line in the CrumbBar.
- **ADR (compare text, not mtime):** the check compares the file text with the text loaded, not its modified time. A save that rewrites the same text does not count as a change, and an editor that touches the file without changing it does not block the save.
- **Differs from the target:** the block says reload, but Settings has no reload action yet, so the user reopens the screen. No "reload or keep mine" choice.
- **Source:** #1278.

## 2026-12-01 — github.auto_merge is a danger row: ▲ marker and a typed CONFIRM before it turns on

- **What:** the auto-merge row's help line starts with `▲`. Turning it on (Space or Enter on the off row) opens a typed confirm: type `CONFIRM`, then Enter. Esc or a wrong word leaves it off. Turning it off needs no confirm.
- **Why:** #1278 (Done-when item 5), and the 2026-11-14 poka-yoke decision in that issue. Auto-merge merges without a human once checks pass.
- **Section:** `§02.15` Settings, "Audit" finding 2 (the bypass row) and the "Setting row" markers (▲ danger).
- **ADR (reuse `TypedConfirm`, not the bypass flow):** the bypass warning is tied to app-level bypass state and a pending request. Auto-merge only needs "type the word, then the value changes", so the generic `ds::confirm::TypedConfirm` is enough. The word is `CONFIRM`, the same as the bypass warning, so the user learns one word.
- **Differs from the target:** the marker is a text prefix on the help line, not a state column. The confirm names the consequence in one line and does not show the full repo or branch list.
- **Source:** #1278.

## 2026-12-01 — Review PRs groups by need, merges behind one gate, and arms every write; the wide preview and panels wait

- **What:** the PR list groups PRs as Ready to merge · Needs you · Waiting on CI · From others (`groups.rs`), with a session column and a CI word per row. The detail shows session, checks and merge gate lines. `M` opens a merge dialog that uses `merge_gate`; a red or running check blocks it. `R` re-runs the failed jobs of the first failed check run. Comment and review POST also arm (first Enter arms, second posts). Merge uses `gh pr merge --squash --match-head-commit <sha>`, so it fails if the head moved.
- **Why:** #1277. Merge without a gate and a POST on one Enter were the two dangerous writes. Grouping lets the user see what needs them first.
- **Section:** `§02.12` Review PRs: "Reimagined" (open pull requests, detail header, merge gate, overlays) and "Flow" (`M`, `R`, comment).
- **ADR (one merge gate, used by the dialog first):** `merge_gate` is a pure function in maestro-core. The TUI dialog calls it now. Auto-merge (`ci_polling` → `merge_pr`) does not call it yet, because that path merges without a head pin and deletes the branch, and changing it changes CI behaviour. Rejected: a second gate inside the TUI, which would drift from auto-merge.
- **Differs from the target:** not built, and kept out of this PR: the Wide preview column, the Checks / Files / Reviews panels (checks are a count and a names line), the Compact and Regular two-column layout, the fix-agent overlay (`F`), the source strip (repo, gh account), the "Not yet a PR" row, and the `Done` step (a merge or re-run refreshes the list and does not show the Done step). The review compose uses the form's error line for the confirm, not `ArmedBar`. Auto-merge still calls the old `merge_pr` and has no gate yet. `PrGroup` is "From others" when the branch is not `maestro/issue-N`, because the gh account is not read here. **Superseded 2026-12-02 (#1608):** the branch name no longer decides. A PR is maestro's only when same-repo and a session's `pr_number` matches; see the 2026-12-02 entry above.
- **Source:** #1277.

## 2026-12-01 — The Fleet board groups by project and scans off the UI thread; the #1092 privacy note stays as it is

- **What:** rows group by project, the current repo first, with a header per group. The transcript walk runs on a blocking thread and streams a row snapshot after each project folder under a `Scanning transcripts…` header. The filter is the canonical `Input`. The privacy note keeps the 2026-11-30 rule: one line, shown only while an external or adopted row is listed.
- **Why:** #1275: the scan blocked the UI thread on large `~/.claude` trees (audit finding 8 of §02.18); the board had no grouping (finding 6); the filter was hand-rolled (finding 7).
- **Section:** `§02.18` Fleet board (`docs/design-system/index.html`): "Conversations (focused)" and "Scanning".
- **Dropped from #1275:** the Done-when item "the privacy notice shows on first open only and `m` toggles masking". The owner keeps the #1092 decision (this entry's rule above, from 2026-11-30). No first-open notice and no title masking ship in this change.
- **Differs from the target:** (1) the shared `transcript_row` widget, the state glyph and word, the one-word source, the preview pane, the toolbar counts, the `files n of N` progress, the NORMAL mode with `/`, and the group headers as sticky rows are not built; the issue's Expected Behavior and the target name them, #1275's Done-when does not. (2) Group headers are plain text.
- **Rejected:** a cancellable scan: the thread runs to the end of the walk, and its events are dropped by scan id.
- **Source:** #1275, #1092, #1067.

## 2026-12-01 — Network diagnostics is a crumb screen (`TuiMode::Network`), and it shows only a probe's measured latency

- **What:** palette `network` pushes `TuiMode::Network` (`screens/network/`). The screen is bordered `Network diagnostics` with a `GitHub API` row. A probe result shows as `<n> ms`; with no result the row says `not measured: no probe runs in this build yet` and shows no number. `NetworkProbe` is the injected source (tests pass a fake); the app passes `NoProbe`. The probe is read once in `NetworkScreen::new`, so a draw never measures. Esc pops back.
- **Why:** #1491: the `network` toast ("not built yet") was the only entry. The owner's rule is never to show synthetic numbers as real, so the screen shows no number until a probe measures one.
- **Section:** the flow-map node `start.network` in `docs/design-system/index.html` (its `keymap` section; the palette entry).
- **Differs from the target:** the flow map marks `start.network` as an `overlay`; the code is a crumb screen, as the 2026-12-01 Guards entry above already recommended. No real probe ships here (no GitHub reachability, auth or latency measurement), so the screen always says "not measured" in the app. The Landing `w` chart and `network_rates(tick)` are unchanged and still draw formula numbers.
- **Rejected:** an overlay on the palette (a new modal state, and Esc would need its own path); a Dashboard `View` (the Usage views are for session numbers, and a probe would sit under the wrong lens); a real probe in this change (the issue's Done-when names only the palette entry and a fake probe).
- **Source:** #1491.

## 2026-12-01 — Milestone review: Changes step with per-change selection, one armed write and a stale guard; the health table waits

- **What:** Findings group `✗ BLOCKERS · ! WARNINGS · ○ NOTICES` with a fix tag per row and passes on one line. Patch and Confirm merge into one Changes step: a locked `[■] always` layout row, one `[✓]`/`[ ]` row per anomaly the patch can fix (Space), the diff, and the shared `ArmedBar` (`ArmedEnter`) naming `PATCH milestone #N description · k changes`. The write reads the live description first and writes nothing on a mismatch (`PatchOutcome::Stale`). The mode label is "Milestone review".
- **Why:** #1283. Three reflexive Enters rewrote the whole description, with no way to skip one correction and no check for a teammate's edit.
- **Section:** `§02.7` Milestone review: audit findings 2, 3, 4, 5, 10; "Reimagined" Findings, Changes, Write bar.
- **ADR (per change, not all-or-nothing):** one row per fixable anomaly, so one unwanted correction does not block the good ones; the graph layout (heading, level lines, `Sequence:`) stays locked because the patch always re-emits it. Rejected: per diff hunk, because one anomaly can touch several hunks and a hunk can mix two anomalies.
- **Differs from the target:** not built, kept out of this PR: the health table picker, the CrumbBar stepper Pick · Check · Findings · Changes · Write, the seven check rows, the finding detail, `f`/`o`/`e`, `a` all/none, change numbers on diff lines, the line delta in the bar, `n` next milestone, the saved previous description, explicit keys instead of "any key". The `Stale` result says to check again; there is no `r` re-check on it yet.
- **Review round 1:** `r` after a failed write re-reads the issues and goes back through Findings, so the write is armed again (⏎ ⏎); it never re-sends the write. Only key presses count (a key release no longer commits). PgUp/PgDn disarm too, so `any key disarm` is true. When the patch changes nothing the footer drops `Enter arm write`, and the layout row is not listed (nor counted) when the layout changes nothing. A skipped `references unknown issue` row keeps its original line byte for byte, because its title is not in the fetched issues. Round 1 rejected keeping the picks; round 2 reversed that (below).
- **Review round 2:** `r` re-reads the issues only; the milestone it holds is the one the failed write used (the real fetch never re-reads it, and the write's own stale guard reads the live description again). The retry keeps the fixes the user skipped (`kept_skips`, matched by anomaly, for the same milestone only): before, every row came back accepted and a skipped fix could be written after ⏎ ⏎. A fix that no longer applies drops out; a new one starts accepted. The Result line says `review the changes again (your skips are kept)`, the footer says `r review again`. The Blocked footer keeps `↑/↓` and `Space`: Space is the only way out after skipping every row. A skipped `references unknown issue` row keeps its original line for every bullet form `parse_graph` reads (`•` and `-`), and the search stays inside the graph section.
- **Source:** #1283.

## 2026-12-02 — The Landing `w` Link chart shows `not measured` in place of formula numbers

- **What:** after `w`, the Link panel on Home keeps its state and sample lines (`state`, `sample`) and shows `not measured` where the down, top-down, up and top-up values were. `network_rates(tick)`, its peak tracking and `NetworkRates` are removed, so no synthetic source is left in `screens/landing/`. Standby still reads `press [w] measure`. The Internet wave is unchanged: it draws fixed sample shapes, not numbers.
- **Why:** #1609: the owner's rule is never to show synthetic numbers as real. The Network screen already says `not measured` (#1604, #1491), so Home uses the same words.
- **Section:** the flow-map node `start.network` in `docs/design-system/index.html` (Internet panel `w measure`).
- **Differs from the target:** the target and the 2026-12-01 Network diagnostics entry above describe the Landing `w` chart as drawing numbers from `network_rates(tick)`. That formula is gone, so the chart shows `not measured` and no value until a real throughput source exists. Rejected: removing the chart (the design keeps the frame) and wiring a probe here (the #1610 probe measures latency and auth, not throughput).
- **Source:** #1609.

## 2026-12-02 — `money()` prints a negative amount as `$0.00`, not as a minus sign

- **What:** `ds::money::money` runs every amount through `sanitize_cost`, which turns a negative, NaN or infinite value into `0.0`. So `-3.5` prints `$0.00`, the same as a real zero. `-0.0` prints `$0.00` too. A value under one cent prints `<$0.01`, and `None` prints `$?`.
- **Why:** a negative cost only comes from bad data, not from a real spend. The issue says refunds are not tracked; that premise was not checked here. The issue says a minus sign confuses non-technical users; that was not measured here. Clamping keeps a bad value off the screen, and spend is never negative, so the screen has no minus case to explain.
- **Section:** `§02.14` money.
- **ADR (keep `$0.00` for negatives):** the screen states spend, and spend is never negative. The clamp is the one place that decides it, so every screen agrees. Rejected: `-$1.23`, because a negative total on a cost screen confuses non-technical users and no real case of it is known. Disagree if a negative total can be real (a tracked refund); then the decision needs a new entry.
- **Differs from the target:** none. The target shows only positive amounts.
- **Source:** #1616 (from the #1490 review).

## 2026-12-02 — Cost shows the quota windows from the live quota refresh; Compact is a one-line strip, and an off or missing window is never 0%

- **What:** `quota_panel::draw` (`screens/dashboard/quota_panel.rs`) sits under the Budget panel in Cost. Wide and Regular show a bordered `Quota windows` panel: per provider, 5-hour, 7-day and Sonnet 7-day rows with a `ds::gauge` bar, the percent, the reset countdown and the pace glyph (`→ ↑ ↓`, from `quota::badge`). Compact (under 100 columns) shows a borderless strip, one line per provider with the three windows inline (`Quota claude · 5h 90% ↻2h30m ↓ · 7d 30% ↻4d0h → · S7d —`). Data is `App::quota_providers()`, the windows the refresh already holds; the panel never fetches while drawing. With `[quota] enabled = false` it says `Quota is off` and names the setting. A provider with no data says `not measured`; a window the provider did not report says `not reported` (Compact: `—`). A stale window is drawn muted and the title or line says `stale`. The panel shows no age, because `ProviderWindows` carries no fetch time.
- **Why:** #1497: the Cost view had no quota numbers, so an operator could not see the 5-hour or 7-day limit next to spend. The owner's rule is no synthetic numbers, so missing data is shown as missing.
- **Section:** `§02.14 Usage: cost, tokens and TurboQuant`, "Quota windows usage::quota_panel" in Screen components.
- **Differs from the target:** (1) Compact is a one-line strip per provider, not the 2-line budget and quota strip the design names; the budget keeps its own rows, and a 2-line strip would cut the spend list to one row at 80x24. (2) The routing-state line (model and provider routing) is not built. (3) No age is shown for a stale fetch, only the word `stale`, because the data does not carry a fetch time.
- **Rejected:** a fetch time added to `ProviderWindows` to show the age (a core type change, not needed for this Done-when); a bordered panel on Compact (it costs two rows and cut the spend list to one row at 80x24).
- **Source:** #1497.

## 2026-12-02 — Network diagnostics runs a real `gh` probe off the UI thread and shows reachability, latency and auth

- **What:** opening `TuiMode::Network` builds the screen in `measuring` and queues `TuiCommand::RunNetworkProbe`. The command runs `NetworkProbe::measure` on the blocking pool; the result comes back as `TuiDataEvent::NetworkProbed` and is set on the screen once. The real probe (`screens/network/probe.rs`, `GhProbe`) runs `gh api rate_limit` with a 10 s limit. Rows: `Reachability` (`reached` / `not reached`), `gh round trip` (`<n> ms`), `Auth` (`signed in` / `not signed in` / `unknown`); a value that was not measured says `not measured`. A probe failure shows `not measured` on every row and a `Why: <first line>` reason. A successful probe also calls `note_gh_auth_ok`.
- **Why:** #1610: the screen always said `not measured` because the app passed `NoProbe`. The owner's rule is to show only what was measured.
- **Section:** the flow-map node `start.network` in `docs/design-system/index.html` (palette entry Network diagnostics). The design has no row layout for this screen.
- **Differs from the target:** the timed value is the whole `gh api` round trip, so it includes starting `gh`; the row is labeled `gh round trip`, not `Latency`, so it does not claim pure network latency. A timeout counts as `not reached`; an auth error says `not signed in` and leaves reachability and latency `not measured`, even when GitHub answered with 401. Rejected: an async trait (the sync trait stays the seam and fakes stay simple); blocking in `NetworkScreen::new` (freezes the UI); a direct HTTP call (`maestro-tui` has no HTTP client and gh already holds the auth).
- **Source:** #1610.

## 2026-12-03 — Input highlight engine: mentions share the issue-ref token, markers stay visible

- **What:** `widgets::input::highlight` styles input text at render time: `#NNN` and `@name` both in `accent_identifier` + bold; markdown markers (`**`, `*`, `` ` ``, `[`, `](url)`) stay in the text in `text_muted`; bold, italic, code, heading, link and list marker reuse the `markdown.rs` colors (`accent_warning` code, `accent_info` heading and link, `text_secondary` list marker). Code spans are always literal, even with the markdown layer off.
- **Why:** #964: one reusable engine for every input. The stored text stays raw, so the input must show every character the user typed; hiding markers would move the cursor off the text.
- **Section:** the Input widget rows of `docs/tui-design-system.md` (Text input). The target design names `#123` in `accent_identifier` (#1231) but has no token for mentions.
- **Rejected:** a new theme token for mentions (no design asks for one; mentions and refs are both identifiers); a markdown parser (`pulldown-cmark`) for input lines (it drops the markers, so the cursor would not line up).
- **Source:** #964.

## 2026-12-03 — Interaction composer moves to the canonical `Input`; the streaming lock stays until #1293

- **What:** the Interaction composer is `Input::multi_line` with `clipboard(true)` and `HighlightSet::ALL`. It wraps long lines and scrolls to the caret (`widgets::input::render`) instead of clipping one row per logical line. The empty-state hint keeps its text and now uses the Input placeholder token `text_muted` (was `text_secondary`). Bracketed paste and `⌃V` type into it only when a key would (Idle, no modal, overlay, teardown or end banner). `⌃V` with an image on the clipboard saves a temp PNG and inserts nothing (the #966 read gap, now live on this screen). The screen implements `Screen::focused_input`, but the `⌃K` palette cannot copy the composer today: the screen is always `InputMode::Insert`, so `⌃K` goes to the editor and the palette never opens — the same gate the #1648 entry records. `focused_input` is ready for when that rule changes. While a turn streams, input stays locked as before.
- **Why:** #970: one editing engine for every input (#963). The lock is kept on purpose: this issue changes the widget, not the behavior.
- **Section:** `§02.21 Interaction` composer. The target keeps the composer usable while the agent works and queues one message; that is #1293, blocked by this issue.
- **Rejected:** dropping the lock here (it is #1293's queue design, and the lock tests are the regression net); keeping the old `text_secondary` placeholder through a screen-local empty check (a second placeholder path next to the Input's own).
- **Source:** #970.

## 2026-12-03 — Run prompt: `⏎` is a newline, `⌃S` opens the launch dialog, Run settings strip, draft kept on `Esc`

- **What:** in the composer `⏎` (any modifier) and `⌃J` insert a newline; nothing in the editor launches. `⌃S` opens the shared launch dialog in a prompt flavour (`LaunchDialog::for_prompt`): the prompt read-only, focus on Mode, `⏎` launches, `Esc` goes back with the text kept. An empty prompt opens nothing and the status line says `Type a prompt first`. `⌃Z` undoes. The `Produce PR` / `Interaction` checkboxes and the hidden `⌃U` toggle are gone: one Run settings stop (Issue, Mode; Agent, Where, Cost stated) with `mode: LaunchMode` and `link: IssueLink`. A launch hands images to the session with `Session::with_image_paths` (the pool copies them into the worktree) instead of `[Attached image: …]` text. `Esc` stores the text on `App::prompt_draft`; the next visit restores it and says `Draft restored`.
- **Why:** #1271: the most-pressed key spawned a paid agent with no cost, mode or worktree on screen (§02.10 audit 1, 3, 4, 5, 7).
- **Section:** `§02.10 Run a prompt (composer)`.
- **ADR (`⌃S`, not `⌃⏎`):** without keyboard enhancement flags `⌃⏎` and `⇧⏎` arrive as a plain `⏎` in most terminals, so they cannot be the launch key. `⌃S` is delivered in raw mode, has no editor binding, and only opens a dialog that shows cost, mode and worktree. Rejected: `⌃⏎` (indistinguishable from `⏎` on most terminals); keeping `⏎` as submit with a confirm (the confirm would be pressed by habit).
- **Differs from the target:** (1) the Attachments list keeps its 8-row panel; chips, Recent prompts, the History list and the Context strip are not built. (2) The Issue row offers `mention only` / `one PR closes …`, not `run as #n` (that is an issue session, a launch path change). (3) Mode is passed as `produce_pr`/`interaction`, but `TuiCommand::LaunchPromptSession` and the unified path still do not apply them to the session (audit 2, unchanged). So the strip and the dialog's MODE header say `not applied to prompt sessions yet` instead of the consequence line. Follow-up for the owner: pass the two flags into the prompt session (§02.10 Implementation). (4) `⌃Z` is mapped by the screen to the editor's own undo key (`⌃U` in `ratatui-textarea`), which `⌃U` now also reaches; removing a chip is not undoable (no chips). (5) The CrumbBar `draft saved 4s ago` is a status line `Draft restored` on return. (6) The draft keeps the text only, not the attached images. (7) Focus follows the design order (Composer → Run settings → Attachments), but the Attachments stop stays when the list is empty, because `a` (add a path) is only reachable from it.
- **Source:** #1271.

## 2026-12-04 — Run prompt Mode is applied to prompt and one-PR sessions

- **What:** the Run settings Mode now reaches the queued session. `launch_prompt_session` and the one-PR (`UnifiedIssues`) path set `Session.produce_pr` and `Session.session_mode` (`SessionMode::from(interaction)`) through `app::helpers::with_launch_flags`. `PROMPT_MODE_NOT_APPLIED` is gone: the strip's Mode row shows the consequence line (`LaunchMode::consequence`, muted) and the prompt dialog's MODE header says `↑↓ choose`.
- **Why:** #1662 closes item (3) of the 2026-12-03 Run prompt entry (§02.10 audit 2).
- **Section:** `§02.10 Run a prompt (composer)`.
- **Differs from the target:** a Chat mode marks the session Interactive (kept alive, no completion gates) but does not open the Interaction screen. The chat transport is keyed by issue number, so an issue-less prompt session has no turn route yet; the one-PR session can be rejoined through its first issue.
- **Rejected:** routing Chat modes through `open_interaction_session` (it needs an issue number and creates its own worktree; a different launch path).
- **Source:** #1662.

## 2026-12-04 — ⌃V with an image on a text-only Input shows a notice; one-PR launch keeps images

- **What:** `Input` reads the clipboard through a text-only read (`ClipboardProvider::read_text`): text first, then only a check for an image, so nothing is saved to `maestro-clips`. An image sets `Input::notice` (`image paste not supported here`), drawn right-aligned in `accent_warning` on the field's last row until the next key or paste. `UnifiedSessionConfig.image_paths` carries the Run prompt's attached images to the one-PR session (`Session::with_image_paths`), like a single prompt launch.
- **Why:** #1663: on the Interaction composer an image ⌃V left a temp PNG behind and inserted nothing silently; a one-PR launch dropped the attached images.
- **Section:** canonical `Input` (§ text input); `§02.10 Run a prompt (composer)`.
- **Rejected:** a toast (the Interaction screen has no toast layer, and the notice belongs to the field that was pasted into); attaching the image to the Interaction turn (out of scope for #1663).
- **Source:** #1663.

## 2026-12-04 — Interaction composer stays live mid-turn; `⏎` queues one message

- **What:** while a turn streams, the Interaction composer takes typing, newline and paste. `⏎` moves the text into the one waiting message; a second `⏎` appends to it on a new line. The input title says `Message (⠋ agent responding…) · QUEUED` while a message waits. The app sends it once, only when the turn is idle, ended on a real result line, and the conversation id is bound. A crashed turn (synthetic `Completed` with the `turn_no_result` marker) keeps the queue; the next `⏎` on the idle composer sends it first, then any new text. `Ctrl+P` mid-turn is never queued: the title adds `Ctrl+P waits for the turn to end` until the next turn starts.
- **Why:** #1665 (split from #1293): typed text was dropped while a turn ran, and the three #1660 judge findings (id bind race, synthetic `Completed` after a crash, `run` that never returns) made a send on `TurnFinished` unsafe.
- **Section:** `§02.21 Interaction` composer, audit row 6 and the "Sending while the agent is mid-turn" guard.
- **Differs from the target:** (1) the queue key is `⏎`, not `⌃S`: `⏎` is still this screen's send key, and moving send to `⌃S` is a keymap change outside #1665. (2) The QUEUED chip is a title note, not a chip above the box; the queued text itself is not shown. (3) No `⌃Z` unqueue: `⌃G` clears only the editor. (4) A provider that never binds a conversation id (codex, opencode, qwen today) keeps the queue after the turn, so `⏎` sends it by hand. (5) `⌃P` keeps sending at once in Idle (unchanged); the target's "put the prompt in the composer" is not built. Rejected: sending on `TurnFinished` (races the id bind, sends after a crash); waiting for `run` to return (a lingering background child, #1139, freezes the chat).
- **Source:** #1665.

## 2026-12-04 — Settings opens from Home (`S`) and from the palette

- **What:** Home gets `S  Settings` in the INSIGHT group (`MENU_ITEMS` entry + `ACTION_GROUPS`), so its help lists it too. The ⌃K entry that opens Settings reads `Settings (session-complete modal)`. The landing welcome menu now has 12 rows, so at 60x20 its big header hides (as below 60 columns) to keep the footer inside the area.
- **Why:** #1678: Home had no key and no palette entry named Settings; only the Dashboard's `S` opened it.
- **Section:** `§02` Home Actions; ⌃K palette.
- **Rejected:** a second Home key table for Settings (the two tables would drift again; `home_key_tables_in_sync` pins one source); a new palette command next to `CompleteModal` (both open Settings, so one entry is enough).
- **Source:** #1678.

## 2026-12-06 — PRD goal row and Settings add-entry modal edit with the canonical `Input`

- **What:** (1) The PRD new goal / non-goal row draws the canonical `Input` through `widgets::input::render` after a `  + ` marker (`screens/prd/edit_row.rs`). The terminal cursor sits where the next key lands; the fake `_` at the end is gone, and the typed text uses `text_primary` (the marker keeps the warning colour and bold). (2) Bracketed paste reaches both fields in the running app: `prd_dispatch` sends `Event::Paste` to the open edit buffer, and `SettingsScreen` sends it through `WidgetKind::handle_paste` to the DynamicMap / DynamicRows add-entry modal. (3) While the PRD edit buffer is open, `o` and `R` type into it instead of opening the explore panel or the reset confirm. (4) The add-entry modal behaves a little differently: a non-ASCII char now enters the buffer and is refused on `⏎` by the same `validate_identifier` (before, it was dropped as typed); `←`/`→` clear the inline error, because `Input::input` reports cursor moves as changes; Home/End, word-jump, Tab and the TextArea `⌃` editing keys now reach the editor.
- **Why:** #972 moves these fields to `Input` so arrows, mid-string edit and paste work. Once arrows moved the real cursor, the fake end cursor lied about where text lands. Paste was wired only in tests; the run loop sends it to `App::handle_paste`, which the PRD and Settings screens dropped. `o`/`R` were screen keys checked before the edit buffer.
- **Section:** `§02.5 PRD` (Goals / Non-Goals edit row); `§02` Settings, Providers and completion-gates add-entry modal.
- **Rejected:** keeping the `_` and moving it inside the string (still a hand-rolled cursor, which the text-input rule forbids); filtering non-ASCII keys before `Input` (a second key filter next to the editor; `validate_identifier` already refuses the id with a clear message); routing paste into the Settings `TextInput` fields too (that widget moves to `Input` in #1725).
- **Source:** #972.

## 2026-12-06 — Settings schema text fields edit with the canonical `Input`

- **What:** (1) `WidgetKind::TextInput` now holds `TextField` (`widgets/text_field.rs`): the label, an `Input::single_line`, and the same `editing` / `read_only` flags. Enter starts and ends the edit, Esc ends it, as before. (2) While editing, the row draws `label: ` and then the canonical `Input` through `widgets::input::render`: the text is `text_primary` on the normal background and the terminal cursor sits where the next key lands. The old green fill (`selection_fg` on `accent_success`) and the reversed fake cursor cell are gone. The row out of edit mode is unchanged. (3) Bracketed paste reaches the field being edited through `App::handle_paste` → `SettingsScreen` → `WidgetKind::handle_paste`; newlines collapse to a space. (4) The editor keys are the `Input` keys: word-jump and the TextArea `⌃`/`Alt` editing chords now reach the field, where the old widget typed the bare letter of any chord. A non-ASCII char is typed as a char; the old byte-index cursor could split it. Settings keys never fire while a field is edited: the screen sends every key to the widget first (`active_widget_needs_insert`), as before. (5) Multi-line values: the field is single-line, so the `Input` holds the value with each newline (`\n`, `\r\n`, `\r`, U+2028, U+2029) collapsed to a space. Until the user edits the field, `value()` returns the loaded string byte for byte, so a sync or save caused by another field never rewrites a multi-line `guardrail_prompt`, `modes.<id>.system_prompt` or team `prompt_addendum`. A cursor move is not an edit. The first real edit (typing, paste, delete) saves the flattened single-line text: this field cannot show or keep line breaks, and a multi-line editor for prompts is a separate change.
- **Why:** #1725 (split from #972): the schema fields were the last Settings text fields on the hand-rolled `TextInput`; next to the add-entry modal they had a second, weaker editing behaviour and dropped paste.
- **Section:** `§02` Settings, schema rows.
- **Rejected:** keeping the green fill behind `Input` (a second edit look next to the add-entry modal and the PRD row, which both draw plain `Input`); rewriting `TextInput` in place (its file is the one #973 deletes, and it would keep a hand-rolled file on the allowlist); flattening the value on load (a save caused by another field would rewrite a prompt the user never touched); changing the shared `Input` to keep newlines in single-line mode (every other single-line site relies on the collapse).
- **Source:** #1725.

## 2026-12-07 — Settings writes an absent `[agents.*]` / `[modes.*]` / `[teams.*]` entry key only once the user touches it

- **What:** (1) An entry loaded from `maestro.toml` remembers which keys were absent. Such a key stays out of the saved file while the user has not changed its widget. The first change (a key that makes the widget report `Changed`, through `EntryState::field_input` / `field_paste`) marks the field touched, and from then on the chosen value is written, even when it ends on the value the widget showed at first (for example `permission_mode` plan → default writes `default`). A key present at load is always written as it is. (2) Optional entry fields (`OptionalString` / `OptionalStringList`, as in #1728) leave out an empty value, so clearing a field removes the key. (3) Entries created with the Add modal start touched and keep writing their defaults, so `kind` is always written. (4) A cancelled bypass on an agent or mode whose `permission_mode` is not in the saved config puts the field back to untouched, so nothing is written.
- **Why:** #1729: a no-edit sync wrote every entry widget back, so absent fields came back as `""`, `permission_mode = "default"`, `transport = "headless"`, `num_ctx = 0` or `primitive = "pipeline"`, and the config looked dirty. Some absent keys do not mean the shown default: an absent `permission_mode` inherits `[sessions].permission_mode` (agents) or the pool's mode (modes), and an absent team `primitive` inherits through `extends`. So a choice the user makes must be written even when it equals the shown value, or the user could never pin `default` or `pipeline`.
- **Known gap (accepted by the owner):** an untouched absent `permission_mode` or `primitive` still *shows* the built value (`default`, `pipeline`) while the runtime inherits another one. A possible follow-up is an explicit "(inherit)" choice in those dropdowns.
- **Section:** `§02` Settings, Providers, Modes and Teams entry editors.
- **Rejected:** (A) omit a key while its widget equals the built value: picking `default` or `pipeline` again was never written, so the user could not pin them and the agent kept a possibly more permissive session mode; (B) always write every widget (today's behaviour): turns `None` into `""` and silently pins inherited values on every save; (D) an "inherit" option in each dropdown now: changes the widgets and the schema for every optional enum, larger than #1729; a string-only fix that pins `permission_mode` / `transport` / `num_ctx` in the test fixture (every real agent would still get them written).
- **Source:** #1729.

## 2026-12-07 — Project Stats "Recent activity" empty hint names a key Stats handles

- **What:** the empty state now says `[Esc] to go back and launch one` instead of `Press [r] to launch one.`. Only that line changes (snapshot `text_fit_stats_80x24`). A test reads every `Press [<key>]` hint the Stats screen draws and checks the screen really handles that key.
- **Why:** #1691. Stats never bound `r`, so the hint pointed at a dead key. `Esc` returns `Pop`, which goes back to the previous screen (usually Home or Dashboard, where a session can be launched).
- **Section:** `§02.4` Project stats, audit finding 8.
- **Differs from the target:** the target removes the Recent activity box and makes `r` a read-only Refresh key that replaces this hint. Not done here: binding `r` is a keymap change for its own issue, and removing the box changes the layout. Until then the box stays with a truthful hint.
- **Rejected:** binding `r` to launch a session from Stats (duplicates Home on a read-only screen); removing the box now (layout change beyond #1691).
- **Source:** #1691.

## 2026-12-07 — Review PRs shows every PR's state, groups earlier maestro PRs apart, and Merge refuses a PR no session wrote

- **What:** (1) Every list row shows its state after the CI word: `conflict` for `mergeStateStatus` `DIRTY`, `changes requested` for that review decision. A long title is cut with `...` so the CI word, the state and the diff stay inside 80 columns. (2) A PR with no session that is same-repo and titled `[Maestro]` groups under a new header `From maestro (stale)`, between Waiting on CI and From others. (3) `M` refuses a PR that is not maestro's (fork, or no session has its number): the dialog and the detail `Merge:` line say `Blocked: not from a maestro session`. New snapshot `screen_snapshot_80x24`.
- **Why:** #1692. In a project with no running session every PR sat in From others; the user's own earlier `[Maestro]` PRs looked like other authors', and a conflicting one no longer read as needing attention. The issue states Merge is gated by #1608, but the code only gated grouping; `M` could merge a PR no session wrote once its checks were green.
- **Section:** `§02.12` Review PRs, list groups, list row, merge dialog.
- **ADR:** state as a row badge, not a group move. The 2026-12-02 decision (not maestro's → From others whatever its checks say) stays: a fork's red CI still does not read as the user's to act on. The `[Maestro]` prefix is title text anyone can write, so it only changes the header, never trust: merge needs a session.
- **Rejected:** moving a no-session PR with a conflict or failed check into Needs you (an earlier run of this task did; it reverses the 2026-12-02 decision and pulls fork PRs into Needs you); checking the PR author against the signed-in `gh` user (needs a new `gh api user` call and still trusts any PR that user opened by hand); letting a stale `[Maestro]` PR merge (the title proves nothing, #1608).
- **Differs from the target:** the target list has separate review and merge-state columns; here they are words after the CI word. The target has no stale-maestro group.
- **Source:** #1692.

## 2026-12-07 — Settings TurboQuant `enabled` help line names the new-project default first

- **What:** the help for `turboquant.enabled` now starts with `new projects: on (maestro init)`, then the old text. At 80x24 the row reads `TurboQuant Enabled · default false · new projects: on (ma`, so both defaults are on screen. `draw_schema_help` is unchanged (one line, cut at the pane edge). New snapshot `settings_turboquant_default_text_80x24`; a render test ties `default false` to `TurboQuantConfig::default()` and `new projects: on` to the `maestro init` template.
- **Why:** #1700. The row only said `default false` while `maestro init` writes `enabled = true` and the README says "on by default for new projects". At 80x24 the content pane is 59 columns and the label plus default take 39, so text added at the end of the help was never seen.
- **Section:** `§02` Settings, schema row help line (#1278).
- **Rejected:** appending the explanation to the end of the help (cut off at 80 and 120 columns); wrapping the help line for every row (changes row heights and every Settings snapshot for one field); a new schema field for a second default (touches every `FieldSchema` literal); changing the default itself (out of scope).
- **Source:** #1700.

## 2026-12-07 — Launch dialog button row names the launch key for the current focus

- **What:** the button row reads `⌃S Launch` while Instructions has focus and `⏎ Launch` only when Mode has focus (with `n` sessions, `⌃S Launch n` / `⏎ Launch n`). A locked dialog drops the dimmed `⏎ launch` and keeps only `⊘ locked: <reason>` and `Esc cancel`.
- **Why:** #1681. `Enter` is a newline in Instructions (footer `⌃S Launch   Enter New line`), but the row still said `⏎ Launch`; a user who pressed it inserted a newline. Footer and row now name the same key for each focus. A locked dialog accepts no launch key, so it names none (target: "Locked states … never accept `⏎`").
- **Section:** `§02.8` Issues browser, "Launch dialog `widgets::launch_dialog` shared", button row.
- **Rejected:** showing both keys on the row (`⏎/⌃S Launch`: wrong in Instructions, where `⏎` is a newline); keeping a dimmed launch key on the locked row (it names a key that does nothing).
- **Source:** #1681.


## 2026-12-07 — Dashboard Run Prompt is `z` and Review PRs is `b`, so `p` and `r` mean one thing across Home and the Dashboard

- **What:** the Dashboard launcher letters move: Run Prompt `r` → `z` (`RUN_PROMPT_KEY` in `screens/home/mod.rs`; the `[z]` hints are built from it), Review PRs `p` → `b`. Home keeps `p` PRD and `r` Roadmap; on the Dashboard `p` and `r` now open nothing. `screens/home/letters_tests.rs` presses every letter through `dispatch_to_active_screen` on Home and on the Dashboard (Ops, a PR row, Deps): a letter bound on both must do the same thing unless listed (`a`, `i`, `m`, `t`, with reasons), no reserved letter (`w` `v` `r` `p`) may open a screen on the Dashboard, and every drawn `[x]` hint must name a key that answers there. It guards these two screens only.
- **Why:** #1698. The same letter opened PRD on Home and Review PRs on the Dashboard (`r`: Roadmap vs Compose Prompt), and the Dashboard hints still said `[r]`. The issue's Expected names the Dashboard letters as the ones that differ, so the Dashboard moves. Council 2026-12-07 split between a free letter (A) and palette-only (B); the owner picked A, `z` (plain `z` is unbound everywhere; `⌃Z` is a different chord).
- **Section:** `§02` Dashboard keymap (launcher letters, "removed" row); flow map data. The target removes these launcher letters and gives `r` (retry gates) and `p` (pause selected) new meanings; that is not built, so the letters move to free keys for now.
- **Rejected:** palette-only Run Prompt (B, council option; the owner picked A); `y` (clashes with the confirm "yes"); `w` `v` `r` `p` (the target keeps them: `w` session switcher on every screen, `v` gate output, `r` retry gates, `p` pause); `x` (Shift-twin of `X` kill); `P` (no new Uppercase on the Dashboard except `X` and `D`). Learning: `LandingScreen::handle_input` (with Home's old `w` "measure network") was dead code, since `TuiMode::Landing` routes to Mission Control; a test proved it through `handle_key`, and this PR deletes those key arms (`home_keys_never_need_the_landing_screen` pins the routing).
- **Source:** #1698.

## 2026-12-07 — Roadmap, PRD, Settings and PR Review rows end with `…` at 80 columns, never a silent cut

- **What:** (1) The Roadmap hint box uses the PRD `fit_hints`: it keeps the leading hints that fit and drops the rest whole (`… [/] filter label`, no `[a] filter`). (2) The PRD welcome line ends with `…` (`screens::landing::draw::ellipsize`). (3) `draw_schema_help` fits the Settings help line with `ds::fit::ellipsize_line`, so a clipped help ends with `…`; this replaces the 2026-12-07 #1700 note "cut at the pane edge". (4) A PR Review list row still cuts the title first (#1692); a row too wide even then (a very long author) ends with `…`. Snapshots updated: Roadmap (4), PRD (2), Settings help rows (9).
- **Why:** #1688. At 80 columns these rows were cut mid-word with no mark (`[a] filter`, `[n] add`, `Maximum simultaneous heavy`), against the #1399 rule "no text cut without `…`".
- **Section:** `§02` Roadmap and PRD hint rows, Settings schema row help line (#1278), `§02.12` Review PRs list row.
- **Rejected:** wrapping the hint and help lines (changes box and row heights on every screen); shorter hint words per width (a second hint list to keep in sync with the keymap); an `…` on the Roadmap hint row (it cuts a key mid-word; dropping whole hints matches the PRD row from #1399).
- **Source:** #1688.

## 2026-12-07 — Kill and End chat dialogs list uncommitted files as kept, saved locally as WIP

- **What:** the Kill dialog (`X`) and Stop › Kill no longer list uncommitted files as lost. With N > 0 they read `kept   N uncommitted files, saved locally, not pushed`, the branch row reads `kept   branch <name>, with the WIP commit` (it was `gone   the worktree and branch <name>` when the branch had no commit of its own), and the `lost` row keeps only `the turn in progress` (`nothing` when no agent runs). The count and the `count unknown` rows are unchanged. The End chat dialog drops `lost   local branch <b>` and `lost   unpushed commits, uncommitted files` for `kept   local branch <b> if it has new commits` and `kept   uncommitted files, as a local WIP commit, not pushed`. After quit, a System turn and the activity log say "saved N uncommitted files locally on <branch>, not pushed — run `git push -u origin <branch>` to share"; the removal line says `branch <b> kept with the WIP commit` or `deleted unless it has its own commits`. Snapshots `kill_confirm_lost_row`, both `interaction_quit_modal*`, `quit_teardown_success` and `interaction_lifecycle_log_sequence_full_session` changed.
- **Why:** #1746. Teardown and every session end now commit uncommitted files as a local WIP commit before a worktree goes, and never delete a branch holding commits no other ref has; when the commit fails, the worktree stays and the activity log warns `kept worktree <path>: could not save (<reason>)`. A row saying the files or the branch are lost would no longer match what Kill does (#1469: what the dialog says is what teardown does).
- **ADR:** WIP saves are local only; push is the user's call (council 2026-12-07). The commit reuses the canonical WIP backup subject, so a reused worktree has it amended away by the completion pipeline. A second save on a branch whose HEAD is already a local-only WIP commit amends it, so there is never a stack of WIP commits the pipeline cannot amend away. A new run of the same issue that starts on a kept branch with a WIP commit at HEAD will fold it into its own push, so the session log and the activity log say first: "this branch has a local WIP commit from an earlier session; it will be included when this run pushes". `maestro clean` (orphans and `--stale`) prints the same "saved … not pushed — run `git push -u origin <branch>` to share" line, and so does Kill on a queued retry child. When the Kill dialog cannot count the uncommitted files, it reads `kept   any uncommitted files (count unknown), saved locally` and keeps the branch row (`with any WIP commit`).
- **Rejected:** auto-push of the WIP commit, and a scan-gated push (council 2026-12-07: the repo is public, and `redact_secrets` over-matches code and misses PEM keys); keeping the `lost` rows (now false); a row for the commit-failure case (the dialog opens before the commit is tried; the outcome lands in the activity log and the session log).
- **Section:** `§02` Dashboard kill confirm, run loop Stop dialog, interaction quit confirm and teardown lines.
- **Source:** #1746.

## 2026-12-11 — A user's Kill on a queue item skips it: the run moves on with no retry / skip / abort card

- **What:** when the running queue item's session ends `Killed` by the user's confirmed Kill (last transition `UserKill`), `settle_queue_item` settles it as failed (ledger `session_terminal … failed`) and applies Skip at once, so the next planned issue launches and the last one writes `run_end`. Every other stop still shows the decision card: the file-conflict policy's kill (`ConflictPolicy`), a `Retrying` parent ended by its own finalize (`RetryTriggered`), and `n` at the pre-spawn budget gate (now recorded as `BudgetCap`), as do all other failures. A Kill on a session that is already `Retrying` (its auto-retry started) kills that retry too, and the activity log says so under the retry's label: `Retry N stopped with the killed session`. A worktree stays while another live session on the same slug runs in it. The Kill dialog on such a `Retrying` parent says it before `⏎`: `gone   1 retry: it stops with this session` (or `N retries: they stop …`), and the `other` row no longer counts those retries as running on.
- **Why:** #1753. After a confirmed Kill the queue waited on a card the user never saw from the Work list, so #14 never started and the ledger had no `run_end`; the typed Kill already says "stop this issue". Stops the user did not type keep the card, because no one decided anything yet.
- **Section:** `§02` run loop decision card and Dashboard kill confirm.
- **Rejected:** keeping the card after a user Kill (asks a second time what the typed confirm already said); skipping on any `Killed` status (an automatic stop would skip with no one asked); stopping the whole run on Kill (that is Stop › Kill, a separate choice).
- **Source:** #1753.

## 2026-12-11 — The Dashboard pipeline stepper marks a step done only from session data

- **What:** `dashboard::rows::pipeline_stage(&Session)` still takes the current and failed step from the status, but each step before it is `✓` only with evidence. Gates: the pipeline moved past them (a `GatesPassed` transition, which only needs the required gates, so a failing optional gate does not hide it), or every gate result passed. Push: the new `Session.pushed`, set by the completion apply step on the session that pushed (found by the session id carried on the completion, not by issue number), or a recorded PR (a PR needs its branch pushed). PR: `Session::pr_in_work()` (`pr_number`, `pr_linked`, or the CI / conflict fix context's PR). CI: the new `Session.ci_passed`, set by the CI poller on every session of the PR when its checks pass (it drops the checks then) and cleared when a session pushes to that PR again. Both fields are `serde(default)`; the owner approved both state-format changes on 2026-12-11. A step with no evidence is `○` through the new `ds::stepper::Steps::skipped`. A finished prompt session reads `✓ run ─ ○ gates ─ ○ push ─ ○ PR ─ ○ CI`. A flow that is over collapses (below 100 columns) to the glyph track alone, `PIPELINE  ✓○○○○`, where it read `Step 6/5 ·`. The session screen header uses the same function, so the two cannot drift.
- **Why:** #1757. `Completed` mapped to "every step done", so a prompt session with no gates, no push and no PR showed five green steps next to `○ no gate results yet`.
- **Section:** `§02.1` Dashboard pipeline stepper (`dashboard.pipeline` spec, stage mapping code), `§02.13` session screen header. The target maps the status alone; it did not foresee sessions that skip steps.
- **Rejected:** a `–` skipped glyph (a new glyph the stepper legend does not have; the issue accepts `○`); taking `✓ CI` from the live `ci_check_details` only (the poller removes a PR's checks once they pass, so a real green CI would go back to `○`); push from a recorded PR only (a session pushed with `auto_pr = false`, or a `NeedsPr` session whose PR create failed, would show `○ push`); gates only when every result passed (a failing optional gate would hide a gates step the pipeline passed); marking by `find_by_issue_mut` (after a CI fix, the original and the fix session share the issue number, so it can mark the wrong one).
- **Source:** #1757.

## 2026-12-11 — A pending PR row names its keys; `D D` drops it

- **What:** (1) On the Dashboard, `D` on a selected pending PR row is the proposed "drop a stopped pending PR" key, built on `ds::confirm::HoldToConfirm`: the first `D` arms (the detail panel swaps its `keys` line for the hold rows, `press D again to drop this PR from the queue`), a second `D` within 2 s (or a hold) drops the entry and saves the state at once, so it is not restored on the next start. Any other key cancels; `Esc` then only cancels. Every status can be dropped, not only `✗ stopped`. On any other row `D` still dismisses finished sessions. (2) One string, `pr_retry::pending_pr_keys`, says what a row offers: `⏎ ⏎ retry · D D drop` when a manual retry can still work (`AwaitingManualRetry` with manual retries left), else `D D drop`. The row tail shows it (it was `manual N/5`), the detail panel shows it on a `keys` line, the restore log line lists it per entry (`#135 (D D drop)`), and the footer on a pending PR row reads `Enter retry PR` (dropped when no retry) and `D drop PR`. `pr_lock_reason` is `None` exactly when the keys offer the retry. The detail header shows `manual N/5` only then. Snapshots `dashboard_regular` and `dashboard_wide` changed (the row tail; at 120 columns the branch is cut with `…`).
- **Why:** #1844. A `PermanentlyFailed` entry showed `manual 0/5` on its row, the restore line said "press ⏎ twice … to retry", and the panel said "re-run the issue from Home · ⏎ does nothing": three surfaces, three answers, and no key that removed it, so it came back on every start.
- **Section:** `§02.1` Dashboard keymap (`D`, marked proposed) and the PR pipeline row.
- **Rejected:** a TypedConfirm for the drop (dropping writes nothing to GitHub and the branch is kept; a typed word is for kills); keeping `manual N/5` on the row (it counts retries a stopped PR can never use); dropping only `✗ stopped` rows (an `AwaitingManualRetry` row whose error will not change would still have no way out); a new letter (the design already reserves `D` for this).
- **Source:** #1844.
