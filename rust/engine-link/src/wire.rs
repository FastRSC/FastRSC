//! The hosted link on the launcher link's wire (docs/self-hosted-bots.md §3.2): the one encoding of the internal socket
//! and of the in-memory hosts, with the trusted extension. The link's messages keep their bodies (the frames of
//! docs/hosted-engine.md §2, which [`crate::FromServer`] and [`crate::ToServer`] encode); on the wire each goes as the
//! launcher link's frames (`fastrsc_botlink::wire`: a varint head, a varint length, the payload):
//!
//! - The engine opens with the preamble and a HELLO of no session whose capabilities ask for [`EXTENSION`], then the
//!   hosted protocol; the server's WELCOME grants it, and after its fields gives each world's tick and join.
//! - A seat is a hosted-family channel (`hosted_family`), its id the seat's number within its world. Its OPEN carries
//!   the trusted fields in its limits (`u16 interests, str token, str address`); its login's answer is OPENED; its
//!   close CLOSE or, from the server, a CONTROL then CLOSED. Its DATA is hosted-family messages: SEAT and CONTROL from
//!   the server, COMMAND and INTEREST from the engine, and the seat's extension entries by their entry kind.
//! - A world's tick is one batch: TICK (the world and tick), its seats' DATA, its logins' answers and closes, its
//!   WORLD section, then BATCH. The engine's COMMANDS are one batch too: COMMANDS (the world and join), its entries,
//!   BATCH. Every other message is a control frame of the extension's alone.
//!
//! Only a [`Trusted`] link takes the extension: the launcher link's acceptors read no frame type past
//! `fastrsc_botlink::wire::ACK`, and its hosted-family channels no message but a seat's.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::{Malformed, hosted_family as hf};
use fastrsc_botlink::wire::{self as bw, Frame};

/// HELLO's and WELCOME's capability: the trusted extension, asked for and granted.
pub const EXTENSION: u64 = 2;
/// HELLO's client.
pub const CLIENT: &str = "fastrsc-hosted";

/// The extension's control frames.
pub const TICK: u64 = 16;
pub const WORLD: u64 = 17;
pub const BOTS: u64 = 18;
pub const JOINED: u64 = 19;
pub const LEFT: u64 = 20;
pub const MEMORY_ASK: u64 = 21;
pub const COMMANDS: u64 = 22;
pub const MEMORY_ANSWER: u64 = 23;

/// A seat's extension entries in its channel, by their entry kind; COMMAND and INTEREST are the family's own.
const SEAT_EXTENSION: [u8; 9] = [
    crate::SNAPSHOT,
    crate::CHECK_VIEWS,
    crate::DETACH,
    crate::MEMORY,
    crate::STATUS,
    crate::CPU,
    crate::VARS,
    crate::HEARD,
    crate::NOTES,
];

/// Whether `kind`, a message's type in a hosted-family channel, is the trusted extension's.
pub fn seat_extension(kind: u8) -> bool {
    SEAT_EXTENSION.contains(&kind)
}

/// The grant of the trusted extension: a link that holds one takes the extension's frames and writes them. Made only
/// by the internal socket's acceptor and by the hosts of an engine in the server's process or in memory;
/// `TrustedGrantTest` (tools/deviations) fails on any other maker.
pub struct Trusted(());

impl Trusted {
    pub fn grant() -> Trusted {
        Trusted(())
    }
}

fn err(e: impl std::fmt::Display) -> Malformed {
    Malformed(e.to_string())
}

/// A varint of at most `max`.
fn uv(i: &mut bw::In<'_>, max: u64, what: &str) -> Result<u64, Malformed> {
    let v = i.uv().map_err(err)?;
    if v > max {
        return Err(Malformed(format!("{what} {v}, past {max}")));
    }
    Ok(v)
}

/// A length and its bytes, at most `max` of them.
fn bytes(i: &mut bw::In<'_>, max: usize) -> Result<Vec<u8>, Malformed> {
    i.bytes(max.min(i32::MAX as usize) as i32).map_err(err)
}

