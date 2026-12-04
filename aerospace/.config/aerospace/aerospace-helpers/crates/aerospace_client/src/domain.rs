//! Define records for `list-*` commands and the request context.
//!
//! With `--json`, AeroSpace uses `--format` variable names as object keys, such
//! as `{"window-id": 7}`. Unresolved values can be strings such as
//! `"NULL-MONITOR-ID"`. Nullable integer fields decode strings as `None`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

/// Define a record printed as JSON by a `list-*` command.
///
/// `FORMAT` must contain exactly the variables for the serde fields, separated by spaces.
/// AeroSpace permits no other content in `--format` with `--json`.
pub trait Record: DeserializeOwned {
    /// The command that lists records of this type, such as `list-windows`.
    const COMMAND: &'static str;
    /// The `--format` value that prints every field.
    const FORMAT: &'static str;
}

/// The window and workspace that AeroSpace sets for callbacks through
/// `AEROSPACE_WINDOW_ID` and `AEROSPACE_WORKSPACE`. The CLI forwards both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// Value of `AEROSPACE_WINDOW_ID`.
    pub window_id: Option<u64>,
    /// Value of `AEROSPACE_WORKSPACE`.
    pub workspace: Option<String>,
}

/// A workspace and the monitor it is on.
///
/// # Examples
///
/// ```
/// use aerospace_client::Workspace;
///
/// let all: Vec<Workspace> = serde_json::from_str(
///     r#"[{"workspace": "1", "monitor-id": 2}, {"workspace": "x", "monitor-id": "NULL-MONITOR-ID"}]"#,
/// )
/// .unwrap();
/// assert_eq!(all[0].monitor_id, Some(2));
/// assert_eq!(all[1].monitor_id, None);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Workspace {
    /// Workspace name.
    #[serde(rename = "workspace")]
    pub name: String,
    /// One-based monitor id, `None` when AeroSpace does not know it.
    #[serde(rename = "monitor-id", deserialize_with = "nullable")]
    pub monitor_id: Option<u32>,
}

impl Record for Workspace {
    const COMMAND: &'static str = "list-workspaces";
    const FORMAT: &'static str = "%{workspace} %{monitor-id}";
}

/// Describe a window without querying its title, which AeroSpace reads from each app.
///
/// # Examples
///
/// ```
/// use aerospace_client::{Layout, Window};
///
/// let window: Window = serde_json::from_str(
///     r#"{"window-id": 7, "app-pid": 301, "window-parent-container-layout": "v_tiles"}"#,
/// )
/// .unwrap();
/// assert!(window.parent_layout.is_vertical());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Window {
    /// AeroSpace window id.
    #[serde(rename = "window-id")]
    pub id: u32,
    /// Process id of the app that owns the window.
    #[serde(rename = "app-pid")]
    pub app_pid: i32,
    /// Layout of the container the window sits in.
    #[serde(rename = "window-parent-container-layout")]
    pub parent_layout: Layout,
}

impl Record for Window {
    const COMMAND: &'static str = "list-windows";
    const FORMAT: &'static str = "%{window-id} %{app-pid} %{window-parent-container-layout}";
}

/// Identify a window without querying its layout.
///
/// An id always resolves, but a layout can fail for a window without a parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct WindowId {
    /// AeroSpace window id.
    #[serde(rename = "window-id")]
    pub id: u32,
}

impl Record for WindowId {
    const COMMAND: &'static str = "list-windows";
    const FORMAT: &'static str = "%{window-id}";
}

/// A window as a person would pick it from a list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WindowSummary {
    /// AeroSpace window id.
    #[serde(rename = "window-id")]
    pub id: u32,
    /// Name of the workspace the window is on.
    pub workspace: String,
    /// Name of the app that owns the window.
    #[serde(rename = "app-name")]
    pub app_name: String,
    /// Window title.
    #[serde(rename = "window-title")]
    pub title: String,
}

impl Record for WindowSummary {
    const COMMAND: &'static str = "list-windows";
    const FORMAT: &'static str = "%{window-id} %{workspace} %{app-name} %{window-title}";
}

/// Layout of a window's parent container (`%{window-parent-container-layout}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Side by side.
    HTiles,
    /// Stacked top to bottom, a niri column.
    VTiles,
    /// Horizontal accordion.
    HAccordion,
    /// Vertical accordion.
    VAccordion,
    /// Floating window.
    Floating,
    /// macOS native full screen.
    MacosNativeFullscreen,
    /// A window of a hidden app.
    MacosNativeWindowOfHiddenApp,
    /// A minimized window.
    MacosNativeMinimized,
    /// Anything newer or unresolved, such as `NULL-WINDOW-LAYOUT`.
    #[serde(other)]
    Other,
}

impl Layout {
    /// Whether the container stacks its children vertically.
    pub fn is_vertical(self) -> bool {
        matches!(self, Self::VTiles | Self::VAccordion)
    }
}

/// Decode an integer, or any string as `None`.
fn nullable<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrNull {
        Int(u32),
        Null(#[expect(dead_code, reason = "only the variant matters")] String),
    }
    Ok(match IntOrNull::deserialize(deserializer)? {
        IntOrNull::Int(value) => Some(value),
        IntOrNull::Null(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON keys a record's `FORMAT` produces.
    fn format_keys<R: Record>() -> Vec<&'static str> {
        R::FORMAT
            .split(' ')
            .map(|var| var.trim_start_matches("%{").trim_end_matches('}'))
            .collect()
    }

    fn object(pairs: &[(&str, serde_json::Value)]) -> serde_json::Value {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }

    #[test]
    fn workspace_format_matches_its_fields() {
        let keys = format_keys::<Workspace>();
        let json = object(&[(keys[0], "1".into()), (keys[1], 3.into())]);
        let workspace: Workspace = serde_json::from_value(json).unwrap();
        assert_eq!(workspace.monitor_id, Some(3));
    }

    #[test]
    fn window_format_matches_its_fields() {
        let keys = format_keys::<Window>();
        let json = object(&[
            (keys[0], 7.into()),
            (keys[1], 301.into()),
            (keys[2], "h_tiles".into()),
        ]);
        let window: Window = serde_json::from_value(json).unwrap();
        assert_eq!(window.parent_layout, Layout::HTiles);
    }

    #[test]
    fn window_summary_format_matches_its_fields() {
        let keys = format_keys::<WindowSummary>();
        let json = object(&[
            (keys[0], 7.into()),
            (keys[1], "2".into()),
            (keys[2], "Safari".into()),
            (keys[3], "Docs".into()),
        ]);
        let summary: WindowSummary = serde_json::from_value(json).unwrap();
        assert_eq!(summary.app_name, "Safari");
    }

    #[test]
    fn unknown_layout_is_other() {
        let layout: Layout = serde_json::from_str(r#""NULL-WINDOW-LAYOUT""#).unwrap();
        assert_eq!(layout, Layout::Other);
        assert!(!layout.is_vertical());
    }
}
