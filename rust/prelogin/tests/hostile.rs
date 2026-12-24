//! What reaches the server before a login is answered, from any peer: the frame reader over arbitrary streams under
//! every framing, and the login parsers over arbitrary payloads and RSA blocks (a peer encrypts what it likes with the
//! public key). None of it may panic.

use fastrsc_prelogin::families;
use fastrsc_prelogin::frame_reader::{FrameReader, Framing, MAX_FRAME};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::login;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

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
        let mut b = Vec::with_capacity(n);
        while b.len() < n {
            match self.below(6) {
                0 => b.push(0),
                1 => b.push(0xFF),
                2 => b.push(10),
                3 => b.push(160),
                _ => b.push(self.next() as u8),
            }
        }
        b
    }
}

/// Streams of plausible heads and noise, cut at random, with a framing installed after the first frame as a login's
/// answer installs one (a custom client's stream keeps its framing, so none is installed for it): the reader never
/// panics, and no frame it hands on is past the largest.
#[test]
fn the_frame_reader_never_panics_on_arbitrary_streams() {
    let mut rng = Rng::new(5);
    for round in 0..20_000 {
        let mut stream = Vec::new();
        for _ in 0..1 + rng.below(8) {
            match rng.below(5) {
                0 => {
                    let n = rng.below(300);
                    stream.extend((n as u16).to_be_bytes());
                    stream.extend(rng.bytes(n));
                }
                1 => {
                    let n = 1 + rng.below(159);
                    stream.push(n as u8);
                    stream.extend(rng.bytes(n));
                }
                2 => {
                    let n = 160 + rng.below(2000);
                    stream.push((n / 256 + 160) as u8);
                    stream.push(n as u8);
                    stream.extend(rng.bytes(n));
                }
                _ => {
                    let n = rng.below(40);
                    stream.extend(rng.bytes(n));
                }
            }
        }
        let mut reader = FrameReader::new();
        if round % 7 == 0 {
            reader.mark_custom();
        }
        let install = rng.below(6);
        let version = [38, 69, 115, 177, 196, 199, 203, 235, 10010][rng.below(9)];
        let keys = [rng.next() as i32, rng.next() as i32, rng.next() as i32, rng.next() as i32];
        let frames = RefCell::new(0usize);
        let mut at = 0;
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            while at < stream.len() && !reader.broken() && !reader.stalled() {
                let to = std::cmp::min(stream.len(), at + 1 + rng.below(700));
                reader.feed(&stream[at..to], &mut |r, f| {
                    assert!(f.payload.len() <= MAX_FRAME, "a frame of {} bytes", f.payload.len());
                    let mut n = frames.borrow_mut();
                    *n += 1;
                    if *n == 1 {
                        match install {
                            0 => r.authentic(Isaac::new(&keys), families::check(version)),
                            1 => r.plain(Framing::Clear),
                            2 => r.plain(Framing::U16),
                            _ => {}
                        }
                    }
                });
                at = to;
            }
        }));
        assert!(outcome.is_ok(), "round {round}: the reader panics on {:02x?}", stream);
    }
}

/// Every login parser over arbitrary payloads, its RSA blocks deciphering to arbitrary bytes.
#[test]
fn the_login_parsers_never_panic_on_arbitrary_payloads() {
    let mut rng = Rng::new(9);
    for round in 0..60_000 {
        let mut payload = Vec::new();
        if rng.below(2) == 0 {
            payload.extend([0, 0, 0, 177, 0xEB, 0x00][..rng.below(7)].iter());
        }
        let n = rng.below(400);
        payload.extend(rng.bytes(n));
        let block_len = [0, 1, 3, 4, 14, 15, 16, 20, 36, 37, 60, 61, 64, 120][rng.below(14)];
        let block = rng.bytes(block_len);
        let decrypt = |_: &[u8]| -> Result<Vec<u8>, String> { Ok(block.clone()) };
        let length = payload.len() as i32 + rng.below(3) as i32 - 1;
        let session = if rng.below(2) == 0 { -1 } else { rng.next() as i32 };
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let _ = login::rev235(&payload, length, &decrypt);
            let _ = login::rev203(&payload, length, &decrypt);
            let _ = login::rev177(&payload, length, &decrypt, session);
            let _ = login::rev69(&payload, length);
            let _ = login::custom(&payload, &decrypt);
            let _ = login::custom_pre_login(rng.below(256) as i32, &payload, length);
            let _ = login::decrypt_xtea(&payload, &[1, 2, 3, 4]);
            let _ = fastrsc_prelogin::client_command::command(
                [38, 69, 115, 177, 203, 235, 10010][rng.below(7)],
                rng.below(256) as i32,
                &payload,
            );
            let _ = fastrsc_prelogin::usernames::hash_to_username(rng.next() as i64);
        }));
        assert!(outcome.is_ok(), "round {round}: a login parser panics on {:02x?}, block {:02x?}", payload, block);
    }
}
