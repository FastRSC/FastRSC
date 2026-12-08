//! A game client on a realm's port (docs/launcher-tunnel.md §4, the launcher's `GameSession` and `:net`'s
//! `PreLoginGate`): what the world would answer before the login, the login itself ended here, and then the client's
//! frames carried on a channel of its world's link and back.

use super::Tunnel;
use super::conn::Conn;
use super::directory::{Directory, World};
use super::world_command;
use crate::botlink::link::{Channel, End, LinkErr, OpenRequest};
use crate::botlink::pool::{Listener, Managed};
use crate::characters;
use crate::prelogin::channel_frames::{self, Outbound};
use crate::prelogin::client_command;
use crate::prelogin::codes;
use crate::prelogin::families;
use crate::prelogin::frame_reader::{Client, Frame, FrameReader, Framing};
use crate::prelogin::isaac::Isaac;
use crate::prelogin::login::{self, PreLogin};
use crate::prelogin::usernames;
use crate::sync::Locked;
use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The "Free channel memory" event's 2500 ms (World.java:895-916, DelayedEvent.java:16): how long after the world ends a
/// channel its client's connection is closed outright.
pub const FREE_CHANNEL: Duration = Duration::from_millis(2500);
/// The most of the client's frames kept while its channel is between links.
pub const BETWEEN_LINKS_MAX: usize = 64 * 1024;
/// `session_id_sender_timer`'s default (ServerConfiguration.java:437).
pub const SESSION_ID: Duration = Duration::from_millis(640);
pub const NOT_SET: &str = "Your world could not be set";

/// For the tests alone (`tests/unwind.rs`): a session panics on a frame of its client's after the login, or bytes of its
/// world's, that this takes, as a bug would make it panic.
#[doc(hidden)]
pub static PANIC_ON: std::sync::OnceLock<fn(&[u8]) -> bool> = std::sync::OnceLock::new();

fn test_panic(b: &[u8]) {
    if PANIC_ON.get().is_some_and(|f| f(b)) {
        panic!("a session's panic, as the test asked");
    }
}

/// The login as read: the version, the name, the custom login's uid and limits, an ISAAC family's keys.
#[derive(Clone)]
struct Login {
    version: i32,
    username: String,
    password: String,
    uid: i64,
    limits: Vec<u8>,
    keys: Option<[i32; 4]>,
}

/// What a connection with no player has read, and its session id's timer (`PreLoginGate`).
#[derive(Default)]
struct Gate {
    read: bool,
    session_request: bool,
    timer: Option<tokio::task::JoinHandle<()>>,
    due: bool,
    given: bool,
    id: i32,
    done: bool,
    session_id: i32,
}

impl Gate {
    fn passes(&mut self, f: &Frame) {
        if !self.read {
            self.read = true;
            self.session_request = session_request(f);
            return;
        }
        if (f.opcode == 19 && f.length < 2) || f.length > 10 || f.opcode == 4 {
            return;
        }
        if !self.session_request && session_request(f) {
            self.session_request = true;
        }
    }

    fn send(&mut self, conn: &Conn) {
        if self.done {
            return;
        }
        self.done = true;
        self.session_id = self.id;
        let b = self.id.to_be_bytes();
        if self.session_request {
            conn.write(vec![0, 0, 0, 0, b[0], b[1], b[2], b[3]]);
        } else if !self.read {
            conn.write(b.to_vec());
        }
    }

    fn cancel(&mut self) {
        self.done = true;
        if let Some(t) = self.timer.take() {
            t.abort();
        }
    }
}

fn session_request(f: &Frame) -> bool {
    f.length == 2 && f.opcode == 32 && !f.payload.is_empty() && (f.payload[0] as i8) >= 0 && f.payload[0] <= 31
}

/// A login's channel: its OPENED's code, and the channel the pool keeps open.
pub struct Carried {
    pub code: i32,
    pub managed: Arc<Managed>,
}

struct St {
    reader: FrameReader,
    gate: Gate,
    login: Option<Login>,
    ended: bool,
    after_login: Vec<Vec<u8>>,
    carried: Option<Arc<Managed>>,
    opened: bool,
    released: bool,
    answered: bool,
    early: Vec<Vec<u8>>,
    free_channel: Option<tokio::task::JoinHandle<()>>,
    between: bool,
    between_links: Vec<Vec<u8>>,
    between_bytes: usize,
    commands: VecDeque<String>,
    answering: bool,
    client_choice: Option<String>,
}

