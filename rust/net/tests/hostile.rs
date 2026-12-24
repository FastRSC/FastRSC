//! What a hostile peer can make a connection's task hold or spend: its answers to a peer that never reads them, and
//! the wire's readers over arbitrary bytes, none of which may panic.

use fastrsc_net::conn::{self, Conn};
use fastrsc_net::ws::{self, Link, Options};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

fn quiet() -> fastrsc_net::Log {
    Arc::new(|_: &str| {})
}

/// A masked frame of `opcode` carrying `payload`, its mask zero.
fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0x80 | opcode];
    match payload.len() {
        n @ 0..126 => f.push(0x80 | n as u8),
        n => {
            f.push(0x80 | 126);
            f.extend((n as u16).to_be_bytes());
        }
    }
    f.extend([0; 4]);
    f.extend_from_slice(payload);
    f
}

/// A WebSocket peer that sends pings, or text, and never reads what answers them: once an answer waits for the
/// socket, the connection reads no more of it, so what the peer sends stays in the sockets' buffers and the task
/// holds no more than one read's answers.
#[test]
fn a_peer_that_never_reads_its_answers_is_read_no_further() {
    for (what, one) in [("pings", frame(9, &[7; 125])), ("text", frame(1, &[b'a'; 60_000]))] {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (server, mut client) = tokio::io::duplex(64 * 1024);
            let c = Arc::new(Conn::new(0, 0, "peer".to_string(), quiet()));
            let read = Arc::new(AtomicUsize::new(0));
            let r = read.clone();
            let task = tokio::spawn(async move {
                let link = Link::new(None, None);
                conn::drive(server, &c, Some(link), &[], move |b| {
                    r.fetch_add(b.len(), Ordering::SeqCst);
                    true
                })
                .await;
            });
            let batch: Vec<u8> = one.iter().copied().cycle().take(one.len() * 64).collect();
            let mut sent = 0usize;
            const MOST: usize = 64 << 20;
            while sent < MOST {
                match tokio::time::timeout(Duration::from_millis(500), client.write_all(&batch)).await {
                    Ok(Ok(())) => sent += batch.len(),
                    Ok(Err(e)) => panic!("{what}: {e}"),
                    Err(_) => break,
                }
            }
            assert!(
                sent < 4 << 20,
                "{what}: {sent} bytes taken from a peer that reads none of the answers, where the buffers hold 128 KiB"
            );
            assert_eq!(read.load(Ordering::SeqCst), 0, "{what}: no binary data was sent");
            task.abort();
        });
    }
}

/// The upgrade's head, sent a byte at a time as a slow peer may, read in time linear in its length.
#[test]
fn the_upgrade_head_read_a_byte_at_a_time_takes_linear_time() {
    let mut head = Vec::new();
    while head.len() + 2 < 4096 + 8192 {
        head.extend_from_slice(b"a\n");
    }
    let mut reader = ws::handshake::HeadReader::new();
    let started = std::time::Instant::now();
    for i in 0..head.len() {
        assert!(matches!(reader.more(&head[..i + 1], false), ws::handshake::Head::Incomplete));
    }
    let took = started.elapsed();
    assert!(took < Duration::from_millis(500), "{took:?} for a head of {} bytes", head.len());
    assert!(matches!(reader.more(&[head.as_slice(), b"aaa\n"].concat(), false), ws::handshake::Head::None));
}

/// The incremental read of a head gives what a read of it whole gives, however it is cut.
#[test]
fn the_upgrade_head_read_in_pieces_is_the_head_read_whole() {
    let mut rng = Rng::new(7);
    for _ in 0..2_000 {
        let n = rng.below(300);
        let alphabet = b"ab:\r\n \t";
        let b: Vec<u8> = (0..n).map(|_| alphabet[rng.below(alphabet.len())]).collect();
        for ended in [false, true] {
            let whole = ws::handshake::head(&b, ended);
            let mut reader = ws::handshake::HeadReader::new();
            let mut at = 0;
            let mut last = None;
            while at < b.len() {
                at = std::cmp::min(b.len(), at + 1 + rng.below(9));
                let got = reader.more(&b[..at], ended && at == b.len());
                let done = !matches!(got, ws::handshake::Head::Incomplete);
                last = Some(got);
                if done {
                    break;
                }
            }
            let last = last.unwrap_or_else(|| reader.more(&b, ended));
            assert_eq!(describe(&last), describe(&whole), "{:?} ended {ended}", String::from_utf8_lossy(&b));
        }
    }
}

fn describe(h: &ws::handshake::Head) -> String {
    match h {
        ws::handshake::Head::Incomplete => "incomplete".to_string(),
        ws::handshake::Head::None => "none".to_string(),
        ws::handshake::Head::Lines { lines, used } => format!("{lines:?} {used}"),
    }
}

/// Seeded: the same inputs every run.
struct Rng(fastrsc_java::SplittableRandom);

