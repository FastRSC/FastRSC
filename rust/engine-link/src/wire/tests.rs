//! Every frame of `engine-link-vectors.txt` written on the wire and read back, at each end, in pieces of every size;
//! the wire's bytes held to `hosted-link-vectors.txt`, which the Java server's `HostedWireTest` holds its own to.

use super::*;
use crate::{Control, FromServer, SeatTick, Tick, ToServer};

fn file(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/net")
        .join(name)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex")).collect()
}

fn lines(name: &str) -> Vec<(String, Vec<u8>)> {
    let all = std::fs::read_to_string(file(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    all.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (n, h) = l.split_once('\t').expect("name<TAB>hex");
            (n.to_string(), unhex(h))
        })
        .collect()
}

fn split(frame: &[u8]) -> (u8, &[u8]) {
    let n = u32::from_be_bytes(frame[..4].try_into().expect("a length")) as usize;
    assert_eq!(n + 4, frame.len(), "one whole frame");
    (frame[4], &frame[5..])
}

const TO_SERVER: [&str; 10] =
    ["hello", "open", "interests", "commands", "take", "every-command", "close", "memory", "status", "memory-answer"];
const FROM_SERVER: [&str; 7] = ["welcome", "joined", "left", "tick", "error", "bots", "memory-ask"];

fn frame_of(kind: u8, body: Vec<u8>) -> Vec<u8> {
    let mut f = (body.len() as u32 + 1).to_be_bytes().to_vec();
    f.push(kind);
    f.extend(body);
    f
}

/// An end's `feed`: bytes in, each whole frame out.
type Feed<'a> = &'a mut dyn FnMut(&[u8], &mut dyn FnMut(u8, Vec<u8>)) -> Result<(), Malformed>;

/// What `end` reads of `wire` fed `step` bytes at a time, as frames.
fn read(wire: &[u8], step: usize, feed: Feed<'_>) -> Vec<Vec<u8>> {
    let mut got = Vec::new();
    for c in wire.chunks(step) {
        feed(c, &mut |k, b| got.push(frame_of(k, b))).unwrap_or_else(|e| panic!("{e}"));
    }
    got
}

/// Each vector's wire bytes: the engine's after its HELLO (which carries the preamble), the server's alone.
fn wires() -> Vec<(String, Vec<u8>)> {
    let v: std::collections::HashMap<String, Vec<u8>> = lines("engine-link-vectors.txt").into_iter().collect();
    let mut out = Vec::new();
    let mut e = EngineEnd::new();
    for name in TO_SERVER {
        let (k, b) = split(&v[name]);
        let mut w = Vec::new();
        e.write(k, b, &mut w).unwrap_or_else(|x| panic!("{name}: {x}"));
        out.push((format!("engine-{name}"), w));
    }
    let mut s = ServerEnd::new(Trusted::grant());
    for name in FROM_SERVER {
        let (k, b) = split(&v[name]);
        let mut w = Vec::new();
        s.write(k, b, &mut w);
        out.push((format!("server-{name}"), w));
    }
    out
}

#[test]
fn the_wire_is_the_vectors() {
    let got = wires();
    if std::env::var_os("HOSTED_LINK_VECTORS_WRITE").is_some() {
        let mut s = String::from(
            "# The hosted link on the launcher link's wire (rust/engine-link/src/wire.rs, HostedWire.java): each frame of\n\
             # engine-link-vectors.txt as the wire carries it, by the end that writes it.\n",
        );
        for (n, w) in &got {
            s.push_str(&format!("{n}\t{}\n", hex(w)));
        }
        std::fs::write(file("hosted-link-vectors.txt"), s).expect("written");
    }
    let want = lines("hosted-link-vectors.txt");
    assert_eq!(
        want.iter().map(|(n, w)| (n.clone(), hex(w))).collect::<Vec<_>>(),
        got.iter().map(|(n, w)| (n.clone(), hex(w))).collect::<Vec<_>>()
    );
}

#[test]
fn every_frame_reads_back_from_the_wire_in_pieces_of_any_size() {
    let v: std::collections::HashMap<String, Vec<u8>> = lines("engine-link-vectors.txt").into_iter().collect();
    for step in [1, 2, 3, 7, 64, 1 << 20] {
        let mut e = EngineEnd::new();
        let mut wire = Vec::new();
        for name in TO_SERVER {
            let (k, b) = split(&v[name]);
            e.write(k, b, &mut wire).expect("written");
        }
        let mut s = ServerEnd::new(Trusted::grant());
        let got = read(&wire, step, &mut |c, out| s.feed(c, out));
        let want: Vec<Vec<u8>> = TO_SERVER.iter().map(|n| v[*n].clone()).collect();
        assert_eq!(want, got, "the engine's frames, {step} bytes at a time");

        let mut s = ServerEnd::new(Trusted::grant());
        let mut wire = Vec::new();
        for name in FROM_SERVER {
            let (k, b) = split(&v[name]);
            s.write(k, b, &mut wire);
        }
        let mut e = EngineEnd::new();
        let got = read(&wire, step, &mut |c, out| e.feed(c, out));
        let want: Vec<Vec<u8>> = FROM_SERVER.iter().map(|n| v[*n].clone()).collect();
        assert_eq!(want, got, "the server's frames, {step} bytes at a time");
    }
}