pub struct Session {
    tunnel: Arc<Tunnel>,
    realm: String,
    conn: Arc<Conn>,
    accepted: Instant,
    chosen: Option<String>,
    st: Mutex<St>,
    outbound: Mutex<Option<Outbound>>,
    world: Mutex<Option<World>>,
}

impl Session {
    pub fn new(
        tunnel: Arc<Tunnel>,
        realm: &str,
        conn: Arc<Conn>,
        accepted: Instant,
        chosen: Option<String>,
    ) -> Arc<Session> {
        Arc::new(Session {
            tunnel,
            realm: realm.to_string(),
            conn,
            accepted,
            chosen: chosen.clone(),
            st: Mutex::new(St {
                reader: FrameReader::new(),
                gate: Gate { session_id: -1, ..Gate::default() },
                login: None,
                ended: false,
                after_login: Vec::new(),
                carried: None,
                opened: false,
                released: false,
                answered: false,
                early: Vec::new(),
                free_channel: None,
                between: false,
                between_links: Vec::new(),
                between_bytes: 0,
                commands: VecDeque::new(),
                answering: false,
                client_choice: chosen,
            }),
            outbound: Mutex::new(None),
            world: Mutex::new(None),
        })
    }

    /// `f` on a task of its own; a panic in it ends this session alone.
    fn spawn(self: &Arc<Self>, f: impl Future<Output = ()> + Send + 'static) -> tokio::task::JoinHandle<()> {
        let me = self.clone();
        crate::sync::spawn(f, move |m| me.failed(&m))
    }

    /// A panic in this session's code: its client let go at once and its channel closed, the other sessions untouched.
    pub fn failed(&self, message: &str) {
        let name = self.st.locked().login.as_ref().map(|l| usernames::sanitize(&l.username));
        self.tunnel.log(&format!(
            "a client on {}'s port ({}): its session failed: {}",
            self.realm,
            name.as_deref().unwrap_or("no player"),
            message
        ));
        self.conn.abort();
        self.end();
    }

