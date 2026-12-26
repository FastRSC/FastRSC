//! `Client`: one player on the custom client's protocol, on a thread of its own: it logs in, then reads what the
//! server sends into its [`View`] and, once a tick (on each player update), lets its activity act on it. A login
//! refused or left unanswered (past the login executor's cap) is tried again; a connection lost logs in again.

use crate::act::{self, Act};
use crate::mix::Plan;
use crate::population::{self, Population};
use crate::props;
use crate::view::View;
use crate::wire;
use fastrsc_java::SplittableRandom;
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// What other clients read of this one: whether it is online, and its server index while it is, for a trading
/// partner to find it by.
pub struct Shared {
    pub online: AtomicBool,
    pub server_index: AtomicI32,
}

pub struct Client {
    pop: Arc<Population>,
    pub name: String,
    pub number: i32,
    pub plan: Plan,
    random: SplittableRandom,
    sampled: bool,
    /// `-Dload.trace=<account numbers>`: those clients print what they parse and send.
    traced: bool,
    view: View,
    pub shared: Arc<Shared>,
    levels: Vec<i32>,
}

/// `System.nanoTime()`: nanoseconds from a fixed point.
pub fn nano_time() -> i64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as i64
}

fn ms(ms: i64) -> i64 {
    ms * 1_000_000
}

/// How a connection ended: closed or silent (logs in again), or anything else (an error).
fn closed_or_silent(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::UnexpectedEof | ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

fn timed_out(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

/// What an activity sends through, and what it may read of its client.
pub struct Ctx<'a> {
    pub pop: &'a Population,
    pub view: &'a mut View,
    pub r: &'a mut SplittableRandom,
    pub plan: &'a Plan,
    pub number: i32,
    levels: &'a [i32],
    out: &'a mut dyn Write,
    name: &'a str,
    traced: bool,
    /// The activity's label as of this tick, for the trace.
    pub label: String,
    /// The activity the client takes from the next tick on ([`Act::lost`]).
    pub replacement: Option<Act>,
    /// Whether the client's activity is (or is about to be) standing about.
    pub act_is_idle: bool,
}

impl<'a> Ctx<'a> {
    /// A context for a client other than [`Client`] (the stress client's), writing its frames into `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pop: &'a Population,
        view: &'a mut View,
        r: &'a mut SplittableRandom,
        plan: &'a Plan,
        number: i32,
        levels: &'a [i32],
        out: &'a mut dyn Write,
        name: &'a str,
        idle: bool,
    ) -> Ctx<'a> {
        Ctx {
            pop,
            view,
            r,
            plan,
            number,
            levels,
            out,
            name,
            traced: false,
            label: String::new(),
            replacement: None,
            act_is_idle: idle,
        }
    }

    /// The account's level in a skill, as seeded.
    pub fn level(&self, skill: &str) -> i32 {
        let i = self.pop.rules.skills.index(skill);
        if i < 0 { 1 } else { self.levels[i as usize] }
    }

    pub fn send(&mut self, opcode: i32, payload: &[u8]) -> io::Result<()> {
        if self.traced && opcode != wire::HEARTBEAT {
            let hex: String = payload.iter().map(|b| format!("{b:02x}")).collect();
            println!(
                "{} t{} @{},{} send {} {} [{}, npcs {}]",
                self.name, self.view.tick, self.view.x, self.view.y, opcode, hex, self.label, self.view.npc_count
            );
        }
        self.out.write_all(&wire::frame(opcode, payload))?;
        self.pop.sent.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    pub fn traced(&self) -> bool {
        self.traced
    }
}

impl Client {
    pub fn new(pop: &Arc<Population>, name: &str, number: i32, plan: Plan, levels: Vec<i32>, seed: i64) -> Client {
        let traced = fastrsc_java::regex::split(&props::get("load.trace", ""), ",", 0)
            .expect("a split")
            .contains(&number.to_string().as_str());
        Client {
            pop: pop.clone(),
            name: name.to_string(),
            number,
            plan,
            random: SplittableRandom::new(seed),
            sampled: number % population::sample() == 0,
            traced,
            view: View::new(pop.rules.stackable.clone(), pop.rules.notes),
            shared: Arc::new(Shared { online: AtomicBool::new(false), server_index: AtomicI32::new(-1) }),
            levels,
        }
    }

