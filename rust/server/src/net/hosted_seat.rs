//! `fastrsc.server.net.HostedSeat`: a hosted bot's connection (docs/hosted-engine.md §4): a seat its engine opened on
//! a world, logged in through the world's own login with its hosted token in the password's place, as a bot channel is,
//! and so held to no per-IP count. What the world writes to it, the login's answer first, goes to its engine in the
//! world's next TICK: the answer as a control, the rest as the seat's records. Its engine's commands come in as its own
//! packets, flagged `hosted`, each a read as a socket's packet is. A seat whose link is lost stays as a silent
//! connection, its player held to the activity time-out. It holds its bot's memory as its engine sent it, for its
//! player's saves to write ([`Source`]). A deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::Out;
use super::engine_link::EngineLink;
use super::engine_world::EngineWorld;
use super::hosted_users::{Held, HeldRef};
use crate::persist::hosted_memory::{Saved, Source};
use fastrsc_net::event::{Connection, NetEvent};
use fastrsc_net::frame::Frame;
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use std::any::Any;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Login,
    Open,
    /// Let go of by its link with its player in the world, held for a reattach.
    Detached,
    /// Taken up again by an OPEN on a link, the world's answer awaited.
    Reattaching,
    Ended,
}

/// Where its bot's memory as kept is ([`EngineWorld::tick_end`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    /// Not read yet: once its player is in the world.
    Wanted,
    Asked,
    /// Held here: sent to its engine at its login's answer and at each reattach.
    Held,
}

/// What the world guards of a seat: locked only under the world's lock.
pub struct SeatState {
    /// Its engine's number for it, on its link.
    pub id: i32,
    /// The character's name as the login sanitizes it, lower case, and its token's digest: what a reattach is held to.
    pub name: Option<String>,
    pub token: [u8; 32],
    /// Its login's answer, a success, which a reattach's OPENED repeats.
    pub answer: i32,
    /// The link it was opened on, none once lost.
    pub link: Option<Arc<EngineLink>>,
    pub state: State,
    /// What the world wrote since the last tick's frame took it.
    pub records: Out,
    /// The NPCs' indices last sent as hidden from its player.
    pub hidden: Vec<i32>,
    /// The interests its player's records were last written for.
    pub applied: i32,
    /// Taken out of the link's seats once the tick's frame has carried what it was written last.
    pub gone: bool,
    pub memory: Memory,
    /// The tick its memory is read again from, after a read that failed.
    pub memory_again_at: i32,
    /// Its character's user, once its memory is held.
    pub user_id: i64,
    /// The hub's mark of its read in flight, 0 for none.
    pub reading: i64,
    /// Its user's memory no longer held for it.
    pub unseated: bool,
    /// Its `bot.memory` as its engine sent it.
    pub bot: HeldRef,
    /// Each store's part coming in chunks, by store and part.
    pub parts: [Option<Vec<u8>>; 6],
    /// Its memory's MEMORY records to go to its engine, a link's share each tick.
    pub memory_out: VecDeque<Vec<u8>>,
}

pub struct HostedSeat {
    me: Weak<HostedSeat>,
    world: Weak<EngineWorld>,
    ordinal: u32,
    host: String,
    /// The relabel replay's seat that logs in with its recorded socket's own login packet ([`EngineWorld::pin`]): a
    /// socket to the world until its player joins, so its admission and login are the socket's. Only a host with the
    /// test capability makes one.
    pub socket_login: bool,
    created: Instant,
    st: Mutex<SeatState>,
    /// The CLOSED code its close is for, where the seat knows it; 0 for the player's own logout's.
    closing_for: AtomicI32,
    /// The CLOSED code of its player's logout, as its player keeps it, once the seat has a player.
    player_code: Mutex<Option<Arc<AtomicI32>>>,
    /// Its engine checks its views. Set under the world's lock.
    pub check_views: AtomicBool,
    /// What its bot cares about, as OPEN and INTEREST set it.
    pub interests: AtomicI32,
    /// The world has been told it closed. Set under the world's lock.
    pub told: AtomicBool,
    joined: AtomicBool,
    closing: AtomicBool,
    handled: AtomicU64,
    written: AtomicU64,
    player: Mutex<Option<String>>,
}

