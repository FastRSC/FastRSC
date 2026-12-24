//! The WebSocket wire held to Java's `WebSocketWire`: every upgrade answered with the same bytes and settled on the
//! same terms (`upgrades.txt`), and every link's transcript replayed (`links.txt`): the client's bytes fed in the order
//! it sent them, each frame the Java wire answered matched, each byte its reader was handed matched, each end reached.
//!
//! A frame the server compressed is matched by its header's bits and by what it inflates to, in the context of all the
//! server's frames before it: the two deflate implementations choose their codes differently, and nothing reads the
//! compressed bytes but the peer's inflater. Every other byte is matched as it is.

mod common;

use common::{bytes, hex, hex_text, lines};
use fastrsc_net::ws::handshake::{self, Answer, Head};
use fastrsc_net::ws::{self, Asked, Flow, Link, Options, Permits, Upgraded};
use flate2::{Decompress, FlushDecompress};
use std::sync::Arc;

fn options(f: &[String]) -> (Options, Option<Arc<Permits>>) {
    let path = String::from_utf8(bytes(&f[0])).expect("a path");
    let list = |s: &str| if s == "-" { Vec::new() } else { s.split(',').map(str::to_string).collect::<Vec<_>>() };
    let (kept, origins) = (list(&f[1]), list(&f[2]));
    let mut o = Options::new(
        &path,
        &kept.iter().map(String::as_str).collect::<Vec<_>>(),
        &origins.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    o.bot_transport = f[3] == "1";
    o.bot_links_only = f[4] == "1";
    let permits: i64 = f[5].parse().expect("permits");
    o.bot_deflates = (permits >= 0).then(|| Arc::new(Permits::new(permits as usize)));
    let p = o.bot_deflates.clone();
    (o, p)
}

/// The link's terms and what of the request is left over, or why there is none.
type Terms = Result<(Upgraded, Vec<u8>), &'static str>;

/// The answer to `request`, whole: what is sent, and what it settled.
fn answer(o: &Options, request: &[u8]) -> (Vec<u8>, Terms) {
    let answer = match handshake::head(request, false) {
        Head::Incomplete => panic!("a request with no end"),
        Head::None => (handshake::upgrade(o, None, false), Vec::new()),
        Head::Lines { lines, used } => (handshake::upgrade(o, Some(&lines), false), request[used..].to_vec()),
    };
    match answer {
        (Answer::Upgraded { response, upgraded }, rest) => (response, Ok((upgraded, rest))),
        (Answer::Refused { response }, _) => (response, Err("refused")),
        (Answer::Dropped, _) => (Vec::new(), Err("throw")),
        (Answer::Http { .. }, _) => (Vec::new(), Err("handed on")),
    }
}

#[test]
fn upgrades_are_answered_as_java_answers_them() {
    let all = lines("upgrades");
    assert!(all.len() > 90);
    for (at, f) in all.iter().enumerate() {
        assert_eq!(f[0], "upgrade");
        let (o, permits) = options(&f[1..7]);
        let request = bytes(&f[7]);
        let (response, settled) = answer(&o, &request);
        let mut made = vec![hex(&response)];
        match &settled {
            Err(why) => made.push(why.to_string()),
            Ok((up, _)) => {
                let kept: Vec<String> =
                    up.said.headers.iter().map(|(k, v)| format!("{}={}", k, hex(v.as_bytes()))).collect();
                made.extend([
                    "link".to_string(),
                    up.subprotocol.clone().unwrap_or("-".to_string()),
                    hex_text(up.said.user_agent.as_deref()),
                    hex_text(up.said.origin.as_deref()),
                    hex_text(up.said.forwarded_for.as_deref()),
                    if kept.is_empty() { "-".to_string() } else { kept.join(",") },
                    permits.as_ref().map(|p| p.available().to_string()).unwrap_or("-".to_string()),
                ]);
            }
        }
        assert_eq!(f[8..].to_vec(), made, "line {}: {}", at + 1, String::from_utf8_lossy(&request));
        // The link's end gives its compressor's permit back.
        drop(settled);
        if let Some(p) = permits {
            assert_eq!(p.available().to_string(), f[6], "line {}", at + 1);
        }
    }
}

/// One frame off the head of `wire`: its first byte, its payload, and all its bytes.
fn frame(wire: &mut Vec<u8>) -> Option<(u8, Vec<u8>, Vec<u8>)> {
    if wire.len() < 2 {
        return None;
    }
    assert_eq!(wire[1] & 0x80, 0, "a server's frame is not masked");
    let (length, head) = match wire[1] {
        126 => (usize::from(u16::from_be_bytes([*wire.get(2)?, *wire.get(3)?])), 4),
        127 => (u64::from_be_bytes(wire.get(2..10)?.try_into().ok()?) as usize, 10),
        n => (usize::from(n), 2),
    };
    if wire.len() < head + length {
        return None;
    }
    let all: Vec<u8> = wire.drain(..head + length).collect();
    Some((all[0], all[head..].to_vec(), all))
}

/// What a peer's inflater makes of a compressed message, in the context of those before it.
fn inflated(context: &mut Decompress, payload: &[u8]) -> Vec<u8> {
    let mut input = payload.to_vec();
    input.extend_from_slice(&[0, 0, 0xFF, 0xFF]);
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        out.reserve(8192);
        let before = context.total_in();
        context.decompress_vec(&input[at..], &mut out, FlushDecompress::Sync).expect("a deflate stream");
        at += (context.total_in() - before) as usize;
        if at == input.len() && out.len() < out.capacity() {
            return out;
        }
    }
}