    fn connect(&self) -> io::Result<TcpStream> {
        let addrs: Vec<SocketAddr> = (self.pop.host.as_str(), self.pop.port).to_socket_addrs()?.collect();
        let mut last = io::Error::new(ErrorKind::NotFound, "no address");
        for addr in addrs {
            let socket = socket2::Socket::new(socket2::Domain::for_address(addr), socket2::Type::STREAM, None)?;
            if let Some(net) = &self.pop.local_net {
                let local: std::net::IpAddr = format!("{}.{}.{}", net, self.number / 250, self.number % 250 + 1)
                    .parse()
                    .map_err(io::Error::other)?;
                socket.bind(&SocketAddr::new(local, 0).into())?;
            }
            match socket.connect(&addr.into()) {
                Ok(()) => return Ok(socket.into()),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn run(mut self) {
        while !self.pop.stopping() {
            match self.session() {
                Ok(Session::Again) => continue,
                Ok(Session::Over) => return,
                Ok(Session::Pause) => {}
                Err(_) => {
                    self.pop.errors.fetch_add(1, Ordering::SeqCst);
                }
            }
            let pause = 1000 + self.random.next_int_bound(2000);
            std::thread::sleep(Duration::from_millis(pause as u64));
        }
    }

    /// One connection: its login, and its play once logged in.
    fn session(&mut self) -> io::Result<Session> {
        let socket = self.connect()?;
        socket.set_nodelay(true)?;
        // Long enough for a login executor behind on its queue: a client that gives up and tries again only adds to
        // it.
        socket.set_read_timeout(Some(Duration::from_millis(30_000)))?;
        let mut input = BufReader::with_capacity(4096, socket.try_clone()?);
        let mut out = BufWriter::with_capacity(512, socket.try_clone()?);
        let mut session_id = [0u8; 4];
        input.read_exact(&mut session_id)?;
        let asked = nano_time();
        let pop = self.pop.clone();
        out.write_all(&wire::login(
            &self.name,
            &pop.password,
            pop.client_version,
            &pop.exponent,
            &pop.modulus,
            &pop.rules.limitations,
        ))?;
        out.flush()?;
        let mut one = [0u8; 1];
        let response = match input.read(&mut one) {
            Ok(0) => -1,
            Ok(_) => i32::from(one[0]),
            Err(e) if timed_out(&e) => {
                pop.unanswered.fetch_add(1, Ordering::SeqCst);
                return Ok(Session::Again);
            }
            Err(e) => return Err(e),
        };
        if response < 0 || (response & 0x40) == 0 {
            pop.refused(response);
            let pause = 2000 + self.random.next_int_bound(2000);
            std::thread::sleep(Duration::from_millis(pause as u64));
            return Ok(Session::Again);
        }
        pop.logged_in(nano_time() - asked);
        socket.set_read_timeout(Some(Duration::from_millis(120_000)))?;
        self.shared.online.store(true, Ordering::SeqCst);
        let played = self.play(&mut input, &mut out);
        self.shared.online.store(false, Ordering::SeqCst);
        self.shared.server_index.store(-1, Ordering::SeqCst);
        match played {
            Ok(()) => {}
            Err(e) if closed_or_silent(&e) => {}
            Err(e) => return Err(e),
        }
        if pop.stopping() {
            return Ok(Session::Over);
        }
        pop.disconnects.fetch_add(1, Ordering::SeqCst);
        Ok(Session::Pause)
    }

    /// Frames until the connection closes or the population stops: each parsed into the view, an act per tick.
    fn play(&mut self, input: &mut BufReader<TcpStream>, out: &mut BufWriter<TcpStream>) -> io::Result<()> {
        let mut buf = vec![0u8; 1024];
        let now = nano_time();
        let mut timers = Timers {
            next_chat: now + ms(i64::from(self.random.next_int_range(5_000, 60_000))),
            next_beat: now + ms(5000),
            next_style: 0,
        };
        timers.next_style = now + ms(i64::from(self.random.next_int_range(30_000, 300_000)));
        let pop = self.pop.clone();
        let mut act = {
            let mut ctx = self.ctx(&pop, out, String::new(), false);
            Act::of(&mut ctx)
        };
        let mut logging_out = false;
        loop {
            let mut head = [0u8; 3];
            input.read_exact(&mut head[..2])?;
            let length = i32::from(u16::from_be_bytes([head[0], head[1]]));
            if length < 3 {
                return Err(io::Error::other(format!("frame length {length}")));
            }
            let body = length - 2;
            input.read_exact(&mut head[2..3])?;
            let opcode = i32::from(head[2]);
            let payload = (body - 1) as usize;
            pop.bytes_in.fetch_add(i64::from(length), Ordering::SeqCst);
            if parsed(opcode) {
                if buf.len() < payload {
                    buf = vec![0u8; payload.max(buf.len() * 2)];
                }
                input.read_exact(&mut buf[..payload])?;
                self.view.frame(opcode, &buf, 0, payload);
                if self.traced && opcode != 191 && opcode != 79 {
                    println!(
                        "{} t{} @{},{} recv {} ({} B){}",
                        self.name,
                        self.view.tick,
                        self.view.x,
                        self.view.y,
                        opcode,
                        payload,
                        if opcode == 131 { format!(" {}", self.view.message) } else { String::new() }
                    );
                }
                if opcode == 25 {
                    self.shared.server_index.store(self.view.index, Ordering::SeqCst);
                } else if opcode == 131 {
                    let message = self.view.message.clone();
                    let label = act.label(&self.plan);
                    {
                        let mut ctx = self.ctx(&pop, out, label.clone(), act.is_idle());
                        act.heard(&mut ctx, &message);
                    }
                    if self.sampled {
                        let text = if self.view.message_type == 6 && self.view.message.is_empty() {
                            "(trade request)".to_string()
                        } else {
                            self.view.message.clone()
                        };
                        pop.message(&format!("{label}: {text}"));
                    }
                } else if opcode == 191 && !logging_out {
                    if pop.stopping() {
                        let label = act.label(&self.plan);
                        let mut ctx = self.ctx(&pop, out, label, act.is_idle());
                        ctx.send(wire::LOGOUT, &[])?;
                        logging_out = true;
                    } else {
                        self.tick(&pop, out, &mut act, &mut timers)?;
                    }
                    out.flush()?;
                } else if opcode == 4 {
                    return Ok(());
                }
            } else {
                io::copy(&mut input.by_ref().take(payload as u64), &mut io::sink()).and_then(|n| {
                    if n < payload as u64 { Err(io::Error::from(ErrorKind::UnexpectedEof)) } else { Ok(()) }
                })?;
            }
        }
    }

    fn ctx<'a>(
        &'a mut self,
        pop: &'a Population,
        out: &'a mut BufWriter<TcpStream>,
        label: String,
        idle: bool,
    ) -> Ctx<'a> {
        Ctx {
            pop,
            view: &mut self.view,
            r: &mut self.random,
            plan: &self.plan,
            number: self.number,
            levels: &self.levels,
            out,
            name: &self.name,
            traced: self.traced,
            label,
            replacement: None,
            act_is_idle: idle,
        }
    }

    fn tick(
        &mut self,
        pop: &Population,
        out: &mut BufWriter<TcpStream>,
        act: &mut Act,
        t: &mut Timers,
    ) -> io::Result<()> {
        if !self.view.placed {
            return Ok(());
        }
        let now = nano_time();
        pop.in_view[self.view.in_view as usize].fetch_add(1, Ordering::SeqCst);
        let label = if self.traced { act.label(&self.plan) } else { String::new() };
        let mut ctx = self.ctx(pop, out, label, act.is_idle());
        if pop.still() {
            return beat(&mut ctx, now, t);
        }
        let done = act.tick(&mut ctx);
        if let Some(next) = ctx.replacement.take() {
            *act = next;
            if ctx.traced {
                ctx.label = act.label(ctx.plan);
            }
        }
        done?;
        if now >= t.next_chat {
            let line = act::LINES[ctx.r.next_int_bound(act::LINES.len() as i32) as usize];
            let chat = fastrsc_server::protocol::chat_cipher::encode(line).expect("a chat line the cipher encodes");
            ctx.send(wire::CHAT, &chat)?;
            pop.did("chat");
            t.next_chat = now + ms(i64::from(ctx.r.next_int_range(30_000, 120_000)));
        }
        if now >= t.next_style {
            let style = ctx.r.next_int_bound(4) as u8;
            ctx.send(wire::COMBAT_STYLE, &[style])?;
            t.next_style = now + ms(i64::from(ctx.r.next_int_range(120_000, 600_000)));
        }
        beat(&mut ctx, now, t)
    }
}

enum Session {
    /// Straight to another login.
    Again,
    /// Another login after a pause.
    Pause,
    /// The population stopped.
    Over,
}

struct Timers {
    next_chat: i64,
    next_beat: i64,
    next_style: i64,
}

fn beat(ctx: &mut Ctx, now: i64, t: &mut Timers) -> io::Result<()> {
    if now >= t.next_beat {
        ctx.send(wire::HEARTBEAT, &[])?;
        t.next_beat = now + ms(5000);
    }
    Ok(())
}

/// Whether the view reads the frames of `opcode`; the rest are skipped unread.
pub fn parsed(opcode: i32) -> bool {
    matches!(
        opcode,
        4 | 25
            | 191
            | 79
            | 99
            | 53
            | 90
            | 123
            | 156
            | 159
            | 245
            | 252
            | 42
            | 203
            | 101
            | 137
            | 92
            | 97
            | 20
            | 128
            | 83
            | 117
            | 84
            | 131
    )
}
