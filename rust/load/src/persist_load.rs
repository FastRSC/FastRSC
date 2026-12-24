//! `PersistLoad`: the persistence bench's players: [`Client`](crate::client::Client)'s walk, chat, combat style and
//! heartbeat on the custom client's protocol, each on a thread of its own with a second one draining what the server
//! sends, with every login's latency kept (from the login packet to the answer) and an administrator's command.

use crate::client::nano_time;
use crate::wire;
use fastrsc_java::SplittableRandom;
use num_bigint::BigUint;
use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub struct PersistLoad {
    pub host: String,
    pub port: u16,
    pub password: String,
    pub client_version: i32,
    pub exponent: BigUint,
    pub modulus: BigUint,
    pub bytes_in: AtomicI64,
    pub unanswered: AtomicI64,
    pub disconnects: AtomicI64,
    pub errors: AtomicI64,
    /// Each login answered with success: {wall ms at the answer, nanos from the login packet}.
    pub logins: Mutex<Vec<[i64; 2]>>,
    /// Each login left unanswered: {wall ms at the time-out, ms since this player's last logout request, or -1}.
    pub timeouts: Mutex<Vec<[i64; 2]>>,
    refusals: Mutex<BTreeMap<i32, i64>>,
    players: Mutex<Vec<Arc<Player>>>,
    running: Mutex<usize>,
    finished: Condvar,
    stopping: AtomicBool,
}

/// One player: what the bench reads and sets of it while its thread plays.
pub struct Player {
    pub name: String,
    home_x: i32,
    home_y: i32,
    seed: i64,
    pub online: AtomicBool,
    /// A command to send once online, then cleared.
    pub command: Mutex<Option<String>>,
    /// Log out (the logout request, 102) and in again.
    pub relog: AtomicBool,
}

const LINES: [&str; 10] = [
    "hello",
    "selling lobsters",
    "anyone for a duel",
    "buying iron ore",
    "lol",
    "where is the bank",
    "nice weather",
    "level up!",
    "trade me",
    "brb",
];

/// `System.currentTimeMillis()`.
pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn ms(ms: i64) -> i64 {
    ms * 1_000_000
}

fn sleep_ms(ms: i64) {
    std::thread::sleep(Duration::from_millis(ms.max(0) as u64));
}

