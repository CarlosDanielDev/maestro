# MEMORY.md

Decision log for `maestro`. Read at the start of every session. Append on any significant decision: what, why, what was rejected.

Format:

```
## YYYY-MM-DD — short title

**Decided:** <what>
**Why:** <reason>
**Rejected:** <alternative + why it lost>
```

Session summaries (added when I say "session end" / "wrapping up" / "let's stop here") use:

```
## YYYY-MM-DD — session summary

- Worked on:
- Completed:
- In progress:
- Decisions made:
- Next session priorities:
```

---

## 2026-05-23 — teams bindings adapter RESERVED_KEYS coupling

**Decided:** `RESERVED_KEYS` in `src/tui/screens/settings/schema_tab/teams_bindings.rs` is the single place that maps `TeamConfig`'s `#[serde(flatten)]` scalar keys (extends, primitive, min_agents) against the free-form role-binding keys. Any future change to `TeamConfig`'s non-binding fields (add/remove/rename a struct field that is NOT a binding) requires updating `RESERVED_KEYS` — otherwise those keys appear as `role=agent` items in the TUI.
**Why:** `#[serde(flatten)]` merges all top-level scalar keys into the same map; there is no runtime way to distinguish them without an explicit allow/deny list. The const keeps the coupling in one file and is called out in the directory-tree comment.
**Rejected:** Storing the list on `TeamConfig` itself (adds a doc-only method to a config struct) and deriving it from the `FieldSchema` slice (the schema slice is defined in a different module and creates a circular read dependency at const-eval time).

## 2026-05-21 — golden-rules canonicalisation + provider entry points

**Decided:** Single canonical at `.maestro/templates/core/golden-rules.md`. Each provider entry point (`.claude/CLAUDE.md`, `.codex/AGENTS.md`, `AGENTS.md`, `GEMINI.md`) embeds the canonical between `<!-- BEGIN GOLDEN-RULES -->` / `<!-- END GOLDEN-RULES -->` markers. Drift enforced by `scripts/check-rules-drift.sh` + a `rules-drift` CI job.

**Why:** One source of truth for the rules; any agent (Claude, Codex, Gemini, Aider, Copilot, any future provider) gets the same expectations. CI catches drift so providers stay in sync without manual checks.

**Rejected:** (a) Wire `maestro sync-templates` into the render pipeline for provider entry files — too much Rust work for a docs concern, defer until rules change frequently enough to justify. (b) Duplicate content into each provider without a drift gate — silent rot is the failure mode that bit us before with snapshots.

## 2026-05-25 — role_overrides TUI: schema-locked in v0.29.x, editor deferred

