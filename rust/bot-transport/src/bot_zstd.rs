//! A link's zstd stream, server to client (docs/bot-transport.md §7).

use fastrsc_botlink::wire::{MAX_WINDOW_LOG, MIN_WINDOW_LOG, Out};
use std::io;
use zstd::stream::raw::{CParameter, Encoder, InBuffer, Operation, OutBuffer};

/// Every byte the link sends after WELCOME, as one zstd frame that is never ended, flushed at the end of each batch so
/// the client can decode the whole batch at once. Its window spans the batches, which is what makes a tick's views,
/// alike from bot to bot and tick to tick, cheap. One thread at a time: the link's writer. Dropped with the link,
/// which frees its memory.
pub struct BotZstd {
    z: Encoder<'static>,
    chunk: Vec<u8>,
}

impl BotZstd {
    /// `level`: zstd's level, `bot_transport_zstd_level`. `window_log`: the window a client decodes with is 2 to
    /// this, [`MIN_WINDOW_LOG`] to [`MAX_WINDOW_LOG`].
    pub fn new(level: i32, window_log: i32) -> io::Result<BotZstd> {
        if window_log < i32::from(MIN_WINDOW_LOG) || window_log > i32::from(MAX_WINDOW_LOG) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("a window log of {window_log}")));
        }
        let mut z = Encoder::new(level)?;
        z.set_parameter(CParameter::WindowLog(window_log as u32))?;
        Ok(BotZstd { z, chunk: vec![0; 64 * 1024] })
    }

    /// `b`, compressed and flushed, appended to `out`.
    pub fn compress(&mut self, b: &[u8], out: &mut Out) -> io::Result<()> {
        let mut input = InBuffer::around(b);
        while input.pos() < b.len() {
            let mut o = OutBuffer::around(&mut self.chunk[..]);
            self.z.run(&mut input, &mut o)?;
            let n = o.pos();
            out.extend(&self.chunk[..n]);
        }
        loop {
            let mut o = OutBuffer::around(&mut self.chunk[..]);
            let left = self.z.flush(&mut o)?;
            let n = o.pos();
            out.extend(&self.chunk[..n]);
            if left == 0 {
                return Ok(());
            }
        }
    }
}
