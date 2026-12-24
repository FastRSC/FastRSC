//! `fastrsc.server.net.EngineLink`: one hosted engine's link (docs/hosted-engine.md §2): its byte stream read into
//! frames ([`super::engine_frames`]), its commands handed to the worlds it is served, and each world's frame written as
//! its tick ends. Whatever carries the stream feeds it ([`EngineLink::feed`]) on one thread, and takes what it writes
//! through its [`Peer`]. A frame that breaks the protocol closes the link, after an ERROR.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::bot_notes;
use super::bot_watch;
use super::engine_frames::{self as ef, In, Malformed, Out, Reader};
use super::engine_links::{self, EngineLinks, Status, Wanted};
use super::engine_world::EngineWorld;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The far end: where the link's frames go, written whole and in order, never blocking.
pub trait Peer: Send + Sync {
    fn write(&self, frame: Vec<u8>);

    /// Closes the far end once what was written has gone.
    fn close(&self);
}

/// The programs a link was sent for a world, as Java's `HashSet<String>` holds them: its iteration, which orders a
/// BOTS frame's FORGETs, is bucket by bucket under the most capacity the set reached, each bucket in the order added.
#[derive(Default)]
struct Programs {
    items: Vec<(String, u64)>,
    added: u64,
    capacity: usize,
}

fn java_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

impl Programs {
    fn bucket(&self, s: &str) -> usize {
        let h = java_hash(s);
        let spread = h ^ ((h as u32) >> 16) as i32;
        (spread as u32 as usize) & (self.capacity - 1)
    }

    /// Adds `p`: true where it was not there.
    fn add(&mut self, p: &str) -> bool {
        if self.items.iter().any(|(x, _)| x == p) {
            return false;
        }
        if self.capacity == 0 {
            self.capacity = 16;
        }
        self.items.push((p.to_string(), self.added));
        self.added += 1;
        if self.items.len() > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
        true
    }

    /// The programs in the set's iteration order.
    fn ordered(&self) -> Vec<String> {
        let mut v: Vec<&(String, u64)> = self.items.iter().collect();
        v.sort_by_key(|(s, seq)| (self.bucket(s), *seq));
        v.into_iter().map(|(s, _)| s.clone()).collect()
    }

    fn remove(&mut self, p: &str) {
        self.items.retain(|(x, _)| x != p);
    }
}

struct Inner {
    reader: Reader,
    served: HashMap<i32, Arc<EngineWorld>>,
    /// Each world's last join on the link, served or left: COMMANDS of an earlier join, or of one that left (LEFT),
    /// were on their way when it left and are let go.
    joins: HashMap<i32, i64>,
    /// The programs sent on the link, by world: each goes once (PROGRAM).
    programs: HashMap<i32, Programs>,
    welcomed: bool,
}

pub struct EngineLink {
    me: Weak<EngineLink>,
    hub: Weak<EngineLinks>,
    peer: Box<dyn Peer>,
    only: i32,
    ordinal: i32,
    inner: Mutex<Inner>,
    closing: AtomicBool,
    /// `Inner::welcomed`, read by [`EngineLink::open`] without the link's lock: an ask answered on the link's reader,
    /// which holds the lock, may be made again at once and look for an open link, as Java's monitor lets the thread
    /// that holds it in again.
    open: AtomicBool,
    written: AtomicU64,
}

impl std::fmt::Display for EngineLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "hosted engine link {}", self.ordinal)
    }
}

fn done(r: &In<'_>) -> Result<(), Malformed> {
    if r.left() != 0 {
        return Err(Malformed(format!("{} B past a body's fields", r.left())));
    }
    Ok(())
}

