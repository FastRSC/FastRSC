//! What a connection does before it has a player: the admission, the session id, and each packet up to the login
//! (RSCConnectionHandler, RSCSessionIdSender, LoginPacketHandler). The pass runs between ticks; a packet that logs
//! in waits for the tick's own pass, so a login is taken at a tick's start.
//!
//! A packet read once the connection has a player is the player's: queued for its turn in the tick
//! ([`crate::player::packets::queue`]).

use super::session::{Session, Waiting};
use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, PlayerId};
use crate::net::packet_filter::PacketFilter;
use crate::net::{Frame, NetEvent};
use crate::rng::purpose;
use fastrsc_prelogin::frame_reader::Client;
use std::collections::{BTreeMap, BTreeSet};

/// `OpcodeIn.FORGOT_PASSWORD` as the pre-login opcodes number it.
const FORGOT_PASSWORD: i32 = 4;

/// Where a session id drawn at a connection's admission goes, for the connection's own timer to send, off the game
/// thread and on the wall clock.
pub trait SessionIdTimers {
    fn drawn(&mut self, ordinal: u32, id: i32);
}

/// The login handler's taking of the packet a session holds as its `login_frame`.
pub type Submit<'a> = dyn FnMut(&mut PreLogin, &mut GameWorld, u32) -> Result<(), Fault> + 'a;

pub struct PreLogin {
    /// Every connection's session, by its ordinal.
    sessions: BTreeMap<u32, Session>,
    /// The sessions the pass has work for, in ordinal order.
    due: BTreeSet<u32>,
    /// Whether the pass between ticks has anything to do.
    pending: bool,
    /// The sessions whose id waits on the lockstep timer, in admission order.
    timer_pending: Vec<u32>,
    /// `session_id_sender_timer` in game ms; 0 or less sends the id at admission.
    session_id_timer: i64,
    session_id_timers: Option<Box<dyn SessionIdTimers>>,
    /// The packet filter, which the world holds too (`GameWorld.packetFilter`) for content's staff commands.
    filter: std::rc::Rc<std::cell::RefCell<PacketFilter>>,
    /// The server configs' frame, which a connection asking for it is sent before it closes.
    config_frame: Vec<u8>,
    /// Whether the pass between ticks takes logins too: a world whose logins need no tick boundary.
    pub idle_logins: bool,
    /// Each player's first session, by its connection's accept ordinal (`GameServer.sessionOf`); a character's other
    /// sessions are its player's [`crate::model::player::player::Attached`].
    pub session_of: std::collections::HashMap<PlayerId, u32>,
}

impl PreLogin {
    /// `session_id_timers`: where the session ids go for each connection's timer to send; none in lockstep, where
    /// the game clock's timer sends them at a tick's start.
    pub fn new(
        world: &GameWorld,
        config_frame: Vec<u8>,
        filter: PacketFilter,
        session_id_timers: Option<Box<dyn SessionIdTimers>>,
    ) -> PreLogin {
        PreLogin {
            sessions: BTreeMap::new(),
            due: BTreeSet::new(),
            pending: false,
            timer_pending: Vec::new(),
            session_id_timer: i64::from(world.config.game.session_id_sender_timer),
            session_id_timers,
            filter: std::rc::Rc::new(std::cell::RefCell::new(filter)),
            config_frame,
            idle_logins: false,
            session_of: std::collections::HashMap::new(),
        }
    }

    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn session(&self, ordinal: u32) -> Option<&Session> {
        self.sessions.get(&ordinal)
    }

    pub fn session_mut(&mut self, ordinal: u32) -> Option<&mut Session> {
        self.sessions.get_mut(&ordinal)
    }

    /// The sessions the pass still holds, in ordinal order.
    pub fn sessions(&self) -> impl Iterator<Item = &Session> {
        self.sessions.values()
    }

    /// The tick's sweep took `taken`'s objects back: their sessions have no player from here, and none is a player's
    /// first; one whose connection has closed goes, as a closed session goes once its player has left the world list
    /// (Roster.java:67-78, PreLogin.java:114-128). One still due goes at its pass, as a closed session with no
    /// player does.
    pub fn players_taken_back(&mut self, taken: &[PlayerId]) {
        if taken.is_empty() {
            return;
        }
        for p in taken {
            self.session_of.remove(p);
        }
        let due = &self.due;
        self.sessions.retain(|ordinal, s| {
            if !s.player.is_some_and(|p| taken.contains(&p)) {
                return true;
            }
            s.player = None;
            !s.closed || due.contains(ordinal)
        });
    }

