//! What a link's compressor costs and holds at each window, level and block size (docs/bot-transport.md §7.4): every
//! stream under `FASTRSC_LINK_DUMPS` (the stress client's `--dump`, a player's link each), its batches as the server
//! flushed them, through one encoder a stream as `BotZstd` runs it. Prints, per setting, the bytes sent against the raw,
//! the CPU a raw MB (the best of three passes) and the encoder's memory once it has run. Run by hand:
//! `FASTRSC_LINK_DUMPS=<dir> cargo test --release -p fastrsc-bot-transport --test zstd_bench -- --ignored --nocapture`.

use fastrsc_botlink::wire::{self, In};
use std::time::Instant;
use zstd::zstd_safe::{CCtx, CParameter, InBuffer, OutBuffer, ParamSwitch};

/// A stream's batches: its bytes cut after each BATCH frame.
fn batches(b: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let (mut from, mut at) = (0, 0);
    while at < b.len() {
        let mut r = In::new(&b[at..]);
        let (Ok(head), Ok(len)) = (r.uv(), r.uv()) else { break };
        let body = b.len() - at - r.remaining();
        if r.remaining() < len as usize {
            break;
        }
        at += body + len as usize;
        if head == wire::BATCH << 1 | 1 {
            out.push(&b[from..at]);
            from = at;
        }
    }
    out
}

struct Setting {
    window_log: u32,
    level: i32,
    block: Option<u32>,
    hash_log: Option<u32>,
    /// Literals left raw: no Huffman table a block.
    raw_literals: bool,
}

/// One stream through a fresh encoder: the bytes out and the encoder's size after.
fn run(s: &Setting, stream: &[&[u8]], out: &mut [u8]) -> (usize, usize) {
    let mut z = CCtx::create();
    z.set_parameter(CParameter::CompressionLevel(s.level)).unwrap();
    z.set_parameter(CParameter::WindowLog(s.window_log)).unwrap();
    if let Some(b) = s.block {
        z.set_parameter(CParameter::MaxBlockSize(b)).unwrap();
    }
    if let Some(h) = s.hash_log {
        z.set_parameter(CParameter::HashLog(h)).unwrap();
    }
    if s.raw_literals {
        z.set_parameter(CParameter::LiteralCompressionMode(ParamSwitch::Disable)).unwrap();
    }
    let mut sent = 0;
    for b in stream {
        let mut input = InBuffer::around(b);
        loop {
            let mut o = OutBuffer::around(&mut *out);
            let left = z
                .compress_stream2(&mut o, &mut input, zstd::zstd_safe::zstd_sys::ZSTD_EndDirective::ZSTD_e_flush)
                .unwrap();
            sent += o.pos();
            if left == 0 && input.pos() == b.len() {
                break;
            }
        }
    }
    (sent, z.sizeof())
}

#[test]
#[ignore = "a bench, over the dumps FASTRSC_LINK_DUMPS names"]
fn a_links_compressor_at_each_setting() {
    let dir = std::env::var("FASTRSC_LINK_DUMPS").expect("FASTRSC_LINK_DUMPS: the stress client's --dump folder");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let raw: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    let streams: Vec<Vec<&[u8]>> = raw.iter().map(|b| batches(b)).filter(|b| !b.is_empty()).collect();
    let total: usize = streams.iter().flatten().map(|b| b.len()).sum();
    let count: usize = streams.iter().map(Vec::len).sum();
    println!("{} streams, {count} batches, {total} B raw, {} B a batch", streams.len(), total / count.max(1));
    let mut settings = vec![Setting { window_log: 20, level: 1, block: None, hash_log: None, raw_literals: false }];
    for window_log in [18, 16, 14] {
        for level in [1, -1] {
            for block in [None, Some(4 << 10)] {
                for hash_log in [None, Some(12)] {
                    settings.push(Setting { window_log, level, block, hash_log, raw_literals: false });
                }
            }
        }
    }
    // The policy's window, block and table at each level, and level 1 with its literals raw.
    for level in [1, -1, -2, -3, -4, -5, -6, -7] {
        for raw_literals in [false, true] {
            settings.push(Setting { window_log: 16, level, block: Some(4 << 10), hash_log: Some(12), raw_literals });
        }
    }
    let mut out = vec![0u8; 256 << 10];
    println!("window\tlevel\tblock\thash\traw_lit\tsent\tratio\tcpu_ms_per_raw_mb\tencoder_kib");
    for s in &settings {
        let mut best = f64::MAX;
        let (mut sent, mut most) = (0, 0);
        for _ in 0..5 {
            let t = Instant::now();
            sent = 0;
            for stream in &streams {
                let (n, size) = run(s, stream, &mut out);
                sent += n;
                most = most.max(size);
            }
            best = best.min(t.elapsed().as_secs_f64());
        }
        println!(
            "{}\t{}\t{}\t{}\t{}\t{sent}\t{:.2}%\t{:.2}\t{}",
            s.window_log,
            s.level,
            s.block.map_or("128K".into(), |b| format!("{}K", b >> 10)),
            s.hash_log.map_or("13".into(), |h| h.to_string()),
            s.raw_literals,
            100.0 * sent as f64 / total as f64,
            best * 1000.0 / (total as f64 / 1e6),
            most >> 10,
        );
    }
}
