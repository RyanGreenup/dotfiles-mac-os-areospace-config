//! The Unix socket that AeroSpace.app listens on. This layer may import `service` and `domain`.

use std::env;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::service::Connection;

/// Return the socket path `/tmp/bobko.aerospace-<user>.sock`.
///
/// Use `USER`, or `LOGNAME` if `USER` is unavailable. Return `None` if the
/// selected name is empty or unavailable.
pub fn default_socket_path() -> Option<PathBuf> {
    let user = env::var("USER")
        .or_else(|_| env::var("LOGNAME"))
        .ok()
        .filter(|user| !user.is_empty())?;
    Some(PathBuf::from(format!("/tmp/bobko.aerospace-{user}.sock")))
}

/// Connects to the socket at `path` and runs the handshake.
///
/// # Errors
///
/// Returns [`Error::Connect`] if the socket cannot be opened, or another error
/// if the handshake fails.
pub fn connect(path: &Path) -> Result<Connection<UnixStream>, Error> {
    let stream = UnixStream::connect(path).map_err(|source| Error::Connect {
        path: path.to_owned(),
        source,
    })?;
    Connection::handshake(stream)
}
