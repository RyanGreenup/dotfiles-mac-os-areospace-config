//! Wiring to the real socket and macOS. This layer may import `service` and `domain`.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

use aerospace_client::{AeroSpace, SocketTransport, context_from_env};
use macos_desktop::ScreenSize;

use crate::domain::Settings;
use crate::service::{Desktop, Error, Helpers, State};

/// The editor that `note` opens.
const EDITOR: &str = "neovide";

/// [`Desktop`] on macOS, through the `macos_desktop` crate.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacDesktop;

impl Desktop for MacDesktop {
    fn screen_size(&mut self) -> Option<ScreenSize> {
        macos_desktop::screen_size()
    }

    fn pick(&mut self, items: &[String]) -> io::Result<Option<String>> {
        macos_desktop::pick(items)
    }

    fn open_app(&mut self, name: &str) -> io::Result<()> {
        macos_desktop::open_app(name)
    }

    fn open_bundle(&mut self, bundle_id: &str) -> io::Result<()> {
        macos_desktop::open_bundle(bundle_id)
    }

    fn open_url(&mut self, url: &str) -> io::Result<()> {
        macos_desktop::open_url(url)
    }

    fn open_launcher(&mut self) -> io::Result<()> {
        macos_desktop::open_launcher()
    }

    fn toggle_dark_mode(&mut self) -> io::Result<()> {
        macos_desktop::toggle_dark_mode()
    }

    fn force_kill(&mut self, pid: i32) -> io::Result<()> {
        macos_desktop::force_kill(pid)
    }

    fn installed_apps(&mut self) -> Vec<String> {
        macos_desktop::installed_apps()
    }

    fn edit(&mut self, path: &Path) -> io::Result<()> {
        macos_desktop::spawn_detached(EDITOR, [path])
    }

    fn now(&mut self) -> jiff::ZonedDateTime {
        jiff::ZonedDateTime::now()
    }
}

/// Build the niri binds for this Mac.
///
/// Use [`Settings::niri`] and state in `$TMPDIR/aerospace-niri`. If `socket`
/// is absent, use the current user's socket. Connect only when a bind needs AeroSpace.
///
/// # Errors
///
/// Returns [`Error::NoSocketPath`] when `socket` is `None` and the user name is unknown.
pub fn niri(socket: Option<PathBuf>) -> Result<Helpers<SocketTransport, MacDesktop>, Error> {
    let transport = match socket {
        Some(path) => SocketTransport::new(path),
        None => SocketTransport::from_env().ok_or(Error::NoSocketPath)?,
    };
    let home = env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let tmp = env::var_os("TMPDIR").map_or_else(env::temp_dir, PathBuf::from);
    Ok(Helpers::new(
        AeroSpace::new(transport).with_context(context_from_env()),
        MacDesktop,
        Settings::niri(&home),
        State::new(tmp.join("aerospace-niri")),
    ))
}
