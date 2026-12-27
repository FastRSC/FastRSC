//! A launcher link a host carries in memory (docs/bot-transport.md §6.5), the recorder's and the replay's.

use crate::bot_channel::{BotChannel, Carrier};
use crate::bot_link::BotLink;
use crate::bot_transport::{BotTransport, Opener, Unchecked, World};
use crate::session::{self, Kind, Opens};
use crate::{Locked, wire};
use fastrsc_botlink::wire::{Frame, In, Out, ProtocolError, ReadError};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// The client's bytes not yet a whole frame, and whether the preamble is read. Under its lock, which orders a feed
/// against the link's loss.
#[derive(Default)]
struct Input {
    unread: Vec<u8>,
    preambled: bool,
}

/// What the server wrote, not yet read, and how much it has written in all.
#[derive(Default)]
struct Written {
    out: Vec<u8>,
    bytes: u64,
}

/// A launcher link a host carries in memory: the client's bytes handed in as written, preamble and HELLO first, each
/// whole frame handled before the call returns; what the server writes for it kept in the order written, each frame
/// as it is made, with no batches and no compression, so that the same frames in give the same bytes out. Its
/// channels are a launcher link's in every other way. Its host is loopback, exempt from the buckets and the caps.
/// A deliberate deviation (design §2, D-hosted-family).
pub struct MemoryLink {
    me: Weak<MemoryLink>,
    transport: Arc<BotTransport>,
    label: String,
    channels: Mutex<BTreeMap<i32, Arc<BotChannel>>>,
    closed_by_server: Mutex<HashSet<i32>>,
    opens_in_flight: AtomicI32,
    input: Mutex<Input>,
    welcomed: AtomicBool,
    client: Mutex<String>,
    session_token: Mutex<Option<String>>,
    session_hash: Mutex<Option<Vec<u8>>>,
    user: AtomicI64,
    written: Mutex<Written>,
    ended: AtomicBool,
    closing: AtomicBool,
}

/// Every character of `s` outside printable ASCII as `?`.
fn printable(s: &str) -> String {
    s.chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect()
}

/// Why a feed stopped: answered with ERROR `code` and its text.
struct Failed(u64, String);

impl From<ProtocolError> for Failed {
    fn from(e: ProtocolError) -> Failed {
        Failed(e.code, e.message)
    }
}

impl From<ReadError> for Failed {
    fn from(e: ReadError) -> Failed {
        match e {
            ReadError::Protocol(e) => e.into(),
            other => Failed(wire::PROTOCOL_ERROR, other.to_string()),
        }
    }
}

/// Where the frame at `at` of `b` ends; 0 when it is not all there.
fn frame_end(b: &[u8], at: usize) -> Result<usize, ProtocolError> {
    let mut i = at;
    let mut v: u64 = 0;
    for _ in 0..2 {
        let mut shift = 0;
        v = 0;
        loop {
            if i >= b.len() {
                return Ok(0);
            }
            if shift >= 64 {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "a varint past 64 bits"));
            }
            let c = b[i];
            i += 1;
            v |= u64::from(c & 0x7F) << shift;
            shift += 7;
            if c & 0x80 == 0 {
                break;
            }
        }
    }
    let length = v as i64;
    if length > wire::MAX_FRAME as i64 {
        return Err(ProtocolError::new(wire::TOO_LONG, format!("a frame of {length} bytes, past {}", wire::MAX_FRAME)));
    }
    if length < 0 {
        return Err(ProtocolError::new(wire::PROTOCOL_ERROR, format!("a frame of {length} bytes")));
    }
    Ok(if ((b.len() - i) as i64) < length { 0 } else { i + length as usize })
}

impl MemoryLink {
    pub(crate) fn new(transport: &Arc<BotTransport>, number: u32) -> Arc<MemoryLink> {
        Arc::new_cyclic(|me| MemoryLink {
            me: me.clone(),
            transport: transport.clone(),
            label: format!("memory link {number}"),
            channels: Mutex::new(BTreeMap::new()),
            closed_by_server: Mutex::new(HashSet::new()),
            opens_in_flight: AtomicI32::new(0),
            input: Mutex::new(Input::default()),
            welcomed: AtomicBool::new(false),
            client: Mutex::new(String::new()),
            session_token: Mutex::new(None),
            session_hash: Mutex::new(None),
            user: AtomicI64::new(0),
            written: Mutex::new(Written::default()),
            ended: AtomicBool::new(false),
            closing: AtomicBool::new(false),
        })
    }

    /// The client's `bytes`: each whole frame handled now, in order; a protocol error ends the link with ERROR.
    pub fn feed(&self, bytes: &[u8]) {
        let mut input = self.input.locked();
        if self.ended.load(Ordering::SeqCst) {
            return;
        }
        let mut b = std::mem::take(&mut input.unread);
        b.extend_from_slice(bytes);
        if let Err(Failed(code, text)) = self.frames(&mut input, b) {
            self.fail(code, &text);
        }
    }

