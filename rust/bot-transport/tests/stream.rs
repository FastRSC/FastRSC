//! A link's bytes held to a recorded transcript (`tests/vectors/link-stream.tsv`): a scripted session of two worlds'
//! channels, ticks, the client's PINGs and BATCHes, a batch past a WebSocket message, a CLOSE and the server's stop,
//! each write the link makes as it was made, its bytes and, for a compressed link, what they decode to. What decides
//! the bytes is the wire's (framing, batches and their order, the zstd stream), never the threads that write them.
//! A deliberate deviation (design §2, D-bot-transport).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, Out};
use fastrsc_bot_transport::{BotChannel, BotLink, BotTransport, World};
use fastrsc_net::event::Connection;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;
use zstd::stream::raw::{Decoder, InBuffer, Operation, OutBuffer};

const GOLDEN: &str = "tests/vectors/link-stream.tsv";

/// `b` in hex, or past 2 KiB its length and SHA-256.
fn hex(b: &[u8]) -> String {
    if b.len() > 2048 {
        let digest: String = Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect();
        return format!("{}#{digest}", b.len());
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What `d` makes of `input`, all of it.
fn inflate(d: &mut Decoder<'static>, input: &[u8]) -> Vec<u8> {
    let mut src = InBuffer::around(input);
    let mut chunk = vec![0u8; 1 << 16];
    let mut out = Vec::new();
    loop {
        let mut dst = OutBuffer::around(&mut chunk[..]);
        d.run(&mut src, &mut dst).unwrap();
        let n = dst.pos();
        out.extend_from_slice(&chunk[..n]);
        if src.pos() == input.len() && n < chunk.len() {
            return out;
        }
    }
}

/// A view-like payload of tick `t` for channel `c`: much of it the last tick's, some of it new.
fn view(t: usize, c: usize, len: usize) -> Vec<u8> {
    let mut x: u32 = 0x9E37_79B9 ^ (c as u32 * 7919);
    (0..len)
        .map(|i| {
            if (i + t * 13) % 17 < 4 {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 24) as u8
            } else {
                ((i * 31 + c * 5) % 251) as u8
            }
        })
        .collect()
}

/// Bytes no window shortens.
fn noise(len: usize) -> Vec<u8> {
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

struct Script {
    transport: Arc<BotTransport>,
    one: Arc<World>,
    two: Arc<World>,
    pipe: Arc<FakePipe>,
    link: Arc<BotLink>,
    zstd: Option<Decoder<'static>>,
    lines: Vec<String>,
}

impl Drop for Script {
    fn drop(&mut self) {
        self.transport.close();
    }
}

impl Script {
    fn new(host: &str, offered: u8) -> Script {
        let transport = BotTransport::new(settings(64, true), "kimchi");
        let one = transport.attach(TestHooks::new(1, &[0, 3, 19], |_| {}), Arc::new(|_| {}), Box::new(|| 1));
        let two = transport.attach(TestHooks::new(2, &[0, 3, 19], |_| {}), Arc::new(|_| {}), Box::new(|| 2));
        let pipe = FakePipe::new();
        let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), host, true, true);
        link.start();
        let mut s = Script { transport, one, two, pipe, link, zstd: None, lines: Vec::new() };
        let caps = if offered > 0 { wire::ZSTD } else { 0 };
        s.pipe.send(hello("test/1", SESSION, caps, offered));
        let first = s.pipe.next_write();
        if s.link.compressed() {
            let mut input: &[u8] = &first;
            wire::read(&mut input, wire::MAX_FRAME).unwrap().unwrap();
            let plain = first.len() - input.len();
            let mut d = Decoder::new().unwrap();
            let decoded = inflate(&mut d, &first[plain..]);
            s.lines.push(format!("w\t{}\t{}\t{}", hex(&first[..plain]), hex(&first[plain..]), hex(&decoded)));
            s.zstd = Some(d);
        } else {
            s.lines.push(format!("w\t{}\t\t", hex(&first)));
        }
        s
    }

    /// The next write, told.
    fn write(&mut self) {
        let at = self.lines.len();
        let b =
            self.pipe.writes.poll_within(Duration::from_secs(5)).unwrap_or_else(|| {
                panic!("write {at} of {} in time", if self.zstd.is_some() { "zstd" } else { "plain" })
            });
        let line = match &mut self.zstd {
            Some(d) => format!("w\t\t{}\t{}", hex(&b), hex(&inflate(d, &b))),
            None => format!("w\t{}\t\t", hex(&b)),
        };
        self.lines.push(line);
    }

    fn writes(&mut self, n: usize) {
        for _ in 0..n {
            self.write();
        }
    }

    fn open(&mut self, w: &Arc<World>, id: i32) -> Arc<BotChannel> {
        let c = open(w, &self.link, id as u32, id, &format!("bot{id}"));
        self.write();
        c
    }

    /// The session, every step waiting for what it makes.
    fn run(mut self) -> Vec<String> {
        let (one, two) = (self.one.clone(), self.two.clone());
        let a = self.open(&one, 1);
        let b = self.open(&two, 2);
        let c = self.open(&one, 3);
        for t in 0..40 {
            one.tick_started();
            two.tick_started();
            a.write(view(t, 1, 300 + t * 7));
            c.write(view(t, 3, 120));
            b.write(view(t, 2, 900));
            if t % 9 == 4 {
                b.write(view(t + 1, 2, 64));
            }
            one.flush_point();
            self.write();
            two.flush_point();
            self.write();
            if t % 7 == 3 {
                self.pipe.send(control(wire::PING, Out::with_capacity(10).uv(t as u64 + 5)));
                self.write();
            }
            if t % 11 == 6 {
                self.pipe.send(control(wire::BATCH, Out::with_capacity(10).uv(t as u64).uv(wire::ACK_WANTED)));
                self.write();
            }
        }
        // A batch past a WebSocket message's chunk.
        one.tick_started();
        a.write(noise(300 * 1024));
        one.flush_point();
        self.writes(2);
        self.pipe.send(control(wire::CLOSE, Out::with_capacity(10).uv(3)));
        self.write();
        two.tick_started();
        b.write(view(41, 2, 500));
        two.flush_point();
        self.write();
        self.link.fail(wire::STOPPING, "the server is stopping");
        self.write();
        assert!(until(Duration::from_secs(10), || self.pipe.is_closed()), "the link closed after its ERROR");
        std::mem::take(&mut self.lines)
    }
}

fn case(name: &str, host: &str, offered: u8) -> Vec<String> {
    let mut out = vec![format!("case\t{name}")];
    out.extend(Script::new(host, offered).run());
    out
}

#[test]
fn a_links_writes_are_the_recorded_bytes_in_the_recorded_order() {
    let mut got = Vec::new();
    got.extend(case("plain, from loopback", "127.0.0.1", 0));
    got.extend(case("zstd, window 20", "203.0.113.7", 20));
    got.extend(case("zstd, window 16", "203.0.113.7", 16));
    if std::env::var_os("FASTRSC_WRITE_LINK_STREAM").is_some() {
        std::fs::write(GOLDEN, got.join("\n") + "\n").unwrap();
        return;
    }
    let want: Vec<String> = std::fs::read_to_string(GOLDEN).unwrap().lines().map(str::to_string).collect();
    assert_eq!(want.len(), got.len(), "as many writes");
    for (i, (w, g)) in want.iter().zip(&got).enumerate() {
        assert!(w == g, "line {} differs:\nwant {w}\ngot  {g}", i + 1);
    }
}
