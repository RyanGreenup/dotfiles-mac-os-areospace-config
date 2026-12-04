# AeroSpace keybindings (niri-like)

Mirrors `~/.config/niri` on the Linux desktop. Written on Linux against the
AeroSpace source at commit `0dd8d95d` (2026-12-02); it has not been run on a
Mac yet.

## Install

```sh
brew install --cask nikitabobko/tap/aerospace
brew install choose-gui            # optional: picker for alt-slash and alt-ctrl-enter
mkdir -p ~/.config/aerospace
cp aerospace.toml niri.sh KEYBINDINGS.md ~/.config/aerospace/
chmod +x ~/.config/aerospace/niri.sh
```

Remove any `~/.aerospace.toml`; AeroSpace refuses to pick between two configs.

## Modifier translation

| niri          | macOS          |
| ------------- | -------------- |
| `Mod` (Super) | `alt` (Option) |
| `Alt`         | `cmd`          |
| `Ctrl`        | `ctrl`         |
| `Shift`       | `shift`        |

So niri `Mod+Alt+T` is `alt-cmd-t` here.

## Essentials

| Key                  | Action                                       |
| -------------------- | -------------------------------------------- |
| `alt-t`              | kitty (new OS window in the single instance) |
| `alt-shift-enter`    | Ghostty                                      |
| `alt-e`              | New timestamped note in Neovide              |
| `alt-d`, `alt-space` | Launcher (Raycast if installed, else Spotlight) |
| `alt-ctrl-enter`     | App picker                                   |
| `alt-q`              | Close window                                 |
| `alt-ctrl-q`         | Force-kill the focused app                   |
| `alt-shift-t`        | Toggle dark/light theme                      |
| `alt-shift-p`        | Sleep displays                               |
| `alt-shift-slash`    | Open this file                               |

## Navigation

| Key                    | Action                                                |
| ---------------------- | ----------------------------------------------------- |
| `alt-h/l`              | Focus left/right                                      |
| `alt-j/k`              | Focus down/up, crossing to the next workspace at the edge |
| `alt-ctrl-h/l`         | Move window left/right (swap with neighbor)           |
| `alt-ctrl-j/k`         | Move window down/up, crossing workspaces at the edge  |
| `alt-shift-h/j/k/l`    | Focus monitor                                         |
| `alt-shift-ctrl-h/j/k/l` | Move window to monitor                              |
| `alt-1` to `alt-9`     | Focus workspace                                       |
| `alt-ctrl-1` to `9`    | Move window to workspace and follow it                |
| `alt-u/i`              | Workspace down/up (skips scratchpads)                 |
| `alt-ctrl-u/i`         | Move window to workspace down/up                      |
| `alt-tab`              | Previous window, else previous workspace              |

## Window layout

| Key                       | Action                                     |
| ------------------------- | ------------------------------------------ |
| `alt-r`                   | Cycle preset widths (1/4, 1/3, 1/2, 2/3, 3/4) |
| `alt-shift-r`             | Cycle preset heights (1/3, 1/2, 2/3)       |
| `alt-ctrl-r`              | Balance all sizes on the workspace         |
| `alt-f`                   | Maximize (keeps gaps)                      |
| `alt-shift-f`             | Fullscreen (no gaps)                       |
| `alt-minus/equal`         | Shrink/grow width                          |
| `alt-shift-minus/equal`   | Shrink/grow height                         |
| `alt-v`                   | Toggle floating                            |
| `alt-w`                   | Toggle tabbed (accordion) for the column   |
| `alt-[` / `alt-]`         | Consume into, or expel from, a column      |
| `alt-comma`               | Pull the focused window and its right neighbor into one column |
| `alt-period`              | Expel the focused window to the right      |

## Scratchpads

Same model as niri: each scratchpad is its own workspace, and the key toggles
between it and where you came from.

| Key           | Action                          |
| ------------- | ------------------------------- |
| `alt-cmd-t`   | Terminal scratchpad (Terminal.app; set `SCRATCH_TERM_APP` in `niri.sh`) |
| `alt-m`       | Music scratchpad (Spotify)      |
| `alt-shift-a` | Volume scratchpad (Sound settings) |

## Multi-monitor

| Key                 | Action                           |
| ------------------- | -------------------------------- |
| `alt-cmd-h/l`       | Focus monitor left/right         |
| `alt-cmd-shift-h/l` | Move workspace to monitor        |
| `alt-cmd-s`         | Swap workspaces between monitors |

## Other

| Key           | Action                                              |
| ------------- | --------------------------------------------------- |
| `alt-o`       | Mission Control (stands in for the niri overview)   |
| `alt-slash`   | Window jumper                                       |
| `alt-esc`     | Turn all bindings off; `alt-esc` again turns them on |
| `alt-shift-e` | Service mode: `esc` reload config, `r` reset layout, `b` balance, `f` float, `backspace` close all other windows |

## What differs from niri

- **No scrolling strip.** Windows on a workspace always share the screen
  width; nothing scrolls off the side. Preset widths and resize take space
  from the neighbors instead.
- **Moving columns.** `alt-ctrl-h/l` swaps the focused window with its
  neighbor. A whole multi-window column cannot be moved as a unit.
- **Preset cycling** remembers its position per window, because AeroSpace
  cannot report a window's size. The first press on a window goes to 1/4.
- **Workspaces** are one pool shared by all monitors, not a stack per monitor.
  Empty workspaces vanish when you leave them; `alt-u` always offers one free
  numbered workspace at the end, like niri's empty last workspace.
- **No binding in niri's place** for: center column (`Mod+C`), expand to
  available width (`Mod+Ctrl+F`), focus floating/tiling (`Mod+Shift+V`), move
  workspace up/down (`Mod+Shift+U/I`), first/last column (`Mod+Home/End`),
  mouse-wheel binds, and the `Insert` function layer.
- **Left to macOS:** lock screen (`ctrl-cmd-q`), screenshots
  (`cmd-shift-3/4/5`), media and brightness keys, notifications, Control
  Center, dictation, `cmd-tab` and `cmd-backtick`.
- **Arrow-key duplicates are not bound**, because Option+arrows is word
  navigation in macOS text fields.
- **Option characters are lost** on the bound keys (for example Option+minus
  for an en dash, Option+E/U/I/N accents). Use `alt-esc` to type them.

## macOS settings that help

- Turn off System Settings, Desktop & Dock, "Displays have separate Spaces"
  (log out to apply). AeroSpace is more stable without it.
- Turn on "Group windows by application" so Mission Control (`alt-o`) shows
  usable window sizes:
  `defaults write com.apple.dock expose-group-apps -bool true && killall Dock`
- The first use of the launcher fallback and the theme toggle asks for
  permission to control System Events.