impl Rng {
    fn new(seed: i64) -> Rng {
        Rng(fastrsc_java::SplittableRandom::new(seed))
    }

    fn next(&mut self) -> u64 {
        self.0.next_long() as u64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

/// Arbitrary bytes, and frames of every opcode, length form, mask and RSV, cut at random, through a link of every kind:
/// none panics, and what it hands on and answers stays within the bounds.
#[test]
fn a_link_fed_arbitrary_bytes_never_panics() {
    let mut rng = Rng::new(11);
    for round in 0..3_000 {
        let deflate = ws::handshake::upgrade(
            &Options::upstream(),
            Some(&[
                "GET / HTTP/1.1".to_string(),
                "Upgrade: websocket".to_string(),
                "Connection: Upgrade".to_string(),
                "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==".to_string(),
                "Sec-WebSocket-Version: 13".to_string(),
                format!("Sec-WebSocket-Extensions: {}", ["permessage-deflate", "deflate-frame", "x"][round % 3]),
            ]),
            false,
        );
        let deflate = match deflate {
            ws::handshake::Answer::Upgraded { upgraded, .. } => upgraded.deflate,
            _ => panic!("the upgrade"),
        };
        let subprotocol = [None, Some(ws::BOT_SUBPROTOCOL), Some(ws::MAP_SUBPROTOCOL)][round % 3];
        let mut link = Link::new(deflate, subprotocol);
        let mut input = Vec::new();
        for _ in 0..1 + rng.below(6) {
            if rng.below(4) == 0 {
                let n = rng.below(40);
                input.extend(rng.bytes(n));
                continue;
            }
            let mut b0 = (rng.next() as u8) & 0x8F;
            if rng.below(3) == 0 {
                b0 |= 0x40;
            }
            if rng.below(8) == 0 {
                b0 |= (rng.next() as u8) & 0x70;
            }
            let n = [0, 1, 2, 125, 126, 200, 65535, 65536, 65537][rng.below(9)];
            let n = std::cmp::min(n, rng.below(70_000));
            let masked = rng.below(10) != 0;
            input.push(b0);
            match n {
                0..126 => input.push(u8::from(masked) << 7 | n as u8),
                126..65536 => {
                    input.push(u8::from(masked) << 7 | 126);
                    input.extend((n as u16).to_be_bytes());
                }
                _ => {
                    input.push(u8::from(masked) << 7 | 127);
                    input.extend((n as u64).to_be_bytes());
                }
            }
            if masked {
                input.extend(rng.bytes(4));
            }
            input.extend(rng.bytes(n));
        }
        let mut at = 0;
        while at < input.len() {
            let to = std::cmp::min(input.len(), at + 1 + rng.below(20_000));
            let (mut stream, mut wire) = (Vec::new(), Vec::new());
            let flow = link.feed(&input[at..to], &mut stream, &mut wire);
            assert!(stream.len() <= 2 * (ws::MAX_LENGTH + 16), "round {round}: {} bytes handed on", stream.len());
            if flow == ws::Flow::End {
                break;
            }
            at = to;
        }
    }
}

/// Arbitrary request heads and bytes, answered without a panic.
#[test]
fn the_upgrade_answers_arbitrary_heads_without_a_panic() {
    let mut rng = Rng::new(13);
    let words = [
        "GET",
        "/",
        "HTTP/1.1",
        "Upgrade:",
        "websocket",
        "Connection:",
        "Upgrade",
        "Sec-WebSocket-Key:",
        "dGhlIHNhbXBsZSBub25jZQ==",
        "Sec-WebSocket-Version:",
        "13",
        "Sec-WebSocket-Extensions:",
        "permessage-deflate;",
        "server_max_window_bits=",
        "client_max_window_bits",
        "deflate-frame",
        "Sec-WebSocket-Protocol:",
        ws::BOT_SUBPROTOCOL,
        ws::MAP_SUBPROTOCOL,
        "Origin:",
        ",",
        ";",
        "=",
        "\u{ff}",
        "",
        " ",
    ];
    let mut options = Options::new("/x", &["x-forwarded-for"], &["http://a"]);
    options.bot_transport = true;
    for round in 0..20_000 {
        let mut lines = Vec::new();
        for _ in 0..rng.below(10) {
            let mut l = String::new();
            for _ in 0..rng.below(6) {
                l.push_str(words[rng.below(words.len())]);
                if rng.below(2) == 0 {
                    l.push(' ');
                }
            }
            lines.push(l);
        }
        let opts = if round % 2 == 0 { &options } else { &Options::upstream() };
        let _ = ws::handshake::upgrade(opts, Some(&lines), round % 3 == 0);
        let n = rng.below(64);
        let raw = rng.bytes(n);
        let _ = ws::handshake::head(&raw, round % 2 == 0);
        let _ = fastrsc_net::proxy::read(&raw, round % 2 == 0);
    }
}
