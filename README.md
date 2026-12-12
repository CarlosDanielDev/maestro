# Maestro

[![CI](https://github.com/CarlosDanielDev/maestro/actions/workflows/ci.yml/badge.svg)](https://github.com/CarlosDanielDev/maestro/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/CarlosDanielDev/maestro)](https://github.com/CarlosDanielDev/maestro/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/badge/rustc-1.89%2B-orange.svg)](Cargo.toml)
[![Discord](https://img.shields.io/discord/1498709440465998038?logo=discord&logoColor=white&label=Discord&color=5865F2)](https://discord.gg/WHsk2FuQEH)

Maestro is a Rust CLI/TUI execution engine. It turns well-specified GitHub issues into tested, gated PRs using the AI CLIs you already run — Claude Code, Codex, Qwen, OpenCode — with `maestro run` giving each session its own isolated git worktree.

It is opinionated where it counts: completion gates (`fmt` / `clippy` / tests) must pass before a PR opens, agents pause at the budget cap instead of being killed, and in the TUI every GitHub write waits for an armed Enter. Headless runs have no such pause today: with the default `auto_pr = true`, `maestro run --once` pushes, opens the PR and moves labels with no confirmation, and the opt-in `auto_merge` can merge without one.

![maestro v0.34.0: three prompt sessions run side by side on the Dashboard, each in its own worktree](docs/assets/demo.gif)

*v0.34.0 capture of the real binary with a scripted stand-in agent (`docs/assets/demo-agent.sh`), recorded by [`docs/assets/capture.sh`](docs/assets/capture.sh).*

Status, plainly: **solo-maintained, pre-1.0, macOS / Linux / WSL**. The engine gates are still landing — see [Landing next](#landing-next). Give it issues that are worth an agent.

Landing page: [carlosdanieldev.github.io/maestro](https://carlosdanieldev.github.io/maestro/) — static shell, no build step ([site source](https://github.com/CarlosDanielDev/maestro/tree/gh-pages)).

Most deep guides live in the [project Wiki](https://github.com/CarlosDanielDev/maestro/wiki). This README is the on-ramp.

## Measured, not promised

Measured on 2026-11-27, same machine and model (`sonnet`) on both sides: three small, well-specified issues given to `maestro run` on the nightly v0.33.1 (30f3b1d8). Full numbers in [`plans/session-followups/STUDY.md`](plans/session-followups/STUDY.md) §7.

| What | Number | Kind |
|------|--------|------|
| Small issues finished as open PRs | 3 of 3 | measured |
| Total spend for those 3 issues | $0.07 (about $0.02 per issue) | measured |
| Wall time for the 3 issues (pool of 2) | about 90 seconds | measured |
| Gates re-run by hand afterwards | 3 of 3 passed | measured |

On the same benchmark, the reference wave loop (setwave) refused a vague issue at $0.00 in about 3 seconds — that refusal gate is not maestro's yet; it is [#1525](https://github.com/CarlosDanielDev/maestro/issues/1525), landing next. The native engine gates ([#1525](https://github.com/CarlosDanielDev/maestro/issues/1525)–[#1531](https://github.com/CarlosDanielDev/maestro/issues/1531)) and the smart-zone token cap ([#1801](https://github.com/CarlosDanielDev/maestro/issues/1801)) are **in progress**; no claim above counts them.

## Shipped today

- One git worktree per session for `maestro run`, so its agents never share a checkout (`team launch` runs in the main checkout today)
- File-claim warnings when two sessions would edit the same file
- Completion gates (`fmt` / `clippy` / `test` or any custom command); a failing required gate blocks the PR
- Cost and token tracking per session and in total; an unpriced model shows `$?` in `maestro status`, `maestro cost`, the run summary and the TUI — a PR body can still print `$0.00` for it
- Budget cap that **pauses** agents (never kills); `maestro resume` brings them back
- `maestro doctor` preflight before any spend; `maestro trust` / `untrust` gates custom commands in a repo's config
- Interactive chat with the agent working your issue ([Interaction sessions](docs/guides/interaction-sessions.md))
- Headless mode for CI: `maestro run --issue N --once`, and `maestro team launch <preset> --issue N --yes` for teams (read the warning in [Teams](#teams) first)
- Release checksums signed with minisign; the in-app updater verifies before it installs
- Issue scheduling via labels: `maestro:ready` → `maestro:in-progress` → `maestro:done` / `maestro:failed`, with `blocked-by:#N` respected

## Landing next

Linked issues, not marketed as done:

| What | Issue |
|------|-------|
| DOR dispatch gate — refuse an issue that is not ready, before any spend | [#1525](https://github.com/CarlosDanielDev/maestro/issues/1525) |
| PR Done-when ledger — acceptance criteria land in the PR body and are checked | [#1527](https://github.com/CarlosDanielDev/maestro/issues/1527) |
| Context checkpoint + continuation — survive context overflow without losing the thread | [#1550](https://github.com/CarlosDanielDev/maestro/issues/1550) |
| Smart-zone context cap — hard token cap per seat, measured before defaults change | [#1801](https://github.com/CarlosDanielDev/maestro/issues/1801) |

## What maestro is not

- Not a desktop or mobile app, and not remote-access
- Not a multi-user collaboration server
- Not a Windows-native binary (WSL works)
- Not yet proven to save tokens over a single interactive agent — numbers come from [#1806](https://github.com/CarlosDanielDev/maestro/issues/1806) before any default changes
- Not an autopilot: a run spends real API money and opens real PRs by default (`auto_pr = true`; set it to `false` to stop). Opt-in `auto_merge` can even merge without you

## Quick start

```bash
# 1. install (Homebrew; or a signed binary — see Install below)
brew tap CarlosDanielDev/tap
brew install carlosdanieldev/tap/maestro --formula

# 2. set up this repo
maestro init --non-interactive

# 3. preflight, then trust this repo's config
maestro doctor && maestro trust

# 4. run one issue — or a free-form prompt
maestro run --issue 1
maestro run --prompt "Refactor the auth module to async"
```

`permission_mode = "default"` asks you before risky actions; `bypassPermissions` is opt-in. Agents spend your API quota and open PRs by default — `auto_pr = true` is the shipped default (`maestro init` writes it); set `auto_pr = false` to stop. Auto-merge is opt-in and off by default (`auto_merge = false`).

Custom commands in `maestro.toml` (a `test_command`, a `[project]` build/test command, an agent `command`, plugins) do not run until you trust the workspace — [docs/workspace-trust.md](docs/workspace-trust.md).

## Install

### Homebrew (macOS and Linux)

```bash
brew tap CarlosDanielDev/tap
brew install carlosdanieldev/tap/maestro --formula
```

> **Note:** The `--formula` flag is required because an unrelated cask named "maestro" exists in Homebrew core.

### Pre-built binary

Download the tarball for your platform from the [latest GitHub Release](https://github.com/CarlosDanielDev/maestro/releases/latest), extract it, and place the `maestro` binary on your `PATH`.

| Platform | Archive |
|----------|---------|
| macOS (Apple Silicon) | `maestro-<version>-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `maestro-<version>-x86_64-apple-darwin.tar.gz` |
| Linux (x86_64) | `maestro-<version>-x86_64-unknown-linux-gnu.tar.gz` |

A `sha256sums.txt` file is included for checksum verification, with its minisign signature in `sha256sums.txt.minisig`.

#### Verify the download

Verify the signature of `sha256sums.txt` first, then check your archive against it. Put the archive, `sha256sums.txt` and `sha256sums.txt.minisig` in one directory and run (with [minisign](https://jedisct1.github.io/minisign/) or `cargo install rsign2`):

```bash
# 1. signature of sha256sums.txt against the release public key
minisign -Vm sha256sums.txt -P RWQTKv8OS9KEYD/DxvXp6xgRf2auA2EQSkr+UTz6sHtLawItGYxjKaFj
#    or: rsign verify -P RWQTKv8OS9KEYD/DxvXp6xgRf2auA2EQSkr+UTz6sHtLawItGYxjKaFj sha256sums.txt

# 2. your archive against the signed sums (Linux; on macOS use: shasum -a 256 -c -)
grep 'maestro-<version>-<target>.tar.gz' sha256sums.txt | sha256sum -c -
```

Both commands must print `OK` / `Signature and comment signature verified`. If the signature check fails, do not run the binary. This is the same key the in-app updater trusts; how it is rotated is in [Release Signing](docs/releases/key-rotation.md). An archive that is not listed in `sha256sums.txt` is not covered by the signature.

### From source

Rust 1.89+ (edition 2024) is needed only here:

```bash
git clone https://github.com/CarlosDanielDev/maestro.git
cd maestro
cargo build --release
# Binary at target/release/maestro
```

### Updating

Maestro checks for new versions on startup and shows an in-TUI banner — press `[u]` to upgrade with automatic backup and restart confirmation. The updater first checks the minisign signature of the release's `sha256sums.txt`, then the binary's checksum; a missing or invalid signature is not installed. You can also run `brew upgrade carlosdanieldev/tap/maestro --formula` (Homebrew) or `git pull && cargo build --release` (source).

## Requirements

- At least one agent provider: Claude Code CLI (`claude`) by default, or another configured provider from `[agents]`
- GitHub CLI (`gh`) when using the GitHub provider (default); Azure CLI (`az`) when using Azure DevOps (`az login` first)
- macOS, Linux, or WSL; a terminal at least **80x24** (below that the TUI shows only a `Terminal too small` screen)
- Linux pre-built binary: glibc 2.35+ (Ubuntu 22.04+, Debian 12+; check with `ldd --version`). Older distributions: build [from source](#from-source)

## Configuration

Maestro reads `maestro.toml` from the project root. `maestro init` generates it (auto-detects the tech stack and the provider from `origin`); `maestro init --non-interactive` writes GitHub provider defaults without prompts.

A minimal `maestro.toml`:

```toml
[project]
repo        = "owner/repo"
base_branch = "main"

[sessions]
max_concurrent = 3            # parallel agent sessions
default_model  = "opus"       # opus | sonnet | haiku
permission_mode = "default"   # agents ask before risky actions

[budget]
per_session_usd     = 5.0
total_usd           = 50.0
alert_threshold_pct = 80      # warn at 80% of budget

[github]
auto_pr = true
```

- `permission_mode = "default"` — agents ask for permission. Bypass is opt-in (Settings toggle, `--bypass-review`, or `permission_mode = "bypassPermissions"`).
- Runtime files (`.maestro/logs/`, `.maestro/worktrees/`, `maestro-state.json`, `maestro.log`, …) are added to `.gitignore` inside a `# --- maestro ---` block. Your own rules are not touched.

The full schema — agent providers, completion gates, budgets, feature flags — is in [Docs › Configuration Reference](docs/configuration.md).

## Agent providers

Claude Code is the default provider. Codex, Qwen, and OpenCode run as local CLIs; Ollama and MiniMax stream over HTTP. Define them under `[agents]`, pick one per run with `--agent <id>`, or change `[agents].default`. An example multi-agent config lives at [examples/multi-agent/maestro.toml](examples/multi-agent/maestro.toml), with setup guides in [Docs › Agent Providers](docs/agents/mod.md).

Claude on a Pro/Max subscription: read the [transport guide](docs/guides/claude-transport.md) before relying on headless runs.

## Day-2 commands

```bash
maestro queue           # what is ready now, blocked-by respected
maestro status          # current sessions without the TUI
maestro cost            # spending report
maestro logs            # session transcripts
maestro resume          # bring paused or interrupted sessions back
maestro clean --stale   # remove worktrees of dead runs (--dry-run first)
```

For the full command catalogue see [Wiki › CLI Reference](https://github.com/CarlosDanielDev/maestro/wiki/CLI-Reference) or run `maestro --help`.

## Teams

Five built-in presets (`default-coder`, `default-researcher`, `default-triager`, `default-reviewer`, `default-docs`) drive several agents over one issue or a set of issues:

```bash
maestro team explain default-coder
```

Headless `maestro team launch <preset> --issue N --yes` works again after [#1519](https://github.com/CarlosDanielDev/maestro/issues/1519). In v0.34.0 it failed every launch: the 2026-11-27 benchmark measured 0 of 3 ([STUDY.md](plans/session-followups/STUDY.md) §6). It needs a permission, the same as headless `maestro run`: set `permission_mode = "acceptEdits"` (or `allowed_tools`) under `[sessions]` or `[agents.<id>]`, or every launch is refused before it starts.

**Warning:** teams run in the main checkout (no worktree) and ignore `blocked-by`. Until [#1520](https://github.com/CarlosDanielDev/maestro/issues/1520) ships, a failed subagent can leave its edits in your main checkout. Run `team launch` on a clean checkout with nothing you would lose.

→ [Docs › Team Orchestration](docs/teams/README.md)

## TUI at a glance

- Help is `?` (or F1), quit is `⌃Q`, back is `Esc`. The `⌃K` palette lists every bound key, and help is built from the same keymap registry.
- F-keys still work per screen, though no bar lists them — help shows each screen's keys: Session detail: F1 Help, F2 Summary, F3 Full, F4 Costs, F5 Tokens, F6 Deps, F9 Pause, F10 Kill. Dashboard and Dependencies: F1 Help, F4 Costs, F5 Tokens, F6 Deps. Home and every other screen: F1 Help.
- Minimum terminal size is **80x24**.
- Icons default to Nerd Fonts; there is no terminal detection. Plain ASCII only when you opt in: `ascii_icons = true` in `maestro.toml`, or `MAESTRO_ASCII_ICONS=1`.
- Home is the mission control: a "Needs you" queue, the fleet table and grouped actions. Cost and token views live in the Dashboard.
- The full key map is at [Wiki › Keyboard Shortcuts](https://github.com/CarlosDanielDev/maestro/wiki/Keyboard-Shortcuts).

## GitHub label system

| Label | Purpose |
|-------|---------|
| `maestro:ready` | Queued and ready for a session to pick up (managed) |
| `maestro:in-progress` | A session is currently working on this issue (managed) |
| `maestro:done` | Session completed and PR was opened (managed) |
| `maestro:failed` | Session ended with an error (managed) |
| `priority:P0` / `P1` / `P2` | Scheduling priority — P0 first (set by you) |
| `mode:orchestrator` / `mode:vibe` | Run session in the named mode (set by you) |
| `blocked-by:#N` | Issue cannot start until #N closes (also accepted in body) |

## Template sync

Maestro ships canonical command specs in `.maestro/templates/commands/`. `maestro sync-templates` renders them per provider (`.claude/commands/` for Claude Code, `.codex/` for Codex, …); rendered files carry an `AUTO-GENERATED` banner and must not be edited directly.

```bash
maestro sync-templates           # render all providers
maestro sync-templates --check   # verify no drift (what CI runs)
```

## Shell completions and man page

Every release tarball ships bash/zsh/fish completions and a `maestro.1` man page; Homebrew installs them. Regenerate on demand: `maestro completions <bash|zsh|fish>`.

## Debugging

A failing command prints one line, `Error: <message>: <cause>…`, with no stack trace. For the full anyhow report with backtrace, run it again with `MAESTRO_BACKTRACE=1` (together with `RUST_BACKTRACE=1`). Panics still follow `RUST_BACKTRACE`.

## Roadmap

[`ROADMAP.md`](ROADMAP.md) is the source of truth for shipped and upcoming work; [`CHANGELOG.md`](CHANGELOG.md) has release notes. Open milestones: [github.com/CarlosDanielDev/maestro/milestones](https://github.com/CarlosDanielDev/maestro/milestones).

## Contributing

Contributions are welcome. The developer guide is at [Wiki › Contributing](https://github.com/CarlosDanielDev/maestro/wiki/Contributing); the source layout is in [`directory-tree.md`](directory-tree.md). The Rust coding policy is in [`docs/RUST-GUARDRAILS.md`](docs/RUST-GUARDRAILS.md).

## License

[MIT](LICENSE)
