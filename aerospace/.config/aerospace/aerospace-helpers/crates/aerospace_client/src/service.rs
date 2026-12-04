//! The client and the transport it runs on. This layer may import `domain`.

use std::fmt;
use std::io::{Read, Write};

use aerospace_socket::{Answer, Connection, Request};

use crate::domain::{Context, Record, Window, Workspace};

/// Carries one request to the server and brings back its answer.
pub trait Transport {
    /// Sends `request` and waits for the answer.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport fails, not when the command fails.
    fn send(&mut self, request: &Request) -> Result<Answer, aerospace_socket::Error>;
}

impl<S: Read + Write> Transport for Connection<S> {
    fn send(&mut self, request: &Request) -> Result<Answer, aerospace_socket::Error> {
        Connection::send(self, request)
    }
}

/// A transport made from a closure. Tests use it as a fake server.
///
/// # Examples
///
/// ```
/// use aerospace_client::{AeroSpace, Answer, FnTransport};
///
/// let mut aero = AeroSpace::new(FnTransport(|_: &_| {
///     Ok(Answer { stdout: "1".into(), ..Answer::default() })
/// }));
/// assert_eq!(aero.run(&["list-workspaces", "--focused"]).unwrap(), "1");
/// ```
pub struct FnTransport<F>(pub F);

impl<F> fmt::Debug for FnTransport<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FnTransport")
    }
}

impl<F> Transport for FnTransport<F>
where
    F: FnMut(&Request) -> Result<Answer, aerospace_socket::Error>,
{
    fn send(&mut self, request: &Request) -> Result<Answer, aerospace_socket::Error> {
        (self.0)(request)
    }
}

/// Errors from [`AeroSpace`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The transport failed.
    #[error(transparent)]
    Socket(#[from] aerospace_socket::Error),
    /// The command ran and exited with a non-zero code.
    #[error("`aerospace {command}` exited with {exit_code}: {stderr}")]
    Command {
        /// The command line, for messages.
        command: String,
        /// The exit code.
        exit_code: i32,
        /// What the command wrote to standard error.
        stderr: String,
    },
    /// The command printed JSON that does not match the record type.
    #[error("`aerospace {command}` printed unexpected JSON: {source}")]
    Json {
        /// The command line, for messages.
        command: String,
        /// The decoding error.
        source: serde_json::Error,
    },
    /// A query that always prints one record printed none.
    #[error("`aerospace {0}` printed nothing")]
    Empty(String),
}

/// A client for the AeroSpace server.
#[derive(Debug)]
pub struct AeroSpace<T> {
    transport: T,
    context: Context,
}

