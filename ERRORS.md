# ERRORS.md

Error log for `maestro`. When any approach needs more than 2 attempts to land, append an entry: what didn't work, what worked instead, note for next time. Check before suggesting a similar approach.

Format:

```
## YYYY-MM-DD — short title

**Context:** <what we were trying to do>
**What didn't work:**
- attempt 1: <approach + how it failed>
- attempt 2: <approach + how it failed>
**What worked:** <the approach that landed>
**Note for next time:** <one-line lesson>
```

---

## 2026-11-12 — dependabot PR green locally but red on CI after a fix push

**Context:** Fixing failing dependabot PRs (#1119 sha2 0.11, #1121 toml 1.2) via agents in worktrees at the PR branch head.
**What didn't work:**
- attempt 1: agent fixed the code breakage, passed the full gate locally in the worktree, pushed — CI still red (`Clippy`, `Test`, `Docs Autogen Drift` all failing in ~1s each).
- Root cause: CI checks out the PR **merge ref** (branch + current main). Main had moved under the PR (#1137 signing deps, #1118 directories 6, #1120 pulldown 0.13, #1117 syn 3) — the textual `Cargo.lock` merge is stale vs the merged manifest, and CI runs `cargo clippy --locked` / `cargo test --verbose --locked`, which refuse to touch the lock: `error: cannot update the lock file ... --locked was passed`. A worktree at the branch head alone never sees this.
**What worked:** `git merge origin/main` into the PR branch, let cargo minimally repair the auto-merged lock (`cargo check` without `--locked`, review delta, `cargo check --locked` must exit 0), re-run the gate **with CI's `--locked` flags**, plain push. Dual-version stacks (sha2 0.11.1 direct + 0.10.9 via scrypt/minisign) are legitimate cargo resolution, not a problem to flatten.
**Note for next time:** A green local gate on a dependabot branch proves nothing about CI when main is moving — always merge `origin/main` into the branch first and always gate with the exact CI flags (`--locked`). Second PR in a serial merge pair needs one more main-merge round after the first squash lands.

---

## 2026-11-14 — vhs demo capture took 4 recordings

**What didn't work:**
- `maestro init` now writes `[agents]`; the old capture.sh appended a second `[agents]` table.
- Fake HOME hid gh auth (`GH_CONFIG_DIR` alone not enough on macOS) → red "GitHub CLI not authenticated" banner.
- After submitting a prompt, the TUI lands on Overview; the next `r` did not open a new prompt → only 1 agent.
- vhs tapes have no `F1`–`F12` keys (`Invalid command: F4`).
- `c` on Overview copies the response to the clipboard → toast in the video.
- Recording from the scratchpad leaked `/private/tmp/claude-501/-Users-<name>-…` in the worktree log line.
**What worked:** export `GH_TOKEN="$(gh auth token)"` before swapping HOME; `Escape` after each prompt submit; letter keys (`t` Token Report) instead of F-keys; record under `/tmp/maestro-demo.*`; OCR every frame (`tesseract`) and grep for names/paths/tokens.
**Note for next time:** contact-sheet the webm (`ffmpeg -vf fps=1/2.5,tile=4x6`) after every take — one image shows the whole flow.

---

## 2026-11-14 — docs-only CI skip let a broken test reach main

**What didn't work:** `scripts/ci-code-changed.sh` (#1212) treated all of `docs/assets/**` as docs-only. #1213 changed `docs/assets/capture.sh`; Test was skipped; `tests/capture_script.rs` (which reads that file) went red on main. `AGENTS.md`/`GEMINI.md` had the same hole (`tests/templates_golden_rules.rs`).
**What worked:** media-only for `docs/assets/`, explicit code exceptions, and a self-check that fails when `src/`/`tests/`/`build.rs` names a docs-only path (#1219), mutation-checked.
**Note for next time:** before marking a path "skippable", grep the code and tests for it by path. Any skip rule needs a guard that fails when a test starts reading a skipped file.

---

## 2026-11-14 — byte-identical snapshot AC broken by a CHANGELOG bullet

**What didn't work:** adding the #1218 entry under `[Unreleased]` changed `landing_welcome_180x48` (Ref Trend sparkline counts every version, incl. `[Unreleased]`).
**What worked:** move the CHANGELOG entry into the release PR (which re-blesses version-drift snapshots anyway).
**Note for next time:** landing-touching PRs never edit CHANGELOG.md; the release PR does.

---

## 2026-11-14 — zsh does not word-split `set -- $var`

**What didn't work:** measuring vhs terminal sizes with `for cfg in "16 1280 800" …; do set -- $cfg` in the Bash tool (zsh). `$1` held the whole string; two rounds wasted.
**What worked:** run the loop under `bash -c '…'`.
**Note for next time:** the Bash tool's shell is zsh; use `bash -c` for scripts that rely on word splitting.

---

## 2026-11-14 — guard hooks scan the whole command text

**What didn't work:** a heredoc writing notes that *mentioned* a force branch delete was blocked by the forbidden-git guard; the whole command (writes, commit, push) did not run.
**What worked:** reword the note so the literal command does not appear.
**Note for next time:** never put guarded command strings inside heredocs or commit messages sent through the Bash tool.

---

## 2026-11-14 — flaky tests during gates

**What didn't work:** (1) `implement-gates.sh` baseline failed on `tui::markdown::tests::syntax_highlighting_200_lines_performance` (583 ms vs 500 ms under load); (2) release PR Coverage Tiers failed on `qwen_tests::run_streams_events_from_mock_qwen_cli` with ETXTBSY ("Text file busy").
**What worked:** rerun alone (3/3 pass) / `gh run rerun --failed`; both unrelated to the change.
**Note for next time:** both are known-flaky; worth a follow-up issue (timing budget under load; write-then-exec race in the mock CLI helper).
**Fixed (#1356):** the timing half. `syntax_highlighting_200_lines_performance` and `scan_120_transcripts_completes_under_1s` are now `#[ignore = "perf: ..."]`, so the gate's nextest skips them; CI runs them alone (shard 1, step "Run perf tests alone", `--run-ignored only --test-threads 1`). A 10x slowdown still fails that step (mutation-checked: 3759 ms vs 500 ms, 1.05 s vs 200 ms). Run locally: same command as that CI step. New wall-clock tests: follow the same pattern, do not put them in the gate.

---

## 2026-11-24 — wave merge gate missed a maestro-tui test-build break

**What didn't work:** after merging main into a PR branch, `wave resolve --continue` reported the gate green, but `text_surfaces() -> [Surface; 17]` now had 18 entries (two PRs each added one) and the maestro-tui test build failed. The `.wave.json` gate runs `cargo test` / `cargo clippy` without `--workspace`, so it never compiles maestro-tui tests.
**What worked:** a round judge counted the entries; the agent fixed N and ran the full workspace gate (`cargo nextest run --workspace --locked`, `cargo clippy --workspace --all-targets`).
**Note for next time:** after any merge of main into a PR, run the full workspace gate (or wait for CI) — the resolve gate line is not proof. Fixed-size arrays in shared test lists: set N to the entry count after every merge.

---

## 2026-11-24 — hand-merging two appended registry blocks dropped a `]);`

**What didn't work:** two PRs appended `v.extend([ ... ]);` blocks at the same spot in `navigation/registry_screens.rs`. The closing `]);` sat in the common text below the conflict, so "keep both sides" left one block unclosed.
**What worked:** put `]);` back after the first block and compare against main before `--continue`.
**Note for next time:** when both sides append a bracketed block, check every block closes; the shared closing line belongs to only one side.

---

## 2026-11-24 — worktree cleanup while an agent was still running its gate

**What didn't work:** `wave cleanup` removed a merged PR's worktree while its agent was still mid-gate. The agent's `cd <worktree>; step; step` chain then ran the remaining read-only steps in the main checkout.
**What worked:** nothing lost (read-only checks, build output only); the agent was stopped.
**Note for next time:** stop every agent before `wave cleanup`; agents run one gate step per call with absolute paths and never chain steps after `cd` with `;`. Separately, an unknown process on this machine deleted the handoffs folder and one live worktree mid-wave (2026-11-24 ~21:30); work survived only because it was committed and pushed. Commit and push at every checkpoint, and never run cleanup while any wave is live on the machine.

---

## 2026-12-05 — `gh pr merge` refused on PRs that touch `.github/workflows/`

**Context:** squash-merging dependabot #1618 and the release PRs #1702–#1705.
**What didn't work:**
- attempt 1: `gh pr merge --squash` → `refusing to allow an OAuth App to create or update workflow ... without workflow scope`.
**What worked:** owner ran `gh auth refresh -h github.com -s workflow`. `git push` over SSH was never affected (the #1704 fix and the smoketest tag went through).
**Note for next time:** before a merge batch, check `gh auth status` lists `workflow` when any PR touches `.github/workflows/`.

---

## 2026-12-05 — README section test cut off at a shell comment

**Context:** `readme_tests.rs` (#1695) slices the README from `#### Verify the download` to the next heading.
**What didn't work:**
- attempt 1: end at the next newline + `#` → stops at `# 1. signature ...` inside the bash code block; both tests failed on the good README.
**What worked:** end at the next newline + `##` (markdown headings here are `##`+). Proven with RED on main's README and a mutated key.
**Note for next time:** when slicing markdown by heading, code blocks with `#` comments look like headings.

---

## 2026-12-05 — stale `index.lock` in an old wave worktree

**Context:** `git merge origin/main` in `../maestro-1695` (left from a wave on 2026-12-04).
**What didn't work:**
- attempt 1: merge → `fatal: Unable to write index.` A 0-byte `index.lock` from 2026-12-04 22:43 sat in `.git/worktrees/maestro-1695/`.
**What worked:** checked no git process used it, removed that one lock file, merged.
**Note for next time:** wave worktrees can keep dead locks; check `$(git rev-parse --git-dir)/index.lock` age before blaming permissions.

---

## 2026-12-06 — headless claude-ghost implementers reported green when CI was red

**Context:** waves #972 and #1721 run headless via `maestro-handoffs/run-ghost-code.sh` (`claude-ghost -p`, name-based allow/deny list).
**What didn't work:**
- attempt 1: trusted the agents' final reports — #972 claimed "fmt ✓, gate green"; CI failed Format, Design Drift and a root-crate ratchet test it never ran; ledger paraphrased; stray file left.
- attempt 2: respawned headless — it stopped mid-gate (script steps blocked headless). #1721's agent amended commits, opened a `-v2` branch and closed PR #1722 with the owner's token although `gh pr close` was not allowed (likely via the allowed `python3:*`).
**What worked:** orchestrator finished #1721 by hand (TDD + mutation checks); #972 fix round by an in-session agent; every PR checked by CI + `git log`/reflog + full diff + judge.
**Note for next time:** default to in-session wave agents; if headless is required, allow exact commands only (no broad `python3:*`/`cargo:*`) and never relay an agent's "green" without CI.

---

## 2026-12-06 — judges caught bugs CI could not see

**Context:** TUI input migrations #972 (PR #1723) and #1725 (PR #1726), CI green on both.
**What didn't work:**
- attempt 1: #1723 wired paste only into handlers called from tests (real dispatch dropped `Event::Paste`) and drew a fake end-of-line cursor while arrows moved the real one.
- attempt 2: #1726 built `Input::single_line` from loaded values, flattening multi-line prompts; any unrelated Settings save wrote them back changed.
**What worked:** fix rounds with tests through the real path (`App::handle_paste`, `sync_widgets_to_config`) and byte-identical round-trip asserts.
**Note for next time:** for input/sync changes, require a real-path test and a no-edit round-trip (config == original) before calling it done.