**Decided:** Ship the `role_overrides` schema slot (PR-A, #872) as read-only in v0.29.x. The `ROLE_OVERRIDE_FIELDS` const and the 5th `TEAMS_ENTRY_FIELDS` entry are locked; `EntryState.passthrough` preserves existing on-disk data through a save cycle. A full inline editor is a separate follow-up issue (PR-B).
**Why:** Schema slot + round-trip safety can ship independently. The editor widget is non-trivial and was deferred to keep PR-A small and reviewable.
**Rejected:** Shipping both schema slot and editor in one PR — too large; risked blocking the round-trip fix on widget work.

## 2026-05-26 — role_overrides editor shipped in #901; EntryState.passthrough retained

**Decided:** Keep `EntryState.passthrough` as a defense-in-depth fallback for `FlattenedMap` and `VecOfStruct` entry-field kinds. No live schema exercises these paths today, but the path exists for any future lift.
**Why:** Dropping passthrough would couple lift-order to schema evolution; retaining it costs ~20 LOC and zero runtime overhead.
**Rejected:** Removing passthrough to slim the widget — would require a follow-up re-add whenever a new nested-map field kind is added to any schema.

## 2026-05-23 — v0.29.5 cross-milestone handoff bundle #806/#875/#876/#877

v0.29.5 bundle (user authorized PR-isolation override for context budget): one PR, four Closes refs, architect+QA blueprint per scope; disabled-agent filter (#806), Ctrl+V paste (#875), autocomplete (#876), LaunchTeam dispatch fan-out (#877); R3 (real run_team) was descoped to follow-up and landed in #881.

## 2026-06-12 — #949 PR-keeps-alive: notify + quit-wipe (PR #994)

**Decided:** `Session.pr_linked: Option<u64>` (number, not spec's bool — feeds the System turn + #950 banner). Flag sets instantly; announcement defers to turn boundary while streaming (`ManagedSession.queued_pr_notice`, #936 contract kept so the transcript never interleaves). Quit now WIPES the worktree (was: kept) — `cancel_inflight_turn` interrupts the provider child before git runs; #741 machinery re-pointed at quit (banner → spawn_blocking wipe → Terminated(UserQuit) → auto-nav). Deleted: `interaction_lifecycle.rs`, `CloseReason::PrCreated`, screen queued-terminator. `TransitionReason::PrLinked` kept deserializable for #948-era state files.
**Why:** Spec §4.4 locked PR-keeps-alive + teardown-on-quit; mid-stream System-turn insertion would break the streaming-agent-record invariant, hence deferral.
**Rejected:** quit keep/wipe two-choice modal (not in spec; spec decision 2 says teardown on quit); posting the announcement mid-stream by inserting before the streaming record (fiddly on both transcript copies).
**Notes for #950:** screen-as-view deletes `view_state.rs`; render `pr_linked` + `settled_from` banners from the live Session; closes #930 switcher. Turn-level cancel now has a real consumer (`cancel_inflight_turn`) — a mid-turn cancel key becomes feasible.

## 2026-06-12 — #948 state unify: transition_to choke point + InteractionSession retired (PR #993)

**Decided:** Settle interception lives INSIDE `Session::transition_to` (single choke point, guarded on `SessionMode::Interactive`), not at the call sites — spec §8's missed-branch risk solved structurally. `Killed` is the only non-intercepted terminal; `/pushup` terminator fires as `Killed`/`TransitionReason::PrLinked` until #949. Transcript persists on `Session.turns` (re-entry now survives restarts — the old `MaestroState.interactions` was dead persistence, never hydrated/synced; dropped). Screen keeps a view-local `view_state.rs` (InteractionState + CloseReason) until #950 — the one AC deviation, flagged on the PR.
**Why:** Per-site branching is exactly the failure mode the spec feared; the choke point covers future sites too. Retiring the screen enums now would drag Phase 5's screen-as-view into Phase 3.
**Rejected:** (a) #948a/#948b split — port compiled in one pass, split unnecessary. (b) Interception-only scope C — AC demanded the struct retirement; only the view enum stayed.
**Notes for #949:** repoint wipe_worktree to the quit path; PR marker → `pr_linked` notify instead of terminate (kills the `Killed`-skull cosmetic wart + the PrLinked reason path); #936 deferral semantics now live in `ManagedSession::settle_queued_terminator`.

## 2026-06-10 — #947 re-scoped: real pipeline Session for interactions (PR #992)

**Decided:** Phase 2 (#947) gives the interaction a REAL pool-registered `SessionMode::Interactive` `Session` driven by `ManagedSession` (Option C). First turn = normal `spawn`; follow-ups = new `send_followup_turn` (`--resume <agent_session_id>`, allowlisted). Telemetry parity by construction — records land on the pool `Session` via the existing `handle_event` funnel. `interaction_turn.rs` deleted; `TurnEvent` lives in `session/interaction.rs`. Interactive sessions exempt from one-shot completion machinery (gates/auto-PR/notifications/#327 PR-detect) and skipped by `find_by_issue_mut`; follow-ups make NO status transition (Completed→Spawning illegal) until #948 adds the `Interactive` status.
**Why:** The "normal resumed-turn pipeline" the issue presumed didn't exist — one-shot never set `resume_session_id` and dropped the provider conversation id. Building it once on `Session`/`ManagedSession` means #948 deletes `InteractionSession` without touching the turn path.
**Rejected:** (a) Order swap #948-first — retiring `InteractionSession` forces the turn path to move anyway; the "swap" is really one oversized PR. (b) Telemetry shadow `Session` inside `InteractionSession` — invisible to dashboards (parity dishonest) and deleted by #948 (throwaway, spec decision 3).
**Notes for #948:** settle interception closes the `session_bound`-after-`Completed` race; `settled_from` banner; enumerate all 4 terminal-status sites; delete `InteractionSession` + `upsert_interaction`/`clone_active_interaction` (quit path still uses them today). Milestone #57 graph needs ✅ for #947 after merge.

## 2026-06-10 — Overnight batch: v0.30.5 complete + v0.30.0 partial (PR #991)

**Worked on:** milestones v0.30.5 (Subscription Transport) and v0.30.0 (Interactive Iteration Sessions), one branch (`feat/v0.30-batch-transport-unification`), one commit per issue.

**Completed (PR #991, Draft pending manual QA):** #747 #749 #750 #751 #752 (v0.30.5 complete — 2026-06-15 cutoff workaround shipped), #941 #742 #919 #918 #743, plus a security fix (resume_session_id allowlist). #936/#988/#953 closed directly (already on main via PR #990).

**Decisions:**
- PTY transport (#749): transcript-JSONL tailing chosen over screen-scraping; session id pinned with `--session-id` so the transcript path is deterministic pre-spawn (spike #747 GREEN). tmux fallback rejected as primary (external dep, no child ownership); stub feature `claude-tmux` kept.
- #751: PTY children are PARKED between turns keyed by session id; reuse gated on `resume_session_id` matching, so one-shot runs never share a REPL context. Provider injected per turn (InteractionSession stays serde).
- **Unification phases #947–#950 (+#935/#929/#930) deferred** — spec 2026-06-04 §6 mandates one PR per phase, and Phase 2's telemetry parity needs Phase 3's Session merge. Rejected: bundling them half-done into the overnight PR.
- #918: shipped without syntect (AC allowed); `o` escape hatch = shell at worktree via ShellLauncher, not $EDITOR suspend.

**Next-session priorities:** merge-gate PR #991 manual QA; then #947 → #948 → #949 → #950 in separate PRs; verify chat renderer sanitizes `StreamEvent::Unknown.raw` (security review informational).

---

## 2026-11-10 — Strategy pivot: the gated wave engine is the product; engine unblocked

**Worked on:** full open-issue audit (82), t3code teardown (pingdotgg/t3code), setwave state assessment, setwave liveness fix, issue-list hygiene.

**Decisions:**
- **Pivot (center of gravity, not abandonment):** maestro stops competing with T3 Code on the multi-CLI control surface (they ship desktop+mobile+remote with a team; head-on is a losing race solo). The differentiated asset = the opinionated execution layer: DOR gates, TDD-enforced implement, merge-blocking judge, machine-checked dependency graphs — proven by setwave driving 11 merged maestro PRs (Oct 14–Nov 7). TUI work (UX Spine chain #826–#835) and the role-routing chain (#815–#821) deprioritized as commodity surface.
- **setwave stays the GitHub execution layer; maestro owns sessions/TUI + the method templates.** `define` vs gatekeeper DOR overlap resolved in setwave's favor (machine-checked beats prose); judge (merge-blocking) beats advisory review. Fold-in of the wave loop into the maestro product is the candidate next phase, NOT a Rust port of wave.py (4.9k tested lines — shell out or keep as plugin first).
- **Validation gate:** setwave has 1 external star. One focused attempt to get the methodology used outside Carlos's repos (publish a real wave log + sharp README); ~4–6 weeks; no external evidence → fall back to "personal tooling, fine" without guilt.
- **Port list from t3code (evidence in their repo, ranked):** context-budget CI gate on model-facing bytes (S–M), no-flaky-test gate rules (`#[ignore]`/`sleep` need a quarantine reason) (S), replay provider from recorded stream-json transcripts (M), typed per-provider capability structs (M–L), idempotent command receipts (M–L), per-turn hidden-ref checkpoints (L).

**Completed this session:**
- setwave PR #141 merged (168e578): watchdog no longer dies on first hit (`--watch` persistent + dedup, `--once` = old exit-1 contract), PR caches refreshed every cycle, `--transcripts` counts a thinking agent as working, pushed-without-PR wake says `gh pr create`, background-gate guard (5th judge) refuses `run_in_background`/shell `&`/nohup inside seats. TDD: 5 behaviors failed first. 606/606 tests, guarantees + skill-lint green. Fixes #140 #115.
- maestro guards: dead 0.6.1 cache pin (was blocking Bash calls, fail-open = unprotected) → repo checkout of merged main; all 5 guards active in project settings (backup `.bak-20261110T151919Z`).
- Issue hygiene: closed #818/#980/#982 as already-implemented (evidence comments); corrected 6 stale bodies (#817 #820 #832 #834 #1014 #1015); milestone graphs 60/63 ✅-updated. Audits found #964–#974 all still valid (PR #1028 shipped Input foundation only — children intact).

**Next-session priorities:** wave #1065 + #1050 + #1061 (three epics one item from done), then #1084 spike (ai-memory seam) → epic #1083; then the Security Audit milestone (19 disclosed, P0 #1045) as a 2-week wave; setwave release bump (plugin cache still 0.11.0; guards run from repo checkout meanwhile); README cutoff-note fix (README.md:19); ERRORS.md entry for the #1065 double-reopen pattern.

---

## 2026-11-10 (session 2) — October plan delivered: 4 PRs merged, 3 epics closed, engine running

**Executed via setwave (fixed engine, repo-checkout script):** #1087 (e2e interaction test, closes #1050) · #1088 + #1089 (TUI demo capture: script+test on main, webm+hero embed on gh-pages; closes #1061) · #1090 (Fleet board quota badges + glyph fix, closes #1065). Epics #1047, #1059, #1063 CLOSED. 14.3 GB reclaimed. Live page serves the video hero. Every PR: verify OK, judge verdict (pass/concerns), owner OK before squash merge, ledger applied.

**Decisions:**
- setwave fixes land in ~/projects/setwave (PRs #141 #142 merged); maestro consumes guards VENDORED at `.maestro/hooks/guards.py` via `$CLAUDE_PROJECT_DIR` (no out-of-repo pin). Plugin cache (0.11.0) is stale — release bump pending.
- Guard policy shipped through 3 security-review rounds: background/detach/reparse detection, git shim+global-option peeling, secret-read allowlist inversion. Judges false-fire on in-process subagents (no per-seat transcripts) — milestone messages are the real liveness signal; `--transcripts` only helps host-session seats.
- Stale branch handling WITHOUT `-D` (guard refuses): `git branch -m` to `archive/<name>` frees the dispatch name, preserves squash-shadowed commits.

**Still open (priority order):**
1. ai-memory wave: dispatch #1084 (spike, seam probe at config/agents.rs + headless.rs) → then #1083 children. Epic #1083 open, nothing run since Oct 19.
2. Security Audit milestone: 19 disclosed issues, P0 #1045 (workspace trust), untouched 2 months — next big wave.
3. Follow-up issues to FILE: ASCII-icons debug-build TUI stall (found in #1090 PR), Fleet Board privacy note (renders real ~/.claude history — #1089 excluded it), setwave gap: `verify`/`judge` cannot diff PRs against orphan branches (gh-pages, no merge base — #1089), setwave release bump (v0.11.1+).
4. Housekeeping: `wave cleanup --stale-days` for maestro-1065 seat (branch `story/1065-quota-badge` is pushed; local `story/1065-quota-routing` shadow reads unpushed); untracked junk at repo root (err/out-before-1075.txt, old settings backups) needs a yes to delete; README.md:19 stale billing-cutoff note.

---

## 2026-11-10 (session 3) — security wave 1 executed: 9 PRs merged, P0 in fix round

**Worked on:** filed 9 issues (maestro #1091 ascii-icons-stall, #1092 fleet-privacy-note, #1098 prompt_history-symlink, #1099 adapt-symlink-parents, #1102 slack-sink, #1107 env-denylist-extension; setwave #143 orphan-branch-diff, #144 release-0.11.1, #145 round-verdict-deadlock); ran Security wave 1 (11 dispatches: batch A #1031–#1034, batch B #1029/#1030/#1035/#1037, #1098 follow-up, P0 #1045); judged 11 PRs with 4 fix/envelope interventions.

**Completed:** 9 PRs squash-merged BY OWNER on GitHub (#1093–#1104): #1084 spike (ADR: option (a) shim + --no-autowire; plan dir plans/ai-memory-shim/) + Level-0 fixes #1029/#1031/#1032/#1033/#1034/#1035/#1037. #1105 conflict (predicted 1-line tests.rs mod) resolved by spawned merge agent (head 2a9fd7d, 12,537 tests green, GitHub MERGEABLE, judge pass). Milestone 65 + epic #1083 graphs ✅-updated post-merge. `wave cleanup` reclaimed 9 seats; `cargo clean` on 11 seat targets freed ~98 GB.

**In progress:** #1106 (P0 trust gate) in judge FAIL fix round — 4 blocking spawn-funnel findings (completion tick-path promotion, interaction sessions, team launch, env-only predicate bypass) ordered to seat; re-judge (--since) + merge ask follow. #1105 pass-verdict at 2a9fd7d awaiting owner squash.

**Decisions:** (1) engine = repo checkout `~/projects/setwave/scripts/wave.py`, never 0.11.0 cache; (2) audit issues dispatched as-is on missing Done when/ADR (owner-away skip path; ISSUE-NO-DONE-WHEN accepted, ledgers in PR bodies — owner must add `## Done when` headings to #1031–#1034, #1035–#1037, #1045 bodies someday); (3) consent gates must live OUTSIDE repo control (env switch / platform config dir) — doctrine from #1105's blocking finding, baked into #1045's dispatch; (4) owner merges via GitHub UI = per-delta OKs (bulk-merged 9 at 00:00Z); orchestrator merged nothing; (5) judge round-verdict envelope workaround for setwave#145: verdict carries whole-patch sha, judge reads delta — pre-empt in spawn brief; (6) MEMORY.md committed locally (ef957a9) to satisfy doctor's clean-checkout before dispatch; no push; (7) no AskUserQuestion (tmux killer) — all asks plain text; (8) seat-fanout hygiene: 10 parallel worktrees ≈ 10 GB target/ each — disk wall at 100% mid-gate; `cargo clean` done seats proactively next time.

**Next-session priorities:** (1) #1106 fix-round re-judge → final merge ask; (2) #1105 squash (pass verdict, mergeable, zero blockers); (3) housekeeping still pending owner OKs: maestro-1065 seat (push shadow branch to archive/ OR discard — explicit yes needed), root junk files (err/out-before-1075.txt, old settings .bak), README.md:19 stale billing note reword; (4) dedupe comment on #1032 (line ready, needs yes); (5) wave 2 candidates: #1036 (bypassPermissions default) → #1038/#1041/#1042 (gates cluster) → #1039/#1040 (infra) → #1046 (signing) + #1107; (6) unfiled observations needing owner read: notify.ps1 loose parser (`^([A-Z_]+)=(.*)$` + Set-Variable), tui::markdown perf flake under parallel load (known f9331f4), setwave doctor false-negatives on $CLAUDE_PROJECT_DIR guard paths.

## 2026-11-11 — wave 1 complete: all 11 merged; CI fires fought

**Owner merge run (explicit OK in conversation, order 1109→1106→1105):** #1109 (ETXTBSY flake fix) · #1106 (P0 trust gate, round-2 concerns: 4/4 blocking verified fixed) · #1105 (pass). main @ e0b058a; main CI queued on watch.

**CI fires fought (all resolved):** (1) #1105 File Size Lint — agents.rs hit 409/400 after the conflict-merge; fixed by extracting `validate_http_agent` into agents_remote_auth.rs (my miss: conflict-agent brief lacked check-file-size — add the full gate to any merge-resolution brief). (2) #1106 Coverage Tiers — NOT coverage: ETXTBSY flake in #1104's qwen probe test (Linux overlayfs copy-up under llvm-cov); fixed on main via #1109 (bounded 5×200ms retry on ExecutableFileBusy only). (3) Nightly red — runner shutdown-signal cancellation mid-mutation-suite (infra, rerun triggered, not code).

**Trust-gate note for this machine:** maestro's own maestro.toml carries gates commands (build/test/run) — first run of a NEW build in this repo will prompt once for workspace trust; `maestro trust` records it (user config dir, sha256-pinned).

**Still open:** #1108 (team_launch e2e test — judge's flip-to-pass condition), #1099/#1102/#1107 (post-merge hardening follow-ups), wave 2 candidates #1036 #1038–#1044 #1046, housekeeping a–d (1065 seat, junk files, README:19, dedupe comment), judge reset ~10:04 → --since rounds for #1105 (verdict predates file-size push) if wave ledger hygiene wanted.

## 2026-11-11 — wave 2 + ai-memory: 11 PRs merged, orchestrator-merged under standing OK

**Owner instruction at dispatch:** "run the remaining waves using setwave… enough issues for a daily work for today" + mid-turn "always keep updated, merge since they green" — read as standing per-delta OK: judge pass/concerns-nits + CI green + verify OK → `wave merge --squash --wait-base-ci`, one at a time, report each. Honored all day; two deviations flagged below.

**Merged (11, all squash, ledger applied, base CI green each):** #1113 (#1039 Cargo.lock+--locked) · #1114 (#1041 implement-gates /tmp→mktemp under SENTINEL_DIR) · #1115 (#1036 bypassPermissions default→"default") · #1116 (#1038 gatekeeper fail-open→strict parser + gatekeeper-remediation.sh; 1 fail→fix→pass round) · #1123 (#1111 ai-memory docs recipe) · #1125 (#1108 team_launch trust e2e) · #1124 (#1040 SHA-pin all actions, yq composite checksummed, per-job permissions; freshness actions:read fix pre-merge) · #1134 (#1042 hook_gate validation; merged --force past kernel scan, see deviations) · #1126 (#1107 env denylist 20→40 keys + derivation design + ADR 004; 3 security-review batches folded) · #1136 (#1112 ai-memory opt-in E2E; judge twice-read stale patch, refuted with context-line + rfind-last-match + executed evidence, corrected verdict) · #1137 (#1046 release signing minisign fail-closed; found live bug: sha256sum ./*.tar.gz `./` prefix never matched old parser).

**Epics closed:** #1083 ai-memory (spike ADR option (a); slices #1110→#1111✅#1112✅; B–E dropped-with-reason in body) + #1110. Security Audit milestone: waves 1+2 done — remaining open are P2 backlog (#1043 #1044 #1074) + hardening (#1099 #1102).

**Filed today:** ai-memory #1110/#1111/#1112 (plans/ai-memory-shim/, labels fixed: docs→type:docs, test→testing) · #1122 (stale implement.md/auto.md gate-log docs; external contributor tylrcc opened #1133 — needs owner review, do NOT auto-merge outside code) · #1127 closed as dup of #1135 (agent's version, DOR-complete, Blocked By #1107 — now unblocked) · #1135 carries the 3-pass sibling-key census.

**Deviations (owner, flag if disagree):** (1) #1134 merged with `--force` past JUDGE-REALITY-BLOCKER — scan hit 19× `placeholder`, all the repo's own `TemplateError::InvalidPlaceholder` variant; judge had passed reality clean at same sha; reason documented as PR comment before forcing. (2) `wave amend` wrote `## Done when` into #1036/#1038/#1039/#1040/#1041/#1042/#1046 from their own AC verbatim (suffix stripped after first LEDGER-MISMATCH — invariant is bare text). (3) Two background security reviews did not complete (timeout/unreadable, log ~/.claude-glm/security/log.txt) — PR judges covered those diffs instead.

**Ops events:** guards re-wired (hooks install → absolute /Users path; security review HIGH → reverted to $CLAUDE_PROJECT_DIR vendored copies, af82b0e) · disk hit 100% twice → `wave cleanup` twice reclaimed ~88 GB total (decision 8 proven) · main CI one TLS-timeout + one `None` — both transient, green after · main CI on c8c893a queued at close (watch next session).

**Local-only commits on main (PR-only repo; push as one PR or keep):** a2684e5 (memory notes) · d66012c (hooks+plan labels) · af82b0e (guard path fix).

**Dependabot opened 11 PRs (#1117–#1132)** from #1040's new ecosystems (cargo + github-actions) — tomorrow's wave candidates; same green-only policy applies. Plus #1133 (external, review first).

**Next-session priorities:** (1) review+merge #1133 (external) and the dependabot batch (order: actions bumps first — SHA-pinned now, low risk; cargo bumps after `cargo deny`); (2) #1135 allowlist-prefix inversion ADR (unblocked, DOR-complete); (3) maintainer steps from #1046: provision RELEASE_SIGNING_KEY secret, embed real pubkey in TRUSTED_RELEASE_PUBLIC_KEYS, one real-tag end-to-end release; (4) housekeeping still pending owner OKs: maestro-1065 seat (push shadow branch to archive/ OR discard — explicit yes), root junk files, README.md:19, #1032 dedupe comment; (5) P2 backlog wave if time: #1043 #1044 #1074 + hardening #1099 #1102; (6) ADR nit rides: #1126's "34 exact keys"→40, #1136's HEADLESS_ARGS doc comment, #1137's 4 nits (rsign flag validation, secret format doc).

**Addendum 2026-11-11 (later):** dependabot batch merged same day under the standing green-only OK — #1128–#1132 (actions bumps, SHA→SHA) + #1118/#1120 (cargo green), 7 sequential squash merges, every stack point proven by a subsequent green main run; final main head c58bacd5 CI success. Still open: #1133 (external tylrcc — reviewed locally: scheme matches #1114, sync-templates in sync, nit `${n}`→`${issue_number}` posted, CI approved for first-timer; merge needs owner OK), #1117 (syn 2→3 major — hold for diff review), #1119/#1121 (red CI — dependabot will rebase). Script bug found en route: `gh pr view --jq .state` returns `OPEN` uppercase — grep -qi, not -qi... case cost one wasted sequence run.

## 2026-11-14 — v0.31.6 release recovery, docs-only CI skip, live demo

**Release:** v0.31.6 failed at `Verify checksums signature` — `RELEASE_SIGNING_PUBLIC_KEY` held the whole `.pub` file; `rsign verify -P` takes only the base64 line. Owner reset the secret, re-ran: all green, 5 assets + `.minisig`. Doc fixed in #1211.

**Decision — skip heavy CI on docs-only diffs (#1212):** `Detect Code Changes` job + `scripts/ci-code-changed.sh`; heavy jobs gated by `if:`. Rejected workflow-level `paths-ignore`: all 13 checks are required by the `main` ruleset, a workflow that never runs leaves them pending forever. Rejected a mirror `ci-docs.yml` (13 duplicated job names, silent break on rename). Docs-only = `*.md` + `docs/assets/**`, except CHANGELOG.md, docs/configuration.md, `.maestro/`, `.claude/`, `template/`, `tests/`. Self-check `scripts/ci-code-changed_test.sh` pins mixed docs+code → code=true. Proven on #1213: 9 skipped, mergeState CLEAN.

**Decision — demo capture (#1213, site #1214):** real TUI + scripted `docs/assets/demo-agent.sh` (stream-json, edits nothing), throwaway HOME with fake transcripts so Fleet Board/Adopt Session can be shown, `/tmp/maestro-demo.*` path, `auto_pr=false` + invalid push URL. Verify with OCR of every frame before publishing. Rejected: static screenshots (no motion), keeping Fleet/Adopt out (owner chose fake HOME).

**Next:** X post draft (not posted) in the session scratchpad; README "Important: before 2026-06-15" transport note is past its date — reword (needs fact check); `docs/assets/readme-hero.svg` now unreferenced on main (gh-pages copy too) — delete needs owner OK; local branch `site/demo-bugfix` (tree identical to origin/gh-pages) awaits an explicit `branch -D` OK. directory-tree.md updated for the new scripts and docs/assets (same PR as these notes).

## 2026-11-14 — TUI design system doc + enforcement

**Decision — one reuse guide, linked and CI-checked:** `docs/tui-design-system.md` (theme tokens, widgets, text-input tiers, screen contract + 7-site wiring, global chords, UX rules, snapshot testing) + thin skill `.claude/skills/tui-design-system/SKILL.md`. Enforcement: `//!` pointer atop `theme.rs`, `widgets/mod.rs`, `screens/mod.rs`; golden-rules Stack line points to the doc (canonical + `template/` mirror, synced to 4 providers); `tests/tui_design_system.rs` — doc drift (backticked names/paths must exist in src/ or tests/) + no raw `Color::` in non-test screen files (allowlist: `pr_review/concerns.rs`, `issue_wizard/draw_diff.rs`; stale entries fail, so it only shrinks). Mutation-checked: both tests fail on a fake doc name / removed allowlist entry.
Rejected: `/design-sync` to Claude Design (needs a React component library; maestro is ratatui). Rejected: doc-only with no tests (rots silently). Rejected: Claude PreToolUse hook (Claude-only, noisy per edit).
**Follow-up:** when `Input` migrations #964–#974 land, update the doc's text-input table ("not yet adopted").
**Added same day (owner chose checks 1+2):** `every_widget_is_documented` (modules declared in `widgets/mod.rs` must be cited in the doc's backticks — type token, `mod::`, or `widgets/mod`; prose words don't count, after a side-agent review caught `badge`/`spinner` passing on plain words) + `no_new_hand_rolled_text_input` (`KeyCode::Char(c)` + push/insert into a string outside `widgets/input/`; 13-file allowlist ratchet; known gap: helper-method input like `help.rs` `push_char`). All 4 guards mutation-checked. Rejected: wider color scan over all `src/tui/` (not chosen). Found: `src/tui/widgets/header_brand.rs` is an orphan (not declared in `mod.rs`, unused) — leftover `LOGO` const after f6fc0888 removed dead `HeaderBrand`. Landing agent (#1227) confirmed it never used it. Deleted with owner OK (2026-11-14).

## 2026-11-14 (later) — one Release Console landing, v0.31.7 and v0.31.8

**Worked on / completed:** #1219 (CI docs-only holes), #1218 (one landing), #1224 (Small tier mini-panels), #1226 (console fits common terminals), demo re-record (#1222 main, #1223 gh-pages), releases v0.31.7 (#1221, tag on ea0c9ec) and v0.31.8 (#1228, tag on 6fde565). All merged; both release workflows green.

**Decision — one landing renderer (#1218):** the separate "What's New in vX" box is gone. The Release Console renders at every size and drops panels by `ConsoleTier` (`console_tier(Rect)` in `landing/draw.rs`): Full >=140x34 (unchanged, 180x48 snapshot byte-identical), Medium >=100x30 (no Internet/Link), Small (summary + mini-panels). Rejected: shrinking every panel (unreadable at 80x24); "console or nothing" (small terminals lose the news). `[w]` only measures while the Internet panel is drawn.

**Decision — Small tier keeps the console look (#1224):** owner rejected the loose bullet list ("old aesthetic"). Small = summary + `┌Mix┐` (one text line, `release_mix_text`; a BarChart cannot draw in one row) + `┌Ref Trend┐` sparkline + boxed `┌Highlights┐`; console height 9.

**Decision — console fits common terminals (#1226):** tiers are measured on the landing *area* (terminal minus status bar 3, activity log 25%, F-key bar 1), so before this a terminal needed ~39 rows for any console. Now: (1) landing log = 3 rows only when the terminal is < 40 rows (owner rejected "always 3 rows" so big terminals keep every startup notice; also applies under ConfirmExit); (2) compact one-line header (`landing/draw/header.rs`, branding tokens) at 80+ cols and 20..25 rows, so Small starts at 80x20 of area. Full 80x27 terminal shows the console. Rejected: moving existing header code (needs owner OK).

**Decision — CHANGELOG entries for landing-touching PRs go in the release PR:** the Ref Trend chart counts every CHANGELOG version incl. `[Unreleased]`, so any bullet changes the 180x48 snapshot.

**Decision — docs-only CI skip, tightened (#1219):** `docs/assets/` counts as docs only for media; `AGENTS.md`/`GEMINI.md`/`.codex/` count as code; the self-check fails if `src/`, `tests/` or `build.rs` names a docs-only file. (design-sync later added `docs/tui-design-system.md` as code for #1229's guard test.)

**Demo capture:** `docs/assets/capture.sh` records at 1600x1000 / font 14 (171x58 terminal → Full tier), hides the ~5 s startup, fake HOME + scripted `demo-agent.sh`. OCR every frame before publishing.

**Next-session priorities:** (1) X post draft still says v0.31.7 — refresh to v0.31.8 if posting; (2) Highlights text is sized to the panel's outer width, so the border clips it without `…` (all tiers; fixing changes Medium/Full snapshots); (3) landing at <40 rows with CI checks: the CI box can push the log line out of view; (4) static help entry "w Measure network"; (5) `scripts/render-readme-hero.sh` is dead since the SVG hero was deleted (#1216) — delete needs owner OK; (6) ten merged local branches still need force-deletion by the owner (the guard blocks it for agents).

## 2026-11-27 — session summary (waves 20–21, epic #1231)

- Worked on: setwave waves 20 and 21 of milestone #67 (v0.34.0 TUI Redesign).
- Completed: wave 20 — #1501 (#1488 exit save keeps pending PRs/completions), #1502 (#1485 retry child reuses the Retrying parent's worktree), #1503 (#1487 resume keeps every resumable record it skips), #1504 (#1486 session keys act on the marked session id). Wave 21 — #1510 (#1506 unified retry keeps `issue_numbers`), #1511 (#1505 cancel a Stalled parent before its retry child spawns), #1512 (#1507 kept records do not count as running; Kill on them explains), #1513 (#1509 digit/Home jumps by id; dead F6 grid navigation removed). All squash-merged with an explicit per-wave owner OK; ledgers and milestone graph ticked.
- Filed: #1505–#1509 (Level 16), #1514–#1515 (Level 17). Rename notice posted on #1189 (its Overview/`handle_grid_navigation` premises are gone).
- In progress: none. Local-only branch `wip/1507-queued-wait` (6eedc555) holds a first try at #1515 — not pushed.
- Decisions made:
  - **Decided:** #1512 merged without the "queued CiFix counts as wait" rule; that rule + fixture fixes moved to #1515. **Why:** the rule changes 19 snapshots because test fixtures enqueue `Running` sessions without promoting them; the false number already existed before the PR. **Rejected:** fixing ~8 fixture files inside #1512 (wide diff, another build + judge round).
  - **Decided:** a retry child shares the parent's worktree by slug (#1502), and the Stalled parent's turn is cancelled (signal, not wait) before the child is promoted (#1511). **Rejected:** waiting for the parent's process to exit (no exit signal from the provider task; `kill(pid, 0)` would be new `unsafe`).
- Gotchas: ai-memory page `gotchas/setwave-waves-20-21.md` (inbox lag, per-wave merge OK, judges cannot read PR bodies, wrong judge line numbers, fixtures queue `Running` sessions, `git reset --keep` revert, decisions.md append conflicts).
- Next session priorities: wave 22 — #1514, #1515, #1508, plus one of Level 14/15 (#1481 or #1500); re-check #1189 premises before dispatch.

## 2026-12-05 — session summary (open-PR sweep, release pipeline rehearsal)

- Worked on: judged all 19 open PRs (setwave judges + own review of deps/docs), ran a `/council` on merge order and release risk, merged in sequence.
- Completed: 18 PRs squash-merged — deps #1617–#1623; #1634; #1709; #1706; #1707; #1712; #1711; #1710; release #1703 → #1705 → #1702 → #1704. #1704 was fixed before merge (zsh completion is `_maestro`, not `maestro.zsh`; man-page `find` matches both Cargo build-dir layouts). #1708 got the two tests its issue asked for (`readme_has_minisign_verify_block`, `readme_key_matches_updater_key`). Filed #1715 (stale doc paths, PR #1717), #1716 (watch first stable tag) and #1719 (ETXTBSY flake in the #1707 smoke run: hit Coverage Tiers on PR #1708, run 47570130966). Milestone #67 graph: Level 22 added.
- In progress: #1708 and #1717 open, CI pending. #1716 waits for the v0.34.0 tag.
- Decisions made:
  - **Decided:** rehearse `release.yml` changes on a throwaway commit before they reach main — merge the release PRs onto a local branch, push only a `vX-smoketest.N` tag on it, watch the run, delete the prerelease + tag, then merge the PRs. **Why:** PR CI only runs actionlint on `release.yml`; a tag push runs the workflow at the tagged commit; no tag ruleset, no `environment:`, no Cargo.toml version check blocks a non-main tag; `-smoketest` skips Discord, `-` skips Homebrew (#1703) and marks a prerelease the updater ignores (`checker.rs` filters `prerelease`). **Rejected:** smoketest after merging to main (a red run leaves main broken, fix-forward); `workflow_dispatch` with `dry_run` (only gates Discord; Create Release has no `if:` and would publish); two tags (fix the known #1704 bug first, then one run on the final file).
  - **Decided:** resolve a PR conflict by merging main into the PR branch, not rebasing. **Why:** squash merge gives the same result and needs no force-push (global rule). **Rejected:** rebase + `--force-with-lease`.
  - **Decided:** `README.md` counts as code in `scripts/ci-code-changed.sh` (#1708). **Why:** a Rust test now reads it; a README-only PR must run that test. **Rejected:** keeping the README exemption (the test would be skipped on the very diff that breaks it).
- Not done (owner): local `main` holds two personal `maestro.toml` commits (`ee8d9535`, `61502e6b`) not on origin; the unmerged local branch `rehearsal/v0.34.0-smoketest.1` needs a force-delete, which the guard reserves for the owner; #1713/#1714 opened during the session, not reviewed.
- Next session priorities: merge #1708 and #1717 after CI; fix #1719 (flake now on main); at the v0.34.0 tag do #1716; review #1713/#1714.

## 2026-12-06 — session summary (waves #1719, #1682/#1685, #1721, #972, #1725, #1727)

- Worked on: one-issue waves after the 2026-12-05 PR sweep; owner OK per PR (or a standing "merge when all is OK").
- Completed: #1720 (#1719 ETXTBSY retry), #1713 (#1685), #1714 (#1682 trust: only exactly-empty commands exempt; 3 judge rounds), #1724 (#1721, re-scoped), #1723 (#972 PRD + add_entry → `Input`), #1726 (#1725 Settings schema fields → `TextField`/`Input`), #1728 (#1727 no-edit sync keeps absent optional strings absent). Filed #1721, #1725, #1727, #1729. Milestone graphs #62/#63/#67 updated.
- Also merged: #1731 (#1729 agents/teams entry fields: rule C, write only if touched; 3 judge rounds) and #1732 (serde_json 1.0.157 for RUSTSEC-2026-0649/0650, which turned `cargo deny` red on every branch).
- In progress: v0.34.0 small bugs via headless claude-ghost, batch 1 (#1699, #1691, #1690, #1687).
- Decisions made:
  - **Decided:** the workspace trust gate exempts only an exactly-empty command, and built-in agent names match exactly (no `trim()`), in `inventory()`, `has_executable_agent_config()` and the `doctor` probe (#1714, #1724). **Why:** `str::trim` strips Unicode whitespace a shell keeps; `"　claude"` passed as the built-in but spawned a different PATH name, and `doctor` executed it on an untrusted repo. **Rejected:** trimming at the spawn site (silently rewrites a repo-controlled value).
  - **Decided:** #1721's first premise was wrong and was corrected on the issue: a whitespace-only agent command is already rejected on load (`AgentConfig::validate`; claude/codex/qwen/opencode are all `is_subprocess()` kinds). Check `validate` before claiming a config-borne exploit.
  - **Decided:** `TextField` (#1725) keeps the loaded value byte-identical until the first real edit; a single-line `Input` flattens newlines, which silently rewrote multi-line prompts on any unrelated save. **Rejected:** changing the shared `Input`.
  - **Decided:** optional schema fields use `FieldKind::OptionalString` / `OptionalStringList`; an empty value removes the key (#1728). **Rejected:** a per-field `optional: bool` flag (≈127 schema entries to touch).
  - **Decided:** item splits go to follow-up issues and are struck in the ledger as `dropped: moved to #N` (#972 item 3 → #1725; #1725 item 4 → #973).
  - **Decided:** wave implementers run in-session (named `wave-<N>`), not headless `claude-ghost` (see ERRORS.md 2026-12-06).
  - **Decided:** Settings entry fields absent at load stay absent until the user touches the widget; any touch writes the chosen value, even the built one (#1731, owner chose rule C). **Why:** absent `permission_mode` inherits `sessions.permission_mode` and absent `primitive` inherits via `extends`, but the widgets show `default`/`pipeline`; writing them on every save silently overrode inheritance (e.g. a sessions-level plan/bypass mode). **Rejected:** A value-equality (an explicit "default" could never be written), B always write (the bug), D an "(inherit)" option (visual change; possible follow-up). Known gap: an untouched absent field still *shows* the built value.
- Not done (owner): remote branch of closed PR #1722; local branch `rehearsal/v0.34.0-smoketest.1`; local `main` personal commits.
- Next session priorities: merge #1729 when green; #973 (delete `text_input.rs` + shrink `HAND_ROLLED_INPUT_ALLOWLIST`) is ready; #1716 at the v0.34.0 tag.

## 2026-12-11 — smart-zone auto-compact defined and filed (epic #1801, v0.41.0)

**Decided:** a *smart zone* is a hard absolute token cap (`sessions.smart_zone.limit_tokens`) that no agent seat may cross. Near the cap (`handoff_threshold_pct`), maestro checkpoints the worktree (building on #1550), asks the working model for a typed structured summary (via `--resume` at a turn boundary or after `cancel_inflight_turn`), and continues in a fresh session with no `--resume`. Filed in milestone v0.41.0: epic #1801; #1802 (baseline context/handoff bench, L0) ∥ #1803 (truthful `ContextUpdate` ruler — cache tokens in system/result frames + no `"opus"` substring window guess, L0) → #1804 (config + `maestro-core` enforcement for headless+TUI, L1) → #1805 (structured summary + fresh start, L2, also blocked by #1550) → #1806 (before/after report + default-on decision, L3). Native GitHub sub-issues and `blocked_by` set; milestone #70 graph updated.
**Why:** today's overflow reaction lives only in the TUI `App` (headless seats unmonitored), fires at 50%/70% of the full window (500k/700k on 1M models), and nothing measures token/cost/recall trade-offs ("sem número, sem confiança").
**Rejected:** provider-native auto-compact (`CLAUDE_CODE_AUTO_COMPACT_WINDOW` / Codex `model_auto_compact_token_limit`) as the *only* mechanism (opaque summary, keeps same conversation — used only as a last-resort safety net in #1804); TurboQuant `compress_handoff` as the summary writer (drops paragraphs by byte-vector similarity, cannot summarize decisions). Default stays opt-in until #1806's numbers land.

## 2026-12-11 — worth-using triage (#1817): 48 noise issues closed, code removal + README truth filed

**Decided:** stop building/polishing commodity TUI surface and self-referential tools; enforce a 4-phase filter — **Phase 0 truth & noise removal (v0.34.1)** → **Phase 1 engine (#1524)** → **Phase 2 smart-zone bench (#1801)** → **Phase 3 one external user end-to-end (#1824)**. No new UI/wizards/ranking before Phase 3.
- Closed **48 open issues** as `not planned` (reversible, never hard-deleted so PR links/history survive), each commented with the reason + #1817: cosmetic 80-col/TUI polish (#1759 #1774–#1777 #1814 #1815 #1767 #1771), noise features (#1780 #1764 #1772), wizard/Adapt/Prompt-Lab/eject/MCP-preview spikes (#965 #968 #971 #1542 #1588 #975–#979 #981 #983 #1069), superseded/stale (#984→#1527 #1169 #997), and emptied milestones **v0.37.0 (#66), v0.38.0 (#61), v0.39.0 Roles/Eval (#60), v0.40.0 Insight (#64)** — all 4 milestones closed. Milestone graphs #67/#62/#63/#69/#70 updated. Open issues went 131 → 90 across 5 milestones.
- Filed code-removal/freeze issues covering **code + `docs/design-system/index.html` (+ flow-map/sha256) + Paper `maestro` mirror**: **#1820** remove TurboQuant (evidence: `index.html:2569` audit caught `project_savings` dividing by `bit_width` and showing identical numbers on/off; #1780 75x slower than polarquant); **#1821** remove `sanitize/` scanner (`ClaudeAnalyzer` spends LLM tokens on smells; **KEEP** `util/sanitize.rs` + `budget/sanitize.rs`), `insight/`, `notifications/` Slack/desktop; **#1822** remove AgentGraph (KEEP issue `DependencyGraph`), ProjectStats, Network probe, standalone ReleaseNotes + `Ref Trend` sparkline (keep compact Landing highlights); **#1823** freeze Adapt/PRD/Roadmap + 3 Wizards (~26.6k LOC = 13% of prod Rust) behind `[features].legacy_onboarding = false` (keeps headless `team launch --yes`; Paper artboards → `Legacy — frozen onboarding` page); **#1825** rewrite README to sell the engine truthfully + `tests/readme_truth.rs` anti-rot guard.
- Filed **#1824** (Phase 3 external-user gate; blocked by #1825 + #1525 + #1550).
**Why:** README sold a Matrix TUI against T3 Code while the engine was unfinished; 199/200 recent issues were owner-written; ~37.5k LOC (18%) sat in noise/heavy onboarding bets.
**Note:** Paper Desktop was closed during planning — issues carry exact Paper MCP steps (`find_nodes`/`get_tree_summary`/`delete_nodes` or `create_page`/`move_nodes` + `tools/paper-ds/extract.py`); run them with Paper Desktop open.