impl HostedSeat {
    pub(super) fn new(
        world: &Arc<EngineWorld>,
        link: Arc<EngineLink>,
        id: i32,
        ordinal: u32,
        host: String,
        socket_login: bool,
    ) -> Arc<HostedSeat> {
        Arc::new_cyclic(|me| HostedSeat {
            me: me.clone(),
            world: Arc::downgrade(world),
            ordinal,
            host,
            socket_login,
            created: Instant::now(),
            st: Mutex::new(SeatState {
                id,
                name: None,
                token: [0; 32],
                answer: 0,
                link: Some(link),
                state: State::Login,
                records: Out::new(),
                hidden: Vec::new(),
                applied: 0xFF,
                gone: false,
                memory: Memory::Wanted,
                memory_again_at: 0,
                user_id: 0,
                reading: 0,
                unseated: false,
                bot: Arc::new(Mutex::new(Held::default())),
                parts: Default::default(),
                memory_out: VecDeque::new(),
            }),
            closing_for: AtomicI32::new(0),
            player_code: Mutex::new(None),
            check_views: AtomicBool::new(false),
            interests: AtomicI32::new(0xFF),
            told: AtomicBool::new(false),
            joined: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            handled: AtomicU64::new(0),
            written: AtomicU64::new(0),
            player: Mutex::new(None),
        })
    }

    /// Its world-guarded state: only under the world's lock.
    pub fn st(&self) -> MutexGuard<'_, SeatState> {
        self.st.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arc(&self) -> Arc<HostedSeat> {
        self.me.upgrade().expect("a seat in use is held")
    }

    /// The seat as the world's connection.
    pub fn connection(&self) -> Arc<dyn Connection> {
        self.arc()
    }

    /// Taken up as seat `seat` of `l`, its bot caring about `interests`. Under the world's lock.
    pub(super) fn reattaching(&self, st: &mut SeatState, l: Arc<EngineLink>, seat: i32, interests: i32) {
        st.link = Some(l);
        st.id = seat;
        st.state = State::Reattaching;
        self.interests.store(interests, Ordering::SeqCst);
        st.applied = -1;
        st.hidden.clear();
        self.check_views.store(false, Ordering::SeqCst);
        st.records.reset();
    }

    /// The CLOSED code its close is for, as the seat knows it ([`Connection::closing_for`]), else its player's
    /// logout's as it stands now, 0 for a seat with no player (EngineWorld.java:878, GameServer.java:663-667).
    pub(super) fn close_code(&self) -> i32 {
        match self.closing_for.load(Ordering::SeqCst) {
            0 => self
                .player_code
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .map_or(0, |c| c.load(Ordering::SeqCst)),
            code => code,
        }
    }