    /// The session id's timer started from the accept, its id drawn as upstream draws it.
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        let at = self.accepted + SESSION_ID;
        let mut st = self.st.locked();
        st.gate.timer = Some(self.spawn(async move {
            tokio::time::sleep_until(at.into()).await;
            let mut st = me.st.locked();
            st.gate.due = true;
            if st.gate.given {
                st.gate.send(&me.conn);
            }
        }));
        st.gate.given = true;
        st.gate.id = (crate::files::random_u64() % i32::MAX as u64) as i32;
        if st.gate.due {
            st.gate.send(&self.conn);
        }
    }

    /// Bytes the client sent, as the transport read them: false when the stream broke and the connection is to close.
    pub fn bytes(self: &Arc<Self>, b: &[u8]) -> bool {
        let mut st = self.st.locked();
        let mut reader = std::mem::take(&mut st.reader);
        reader.feed(b, &mut |rd, f| self.read(&mut st, rd, f));
        let broken = reader.broken();
        st.reader = reader;
        !broken
    }

    fn read(self: &Arc<Self>, st: &mut St, rd: &mut FrameReader, f: Frame) {
        if st.ended {
            return;
        }
        let Some(login) = st.login.clone() else {
            st.gate.passes(&f);
            self.frame(st, rd, f.opcode, &f.payload, f.length);
            return;
        };
        test_panic(&f.payload);
        if !st.released {
            if let Some(line) = client_command::command(login.version, f.opcode, &f.payload) {
                if world_command::is(&line) {
                    st.commands.push_back(line);
                    if !st.answering {
                        st.answering = true;
                        let me = self.clone();
                        self.spawn(async move { me.answer_commands() });
                    }
                    return;
                }
            }
        }
        let b = channel_frames::encode(f.opcode, &f.payload, f.head);
        if st.between {
            if st.between_bytes + b.len() <= BETWEEN_LINKS_MAX {
                st.between_bytes += b.len();
                st.between_links.push(b);
            }
        } else if let Some(c) = &st.carried {
            c.send(&b);
        } else if !st.opened {
            st.after_login.push(b);
        }
    }

    /// Each `::world` read, in order: the file written, and its answer sent between the world's frames.
    fn answer_commands(self: &Arc<Self>) {
        let login = self.st.locked().login.clone().expect("a login");
        let name = usernames::sanitize(&login.username);
        loop {
            let (line, choice) = {
                let mut st = self.st.locked();
                match st.commands.pop_front() {
                    Some(l) => (l, st.client_choice.clone()),
                    None => {
                        st.answering = false;
                        return;
                    }
                }
            };
            let d = self.tunnel.directory();
            let character = d.character(&name);
            let on = self.world.locked().clone();
            let messages = match (character, on) {
                (Some(character), Some(on)) => {
                    let files = self.tunnel.characters();
                    let r = (|| {
                        let next = match &choice {
                            Some(c) => c.clone(),
                            None => files.world(&character, &self.realm).map_err(characters::WriteError::Io)?,
                        };
                        world_command::answer(&line, &character, &self.realm, on.world, &next, &d, files)
                    })();
                    match r {
                        Ok(a) => {
                            if let Some(w) = a.written {
                                let mut st = self.st.locked();
                                st.client_choice = if st.client_choice.is_some() { Some(w) } else { None };
                            }
                            a.messages
                        }
                        Err(e) => {
                            self.tunnel.log(&format!("{}'s world could not be written: {}", name, e));
                            vec![NOT_SET.to_string()]
                        }
                    }
                }
                _ => vec![NOT_SET.to_string()],
            };
            let mut o = self.outbound.locked();
            if let Some(o) = o.as_mut() {
                for m in messages {
                    if let Some(frame) = client_command::server_message(login.version, &m) {
                        o.inject(&frame, &mut |f| self.to_client(f));
                    }
                }
            }
        }
    }

    /// `RSCConnectionHandler.read` for a frame read before the login.
    fn frame(self: &Arc<Self>, st: &mut St, rd: &FrameReader, opcode: i32, payload: &[u8], length: i32) {
        if opcode == 19 && length < 2 {
            // The configs, then the connection closes (ActionSender.java:788-789), fetched off the reader.
            st.ended = true;
            let me = self.clone();
            self.spawn(async move { me.configs().await });
            return;
        }
        if rd.client() == Client::Custom {
            match login::custom_pre_login(opcode, payload, length) {
                PreLogin::Login => self.custom(st, payload),
                PreLogin::Zero => self.reply(st, 0),
                PreLogin::Close => self.close(st),
                PreLogin::None | PreLogin::Configs => {}
            }
            return;
        }
        if length <= 10 && opcode != 4 {
            return;
        }
        match opcode {
            0 | 19 => self.authentic(st, payload, length),
            4 => {
                if payload.len() < 8 {
                    self.close(st);
                } else {
                    self.conn.write(vec![0, 0]);
                    self.reply(st, 0);
                }
            }
            8 => self.authentic_recovery(st, payload),
            2 => self.close(st),
            _ => {}
        }
    }

    fn reply(&self, st: &mut St, value: u8) {
        self.conn.write(vec![value]);
        self.close(st);
    }

    fn authentic_recovery(&self, st: &mut St, b: &[u8]) {
        let block = |at: i64| -> i64 {
            if at < 0 || at as usize >= b.len() {
                return -1;
            }
            let end = at as usize + 1 + b[at as usize] as usize;
            if end <= b.len() { end as i64 } else { -1 }
        };
        let mut at: i64 = 12;
        for _ in 0..6 {
            if at < 0 {
                break;
            }
            at = block(at);
        }
        for _ in 0..5 {
            if at < 0 {
                break;
            }
            if at as usize >= b.len() {
                at = -1;
                break;
            }
            let blocks = ((b[at as usize] as f64) / 7.0).ceil() as i32;
            at += 1;
            for _ in 0..blocks {
                if at < 0 {
                    break;
                }
                at = block(at);
            }
        }
        if at < 0 {
            self.close(st);
            return;
        }
        self.conn.write(vec![0]);
        self.reply(st, 0);
    }

    async fn configs(self: Arc<Self>) {
        match self.tunnel.configs(&self.realm).await {
            Ok(c) => self.conn.write(c),
            Err(e) => self.tunnel.log(&format!("a client on {}'s port: {}", self.realm, e)),
        }
        self.conn.close_after_writes();
    }

    fn custom(self: &Arc<Self>, st: &mut St, payload: &[u8]) {
        let rsa = self.tunnel.rsa();
        let Some(c) = login::custom(payload, &|b| rsa.decrypt(b)) else {
            self.close(st);
            return;
        };
        if families::framing(c.version) != Some(Framing::Custom) {
            self.refuse(st, c.version, codes::CLIENT_UPDATED);
            return;
        }
        self.accept(
            st,
            Login {
                version: c.version,
                username: c.username,
                password: c.password,
                uid: c.uid,
                limits: c.limits,
                keys: None,
            },
        );
    }

    /// An authentic login by its layout: past 204, 178 to 204, 93 to 177 (`00` first), below 93 (`00 00` first).
    fn authentic(self: &Arc<Self>, st: &mut St, payload: &[u8], length: i32) {
        let rsa = self.tunnel.rsa();
        let decrypt = |b: &[u8]| rsa.decrypt(b);
        let r: Result<Option<Login>, String> = (|| {
            if let Some(m) = login::rev235(payload, length, &decrypt)? {
                return Ok(Some(Login {
                    version: m.version,
                    username: m.username,
                    password: m.password,
                    uid: 0,
                    limits: vec![],
                    keys: Some(m.keys),
                }));
            }
            if let Some(m) = login::rev203(payload, length, &decrypt)? {
                return Ok(Some(Login {
                    version: m.version,
                    username: m.username,
                    password: m.password,
                    uid: 0,
                    limits: vec![],
                    keys: Some(m.keys),
                }));
            }
            if let Some(m) = login::rev177(payload, length, &decrypt, st.gate.session_id)? {
                self.conn.write(vec![0]);
                if m.errored {
                    self.conn.write(vec![codes::REGISTER_UNSUCCESSFUL as u8]);
                    return Err(String::new());
                }
                return Ok(Some(Login {
                    version: m.version,
                    username: m.username,
                    password: m.password,
                    uid: 0,
                    limits: vec![],
                    keys: None,
                }));
            }
            match login::rev69(payload, length)? {
                // A layout no branch takes, which upstream leaves unanswered (:403).
                None => Ok(None),
                Some(m) => {
                    self.conn.write(vec![0, 0]);
                    Ok(Some(Login {
                        version: m.version,
                        username: m.username,
                        password: m.password,
                        uid: 0,
                        limits: vec![],
                        keys: None,
                    }))
                }
            }
        })();
        let l = match r {
            Ok(Some(l)) => l,
            Ok(None) => return,
            Err(_) => {
                // The handler's read threw: the connection closes unanswered (RSCConnectionHandler.java:154-173).
                self.close(st);
                return;
            }
        };
        match families::framing(l.version) {
            None | Some(Framing::Custom) => self.refuse(st, l.version, codes::CLIENT_UPDATED),
            // A layout of no keys (the oldest families') naming an ISAAC family's version: no cipher to carry it with.
            Some(Framing::Isaac) if l.keys.is_none() => self.refuse(st, l.version, codes::CLIENT_UPDATED),
            _ => self.accept(st, l),
        }
    }

    fn refuse(&self, st: &mut St, version: i32, response: i32) {
        self.conn.write(vec![codes::for_version(version, response) as u8]);
        self.close(st);
    }

    /// Ended before the login: what was written goes out, then the connection closes.
    fn close(&self, st: &mut St) {
        st.ended = true;
        st.gate.cancel();
        self.conn.close_after_writes();
    }

    /// A login read whole: checked, then its world's channel opened off the reader.
    fn accept(self: &Arc<Self>, st: &mut St, l: Login) {
        if !self.tunnel.token_matches(&l.password) {
            self.refuse(st, l.version, codes::INVALID_CREDENTIALS);
            return;
        }
        let name = usernames::sanitize(&l.username);
        let d = self.tunnel.directory();
        if d.me.is_some() && d.character(&name).is_none() {
            self.refuse(st, l.version, codes::INVALID_CREDENTIALS);
            return;
        }
        st.login = Some(l);
        self.conn.named(&name);
        let me = self.clone();
        self.spawn(async move { me.carry().await });
    }

    async fn carry(self: Arc<Self>) {
        let ok = match self.open().await {
            Ok(b) => b,
            Err(e) => {
                self.tunnel.log(&format!("a client on {}'s port: {}", self.realm, e));
                false
            }
        };
        if !ok {
            let mut st = self.st.locked();
            st.opened = true;
            st.after_login.clear();
        }
    }

    /// The character's world in the port's realm, by its file now: a number of the realm's, or default's.
    fn resolve(&self, login: &Login, d: &Directory) -> Result<Option<World>, String> {
        let name = d.character(&usernames::sanitize(&login.username));
        if let Some(chosen) = &self.chosen {
            return Ok(if characters::number(chosen) {
                d.world(&self.realm, chosen.parse().expect("a number"))
            } else {
                d.default_world(&self.realm)
            });
        }
        let w = match &name {
            Some(n) => self.tunnel.characters().world(n, &self.realm)?,
            None => characters::DEFAULT.into(),
        };
        let named = if characters::number(&w) { d.world(&self.realm, w.parse().expect("a number")) } else { None };
        Ok(named.or_else(|| d.default_world(&self.realm)))
    }

    /// The channel on the world the character's file names now, its OPENED's code the login's answer. The user's
    /// characters and the world not yet known, the website is read again for them until the tunnel's deadline.
    async fn open(self: &Arc<Self>) -> Result<bool, String> {
        let login = self.st.locked().login.clone().expect("a login");
        let name = usernames::sanitize(&login.username);
        let deadline = self.tunnel.deadline();
        let d = self
            .tunnel
            .directory_where(deadline, |d| {
                self.st.locked().ended
                    || (d.me.is_some()
                        && (d.character(&name).is_none() || !matches!(self.resolve(&login, d), Ok(None))))
            })
            .await;
        if self.st.locked().ended {
            return Ok(false);
        }
        if d.me.is_some() && d.character(&name).is_none() {
            let mut st = self.st.locked();
            self.refuse(&mut st, login.version, codes::INVALID_CREDENTIALS);
            return Ok(false);
        }
        let world = self.resolve(&login, &d)?;
        *self.world.locked() = world.clone();
        let Some(world) = world else {
            self.tunnel
                .log(&format!("a client on {}'s port ({}): no world of {} is known", self.realm, name, self.realm));
            let mut st = self.st.locked();
            self.refuse(&mut st, login.version, codes::SERVER_REJECT);
            return Ok(false);
        };
        let framing = families::framing(login.version).expect("a family");
        let rsa = self.tunnel.rsa();
        *self.outbound.locked() = Some(Outbound::new(
            framing,
            login.keys.map(|k| Isaac::new(&k)),
            Some((rsa.exponent.clone(), rsa.modulus.clone())),
        ));
        let me = self.clone();
        // On the link's reader: a panic here ends this session, not the link and every channel on it.
        let receiver: crate::botlink::link::Receiver = Arc::new(move |b: &[u8]| {
            crate::sync::call(
                || {
                    test_panic(b);
                    let mut o = me.outbound.locked();
                    match o.as_mut() {
                        Some(o) => o.feed(b, &mut |f| me.to_client(f)),
                        None => Ok(()),
                    }
                },
                |m| me.failed(&m),
            )
            .unwrap_or(Ok(()))
        });
        let request = OpenRequest {
            world: world.world,
            version: login.version,
            username: name.clone(),
            uid: login.uid,
            limits: login.limits.clone(),
            reattach_only: false,
        };
        let listener: Arc<dyn Listener> = Arc::new(ChannelListener { session: Arc::downgrade(self) });
        let carried = match self.tunnel.open(&world.link, deadline, request, receiver, listener).await {
            Ok(c) => c,
            Err(LinkErr::Refused { code, .. }) => {
                let mut st = self.st.locked();
                self.conn.write(vec![code as u8]);
                self.close(&mut st);
                return Ok(false);
            }
            Err(e) => {
                self.tunnel.log(&format!("world {} cannot be reached: {}", world.world, e.message()));
                let mut st = self.st.locked();
                self.refuse(&mut st, login.version, codes::SERVER_REJECT);
                return Ok(false);
            }
        };
        {
            let mut st = self.st.locked();
            if st.ended {
                drop(st);
                carried.managed.close();
                return Ok(false);
            }
            match framing {
                Framing::Isaac => {
                    let keys = login.keys.expect("an ISAAC family's keys");
                    st.reader.authentic(Isaac::new(&keys), families::check(login.version));
                }
                Framing::Custom => {}
                f => st.reader.plain(f),
            }
        }
        if let Some(chosen) = &self.chosen {
            // The upgrade's choice kept once its login is in, so the window, a reconnect and a plain login agree.
            if let Some(character) = self.tunnel.directory().character(&name) {
                if let Err(e) = self.tunnel.characters().write(&character, &self.realm, chosen) {
                    self.tunnel.log(&format!("{}'s world could not be written: {}", name, e));
                }
            }
        }
        let gone = {
            let mut st = self.st.locked();
            st.opened = true;
            self.conn.write(vec![carried.code as u8]);
            st.answered = true;
            for f in std::mem::take(&mut st.early) {
                self.conn.write(f);
            }
            let gone = st.ended;
            if st.released {
                self.close_released(&mut st);
            } else if !st.ended {
                st.carried = Some(carried.managed.clone());
                for f in std::mem::take(&mut st.after_login) {
                    carried.managed.send(&f);
                }
            }
            st.after_login.clear();
            gone
        };
        if gone {
            // The client went while the file was written: its channel closes as its leaving would close it.
            carried.managed.close();
            return Ok(false);
        }
        self.tunnel.log(&format!("{} on world {}", name, world.world));
        Ok(true)
    }

    /// A world's frame for the client, in order; held until the login's answer is written.
    fn to_client(&self, f: Vec<u8>) {
        let mut st = self.st.locked();
        if !st.answered {
            st.early.push(f);
        } else {
            self.conn.write(f);
        }
    }

    /// The world ended the channel: every frame it sent before goes to the client, then the connection closes.
    fn release(&self) {
        let mut st = self.st.locked();
        st.released = true;
        st.carried = None;
        st.between_links.clear();
        st.between = false;
        if st.answered {
            self.close_released(&mut st);
        }
    }

    fn close_released(&self, st: &mut St) {
        st.free_channel = Some(self.conn.close_after_writes_within(FREE_CHANNEL));
    }

    /// The client let go: its channel closed, as its leaving would close it, and its connection at once.
    pub fn end(&self) {
        let c = {
            let mut st = self.st.locked();
            st.ended = true;
            st.gate.cancel();
            st.carried.take()
        };
        if let Some(c) = c {
            c.close();
        }
        if !self.conn.closing() {
            self.conn.close();
        }
    }
}