impl EngineLink {
    pub(super) fn new(hub: &Arc<EngineLinks>, peer: Box<dyn Peer>, only: i32, ordinal: i32) -> Arc<EngineLink> {
        Arc::new_cyclic(|me| EngineLink {
            me: me.clone(),
            hub: Arc::downgrade(hub),
            peer,
            only,
            ordinal,
            inner: Mutex::new(Inner {
                reader: Reader::new(),
                served: HashMap::new(),
                joins: HashMap::new(),
                programs: HashMap::new(),
                welcomed: false,
            }),
            closing: AtomicBool::new(false),
            open: AtomicBool::new(false),
            written: AtomicU64::new(0),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arc(&self) -> Arc<EngineLink> {
        self.me.upgrade().expect("a link in use is held")
    }

    pub fn ordinal(&self) -> i32 {
        self.ordinal
    }

    /// The bytes handed to the peer so far.
    pub fn bytes_written(&self) -> u64 {
        self.written.load(Ordering::SeqCst)
    }

    /// Whether the link was welcomed and is not closing: an ask of no seat may go to it.
    pub fn open(&self) -> bool {
        self.open.load(Ordering::SeqCst) && !self.closing()
    }

    /// Whether the server has closed the link.
    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// Bytes as they arrived.
    pub fn feed(&self, b: &[u8]) {
        let error = {
            let mut inner = self.lock();
            if self.closing() {
                return;
            }
            let mut frames = Vec::new();
            inner.reader.feed(b, &mut |f| frames.push(f));
            let mut error = None;
            for f in frames {
                if self.closing() {
                    break;
                }
                if let Err(e) = self.frame(&mut inner, f.kind, &f.body) {
                    error = Some(e);
                    break;
                }
            }
            if error.is_none() && inner.reader.broken() {
                error = Some(Malformed("a frame's length out of bounds".to_string()));
            }
            error
        };
        if let Some(e) = error {
            self.error(&e.0);
        }
    }

    fn frame(&self, inner: &mut Inner, kind: i32, body: &[u8]) -> Result<(), Malformed> {
        let mut r = In::new(body);
        match kind {
            ef::HELLO => self.hello(inner, &mut r),
            ef::COMMANDS => self.commands(inner, &mut r),
            ef::MEMORY_ANSWER => {
                if !inner.welcomed {
                    return Err(Malformed("MEMORY before HELLO".to_string()));
                }
                let a = ef::memory_answer(&mut r)?;
                if let Some(hub) = self.hub.upgrade() {
                    hub.answered(&self.arc(), a)?;
                }
                Ok(())
            }
            _ => Err(Malformed(format!("no frame of type {kind}"))),
        }
    }

    fn hello(&self, inner: &mut Inner, r: &mut In<'_>) -> Result<(), Malformed> {
        let protocol = r.u16()?;
        done(r)?;
        if inner.welcomed {
            return Err(Malformed("a second HELLO".to_string()));
        }
        if protocol != ef::PROTOCOL {
            return Err(Malformed(format!("protocol {protocol}, where this server speaks {}", ef::PROTOCOL)));
        }
        inner.welcomed = true;
        self.open.store(true, Ordering::SeqCst);
        let Some(hub) = self.hub.upgrade() else { return Ok(()) };
        let worlds = hub.serve(self.only);
        let mut o = Out::new();
        o.u16(ef::PROTOCOL).u16(worlds.len() as i32);
        for w in &worlds {
            inner.served.insert(w.number, w.clone());
            let join = inner.joins.entry(w.number).or_insert(0);
            *join += 1;
            o.u16(w.number).u32(i64::from(w.tick_ms)).u32(*join);
        }
        self.send(ef::frame(ef::WELCOME, o.as_slice()));
        let me = self.arc();
        for w in &worlds {
            w.serve(&me);
        }
        self.welcome(inner, &hub, &worlds);
        Ok(())
    }

    /// The bots wanted of each world in `served`, sent under the link's lock, then the hub's keeper started where this
    /// is the first link welcomed (`EngineLinks.welcomed`).
    fn welcome(&self, inner: &mut Inner, hub: &Arc<EngineLinks>, served: &[Arc<EngineWorld>]) {
        let (each, start) = hub.welcomed(served);
        for (w, bots) in each {
            let live: HashSet<String> = bots.iter().map(|b| b.program.clone()).collect();
            for f in self.bots(inner, w.number, &bots, &[], &live) {
                self.send(f);
            }
        }
        if let Some(start) = start {
            hub.started(start);
        }
    }

    /// World `w`, attached after the link's WELCOME, served from now on where the link may serve it: the engine is
    /// told (JOINED), then sent the world's bots wanted, as a WELCOME's worlds are. A link not welcomed yet takes it
    /// with its HELLO, and one serving it already is told nothing.
    pub(super) fn join(&self, w: &Arc<EngineWorld>) {
        let mut inner = self.lock();
        if !inner.welcomed
            || self.closing()
            || self.only >= 0 && w.number != self.only
            || inner.served.contains_key(&w.number)
        {
            return;
        }
        inner.served.insert(w.number, w.clone());
        let join = inner.joins.entry(w.number).or_insert(0);
        *join += 1;
        let join = *join;
        let mut o = Out::new();
        o.u16(w.number).u32(i64::from(w.tick_ms)).u32(join);
        self.send(ef::frame(ef::JOINED, o.as_slice()));
        w.serve(&self.arc());
        if let Some(hub) = self.hub.upgrade() {
            self.welcome(&mut inner, &hub, std::slice::from_ref(w));
        }
    }

    /// World `w` closed: the engine is told (LEFT), and the world's programs on the link are forgotten with it.
    pub(super) fn leave(&self, w: &Arc<EngineWorld>) {
        let mut inner = self.lock();
        match inner.served.get(&w.number) {
            Some(x) if Arc::ptr_eq(x, w) => {}
            _ => return,
        }
        inner.served.remove(&w.number);
        inner.programs.remove(&w.number);
        let mut o = Out::new();
        o.u16(w.number);
        self.send(ef::frame(ef::LEFT, o.as_slice()));
    }

    /// Whether the link serves world `number`.
    pub fn serves(&self, number: i32) -> bool {
        self.lock().served.contains_key(&number)
    }

    /// Tells the link world `w`'s join it serves wants `runs` run, each program the link has not had first, and
    /// `stops` stopped, then each program it had that none of `live` runs forgotten, in BOTS frames; nothing where it
    /// does not serve `w`. One lock for the making and the sending, so a LEFT or a JOINED comes before or after them
    /// all.
    pub(super) fn send_bots(&self, w: &Arc<EngineWorld>, runs: &[Wanted], stops: &[i64], live: &HashSet<String>) {
        let mut inner = self.lock();
        match inner.served.get(&w.number) {
            Some(x) if Arc::ptr_eq(x, w) => {}
            _ => return,
        }
        for f in self.bots(&mut inner, w.number, runs, stops, live) {
            self.send(f);
        }
    }

    /// The BOTS frames telling the link world `world` wants `runs` run, each program the link has not had first, and
    /// `stops` stopped, then each program it had that none of `live` runs forgotten; each frame's entries at most
    /// about [`ef::BOTS_FRAME`] bytes.
    fn bots(
        &self,
        inner: &mut Inner,
        world: i32,
        runs: &[Wanted],
        stops: &[i64],
        live: &HashSet<String>,
    ) -> Vec<Vec<u8>> {
        let had = inner.programs.entry(world).or_default();
        let mut out = Vec::new();
        let mut entries = Out::new();
        let mut n = 0;
        for &id in stops {
            entries.u8(ef::STOP).u64(id);
            n += 1;
        }
        for b in runs {
            let hash = ef::unhex(&b.program).expect("a program's SHA-256 in hex");
            if had.add(&b.program) {
                let ir = b.ir.as_bytes();
                if n > 0 && entries.size() + ir.len() > ef::BOTS_FRAME {
                    out.push(engine_links::bots(world, n, &entries));
                    entries = Out::new();
                    n = 0;
                }
                entries.u8(ef::PROGRAM).bytes(&hash).u32(ir.len() as i64).bytes(ir);
                n += 1;
            }
            entries.u8(ef::RUN).u64(b.id).str(&b.user).str(&b.character).str(&b.token).bytes(&hash);
            entries.u16(b.mine.len() as i32);
            for &h in &b.mine {
                entries.u64(h);
            }
            n += 1;
            if entries.size() > ef::BOTS_FRAME || n == 0xFFFF {
                out.push(engine_links::bots(world, n, &entries));
                entries = Out::new();
                n = 0;
            }
        }
        for p in had.ordered() {
            if !live.contains(&p) {
                let hash = ef::unhex(&p).expect("a program's SHA-256 in hex");
                entries.u8(ef::FORGET).bytes(&hash);
                n += 1;
                had.remove(&p);
                if n == 0xFFFF {
                    out.push(engine_links::bots(world, n, &entries));
                    entries = Out::new();
                    n = 0;
                }
            }
        }
        if n > 0 {
            out.push(engine_links::bots(world, n, &entries));
        }
        out
    }

    /// [`EngineLink::bots`] under the link's own lock, as Java's `bots` is called alone: for the tests.
    #[doc(hidden)]
    pub fn bots_now(&self, world: i32, runs: &[Wanted], stops: &[i64], live: &HashSet<String>) -> Vec<Vec<u8>> {
        let mut inner = self.lock();
        self.bots(&mut inner, world, runs, stops, live)
    }

    fn commands(&self, inner: &mut Inner, r: &mut In<'_>) -> Result<(), Malformed> {
        if !inner.welcomed {
            return Err(Malformed("COMMANDS before HELLO".to_string()));
        }
        let number = r.u16()?;
        let join = r.u32()?;
        let latest = inner.joins.get(&number).copied();
        match latest {
            Some(latest) if join >= 1 && join <= latest => {}
            _ => return Err(Malformed(format!("no join {join} of world {number} on this link"))),
        }
        let w = match inner.served.get(&number) {
            Some(w) if Some(join) == latest => w.clone(),
            _ => return Ok(()),
        };
        let me = self.arc();
        let count = r.u32()?;
        for _ in 0..count {
            let kind = r.u8()?;
            let seat = r.u32()? as i32;
            let n = r.u16()? as usize;
            let bytes = r.bytes(n)?;
            let mut body = In::new(&bytes);
            match kind {
                ef::OPEN => {
                    let username = body.str()?;
                    let token = body.str()?;
                    let address = body.str()?;
                    let interests = body.u16()?;
                    done(&body)?;
                    w.open(&me, seat, &username, &token, &address, interests)?;
                }
                ef::CLOSE => {
                    done(&body)?;
                    w.close_seat(&me, seat);
                }
                ef::DETACH => {
                    done(&body)?;
                    w.detach(&me, seat);
                }
                ef::COMMAND => {
                    let command = body.u8()?;
                    let rest = body.bytes(body.left())?;
                    w.command(&me, seat, command, rest);
                }
                ef::MEMORY => {
                    let store = body.u8()?;
                    let part = body.u8()?;
                    let last = body.u8()? != 0;
                    let rest = body.bytes(body.left())?;
                    w.memory(&me, seat, store, part, last, &rest)?;
                }
                ef::SNAPSHOT => {
                    done(&body)?;
                    w.snapshot(&me);
                }
                ef::CHECK_VIEWS => {
                    done(&body)?;
                    w.check_views(&me, seat);
                }
                ef::INTEREST => {
                    let interests = body.u16()?;
                    done(&body)?;
                    w.interests(&me, seat, interests);
                }
                ef::STATUS => {
                    let bot = body.u64()?;
                    let state = body.u8()?;
                    let end = body.u8()?;
                    let code = body.u8()?;
                    let why = body.str()?;
                    let n = body.u16()? as usize;
                    let last = body.bytes(n)?;
                    done(&body)?;
                    if !(ef::STATE_RUNNING..=ef::STATE_STOPPED).contains(&state) || end > ef::END_DETACHED {
                        return Err(Malformed(format!("a STATUS of state {state}, end {end}")));
                    }
                    let status = Status { world: w.number, id: bot, state, end, code, why, notes: None };
                    w.status(&me, seat, status, &last)?;
                }
                ef::CPU => {
                    let turn = body.u8()?;
                    let taken = body.u32()?;
                    let bucket = body.u32()?;
                    done(&body)?;
                    w.cpu(&me, seat, turn, taken, bucket);
                }
                ef::VARS => {
                    let json = body.str()?;
                    done(&body)?;
                    w.vars(&me, seat, json);
                }
                ef::HEARD => {
                    let n = body.u8()? as usize;
                    if !(1..=bot_watch::LINES_A_TICK).contains(&n) {
                        return Err(Malformed(format!("a HEARD of {n} lines")));
                    }
                    let mut lines = Vec::with_capacity(n);
                    for _ in 0..n {
                        let from = body.str()?;
                        lines.push(["public".to_string(), from, body.str()?]);
                    }
                    done(&body)?;
                    w.heard(&me, seat, lines);
                }
                ef::NOTES => {
                    let flags = body.u8()?;
                    let names = |kind, id| w.def_name(kind, id);
                    let status = if flags & ef::NOTES_STATUS != 0 {
                        let n = body.u16()? as usize;
                        Some(bot_notes::status(&body.bytes(n)?, &names)?)
                    } else {
                        None
                    };
                    let n = body.u8()?;
                    let mut log = Vec::with_capacity(n as usize);
                    for _ in 0..n {
                        let len = body.u16()? as usize;
                        log.push(bot_notes::entry(&body.bytes(len)?, &names)?);
                    }
                    done(&body)?;
                    w.notes(&me, seat, status, flags & ef::NOTES_WHOLE != 0, log);
                }
                _ => return Err(Malformed(format!("no entry of kind {kind}"))),
            }
        }
        done(r)
    }

    /// World `w`'s TICK `frame`, written where the link serves `w`: none of a world that left.
    pub(super) fn tick(&self, w: &Arc<EngineWorld>, frame: Vec<u8>) {
        let inner = self.lock();
        if inner.served.get(&w.number).is_some_and(|x| Arc::ptr_eq(x, w)) {
            self.send(frame);
        }
    }

    /// Writes `frame` to the peer, unless the link is closed.
    pub fn send(&self, frame: Vec<u8>) {
        if self.closing() {
            return;
        }
        self.written.fetch_add(frame.len() as u64, Ordering::SeqCst);
        self.peer.write(frame);
    }

    fn error(&self, why: &str) {
        if let Some(hub) = self.hub.upgrade() {
            hub.log(&format!("the hosted engine's link {} broke the protocol: {why}; closing it", self.ordinal));
        }
        let mut o = Out::new();
        o.str(why);
        self.send(ef::frame(ef::ERROR, o.as_slice()));
        self.close();
    }

    /// Closes the link: its seats stay as silent connections.
    pub fn close(&self) {
        if self.closing.swap(true, Ordering::SeqCst) {
            return;
        }
        self.peer.close();
        self.lost();
    }

    /// The far end is gone: its seats stay as silent connections, their players held to the activity time-out.
    pub fn lost(&self) {
        let worlds: Vec<Arc<EngineWorld>> = {
            let mut inner = self.lock();
            self.closing.store(true, Ordering::SeqCst);
            // A HashMap<Integer, ...>'s order: a world's number its own hash, so ascending.
            let mut served: Vec<_> = inner.served.drain().collect();
            served.sort_by_key(|(n, _)| *n);
            served.into_iter().map(|(_, w)| w).collect()
        };
        let me = self.arc();
        for w in worlds {
            w.lost(&me);
        }
        if let Some(hub) = self.hub.upgrade() {
            hub.forget(&me);
        }
    }
}
