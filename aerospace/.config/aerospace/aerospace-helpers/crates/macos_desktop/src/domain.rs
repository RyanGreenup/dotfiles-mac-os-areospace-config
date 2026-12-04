//! Script text and output parsing. The lowest layer: no processes run here.

use std::path::Path;

/// JavaScript for Automation that prints the usable size of the focused
/// screen in points, as `<width> <height>`.
pub(crate) const SCREEN_SIZE_JXA: &str = "ObjC.import(\"AppKit\"); \
     var f = $.NSScreen.mainScreen.visibleFrame; \
     Math.round(f.size.width) + \" \" + Math.round(f.size.height)";

/// `AppleScript` that flips the system dark mode setting.
pub(crate) const TOGGLE_DARK_MODE: &str = "tell application \"System Events\" to tell \
     appearance preferences to set dark mode to not dark mode";

/// `AppleScript` that presses Cmd+Space, which opens Spotlight.
pub(crate) const PRESS_SPOTLIGHT: &str =
    "tell application \"System Events\" to key code 49 using command down";

/// The usable area of a screen, in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSize {
    /// Width in points.
    pub width: u32,
    /// Height in points.
    pub height: u32,
}

impl ScreenSize {
    /// Parses the `<width> <height>` that [`SCREEN_SIZE_JXA`] prints.
    pub(crate) fn parse(output: &str) -> Option<Self> {
        let mut parts = output.split_whitespace().map(str::parse);
        let size = Self {
            width: parts.next()?.ok()?,
            height: parts.next()?.ok()?,
        };
        parts.next().is_none().then_some(size)
    }
}

/// Quotes `text` as an `AppleScript` string literal.
///
/// # Examples
///
/// ```
/// assert_eq!(macos_desktop::applescript_string(r#"say "hi" \o/"#), r#""say \"hi\" \\o/""#);
/// ```
pub fn applescript_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

/// The `osascript -e` lines that show `items` in a list and print the choice,
/// or an empty line when the person cancels.
pub(crate) fn choose_from_list_script(items: &[String]) -> [String; 3] {
    let list = items
        .iter()
        .map(|item| applescript_string(item))
        .collect::<Vec<_>>()
        .join(",");
    [
        format!("set r to choose from list {{{list}}} with prompt \"Select\""),
        "if r is false then return \"\"".to_owned(),
        "return item 1 of r".to_owned(),
    ]
}

/// The app name of a `.app` bundle path, such as `Safari` for `/Applications/Safari.app`.
pub(crate) fn app_name(path: &Path) -> Option<String> {
    if path.extension()? != "app" {
        return None;
    }
    Some(path.file_stem()?.to_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_size_parses_two_numbers() {
        assert_eq!(
            ScreenSize::parse("1728 1080\n"),
            Some(ScreenSize {
                width: 1728,
                height: 1080
            })
        );
        assert_eq!(ScreenSize::parse("1728"), None);
        assert_eq!(ScreenSize::parse("1728 1080 3"), None);
        assert_eq!(ScreenSize::parse("wide 1080"), None);
    }

    #[test]
    fn list_script_quotes_each_item() {
        let [first, ..] = choose_from_list_script(&["a\"b".into(), "c".into()]);
        assert_eq!(
            first,
            r#"set r to choose from list {"a\"b","c"} with prompt "Select""#
        );
    }

    #[test]
    fn app_name_strips_the_bundle_extension() {
        assert_eq!(
            app_name(Path::new("/Applications/Safari.app")).as_deref(),
            Some("Safari")
        );
        assert_eq!(app_name(Path::new("/Applications/notes.txt")), None);
    }
}
