#!/bin/bash
# Helper for the niri-like AeroSpace config. It covers the niri binds that one
# AeroSpace command cannot express. Install as ~/.config/aerospace/niri.sh.
#
# Written for the stock macOS /bin/bash (3.2): no associative arrays, no mapfile.

set -u

# ---- Settings ---------------------------------------------------------------

# Scratchpad workspaces carry this prefix. Workspace navigation skips them.
SCRATCH_PREFIX="scratch-"

# Bundle id of the app behind each scratchpad.
# niri uses a dedicated alacritty for the terminal scratchpad. Terminal.app is
# always installed; change this to org.alacritty to match niri exactly.
SCRATCH_TERM_APP="com.apple.Terminal"
SCRATCH_MUSIC_APP="com.spotify.client"
SCRATCH_VOLUME_APP="com.apple.systempreferences"
SCRATCH_VOLUME_URL="x-apple.systempreferences:com.apple.Sound-Settings.extension"

# Must match gaps.outer.* in aerospace.toml.
OUTER_GAP=16

# niri preset-column-widths, and the niri default preset-window-heights.
WIDTH_PRESETS="0.25 0.33333 0.5 0.66667 0.75"
HEIGHT_PRESETS="0.33333 0.5 0.66667"

NOTES_DIR="$HOME/Sync2/notes"

STATE_DIR="${TMPDIR:-/tmp}/aerospace-niri"
mkdir -p "$STATE_DIR"

# AeroSpace adds Homebrew to PATH for exec-and-forget, but be explicit so the
# script also works from a plain shell.
PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"

# ---- Helpers ----------------------------------------------------------------

focused_workspace() {
    aerospace list-workspaces --focused
}

is_scratch() {
    case "$1" in
        "$SCRATCH_PREFIX"*) return 0 ;;
        *) return 1 ;;
    esac
}

# The workspaces that alt-u / alt-i step through on the focused monitor:
# every workspace that has windows, the focused one, and the lowest free
# number, which stands in for niri's always-present empty last workspace.
# Scratchpad workspaces are left out.
nav_list() {
    local busy all_busy free n
    busy=$(aerospace list-workspaces --monitor focused --empty no)
    all_busy=$(aerospace list-workspaces --monitor all --empty no)
    free=""
    for n in 1 2 3 4 5 6 7 8 9; do
        if ! printf '%s\n' "$all_busy" | grep -qx "$n"; then
            free=$n
            break
        fi
    done
    {
        printf '%s\n' "$busy"
        focused_workspace
        [ -n "$free" ] && printf '%s\n' "$free"
    } | grep -v "^$SCRATCH_PREFIX" | grep -v '^$' | sort -u
}

# Show a list on stdin and print the chosen line. Uses choose
# (brew install choose-gui) when present, else a plain AppleScript list.
pick() {
    if command -v choose >/dev/null 2>&1; then
        choose
    else
        local items
        items=$(sed 's/\\/\\\\/g; s/"/\\"/g; s/.*/"&"/' | paste -sd, -)
        [ -n "$items" ] || return 1
        osascript -e "set r to choose from list {$items} with prompt \"Select\"" \
            -e 'if r is false then return ""' \
            -e 'return item 1 of r'
    fi
}

# Print "<width> <height>" of the usable area of the focused screen, in points.
screen_size() {
    osascript -l JavaScript -e 'ObjC.import("AppKit");
        var f = $.NSScreen.mainScreen.visibleFrame;
        Math.round(f.size.width) + " " + Math.round(f.size.height)' 2>/dev/null
}

# ---- Commands ---------------------------------------------------------------

# niri: focus-window-or-workspace-down/up
cmd_focus() {
    case "$1" in
        down) aerospace focus --boundaries-action fail down || cmd_nav next ;;
        up) aerospace focus --boundaries-action fail up || cmd_nav prev ;;
    esac
}

# niri: move-window-down-or-to-workspace-down and the up variant
cmd_move() {
    case "$1" in
        down) aerospace move --boundaries-action fail down || cmd_send next ;;
        up) aerospace move --boundaries-action fail up || cmd_send prev ;;
    esac
}

# niri: niri-scratchpad.py nav down/up
cmd_nav() {
    nav_list | aerospace workspace --stdin "$1"
}

# niri: move-column-to-workspace-down/up
cmd_send() {
    nav_list | aerospace move-node-to-workspace --focus-follows-window --stdin "$1"
}

# niri: consume-or-expel-window-left/right
# A window whose parent is a vertical container sits inside a column, so it is
# expelled. Otherwise it is a column of its own and joins its neighbor.
cmd_consume_or_expel() {
    local layout
    layout=$(aerospace list-windows --focused --format '%{window-parent-container-layout}')
    case "$layout" in
        v_*) aerospace move "$1" ;;
        *) aerospace join-with "$1" ;;
    esac
}

# niri: expel-window-from-column
cmd_expel() {
    local layout
    layout=$(aerospace list-windows --focused --format '%{window-parent-container-layout}')
    case "$layout" in
        v_*) aerospace move right ;;
    esac
}