struct Case {
    name: String,
    link: Link,
    wire: Vec<u8>,
    stream: Vec<u8>,
    ended: bool,
    client_ended: bool,
    waiting: bool,
    javas: Decompress,
    ours: Decompress,
}

impl Case {
    fn feed(&mut self, b: &[u8]) {
        if !self.ended && self.link.feed(b, &mut self.stream, &mut self.wire) == Flow::End {
            self.ended = true;
        }
    }
}

#[test]
fn links_are_served_as_java_serves_them() {
    let all = lines("links");
    let mut case: Option<Case> = None;
    let mut options_of: Option<Options> = None;
    let mut request: Vec<u8> = Vec::new();
    let mut cases = 0;
    let finish = |case: Option<Case>| {
        if let Some(c) = case {
            assert!(c.wire.is_empty(), "{}: frames Java's wire did not send: {}", c.name, hex(&c.wire));
            assert!(c.stream.is_empty(), "{}: bytes Java's reader was not handed: {}", c.name, hex(&c.stream));
        }
    };
    for (at, f) in all.iter().enumerate() {
        let what = format!("line {} ({})", at + 1, case.as_ref().map_or(f[f.len() - 1].as_str(), |c| c.name.as_str()));
        match (f[0].as_str(), case.as_mut()) {
            ("case", _) => {
                finish(case.take());
                cases += 1;
                options_of = Some(options(&f[2..8]).0);
            }
            ("c", None) => request = bytes(&f[1]),
            ("h", None) => {
                let name = all[..at].iter().rev().find(|l| l[0] == "case").expect("a case")[1].clone();
                let (response, settled) = answer(options_of.as_ref().expect("a case's options"), &request);
                assert_eq!(f[1], hex(&response), "{what}: the upgrade's answer");
                let (up, rest) = settled.unwrap_or_else(|why| panic!("{what}: {why}"));
                assert!(rest.is_empty());
                case = Some(Case {
                    name,
                    link: Link::new(up.deflate, up.subprotocol.as_deref()),
                    wire: Vec::new(),
                    stream: Vec::new(),
                    ended: false,
                    client_ended: false,
                    waiting: false,
                    javas: Decompress::new(false),
                    ours: Decompress::new(false),
                });
            }
            ("c", Some(c)) => c.feed(&bytes(&f[1])),
            ("s", Some(c)) => {
                let mut expected = bytes(&f[1]);
                let (first, payload, _) = frame(&mut expected).expect("a whole frame");
                let (ours, our_payload, our_bytes) =
                    frame(&mut c.wire).unwrap_or_else(|| panic!("{what}: no frame where Java's wire sent {}", f[1]));
                assert_eq!(first, ours, "{what}: the frame's first byte");
                if first & 0x40 != 0 {
                    assert_eq!(
                        hex(&inflated(&mut c.javas, &payload)),
                        hex(&inflated(&mut c.ours, &our_payload)),
                        "{what}"
                    );
                } else {
                    assert_eq!(f[1], hex(&our_bytes), "{what}");
                }
            }
            ("r", Some(c)) => {
                let expected = bytes(&f[1]);
                assert!(
                    c.stream.len() >= expected.len(),
                    "{what}: {} of {} bytes read",
                    c.stream.len(),
                    expected.len()
                );
                let got: Vec<u8> = c.stream.drain(..expected.len()).collect();
                assert!(got == expected, "{what}: the stream's bytes differ");
            }
            ("w", Some(c)) => {
                c.link.write(&bytes(&f[1]));
                c.link.flush(&mut c.wire);
            }
            ("m", Some(c)) => c.wire.extend_from_slice(&ws::binary(&bytes(&f[1]), &[])),
            ("d", Some(c)) => c.link.stop_deflating(),
            ("x", Some(c)) => {
                let asked = c.link.close(f[1].parse().expect("a status"), &mut c.wire);
                assert_eq!(asked, Asked::Wait, "{what}");
                c.waiting = true;
            }
            ("ceof", Some(c)) => c.client_ended = true,
            ("e", Some(c)) => assert!(c.ended || c.client_ended || c.waiting, "{what}: Java's reader ended, {}", f[1]),
            ("eof", Some(c)) => {
                // The socket closes at once where the wire ends the link, and at the close wait where only this
                // side's Close has gone.
                let waits = c.waiting && !c.ended && !c.client_ended;
                assert_eq!(f[1], if waits { "wait" } else { "now" }, "{what}");
            }
            (other, _) => panic!("{what}: a step of {other}"),
        }
    }
    finish(case);
    assert_eq!(cases, 76);
}

