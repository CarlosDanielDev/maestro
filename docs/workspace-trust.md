# Workspace trust

A repo-local `maestro.toml` (or `.maestro/config.toml`) can declare values
that make maestro execute programs. Maestro will not run any of them until
you trust that workspace (#1045).

## What is gated

Any of these keys, when they declare something that is not a built-in
default binary name (`claude`, `codex`, `qwen`, `opencode`):

- `[agents.<id>].command`, `[agents.<id>].env`, `[agents.<id>].extra_args`
- `[[plugins]].run`
- `[[sessions.completion_gates.commands]].run`
- `[gates].test_command` (when it differs from the default)
- `[project].build_command`, `[project].test_command` (#1845: headless
  sessions may run them without asking, so they need consent too)
- `[review].command`, `[[review.reviewers]].command`

Sessions spawned with a config-supplied `command` are also blocked, and
`maestro doctor` probes only the built-in default binaries while a
workspace is untrusted.

## What an untrusted workspace cannot do

- Plugins never execute (`fire` reports each run as skipped).
- Executing completion gates (`tests_pass`, named `command` gates) fail
  closed with a "not trusted" message; filesystem-only gates still run.
- Review dispatch is skipped (both the single command and the council).
- `maestro run` refuses to start.
- Session spawn refuses config-supplied agent commands.

A trusted workspace also lets headless sessions run the declared gate,
build and test commands, and a few read-only git commands, without asking
(#1845). An untrusted workspace gets none of these rules. `maestro doctor`
shows the list in its `headless tools` row.

A repo whose config has `[project]` build/test commands (as `maestro init`
writes them) is untrusted until you consent once. In CI or any run without
a terminal, run `maestro trust --yes` first; otherwise `maestro run` and
`maestro team launch` refuse to start.

## Giving consent

First encounter in an interactive terminal shows the values verbatim and
asks `Trust this workspace's config? [y/N]`. Answering `y` records trust.
You can also manage the record explicitly:

```sh
maestro trust          # show values, ask, record
maestro trust --yes    # record without the prompt (after reviewing)
maestro untrust        # revoke
```

## Where the record lives

`trusted.toml` in your maestro config directory (for example
`~/.config/maestro/trusted.toml` on Linux), keyed by the canonicalized
config path plus the SHA-256 of the file content. The record:

- lives **outside the repo**, so the repo's own config can never grant
  trust to itself;
- is re-checked on every load — changing the config file re-prompts;
- is removed by `maestro untrust`.

This is the same model direnv uses for `.envrc` allowances.

## Scope and limitations

The decision is made once per process, at startup (TUI launch, `maestro run`,
`maestro doctor`, or `maestro team launch`). A config file that changes
while maestro is already running is picked up on the next start — session
spawns, plugins, gates, and review all run under the startup decision until
then. Live re-evaluation is a deliberate non-goal for now: gates read the
live config while the trust decision does not, so restart maestro after
changing a repo's config you have already trusted (or after `maestro
untrust`).