fn done(i: &bw::In<'_>, what: &str) -> Result<(), Malformed> {
    if i.more() {
        return Err(Malformed(format!("{} bytes past {what}", i.remaining())));
    }
    Ok(())
}

/// A protocol str (u16 length, UTF-8) of `b`.
fn str16(o: &mut crate::Out, b: &[u8]) -> Result<(), Malformed> {
    if b.len() > 0xFFFF {
        return Err(Malformed(format!("a string of {} bytes", b.len())));
    }
    o.u16(b.len() as u16).bytes(b);
    Ok(())
}

fn frame(o: &mut Vec<u8>, kind: u64, body: bw::Out) {
    bw::write_uv(o, bw::control(kind));
    bw::write_uv(o, body.size() as u64);
    o.extend_from_slice(body.array());
}

fn data(o: &mut Vec<u8>, channel: u32, b: &[u8]) {
    bw::write_uv(o, u64::from(channel) << 1);
    bw::write_uv(o, b.len() as u64);
    o.extend_from_slice(b);
}

/// The hosted-family messages of a DATA payload, whole, each its type and body.
fn messages(payload: &[u8]) -> Result<Vec<(u8, &[u8])>, Malformed> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < payload.len() {
        if payload.len() - at < 5 {
            return Err(Malformed("a DATA frame ends inside a message".into()));
        }
        let n = u32::from_be_bytes(payload[at..at + 4].try_into().expect("four")) as usize;
        if n < 1 || n > payload.len() - at - 4 {
            return Err(Malformed(format!("a hosted message of {n} bytes in a DATA frame")));
        }
        out.push((payload[at + 4], &payload[at + 5..at + 4 + n]));
        at += 4 + n;
    }
    Ok(out)
}

/// A frame read off the link's bytes, the stream's errors as [`Malformed`].
fn frames(reader: &mut bw::Reader, b: &[u8], out: &mut Vec<Frame>) -> Result<(), Malformed> {
    reader
        .feed(b, &mut |f, _| {
            out.push(f);
            Ok(())
        })
        .map_err(Malformed)
}

/// The preamble, taken as it comes.
#[derive(Default)]
struct Preamble {
    seen: usize,
}

impl Preamble {
    /// `b` less the preamble's bytes still awaited; [`Malformed`] for a byte that is not the preamble's.
    fn take<'a>(&mut self, b: &'a [u8]) -> Result<&'a [u8], Malformed> {
        let n = (bw::PREAMBLE.len() - self.seen).min(b.len());
        if b[..n] != bw::PREAMBLE[self.seen..self.seen + n] {
            return Err(Malformed("not the launcher link's preamble".into()));
        }
        self.seen += n;
        Ok(&b[n..])
    }
}

/// The engine's COMMANDS under way: its world and join, and its entries as a COMMANDS frame's body writes them.
struct Batch {
    world: u16,
    join: u32,
    count: u32,
    entries: crate::Out,
}

impl Batch {
    fn entry(&mut self, kind: u8, seat: u32, body: &[u8]) -> Result<(), Malformed> {
        if body.len() > 0xFFFF {
            return Err(Malformed(format!("an entry of {} bytes", body.len())));
        }
        self.entries.u8(kind).u32(seat).u16(body.len() as u16).bytes(body);
        self.count += 1;
        Ok(())
    }

    /// The COMMANDS frame's body.
    fn body(&self) -> Vec<u8> {
        let mut o = crate::Out::with_capacity(crate::COMMANDS_HEAD + self.entries.0.len());
        o.u16(self.world).u32(self.join).u32(self.count).bytes(&self.entries.0);
        o.0
    }
}

/// The server's end of a trusted link: the engine's bytes read into its frames, the server's frames written as the
/// wire's.
pub struct ServerEnd {
    preamble: Preamble,
    reader: bw::Reader,
    batch: Option<Batch>,
    seq: u64,
}

impl ServerEnd {
    pub fn new(_: Trusted) -> ServerEnd {
        ServerEnd { preamble: Preamble::default(), reader: bw::Reader::new(crate::MAX_FRAME), batch: None, seq: 0 }
    }