/// A frame as a client masks it.
fn masked(first: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![first];
    match payload.len() {
        n if n < 126 => f.push(0x80 | n as u8),
        n if n < 65536 => {
            f.push(0x80 | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(0x80 | 127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    let mask = [0x5A, 0xC3, 0x0F, 0x91];
    f.extend_from_slice(&mask);
    f.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i & 3]));
    f
}

/// A link fed its bytes one at a time reads the same stream and answers the same frames as one fed them whole.
#[test]
fn a_link_fed_a_byte_at_a_time_is_the_link_fed_whole() {
    let mut bytes = Vec::new();
    bytes.extend(masked(0x82, &[0, 1, 19]));
    bytes.extend(masked(0x89, b"ping"));
    bytes.extend(masked(0x02, &[7; 300]));
    bytes.extend(masked(0x80, &[8; 70]));
    bytes.extend(masked(0x81, "héllo".as_bytes()));
    bytes.extend(masked(0x88, &[3, 232]));
    let mut whole = (Link::new(None, Some("binary")), Vec::new(), Vec::new());
    assert_eq!(whole.0.feed(&bytes, &mut whole.1, &mut whole.2), Flow::End);
    let mut split = (Link::new(None, Some("binary")), Vec::new(), Vec::new());
    for (i, b) in bytes.iter().enumerate() {
        let flow = split.0.feed(&[*b], &mut split.1, &mut split.2);
        assert_eq!(flow == Flow::End, i == bytes.len() - 1, "byte {i}");
    }
    assert_eq!(whole.1.len(), 3 + 300 + 70);
    assert_eq!((whole.1, whole.2), (split.1, split.2));
}