/// A tick of every control: each comes back in its place, a CLOSED as its CONTROL and the channel's CLOSED.
#[test]
fn a_ticks_seats_and_controls_come_back_in_order() {
    let t = FromServer::Tick(Box::new(Tick {
        world: 2,
        tick: 70_000,
        seats: vec![
            SeatTick { seat: 9, flags: crate::IN_WORLD, index: 1, x: 2, y: 3, records: vec![0, 3, 10] },
            SeatTick { seat: 0x1234_5678, flags: 0, index: 0, x: 0, y: 0, records: vec![] },
        ],
        controls: vec![
            Control { kind: crate::CLOSED, seat: 4, code: 13 },
            Control { kind: crate::OPENED, seat: 9, code: 0x40 },
            Control { kind: crate::WATCH, seat: 9, code: 3 },
            Control { kind: crate::REFUSED, seat: 5, code: 3 },
            Control { kind: crate::ASK_VARS, seat: 9, code: 0 },
            Control { kind: crate::CLOSED, seat: 9, code: 1 },
        ],
        section: None,
    }));
    let mut wire = Vec::new();
    ServerEnd::new(Trusted::grant()).encode(&t, &mut wire);
    let mut e = EngineEnd::new();
    let got = read(&wire, 5, &mut |c, out| e.feed(c, out));
    assert_eq!(vec![t.encode()], got);
}

#[test]
fn a_commands_broken_off_hands_on_the_entries_before_it_then_fails() {
    let c = ToServer::Commands {
        world: 1,
        join: 2,
        entries: vec![(7, crate::Entry::Interest(3)), (8, crate::Entry::Command { command: 9, body: vec![1] })],
    };
    let mut wire = Vec::new();
    let mut e = EngineEnd::new();
    e.encode(&ToServer::Hello(crate::PROTOCOL), &mut wire).expect("hello");
    e.encode(&c, &mut wire).expect("commands");
    // The BATCH that ends it becomes a PING, which the internal link has none of.
    let at = wire.len() - 3;
    assert_eq!(bw::control(bw::BATCH), u64::from(wire[at]));
    wire[at] = bw::control(bw::PING) as u8;
    let mut s = ServerEnd::new(Trusted::grant());
    let mut got = Vec::new();
    let r = s.feed(&wire, &mut |k, b| got.push(frame_of(k, b)));
    assert!(r.is_err(), "a PING on the internal link");
    assert_eq!(vec![ToServer::Hello(crate::PROTOCOL).encode(), c.encode()], got);
}

#[test]
fn the_server_end_refuses_what_the_internal_link_has_not() {
    let hello = |client: &str, session: &str, caps: u64| {
        let mut w = bw::PREAMBLE.to_vec();
        frame(&mut w, bw::HELLO, bw::Out::new().str(client).str(session).uv(caps).uv(u64::from(crate::PROTOCOL)));
        w
    };
    let refused = |w: &[u8], why: &str| {
        let mut s = ServerEnd::new(Trusted::grant());
        assert!(s.feed(w, &mut |_, _| {}).is_err(), "{why}");
    };
    refused(&hello(CLIENT, "a-session", EXTENSION), "a HELLO with a session");
    refused(&hello(CLIENT, "", 0), "a HELLO not asking for the extension");
    refused(&hello(CLIENT, "", EXTENSION | bw::ZSTD), "a HELLO asking for zstd");
    refused(b"FRBT\x01", "another protocol's preamble");
    let ok = hello(CLIENT, "", EXTENSION);
    for kind in [bw::OPENED, bw::CLOSED, bw::PING, bw::PONG, bw::ACK, bw::WELCOME, TICK, WORLD, BOTS, 63] {
        let mut w = ok.clone();
        frame(&mut w, kind, bw::Out::new().uv(0));
        refused(&w, &format!("a frame of type {kind}"));
    }
    let mut w = ok.clone();
    data(&mut w, 1, &hf::message(hf::COMMAND, &[1]));
    refused(&w, "DATA outside a batch");
    for kind in [0, 3, 6, 14, 255] {
        let mut w = ok.clone();
        frame(&mut w, COMMANDS, bw::Out::new().uv(1).uv(1));
        data(&mut w, 1, &hf::message(kind, &[1]));
        refused(&w, &format!("a seat's message of type {kind}"));
    }
}

#[test]
fn the_engine_end_refuses_a_welcome_without_the_extension() {
    let mut w = Vec::new();
    let f = bw::Out::new().uv(2).uv(0).str("").uv(0).uv(0).uv(0).uv(0).uv(0).uv(0).bytes(&[]).uv(10);
    frame(&mut w, bw::WELCOME, f);
    assert!(EngineEnd::new().feed(&w, &mut |_, _| {}).is_err());
}