    /// The engine's bytes as they came: each frame they finish to `out`, its type and body, in order. A batch's
    /// COMMANDS go at its BATCH; one broken off by a frame that breaks the protocol goes with the entries before it,
    /// then the error, so those entries act as a COMMANDS frame's before a malformed entry do.
    pub fn feed(&mut self, b: &[u8], out: &mut dyn FnMut(u8, Vec<u8>)) -> Result<(), Malformed> {
        let b = self.preamble.take(b)?;
        let mut got = Vec::new();
        let read = frames(&mut self.reader, b, &mut got);
        for f in got {
            if let Err(e) = self.frame(f, out) {
                if let Some(batch) = self.batch.take() {
                    out(crate::COMMANDS, batch.body());
                }
                return Err(e);
            }
        }
        read
    }

    fn frame(&mut self, f: Frame, out: &mut dyn FnMut(u8, Vec<u8>)) -> Result<(), Malformed> {
        let mut i = bw::In::new(&f.payload);
        if f.data() {
            let Some(batch) = self.batch.as_mut() else {
                return Err(Malformed("a seat's DATA outside a COMMANDS batch".into()));
            };
            let seat = f.channel() as u32;
            for (kind, body) in messages(&f.payload)? {
                let kind = match kind {
                    hf::COMMAND => crate::COMMAND,
                    hf::INTEREST => crate::INTEREST,
                    k if seat_extension(k) => k,
                    k => return Err(Malformed(format!("a seat's message of type {k}"))),
                };
                batch.entry(kind, seat, body)?;
            }
            return Ok(());
        }
        match f.kind() {
            bw::HELLO => {
                let _client = bytes(&mut i, 0xFFFF)?;
                if !bytes(&mut i, 0xFFFF)?.is_empty() {
                    return Err(Malformed("a HELLO with a session on the internal link".into()));
                }
                let caps = i.uv().map_err(err)?;
                if caps != EXTENSION {
                    return Err(Malformed(format!(
                        "a HELLO of capabilities {caps}, where the internal link takes {EXTENSION}"
                    )));
                }
                let protocol = uv(&mut i, 0xFFFF, "a HELLO's protocol")?;
                done(&i, "HELLO")?;
                out(crate::HELLO, (protocol as u16).to_be_bytes().to_vec());
            }
            COMMANDS => {
                if self.batch.is_some() {
                    return Err(Malformed("a COMMANDS inside a batch".into()));
                }
                let world = uv(&mut i, 0xFFFF, "a COMMANDS' world")? as u16;
                let join = uv(&mut i, u64::from(u32::MAX), "a COMMANDS' join")? as u32;
                done(&i, "COMMANDS")?;
                self.batch = Some(Batch { world, join, count: 0, entries: crate::Out::with_capacity(64) });
            }
            bw::OPEN => {
                let Some(batch) = self.batch.as_mut() else {
                    return Err(Malformed("an OPEN outside a COMMANDS batch".into()));
                };
                let seat = uv(&mut i, u64::from(u32::MAX), "an OPEN's channel")? as u32;
                let world = uv(&mut i, 0xFFFF, "an OPEN's world")?;
                if world != u64::from(batch.world) {
                    return Err(Malformed(format!("an OPEN of world {world} in world {}'s batch", batch.world)));
                }
                let version = i.uv().map_err(err)?;
                if version != hf::VERSION as u64 {
                    return Err(Malformed(format!("an OPEN of version {version}")));
                }
                let username = bytes(&mut i, 0xFFFF)?;
                let _uid = i.i64().map_err(err)?;
                let limits = bytes(&mut i, 0xFFFF)?;
                done(&i, "OPEN")?;
                let mut l = crate::In::new(&limits);
                let interests = l.u16()?;
                let n = usize::from(l.u16()?);
                let token = l.bytes(n)?;
                let n = usize::from(l.u16()?);
                let address = l.bytes(n)?;
                l.done()?;
                let mut body = crate::Out::with_capacity(8 + username.len() + token.len() + address.len());
                str16(&mut body, &username)?;
                str16(&mut body, token)?;
                str16(&mut body, address)?;
                body.u16(interests);
                batch.entry(crate::OPEN, seat, &body.0)?;
            }
            bw::CLOSE => {
                let Some(batch) = self.batch.as_mut() else {
                    return Err(Malformed("a CLOSE outside a COMMANDS batch".into()));
                };
                let seat = uv(&mut i, u64::from(u32::MAX), "a CLOSE's channel")? as u32;
                done(&i, "CLOSE")?;
                batch.entry(crate::CLOSE, seat, &[])?;
            }
            bw::BATCH => {
                let Some(batch) = self.batch.take() else {
                    return Err(Malformed("a BATCH with no COMMANDS".into()));
                };
                i.uv().map_err(err)?;
                done(&i, "BATCH")?;
                out(crate::COMMANDS, batch.body());
            }
            MEMORY_ANSWER if self.batch.is_none() => out(crate::MEMORY_ANSWER, f.payload),
            k => return Err(Malformed(format!("a frame of type {k} on the internal link"))),
        }
        Ok(())
    }

