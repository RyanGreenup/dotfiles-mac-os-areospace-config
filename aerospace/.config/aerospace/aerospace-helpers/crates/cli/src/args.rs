//! Command line definition.
//!
//! Each subcommand is one bind in `aerospace.toml`, such as
//! `alt-j = 'exec-and-forget aerospace-helpers focus down'`.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use aerospace_helpers::{Axis, Horizontal, Step, Vertical};

/// Environment variable that supplies `--socket` when the flag is absent.
const SOCKET_ENV: &str = "AEROSPACE_HELPERS_SOCKET";

#[derive(Debug, Parser)]
#[command(
    version,
    about = "niri-style binds for AeroSpace, over one socket connection per bind",
    arg_required_else_help = true
)]
pub(crate) struct Cli {
    /// AeroSpace server socket [default: /tmp/bobko.aerospace-$USER.sock]
    #[arg(long, env = SOCKET_ENV, value_name = "PATH", global = true)]
    pub(crate) socket: Option<PathBuf>,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Focus the window above or below, or the neighbouring workspace past the edge
    Focus {
        /// Direction
        direction: VerticalArg,
    },
    /// Move the window up or down, or to the neighbouring workspace past the edge
    Move {
        /// Direction
        direction: VerticalArg,
    },
    /// Step to the next or previous workspace, skipping scratchpads
    Nav {
        /// Which way
        step: StepArg,
    },
    /// Send the window to the next or previous workspace and follow it
    Send {
        /// Which way
        step: StepArg,
    },
    /// Pull the window into the neighbouring column, or push it out of its own
    ConsumeOrExpel {
        /// Direction
        direction: HorizontalArg,
    },
    /// Push the window out of its column
    Expel,
    /// Cycle the window through the preset widths or heights
    Preset {
        /// Dimension
        axis: AxisArg,
    },
    /// Toggle a scratchpad workspace (term, music, volume)
    Scratch {
        /// Scratchpad name
        name: String,
    },
    /// Swap the workspaces of two monitors
    SwapWorkspaces,
    /// Pick a window from a list and focus it
    Jump,
    /// Pick an installed app and open it
    Apps,
    /// Open Raycast, or Spotlight when Raycast is absent
    Launcher,
    /// Force-kill the app that owns the focused window
    Kill,
    /// Switch between light and dark mode
    ThemeToggle,
    /// Create a timestamped note and open it in Neovide
    Note,
    /// Print shell completions to stdout
    #[command(hide = true)]
    Completions {
        /// Shell to generate completions for
        shell: Shell,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum VerticalArg {
    Up,
    Down,
}

impl From<VerticalArg> for Vertical {
    fn from(arg: VerticalArg) -> Self {
        match arg {
            VerticalArg::Up => Self::Up,
            VerticalArg::Down => Self::Down,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum HorizontalArg {
    Left,
    Right,
}

impl From<HorizontalArg> for Horizontal {
    fn from(arg: HorizontalArg) -> Self {
        match arg {
            HorizontalArg::Left => Self::Left,
            HorizontalArg::Right => Self::Right,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum StepArg {
    Next,
    Prev,
}

impl From<StepArg> for Step {
    fn from(arg: StepArg) -> Self {
        match arg {
            StepArg::Next => Self::Next,
            StepArg::Prev => Self::Prev,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum AxisArg {
    Width,
    Height,
}

impl From<AxisArg> for Axis {
    fn from(arg: AxisArg) -> Self {
        match arg {
            AxisArg::Width => Self::Width,
            AxisArg::Height => Self::Height,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::Cli;

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }
}
