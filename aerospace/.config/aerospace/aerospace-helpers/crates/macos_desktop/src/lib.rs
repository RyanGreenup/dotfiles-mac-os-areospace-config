//! Run macOS desktop actions through external programs.
//!
//! `osascript` reads screen size, shows a pick list, toggles dark mode and
//! presses Cmd+Space. `open` starts apps and URLs. When installed, `choose`
//! (`brew install choose-gui`) provides a fuzzy pick list.
//!
//! `domain` builds scripts and parses output for platform-independent tests.
//! `adapter` runs the programs.

mod adapter;
mod domain;

pub use crate::adapter::{
    force_kill, installed_apps, open_app, open_bundle, open_launcher, open_url, pick, screen_size,
    spawn_detached, toggle_dark_mode,
};
pub use crate::domain::{ScreenSize, applescript_string};
