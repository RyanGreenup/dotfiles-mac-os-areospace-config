//! The socket transport and the environment. This layer may import `service` and `domain`.

use std::env;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use aerospace_socket::{Answer, Connection, Request};

use crate::domain::Context;
use crate::service::Transport;

/// Define a Unix socket transport that connects on its first request.
#[derive(Debug)]
pub struct SocketTransport {
    path: PathBuf,
    connection: Option<Connection<UnixStream>>,
}

impl SocketTransport {
    /// A transport for the socket at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            connection: None,
        }
    }

    /// A transport for the default socket path of the current user.
    /// `None` when the user name is unknown.
    pub fn from_env() -> Option<Self> {
        aerospace_socket::default_socket_path().map(Self::new)
    }
}

impl Transport for SocketTransport {
    fn send(&mut self, request: &Request) -> Result<Answer, aerospace_socket::Error> {
        let connection = match &mut self.connection {
            Some(connection) => connection,
            slot @ None => slot.insert(aerospace_socket::connect(&self.path)?),
        };
        connection.send(request)
    }
}

/// Reads `AEROSPACE_WINDOW_ID` and `AEROSPACE_WORKSPACE`, as the CLI does.
pub fn context_from_env() -> Context {
    Context {
        window_id: env::var("AEROSPACE_WINDOW_ID")
            .ok()
            .and_then(|id| id.parse().ok()),
        workspace: env::var("AEROSPACE_WORKSPACE")
            .ok()
            .filter(|name| !name.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::thread;

    use aerospace_socket::{accept_handshake, read_frame, write_frame};

    use super::*;

    #[test]
    fn connects_once_and_reuses_the_connection() {
        let dir = env::temp_dir().join(format!("aerospace-client-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let mut connections = 0;
            let mut requests = 0;
            // Accept until the client hangs up its only connection.
            let (mut stream, _) = listener.accept().unwrap();
            connections += 1;
            accept_handshake(&mut stream).unwrap();
            while let Ok(request) = read_frame::<_, Request>(&mut stream) {
                requests += 1;
                let answer = Answer {
                    stdout: request.args.join(" "),
                    ..Answer::default()
                };
                write_frame(&mut stream, &answer).unwrap();
            }
            (connections, requests)
        });

        let mut transport = SocketTransport::new(&path);
        for _ in 0..3 {
            let answer = transport.send(&Request::new(["list-monitors"])).unwrap();
            assert_eq!(answer.stdout, "list-monitors");
        }
        drop(transport);
        assert_eq!(server.join().unwrap(), (1, 3));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_socket_names_the_path() {
        let mut transport = SocketTransport::new("/nonexistent/aerospace.sock");
        let error = transport
            .send(&Request::new(["list-monitors"]))
            .unwrap_err();
        assert!(
            error.to_string().contains("/nonexistent/aerospace.sock"),
            "{error}"
        );
    }
}
