//! Wire types of the protocol. The lowest layer: it imports no other layer.
//!
//! The field names and shapes mirror `ClientRequest` and `ServerAnswer` in
//! AeroSpace `Sources/Common/model/clientServer.swift`.

use serde::{Deserialize, Serialize};

/// The protocol version this crate speaks. The server rejects any other.
pub const PROTOCOL_VERSION: u32 = 1;

/// Define a server command with the same arguments as the CLI.
///
/// `window_id` and `workspace` carry `AEROSPACE_WINDOW_ID` and
/// `AEROSPACE_WORKSPACE` from AeroSpace callbacks. The server expects both keys,
/// so they serialize as `null` when unset.
///
/// # Examples
///
/// ```
/// use aerospace_socket::Request;
///
/// let request = Request::new(["workspace", "--stdin", "next"]).with_stdin("1\n2\n");
/// assert_eq!(
///     serde_json::to_string(&request).unwrap(),
///     r#"{"args":["workspace","--stdin","next"],"stdin":"1\n2\n","windowId":null,"workspace":null}"#,
/// );
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// Command and arguments, such as `["focus", "left"]`.
    pub args: Vec<String>,
    /// Text the command reads when it gets `--stdin`.
    pub stdin: String,
    /// The window the command acts on when it has no explicit target.
    pub window_id: Option<u64>,
    /// The workspace the command acts on when it has no explicit target.
    pub workspace: Option<String>,
}

impl Request {
    /// A request with these arguments, empty stdin and no context.
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            args: args.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Sets the text that the command reads with `--stdin`.
    #[must_use]
    pub fn with_stdin(mut self, stdin: impl Into<String>) -> Self {
        self.stdin = stdin.into();
        self
    }

    /// Sets the window and workspace context.
    #[must_use]
    pub fn with_context(mut self, window_id: Option<u64>, workspace: Option<String>) -> Self {
        self.window_id = window_id;
        self.workspace = workspace;
        self
    }
}

/// The server's answer to one [`Request`]: what the CLI would print and exit with.
///
/// # Examples
///
/// ```
/// use aerospace_socket::Answer;
///
/// let answer: Answer = serde_json::from_str(
///     r#"{"exitCode":0,"stdout":"1","stderr":"","serverVersionAndHash":"0.20.0 abc"}"#,
/// )
/// .unwrap();
/// assert!(answer.is_success());
/// assert_eq!(answer.stdout, "1");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// Exit code the CLI would return. `0` is success.
    pub exit_code: i32,
    /// Standard output, without a trailing newline.
    #[serde(default)]
    pub stdout: String,
    /// Standard error, without a trailing newline.
    #[serde(default)]
    pub stderr: String,
    /// Version and git hash of the running AeroSpace.app.
    #[serde(default)]
    pub server_version_and_hash: String,
}

impl Answer {
    /// Whether the command exited with code `0`.
    pub fn is_success(&self) -> bool {
        self.exit_code == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_sends_explicit_nulls_for_missing_context() {
        let json = serde_json::to_value(Request::new(["focus", "left"])).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "args": ["focus", "left"],
                "stdin": "",
                "windowId": null,
                "workspace": null,
            })
        );
    }

    #[test]
    fn request_carries_context() {
        let request = Request::new(["close"]).with_context(Some(42), Some("2".into()));
        let json = serde_json::to_value(request).unwrap();
        assert_eq!(json["windowId"], 42);
        assert_eq!(json["workspace"], "2");
    }

    #[test]
    fn answer_tolerates_missing_output_fields() {
        let answer: Answer = serde_json::from_str(r#"{"exitCode":1}"#).unwrap();
        assert!(!answer.is_success());
        assert_eq!(answer.stdout, "");
    }
}
