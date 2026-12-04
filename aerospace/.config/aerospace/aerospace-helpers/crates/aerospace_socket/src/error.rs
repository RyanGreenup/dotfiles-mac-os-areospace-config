//! The error type that every layer of the crate returns.

use std::io;
use std::path::PathBuf;

/// Everything that can go wrong between the client and the server.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The socket could not be opened.
    #[error("can't connect to AeroSpace at {}: {source} (is AeroSpace.app running?)", path.display())]
    Connect {
        /// The socket path.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// Reading or writing the socket failed, or the server hung up.
    #[error("AeroSpace socket I/O failed: {0}")]
    Io(#[from] io::Error),
    /// A frame did not hold the expected JSON.
    #[error("AeroSpace socket carried invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The server speaks another protocol version.
    #[error(
        "AeroSpace socket protocol mismatch: client speaks version {client}, server speaks \
         version {server} (restart AeroSpace.app after an update)"
    )]
    VersionMismatch {
        /// The version this crate speaks.
        client: u32,
        /// The version the server answered with.
        server: u32,
    },
    /// A frame is longer than its `u32` length prefix can state.
    #[error("frame of {0} bytes does not fit the u32 length prefix")]
    FrameTooLarge(usize),
}
