//! Framing and the handshake, over any byte stream. This layer may import `domain`.
//!
//! Every function is generic over [`Read`] and [`Write`], so tests run against
//! an in-memory pipe or a socket pair instead of a live AeroSpace.

use std::io::{Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::domain::{Answer, PROTOCOL_VERSION, Request};
use crate::error::Error;

/// Writes `value` as one frame: a little-endian `u32` byte count, then the JSON.
///
/// # Errors
///
/// Returns an error when `value` does not serialize, when the JSON is longer
/// than `u32::MAX` bytes, or when the write fails.
pub fn write_frame<W: Write>(writer: &mut W, value: &impl Serialize) -> Result<(), Error> {
    let payload = serde_json::to_vec(value)?;
    let len = u32::try_from(payload.len()).map_err(|_| Error::FrameTooLarge(payload.len()))?;
    // One buffer, one write: the server reads the prefix and the body together.
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&payload);
    writer.write_all(&frame)?;
    writer.flush()?;
    Ok(())
}

/// Reads one frame and decodes its JSON as `T`.
///
/// # Errors
///
/// Returns an error when the stream ends early, the read fails, or the JSON
/// does not decode as `T`.
pub fn read_frame<R: Read, T: DeserializeOwned>(reader: &mut R) -> Result<T, Error> {
    let len = read_u32(reader)?;
    let len = usize::try_from(len).map_err(|_| Error::FrameTooLarge(usize::MAX))?;
    let mut payload = vec![0; len];
    reader.read_exact(&mut payload)?;
    Ok(serde_json::from_slice(&payload)?)
}

/// Accept a client handshake and reply with [`PROTOCOL_VERSION`].
///
/// Fake servers in tests use this function.
///
/// # Errors
///
/// Returns an error when the stream fails, or
/// [`Error::VersionMismatch`] when the client speaks another version.
pub fn accept_handshake<S: Read + Write>(stream: &mut S) -> Result<(), Error> {
    let client = read_u32(stream)?;
    write_u32(stream, PROTOCOL_VERSION)?;
    if client == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(Error::VersionMismatch {
            client,
            server: PROTOCOL_VERSION,
        })
    }
}

fn read_u32<R: Read>(reader: &mut R) -> Result<u32, Error> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn write_u32<W: Write>(writer: &mut W, value: u32) -> Result<(), Error> {
    writer.write_all(&value.to_le_bytes())?;
    writer.flush()?;
    Ok(())
}

/// Define an open, handshaken connection that supports multiple requests.
#[derive(Debug)]
pub struct Connection<S> {
    stream: S,
}

impl<S: Read + Write> Connection<S> {
    /// Runs the client half of the handshake on `stream`.
    ///
    /// # Errors
    ///
    /// Returns an error when the stream fails, or
    /// [`Error::VersionMismatch`] when the server speaks another version.
    pub fn handshake(mut stream: S) -> Result<Self, Error> {
        write_u32(&mut stream, PROTOCOL_VERSION)?;
        let server = read_u32(&mut stream)?;
        if server != PROTOCOL_VERSION {
            return Err(Error::VersionMismatch {
                client: PROTOCOL_VERSION,
                server,
            });
        }
        Ok(Self { stream })
    }

    /// Sends one request and waits for its answer.
    ///
    /// A failed command still returns `Ok`. Check [`Answer::exit_code`].
    ///
    /// # Errors
    ///
    /// Returns an error if framing, JSON decoding, or stream I/O fails.
    pub fn send(&mut self, request: &Request) -> Result<Answer, Error> {
        write_frame(&mut self.stream, request)?;
        read_frame(&mut self.stream)
    }

    /// Gives back the underlying stream.
    pub fn into_inner(self) -> S {
        self.stream
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor};
    use std::os::unix::net::UnixStream;
    use std::thread;

    use super::*;

    /// Answers each request with its own arguments joined by spaces.
    fn echo_server(mut stream: UnixStream) -> Vec<Request> {
        accept_handshake(&mut stream).unwrap();
        let mut seen = vec![];
        while let Ok(request) = read_frame::<_, Request>(&mut stream) {
            let answer = Answer {
                exit_code: 0,
                stdout: request.args.join(" "),
                ..Answer::default()
            };
            write_frame(&mut stream, &answer).unwrap();
            seen.push(request);
        }
        seen
    }

    #[test]
    fn frame_has_a_little_endian_length_prefix() {
        let mut buf = vec![];
        write_frame(&mut buf, &"ab").unwrap();
        assert_eq!(buf, b"\x04\0\0\0\"ab\"");
        let back: String = read_frame(&mut Cursor::new(buf)).unwrap();
        assert_eq!(back, "ab");
    }

    #[test]
    fn short_frame_is_an_error() {
        let result: Result<String, _> = read_frame(&mut Cursor::new(b"\x09\0\0\0\"ab\""));
        let Err(Error::Io(error)) = result else {
            panic!("expected an I/O error, got {result:?}");
        };
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn one_connection_carries_many_requests() {
        let (client, server) = UnixStream::pair().unwrap();
        let server = thread::spawn(move || echo_server(server));

        let mut connection = Connection::handshake(client).unwrap();
        let first = connection.send(&Request::new(["focus", "left"])).unwrap();
        let second = connection
            .send(&Request::new(["workspace", "--stdin", "next"]).with_stdin("1\n2\n"))
            .unwrap();
        drop(connection);

        assert_eq!(first.stdout, "focus left");
        assert_eq!(second.stdout, "workspace --stdin next");
        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[1].stdin, "1\n2\n");
    }

    #[test]
    fn handshake_rejects_another_version() {
        let (client, mut server) = UnixStream::pair().unwrap();
        let server = thread::spawn(move || {
            read_u32(&mut server).unwrap();
            write_u32(&mut server, 7).unwrap();
        });
        let result = Connection::handshake(client);
        server.join().unwrap();
        assert!(
            matches!(
                result,
                Err(Error::VersionMismatch {
                    client: 1,
                    server: 7
                })
            ),
            "{result:?}"
        );
    }
}
