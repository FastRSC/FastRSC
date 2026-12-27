//! Two realms in one process, each on a link of its own that a test plays as its JVM, stepping its world: a user's bots
//! on both read one `bot.userMemory`, and one realm's link lost leaves the other's bots ticking. Over a byte stream, as
//! fastrsc-hosted's are, and over values, as an engine's in its server's process are: the engine says the same to the
//! same, message for message.

use super::*;
use crate::data::Placement;
use crate::link::In;
use crate::link::world::Section;
use crate::link::world::{HITS, MOVE, NEW, Player, PlayerRec, SNAPSHOT, SPRITE, STATE, TILE};
use crate::link::{
    BOTS, COMMAND, COMMANDS, Control, IN_WORLD, LOGIN_OK, MEMORY, OPEN, OPENED, Out, PROGRAM, PROTOCOL, RUN, Record,
    STORE_BOT, STORE_END, TICK, WELCOME, frame,
};
use fastrsc_engine_link::wire::{ServerEnd, Trusted};
use std::collections::VecDeque;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::Sender;

/// A realm of an open 64 by 64 map, Kimchi's defs or Radium's.
fn open_realm(kimchi: bool) -> &'static Realm<'static> {
    let (w, h) = (64u32, 64u32);
    let n = (w * h) as usize;
    let mut steps = vec![0u8; n];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            for d in 0..8 {
                let (nx, ny) = (x + crate::walker::world::DX[d], y + crate::walker::world::DY[d]);
                if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                    steps[(y as u32 * w + x as u32) as usize] |= 1 << d;
                }
            }
        }
    }
    let input = bot_inputs::Input {
        width: w,
        height: h,
        floor_height: h,
        steps: steps.clone(),
        reach: steps.repeat(3),
        mask: vec![0; n],
        loc_mask: vec![0; n],
        ..Default::default()
    };
    let world = crate::walker::of_input(input);
    let defs = Defs::load(include_str!("../../../../web/frontend/src/lab/bots/gamedata/defs.ts"), kimchi);
    let place = Placement::parse("version\t3\nrules\t640\t1\t0\t0\t0\t120\t648\t500\t1\t0\n").expect("a placement");
    Box::leak(Box::new(Realm::new(world, defs, place)))
}

fn ir(src: &str) -> String {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".into(), format!("export const scriptConfig: ScriptConfig = {{}};\n{src}"));
    bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|e| panic!("{e:?}")).ir_json()
}

/// A JVM's end of a link: a byte stream on the link's wire, or the messages as values.
enum End {
    Stream { to: UnixStream, from: UnixStream, wire: ServerEnd, read: VecDeque<(u8, Vec<u8>)> },
    Values { to: Sender<FromServer>, from: Receiver<ToServer> },
}