    /// The server's frame of `kind` and `body` (docs/hosted-engine.md §2) as the wire's frames, after `out`'s bytes.
    /// The server makes its frames whole: one it cannot write is a programming error.
    pub fn write(&mut self, kind: u8, body: &[u8], out: &mut Vec<u8>) {
        let mut i = crate::In::new(body);
        let r: Result<(), Malformed> = (|| {
            match kind {
                crate::WELCOME => {
                    let protocol = i.u16()?;
                    let n = i.u16()?;
                    let mut worlds = Vec::with_capacity(usize::from(n));
                    for _ in 0..n {
                        worlds.push((i.u16()?, i.u32()?, i.u32()?));
                    }
                    i.done()?;
                    let mut w =
                        bw::Out::new().uv(u64::from(bw::PROTOCOL)).uv(EXTENSION).str("").uv(worlds.len() as u64);
                    for &(n, _, _) in &worlds {
                        w = w.uv(u64::from(n));
                    }
                    w = w.uv(0).uv(crate::MAX_FRAME as u64).uv(0).uv(0).uv(0).bytes(&[]).uv(u64::from(protocol));
                    for &(_, ms, join) in &worlds {
                        w = w.uv(u64::from(ms)).uv(u64::from(join));
                    }
                    frame(out, bw::WELCOME, w);
                }
                crate::TICK => {
                    let world = i.u16()?;
                    let tick = i.u32()?;
                    frame(out, TICK, bw::Out::new().uv(u64::from(world)).uv(u64::from(tick)));
                    for _ in 0..i.u16()? {
                        let (seat, flags, index, x, y) = (i.u32()?, i.u8()?, i.u16()?, i.u16()?, i.u16()?);
                        let n = i.u32()? as usize;
                        let records = i.bytes(n)?;
                        let m = hf::seat(tick as i32, flags, i32::from(index), i32::from(x), i32::from(y), records);
                        data(out, seat, &m);
                    }
                    for _ in 0..i.u16()? {
                        let (kind, seat, code) = (i.u8()?, i.u32()?, i.u8()?);
                        match kind {
                            crate::OPENED | crate::REFUSED => {
                                let status = if kind == crate::OPENED { bw::OK } else { bw::REFUSED };
                                let f = bw::Out::new().uv(u64::from(seat)).u8(status).u8(code).uv(0);
                                frame(out, bw::OPENED, f);
                            }
                            crate::CLOSED => {
                                data(out, seat, &hf::control(kind, code));
                                frame(out, bw::CLOSED, bw::Out::new().uv(u64::from(seat)).u8(bw::BY_SERVER));
                            }
                            crate::WATCH | crate::ASK_VARS => data(out, seat, &hf::control(kind, code)),
                            k => return Err(Malformed(format!("a control of kind {k}"))),
                        }
                    }
                    let section = i.bytes(i.left())?;
                    if section.is_empty() {
                        return Err(Malformed("a TICK without its WORLD section".into()));
                    }
                    frame(out, WORLD, bw::Out::new().raw(section));
                    self.seq += 1;
                    frame(out, bw::BATCH, bw::Out::new().uv(self.seq));
                }
                crate::ERROR => {
                    let n = usize::from(i.u16()?);
                    let why = i.bytes(n)?;
                    i.done()?;
                    frame(out, bw::ERROR, bw::Out::new().uv(bw::PROTOCOL_ERROR).bytes(why));
                }
                crate::BOTS => frame(out, BOTS, bw::Out::new().raw(body)),
                crate::JOINED => frame(out, JOINED, bw::Out::new().raw(body)),
                crate::LEFT => frame(out, LEFT, bw::Out::new().raw(body)),
                crate::MEMORY_ASK => frame(out, MEMORY_ASK, bw::Out::new().raw(body)),
                k => return Err(Malformed(format!("a server frame of type {k}"))),
            }
            Ok(())
        })();
        if let Err(e) = r {
            panic!("the server's frame of type {kind} does not go on the wire: {e}");
        }
    }

