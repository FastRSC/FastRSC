//! A hosted engine's link (docs/hosted-engine.md): its frames into a world's hub, and the records and memory it
//! sends back.

use fastrsc_server::net::engine_frames::{self as ef, Out};
use fastrsc_server::net::engine_link::Peer;
use fastrsc_server::net::engine_links::EngineLinks;
use fastrsc_server::net::engine_world::{self, Hooks};
use fastrsc_server::net::hosted_engine::TickHooks;
use fastrsc_server::persist::hosted_memory::Loaded;
use std::collections::VecDeque;
use std::sync::Arc;

struct NoPeer;

impl Peer for NoPeer {
    fn send(&self, _message: ef::FromServer) {}

    fn close(&self) {}
}

struct WorldHooks;

impl Hooks for WorldHooks {
    fn client_version(&self) -> i32 {
        10009
    }

    fn limits(&self) -> Vec<u8> {
        Vec::new()
    }

    fn reattach(&self, _seat: u32, done: Box<dyn FnOnce(bool) + Send>) {
        done(false);
    }

    fn log(&self, _line: &str) {}
}

/// Every seat in the world, at (130, 650), with no memory to load.
struct Ticks;

impl TickHooks for Ticks {
    fn self_of(&mut self, seat: u32, out: &mut [i32; 4]) -> bool {
        *out = [seat as i32 % 2048, 130, 650, ef::WALKING];
        !seat.is_multiple_of(3)
    }

    fn hidden_npcs(&mut self, _seat: u32, out: &mut Vec<i32>) {
        out.push(1);
    }

    fn check_view(&mut self, _seat: u32, _records: &mut Out) {}

    fn interests(&mut self, _seat: u32, _interests: i32) {}

    fn load_memory(&mut self, _seat: u32, done: Box<dyn FnOnce(Option<Loaded>) + Send>) {
        done(None);
    }
}

/// An engine's bytes on a link to a hub serving worlds 3 and 4: raw, or a HELLO of the protocol first and then the
/// input as frames on the link's wire, each a kind byte, a u16 length and its body; a world's tick ended between them
/// and at the end.
pub fn engine_link(data: &[u8]) {
    if data.len() < 2 {
        return;
    }
    let (mode, seed) = (data[0], data[1]);
    let rest = &data[2..];
    let hub = EngineLinks::new(Arc::new(|_| {}));
    let worlds: Vec<_> = [3, 4]
        .iter()
        .filter_map(|&n| hub.attach(n, 640, Arc::new(|_| {}), Box::new(|| 1), Box::new(WorldHooks)).ok())
        .collect();
    let link = hub.open(ef::el::wire::Trusted::grant(), Box::new(NoPeer), if mode & 4 != 0 { 3 } else { -1 }, -1);
    let mut stream = Vec::new();
    let mut engine = ef::el::wire::EngineEnd::new();
    if mode & 1 == 0 {
        let mut hello = Out::new();
        hello.u16(ef::PROTOCOL);
        engine.write(ef::HELLO as u8, hello.as_slice(), &mut stream).expect("a HELLO");
    }
    if mode & 2 == 0 {
        let mut at = 0;
        while rest.len() - at >= 3 {
            let kind = rest[at];
            let n = (usize::from(rest[at + 1]) << 8 | usize::from(rest[at + 2])).min(rest.len() - at - 3);
            // A frame the wire cannot carry goes as its bytes alone, which the wire reads as it reads any.
            let mut f = Vec::new();
            if engine.write(kind, &rest[at + 3..at + 3 + n], &mut f).is_err() {
                f = ef::frame(i32::from(kind), &rest[at + 3..at + 3 + n]);
            }
            stream.extend_from_slice(&f);
            at += 3 + n;
        }
    } else {
        stream.extend_from_slice(rest);
    }
    for (i, p) in super::pieces(&stream, seed).into_iter().enumerate() {
        link.feed(p);
        if mode & 8 != 0 && i % 4 == 3 {
            for w in &worlds {
                w.tick_end(i as i32, None, &mut Ticks);
            }
        }
    }
    for w in &worlds {
        w.tick_end(1_000, None, &mut Ticks);
    }
    link.lost();
    hub.close();
}

/// What a hosted seat's engine and store hand back as bytes: a MEMORY answer's body, a user's kept memory row, the
/// lines a tick's records carry, and memory cut into MEMORY records.
pub fn hosted_memory(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let rest = &data[1..];
    match data[0] % 4 {
        0 => {
            if let Ok(a) = ef::el::memory_answer(&mut ef::el::In::new(rest)) {
                drop(ef::memory_answer(a));
            }
        }
        1 => drop(engine_world::user(rest, 0)),
        2 => {
            let heard = [["chat".to_string(), "alice".to_string(), super::latin1(rest)]];
            drop(engine_world::lines(rest, Some(&heard)));
        }
        _ => {
            let mut out = VecDeque::new();
            engine_world::memory_records(&mut out, i32::from(data[0] >> 2), ef::PART_LOG, rest);
            let total: usize = out.iter().map(|r| r.len() - 6).sum();
            assert_eq!(total, rest.len(), "the records carry the bytes");
        }
    }
}