/// A realm's JVM as the test plays it: one world, stepped. What the engine said, each message's frame, in `said`.
struct Jvm {
    end: End,
    world: u16,
    /// Each seat's player's index and name in the world.
    seated: Vec<(u32, String)>,
    said: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Jvm {
    fn send(&mut self, kind: u8, body: &Out) {
        match &mut self.end {
            End::Stream { to, wire, .. } => {
                let mut b = Vec::new();
                wire.write(kind, &body.0, &mut b);
                to.write_all(&b).expect("the engine reads");
            }
            End::Values { to, .. } => {
                to.send(FromServer::decode(kind, &body.0).expect("a message")).expect("the engine reads");
            }
        }
    }

    /// The engine's next frame: its kind and body.
    fn next(&mut self) -> (u8, Vec<u8>) {
        let f = match &mut self.end {
            End::Stream { from, wire, read, .. } => {
                let mut buf = [0u8; 1 << 16];
                loop {
                    if let Some(f) = read.pop_front() {
                        break f;
                    }
                    let n = from.read(&mut buf).expect("the engine answers within its time");
                    assert!(n > 0, "the engine closed its link");
                    wire.feed(&buf[..n], &mut |kind, body| read.push_back((kind, body))).expect("the engine's wire");
                }
            }
            End::Values { from, .. } => {
                let m =
                    from.recv_timeout(std::time::Duration::from_secs(30)).expect("the engine answers within its time");
                let b = m.encode();
                (b[4], b[5..].to_vec())
            }
        };
        self.said.lock().unwrap().push(frame(f.0, &f.1));
        f
    }

    /// The entries of the engine's COMMANDS frame of the world: each one's kind, seat and body.
    fn answer(&mut self) -> Vec<(u8, u32, Vec<u8>)> {
        let (kind, body) = self.next();
        assert_eq!(kind, COMMANDS, "a COMMANDS frame");
        let mut i = In::new(&body);
        assert_eq!(i.u16().expect("a world"), self.world);
        i.u32().expect("a join");
        let mut entries = Vec::new();
        for _ in 0..i.u32().expect("a count") {
            let (kind, seat) = (i.u8().expect("a kind"), i.u32().expect("a seat"));
            let len = i.u16().expect("a length") as usize;
            entries.push((kind, seat, i.bytes(len).expect("a body").to_vec()));
        }
        entries
    }

    fn start(end: End, world: u16, tick_ms: u32) -> Jvm {
        let mut j = Jvm { end, world, seated: Vec::new(), said: Arc::default() };
        assert_eq!(j.next().0, crate::link::HELLO);
        let mut o = Out::default();
        o.u16(PROTOCOL).u16(1).u16(world).u32(tick_ms).u32(1);
        j.send(WELCOME, &o);
        assert!(j.answer().is_empty(), "the WELCOME answered");
        j
    }

    /// Bot `bot` of `user` playing `character` to run `src`.
    fn run(&mut self, bot: u64, user: &str, character: &str, src: &str) {
        let (ir, sha) = (ir(src), [bot as u8; 32]);
        let mut o = Out::default();
        o.u16(self.world).u16(2);
        o.u8(PROGRAM).bytes(&sha).u32(ir.len() as u32).bytes(ir.as_bytes());
        o.u8(RUN).u64(bot).str(user).str(character).str("a token").bytes(&sha).u16(0);
        self.send(BOTS, &o);
    }

    /// Tick `n` of the world, the seats' players in it with `records`, `controls` given: the engine's answer.
    fn tick(&mut self, n: u32, records: &[(u32, Vec<u8>)], controls: &[Control]) -> Vec<(u8, u32, Vec<u8>)> {
        let mut o = Out::default();
        o.u16(self.world).u32(n).u16(self.seated.len() as u16);
        for (seat, _) in &self.seated {
            let r = records.iter().find(|r| r.0 == *seat).map_or(&[][..], |r| &r.1[..]);
            o.u32(*seat).u8(IN_WORLD).u16(*seat as u16).u16(10).u16(10).u32(r.len() as u32).bytes(r);
        }
        o.u16(controls.len() as u16);
        for c in controls {
            o.u8(c.kind).u32(c.seat).u8(c.code);
        }
        let players = self
            .seated
            .iter()
            .map(|(seat, name)| PlayerRec {
                index: *seat as u16,
                parts: NEW | TILE | SPRITE | STATE | HITS | MOVE,
                p: Player { name: name.clone(), x: 10, y: 10, combat: 3, ..Player::default() },
            })
            .collect();
        Section { kind: SNAPSHOT, base: 0, game_time: n as u64, players, ..Section::default() }.write(&mut o);
        self.send(TICK, &o);
        self.answer()
    }

    /// The bots' seats opened at tick `n`, logged in and their memory sent at `n + 1`.
    fn log_in(&mut self, n: u32, characters: &[&str]) {
        let mut opened: Vec<(u32, String)> = (self.tick(n, &[], &[]).into_iter())
            .filter(|e| e.0 == OPEN)
            .map(|e| (e.1, In::new(&e.2).str().expect("a character")))
            .collect();
        opened.sort_by_key(|(_, c)| characters.iter().position(|w| w == c).expect("a bot's character"));
        assert_eq!(opened.len(), characters.len(), "each bot's seat opened");
        let opened: Vec<u32> = opened.iter().map(|o| o.0).collect();
        self.seated = opened.iter().zip(characters).map(|(&s, c)| (s, c.to_string())).collect();
        let end = {
            let mut r = 6u16.to_be_bytes().to_vec();
            r.extend_from_slice(&[Record::MEMORY, STORE_END, 0, 1]);
            r
        };
        let records: Vec<(u32, Vec<u8>)> = opened.iter().map(|&s| (s, end.clone())).collect();
        let controls: Vec<Control> =
            opened.iter().map(|&seat| Control { kind: OPENED, seat, code: LOGIN_OK }).collect();
        self.tick(n + 1, &records, &controls);
    }
}

/// An engine's end of a link, and the JVM's: a socket pair, or a pair of channels of messages.
fn link(values: bool) -> (Connection, End) {
    if values {
        let (to_engine, engine_reads) = channel::<FromServer>();
        let (engine_says, from_engine) = channel::<ToServer>();
        engine_says.send(crate::link::hello()).expect("the JVM's end");
        let engine = Connection {
            read: Box::new(move || engine_reads.recv().map_err(|_| "the server closed the link".to_string())),
            send: Box::new(move |m| engine_says.send(m).map_err(|_| "the server is gone".to_string())),
            close: Box::new(|| {}),
        };
        return (engine, End::Values { to: to_engine, from: from_engine });
    }
    let (engine, jvm) = UnixStream::pair().expect("a socket pair");
    jvm.set_read_timeout(Some(std::time::Duration::from_secs(30))).expect("a time-out");
    let link = Stream::open(engine.try_clone().expect("a clone"), engine.try_clone().expect("a clone")).expect("HELLO");
    let engine = Connection::of_stream(link, engine, Box::new(|| {}));
    let wire = ServerEnd::new(Trusted::grant());
    (engine, End::Stream { to: jvm.try_clone().expect("a clone"), from: jvm, wire, read: VecDeque::new() })
}

#[test]
fn over_values_the_engine_says_what_it_says_over_a_stream() {
    let (stream, values) = (two_realms(false), two_realms(true));
    assert_eq!(stream.len(), values.len(), "as many messages");
    for (i, (a, b)) in stream.iter().zip(&values).enumerate() {
        assert_eq!(a, b, "message {i}");
    }
}

/// The two realms' run on links of a kind: what the engine said on each, Radium's then Kimchi's.
fn two_realms(values: bool) -> Vec<Vec<u8>> {
    let a = Settings { command: "run".into(), stdio: true, ticks: 300, ..Settings::default() };
    let shared = Arc::new(Shared {
        users: Arc::new(Users::for_process()),
        sleep_words: None,
        programs: Programs::default(),
        // One worker: two would open their users' seats in whichever order they come to them, which no link decides.
        pool: Pool::new(1, 0),
    });
    let (radium, kimchi) = (open_realm(false), open_realm(true));
    let run = |name: &'static str, realm: &'static Realm<'static>, link: Connection| {
        let (a, shared) = (&a, shared.clone());
        move || drive(a, name, link, Vec::new(), realm, &shared)
    };
    let said = std::thread::scope(|s| {
        let (r_engine, r_jvm) = link(values);
        let (k_engine, k_jvm) = link(values);
        let r_run = s.spawn(run("radium", radium, r_engine));
        let k_run = s.spawn(run("kimchi", kimchi, k_engine));
        let mut r = Jvm::start(r_jvm, 1, 640);
        let mut k = Jvm::start(k_jvm, 1001, 430);
        // The user's bot on Radium writes their memory each tick; theirs on Kimchi logs out once it reads it there. Another
        // user's on Kimchi counts its ticks in its own memory.
        r.run(
            1,
            "u7",
            "ann",
            "export function onTick(): Action { bot.userMemory.set(\"from\", \"radium\"); return idle(); }",
        );
        k.run(
            2,
            "u7",
            "bob",
            "export function onTick(): Action { return bot.userMemory.get(\"from\") === \"radium\" ? bot.logout() : idle(); }",
        );
        k.run(
            3,
            "u8",
            "cat",
            "export function onTick(): Action { bot.memory.n = (bot.memory.n ?? 0) + 1; return idle(); }",
        );
        r.log_in(1, &["ann"]);
        k.log_in(1, &["bob", "cat"]);
        let (bob, cat) = (k.seated[0].0, k.seated[1].0);
        let mut logged_out = None;
        for n in 3..12 {
            r.tick(n, &[], &[]);
            let e = k.tick(n, &[], &[]);
            if logged_out.is_none()
                && e.iter().any(|e| e.0 == COMMAND && e.1 == bob && e.2[0] == crate::link::Command::LOGOUT)
            {
                logged_out = Some(n);
            }
        }
        assert!(logged_out.is_some(), "the user's bot on Kimchi read what theirs on Radium wrote");

        // Radium's link lost: its run ends so, and Kimchi's bot runs each tick on.
        let mut said = std::mem::take(&mut *r.said.lock().unwrap());
        drop(r);
        match r_run.join().expect("Radium's run") {
            Ok(Ended::Lost(..)) => {}
            Ok(Ended::Done) => panic!("Radium's run ended as done"),
            Err(e) => panic!("Radium's run failed: {e}"),
        }
        for n in 12..20 {
            let e = k.tick(n, &[], &[]);
            assert!(
                e.iter().any(|e| e.0 == MEMORY && e.1 == cat && e.2[0] == STORE_BOT),
                "tick {n}: Kimchi's bot ran, saving its count"
            );
        }
        said.append(&mut k.said.lock().unwrap());
        drop(k);
        assert!(matches!(k_run.join().expect("Kimchi's run"), Ok(Ended::Lost(..))));
        said
    });
    assert!(shared.users.is_empty(), "every fleet gone, no user held");
    said
}