    /// The server configs' frame, which a custom client's player is sent as it joins.
    pub fn config_frame(&self) -> &[u8] {
        &self.config_frame
    }

    pub fn filter(&mut self) -> std::cell::RefMut<'_, PacketFilter> {
        self.filter.borrow_mut()
    }

    /// The packet filter as the world holds it.
    pub fn shared_filter(&self) -> std::rc::Rc<std::cell::RefCell<PacketFilter>> {
        self.filter.clone()
    }

    /// An event of the network, in arrival order.
    pub fn on(&mut self, world: &mut GameWorld, e: NetEvent) -> Result<(), Fault> {
        match e {
            NetEvent::Accepted(c) => {
                let ordinal = c.ordinal();
                self.sessions.insert(ordinal, Session::new(c));
                self.due.insert(ordinal);
                self.pending = true;
            }
            NetEvent::Read(ordinal, f) => {
                let Some(s) = self.sessions.get_mut(&ordinal) else { return Ok(()) };
                if !f.joined || self.due.contains(&ordinal) {
                    s.waiting.push_back(Waiting::Frame(f));
                    self.due.insert(ordinal);
                    self.pending = true;
                } else {
                    player_packet(&mut self.filter.borrow_mut(), world, s, f)?;
                }
            }
            NetEvent::SessionIdDecided(ordinal) => {
                let Some(s) = self.sessions.get_mut(&ordinal) else { return Ok(()) };
                s.waiting.push_back(Waiting::SessionIdDecided);
                self.due.insert(ordinal);
                self.pending = true;
            }
            NetEvent::Closed(ordinal) => {
                let Some(s) = self.sessions.get_mut(&ordinal) else { return Ok(()) };
                s.closed = true;
                if s.admitted && !s.connection.bot_channel() {
                    self.filter.borrow_mut().remove_connection(ordinal, &s.connection.host_address());
                }
                if let Some(p) = s.player {
                    // One of a character's sessions closing while another stays leaves the character in the world,
                    // played from the rest: a deliberate deviation (design §2, D-attach).
                    if super::sessions::detached(world, self, p, ordinal) {
                        return Ok(());
                    }
                    // channelUnregistered: the player is asked to leave once any fight ends
                    // (RSCConnectionHandler.java:137-151).
                    let player = world.player_mut(p);
                    player.connection_closed = true;
                    player.unregister_with(
                        crate::model::player::player::Force::WaitUntilCombatEnds,
                        Some(crate::persist::login_history::End::ConnectionLost),
                        None,
                    );
                } else if !self.due.contains(&ordinal) {
                    self.sessions.remove(&ordinal);
                }
            }
        }
        Ok(())
    }

    /// The pre-login pass, every due session in ordinal order: its admission, then its packets in arrival order.
    /// `logins`: the tick's own pass, which takes the packets that log in; the pass between ticks leaves a session
    /// at the first of them.
    pub fn run(&mut self, world: &mut GameWorld, logins: bool, submit: &mut Submit<'_>) -> Result<(), Fault> {
        let logins = logins | self.idle_logins;
        if self.due.is_empty() || !logins && !self.pending {
            return Ok(());
        }
        let due: Vec<u32> = self.due.iter().copied().collect();
        for ordinal in due {
            // A packet for the login handler is handed over with its session back among the others, where the
            // handler reaches it; the session's later packets follow.
            loop {
                let mut s = self.sessions.remove(&ordinal).expect("a due session");
                let done = self.run_session(world, &mut s, logins);
                self.sessions.insert(ordinal, s);
                let Some(opcode) = done? else { break };
                if let Err(e) = submit(self, world, ordinal) {
                    let s = self.sessions.get_mut(&ordinal).expect("put back above");
                    caught(world, s, opcode, e)?;
                    break;
                }
            }
        }
        let sessions = &mut self.sessions;
        let mut filter = self.filter.borrow_mut();
        self.due.retain(|ordinal| {
            let s = &sessions[ordinal];
            if !(s.admitted && s.waiting.is_empty()) {
                return true;
            }
            if s.closed && s.player.is_none() {
                // A closed session's entries go with it, a deliberate deviation (design §2, U9).
                filter.forget(*ordinal);
                sessions.remove(ordinal);
            }
            false
        });
        let idle_logins = self.idle_logins;
        self.pending = self.due.iter().any(|ordinal| {
            let s = &self.sessions[ordinal];
            !s.admitted
                || s.waiting.front().is_some_and(|w| {
                    idle_logins
                        || match w {
                            Waiting::Frame(f) => !logs_in(s, f),
                            Waiting::SessionIdDecided => true,
                        }
                })
        });
        Ok(())
    }

    /// The opcode of a packet handed to the login handler, where the session's pass stops for it.
    fn run_session(&mut self, world: &mut GameWorld, s: &mut Session, logins: bool) -> Result<Option<i32>, Fault> {
        if !s.admitted && s.connection.bot_channel() {
            // A bot channel is not a connection to the packet filter (its link is the transport's) and has no session
            // id: its login is the transport's, a deliberate deviation (design §2, D-bot-transport).
            s.admitted = true;
            s.can_send_session_id = false;
        } else if !s.admitted {
            s.admitted = true;
            // channelRegistered (RSCConnectionHandler.java:125-133): a connection the filter refuses is closed and
            // never sent a session id.
            if !self.filter.borrow_mut().admit(world, s.connection.ordinal(), &s.connection.host_address()) {
                s.refused = true;
                s.connection.close();
            } else {
                self.admitted(world, s)?;
            }
            // Closed before its admission: Netty registers every channel before it unregisters it, so the count its
            // admission took goes down again (RSCConnectionHandler.java:125-151).
            if s.closed {
                self.filter.borrow_mut().remove_connection(s.connection.ordinal(), &s.connection.host_address());
            }
        }
        if s.refused {
            s.waiting.clear();
        }
        while let Some(w) = s.waiting.front() {
            if !logins
                && let Waiting::Frame(f) = w
                && logs_in(s, f)
            {
                break;
            }
            let w = s.waiting.pop_front().expect("peeked");
            let opcode = match &w {
                Waiting::Frame(f) => f.opcode,
                Waiting::SessionIdDecided => -1,
            };
            match self.read(world, s, w) {
                Ok(false) => {}
                Ok(true) => return Ok(Some(opcode)),
                Err(e) => {
                    caught(world, s, opcode, e)?;
                    break;
                }
            }
        }
        Ok(None)
    }

    /// The session id: at admission with no timer; else drawn now for the connection's timer to send; else, in
    /// lockstep, at the first tick start once the timer's game time has passed.
    fn admitted(&mut self, world: &mut GameWorld, s: &mut Session) -> Result<(), Fault> {
        if self.session_id_timer <= 0 {
            decide_session_id(world, s)?;
        } else if let Some(timers) = &mut self.session_id_timers {
            s.drawn_session_id = draw_session_id(world, s)?;
            timers.drawn(s.connection.ordinal(), s.drawn_session_id);
        } else {
            s.admitted_at = world.game_time();
            self.timer_pending.push(s.connection.ordinal());
        }
        Ok(())
    }

    /// A tick's start in lockstep: each session whose timer's game time has passed gets its id, in ordinal order.
    pub fn tick_start(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        if self.timer_pending.is_empty() {
            return Ok(());
        }
        let now = world.game_time();
        let timer = self.session_id_timer;
        let sessions = &self.sessions;
        let mut ready: Vec<u32> = Vec::new();
        self.timer_pending.retain(|ordinal| match sessions.get(ordinal) {
            None => false,
            Some(s) if now - s.admitted_at >= timer => {
                ready.push(*ordinal);
                false
            }
            Some(_) => true,
        });
        ready.sort_unstable();
        for ordinal in ready {
            let s = self.sessions.get_mut(&ordinal).expect("checked above");
            if !s.closed {
                decide_session_id(world, s)?;
            }
        }
        Ok(())
    }

    /// Whether the packet is the login handler's, left as the session's `login_frame`.
    fn read(&mut self, world: &mut GameWorld, s: &mut Session, w: Waiting) -> Result<bool, Fault> {
        let f = match w {
            Waiting::SessionIdDecided => {
                s.session_id = s.drawn_session_id;
                return Ok(false);
            }
            Waiting::Frame(f) => f,
        };
        s.can_send_session_id = false;
        if f.joined {
            player_packet(&mut self.filter.borrow_mut(), world, s, f)?;
            return Ok(false);
        }
        if f.length == 2 && f.opcode == 32 && !f.payload.is_empty() && (f.payload[0] as i8) >= 0 && f.payload[0] <= 31 {
            s.long_session_id = true;
        }
        if f.opcode == 19 && f.length < 2 {
            let host = s.connection.host_address();
            if !self.filter.borrow_mut().should_allow_packet(world, s.connection.ordinal(), &host, false) {
                world.log(&format!(
                    "Packet 19 with size {} not allowed for null player with IP {host}, closing channel",
                    f.length
                ));
                s.connection.close();
                return Ok(false);
            }
            // ActionSender.sendInitialServerConfigs: the configs, then the connection closes
            // (ActionSender.java:788-789).
            s.connection.write(self.config_frame.clone());
            s.connection.close();
        } else if reaches_login_handler(s, &f) {
            s.login_frame = Some(f);
            return Ok(true);
        }
        Ok(false)
    }
}