struct ChannelListener {
    session: std::sync::Weak<Session>,
}

impl Listener for ChannelListener {
    fn lost(&self) {
        let Some(s) = self.session.upgrade() else { return };
        // The frame the server had begun never ends; the reattached channel's bytes start a frame.
        if let Some(o) = s.outbound.locked().as_mut() {
            o.discard_partial();
        }
        s.st.locked().between = true;
    }

    fn reattached(&self, _c: &Arc<Channel>) {
        let Some(s) = self.session.upgrade() else { return };
        let (name, world) = {
            let st = s.st.locked();
            (st.login.as_ref().map(|l| usernames::sanitize(&l.username)).unwrap_or_default(), s.world.locked().clone())
        };
        s.tunnel.log(&format!("{} on world {} again", name, world.map(|w| w.world).unwrap_or(0)));
        let mut st = s.st.locked();
        // What the client sent meanwhile goes now, late, as a stalled socket's bytes reach the world.
        if let Some(c) = st.carried.clone() {
            for f in std::mem::take(&mut st.between_links) {
                c.send(&f);
            }
        }
        st.between_links.clear();
        st.between_bytes = 0;
        st.between = false;
    }

    fn ended(&self, _why: End, _error: Option<LinkErr>) {
        if let Some(s) = self.session.upgrade() {
            s.release();
        }
    }
}