# niri: switch-preset-column-width / switch-preset-window-height
# AeroSpace cannot report a window's size, so the position in the cycle is
# remembered per window. The first press goes to the first preset.
cmd_preset() {
    local axis=$1 presets win size total state idx count frac px
    case "$axis" in
        width) presets=$WIDTH_PRESETS ;;
        height) presets=$HEIGHT_PRESETS ;;
        *) return 1 ;;
    esac
    win=$(aerospace list-windows --focused --format '%{window-id}') || return 1
    size=$(screen_size)
    [ -n "$size" ] || size="1728 1080"
    if [ "$axis" = width ]; then total=${size%% *}; else total=${size##* }; fi
    total=$((total - 2 * OUTER_GAP))

    state="$STATE_DIR/$axis-$win"
    idx=-1
    [ -f "$state" ] && idx=$(cat "$state")
    # shellcheck disable=SC2086
    set -- $presets
    count=$#
    idx=$(((idx + 1) % count))
    shift "$idx"
    frac=$1
    px=$(awk -v t="$total" -v f="$frac" 'BEGIN { printf "%d", t * f }')
    aerospace resize "$axis" "$px" && echo "$idx" >"$state"
}

# niri: niri-scratchpad.py toggle <name>
# Same model as niri: each scratchpad is a workspace. The key switches to it,
# and pressing it again returns to where you came from.
cmd_scratch() {
    local name=$1 app url="" ws cur state ret win
    case "$name" in
        term) app=$SCRATCH_TERM_APP ;;
        music) app=$SCRATCH_MUSIC_APP ;;
        volume) app=$SCRATCH_VOLUME_APP; url=$SCRATCH_VOLUME_URL ;;
        *) echo "unknown scratchpad: $name" >&2; return 1 ;;
    esac
    ws="$SCRATCH_PREFIX$name"
    cur=$(focused_workspace)
    state="$STATE_DIR/scratch-return"

    if [ "$cur" = "$ws" ]; then
        ret=""
        [ -f "$state" ] && ret=$(cat "$state")
        rm -f "$state"
        if [ -n "$ret" ]; then
            aerospace workspace "$ret"
        else
            aerospace workspace-back-and-forth
        fi
        return
    fi

    # Keep the original return point when hopping between scratchpads.
    is_scratch "$cur" || echo "$cur" >"$state"

    aerospace workspace "$ws"
    win=$(aerospace list-windows --monitor all --app-bundle-id "$app" --format '%{window-id}' | head -n 1)
    if [ -n "$win" ]; then
        aerospace move-node-to-workspace --window-id "$win" "$ws"
        aerospace focus --window-id "$win"
    elif [ -n "$url" ]; then
        open "$url"
    else
        open -b "$app"
    fi
}

# niri: scripts/swap-workspaces.py
cmd_swap_workspaces() {
    local visible mine other
    visible=$(aerospace list-workspaces --monitor all --visible)
    [ "$(printf '%s\n' "$visible" | grep -c .)" -eq 2 ] || return 0
    mine=$(focused_workspace)
    other=$(printf '%s\n' "$visible" | grep -vx "$mine")
    aerospace move-workspace-to-monitor --workspace "$mine" --wrap-around next
    aerospace move-workspace-to-monitor --workspace "$other" --wrap-around next
    # Make both visible on their new monitors; focus stays with your workspace.
    aerospace workspace "$other"
    aerospace workspace "$mine"
}

# niri: niri_fuzzel-window-jumper.py
cmd_jump() {
    local sel
    sel=$(aerospace list-windows --all \
        --format '%{window-id} | %{workspace} | %{app-name} | %{window-title}' | pick)
    [ -n "$sel" ] || return 0
    aerospace focus --window-id "${sel%% *}"
}

# niri: fuzzel app launcher
cmd_apps() {
    local sel
    sel=$(ls -d /Applications/*.app /Applications/Utilities/*.app \
        /System/Applications/*.app /System/Applications/Utilities/*.app \
        "$HOME"/Applications/*.app 2>/dev/null |
        sed 's|.*/||; s|\.app$||' | sort -u | pick)
    [ -n "$sel" ] || return 0
    open -a "$sel"
}

# niri: Noctalia launcher. Raycast when installed, else Spotlight (Cmd+Space).
# The Spotlight path needs macOS to allow System Events automation.
cmd_launcher() {
    if [ -d /Applications/Raycast.app ]; then
        open -a Raycast
    else
        osascript -e 'tell application "System Events" to key code 49 using command down'
    fi
}

# niri: scripts/niri-xkill.sh. Force-kills the app that owns the focused window.
cmd_kill() {
    local pid
    pid=$(aerospace list-windows --focused --format '%{app-pid}') || return 1
    [ -n "$pid" ] && kill -9 "$pid"
}

# niri: scripts/theme-toggle.sh
cmd_theme_toggle() {
    osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to not dark mode'
}

# niri: Mod+E, a new timestamped note in Neovide
cmd_note() {
    local dir
    dir="$NOTES_DIR/$(date +%F)"
    mkdir -p "$dir" && neovide "$dir/$(date +%s).md"
}

# ---- Dispatch ---------------------------------------------------------------

cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
    focus) cmd_focus "${1:?direction}" ;;
    move) cmd_move "${1:?direction}" ;;
    nav) cmd_nav "${1:?next or prev}" ;;
    send) cmd_send "${1:?next or prev}" ;;
    consume-or-expel) cmd_consume_or_expel "${1:?left or right}" ;;
    expel) cmd_expel ;;
    preset) cmd_preset "${1:?width or height}" ;;
    scratch) cmd_scratch "${1:?name}" ;;
    swap-workspaces) cmd_swap_workspaces ;;
    jump) cmd_jump ;;
    apps) cmd_apps ;;
    launcher) cmd_launcher ;;
    kill) cmd_kill ;;
    theme-toggle) cmd_theme_toggle ;;
    note) cmd_note ;;
    *)
        echo "usage: niri.sh <focus|move|nav|send|consume-or-expel|expel|preset|scratch|swap-workspaces|jump|apps|launcher|kill|theme-toggle|note> [arg]" >&2
        exit 2
        ;;
esac