/// `PlayerPackets.queue`: a packet read with a player on the connection, into the player's queue; one past the
/// packet filter's rate closes the connection instead (RSCConnectionHandler.java:110-115).
fn player_packet(filter: &mut PacketFilter, world: &mut GameWorld, s: &mut Session, f: Frame) -> Result<(), Fault> {
    let p = s.player.ok_or_else(Fault::null_pointer)?;
    let host = s.connection.host_address();
    // A hosted-family channel's commands are counted as a client's packets (D-hosted-family).
    let hosted = s.connection.trusted();
    if !crate::player::packets::queue(world, filter, p, s.connection.ordinal(), &host, hosted, f) {
        s.connection.closing_for(crate::net::engine_frames::CLOSED_FLOOD);
        s.connection.close();
    }
    Ok(())
}

/// What a session's packet threw: the channel's exception handler logs it and closes the connection
/// (RSCConnectionHandler.java:154-173); anything but a runtime exception is the caller's.
fn caught(world: &mut GameWorld, s: &mut Session, opcode: i32, e: Fault) -> Result<(), Fault> {
    if !e.is_runtime() {
        return Err(e);
    }
    let line = format!("Exception caught in RSCConnectionHandler Network I/O: {e}");
    if e.kind == Kind::Unsupported {
        world.contain(e, &format!("connection {}", s.connection.ordinal()), &format!("its packet {opcode}"))?;
    }
    world.log(&line);
    s.waiting.clear();
    s.connection.close();
    Ok(())
}

