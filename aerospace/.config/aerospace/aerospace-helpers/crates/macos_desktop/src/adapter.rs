//! Runs the macOS programs. This layer may import `domain`.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use crate::domain::{
    PRESS_SPOTLIGHT, SCREEN_SIZE_JXA, ScreenSize, TOGGLE_DARK_MODE, app_name,
    choose_from_list_script,
};

/// Directories that hold apps, searched by [`installed_apps`].
const APP_DIRS: [&str; 4] = [
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
];

/// Where Raycast installs.
const RAYCAST: &str = "/Applications/Raycast.app";

/// Runs `command`, feeds it `input`, and returns its standard output.
fn output(command: &mut Command, input: Option<&str>) -> io::Result<String> {
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .spawn()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(input.as_bytes())?;
    }
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err(io::Error::other(format!(
            "{} failed with {}",
            command.get_program().display(),
            result.status
        )));
    }
    String::from_utf8(result.stdout).map_err(io::Error::other)
}

fn osascript<I, S>(lines: I) -> io::Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new("osascript");
    for line in lines {
        command.arg("-e").arg(line);
    }
    output(&mut command, None)
}

fn open<I, S>(args: I) -> io::Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    output(Command::new("open").args(args), None).map(drop)
}

/// Get the usable size of the focused screen.
///
/// If `osascript` fails or its output cannot be parsed, return `None`.
pub fn screen_size() -> Option<ScreenSize> {
    let out = output(
        Command::new("osascript").args(["-l", "JavaScript", "-e", SCREEN_SIZE_JXA]),
        None,
    )
    .ok()?;
    ScreenSize::parse(&out)
}

/// Pick an item, or return `None` for an empty list or a cancelled selection.
///
/// Use `choose` when available, otherwise use an `AppleScript` list.
/// Errors from `choose` other than a missing executable also return `None`.
///
/// # Errors
///
/// If `choose` is missing and `osascript` fails, return an error.
pub fn pick(items: &[String]) -> io::Result<Option<String>> {
    if items.is_empty() {
        return Ok(None);
    }
    let picked = match output(
        &mut Command::new("choose"),
        Some(&(items.join("\n") + "\n")),
    ) {
        Ok(picked) => picked,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            osascript(choose_from_list_script(items))?
        }
        // choose exits non-zero when the person presses Escape.
        Err(_) => String::new(),
    };
    let picked = picked.trim();
    Ok((!picked.is_empty()).then(|| picked.to_owned()))
}

/// Opens the app with this name, as `open -a` does.
///
/// # Errors
///
/// Returns an error when `open` fails.
pub fn open_app(name: &str) -> io::Result<()> {
    open(["-a", name])
}

/// Opens the app with this bundle id, as `open -b` does.
///
/// # Errors
///
/// Returns an error when `open` fails.
pub fn open_bundle(bundle_id: &str) -> io::Result<()> {
    open(["-b", bundle_id])
}

/// Opens a URL, such as a System Settings pane.
///
/// # Errors
///
/// Returns an error when `open` fails.
pub fn open_url(url: &str) -> io::Result<()> {
    open([url])
}

/// Opens Raycast when it is installed, else Spotlight (Cmd+Space).
///
/// The Spotlight path needs macOS to allow System Events automation.
///
/// # Errors
///
/// Returns an error when `open` or `osascript` fails.
pub fn open_launcher() -> io::Result<()> {
    if Path::new(RAYCAST).is_dir() {
        open_app("Raycast")
    } else {
        osascript([PRESS_SPOTLIGHT]).map(drop)
    }
}

/// Switches between light and dark mode.
///
/// # Errors
///
/// Returns an error when `osascript` fails.
pub fn toggle_dark_mode() -> io::Result<()> {
    osascript([TOGGLE_DARK_MODE]).map(drop)
}

/// Sends `SIGKILL` to `pid`.
///
/// # Errors
///
/// Returns an error when `kill` fails, such as for a process that is gone.
pub fn force_kill(pid: i32) -> io::Result<()> {
    output(
        Command::new("/bin/kill").args(["-9", &pid.to_string()]),
        None,
    )
    .map(drop)
}

/// Starts `program` with `args` and returns without waiting for it.
///
/// # Errors
///
/// Returns an error when the program cannot start.
pub fn spawn_detached<I, S>(program: &str, args: I) -> io::Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .spawn()
        .map(drop)
}

/// Names of the apps in `/Applications`, `/System/Applications`, their
/// `Utilities` folders and `~/Applications`, sorted and without duplicates.
pub fn installed_apps() -> Vec<String> {
    let home_apps = env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications"));
    let dirs = APP_DIRS.iter().map(PathBuf::from).chain(home_apps);
    let mut names = BTreeSet::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        names.extend(
            entries
                .flatten()
                .filter_map(|entry| app_name(&entry.path())),
        );
    }
    names.into_iter().collect()
}
