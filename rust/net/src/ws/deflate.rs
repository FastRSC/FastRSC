//! The compression a handshake settled, context kept across messages both ways: `permessage-deflate`'s a message at a
//! time, its RSV1 on the first frame alone and the flush's tail put back at the message's end (RFC 7692 §7.2.2);
//! `deflate-frame`'s a frame at a time. The compressor, with its window of 2^15, is made at the first message sent and
//! let go once messages go uncompressed; the decompressor's 32 KiB window is made at the first compressed message
//! read.

use super::MAX_LENGTH;
use super::handshake::Permits;
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use std::sync::Arc;

const TAIL: [u8; 4] = [0, 0, 0xFF, 0xFF];

pub struct Deflate {
    pub(super) per_frame: bool,
    /// None until the first message, and once let go.
    compress: Option<Box<Compress>>,
    inflate: Option<Box<Decompress>>,
    /// The stream's final block has gone by: what comes after it inflates to nothing.
    finished: bool,
    /// The messages sent from now go uncompressed, the compressor let go.
    out_off: bool,
    /// The bot links' permit this compressor holds, given back as it goes; none for another link's.
    pub(super) permits: Option<Arc<Permits>>,
    /// What the message being read has inflated to so far.
    inflated: usize,
}

impl Deflate {
    pub(super) fn new(per_frame: bool) -> Deflate {
        Deflate {
            per_frame,
            compress: None,
            inflate: None,
            finished: false,
            out_off: false,
            permits: None,
            inflated: 0,
        }
    }

    /// Whether each frame is compressed for itself (`deflate-frame`), not each message (`permessage-deflate`).
    pub fn per_frame(&self) -> bool {
        self.per_frame
    }

    /// Sends every message from now uncompressed, which RFC 7692 §6.1 lets a sender do message by message, and lets
    /// the compressor go; what the peer sends is still read either way.
    pub fn stop_compressing(&mut self) {
        if self.out_off {
            return;
        }
        self.out_off = true;
        self.compress = None;
        if let Some(p) = self.permits.take() {
            p.release();
        }
    }

    /// Whether messages go uncompressed from now ([`Deflate::stop_compressing`]).
    pub fn stopped(&self) -> bool {
        self.out_off
    }

    /// `b`'s message compressed, the flush's tail taken off; none once messages go uncompressed.
    pub(super) fn compress(&mut self, b: &[u8]) -> Option<Vec<u8>> {
        if self.out_off {
            return None;
        }
        let c = self.compress.get_or_insert_with(|| Box::new(Compress::new(Compression::new(6), false)));
        let mut out = Vec::with_capacity(b.len() / 2 + 16);
        let mut at = 0;
        loop {
            out.reserve(4096);
            let before = (c.total_in(), out.len());
            c.compress_vec(&b[at..], &mut out, FlushCompress::Sync).expect("a compressor takes any bytes");
            at += (c.total_in() - before.0) as usize;
            // The flush is whole once it leaves room over.
            if at == b.len() && out.len() < out.capacity() {
                break;
            }
            assert!(at < b.len() || out.len() > before.1, "the compressor made no progress");
        }
        // The flush's empty block, which the receiver puts back.
        if out.ends_with(&TAIL) {
            out.truncate(out.len() - 4);
        }
        Some(out)
    }

    /// One frame's bytes of a compressed message, the last with the message's end; none for bytes that are no deflate
    /// stream, or a message inflated past [`MAX_LENGTH`], which is refused,
    /// a deliberate deviation (design §2, U6).
    pub(super) fn decompress(&mut self, b: &[u8], last: bool) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(std::cmp::min(b.len() * 3 + 16, MAX_LENGTH + 4096));
        let tail: &[u8] = if last { &TAIL } else { &[] };
        let d = self.inflate.get_or_insert_with(|| Box::new(Decompress::new(false)));
        for input in [b, tail] {
            let mut at = 0;
            while !self.finished {
                out.reserve(4096);
                let before = (d.total_in(), out.len());
                let status = d.decompress_vec(&input[at..], &mut out, FlushDecompress::None).ok()?;
                at += (d.total_in() - before.0) as usize;
                let n = out.len() - before.1;
                self.inflated += n;
                if self.inflated > MAX_LENGTH {
                    return None;
                }
                match status {
                    Status::StreamEnd => self.finished = true,
                    _ if n == 0 && at == input.len() => break,
                    // Neither input taken nor output made: no stream goes on from here.
                    _ if n == 0 && d.total_in() == before.0 => return None,
                    _ => {}
                }
            }
        }
        if last {
            self.inflated = 0;
        }
        Some(out)
    }
}

impl Drop for Deflate {
    /// The link's end: the compressor's permit given back.
    fn drop(&mut self) {
        self.stop_compressing();
    }
}