    /// `m` as the wire's frames, after `out`'s bytes.
    pub fn encode(&mut self, m: &crate::FromServer, out: &mut Vec<u8>) {
        let f = m.encode();
        self.write(f[4], &f[5..], out);
    }
}

/// A tick under way at the engine's end, as its TICK frame's body writes it.
struct TickBatch {
    world: u16,
    tick: u32,
    seats: crate::Out,
    nseats: u16,
    controls: crate::Out,
    ncontrols: u16,
    /// The seat of a CLOSED control whose CLOSED frame is still to come: it comes next.
    closing: Option<u32>,
    section: Option<Vec<u8>>,
}

/// The engine's end of the link: the server's bytes read into its frames, the engine's frames written as the wire's.
pub struct EngineEnd {
    reader: bw::Reader,
    tick: Option<TickBatch>,
    seq: u64,
    started: bool,
}

impl Default for EngineEnd {
    fn default() -> EngineEnd {
        EngineEnd::new()
    }
}

impl EngineEnd {
    pub fn new() -> EngineEnd {
        EngineEnd { reader: bw::Reader::new(crate::MAX_FRAME), tick: None, seq: 0, started: false }
    }

    /// The server's bytes as they came: each frame they finish to `out`, its type and body, in order; a tick's at its
    /// BATCH.
    pub fn feed(&mut self, b: &[u8], out: &mut dyn FnMut(u8, Vec<u8>)) -> Result<(), Malformed> {
        let mut got = Vec::new();
        let read = frames(&mut self.reader, b, &mut got);
        for f in got {
            self.frame(f, out)?;
        }
        read
    }

