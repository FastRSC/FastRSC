//! A player's outbound bytes for the tick: frames written in place, one after another, handed to the connection's
//! writer at once. Writes follow upstream's `PacketBuilder`. Game thread.
//!
//! A frame is [begun](Outbox::begin) with its opcode, its payload written, then [ended](Outbox::end) in its family's
//! framing, or [cancelled](Outbox::cancel), which leaves nothing of it.
//!
//! - A custom client's frame is a u16 length that counts itself and the opcode (payload + 3,
//!   RSCProtocolEncoderMain.java:37-46), the opcode, the payload.
//! - An ISAAC family's ([`Outbox::authentic`]) is the authentic framing (RSCProtocolEncoderMain.java:47-100): the
//!   length with the opcode, in one byte below 160, else two (`length / 256 + 160`, the low byte); below 160 the
//!   payload's last byte goes between the length and the opcode. The opcode is ISAAC-encoded as the frame is handed
//!   over ([`Outbox::take`]), as upstream's encoder runs as a packet is written: frames dropped before that
//!   ([`Outbox::discard`]) spend no value.
//! - 115 to 177's ([`Outbox::plain`]) is that framing with the opcode as it is (:101-140); 38 and 69's a u16 length
//!   of the opcode and the payload, the opcode, the payload (:141-151).

use super::client_profile::Family;
use super::codecs::{self, Framing};
use super::generator::Generator;
use super::outbound::{Built, Outbound, ServerMessage};
use crate::fault::Fault;
use fastrsc_prelogin::isaac::Isaac;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// With `want_pcap_logging`, the session's recording, which every frame ended is put in.
pub trait Recorder {
    fn sent(&mut self, opcode: i32, payload: &[u8]);

    /// A packet of the client's as the decoder hands it on (RSCProtocolDecoder.java:344-352).
    fn received(&mut self, _opcode: i32, _payload: &[u8]) {}
}

/// [`Outbox::tap`]'s side: handed the bytes before they are encoded and sent.
pub trait Tap {
    fn sent(&mut self, bytes: &[u8]);

    /// Whether it is the tap `key` names (`out.tap == this`, OwnTaps.java:126-133); none is, but where a tap says so.
    fn is(&self, _key: usize) -> bool {
        false
    }
}

/// A payload still being made on another thread, as [`Outbox::send_later`] takes it: upstream's
/// `CompletableFuture<byte[]>`.
pub trait Pending {
    fn is_done(&self) -> bool;

    /// The payload, waited for.
    fn join(self: Box<Self>) -> Vec<u8>;
}

/// One payload still being made, sent to several outboxes: a character's sessions each send it
/// ([`crate::model::player::player::Player::send_later`]), and a session attaching while its player sleeps is sent the
/// sleep word's picture again. Each handle waits for it; the first to wait takes it, the rest its bytes.
/// A deliberate deviation (design §2, D-attach).
pub struct SharedPending {
    payload: std::cell::RefCell<Option<Box<dyn Pending>>>,
    bytes: std::cell::RefCell<Option<std::rc::Rc<Vec<u8>>>>,
}

impl SharedPending {
    pub fn new(payload: Box<dyn Pending>) -> std::rc::Rc<SharedPending> {
        std::rc::Rc::new(SharedPending { payload: std::cell::RefCell::new(Some(payload)), bytes: Default::default() })
    }

    fn bytes(&self) -> std::rc::Rc<Vec<u8>> {
        if let Some(b) = self.bytes.borrow().as_ref() {
            return b.clone();
        }
        let b = std::rc::Rc::new(self.payload.borrow_mut().take().expect("a payload not yet taken").join());
        *self.bytes.borrow_mut() = Some(b.clone());
        b
    }
}

impl Pending for std::rc::Rc<SharedPending> {
    fn is_done(&self) -> bool {
        self.bytes.borrow().is_some() || self.payload.borrow().as_ref().is_some_and(|p| p.is_done())
    }

    fn join(self: Box<Self>) -> Vec<u8> {
        self.bytes().as_ref().clone()
    }
}

/// A frame [`Outbox::send_later`] put off: where it goes, before the byte then at `at`.
struct Later {
    at: usize,
    opcode: i32,
    payload: Box<dyn Pending>,
}

/// Where an outbox stood, between frames: [`Outbox::roll_back`] drops what was written after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    len: usize,
    later: usize,
    opcodes: usize,
    view_updates: i32,
}

