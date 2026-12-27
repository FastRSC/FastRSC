//! The hosted family (docs/self-hosted-bots.md §3, `HostedFamily`): a launcher link's channel of OPEN's version
//! [`VERSION`] carries one hosted seat, its limits the seat's `u16 interests`. Its DATA is a stream of messages, each
//! a `u32` length counting its type and body, a `u8` type and the body, big-endian, as a link frame is. The link is not
//! trusted: only a seat's messages are read on it, and any other type is the link's protocol error.
//! A deliberate deviation (design §2, D-hosted-family).

use crate::Malformed;

/// OPEN's version of a hosted-family channel, beside the custom family's 10001 to 19999.
pub const VERSION: i32 = 20001;

/// Server to engine, once a tick while the player is in the world or records wait: `u32 tick, u8 flags`
/// ([`crate::IN_WORLD`], [`crate::WALKING`]) `, u16 index, u16 x, u16 y`, then the seat's records to the message's end.
pub const SEAT: u8 = 1;
/// Server to engine: `u8 kind, u8 code`, as a TICK's control gives them ([`crate::CLOSED`] and its code), before the
/// channel's CLOSED.
pub const CONTROL: u8 = 2;
/// Server to engine, first on the channel each time its open is answered OK, a login's or a reattach's: `u32 idle_ms`,
/// the world's `idle_timer`, which an engine waits out after an idle logout as the hosted engine does (`idle_wait_ms`).
pub const RULES: u8 = 3;

/// Engine to server: `u8 command` and its fields, as a COMMAND entry's body.
pub const COMMAND: u8 = 1;
/// Engine to server: `u16 interests`, from the seat's next tick on.
pub const INTEREST: u8 = 2;

/// The longest message the engine may send, its type and body: a COMMAND entry's body is u16-sized.
pub const MAX_IN: usize = 1 + 0xFFFF;

/// What takes a seat's messages, each its type and body, in order.
pub type Sink<'a> = dyn FnMut(u8, &[u8]) -> Result<(), Malformed> + 'a;

/// A seat's messages as they come in across a channel's DATA frames.
#[derive(Default)]
pub struct Reader {
    buf: Vec<u8>,
}

impl Reader {
    /// `b` after what came before, each whole message to `out` in order, its type and body; a length past `max`, or
    /// of no type, breaks the protocol, as does what `out` says does.
    pub fn feed(&mut self, b: &[u8], max: usize, out: &mut Sink<'_>) -> Result<(), Malformed> {
        self.buf.extend_from_slice(b);
        let mut at = 0;
        let result = loop {
            if self.buf.len() - at < 4 {
                break Ok(());
            }
            let n = u32::from_be_bytes([self.buf[at], self.buf[at + 1], self.buf[at + 2], self.buf[at + 3]]) as usize;
            if n < 1 || n > max {
                break Err(Malformed(format!("a hosted message of {n} bytes")));
            }
            if self.buf.len() - at - 4 < n {
                break Ok(());
            }
            let r = out(self.buf[at + 4], &self.buf[at + 5..at + 4 + n]);
            at += 4 + n;
            if r.is_err() {
                break r;
            }
        };
        self.buf.drain(..at);
        result
    }

    /// A part message dropped, as a reattach's new stream starts whole.
    pub fn reset(&mut self) {
        self.buf.clear();
    }
}

/// A message of `kind` whose body is `body`.
pub fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(5 + body.len());
    m.extend_from_slice(&(body.len() as u32 + 1).to_be_bytes());
    m.push(kind);
    m.extend_from_slice(body);
    m
}

/// A SEAT message: its header and `records`.
pub fn seat(tick: i32, flags: u8, index: i32, x: i32, y: i32, records: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(16 + records.len());
    m.extend_from_slice(&(records.len() as u32 + 12).to_be_bytes());
    m.push(SEAT);
    m.extend_from_slice(&(tick as u32).to_be_bytes());
    m.push(flags);
    for v in [index, x, y] {
        m.extend_from_slice(&(v as u16).to_be_bytes());
    }
    m.extend_from_slice(records);
    m
}

/// A CONTROL message.
pub fn control(kind: u8, code: u8) -> Vec<u8> {
    message(CONTROL, &[kind, code])
}

/// A RULES message.
pub fn rules(idle_ms: u32) -> Vec<u8> {
    message(RULES, &idle_ms.to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_read_whole_across_frames() {
        let mut stream = message(COMMAND, &[9, 1, 2]);
        stream.extend(message(INTEREST, &[0, 0xFF]));
        let mut r = Reader::default();
        let mut got = Vec::new();
        for b in stream.chunks(3) {
            r.feed(b, MAX_IN, &mut |t, body| {
                got.push((t, body.to_vec()));
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(got, vec![(COMMAND, vec![9, 1, 2]), (INTEREST, vec![0, 0xFF])]);
    }

    #[test]
    fn a_length_of_no_type_or_past_the_bound_breaks_the_protocol() {
        let mut r = Reader::default();
        assert!(r.feed(&[0, 0, 0, 0], MAX_IN, &mut |_, _| Ok(())).is_err());
        let mut r = Reader::default();
        assert!(r.feed(&(MAX_IN as u32 + 1).to_be_bytes(), MAX_IN, &mut |_, _| Ok(())).is_err());
    }

    /// `name`'s bytes in `rust/server/tests/vectors/hosted-family.txt`, which the Java server's `HostedFamilyVectorsTest`
    /// reads too.
    pub(crate) fn vector(name: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/hosted-family.txt");
        let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let line = all
            .lines()
            .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
            .unwrap_or_else(|| panic!("no vector {name}"));
        (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
    }

    #[test]
    fn the_messages_are_the_vectors() {
        assert_eq!(vector("seat"), seat(7, crate::IN_WORLD, 1, 120, 648, &[0xAB]));
        let records = vector("view-records");
        assert_eq!(vector("seat-view"), seat(42, crate::IN_WORLD | crate::WALKING, 9, 120, 648, &records));
        assert_eq!(vector("control-closed"), control(crate::CLOSED, 1));
        assert_eq!(vector("rules"), rules(300_000));
        assert_eq!(vector("command-walk"), message(COMMAND, &[2, 0, 123, 2, 136, 0]));
        assert_eq!(vector("interest"), message(INTEREST, &[0, 0xFF]));
    }

    #[test]
    fn a_seat_message_is_its_header_and_records() {
        assert_eq!(
            seat(7, crate::IN_WORLD, 1, 120, 648, &[0xAB]),
            vec![0, 0, 0, 13, SEAT, 0, 0, 0, 7, 1, 0, 1, 0, 120, 2, 136, 0xAB]
        );
    }
}