fn draw_session_id(world: &mut GameWorld, s: &Session) -> Result<i32, Fault> {
    let mut stream = world.streams.once(purpose::SESSION_ID, i64::from(s.connection.ordinal()));
    stream.next_int_below(&mut world.streams, i32::MAX)
}

/// The session id is drawn and, to a client that has sent nothing yet or asked for the long form, sent
/// (RSCSessionIdSender.java:26-37, LoginPacketHandler.java:63-72).
fn decide_session_id(world: &mut GameWorld, s: &mut Session) -> Result<(), Fault> {
    let id = draw_session_id(world, s)?;
    s.session_id = id;
    let b = id.to_be_bytes();
    if s.long_session_id {
        s.connection.write(vec![0, 0, 0, 0, b[0], b[1], b[2], b[3]]);
    } else if s.can_send_session_id {
        s.connection.write(b.to_vec());
    }
    Ok(())
}

/// Whether the packet is one the tick's own pass takes: one that reaches the login handler.
fn logs_in(s: &Session, f: &Frame) -> bool {
    !(f.opcode == 19 && f.length < 2) && reaches_login_handler(s, f)
}

/// `RSCProtocolDecoder`'s test of a packet with no player: longer than 10, or a
/// forgotten-password request longer than 8; a custom client's of any length, a deliberate deviation (design §2, U64).
fn reaches_login_handler(s: &Session, f: &Frame) -> bool {
    f.length > 10 || f.opcode == FORGOT_PASSWORD && (f.length > 8 || s.connection.client() == Client::Custom)
}
