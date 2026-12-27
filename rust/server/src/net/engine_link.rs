//! `fastrsc.server.net.EngineLink`: one hosted engine's link (docs/hosted-engine.md §2): what its engine says handed
//! to the worlds it is served, and each world's tick told as it ends. A byte stream feeds it the launcher link's wire
//! with the trusted extension ([`EngineLink::feed`], `fastrsc_engine_link::wire`), an engine in the server's process
//! its messages as values ([`EngineLink::take`]), each on one thread and handled the same way; it tells the engine
//! through its [`Peer`], which writes each message on the wire or hands it on. A message that breaks the protocol
//! closes the link, after an ERROR.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::bot_notes;
use super::bot_watch;
use super::engine_frames::{self as ef, FromServer, Malformed, ToServer, el};
use super::engine_links::{EngineLinks, Status, Wanted};
use super::engine_world::EngineWorld;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The far end: where the link's messages go, in order, never blocking: written as frames on a stream, or handed to an
/// engine in the process.
pub trait Peer: Send + Sync {
    fn send(&self, message: FromServer);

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
    wire: el::wire::ServerEnd,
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

impl EngineLink {
    pub(super) fn new(
        hub: &Arc<EngineLinks>,
        grant: el::wire::Trusted,
        peer: Box<dyn Peer>,
        only: i32,
        ordinal: i32,
    ) -> Arc<EngineLink> {
        Arc::new_cyclic(|me| EngineLink {
            me: me.clone(),
            hub: Arc::downgrade(hub),
            peer,
            only,
            ordinal,
            inner: Mutex::new(Inner {
                wire: el::wire::ServerEnd::new(grant),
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

    /// The wire's bytes as they arrived.
    pub fn feed(&self, b: &[u8]) {
        let error = {
            let mut inner = self.lock();
            if self.closing() {
                return;
            }
            let mut frames = Vec::new();
            let read = inner.wire.feed(b, &mut |kind, body| frames.push((kind, body)));
            let mut error = None;
            for (kind, body) in frames {
                if self.closing() {
                    break;
                }
                if let Err(e) = self.frame(&mut inner, i32::from(kind), &body) {
                    error = Some(e);
                    break;
                }
            }
            if error.is_none() {
                error = read.err();
            }
            error
        };
        if let Some(e) = error {
            self.error(&e.0);
        }
    }

    /// A message as its engine in the server's process said it, handled as its frame off a stream is
    /// ([`EngineLink::feed`]).
    pub fn take(&self, m: ToServer) {
        let error = {
            let mut inner = self.lock();
            if self.closing() {
                return;
            }
            self.message(&mut inner, m).err()
        };
        if let Some(e) = error {
            self.error(&e.0);
        }
    }

    /// A frame off the stream: COMMANDS' entries each handled as it is read, so those before one that breaks the
    /// protocol have acted, as they have in a message taken whole; any other frame read whole, then handled.
    fn frame(&self, inner: &mut Inner, kind: i32, body: &[u8]) -> Result<(), Malformed> {
        match kind {
            ef::COMMANDS => {
                if !inner.welcomed {
                    return Err(Malformed("COMMANDS before HELLO".to_string()));
                }
                let (number, join, head) = el::Commands::head(body)?;
                let Some(w) = self.joined(inner, number, join)? else { return Ok(()) };
                let me = self.arc();
                let mut c = el::Commands::count_read(number, join, head)?;
                while let Some((kind, seat, body)) = c.next_body()? {
                    match kind {
                        el::NOTES => self.notes(&me, &w, seat, body)?,
                        el::HEARD => {
                            // The count is checked before the lines are read (EngineLink.java:311-315).
                            if let Some(&n) = body.first() {
                                heard_count(usize::from(n))?;
                            }
                            self.entry(&me, &w, seat, el::Entry::read(kind, body)?)?;
                        }
                        _ => self.entry(&me, &w, seat, el::Entry::read(kind, body)?)?,
                    }
                }
                c.done()
            }
            ef::MEMORY_ANSWER if !inner.welcomed => Err(Malformed("MEMORY before HELLO".to_string())),
            _ => {
                let m = ToServer::decode(kind as u8, body)?;
                self.message(inner, m)
            }
        }
    }

    fn message(&self, inner: &mut Inner, m: ToServer) -> Result<(), Malformed> {
        match m {
            ToServer::Hello(protocol) => self.hello(inner, i32::from(protocol)),
            ToServer::Commands { world, join, entries } => {
                if !inner.welcomed {
                    return Err(Malformed("COMMANDS before HELLO".to_string()));
                }
                let Some(w) = self.joined(inner, world, join)? else { return Ok(()) };
                let me = self.arc();
                for (seat, e) in entries {
                    self.entry(&me, &w, seat, e)?;
                }
                Ok(())
            }
            ToServer::MemoryAnswer(a) => {
                if !inner.welcomed {
                    return Err(Malformed("MEMORY before HELLO".to_string()));
                }
                let a = ef::memory_answer(*a)?;
                if let Some(hub) = self.hub.upgrade() {
                    hub.answered(&self.arc(), a)?;
                }
                Ok(())
            }
        }
    }

    fn hello(&self, inner: &mut Inner, protocol: i32) -> Result<(), Malformed> {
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
        let mut served = Vec::with_capacity(worlds.len());
        for w in &worlds {
            inner.served.insert(w.number, w.clone());
            let join = inner.joins.entry(w.number).or_insert(0);
            *join += 1;
            served.push((w.number as u16, w.tick_ms as u32, *join as u32));
        }
        self.send(FromServer::Welcome { protocol: ef::PROTOCOL as u16, worlds: served });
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
        self.send(FromServer::Joined { world: w.number as u16, tick_ms: w.tick_ms as u32, join: join as u32 });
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
        self.send(FromServer::Left { world: w.number as u16 });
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
    ) -> Vec<FromServer> {
        let had = inner.programs.entry(world).or_default();
        let mut out = Vec::new();
        let mut entries = Entries::default();
        for &id in stops {
            entries.push(el::Wanted::Stop { bot: id as u64 });
        }
        for b in runs {
            let hash = sha256(&b.program);
            if had.add(&b.program) {
                if !entries.0.is_empty() && entries.1 + b.ir.len() > ef::BOTS_FRAME {
                    out.push(entries.take(world));
                }
                entries.push(el::Wanted::Program { sha256: hash, ir: Arc::from(b.ir.as_str()) });
            }
            entries.push(el::Wanted::Run {
                bot: b.id as u64,
                user: b.user.clone(),
                character: b.character.clone(),
                token: b.token.clone(),
                program: hash,
                mine: b.mine.iter().map(|&h| h as u64).collect(),
            });
            if entries.1 > ef::BOTS_FRAME || entries.0.len() == 0xFFFF {
                out.push(entries.take(world));
            }
        }
        for p in had.ordered() {
            if !live.contains(&p) {
                entries.push(el::Wanted::Forget { sha256: sha256(&p) });
                had.remove(&p);
                if entries.0.len() == 0xFFFF {
                    out.push(entries.take(world));
                }
            }
        }
        if !entries.0.is_empty() {
            out.push(entries.take(world));
        }
        out
    }

    /// [`EngineLink::bots`] under the link's own lock, as Java's `bots` is called alone, as frames: for the tests.
    #[doc(hidden)]
    pub fn bots_now(&self, world: i32, runs: &[Wanted], stops: &[i64], live: &HashSet<String>) -> Vec<Vec<u8>> {
        let mut inner = self.lock();
        self.bots(&mut inner, world, runs, stops, live).iter().map(FromServer::encode).collect()
    }

    /// The world of number `number` whose join `join` the link was told, where it still serves that join; none for an
    /// earlier join's or a world that left, whose commands were on their way and are let go; [`Malformed`] for a join
    /// never told.
    fn joined(&self, inner: &Inner, number: u16, join: u32) -> Result<Option<Arc<EngineWorld>>, Malformed> {
        let number = i32::from(number);
        let join = i64::from(join);
        let latest = inner.joins.get(&number).copied();
        match latest {
            Some(latest) if join >= 1 && join <= latest => {}
            _ => return Err(Malformed(format!("no join {join} of world {number} on this link"))),
        }
        Ok(match inner.served.get(&number) {
            Some(w) if Some(join) == latest => Some(w.clone()),
            _ => None,
        })
    }

    /// Entry `e` of seat `seat`, for world `w`.
    fn entry(&self, me: &Arc<EngineLink>, w: &Arc<EngineWorld>, seat: u32, e: el::Entry) -> Result<(), Malformed> {
        let seat = seat as i32;
        match e {
            el::Entry::Open { username, token, address, interests } => {
                w.open(me, seat, &username, &token, &address, i32::from(interests))?;
            }
            el::Entry::Close => w.close_seat(me, seat),
            el::Entry::Detach => w.detach(me, seat),
            el::Entry::Command { command, body } => w.command(me, seat, i32::from(command), body),
            el::Entry::Memory { store, part, last, kept, bytes } => {
                // As EngineLink.java reads it: a u64 as a long.
                w.memory(me, seat, i32::from(store), i32::from(part), last, kept as i64, &bytes)?;
            }
            el::Entry::Snapshot => w.snapshot(me),
            el::Entry::CheckViews => w.check_views(me, seat),
            el::Entry::Interest(interests) => w.interests(me, seat, i32::from(interests)),
            el::Entry::Status { bot, state, end, code, why, notes } => {
                let (state, end, code) = (i32::from(state), i32::from(end), i32::from(code));
                if !(ef::STATE_RUNNING..=ef::STATE_STOPPED).contains(&state) || end > ef::END_DETACHED {
                    return Err(Malformed(format!("a STATUS of state {state}, end {end}")));
                }
                let status = Status { world: w.number, id: bot as i64, state, end, code, why, notes: None };
                w.status(me, seat, status, &notes)?;
            }
            el::Entry::Cpu { turn, taken, bucket } => {
                w.cpu(me, seat, i32::from(turn), i64::from(taken), i64::from(bucket));
            }
            el::Entry::Vars(json) => w.vars(me, seat, json),
            el::Entry::Heard(heard) => {
                heard_count(heard.len())?;
                let lines = heard.into_iter().map(|(from, text)| ["public".to_string(), from, text]).collect();
                w.heard(me, seat, lines);
            }
            el::Entry::Notes { status, whole, log } => {
                let names = |kind, id| w.def_name(kind, id);
                let status = match status {
                    Some(s) => Some(bot_notes::status(&s, &names)?),
                    None => None,
                };
                let log = log.iter().map(|e| bot_notes::entry(e, &names)).collect::<Result<Vec<_>, _>>()?;
                w.notes(me, seat, status, whole, log);
            }
        }
        Ok(())
    }

    /// A NOTES entry's body read field by field as EngineLink.java:324-334 reads it: its status into its JSON before its
    /// log's count is read, each log entry before the next, and the body's end last, so a body malformed two ways is
    /// refused for the first a reader meets.
    fn notes(&self, me: &Arc<EngineLink>, w: &Arc<EngineWorld>, seat: u32, body: &[u8]) -> Result<(), Malformed> {
        let names = |kind, id| w.def_name(kind, id);
        let mut b = el::In::new(body);
        let flags = b.u8()?;
        let status = if flags & el::NOTES_STATUS != 0 {
            let n = usize::from(b.u16()?);
            Some(bot_notes::status(b.bytes(n)?, &names)?)
        } else {
            None
        };
        let n = b.u8()?;
        let mut log = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            let len = usize::from(b.u16()?);
            log.push(bot_notes::entry(b.bytes(len)?, &names)?);
        }
        b.done()?;
        w.notes(me, seat as i32, status, flags & el::NOTES_WHOLE != 0, log);
        Ok(())
    }

    /// World `w`'s TICK, told where the link serves `w`: none of a world that left.
    pub(super) fn tick(&self, w: &Arc<EngineWorld>, tick: Box<el::Tick>) {
        let inner = self.lock();
        if inner.served.get(&w.number).is_some_and(|x| Arc::ptr_eq(x, w)) {
            self.send(FromServer::Tick(tick));
        }
    }

    /// Tells the peer `m`, unless the link is closed; [`EngineLink::bytes_written`] counts its frame's bytes.
    pub fn send(&self, m: FromServer) {
        if self.closing() {
            return;
        }
        self.written.fetch_add(m.size() as u64, Ordering::SeqCst);
        self.peer.send(m);
    }

    fn error(&self, why: &str) {
        if let Some(hub) = self.hub.upgrade() {
            hub.log(&format!("the hosted engine's link {} broke the protocol: {why}; closing it", self.ordinal));
        }
        self.send(FromServer::Error(why.to_string()));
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

/// A BOTS frame's entries as they are put, and the bytes they take.
#[derive(Default)]
struct Entries(Vec<el::Wanted>, usize);

impl Entries {
    fn push(&mut self, w: el::Wanted) {
        self.1 += w.size();
        self.0.push(w);
    }

    /// World `world`'s BOTS of the entries put, none left.
    fn take(&mut self, world: i32) -> FromServer {
        self.1 = 0;
        FromServer::Bots { world: world as u16, bots: std::mem::take(&mut self.0) }
    }
}

/// A program's SHA-256 from its hex.
fn sha256(hex: &str) -> [u8; 32] {
    ef::unhex(hex).ok().and_then(|b| b.try_into().ok()).expect("a program's SHA-256 in hex")
}

/// A HEARD's count of lines, which is at least one and at most a tick's (EngineLink.java:312-315).
fn heard_count(n: usize) -> Result<(), Malformed> {
    if !(1..=bot_watch::LINES_A_TICK).contains(&n) {
        return Err(Malformed(format!("a HEARD of {n} lines")));
    }
    Ok(())
}
