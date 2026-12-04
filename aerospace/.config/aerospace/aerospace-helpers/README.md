# Aerospace Helpers

Library and CLI to provide additional functionality to Aerospace

## Usage

`aerospace-helpers` runs the niri binds that one AeroSpace command cannot
express, such as "focus the window below, or the next workspace past the edge".
It talks to AeroSpace.app over its Unix socket and sends every command of a bind
over one connection, so a bind costs a few milliseconds instead of one
`aerospace` CLI start per command.

```sh
aerospace-helpers focus down          # window below, else next workspace
aerospace-helpers move up             # move up, else send to previous workspace
aerospace-helpers nav next            # next workspace, skipping scratchpads
aerospace-helpers send prev           # send window to previous workspace
aerospace-helpers consume-or-expel left
aerospace-helpers expel
aerospace-helpers preset width        # cycle preset column widths
aerospace-helpers scratch term        # toggle a scratchpad (term, music, volume)
aerospace-helpers swap-workspaces
aerospace-helpers jump                # pick a window and focus it
aerospace-helpers apps | launcher | kill | theme-toggle | note
```

`aerospace.toml` binds each subcommand by name, such as
`alt-j = 'exec-and-forget aerospace-helpers focus down'`, so the binary must be
on the `PATH` that AeroSpace gives `exec-and-forget` commands. `--socket <path>`
(or `AEROSPACE_HELPERS_SOCKET`) overrides the default socket
`/tmp/bobko.aerospace-$USER.sock`.

Settings (scratchpad apps, presets, outer gap, notes folder) live in
`Settings::niri` in `crates/aerospace_helpers/src/domain.rs`.

Install the binary with `cargo install --path crates/cli`. Shell completions:

```sh
aerospace-helpers completions bash > ~/.local/share/bash-completion/completions/aerospace-helpers
```

## Layout

Each crate depends only on the crates above it in this table.

| Path                          | Holds                                                                                                                      |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `crates/aerospace_socket/`    | The socket protocol: serde `Request` and `Answer`, length-prefixed framing, the handshake, the Unix socket.                |
| `crates/aerospace_client/`    | Typed commands over a `Transport` trait. `Record` types (`Workspace`, `Window`, ...) decode `list-*` output from `--json`. |
| `crates/macos_desktop/`       | macOS side effects through `osascript`, `open` and `choose`.                                                               |
| `crates/aerospace_helpers/`   | The niri binds, written against the `Transport` and `Desktop` traits so tests use fakes.                                   |
| `crates/cli/`                 | The `aerospace-helpers` binary. Parses arguments, calls the library, reports errors.                                       |
| `crates/workspace_checks/`    | Tests that enforce the workspace rules listed below.                                                                       |
| `.github/workflows/ci.yml`    | Runs `just check` and `just test` on each pull request.                                                                    |
| `docs/workspace-checklist.md` | The conventions this workspace follows.                                                                                    |

Shared versions, dependencies and lint levels live in the root `Cargo.toml`.
Members opt in with `<field>.workspace = true`.

## Development

Requires [just](https://github.com/casey/just),
[cargo-nextest](https://nexte.st),
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and, for
`check-delta`, [cargo-delta](https://github.com/tekian/cargo-delta). The
toolchain is pinned in `rust-toolchain.toml`; rustup installs it on first use.

```sh
just check        # fmt, cargo deny, clippy -D warnings, rustdoc -D warnings
just test         # nextest, then doctests
just check-test   # both; run this before every merge
just check-delta  # check-test, scoped to crates changed since main
just fix          # apply cargo fix and clippy --fix, then format
```

## Adding a crate

1. Create `crates/<name>/` with a manifest that inherits `version`, `edition`,
   `rust-version` and `publish` from the workspace, and sets
   `[lints] workspace = true`.
2. Add `tests/architecture.rs` that calls
   `workspace_checks::assert_layers_point_down`.
3. Register it in `[workspace.dependencies]` if other members depend on it.

`crates/workspace_checks/tests/workspace.rs` fails until steps 1 and 2 are done.

## Rules that the tests enforce

`just test` fails when one of these is false:

- The root manifest has no `default-members`, so a plain `cargo test` covers
  every member.
- Every member has `[lints] workspace = true`.
- Every member dependency has `workspace = true`.
- A member uses every entry in `[workspace.dependencies]`.
- The source of a member names every dependency that its manifest declares.
- Every member has `tests/architecture.rs`, and no module imports a higher
  layer.

## Layers

Inside a crate, modules named `domain`, `service`, `adapter` and `app`
(innermost to outermost) may only import their own layer or a lower one. Modules
with other names are not checked. The check reads source text: it sees every
`crate::` and `super::` path, but not a re-export through the crate root or a
macro.