/// A buffer lent out and sent, to write into after the next [`Outbox::lend`].
type Spare = Arc<Mutex<Option<Vec<u8>>>>;

pub struct Outbox {
    buf: Vec<u8>,
    frame_start: Option<usize>,
    frame_opcode: i32,
    /// The bits written since [`Outbox::start_bits`] and not yet a whole byte: the last `pending_bits` of these,
    /// oldest highest. Between `start_bits` and [`Outbox::finish_bits`] only bits are written, as every caller does.
    bits: u64,
    pending_bits: u32,
    view_updates: i32,
    generator: Rc<dyn Generator>,
    framing: Framing,
    /// An ISAAC family's outbound cipher; none for any other.
    cipher: Option<Isaac>,
    /// An ISAAC family's frames since the last take: where each opcode byte is, to encode at the take.
    opcode_at: Vec<usize>,
    lent: usize,
    spare: Spare,
    later: Vec<Later>,
    /// The largest length [`Outbox::lend`] handed out lately, decaying by a 64th at each: a buffer more than eight
    /// times it is let go, so what a crowd seen for a few ticks grew goes back.
    recent: usize,
    /// The tutorial and black hole flags as the client was last told them (Player.sendOnTutorial, sendOnBlackHole),
    /// which it holds until told again: a map link's seed carries them (fastrsc.server.player.ClientState).
    /// A deliberate deviation (design §2, D-map-link).
    pub told_on_tutorial: bool,
    pub told_on_black_hole: bool,
    /// With `want_pcap_logging`, the session's recording, which every frame ended is put in; else none.
    pub recorder: Option<Box<dyn Recorder>>,
    /// Where a copy of the bytes each [`Outbox::take`] and [`Outbox::lend`] hand over goes, an ISAAC family's opcodes
    /// still in the clear: a map link's owner tap (docs/2026-11-24-world-map.md §7.5); none for none. It reads the
    /// bytes and changes none. A deliberate deviation (design §2, D-map-link).
    pub tap: Option<Box<dyn Tap>>,
    /// `Player.staffAnswer`: while a staff command's task runs, the text it answers its staff member with
    /// ([`crate::staff::staff_audit`]); else none.
    pub staff_answer: Option<Rc<std::cell::RefCell<String>>>,
    /// The longest frame, opcode and payload, the client's read buffer holds (`ClientProfile.max_packet_length`); no
    /// bound until [`Outbox::bound`]. A frame past it is never sent, a deliberate deviation (design §2, U258).
    limit: i32,
    /// The frames past [`Outbox::limit`] that nothing could fit, each a programming bug, for the world to stop on.
    oversized: Vec<String>,
    /// Within [`Outbox::fit`]'s tries: a frame past the limit is dropped and noted in `overflowed`.
    fitting: bool,
    overflowed: bool,
}

impl Default for Outbox {
    fn default() -> Outbox {
        Outbox::new()
    }
}

/// The payloads [`Outbox::send_message`] wrote, by [`Generator::message_writer`] and message. Game thread.
#[derive(Default)]
pub struct Kept {
    entries: Vec<(Family, ServerMessage, Rc<[u8]>)>,
}

impl Kept {
    pub fn new() -> Kept {
        Kept::default()
    }

    fn payload(&self, g: Family, m: &ServerMessage) -> Option<Rc<[u8]>> {
        self.entries.iter().find(|(eg, em, _)| *eg == g && em == m).map(|(_, _, p)| p.clone())
    }

    fn keep(&mut self, g: Family, m: &ServerMessage, payload: &[u8]) {
        self.entries.push((g, m.clone(), Rc::from(payload)));
    }

    /// Payloads kept, for the tests.
    pub fn size(&self) -> usize {
        self.entries.len()
    }
}

/// The outbox with a frame begun ([`Outbox::begun`]).
pub struct Begun<'a>(&'a mut Outbox);

impl std::ops::Deref for Begun<'_> {
    type Target = Outbox;

    fn deref(&self) -> &Outbox {
        self.0
    }
}

impl std::ops::DerefMut for Begun<'_> {
    fn deref_mut(&mut self) -> &mut Outbox {
        self.0
    }
}

impl Drop for Begun<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.drop_frame();
        }
    }
}