impl<T: Transport> AeroSpace<T> {
    /// A client that sends over `transport`, with no context.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            context: Context::default(),
        }
    }

    /// Forwards `context` with every request, as the CLI does.
    #[must_use]
    pub fn with_context(mut self, context: Context) -> Self {
        self.context = context;
        self
    }

    /// Sends a raw command and returns the answer, whatever its exit code.
    ///
    /// # Errors
    ///
    /// Returns an error only when the transport fails.
    pub fn send(&mut self, args: &[&str], stdin: &str) -> Result<Answer, Error> {
        let request = Request::new(args.iter().copied())
            .with_stdin(stdin)
            .with_context(self.context.window_id, self.context.workspace.clone());
        Ok(self.transport.send(&request)?)
    }

    /// Runs a command that must succeed, and returns its standard output.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Command`] when the command exits with a non-zero code.
    pub fn run(&mut self, args: &[&str]) -> Result<String, Error> {
        self.run_with_stdin(args, "")
    }

    /// Like [`run`](Self::run), with text for a command that reads `--stdin`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Command`] when the command exits with a non-zero code.
    pub fn run_with_stdin(&mut self, args: &[&str], stdin: &str) -> Result<String, Error> {
        let answer = self.send(args, stdin)?;
        if answer.is_success() {
            Ok(answer.stdout)
        } else {
            Err(Error::Command {
                command: args.join(" "),
                exit_code: answer.exit_code,
                stderr: answer.stderr,
            })
        }
    }

    /// Run a command such as `focus --boundaries-action fail` and report success.
    ///
    /// # Errors
    ///
    /// Returns an error only when the transport fails.
    pub fn attempt(&mut self, args: &[&str]) -> Result<bool, Error> {
        Ok(self.send(args, "")?.is_success())
    }

    /// Lists records of type `R`, with `filters` such as `["--focused"]`.
    ///
    /// # Errors
    ///
    /// Returns an error when the command fails or prints JSON that does not decode as `R`.
    pub fn list<R: Record>(&mut self, filters: &[&str]) -> Result<Vec<R>, Error> {
        let mut args = vec![R::COMMAND];
        args.extend_from_slice(filters);
        args.extend_from_slice(&["--format", R::FORMAT, "--json"]);
        let stdout = self.run(&args)?;
        serde_json::from_str(&stdout).map_err(|source| Error::Json {
            command: args.join(" "),
            source,
        })
    }

    /// The focused workspace.
    ///
    /// # Errors
    ///
    /// Returns an error when the query fails or prints no workspace.
    pub fn focused_workspace(&mut self) -> Result<Workspace, Error> {
        self.list::<Workspace>(&["--focused"])?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Empty("list-workspaces --focused".into()))
    }

    /// Return the focused window, or `None` if the command fails or returns no windows.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport fails or the JSON does not decode.
    pub fn focused_window(&mut self) -> Result<Option<Window>, Error> {
        match self.list::<Window>(&["--focused"]) {
            Ok(windows) => Ok(windows.into_iter().next()),
            // AeroSpace exits non-zero when nothing has focus.
            Err(Error::Command { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The transport, for inspection in tests.
    pub fn transport(&self) -> &T {
        &self.transport
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Layout;

    fn answer(exit_code: i32, stdout: &str) -> Answer {
        Answer {
            exit_code,
            stdout: stdout.into(),
            stderr: if exit_code == 0 { "" } else { "boom" }.into(),
            ..Answer::default()
        }
    }

    #[test]
    fn list_asks_for_json_with_the_record_format() {
        let mut seen = vec![];
        let mut aero = AeroSpace::new(FnTransport(|request: &Request| {
            seen.push(request.args.clone());
            Ok(answer(0, r#"[{"workspace":"2","monitor-id":1}]"#))
        }));
        let focused = aero.focused_workspace().unwrap();
        drop(aero);
        assert_eq!(focused.name, "2");
        assert_eq!(
            seen,
            [[
                "list-workspaces",
                "--focused",
                "--format",
                "%{workspace} %{monitor-id}",
                "--json"
            ]]
        );
    }

    #[test]
    fn run_turns_a_non_zero_exit_into_an_error() {
        let mut aero = AeroSpace::new(FnTransport(|_: &Request| Ok(answer(1, ""))));
        let error = aero.run(&["focus", "left"]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "`aerospace focus left` exited with 1: boom"
        );
        assert!(!aero.attempt(&["focus", "left"]).unwrap());
    }

    #[test]
    fn focused_window_is_none_when_nothing_has_focus() {
        let mut aero = AeroSpace::new(FnTransport(|_: &Request| Ok(answer(1, ""))));
        assert_eq!(aero.focused_window().unwrap(), None);
    }

    #[test]
    fn focused_window_decodes_the_record() {
        let json =
            r#"[{"window-id":9,"app-pid":5,"window-parent-container-layout":"v_accordion"}]"#;
        let mut aero = AeroSpace::new(FnTransport(|_: &Request| Ok(answer(0, json))));
        let window = aero.focused_window().unwrap().unwrap();
        assert_eq!((window.id, window.parent_layout), (9, Layout::VAccordion));
    }

    #[test]
    fn context_travels_with_each_request() {
        let mut seen = vec![];
        let mut aero = AeroSpace::new(FnTransport(|request: &Request| {
            seen.push((request.window_id, request.workspace.clone()));
            Ok(answer(0, ""))
        }))
        .with_context(Context {
            window_id: Some(4),
            workspace: Some("3".into()),
        });
        aero.run(&["close"]).unwrap();
        drop(aero);
        assert_eq!(seen, [(Some(4), Some("3".to_owned()))]);
    }
}