    fn frame(&mut self, f: Frame, out: &mut dyn FnMut(u8, Vec<u8>)) -> Result<(), Malformed> {
        let mut i = bw::In::new(&f.payload);
        if let Some(seat) = self.tick.as_ref().and_then(|t| t.closing)
            && (f.data() || f.kind() != bw::CLOSED)
        {
            return Err(Malformed(format!("a CLOSED control of channel {seat} with no CLOSED frame after it")));
        }
        if f.data() {
            let Some(t) = self.tick.as_mut() else {
                return Err(Malformed("a seat's DATA outside a tick".into()));
            };
            let seat = f.channel() as u32;
            for (kind, body) in messages(&f.payload)? {
                let mut b = crate::In::new(body);
                match kind {
                    hf::SEAT => {
                        if b.u32()? != t.tick {
                            return Err(Malformed("a SEAT of another tick".into()));
                        }
                        let (flags, index, x, y) = (b.u8()?, b.u16()?, b.u16()?, b.u16()?);
                        let records = b.bytes(b.left())?;
                        t.seats.u32(seat).u8(flags).u16(index).u16(x).u16(y).u32(records.len() as u32).bytes(records);
                        t.nseats =
                            t.nseats.checked_add(1).ok_or_else(|| Malformed("a tick's seats past 65535".into()))?;
                    }
                    hf::CONTROL => {
                        let (k, code) = (b.u8()?, b.u8()?);
                        b.done()?;
                        if !matches!(k, crate::CLOSED | crate::WATCH | crate::ASK_VARS) {
                            return Err(Malformed(format!("a CONTROL of kind {k}")));
                        }
                        t.control(k, seat, code)?;
                    }
                    k => return Err(Malformed(format!("a server's message of type {k}"))),
                }
            }
            return Ok(());
        }
        match f.kind() {
            bw::WELCOME => {
                let _protocol = i.uv().map_err(err)?;
                let caps = i.uv().map_err(err)?;
                if caps != EXTENSION {
                    return Err(Malformed(format!("a WELCOME of capabilities {caps}: no trusted extension")));
                }
                bytes(&mut i, 0xFFFF)?;
                let n = uv(&mut i, 0xFFFF, "a WELCOME's worlds")? as usize;
                let mut worlds = Vec::with_capacity(n);
                for _ in 0..n {
                    worlds.push(uv(&mut i, 0xFFFF, "a world")? as u16);
                }
                for _ in 0..5 {
                    i.uv().map_err(err)?;
                }
                bytes(&mut i, crate::MAX_FRAME)?;
                let protocol = uv(&mut i, 0xFFFF, "the hosted protocol")? as u16;
                let mut o = crate::Out::with_capacity(4 + 10 * n);
                o.u16(protocol).u16(n as u16);
                for w in worlds {
                    let ms = uv(&mut i, u64::from(u32::MAX), "a world's tick")? as u32;
                    let join = uv(&mut i, u64::from(u32::MAX), "a world's join")? as u32;
                    o.u16(w).u32(ms).u32(join);
                }
                done(&i, "WELCOME")?;
                out(crate::WELCOME, o.0);
            }
            TICK if self.tick.is_none() => {
                let world = uv(&mut i, 0xFFFF, "a TICK's world")? as u16;
                let tick = uv(&mut i, u64::from(u32::MAX), "a TICK's tick")? as u32;
                done(&i, "TICK")?;
                self.tick = Some(TickBatch {
                    world,
                    tick,
                    seats: crate::Out::with_capacity(256),
                    nseats: 0,
                    controls: crate::Out::with_capacity(16),
                    ncontrols: 0,
                    closing: None,
                    section: None,
                });
            }
            bw::OPENED if self.tick.is_some() => {
                let t = self.tick.as_mut().expect("a tick");
                let seat = uv(&mut i, u64::from(u32::MAX), "an OPENED's channel")? as u32;
                let status = i.u8().map_err(err)?;
                let code = i.u8().map_err(err)?;
                i.uv().map_err(err)?;
                done(&i, "OPENED")?;
                let kind = match status {
                    bw::OK => crate::OPENED,
                    bw::REFUSED => crate::REFUSED,
                    s => return Err(Malformed(format!("an OPENED of status {s}"))),
                };
                t.control(kind, seat, code)?;
            }
            bw::CLOSED if self.tick.is_some() => {
                let t = self.tick.as_mut().expect("a tick");
                let seat = uv(&mut i, u64::from(u32::MAX), "a CLOSED's channel")? as u32;
                i.u8().map_err(err)?;
                done(&i, "CLOSED")?;
                if t.closing != Some(seat) {
                    return Err(Malformed(format!("a CLOSED of channel {seat} with no CONTROL before it")));
                }
                t.closing = None;
            }
            WORLD if self.tick.as_ref().is_some_and(|t| t.section.is_none()) => {
                if f.payload.is_empty() {
                    return Err(Malformed("an empty WORLD section".into()));
                }
                self.tick.as_mut().expect("a tick").section = Some(f.payload);
            }
            bw::BATCH if self.tick.is_some() => {
                let t = self.tick.take().expect("a tick");
                let Some(section) = t.section else {
                    return Err(Malformed("a tick's BATCH before its WORLD".into()));
                };
                let mut o = crate::Out::with_capacity(10 + t.seats.0.len() + t.controls.0.len() + section.len());
                o.u16(t.world).u32(t.tick).u16(t.nseats).bytes(&t.seats.0);
                o.u16(t.ncontrols).bytes(&t.controls.0).bytes(&section);
                out(crate::TICK, o.0);
            }
            bw::ERROR => {
                i.uv().map_err(err)?;
                let why = bytes(&mut i, 0xFFFF)?;
                let mut o = crate::Out::with_capacity(2 + why.len());
                str16(&mut o, &why)?;
                out(crate::ERROR, o.0);
            }
            BOTS if self.tick.is_none() => out(crate::BOTS, f.payload),
            JOINED if self.tick.is_none() => out(crate::JOINED, f.payload),
            LEFT if self.tick.is_none() => out(crate::LEFT, f.payload),
            MEMORY_ASK if self.tick.is_none() => out(crate::MEMORY_ASK, f.payload),
            k => return Err(Malformed(format!("a frame of type {k} where the link has none"))),
        }
        Ok(())
    }