    /// Every whole frame of `b` handled, after the preamble where it is not read yet; the rest kept for the next feed.
    fn frames(&self, input: &mut Input, b: Vec<u8>) -> Result<(), Failed> {
        let mut at = 0;
        if !input.preambled {
            if b.len() < 5 {
                input.unread = b;
                return Ok(());
            }
            if b[..4] != wire::PREAMBLE[..4] {
                return Err(ProtocolError::new(wire::BAD_PREAMBLE, "not a bot transport link").into());
            }
            if b[4] != wire::PROTOCOL {
                return Err(
                    ProtocolError::new(wire::UNSUPPORTED, format!("protocol {} is not served", b[4] as i8)).into()
                );
            }
            input.preambled = true;
            at = 5;
        }
        while !self.ended.load(Ordering::SeqCst) {
            let end = frame_end(&b, at)?;
            if end == 0 {
                break;
            }
            let f = wire::read(&mut &b[at..end], wire::MAX_FRAME)?.ok_or(ReadError::Eof)?;
            self.frame(&f)?;
            at = end;
        }
        input.unread = b[at..].to_vec();
        Ok(())
    }

    fn frame(&self, f: &Frame) -> Result<(), Failed> {
        if !self.welcomed.load(Ordering::SeqCst) {
            if f.data() || f.kind() != wire::HELLO {
                return Err(ProtocolError::new(wire::PROTOCOL_ERROR, "HELLO first").into());
            }
            let mut h = In::new(&f.payload);
            *self.client.locked() = printable(&h.str(256)?);
            let session = h.str(64)?;
            let hash = session::digest(&session);
            let opens = if session::shaped(&session) {
                match self.transport.session_kind(&hash) {
                    Ok(opens) => opens,
                    Err(Unchecked::Protocol(e)) => return Err(e.into()),
                    Err(Unchecked::Failed(e)) => {
                        return Err(Failed(wire::PROTOCOL_ERROR, format!("java.io.IOException: {e}")));
                    }
                }
            } else {
                Opens::of(Kind::None)
            };
            if opens.kind != Kind::Session {
                return Err(ProtocolError::new(
                    wire::SESSION_REJECTED,
                    "the session token is unknown, lapsed or revoked: sign in again",
                )
                .into());
            }
            *self.session_token.locked() = Some(session);
            *self.session_hash.locked() = Some(hash);
            self.user.store(opens.user, Ordering::SeqCst);
            self.welcomed.store(true, Ordering::SeqCst);
            let mut o = Out::with_capacity(512);
            o.frame(wire::control(wire::WELCOME), &BotLink::welcome_body(&self.transport, 0));
            self.write(o.array());
            return Ok(());
        }
        if f.data() {
            let channel = f.channel();
            let c = self.channels.locked().get(&channel).cloned();
            if c.is_none() && self.closed_by_server.locked().contains(&channel) {
                return Ok(());
            }
            let taken = match c {
                Some(c) => c.received(self, channel, &f.payload)?,
                None => false,
            };
            if !taken {
                return Err(
                    ProtocolError::new(wire::PROTOCOL_ERROR, format!("DATA on channel {channel}, not open")).into()
                );
            }
            return Ok(());
        }
        let mut p = In::new(&f.payload);
        match f.kind() {
            wire::OPEN => self.transport.open(self, &mut p)?,
            wire::CLOSE => {
                let channel = p.uv_int(i32::MAX)?;
                let c = self.channels.locked().remove(&channel);
                let Some(c) = c else {
                    if self.closed_by_server.locked().contains(&channel) {
                        return Ok(());
                    }
                    return Err(ProtocolError::new(
                        wire::PROTOCOL_ERROR,
                        format!("CLOSE of channel {channel}, not open"),
                    )
                    .into());
                };
                c.detach(self, true);
                self.control(wire::CLOSED, Out::with_capacity(8).uv(channel as u64).u8(wire::ANSWER));
            }
            wire::PING => self.control(wire::PONG, Out::with_capacity(10).uv(p.uv()?)),
            wire::BATCH => {
                let seq = p.uv()?;
                if p.more() && p.uv()? & wire::ACK_WANTED != 0 {
                    self.control(wire::ACK, Out::with_capacity(10).uv(seq));
                }
            }
            wire::PONG => {}
            wire::ERROR => self.lose(),
            _ => {
                return Err(ProtocolError::new(
                    wire::PROTOCOL_ERROR,
                    format!("control frame {} from a client", f.kind_int()),
                )
                .into());
            }
        }
        Ok(())
    }

