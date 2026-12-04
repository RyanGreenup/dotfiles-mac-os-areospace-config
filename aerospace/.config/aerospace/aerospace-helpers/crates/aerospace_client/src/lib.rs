//! Typed AeroSpace commands over any transport.
//!
//! [`AeroSpace`] wraps a [`Transport`], normally the Unix socket from
//! `aerospace_socket`. It checks command exit codes and converts failures into
//! [`Error`]. For typed queries, a [`Record`] specifies the `list-*` command
//! and `--format` variables. Serde decodes the server's `--json` response.
//!
//! The modules are layers: `domain` holds the records, `service` the client
//! and the transport trait, and `adapter` the socket transport.
//!
//! # Examples
//!
//! ```no_run
//! use aerospace_client::{AeroSpace, SocketTransport, Workspace};
//!
//! let mut aero = AeroSpace::new(SocketTransport::from_env().expect("USER is set"));
//! let focused = aero.focused_workspace()?;
//! let busy: Vec<Workspace> = aero.list(&["--monitor", "all", "--empty", "no"])?;
//! println!("{} of {} busy workspaces", focused.name, busy.len());
//! # Ok::<(), aerospace_client::Error>(())
//! ```

mod adapter;
mod domain;
mod service;

pub use aerospace_socket::{Answer, Error as SocketError, Request};

pub use crate::adapter::{SocketTransport, context_from_env};
pub use crate::domain::{Context, Layout, Record, Window, WindowId, WindowSummary, Workspace};
pub use crate::service::{AeroSpace, Error, FnTransport, Transport};
