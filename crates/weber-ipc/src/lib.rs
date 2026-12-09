//! Native application backend bulk replies for Weber protocol v1.
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::process::{Child, Command};

#[cfg(unix)]
#[path = "unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

pub const VERSION: u64 = 1;
pub const MAX_BLOB: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Pipe,
    Shared,
    File,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Frame {
    pub id: u64,
    pub length: usize,
    pub transport: Transport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<u64>,
}

pub struct HostSetup(platform::Setup);
pub struct Receiver(platform::Receiver);
pub struct Publisher(platform::Publisher);

impl HostSetup {
    /// Prepare a private handle channel before spawning a backend. Pipe-only
    /// operation remains available if creating the channel fails.
    pub fn prepare(command: &mut Command) -> Self {
        Self(platform::Setup::prepare(command))
    }

    pub fn connect(self, child: &Child) -> Receiver {
        Receiver(self.0.connect(child))
    }
}

impl Publisher {
    /// Call at backend startup, before launching other processes.
    pub fn connect() -> Self {
        Self(platform::Publisher::connect())
    }

    /// Write one complete reply while holding the backend stdout writer.
    /// If preparing a mapping fails, the same reply is sent through the pipe.
    pub fn reply(
        &mut self,
        out: &mut impl Write,
        id: u64,
        requested: Transport,
        bytes: &[u8],
    ) -> io::Result<Transport> {
        validate_length(bytes.len())?;
        let handle = if !bytes.is_empty() && requested != Transport::Pipe {
            self.0.publish(id, requested, bytes).ok()
        } else {
            None
        };
        let transport = if handle.is_some() {
            requested
        } else {
            Transport::Pipe
        };
        let frame = Frame {
            id,
            length: bytes.len(),
            transport,
            handle,
        };
        let mut header = serde_json::to_value(&frame)?;
        header["kind"] = "blob".into();
        serde_json::to_writer(&mut *out, &header)?;
        out.write_all(b"\n")?;
        if transport == Transport::Pipe {
            out.write_all(bytes)?;
        }
        out.flush()?;
        Ok(transport)
    }

    /// The host acknowledges receipt (including rejected mappings). Release any
    /// sender-owned handle that had to stay open for duplication.
    pub fn release(&mut self, id: u64) {
        self.0.release(id);
    }
}

impl Receiver {
    /// Receive into a Vec for callers that require an owned, writable buffer.
    pub fn receive(&self, frame: Frame, input: &mut impl Read) -> io::Result<Vec<u8>> {
        self.receive_bytes(frame, input).map(|bytes| bytes.into())
    }

    /// Validate frame bounds before allocating or mapping. Mapped data stays
    /// read-only and its view remains alive until the last Bytes owner drops.
    pub fn receive_bytes(&self, frame: Frame, input: &mut impl Read) -> io::Result<Bytes> {
        validate_length(frame.length)?;
        match (frame.transport, frame.handle) {
            (Transport::Pipe, None) => {
                let mut bytes = vec![0; frame.length];
                input.read_exact(&mut bytes)?;
                Ok(Bytes::from(bytes))
            }
            (Transport::Shared | Transport::File, Some(handle)) if frame.length > 0 => self
                .0
                .receive(frame.id, frame.transport, handle, frame.length),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid bulk frame",
            )),
        }
    }
}

fn validate_length(length: usize) -> io::Result<()> {
    if length > MAX_BLOB {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Bulk reply exceeds 32 MiB",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Cursor};

    #[test]
    fn pipe_frame_can_contain_a_newline_and_leaves_the_next_json_frame() -> io::Result<()> {
        let mut publisher = Publisher::connect();
        let mut output = Vec::new();
        let data = b"abc\n\0xyz";
        publisher.reply(&mut output, 1, Transport::Pipe, data)?;
        output.extend_from_slice(b"{\"id\":2}\n");
        let mut command = if cfg!(windows) {
            Command::new("cmd")
        } else {
            Command::new("true")
        };
        if cfg!(windows) {
            command.args(["/C", "exit", "0"]);
        }
        let setup = HostSetup::prepare(&mut command);
        let mut child = command.spawn()?;
        let receiver = setup.connect(&child);
        child.wait()?;
        let mut input = BufReader::new(Cursor::new(output));
        let mut line = String::new();
        input.read_line(&mut line)?;
        let frame = serde_json::from_str(&line)?;
        assert_eq!(receiver.receive(frame, &mut input)?, data);
        line.clear();
        input.read_line(&mut line)?;
        assert_eq!(line, "{\"id\":2}\n");
        Ok(())
    }
}
