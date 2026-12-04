//! End-to-end tests that run the compiled `aerospace-helpers` binary against a
//! fake AeroSpace server on a real Unix socket.

use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output};
use std::thread::{self, JoinHandle};

use aerospace_socket::{Answer, Request, accept_handshake, read_frame, write_frame};

/// Name of the binary under test.
const NAME: &str = "aerospace-helpers";

/// Path to the binary, which cargo builds before integration tests run.
const BIN: &str = env!("CARGO_BIN_EXE_aerospace-helpers");

/// What one fake server saw: connections accepted and the command lines sent.
#[derive(Debug, Default, PartialEq, Eq)]
struct Seen {
    connections: usize,
    commands: Vec<String>,
}

/// Serve one client connection on `socket`.
///
/// Use matching exit codes and output from `answers`. Unmatched commands succeed
/// with `[]` for `list-` commands and empty output otherwise.
fn fake_server(
    socket: &Path,
    answers: &'static [(&'static str, i32, &'static str)],
) -> JoinHandle<Seen> {
    let listener = UnixListener::bind(socket).unwrap();
    thread::spawn(move || {
        let mut seen = Seen::default();
        let (mut stream, _) = listener.accept().unwrap();
        seen.connections += 1;
        accept_handshake(&mut stream).unwrap();
        while let Ok(request) = read_frame::<_, Request>(&mut stream) {
            let line = request.args.join(" ");
            let empty = if line.starts_with("list-") { "[]" } else { "" };
            let (exit_code, stdout) = answers
                .iter()
                .find(|(args, _, _)| *args == line)
                .map_or((0, empty), |&(_, code, out)| (code, out));
            let answer = Answer {
                exit_code,
                stdout: stdout.into(),
                stderr: if exit_code == 0 { "" } else { "fake failure" }.into(),
                server_version_and_hash: "fake".into(),
            };
            write_frame(&mut stream, &answer).unwrap();
            seen.commands.push(line);
        }
        seen
    })
}

fn cli(arguments: &[&str]) -> Output {
    Command::new(BIN)
        .args(arguments)
        .env_remove("AEROSPACE_HELPERS_SOCKET")
        .env_remove("AEROSPACE_WINDOW_ID")
        .env_remove("AEROSPACE_WORKSPACE")
        .output()
        .unwrap()
}

fn cli_with_socket(socket: &Path, arguments: &[&str]) -> Output {
    let mut all = vec!["--socket", socket.to_str().unwrap()];
    all.extend_from_slice(arguments);
    cli(&all)
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn focus_past_the_edge_runs_every_command_over_one_connection() {
    const WS: &str = "--format %{workspace} %{monitor-id} --json";
    static ANSWERS: [(&str, i32, &str); 3] = [
        ("focus --boundaries-action fail down", 1, ""),
        (
            "list-workspaces --focused --format %{workspace} %{monitor-id} --json",
            0,
            r#"[{"workspace":"1","monitor-id":1}]"#,
        ),
        (
            "list-workspaces --monitor all --empty no --format %{workspace} %{monitor-id} --json",
            0,
            r#"[{"workspace":"1","monitor-id":1},{"workspace":"2","monitor-id":1}]"#,
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("s");
    let server = fake_server(&socket, &ANSWERS);

    let output = cli_with_socket(&socket, &["focus", "down"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let seen = server.join().unwrap();
    assert_eq!(seen.connections, 1);
    assert_eq!(
        seen.commands,
        [
            "focus --boundaries-action fail down".to_owned(),
            format!("list-workspaces --focused {WS}"),
            format!("list-workspaces --monitor all --empty no {WS}"),
            "workspace --stdin next".to_owned(),
        ]
    );
}

#[test]
fn a_failed_command_is_reported_with_its_stderr() {
    static ANSWERS: [(&str, i32, &str); 2] = [
        (
            "list-windows --focused --format %{window-id} %{app-pid} %{window-parent-container-layout} --json",
            0,
            r#"[{"window-id":5,"app-pid":9,"window-parent-container-layout":"v_tiles"}]"#,
        ),
        ("move right", 1, ""),
    ];
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("s");
    let server = fake_server(&socket, &ANSWERS);

    let output = cli_with_socket(&socket, &["expel"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!("{NAME}: `aerospace move right` exited with 1: fake failure\n")
    );
    assert_eq!(server.join().unwrap().commands.len(), 2);
}

#[test]
fn a_missing_server_is_reported() {
    let output = cli(&["--socket", "/nonexistent/aerospace.sock", "nav", "next"]);
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(
        message.contains("can't connect to AeroSpace at /nonexistent/aerospace.sock"),
        "{message}"
    );
}

#[test]
fn an_unknown_scratchpad_fails_before_any_connection() {
    let output = cli(&["--socket", "/nonexistent/aerospace.sock", "scratch", "nope"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(r#"unknown scratchpad "nope""#),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_bad_direction_is_a_usage_error() {
    let output = cli(&["focus", "sideways"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("invalid value 'sideways'"));
}

#[test]
fn no_arguments_prints_help_and_fails() {
    let output = cli(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains(&format!("Usage: {NAME}")));
}

#[test]
fn completions_name_the_binary() {
    let output = cli(&["completions", "bash"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains(NAME));
}
