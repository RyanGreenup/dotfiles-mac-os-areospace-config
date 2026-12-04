//! niri-style window management on top of AeroSpace.
//!
//! [`Helpers`] implements niri binds that a single AeroSpace command cannot
//! express, such as focusing the window below or the next workspace.
//! Each bind sends its AeroSpace traffic over one socket connection.
//!
//! `domain` holds settings and pure decisions. `service` implements the binds
//! against [`Transport`] and [`Desktop`], and `adapter` connects them to
//! the real socket and macOS.
//!
//! [`Transport`]: aerospace_client::Transport

mod adapter;
mod domain;
mod service;

pub use crate::adapter::{MacDesktop, niri};
pub use crate::domain::{Axis, Horizontal, Scratchpad, Settings, Step, Vertical};
pub use crate::service::{Desktop, Error, Helpers, State};