    /// The engine's frame of `kind` and `body` (docs/hosted-engine.md §2) as the wire's frames, after `out`'s bytes:
    /// the first the link writes after the preamble.
    pub fn write(&mut self, kind: u8, body: &[u8], out: &mut Vec<u8>) -> Result<(), Malformed> {
        let mut i = crate::In::new(body);
        if !self.started {
            self.started = true;
            out.extend_from_slice(&bw::PREAMBLE);
        }
        match kind {
            crate::HELLO => {
                let protocol = i.u16()?;
                i.done()?;
                let h = bw::Out::new().str(CLIENT).str("").uv(EXTENSION).uv(u64::from(protocol));
                frame(out, bw::HELLO, h);
            }
            crate::COMMANDS => {
                let mut c = crate::Commands::read(body)?;
                frame(out, COMMANDS, bw::Out::new().uv(u64::from(c.world)).uv(u64::from(c.join)));
                while let Some((kind, seat, body)) = c.next_body()? {
                    match kind {
                        crate::OPEN => {
                            let mut b = crate::In::new(body);
                            let n = usize::from(b.u16()?);
                            let username = b.bytes(n)?;
                            let n = usize::from(b.u16()?);
                            let token = b.bytes(n)?;
                            let n = usize::from(b.u16()?);
                            let address = b.bytes(n)?;
                            let interests = b.u16()?;
                            b.done()?;
                            let mut limits = crate::Out::with_capacity(6 + token.len() + address.len());
                            limits.u16(interests);
                            str16(&mut limits, token)?;
                            str16(&mut limits, address)?;
                            let o = bw::Out::new()
                                .uv(u64::from(seat))
                                .uv(u64::from(c.world))
                                .uv(hf::VERSION as u64)
                                .bytes(username)
                                .i64(0)
                                .bytes(&limits.0);
                            frame(out, bw::OPEN, o);
                        }
                        crate::CLOSE => {
                            if !body.is_empty() {
                                return Err(Malformed("a CLOSE with a body".into()));
                            }
                            frame(out, bw::CLOSE, bw::Out::new().uv(u64::from(seat)));
                        }
                        crate::COMMAND => data(out, seat, &hf::message(hf::COMMAND, body)),
                        crate::INTEREST => data(out, seat, &hf::message(hf::INTEREST, body)),
                        k if seat_extension(k) => data(out, seat, &hf::message(k, body)),
                        k => return Err(Malformed(format!("an entry of kind {k}"))),
                    }
                }
                c.done()?;
                self.seq += 1;
                frame(out, bw::BATCH, bw::Out::new().uv(self.seq));
            }
            crate::MEMORY_ANSWER => frame(out, MEMORY_ANSWER, bw::Out::new().raw(body)),
            k => return Err(Malformed(format!("an engine frame of type {k}"))),
        }
        Ok(())
    }

    /// `m` as the wire's frames, after `out`'s bytes.
    pub fn encode(&mut self, m: &crate::ToServer, out: &mut Vec<u8>) -> Result<(), Malformed> {
        let f = m.encode();
        self.write(f[4], &f[5..], out)
    }
}

impl TickBatch {
    fn control(&mut self, kind: u8, seat: u32, code: u8) -> Result<(), Malformed> {
        if self.section.is_some() {
            return Err(Malformed("a tick's control after its WORLD".into()));
        }
        self.controls.u8(kind).u32(seat).u8(code);
        self.ncontrols =
            self.ncontrols.checked_add(1).ok_or_else(|| Malformed("a tick's controls past 65535".into()))?;
        if kind == crate::CLOSED {
            self.closing = Some(seat);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