    /// Ends the link with ERROR `code`, its last frame.
    fn fail(&self, code: u64, text: &str) {
        self.control(wire::ERROR, Out::with_capacity(64 + text.len()).uv(code).str(text));
        self.closing.store(true, Ordering::SeqCst);
        self.lose();
    }

    /// The client closes the link: its channels detached in id order, as every socket lost at once.
    pub fn lost(&self) {
        let _input = self.input.locked();
        self.lose();
    }

    /// [`MemoryLink::lost`], the input's lock held.
    fn lose(&self) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        let held = std::mem::take(&mut *self.channels.locked());
        for c in held.values() {
            c.detach(self, false);
        }
    }

    /// What the server wrote since the last call; none once the link has ended and all of it was read.
    pub fn read(&self) -> Option<Vec<u8>> {
        let mut w = self.written.locked();
        if w.out.is_empty() && (self.ended.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst)) {
            return None;
        }
        Some(std::mem::take(&mut w.out))
    }

    /// Every byte the server has written on it.
    pub fn bytes_written(&self) -> u64 {
        self.written.locked().bytes
    }

    /// Whether the server has ended it.
    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn control(&self, kind: u64, body: Out) {
        let mut o = Out::with_capacity(16 + body.size());
        o.frame(wire::control(kind), &body);
        self.write(o.array());
    }

    fn write(&self, frame: &[u8]) {
        let mut w = self.written.locked();
        if self.closing.load(Ordering::SeqCst) {
            return;
        }
        w.out.extend_from_slice(frame);
        w.bytes += frame.len() as u64;
    }
}

impl Opener for MemoryLink {
    fn reopened(&self, channel: i32) {
        self.closed_by_server.locked().remove(&channel);
    }

    fn has(&self, channel: i32) -> bool {
        self.channels.locked().contains_key(&channel)
    }

    fn channels(&self) -> usize {
        self.channels.locked().len()
    }

    fn opens_in_flight(&self) -> i32 {
        self.opens_in_flight.load(Ordering::SeqCst)
    }

    fn signing_out(&self) -> bool {
        false
    }

    fn session_token(&self) -> Option<String> {
        self.session_token.locked().clone()
    }

    fn session_hash(&self) -> Option<Vec<u8>> {
        self.session_hash.locked().clone()
    }

    fn user(&self) -> i64 {
        self.user.load(Ordering::SeqCst)
    }

    fn carrier(&self) -> Arc<dyn Carrier> {
        self.me.upgrade().expect("a link in use is held")
    }
}

impl Carrier for MemoryLink {
    fn open_sent(&self) {
        self.opens_in_flight.fetch_add(1, Ordering::SeqCst);
    }

    fn open_answered(&self) {
        self.opens_in_flight.fetch_sub(1, Ordering::SeqCst);
    }

    fn put(&self, id: i32, c: &Arc<BotChannel>) {
        self.channels.locked().insert(id, c.clone());
    }

    fn forget(&self, id: i32, c: &Arc<BotChannel>) {
        let mut channels = self.channels.locked();
        if channels.get(&id).is_some_and(|x| Arc::ptr_eq(x, c)) {
            channels.remove(&id);
        }
    }

    fn close_channel(&self, id: i32, c: &Arc<BotChannel>, reason: u8) {
        if !self.channels.locked().get(&id).is_some_and(|x| Arc::ptr_eq(x, c)) {
            return;
        }
        self.closed_by_server.locked().insert(id);
        let removed = {
            let mut channels = self.channels.locked();
            let names = channels.get(&id).is_some_and(|x| Arc::ptr_eq(x, c));
            if names {
                channels.remove(&id);
            }
            names
        };
        if removed {
            self.control(wire::CLOSED, Out::with_capacity(8).uv(id as u64).u8(reason));
        }
    }

    fn held(&self, _w: &Arc<World>, id: i32) {
        self.control(wire::HELD, Out::with_capacity(8).uv(id as u64));
    }

    fn opened(&self, _w: Option<&Arc<World>>, id: i32, status: u8, code: i32, retry_after_ms: i32) {
        self.control(
            wire::OPENED,
            Out::with_capacity(16).uv(id as u64).u8(status).u8(code as u8).uv(retry_after_ms as u64),
        );
    }

    fn data(&self, _c: &Arc<BotChannel>, id: i32, b: &[u8]) {
        let mut o = Out::with_capacity(b.len() + 16);
        o.data(id, b);
        self.write(o.array());
    }

    fn label(&self) -> String {
        self.label.clone()
    }

    fn host(&self) -> String {
        "127.0.0.1".to_string()
    }

    fn tls(&self) -> bool {
        false
    }

    fn client(&self) -> String {
        self.client.locked().clone()
    }
}
