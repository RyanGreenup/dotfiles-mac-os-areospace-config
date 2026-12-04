//! Client side of the AeroSpace server socket protocol.
//!
//! Send multiple commands over one Unix socket connection instead of starting
//! the `aerospace` CLI for each command.
//!
//! The protocol, as of AeroSpace `SOCKET_PROTOCOL_VERSION` 1:
//!
//! 1. The client connects to `/tmp/bobko.aerospace-<user>.sock`.
//! 2. The client writes its protocol version as a little-endian `u32`. The
//!    server replies with its version.
//! 3. The client sends each [`Request`] as JSON with a little-endian `u32`
//!    byte-count prefix. The server replies with an [`Answer`] in the same
//!    frame format. The connection stays open for more requests.
//!
//! The modules are layers: `domain` holds the wire types, `service` the
//! framing over any [`Read`](std::io::Read) + [`Write`](std::io::Write) stream,
//! and `adapter` the Unix socket.
//!
//! # Examples
//!
//! ```no_run
//! use aerospace_socket::{Request, connect, default_socket_path};
//!
//! let path = default_socket_path().expect("USER is set");
//! let mut connection = connect(&path)?;
//! let answer = connection.send(&Request::new(["list-workspaces", "--focused"]))?;
//! print!("{}", answer.stdout);
//! # Ok::<(), aerospace_socket::Error>(())
//! ```

mod adapter;
mod domain;
mod error;
mod service;

pub use crate::adapter::{connect, default_socket_path};
pub use crate::domain::{Answer, PROTOCOL_VERSION, Request};
pub use crate::error::Error;
pub use crate::service::{Connection, accept_handshake, read_frame, write_frame};
