//! the pipe to the Discord app on this computer: frames of an opcode, a length and JSON

use std::io::{self, Read, Write};

use serde_json::Value;

pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

/// Discord's own frames are small, a bigger length is a broken pipe
const LONGEST: usize = 64 * 1024;

pub struct Pipe {
    #[cfg(windows)]
    end: std::fs::File,
    #[cfg(unix)]
    end: std::os::unix::net::UnixStream,
}

/// the pipes Discord may be listening on, the one DISCORD_INSTANCE_ID names alone when set, as Discord's own SDKs do
fn numbers() -> Vec<u32> {
    match std::env::var("DISCORD_INSTANCE_ID").ok().and_then(|id| id.trim().parse().ok()) {
        Some(number) => vec![number],
        None => (0..10).collect(),
    }
}

impl Pipe {
    /// the first pipe Discord answers on, none when it isn't running
    pub fn open() -> Option<Pipe> {
        numbers().into_iter().find_map(|number| Pipe::open_number(number).ok())
    }

    #[cfg(windows)]
    fn open_number(number: u32) -> io::Result<Pipe> {
        let end = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{number}"))?;
        Ok(Pipe { end })
    }

    #[cfg(unix)]
    fn open_number(number: u32) -> io::Result<Pipe> {
        let folder = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(|name| std::env::var(name).ok()).unwrap_or_else(|| "/tmp".to_owned());
        let end = std::os::unix::net::UnixStream::connect(format!("{folder}/discord-ipc-{number}"))?;
        Ok(Pipe { end })
    }

    pub fn send(&mut self, op: u32, json: &Value) -> io::Result<()> {
        let body = json.to_string();
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
        frame.extend_from_slice(body.as_bytes());
        self.end.write_all(&frame)
    }

    /// the next frame, waiting for it
    pub fn receive(&mut self) -> io::Result<(u32, Value)> {
        let mut head = [0; 8];
        self.end.read_exact(&mut head)?;
        let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if length > LONGEST {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a frame too long"));
        }
        let mut body = vec![0; length];
        self.end.read_exact(&mut body)?;
        let json = serde_json::from_slice(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok((op, json))
    }

    /// a frame waits to be read; a closed pipe is an error
    #[cfg(windows)]
    pub fn waiting(&self) -> io::Result<bool> {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        extern "system" {
            fn PeekNamedPipe(pipe: *mut std::ffi::c_void, buffer: *mut u8, size: u32, read: *mut u32, available: *mut u32, left: *mut u32) -> i32;
        }
        let mut available = 0;
        // reading on a thread while writing on another would queue the write behind the read, so the pipe is asked first
        let peeked = unsafe { PeekNamedPipe(self.end.as_raw_handle(), std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut available, std::ptr::null_mut()) };
        if peeked == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(available > 0)
    }

    #[cfg(unix)]
    pub fn waiting(&self) -> io::Result<bool> {
        self.end.set_nonblocking(true)?;
        let peeked = self.end.peek(&mut [0]);
        self.end.set_nonblocking(false)?;
        match peeked {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(error),
        }
    }
}