impl Outbox {
    pub fn new() -> Outbox {
        Outbox {
            buf: Vec::with_capacity(512),
            frame_start: None,
            frame_opcode: 0,
            bits: 0,
            pending_bits: 0,
            view_updates: 0,
            generator: Rc::new(super::custom::Generator),
            framing: Framing::Custom,
            cipher: None,
            opcode_at: Vec::new(),
            lent: 0,
            spare: Arc::new(Mutex::new(None)),
            later: Vec::new(),
            recent: 0,
            told_on_tutorial: false,
            told_on_black_hole: false,
            recorder: None,
            tap: None,
            staff_answer: None,
            limit: i32::MAX,
            oversized: Vec::new(),
            fitting: false,
            overflowed: false,
        }
    }

    /// From now on no frame passes `limit`, the client's read buffer: a list the client reads entry by entry is split
    /// ([`Outbox::entry`]), a message sent cut ([`Outbound::cut`]), and a frame still past it, which only a
    /// programming bug writes, is dropped unsent and kept for [`Outbox::take_oversized`].
    /// A deliberate deviation (design §2, U258).
    pub fn bound(&mut self, limit: i32) {
        self.limit = limit;
    }

    /// The client's read buffer, as [`Outbox::bound`] set it.
    pub fn limit(&self) -> i32 {
        self.limit
    }

    /// The first frame past the client's buffer since the last call that nothing could fit, a programming bug.
    pub fn take_oversized(&mut self) -> Option<String> {
        if self.oversized.is_empty() {
            return None;
        }
        let first = self.oversized.remove(0);
        self.oversized.clear();
        Some(first)
    }

    /// From now on frames are an ISAAC family's (183 and up: 196 to 203, 235), their opcodes encoded with `out`
    /// (RSCProtocolEncoderMain.java:47-100), and `family`'s generator writes them.
    pub fn authentic(&mut self, out: Isaac, family: Family) {
        assert!(codecs::framing(family) == Framing::Isaac, "{} does not frame with ISAAC", family.name());
        self.cipher = Some(out);
        self.framing = Framing::Isaac;
        // No ISAAC family's generator reads the world.
        self.generator = codecs::generator(family, None);
    }

    /// From now on frames are a family's without ISAAC (RSCProtocolEncoderMain.java:101-151): the authentic framing
    /// with the opcode in the clear from 93 to 182, or a u16 length counting the opcode and the payload from 14 to
    /// 92; and `generator` writes them.
    pub fn plain(&mut self, framing: Framing, generator: Rc<dyn Generator>) {
        self.framing = framing;
        self.generator = generator;
    }

    /// What the bot of a hosted seat's outbox cares about; everything for a client's.
    pub fn hosted_interests(&self) -> i32 {
        self.generator.hosted_interests()
    }

    /// `Player.send`'s keeping of a staff command's answer (Player.java's `staffAnswer`).
    fn answered(&self, p: &Outbound) {
        if let Some(answer) = &self.staff_answer {
            crate::staff::staff_audit::answered(&mut answer.borrow_mut(), p);
        }
    }

    /// `p` as the client's generator writes it; nothing where it sends nothing.
    pub fn send(&mut self, p: &Outbound) -> Result<(), Fault> {
        self.answered(p);
        self.send_within(p)
    }

    /// [`Outbox::send`] without the staff answer: `p` whole, or as [`Outbox::fit`] fits it.
    fn send_within(&mut self, p: &Outbound) -> Result<(), Fault> {
        let g = self.generator.clone();
        if self.limit == i32::MAX || self.frame_start.is_some() {
            return g.send(p, self);
        }
        self.fit(p)
    }

