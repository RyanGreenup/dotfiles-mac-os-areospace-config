//! Settings, directions and pure decisions. The lowest layer: it imports no other layer.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use aerospace_client::Workspace;

/// Up or down, for binds that fall through to the next workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vertical {
    /// Toward the top.
    Up,
    /// Toward the bottom.
    Down,
}

impl Vertical {
    /// The AeroSpace argument, `up` or `down`.
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// The workspace step past the edge: down is the next workspace, as in niri.
    pub fn step(self) -> Step {
        match self {
            Self::Up => Step::Prev,
            Self::Down => Step::Next,
        }
    }
}

/// Left or right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizontal {
    /// Toward the left.
    Left,
    /// Toward the right.
    Right,
}

impl Horizontal {
    /// The AeroSpace argument, `left` or `right`.
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// A step through the workspace list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The following workspace.
    Next,
    /// The preceding workspace.
    Prev,
}

impl Step {
    /// The AeroSpace argument, `next` or `prev`.
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Prev => "prev",
        }
    }
}

/// The dimension a preset resizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Column width.
    Width,
    /// Window height.
    Height,
}

impl Axis {
    /// The AeroSpace argument, `width` or `height`.
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::Width => "width",
            Self::Height => "height",
        }
    }
}

/// A scratchpad: a workspace of its own that holds one app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scratchpad {
    /// The name the bind passes, such as `term`.
    pub name: String,
    /// Bundle id of the app that lives on the scratchpad.
    pub bundle_id: String,
    /// URL to open instead of the app when no window exists, such as a
    /// System Settings pane.
    pub url: Option<String>,
}

/// Everything that a person might tune.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Scratchpad workspaces carry this prefix. Workspace navigation skips them.
    pub scratch_prefix: String,
    /// The scratchpads that `scratch <name>` knows.
    pub scratchpads: Vec<Scratchpad>,
    /// Must match `gaps.outer.*` in `aerospace.toml`.
    pub outer_gap: u32,
    /// Column widths that `preset width` cycles through, as screen fractions.
    pub width_presets: Vec<f64>,
    /// Window heights that `preset height` cycles through, as screen fractions.
    pub height_presets: Vec<f64>,
    /// Screen size to assume when macOS does not report one.
    pub fallback_screen: (u32, u32),
    /// Where `note` creates its dated folders.
    pub notes_dir: PathBuf,
}

impl Settings {
    /// The settings of my niri config, for a person whose home is `home`.
    ///
    /// niri uses a dedicated alacritty for the terminal scratchpad. Terminal.app
    /// is always installed; change `term` to `org.alacritty` to match niri exactly.
    pub fn niri(home: &Path) -> Self {
        let pad = |name: &str, bundle_id: &str, url: Option<&str>| Scratchpad {
            name: name.into(),
            bundle_id: bundle_id.into(),
            url: url.map(Into::into),
        };
        Self {
            scratch_prefix: "scratch-".into(),
            scratchpads: vec![
                pad("term", "com.apple.Terminal", None),
                pad("music", "com.spotify.client", None),
                pad(
                    "volume",
                    "com.apple.systempreferences",
                    Some("x-apple.systempreferences:com.apple.Sound-Settings.extension"),
                ),
            ],
            outer_gap: 16,
            // niri preset-column-widths, and the niri default preset-window-heights.
            width_presets: vec![0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75],
            height_presets: vec![1.0 / 3.0, 0.5, 2.0 / 3.0],
            fallback_screen: (1728, 1080),
            notes_dir: home.join("Sync2/notes"),
        }
    }

    /// The scratchpad named `name`.
    pub fn scratchpad(&self, name: &str) -> Option<&Scratchpad> {
        self.scratchpads.iter().find(|pad| pad.name == name)
    }

    /// The workspace that holds `pad`.
    pub fn scratch_workspace(&self, pad: &Scratchpad) -> String {
        format!("{}{}", self.scratch_prefix, pad.name)
    }

    /// Whether `workspace` is a scratchpad.
    pub fn is_scratch(&self, workspace: &str) -> bool {
        workspace.starts_with(&self.scratch_prefix)
    }

    /// The presets for `axis`.
    pub fn presets(&self, axis: Axis) -> &[f64] {
        match axis {
            Axis::Width => &self.width_presets,
            Axis::Height => &self.height_presets,
        }
    }
}