    /// Its engine's command of `kind`, its fields `body`, for the player once it is in the world.
    pub(super) fn command(&self, kind: i32, body: Vec<u8>) {
        if !self.joined.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst) {
            return;
        }
        let Some(world) = self.world.upgrade() else { return };
        let n = body.len();
        self.handled.fetch_add(n as u64 + 1, Ordering::SeqCst);
        let mut f = Frame::new(kind, body, n + 1, true);
        f.length = n as i32 + 1;
        f.hosted = true;
        (world.sink)(NetEvent::Read(self.connection(), f));
    }

    /// A recorded custom client's packet, `opcode` and `payload`, as the seat's own (the relabel replay): read when it
    /// is handled; false, dropping it, once the seat closes, and before the player joins unless the seat logs in as its
    /// socket did. Its wire size is the custom client's frame's.
    pub(super) fn relabelled(&self, opcode: i32, payload: Vec<u8>) -> bool {
        let joined = self.joined.load(Ordering::SeqCst);
        if self.closing.load(Ordering::SeqCst) || !joined && !self.socket_login {
            return false;
        }
        let Some(world) = self.world.upgrade() else { return false };
        let n = payload.len();
        self.handled.fetch_add(n as u64 + 3, Ordering::SeqCst);
        // Before its player joins, a seat that logs in as its socket did reads its packets as the socket's client's.
        let mut f = Frame::new(opcode, payload, n + 3, joined);
        f.length = n as i32 + 3;
        f.hosted = joined;
        f.relabel = joined;
        (world.sink)(NetEvent::Read(self.connection(), f));
        true
    }

    /// Its player's name once it is named.
    pub fn player(&self) -> Option<String> {
        self.player.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Its player's CLOSED code, which its close reads ([`EngineWorld::closed`]).
    pub fn closes_with(&self, code: Arc<AtomicI32>) {
        *self.player_code.lock().unwrap_or_else(PoisonError::into_inner) = Some(code);
    }

    pub fn views_checked(&self) -> bool {
        self.check_views.load(Ordering::SeqCst)
    }

    pub fn interests(&self) -> i32 {
        self.interests.load(Ordering::SeqCst)
    }

    pub fn closing_for(&self, code: i32) {
        self.closing_for.store(code, Ordering::SeqCst);
    }

    fn write_bytes(&self, b: &[u8]) {
        if b.is_empty() {
            return;
        }
        self.written.fetch_add(b.len() as u64, Ordering::SeqCst);
        if let Some(world) = self.world.upgrade() {
            world.written(self, b);
        }
    }
}

impl std::fmt::Display for HostedSeat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.player() {
            Some(p) => write!(f, "hosted seat {} ({p})", self.ordinal),
            None => write!(f, "hosted seat {} (seat {})", self.ordinal, self.st().id),
        }
    }
}

impl Connection for HostedSeat {
    fn ordinal(&self) -> u32 {
        self.ordinal
    }

    fn describe(&self) -> String {
        self.to_string()
    }

    fn client_port(&self) -> u16 {
        0
    }

    fn host_address(&self) -> String {
        self.host.clone()
    }

    fn accepted(&self) -> Instant {
        self.created
    }

    fn bytes_handled(&self) -> u64 {
        self.handled.load(Ordering::SeqCst)
    }

    fn closed(&self) -> bool {
        self.told.load(Ordering::SeqCst)
    }

    fn write(&self, bytes: Vec<u8>) {
        self.write_bytes(&bytes);
    }

    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        self.write_bytes(&buf[..length]);
        sent(buf);
    }

    fn bytes_written(&self) -> u64 {
        self.written.load(Ordering::SeqCst)
    }

    fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let Some(world) = self.world.upgrade() else { return };
        if world.closed(self) {
            (world.sink)(NetEvent::Closed(self.connection()));
        }
    }

    fn close_after_writes(&self) {
        self.close();
    }

    fn joined(&self, joined: bool) {
        self.joined.store(joined, Ordering::SeqCst);
    }

    fn named(&self, player: &str) {
        *self.player.lock().unwrap_or_else(PoisonError::into_inner) = Some(player.to_string());
    }

    fn authentic(&self, _isaac: Isaac, _check: Option<OpcodeCheck>) {
        panic!("a hosted seat carries typed commands, no ISAAC");
    }

    fn plain(&self, _framing: Framing) {
        panic!("a hosted seat carries typed commands, no client's framing");
    }

    fn client(&self) -> Client {
        Client::Custom
    }

    fn bot_channel(&self) -> bool {
        !self.socket_login
    }

    /// The seat itself, which the host's adapter takes it for.
    fn opened(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(self.arc())
    }
}

impl Source for HostedSeat {
    fn take(&self, kind: i32) -> Option<Saved> {
        self.world.upgrade().and_then(|w| w.take(self, kind))
    }

    fn stored(&self, s: &Saved) {
        if let Some(w) = self.world.upgrade() {
            w.stored(s);
        }
    }
}