    /// `p`'s frames, each within the client's buffer: `p` whole when it fits, else cut to the most of its text or
    /// list that does ([`Outbound::cut`]), a deliberate deviation (design §2, U258). One that cannot be cut to fit
    /// is a programming bug.
    fn fit(&mut self, p: &Outbound) -> Result<(), Fault> {
        if self.try_fit(p)? {
            return Ok(());
        }
        let mut lo: i64 = 0;
        let mut hi: i64 = p.extent() as i64 - 1;
        let mut best = None;
        while lo <= hi {
            let mid = (lo + hi) / 2;
            let Some(cut) = p.cut(mid as usize) else { break };
            let m = self.mark()?;
            if self.try_fit(&cut)? {
                self.roll_back(m)?;
                best = Some(cut);
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        let Some(best) = best else {
            self.oversized.push(format!("a {} past the client's {} bytes, which no cut fits", p.name(), self.limit));
            return Ok(());
        };
        let g = self.generator.clone();
        g.send(&best, self)
    }

    /// `p` written when every frame of it fits the client's buffer; whether it did, nothing of it left when not.
    fn try_fit(&mut self, p: &Outbound) -> Result<bool, Fault> {
        let m = self.mark()?;
        self.fitting = true;
        self.overflowed = false;
        let g = self.generator.clone();
        let sent = g.send(p, self);
        self.fitting = false;
        sent?;
        if self.overflowed {
            self.roll_back(m)?;
            return Ok(false);
        }
        Ok(true)
    }

    /// [`Outbox::send`] of `p`, an [`Outbound::ServerMessage`], a message every generator sends as its one frame,
    /// whose payload a generator writes from the message alone: the payload this client's generator wrote for an
    /// equal message into another outbox is copied from `kept`, and one written here is kept there.
    pub fn send_message(&mut self, p: &Outbound, kept: &mut Kept) -> Result<(), Fault> {
        let Outbound::ServerMessage(message) = p else {
            panic!("a kept payload is a server message's, not a {}'s", p.name());
        };
        self.answered(p);
        let g = self.generator.clone();
        let opcode = g.opcode(p);
        if opcode < 0 || g.hosted() {
            return g.send(p, self);
        }
        let writer = g.message_writer();
        let payload = kept.payload(writer, message);
        let mut o = self.begun(opcode);
        if let Some(payload) = payload {
            o.write(&payload);
            drop(o);
            return self.end_within(p);
        }
        let from = o.buf.len();
        if !g.write(p, &mut o)? {
            o.cancel();
            return Ok(());
        }
        if o.frame_length() > o.limit {
            drop(o);
            return self.end_within(p);
        }
        kept.keep(writer, message, &o.buf[from..]);
        o.end();
        Ok(())
    }

    /// Ends `p`'s frame, or sends it cut when it is past the client's buffer (design §2, U258).
    fn end_within(&mut self, p: &Outbound) -> Result<(), Fault> {
        if self.frame_length() > self.limit {
            self.cancel();
            return self.fit(p);
        }
        self.end();
        Ok(())
    }

    /// A [`Built`] of `opcode` whose payload is still being made on another thread: its frame goes here, after the
    /// frames written so far and before those written next, once [`Outbox::take`] or [`Outbox::lend`], which wait
    /// for it, hand the tick's bytes over. Only a custom client's frame, unrecorded and between frames, waits so;
    /// any other is written now, its payload awaited here.
    pub fn send_later(&mut self, opcode: i32, payload: Box<dyn Pending>) -> Result<(), Fault> {
        if payload.is_done()
            || self.generator.hosted()
            || self.generator.message_writer() != Family::Custom
            || self.framing != Framing::Custom
            || self.cipher.is_some()
            || self.recorder.is_some()
            || self.frame_start.is_some()
        {
            return self.send(&Outbound::Built(Built { opcode, payload: payload.join() }));
        }
        if opcode == 79 {
            self.view_updates += 1;
        }
        self.later.push(Later { at: self.buf.len(), opcode, payload });
        Ok(())
    }

    /// The frames put off, each where it goes, in the custom framing [`Outbox::end`] writes: a u16 of payload + 3,
    /// the opcode.
    fn splice(&mut self) {
        if self.later.is_empty() {
            return;
        }
        let later = std::mem::take(&mut self.later);
        let mut out: Vec<u8> = Vec::with_capacity(self.buf.capacity());
        let mut from = 0;
        for l in later {
            let payload = l.payload.join();
            out.extend_from_slice(&self.buf[from..l.at]);
            from = l.at;
            if payload.len() as i64 + 1 > i64::from(self.limit) {
                self.oversized.push(format!(
                    "a frame of opcode {} and {} bytes, past the client's {}",
                    l.opcode,
                    payload.len() + 1,
                    self.limit
                ));
                continue;
            }
            let size = payload.len() + 3;
            out.push((size >> 8) as u8);
            out.push(size as u8);
            out.push(l.opcode as u8);
            out.extend_from_slice(&payload);
        }
        out.extend_from_slice(&self.buf[from..]);
        self.buf = out;
    }

    /// [`Outbox::begin`], the frame dropped with what was written into it where a panic unwinds before it ends.
    pub fn begun(&mut self, opcode: i32) -> Begun<'_> {
        self.begin(opcode);
        Begun(self)
    }

    /// Starts a frame of `opcode`; its payload follows.
    pub fn begin(&mut self, opcode: i32) {
        self.frame_start = Some(self.buf.len());
        self.frame_opcode = opcode;
        self.buf.extend_from_slice(&[0, 0, opcode as u8]);
    }

    /// Ends the frame begun, in the client's framing. A frame past the client's buffer is dropped, never sent: within
    /// [`Outbox::fit`]'s tries it is noted, and anywhere else it is a programming bug.
    /// A deliberate deviation (design §2, U258).
    pub fn end(&mut self) {
        if self.frame_length() > self.limit {
            let length = self.frame_length();
            let opcode = self.frame_opcode;
            self.cancel();
            self.pending_bits = 0;
            if self.fitting {
                self.overflowed = true;
                return;
            }
            self.oversized
                .push(format!("a frame of opcode {opcode} and {length} bytes, past the client's {}", self.limit));
            return;
        }
        if self.frame_opcode == 79 {
            self.view_updates += 1;
        }
        let fs = self.frame_start.take().expect("a frame begun");
        if let Some(recorder) = &mut self.recorder {
            recorder.sent(self.frame_opcode, &self.buf[fs + 3..]);
        }
        let len = self.buf.len();
        if self.framing == Framing::Custom || self.framing == Framing::U16 {
            // Custom: the frame's own size; u16: the opcode and the payload. Either truncated to 16 bits.
            let size = if self.framing == Framing::Custom { len - fs } else { len - fs - 2 };
            self.buf[fs] = (size >> 8) as u8;
            self.buf[fs + 1] = size as u8;
            return;
        }
        let packet_length = len - fs - 3 + 1;
        // Assigned in each branch, as the Java assigns it.
        #[allow(clippy::needless_late_init)]
        let at;
        if packet_length >= 160 {
            self.buf[fs] = (packet_length / 256 + 160) as u8;
            self.buf[fs + 1] = packet_length as u8;
            at = fs + 2;
        } else if packet_length == 1 {
            self.buf[fs] = 1;
            self.buf[fs + 1] = self.buf[fs + 2];
            self.buf.truncate(fs + 2);
            at = fs + 1;
        } else {
            self.buf[fs] = packet_length as u8;
            self.buf[fs + 1] = self.buf[len - 1];
            self.buf.truncate(len - 1);
            at = fs + 2;
        }
        if self.cipher.is_none() {
            return;
        }
        self.opcode_at.push(at);
    }

    /// After an entry of a frame its client reads entry by entry, each applied on its own and nothing before the
    /// first, the entry written from `from` on: one that takes the frame past `limit`, the client's buffer, goes first
    /// in another frame of the same opcode, the one before it ended. A deliberate deviation (design §2, U258).
    pub fn entry(&mut self, from: usize, limit: i32) {
        let fs = self.frame_start.expect("a frame begun");
        if self.frame_length() <= limit || from <= fs + 3 {
            return;
        }
        let opcode = self.frame_opcode;
        let e = self.buf.split_off(from);
        self.end();
        self.begin(opcode);
        self.buf.extend_from_slice(&e);
    }

    /// Drops the frame begun and everything written into it.
    pub fn cancel(&mut self) {
        let fs = self.frame_start.take().expect("a frame begun");
        self.buf.truncate(fs);
    }

    /// Drops the frame begun, if one is: what a failed writer left.
    pub fn drop_frame(&mut self) {
        if self.frame_start.is_some() {
            self.cancel();
        }
        self.pending_bits = 0;
    }

    /// Where the next byte goes.
    pub fn position(&self) -> usize {
        self.buf.len()
    }

    /// The frame begun so far as its client reads it: the opcode and the payload.
    pub fn frame_length(&self) -> i32 {
        (self.buf.len() - self.frame_start.expect("a frame begun") - 2) as i32
    }

    /// Drops what the frame begun holds from `position` on, a byte boundary within its payload.
    pub fn truncate(&mut self, position: usize) {
        let fs = self.frame_start.expect("a frame begun");
        assert!(
            position >= fs + 3 && position <= self.buf.len(),
            "truncating to {position} in a frame from {fs} to {}",
            self.buf.len()
        );
        self.buf.truncate(position);
    }

    /// Writes a short at `at`, within the frame begun, over what is there.
    pub fn put_short(&mut self, at: usize, v: i32) {
        self.buf[at] = (v >> 8) as u8;
        self.buf[at + 1] = v as u8;
    }

    /// The `n` bytes written from `from` on.
    pub fn copy(&self, from: usize, n: usize) -> Vec<u8> {
        self.buf[from..from + n].to_vec()
    }

    /// What is written from `from` on.
    pub fn written(&self, from: usize) -> &[u8] {
        &self.buf[from..]
    }

    /// Raw bytes outside any frame: the login answer, a prebuilt frame.
    pub fn raw(&mut self, b: &[u8]) {
        self.write(b);
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty() && self.later.is_empty()
    }

    /// Whether a frame of wire opcode 79 was written since the last take, which ends a lockstep bundle: the
    /// reference counts the packets of id 79, whatever the family sends as 79 (reference Player.java:2591-2612), the
    /// NPC update for custom, 203 and 235, the world info for 196, the equipment stats for 198, a wrong sleep word
    /// for 199, and no packet at all for 201 and 202.
    pub fn sent_view_update(&self) -> bool {
        self.view_updates > 0
    }

    /// Empty again, whatever was written and not taken; the buffer is kept.
    pub fn reset(&mut self) -> &mut Outbox {
        self.later.clear();
        self.buf.clear();
        self.frame_start = None;
        self.pending_bits = 0;
        self.view_updates = 0;
        self.opcode_at.clear();
        self
    }

    /// What [`Outbox::take`] and [`Outbox::lend`] do first: the frames put off spliced in, the tap handed the bytes,
    /// an ISAAC family's opcodes encoded in order.
    fn hand_over(&mut self) {
        self.splice();
        if let Some(tap) = &mut self.tap {
            tap.sent(&self.buf);
        }
        if let Some(cipher) = &mut self.cipher {
            for at in self.opcode_at.drain(..) {
                self.buf[at] = cipher.encode(i32::from(self.buf[at])) as u8;
            }
        }
        self.opcode_at.clear();
    }

    /// Everything written since the last take, an ISAAC family's opcodes encoded in order, and empty again.
    pub fn take(&mut self) -> Vec<u8> {
        self.hand_over();
        let out = self.buf.clone();
        self.buf.clear();
        self.view_updates = 0;
        out
    }

    /// [`Outbox::take`] without the copy: the buffer itself, the tick's bytes, and the outbox writes into another
    /// from now on, the one [`Outbox::give_back`] last had back, or a new one.
    pub fn lend(&mut self) -> Vec<u8> {
        self.hand_over();
        let len = self.buf.len();
        self.lent = len;
        self.recent = len.max(self.recent - (self.recent >> 6));
        let fits = (self.recent * 2).max(512);
        let held = self.buf.capacity();
        let next = match self.spare.lock().expect("the spare buffer's lock").take() {
            Some(mut next) if next.capacity() <= fits * 4 => {
                next.clear();
                next
            }
            _ => Vec::with_capacity(if held > fits * 4 { fits } else { held }),
        };
        self.view_updates = 0;
        std::mem::replace(&mut self.buf, next)
    }

    /// How many bytes [`Outbox::lend`] last handed out.
    pub fn lent(&self) -> usize {
        self.lent
    }

    /// Where a buffer [`Outbox::lend`] handed out goes once it is sent and no longer read; any thread.
    pub fn give_back(&self) -> impl Fn(Vec<u8>) + Send + Sync + 'static {
        let spare = self.spare.clone();
        move |b| {
            let mut slot = spare.lock().expect("the spare buffer's lock");
            if slot.is_none() {
                *slot = Some(b);
            }
        }
    }