fn timed_out(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

/// What a player does after a connection: log in again at once, pause first, or end.
enum Next {
    Again,
    Pause,
    Stop,
}

impl PersistLoad {
    pub fn new(
        host: &str,
        port: u16,
        password: &str,
        client_version: i32,
        exponent: BigUint,
        modulus: BigUint,
    ) -> Arc<PersistLoad> {
        Arc::new(PersistLoad {
            host: host.to_string(),
            port,
            password: password.to_string(),
            client_version,
            exponent,
            modulus,
            bytes_in: AtomicI64::new(0),
            unanswered: AtomicI64::new(0),
            disconnects: AtomicI64::new(0),
            errors: AtomicI64::new(0),
            logins: Mutex::new(Vec::new()),
            timeouts: Mutex::new(Vec::new()),
            refusals: Mutex::new(BTreeMap::new()),
            players: Mutex::new(Vec::new()),
            running: Mutex::new(0),
            finished: Condvar::new(),
            stopping: AtomicBool::new(false),
        })
    }

    pub fn refusals(&self) -> BTreeMap<i32, i64> {
        self.refusals.lock().expect("refusals").clone()
    }

    pub fn started(&self) -> usize {
        self.players.lock().expect("players").len()
    }

    pub fn online(&self) -> i32 {
        self.players.lock().expect("players").iter().filter(|p| p.online.load(Ordering::SeqCst)).count() as i32
    }

    fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    pub fn add(self: &Arc<PersistLoad>, name: &str, home_x: i32, home_y: i32, seed: i64) -> Arc<Player> {
        let p = Arc::new(Player {
            name: name.to_string(),
            home_x,
            home_y,
            seed,
            online: AtomicBool::new(false),
            command: Mutex::new(None),
            relog: AtomicBool::new(false),
        });
        let mut players = self.players.lock().expect("players");
        players.push(p.clone());
        *self.running.lock().expect("running") += 1;
        let load = self.clone();
        let player = p.clone();
        std::thread::Builder::new()
            .name(format!("player {}", players.len()))
            .stack_size(256 * 1024)
            .spawn(move || {
                load.run(&player);
                *load.running.lock().expect("running") -= 1;
                load.finished.notify_all();
            })
            .expect("a player thread");
        p
    }

    /// One player online, at random, logs out and in again.
    pub fn relog_random(&self, r: &mut SplittableRandom) {
        let players = self.players.lock().expect("players");
        let mut tries = 0;
        while tries < 20 && !players.is_empty() {
            let p = &players[r.next_int_bound(players.len() as i32) as usize];
            if p.online.load(Ordering::SeqCst)
                && p.command.lock().expect("command").is_none()
                && !p.name.ends_with("admin")
            {
                p.relog.store(true, Ordering::SeqCst);
                return;
            }
            tries += 1;
        }
    }

    /// Stops every player without logging out: the server sees its connections close.
    pub fn abandon(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    /// Asks every player to log out, and waits up to `millis` for them.
    pub fn stop(&self, millis: u64) {
        self.stopping.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_millis(millis);
        let mut running = self.running.lock().expect("running");
        while *running > 0 {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            running = self.finished.wait_timeout(running, deadline - now).expect("running").0;
        }
    }

    fn run(self: &Arc<PersistLoad>, p: &Arc<Player>) {
        let mut random = SplittableRandom::new(p.seed);
        let mut last_logout: i64 = -1;
        while !self.stopping() {
            match self.connection(p, &mut random, &mut last_logout) {
                Next::Again => continue,
                Next::Stop => return,
                Next::Pause => {}
            }
            sleep_ms(i64::from(1000 + random.next_int_bound(2000)));
        }
    }

    /// One connection: its login, and play while it lasts. The socket is closed at its end, which ends its reader.
    fn connection(
        self: &Arc<PersistLoad>,
        p: &Arc<Player>,
        random: &mut SplittableRandom,
        last_logout: &mut i64,
    ) -> Next {
        let socket = match TcpStream::connect((self.host.as_str(), self.port)) {
            Ok(s) => s,
            Err(_) => {
                self.errors.fetch_add(1, Ordering::SeqCst);
                return Next::Pause;
            }
        };
        let done = self.session(&socket, p, random, last_logout);
        let _ = socket.shutdown(Shutdown::Both);
        match done {
            Ok(next) => next,
            Err(_) => {
                self.errors.fetch_add(1, Ordering::SeqCst);
                Next::Pause
            }
        }
    }

    fn session(
        self: &Arc<PersistLoad>,
        socket: &TcpStream,
        p: &Arc<Player>,
        random: &mut SplittableRandom,
        last_logout: &mut i64,
    ) -> io::Result<Next> {
        socket.set_nodelay(true)?;
        socket.set_read_timeout(Some(Duration::from_millis(30_000)))?;
        let mut o = socket;
        let mut head = [0u8; 4];
        o.read_exact(&mut head)?;
        let asked = nano_time();
        o.write_all(&wire::login_without_limits(
            &p.name,
            &self.password,
            self.client_version,
            &self.exponent,
            &self.modulus,
        ))?;
        o.flush()?;
        let mut one = [0u8; 1];
        let response = match o.read(&mut one) {
            Ok(0) => -1,
            Ok(_) => i32::from(one[0]),
            Err(e) if timed_out(&e) => {
                self.unanswered.fetch_add(1, Ordering::SeqCst);
                let now = now_millis();
                self.timeouts
                    .lock()
                    .expect("timeouts")
                    .push([now, if *last_logout < 0 { -1 } else { now - *last_logout }]);
                return Ok(Next::Again);
            }
            Err(e) => return Err(e),
        };
        if response < 0 || (response & 0x40) == 0 {
            *self.refusals.lock().expect("refusals").entry(response).or_insert(0) += 1;
            sleep_ms(i64::from(2000 + random.next_int_bound(2000)));
            return Ok(Next::Again);
        }
        self.logins.lock().expect("logins").push([now_millis(), nano_time() - asked]);
        socket.set_read_timeout(None)?;
        let reader = socket.try_clone()?;
        p.online.store(true, Ordering::SeqCst);
        let load = self.clone();
        let player = p.clone();
        std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(move || load.drain(reader, &player))
            .expect("a reader thread");
        let played = self.play(o, p, random, last_logout);
        p.online.store(false, Ordering::SeqCst);
        played?;
        if self.stopping() {
            return Ok(Next::Stop);
        }
        self.disconnects.fetch_add(1, Ordering::SeqCst);
        Ok(Next::Pause)
    }

    fn drain(&self, mut in_: TcpStream, p: &Player) {
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            match in_.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    self.bytes_in.fetch_add(n as i64, Ordering::SeqCst);
                }
            }
        }
        p.online.store(false, Ordering::SeqCst);
    }

    fn play(&self, o: &TcpStream, p: &Player, random: &mut SplittableRandom, last_logout: &mut i64) -> io::Result<()> {
        let mut now = nano_time();
        let mut walk = now + ms(i64::from(random.next_int_range(1000, 6000)));
        let mut chat = now + ms(i64::from(random.next_int_range(5000, 60_000)));
        let mut style = now + ms(i64::from(random.next_int_range(30_000, 120_000)));
        let mut beat = now + ms(5000);
        while p.online.load(Ordering::SeqCst) && !self.stopping() {
            now = nano_time();
            if p.relog.load(Ordering::SeqCst) {
                p.relog.store(false, Ordering::SeqCst);
                *last_logout = now_millis();
                send(o, wire::LOGOUT, &[])?;
                let until = nano_time() + ms(15_000);
                while p.online.load(Ordering::SeqCst) && nano_time() < until {
                    sleep_ms(50);
                }
                return Ok(());
            }
            let c = p.command.lock().expect("command").take();
            if let Some(c) = c {
                send(o, 38, &wire::latin1(&c))?;
            }
            if now >= walk {
                let x = p.home_x + random.next_int_range(-6, 7);
                let y = p.home_y + random.next_int_range(-6, 7);
                send(o, wire::WALK, &[(x >> 8) as u8, x as u8, (y >> 8) as u8, y as u8])?;
                walk = now + ms(i64::from(random.next_int_range(3000, 8000)));
            }
            if now >= chat {
                let line = LINES[random.next_int_bound(LINES.len() as i32) as usize];
                let encoded =
                    fastrsc_server::protocol::chat_cipher::encode(line).expect("a chat line the cipher encodes");
                send(o, wire::CHAT, &encoded)?;
                chat = now + ms(i64::from(random.next_int_range(30_000, 90_000)));
            }
            if now >= style {
                send(o, wire::COMBAT_STYLE, &[random.next_int_bound(4) as u8])?;
                style = now + ms(i64::from(random.next_int_range(60_000, 180_000)));
            }
            if now >= beat {
                send(o, wire::HEARTBEAT, &[])?;
                beat = now + ms(5000);
            }
            let next = walk.min(chat).min(style.min(beat));
            sleep_ms(1.max(200.min((next - nano_time()) / 1_000_000)));
        }
        Ok(())
    }
}

fn send(mut o: &TcpStream, opcode: i32, payload: &[u8]) -> io::Result<()> {
    o.write_all(&wire::frame(opcode, payload))?;
    o.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_its_length_its_opcode_and_its_payload() {
        assert_eq!(wire::frame(187, &[1, 2, 3, 4]), vec![0, 5, 187, 1, 2, 3, 4]);
        assert_eq!(wire::frame(102, &[]), vec![0, 1, 102]);
        assert_eq!(wire::frame(216, &[7; 300])[..3], [1, 45, 216]);
    }
}
