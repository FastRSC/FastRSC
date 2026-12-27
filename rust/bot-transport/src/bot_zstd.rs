//! A link's zstd stream, server to client (docs/bot-transport.md §7).

use fastrsc_botlink::wire::{MAX_WINDOW_LOG, MIN_WINDOW_LOG, Out};
use std::io;
use zstd::zstd_safe::{self, CCtx, CParameter, InBuffer, OutBuffer, zstd_sys::ZSTD_EndDirective};

/// The largest block the stream makes: its buffers are a window and a block, and a tick's batch of a player's link is
/// a few hundred bytes (§7.4).
pub const MAX_BLOCK: u32 = 4 << 10;
/// Its match finder's table, 2^this entries of 4 bytes: level 1's is 2^13.
pub const HASH_LOG: u32 = 12;

/// Every byte the link sends after WELCOME, as one zstd frame that is never ended, flushed at the end of each batch so
/// the client can decode the whole batch at once. Its window spans the batches, which is what makes a tick's views,
/// alike from bot to bot and tick to tick, cheap. One thread at a time: the link's writer. Dropped with the link,
/// which frees its memory. At level 1 and below it holds about 128 KiB at [`MAX_WINDOW_LOG`] (§7.4).
pub struct BotZstd {
    z: CCtx<'static>,
    chunk: Vec<u8>,
}

fn failed(code: usize) -> io::Error {
    io::Error::other(format!("zstd: {}", zstd_safe::get_error_name(code)))
}

impl BotZstd {
    /// `level`: zstd's level, `bot_transport_zstd_level`. `window_log`: the window a client decodes with is 2 to
    /// this, [`MIN_WINDOW_LOG`] to [`MAX_WINDOW_LOG`].
    pub fn new(level: i32, window_log: i32) -> io::Result<BotZstd> {
        if window_log < i32::from(MIN_WINDOW_LOG) || window_log > i32::from(MAX_WINDOW_LOG) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("a window log of {window_log}")));
        }
        let mut z = CCtx::try_create().ok_or_else(|| io::Error::other("zstd: no memory for a stream"))?;
        for p in [
            CParameter::CompressionLevel(level),
            CParameter::WindowLog(window_log as u32),
            CParameter::MaxBlockSize(MAX_BLOCK),
            CParameter::HashLog(HASH_LOG),
        ] {
            z.set_parameter(p).map_err(failed)?;
        }
        Ok(BotZstd { z, chunk: vec![0; 4 << 10] })
    }

    /// `b`, compressed and flushed, appended to `out`.
    pub fn compress(&mut self, b: &[u8], out: &mut Out) -> io::Result<()> {
        let mut input = InBuffer::around(b);
        loop {
            let mut o = OutBuffer::around(&mut self.chunk[..]);
            let left = self.z.compress_stream2(&mut o, &mut input, ZSTD_EndDirective::ZSTD_e_flush).map_err(failed)?;
            let n = o.pos();
            out.extend(&self.chunk[..n]);
            if left == 0 && input.pos() == b.len() {
                return Ok(());
            }
        }
    }

    /// What the stream holds, its window, its block and its tables.
    pub fn memory(&self) -> usize {
        self.z.sizeof() + self.chunk.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::BotZstd;
    use fastrsc_botlink::wire::{MAX_WINDOW_LOG, Out};

    /// A link's stream holds its window and a block and no more, however much it has sent and however its batches
    /// run, a join's state among them (§7.4).
    #[test]
    fn a_streams_memory_is_its_window_and_a_block() {
        let mut z = BotZstd::new(1, i32::from(MAX_WINDOW_LOG)).unwrap();
        let mut out = Out::with_capacity(4096);
        let mut x: u64 = 7;
        let mut most = 0;
        for batch in 0..5000usize {
            let size = if batch % 1000 == 0 { 250 << 10 } else { 400 };
            let b: Vec<u8> = (0..size)
                .map(|i| {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    if i % 3 == 0 { (x >> 59) as u8 } else { (i % 17) as u8 }
                })
                .collect();
            out.reset();
            z.compress(&b, &mut out).unwrap();
            most = most.max(z.memory());
        }
        assert!(most <= 160 << 10, "{} KiB", most >> 10);
    }
}