    /// Where it stands now, between frames.
    pub fn mark(&self) -> Result<Mark, Fault> {
        if self.frame_start.is_some() {
            return Err(Fault::illegal_state("a mark within a frame"));
        }
        Ok(Mark {
            len: self.buf.len(),
            later: self.later.len(),
            opcodes: self.opcode_at.len(),
            view_updates: self.view_updates,
        })
    }

    /// Back to `m`: what was written since is dropped, unsent.
    pub fn roll_back(&mut self, m: Mark) -> Result<(), Fault> {
        if self.frame_start.is_some() || self.buf.len() < m.len || self.later.len() < m.later {
            return Err(Fault::illegal_state("a roll back within a frame or past a take"));
        }
        self.buf.truncate(m.len);
        self.later.truncate(m.later);
        self.opcode_at.truncate(m.opcodes);
        self.view_updates = m.view_updates;
        Ok(())
    }

    /// Drops everything written since the last take, as upstream drops packets a closing channel never writes.
    pub fn discard(&mut self) {
        self.later.clear();
        self.opcode_at.clear();
        self.buf.clear();
        self.view_updates = 0;
    }

    pub fn write_byte(&mut self, v: i32) -> &mut Outbox {
        self.buf.push(v as u8);
        self
    }

    pub fn write_short(&mut self, v: i32) -> &mut Outbox {
        self.buf.extend_from_slice(&(v as u16).to_be_bytes());
        self
    }