/// List the workspaces that `nav` and `send` traverse, sorted by name.
///
/// Include the focused workspace and busy workspaces on its monitor.
/// If available, include the lowest free number from 1 to 9 as niri's empty last workspace.
/// Exclude empty names and scratchpads.
pub(crate) fn nav_list(
    focused: &Workspace,
    busy: &[Workspace],
    settings: &Settings,
) -> Vec<String> {
    let mut names: BTreeSet<&str> = busy
        .iter()
        .filter(|ws| ws.monitor_id == focused.monitor_id)
        .map(|ws| ws.name.as_str())
        .collect();
    names.insert(&focused.name);
    let free = (1..=9)
        .map(|n| n.to_string())
        .find(|n| !busy.iter().any(|ws| ws.name == *n));
    let mut names: BTreeSet<String> = names.into_iter().map(str::to_owned).collect();
    names.extend(free);
    names
        .into_iter()
        .filter(|name| !name.is_empty() && !settings.is_scratch(name))
        .collect()
}

/// The text that `--stdin` expects: one name per line.
pub(crate) fn stdin_lines(names: &[String]) -> String {
    names.iter().fold(String::new(), |mut text, name| {
        text.push_str(name);
        text.push('\n');
        text
    })
}

/// The preset to use after `previous`. The first press picks the first preset.
pub(crate) fn next_preset(previous: Option<usize>, count: usize) -> usize {
    previous.map_or(0, |index| (index + 1) % count)
}

/// The size in points for `fraction` of a screen `extent` long, inside the outer gaps.
pub(crate) fn preset_points(extent: u32, outer_gap: u32, fraction: f64) -> u32 {
    let usable = f64::from(extent.saturating_sub(2 * outer_gap));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "fraction is in 0..=1, so the result fits and is not negative"
    )]
    let points = (usable * fraction.clamp(0.0, 1.0)) as u32;
    points
}

/// Where `note` puts a note created at `now`: `<notes>/<date>/<unix seconds>.md`.
pub(crate) fn note_path(notes_dir: &Path, now: &jiff::ZonedDateTime) -> PathBuf {
    notes_dir
        .join(now.strftime("%Y-%m-%d").to_string())
        .join(format!("{}.md", now.timestamp().as_second()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws(name: &str, monitor: u32) -> Workspace {
        Workspace {
            name: name.into(),
            monitor_id: Some(monitor),
        }
    }

    fn settings() -> Settings {
        Settings::niri(Path::new("/home/me"))
    }

    #[test]
    fn nav_list_keeps_this_monitor_and_adds_the_first_free_number() {
        let busy = [
            ws("1", 1),
            ws("2", 1),
            ws("3", 2),
            ws("scratch-term", 1),
            ws("10", 1),
        ];
        let list = nav_list(&ws("2", 1), &busy, &settings());
        assert_eq!(list, ["1", "10", "2", "4"]);
    }

    #[test]
    fn nav_list_includes_an_empty_focused_workspace() {
        let list = nav_list(&ws("7", 1), &[ws("1", 1)], &settings());
        assert_eq!(list, ["1", "2", "7"]);
    }

    #[test]
    fn nav_list_drops_a_focused_scratchpad() {
        let list = nav_list(&ws("scratch-music", 1), &[ws("1", 1)], &settings());
        assert_eq!(list, ["1", "2"]);
    }

    #[test]
    fn stdin_lines_end_each_name() {
        assert_eq!(stdin_lines(&["1".into(), "2".into()]), "1\n2\n");
    }

    #[test]
    fn presets_cycle_from_the_first() {
        assert_eq!(next_preset(None, 3), 0);
        assert_eq!(next_preset(Some(0), 3), 1);
        assert_eq!(next_preset(Some(2), 3), 0);
        // A stored index from a longer preset list still lands inside this one.
        assert_eq!(next_preset(Some(7), 3), 2);
    }

    #[test]
    fn preset_points_subtract_both_outer_gaps() {
        assert_eq!(preset_points(1728, 16, 0.5), 848);
        assert_eq!(preset_points(10, 16, 0.5), 0);
    }

    #[test]
    fn scratchpads_are_found_by_name() {
        let settings = settings();
        let pad = settings.scratchpad("volume").unwrap();
        assert_eq!(settings.scratch_workspace(pad), "scratch-volume");
        assert!(settings.scratchpad("nope").is_none());
    }

    #[test]
    fn note_path_uses_the_local_date_and_unix_seconds() {
        let now: jiff::ZonedDateTime = "2026-12-04T09:30:00+11:00[Australia/Sydney]"
            .parse()
            .unwrap();
        assert_eq!(
            note_path(Path::new("/notes"), &now),
            Path::new("/notes/2026-12-04/1796337000.md")
        );
    }
}
