//! The link on any byte stream, the launcher link's wire with the trusted extension: a Unix socket (`socket`), or a
//! pipe (the engine's standard input and output, a host driving a world in memory). Blocking, one thread: the engine
//! reads each world's TICK as it comes and answers it.

use super::frames::{FromServer, Reader, ToServer, Writer, from_server, hello};
use std::io::{self, Read, Write};

pub struct Stream<R, W> {
    from: R,
    to: W,
    reader: Reader,
    writer: Writer,
    buf: Vec<u8>,
}

impl<R: Read, W: Write> Stream<R, W> {
    /// The link over `from` and `to`, its HELLO sent.
    pub fn open(from: R, to: W) -> io::Result<Stream<R, W>> {
        let mut s = Stream { from, to, reader: Reader::default(), writer: Writer::default(), buf: vec![0; 1 << 16] };
        s.send(&hello())?;
        Ok(s)
    }

    /// The link's writing, its HELLO written, for a writer of its own on another thread; the stream sends nothing
    /// after.
    pub fn take_writer(&mut self) -> Writer {
        std::mem::take(&mut self.writer)
    }

    pub fn send(&mut self, m: &ToServer) -> io::Result<()> {
        self.to.write_all(&self.writer.bytes(m))?;
        self.to.flush()
    }

    /// The server's next frame, waiting for it; an error for a frame that breaks the protocol or the link closed.
    pub fn read(&mut self) -> io::Result<FromServer> {
        loop {
            if let Some((kind, body)) =
                self.reader.frame().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
            {
                return from_server(kind, &body).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
            }
            let n = self.from.read(&mut self.buf)?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the server closed the link"));
            }
            self.reader.feed(&self.buf[..n]);
        }
    }
}