    pub fn write_int(&mut self, v: i32) -> &mut Outbox {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn write_long(&mut self, v: i64) -> &mut Outbox {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn write(&mut self, b: &[u8]) -> &mut Outbox {
        self.buf.extend_from_slice(b);
        self
    }

    /// The `n` bytes `src` holds from `from` on.
    pub fn write_from(&mut self, src: &Outbox, from: usize, n: usize) -> &mut Outbox {
        self.write(&src.buf[from..from + n])
    }

    /// `PacketBuilder.writeString`: the bytes, then a newline (PacketBuilder.java:166-170).
    pub fn write_string(&mut self, s: &str) -> &mut Outbox {
        self.write(s.as_bytes());
        self.write_byte(10)
    }

    /// `PacketBuilder.writeZeroQuotedString`: a zero, the bytes, a zero (PacketBuilder.java:309-313).
    pub fn write_zero_quoted(&mut self, s: &str) -> &mut Outbox {
        self.write_byte(0);
        self.write(s.as_bytes());
        self.write_byte(0)
    }

    /// `PacketBuilder.writeUnsignedShortInt`: a short when it fits, else an int with the top bit set
    /// (PacketBuilder.java:96-103).
    pub fn write_unsigned_short_int(&mut self, value: i32) -> &mut Outbox {
        let value = value & i32::MAX;
        if value <= i32::from(i16::MAX) {
            return self.write_short(value);
        }
        self.write_int(i32::MIN.wrapping_add(value))
    }

    /// `PacketBuilder.writeUnsignedByteInt`: a byte below 128, else an int with the top bit set
    /// (PacketBuilder.java:111-118).
    pub fn write_unsigned_byte_int(&mut self, value: i32) -> &mut Outbox {
        let value = value & i32::MAX;
        if value < 128 {
            return self.write_byte(value);
        }
        self.write_int(i32::MIN.wrapping_add(value))
    }

    /// `PacketBuilder.startBitAccess` (PacketBuilder.java:186-189): bits from the next byte on.
    pub fn start_bits(&mut self) -> &mut Outbox {
        self.pending_bits = 0;
        self
    }

    /// `PacketBuilder.writeBits` (PacketBuilder.java:208-241): the value's low `num_bits` bits, most significant
    /// first, each byte written once it is whole. Upstream ORs them into bytes past the writer index, which are
    /// zero, so the bytes are the bits in order.
    pub fn write_bits(&mut self, value: i32, num_bits: u32) -> &mut Outbox {
        assert!((1..=32).contains(&num_bits), "invalid number of bits {num_bits}");
        self.bits = self.bits << num_bits | (value as i64 as u64) & (u64::MAX >> (64 - num_bits));
        let mut n = self.pending_bits + num_bits;
        while n >= 8 {
            n -= 8;
            self.buf.push((self.bits >> n) as u8);
        }
        self.pending_bits = n;
        self
    }

    /// `PacketBuilder.finishBitAccess` (PacketBuilder.java:196-199): the last byte's bits, zeros after them.
    pub fn finish_bits(&mut self) -> &mut Outbox {
        if self.pending_bits > 0 {
            self.buf.push((self.bits << (8 - self.pending_bits)) as u8);
            self.pending_bits = 0;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic that unwinds out of a frame's writing drops the frame and what was written into it, so the bytes
    /// after it frame as they would have without it; a frame ended stays.
    #[test]
    fn a_frame_a_panic_leaves_unended_is_dropped() {
        let mut o = Outbox::new();
        let mut ended = o.begun(5);
        ended.write(&[1, 2]);
        ended.end();
        drop(ended);
        let before = o.position();
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut o = o.begun(9);
            o.write(&[3, 4, 5]);
            panic!("a bug in a writer");
        }));
        assert!(unwound.is_err());
        assert_eq!(o.position(), before, "the frame begun is dropped");
        assert!(o.mark().is_ok(), "no frame is left begun");
    }
}
