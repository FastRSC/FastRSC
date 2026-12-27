//! The save pass against the Java server's own (`Logins.runBetweenTicks`, `saveNow`), from the vectors
//! tests/vectors/SaveVectors.java froze: each script of saves, links and hand-overs on a store that answers as the
//! script says, held line by line to what the Java server asked its store and made of each player.

mod support;

use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::countdown::{Countdown, Process};
use fastrsc_server::fault::Kind;
use fastrsc_server::game_server::GameServer;
use fastrsc_server::handoff::Handoff;
use fastrsc_server::login::Logins;
use fastrsc_server::login::bank_pins::BankPins;
use fastrsc_server::login::logins::Cx;
use fastrsc_server::login::pre_login::PreLogin;
use fastrsc_server::model::game_world::Log;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::net::packet_filter::PacketFilter;
use fastrsc_server::persist::character_row::RowRef;
use fastrsc_server::persist::character_store::{Account, Asked, CharacterStore, LoginData, PlayerIps, ToSave};
use fastrsc_server::persist::{Completion, NewCharacter, StoreError};
use fastrsc_server::rng::Streams;
use num_bigint::BigUint;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const PLAYERS: usize = 8;

type Lines = Arc<Mutex<Vec<String>>>;

fn put(lines: &Lines, line: String) {
    lines.lock().unwrap().push(line);
}

/// A log line without what the failure's own text adds, which is the Java exception's.
fn cut(line: &str) -> String {
    for mark in ["if this world dies: ", "once it answers (", "cannot be built: "] {
        if let Some(at) = line.find(mark) {
            return line[..at + mark.len()].to_string();
        }
    }
    line.to_string()
}

struct WorldLog(Lines);

impl Log for WorldLog {
    /// The line without the world's "[name] tick n: ", which an alert carries after its "ALERT ".
    fn line(&self, text: &str) {
        let line = match text.find("] tick ") {
            Some(at) => {
                let rest = &text[at..];
                let said = &rest[rest.find(": ").expect("a world's log line") + 2..];
                format!("{}{said}", if text.starts_with("ALERT ") { "ALERT " } else { "" })
            }
            None => text.to_string(),
        };
        put(&self.0, format!("log {}", cut(&line)));
    }
}

/// A store that answers each save as the script says.
struct Store {
    lines: Lines,
    /// What each player's next save is answered with: none for written.
    failing: Mutex<[Option<String>; PLAYERS]>,
    /// The groups as the store was given them, numbered from 1 in the order first seen.
    groups: Mutex<Vec<i32>>,
    /// Each account's login data as the store answers it, by username: its legacy salt, or `none` or `fail`.
    data: Mutex<BTreeMap<String, String>>,
}

impl CharacterStore for Store {
    fn save_all(&self, rows: Vec<ToSave>) -> Result<Asked, StoreError> {
        let (mut saves, mut durable) = (Vec::new(), Vec::new());
        put(&self.lines, format!("saveAll {}", rows.len()));
        for r in rows {
            let k = (r.row.id - 100) as usize;
            let fail = self.failing.lock().unwrap()[k].take();
            let mut group = 0;
            if r.group != 0 {
                let mut groups = self.groups.lock().unwrap();
                if !groups.contains(&r.group) {
                    groups.push(r.group);
                }
                group = groups.iter().position(|g| *g == r.group).unwrap() + 1;
            }
            let mut keys: Vec<&str> = r.row.cache.keys().map(|k| k.0.as_str()).collect();
            keys.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
            let mut b = format!(
                "  {}{}{} group={group} joint={} x={} cache=[{}] rides=",
                r.row.username,
                if r.release { " release" } else { "" },
                if r.periodic { " periodic" } else { "" },
                r.joint,
                r.row.x,
                keys.join(", ")
            );
            for h in &r.handovers {
                b.push_str(&format!(
                    "{}/{}/{}>{}/{}{}*{}/{} ",
                    h.pass,
                    h.pair & 0xfffff,
                    h.giver,
                    h.taker,
                    h.item,
                    if h.noted { "n" } else { "" },
                    h.amount,
                    h.cause
                ));
            }
            b.push_str(&format!("-> {}", fail.as_deref().unwrap_or("written")));
            put(&self.lines, b);
            let answer = || match fail.as_deref() {
                None => Completion::done(()),
                Some("refused") => Completion::failed(StoreError::IllegalState("refused".to_string())),
                Some("unreachable") => Completion::failed(StoreError::sql("08006", "out of reach")),
                Some(other) => panic!("a failure the script does not name: {other}"),
            };
            saves.push(answer());
            durable.push(answer());
        }
        Ok(Asked { saves, durable })
    }

    fn load(&self, _username: &str) -> Completion<Option<RowRef>> {
        unreachable!()
    }

    fn login_data(&self, username: &str) -> Completion<Option<LoginData>> {
        let data = self.data.lock().unwrap().get(username).cloned().unwrap_or_default();
        match data.as_str() {
            "none" => Completion::done(None),
            "fail" => Completion::failed(StoreError::IllegalState("refused".to_string())),
            salt => Completion::done(Some(LoginData { password: "pw".to_string(), salt: salt.to_string(), banned: 0 })),
        }
    }

    fn create(&self, _n: NewCharacter) -> Completion<RowRef> {
        unreachable!()
    }

    fn registered_since(&self, _ip: &str, _since_sec: i64) -> Completion<i32> {
        unreachable!()
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        unreachable!()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        unreachable!()
    }

    fn save(&self, _row: RowRef) -> Completion<()> {
        unreachable!()
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        unreachable!()
    }

    fn close(&self) {}
}

struct Run {
    world: GameWorld,
    logins: Logins,
    pre: PreLogin,
    countdown: Countdown,
    store: Arc<Store>,
    players: [Option<PlayerId>; PLAYERS],
    lines: Lines,
    /// The bank PIN requests asked and not yet seen processed: each its ticket and its number in the order asked.
    pins: Vec<(i64, usize)>,
    askings: usize,
    pinning: bool,
}

/// A staff command's read of the store (`SqlLane.read`), answered with `text`: its answer logged.
fn read(world: &mut GameWorld, text: String) -> Result<(), fastrsc_server::Fault> {
    let then: fastrsc_server::sql_lane::Then<String> =
        Box::new(|w: &mut GameWorld, got: Result<String, StoreError>| {
            match got {
                Ok(v) => w.log_line(&format!("read {v} null")),
                Err(e) => w.log_line(&format!("read null {e}")),
            }
            Ok(())
        });
    fastrsc_server::sql_lane::read(world, Completion::done(text), "the script's read", then)
}

fn build(conf: &str, lines: &Lines) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let config = loaded.config.clone();
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    world.log_to(Box::new(WorldLog(lines.clone())));
    let store = Arc::new(Store {
        lines: lines.clone(),
        failing: Mutex::default(),
        groups: Mutex::default(),
        data: Mutex::default(),
    });
    let handoff = Handoff::Waiting { contain: |s: &mut GameServer, e, who, what| s.world.contain(e, who, what) };
    let keys = Arc::new(RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32)));
    let logins = Logins::new(&world, store.clone(), handoff, keys, false, 0, 0, 0);
    let pre = PreLogin::new(&world, Vec::new(), PacketFilter::new(config), None);
    let countdown = Countdown::new(Arc::new(Process::default()), Box::new(|_| {}));
    Some(Run {
        world,
        logins,
        pre,
        countdown,
        store,
        players: [None; PLAYERS],
        lines: lines.clone(),
        pins: Vec::new(),
        askings: 0,
        pinning: false,
    })
}

impl Run {
    fn p(&self, k: &str) -> PlayerId {
        self.players[k.parse::<usize>().unwrap()].expect("a player")
    }

    fn dump(&mut self) {
        for id in self.players.into_iter().flatten() {
            let p = self.world.player(id);
            // The joint of a player that has left, its final answered, is nothing's to read.
            let joint = match p.joint {
                None => "-".to_string(),
                Some(_) if p.mob.removed && !p.departing => "-".to_string(),
                Some(j) => {
                    let mut names: Vec<String> = self
                        .world
                        .joints
                        .members(j)
                        .into_iter()
                        .map(|m| self.world.player(m).username.clone())
                        .collect();
                    names.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
                    names.join("+")
                }
            };
            let mut keys: Vec<String> = p.cache.iter().map(|(k, _)| k.to_string()).collect();
            keys.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
            put(
                &self.lines,
                format!(
                    "{} joint={joint} hand={}{}{}{}{}{} committed={} x={} cache=[{}]",
                    p.username,
                    p.handovers.len(),
                    if p.saving { " saving" } else { "" },
                    if p.save_again { " again" } else { "" },
                    if p.durable_save { " durable" } else { "" },
                    if p.mob.removed { " removed" } else { "" },
                    if p.departing { " departing" } else { "" },
                    p.committed_pass,
                    p.mob.x,
                    keys.join(", ")
                ),
            );
        }
        put(&self.lines, format!("pass {} draws {}", self.world.save_pass, self.world.streams.draws()));
        if !self.pinning {
            return;
        }
        // The bank PIN requests: those processed since, each player's attribute, PIN and what it was sent.
        let mut done = "processed".to_string();
        let world = &mut self.world;
        self.pins.retain(|(ticket, n)| {
            let processed = world.bank_pins.processed(*ticket);
            if processed {
                done.push_str(&format!(" {n}"));
            }
            !processed
        });
        put(&self.lines, done);
        for id in self.players.into_iter().flatten() {
            let sent = self.world.player_mut(id).out.take();
            let p = self.world.player(id);
            let entered = p.mob.attributes.get(&"bankpin".to_string()).and_then(|a| a.downcast_ref::<bool>().copied());
            let pin = match p.cache.get("bank_pin") {
                None => "-".to_string(),
                Some(CacheValue::Str(v)) => v.clone(),
                Some(other) => panic!("a bank PIN the script does not keep: {other:?}"),
            };
            put(
                &self.lines,
                format!(
                    "pins {} bankpin={} pin={pin} sent={}",
                    p.username,
                    entered.map_or("null".to_string(), |b| b.to_string()),
                    if sent.is_empty() { "-".to_string() } else { sent.iter().map(|b| format!("{b:02x}")).collect() }
                ),
            );
        }
    }

    fn exec(&mut self, line: &str) {
        let a: Vec<&str> = line.split(' ').collect();
        let int = |s: &str| s.parse::<i32>().unwrap();
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = Player::new(a[2].to_string(), username_to_hash(a[2]), self.world.skills.count(), prayers);
                q.set_database_id(100 + k as i64);
                q.password = Some("pw".to_string());
                q.mob.x = 120 + k as i32;
                q.mob.y = 648;
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(50);
                q.max_level.fill(50);
                q.xp.fill(101_333);
                let p = self.world.make_player(q);
                // Logins.loaded and GameServer.join: the account fenced, the player in the world.
                self.logins.fence.loaded(&self.world, p).expect("not fenced yet");
                self.world.hold_player(p);
                // This test's own hold, to read the player once it has left.
                self.world.hold_player(p);
                self.logins.fence.admitted(&self.world, p).expect("fenced");
                self.players[k] = Some(p);
            }
            "together" => self.world.together(self.p(a[1]), self.p(a[2])),
            "link" => self.world.link(self.p(a[1]), self.p(a[2])),
            "hand" => {
                let giver = self.world.player(self.p(a[1])).database_id();
                let pair = self.world.audit_number();
                self.world.handed_over(giver, self.p(a[2]), int(a[3]), false, i64::from(int(a[4])), "test", pair);
            }
            "pass" => {
                let pair = self.world.audit_number();
                self.world.passed(self.p(a[1]), self.p(a[2]), int(a[3]), false, i64::from(int(a[4])), "test", pair);
            }
            "move" => self.world.player_mut(self.p(a[1])).mob.x = int(a[2]),
            "save" => {
                // GameServer.autosave.
                let p = self.p(a[1]);
                let player = self.world.player_mut(p);
                player.durable_save = true;
                if player.saving {
                    player.save_again = true;
                } else {
                    player.saving = true;
                    self.logins.queue_save(&mut self.world, p, false);
                }
            }
            "periodic" => {
                let p = self.p(a[1]);
                if !self.world.player(p).saving {
                    self.world.player_mut(p).saving = true;
                    self.logins.queue_periodic_save(&mut self.world, p);
                }
            }
            "logout" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).saving = true;
                self.logins.queue_save(&mut self.world, p, true);
            }
            "fail" => self.store.failing.lock().unwrap()[a[1].parse::<usize>().unwrap()] = Some(a[2].to_string()),
            "ip" => self.world.player_mut(self.p(a[1])).login_ip = Some(a[2].to_string()),
            "data" => {
                let name = self.world.player(self.p(a[1])).username.clone();
                self.store.data.lock().unwrap().insert(name, a[2].to_string());
            }
            "pincache" => {
                let cache = &mut self.world.player_mut(self.p(a[1])).cache;
                if a[2] == "-" {
                    cache.remove("bank_pin");
                } else {
                    cache.put("bank_pin", CacheValue::Str(a[2].to_string()));
                }
            }
            "sql" => {
                // content's submitSql: a work that logs its text, or throws it.
                let text = a[2].to_string();
                let work: fastrsc_server::sql_lane::Work = match a[1] {
                    "log" => Box::new(move |w: &mut GameWorld| {
                        w.log_line(&text);
                        Ok(())
                    }),
                    "throw" => {
                        Box::new(move |_: &mut GameWorld| Err(fastrsc_server::Fault::illegal_state(text.clone())))
                    }
                    "error" => Box::new(move |_: &mut GameWorld| {
                        Err(fastrsc_server::Fault::new(Kind::Error, "java.lang.AssertionError", Some(text.clone())))
                    }),
                    "read" => Box::new(move |w: &mut GameWorld| read(w, text.clone())),
                    other => panic!("no work {other}"),
                };
                self.world.sql.submit(work);
            }
            "sqlread" => read(&mut self.world, a[1].to_string()).expect("the read"),
            "sqlrun" => fastrsc_server::sql_lane::run_between_ticks(&mut self.world).expect("the lane's pass"),
            "unpin" => {
                self.world.player_mut(self.p(a[1])).mob.attributes.remove(&"bankpin".to_string());
            }
            "pin" | "pinchange" => {
                self.pinning = true;
                let p = self.p(a[1]);
                let pin = |s: &str| (s != "-").then(|| s.to_string());
                let ticket = if a[0] == "pin" {
                    self.world.verify_bank_pin(p, a[2].to_string())
                } else {
                    self.world.change_bank_pin(p, pin(a[2]), pin(a[3]))
                };
                self.askings += 1;
                self.pins.push((ticket, self.askings));
            }
            "ticks" => {
                for _ in 0..int(a[1]) {
                    self.world.advance_tick();
                }
            }
            "run" => {
                let mut cx = Cx { world: &mut self.world, pre: &mut self.pre, countdown: &self.countdown };
                if let Err(e) = self.logins.run_between_ticks(&mut cx) {
                    put(&self.lines, format!("threw {e}"));
                }
            }
            "savenow" => {
                let all: Vec<PlayerId> = a[2..].iter().map(|k| self.p(k)).collect();
                let lines = self.lines.clone();
                self.logins.save_now_each(&mut self.world, &all, &mut |world, p, _| {
                    put(&lines, format!("not saved {}", world.player(p).username));
                });
            }
            other => panic!("the script has a step this test does not run: {other}"),
        }
        put(&self.lines, format!("> {line}"));
        if a[0] != "player" {
            self.dump();
        }
    }
}

fn run(name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let script = std::fs::read_to_string(dir.join(format!("{name}.script"))).expect("the script");
    let expected = std::fs::read_to_string(dir.join(format!("{name}.txt"))).expect("the vectors");
    let lines: Lines = Arc::default();
    let mut run: Option<Run> = None;
    for line in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(conf) = line.strip_prefix("world ") {
            let Some(built) = build(conf, &lines) else { return };
            run = Some(built);
            put(&lines, format!("> {line}"));
        } else {
            run.as_mut().expect("a world first").exec(line);
        }
    }
    let actual = lines.lock().unwrap().clone();
    support::same(name, &expected, &actual);
    assert_eq!(actual.len(), expected.lines().count(), "{name}: the Rust run wrote more lines than Java's");
}

macro_rules! vectors {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            run($name);
        })*
    };
}

vectors! {
    plain => "saves-plain",
    joints => "saves-joints",
    links => "saves-links",
    refused => "saves-refused",
    outages => "saves-outages",
    logouts => "saves-logouts",
    takers => "saves-takers",
    stops => "saves-stops",
    storm_1 => "saves-storm-1",
    storm_2 => "saves-storm-2",
    storm_3 => "saves-storm-3",
    pins => "saves-pins",
    sql => "saves-sql",
    sql_read => "saves-sql-read",
}

/// Live, content's work asked for in a tick still runs at the tick's boundary, on the game thread: content's state
/// is the game thread's alone, where the Java server's worker shares it. A staff read asked after the work in the
/// same tick is answered where it is asked once the store has answered (`SqlLane.read`'s `isDone`), else at the
/// boundary before the work, as the Java game thread runs the read's completion, in its inbox from the moment the
/// store answered, before it takes the work's events, which its worker hands over only once the work is done.
#[test]
fn live_the_work_waits_for_the_boundary_and_a_read_answered_comes_first() {
    let mut world = support::world("default.conf", &Default::default()).expect("the test data root");
    let out: Lines = Arc::default();
    world.log_to(Box::new(WorldLog(out.clone())));
    world.sql =
        fastrsc_server::sql_lane::SqlLane::new(Arc::new(fastrsc_server::persist::memory::MemoryStore::new()), false);
    let logged = |what: &'static str| -> fastrsc_server::sql_lane::Then<String> {
        Box::new(move |w: &mut GameWorld, got| {
            w.log_line(&format!("{what} {}", got.expect("an answer")));
            Ok(())
        })
    };
    world.sql.submit(Box::new(|w: &mut GameWorld| {
        w.log_line("work");
        Ok(())
    }));
    let (answer, pending) = Completion::pair();
    let then = logged("read asked first");
    fastrsc_server::sql_lane::read(&mut world, pending, "the test's read", then).expect("asked");
    let then = logged("read done");
    fastrsc_server::sql_lane::read(&mut world, Completion::done("now".to_string()), "the test's read", then)
        .expect("asked");
    assert_eq!(
        *out.lock().unwrap(),
        ["log read done now"],
        "a read the store has answered is answered where it is asked"
    );
    answer.complete(Ok("later".to_string()));
    assert_eq!(out.lock().unwrap().len(), 1, "nothing else before the boundary");
    fastrsc_server::sql_lane::run_between_ticks(&mut world).expect("the lane's pass");
    assert_eq!(*out.lock().unwrap(), ["log read done now", "log read asked first later", "log work"]);
}

/// An IP read yet to be answered: the username it is for and its answer to come.
type Unanswered = (String, fastrsc_server::persist::Completer<Option<PlayerIps>>);

/// A store whose IP reads wait for the test to answer them, each answered by a thread of its own after three seconds
/// where the test has not by then; the usernames it was asked for, in order.
#[derive(Default)]
struct SlowStore {
    asked: Mutex<Vec<String>>,
    unanswered: Arc<Mutex<Vec<Unanswered>>>,
}

impl SlowStore {
    fn answer(&self, username: &str) {
        let mut waiting = self.unanswered.lock().unwrap();
        let at = waiting.iter().position(|(u, _)| u == username).expect("an unanswered read");
        let (u, c) = waiting.remove(at);
        c.complete(Ok(Some(ips(&u))));
    }
}

fn ips(username: &str) -> PlayerIps {
    PlayerIps { login_ip: format!("{username}-login"), creation_ip: format!("{username}-creation") }
}

impl CharacterStore for SlowStore {
    fn player_ips(&self, username: &str) -> Completion<Option<PlayerIps>> {
        self.asked.lock().unwrap().push(username.to_string());
        let (c, f) = Completion::pair();
        self.unanswered.lock().unwrap().push((username.to_string(), c));
        let (unanswered, username) = (self.unanswered.clone(), username.to_string());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let mut waiting = unanswered.lock().unwrap();
            if let Some(at) = waiting.iter().position(|(u, _)| *u == username) {
                let (u, c) = waiting.remove(at);
                c.complete(Ok(Some(ips(&u))));
            }
        });
        f
    }

    fn load(&self, _username: &str) -> Completion<Option<RowRef>> {
        unreachable!()
    }

    fn create(&self, _n: NewCharacter) -> Completion<RowRef> {
        unreachable!()
    }

    fn registered_since(&self, _ip: &str, _since_sec: i64) -> Completion<i32> {
        unreachable!()
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        unreachable!()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        unreachable!()
    }

    fn save(&self, _row: RowRef) -> Completion<()> {
        unreachable!()
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        unreachable!()
    }

    fn close(&self) {}
}

/// Live, a work's read the store has yet to answer holds up no boundary: the work is left where it is, and once the
/// store has answered it runs again from its start, its earlier reads answered as before and not asked again, until
/// it ends at the boundary after its last answer (SqlLane.java:58-71, the worker's work handed over once it is done).
#[test]
fn live_a_works_read_the_store_has_yet_to_answer_holds_up_no_boundary() {
    let mut world = support::world("default.conf", &Default::default()).expect("the test data root");
    let out: Lines = Arc::default();
    world.log_to(Box::new(WorldLog(out.clone())));
    let store = Arc::new(SlowStore::default());
    world.sql = fastrsc_server::sql_lane::SqlLane::new(store.clone(), false);
    let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let ran = runs.clone();
    world.sql.submit(Box::new(move |w: &mut GameWorld| {
        ran.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut found = Vec::new();
        for name in ["bob", "carol"] {
            let got = match fastrsc_server::sql_lane::work_read(w, |s| s.player_ips(name))? {
                fastrsc_server::sql_lane::WorkRead::Known(got) => got,
                fastrsc_server::sql_lane::WorkRead::Join(f) => f.join(),
            };
            found.push(got.expect("an answer").expect("the player's").login_ip);
        }
        w.log_line(&format!("work {}", found.join(" ")));
        Ok(())
    }));
    let started = std::time::Instant::now();
    fastrsc_server::sql_lane::run_between_ticks(&mut world).expect("the lane's pass");
    assert!(started.elapsed() < std::time::Duration::from_secs(2), "the boundary waited {:?}", started.elapsed());
    assert!(out.lock().unwrap().is_empty());
    fastrsc_server::sql_lane::run_between_ticks(&mut world).expect("the lane's pass");
    store.answer("bob");
    fastrsc_server::sql_lane::run_between_ticks(&mut world).expect("the lane's pass");
    assert!(out.lock().unwrap().is_empty(), "carol's read unanswered");
    store.answer("carol");
    fastrsc_server::sql_lane::run_between_ticks(&mut world).expect("the lane's pass");
    assert_eq!(*out.lock().unwrap(), ["log work bob-login carol-login"]);
    assert_eq!(*store.asked.lock().unwrap(), ["bob", "carol"], "each read asked once");
    assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 3);
    assert!(!world.sql.pending());
}

/// A logout the world's `unregisterPlayer` makes (GameServer.java:322-331) queues its save inside the hook, as
/// `processLogout` does (:1923-1927): a save asked of the player later in the same event loop (`GameServer.autosave`,
/// a trade's or the bank's) finds it saving and is asked again behind it, so the pass writes the logout's save alone.
#[test]
fn a_logout_a_hook_makes_queues_its_save_before_any_asked_after_it() {
    let lines: Lines = Arc::default();
    let Some(mut run) = build("default.conf", &lines) else { return };
    run.exec("player 0 alice");
    let p = run.p("0");
    let world = &mut run.world;
    world.roster.put(&mut world.players, p, 1).expect("a free slot");
    fastrsc_server::game_server::unregister_at_once(&mut run.world, p).expect("the hook's logout");
    run.exec("save 0");
    lines.lock().unwrap().clear();
    run.exec("run");
    let written: Vec<String> = lines.lock().unwrap().iter().filter(|l| l.starts_with("  alice")).cloned().collect();
    assert_eq!(written.len(), 1, "one save of alice: {written:#?}");
    assert!(written[0].starts_with("  alice release "), "the logout's: {written:#?}");
}

/// The audit log's file in memory: each flush's lines, stamped at 7.
struct AuditMemory(Arc<Mutex<Vec<u8>>>);

impl fastrsc_server::audit::audit_log::AuditFile for AuditMemory {
    fn now(&self) -> i64 {
        7
    }

    fn hand(&self, bytes: Vec<u8>, _lines: i32, _at: i64) -> i64 {
        self.0.lock().unwrap().extend(bytes);
        0
    }

    fn handed(&self) -> i64 {
        0
    }

    fn end(&self) {}
}

/// A joint save the store writes for one member and refuses for the other: the hand-over's sides, each save's `T`
/// line under the cluster's number, each answer's `A` line, the refused member's side flagged, then the split.
#[test]
fn a_joint_save_split_by_the_store_writes_its_audit_lines() {
    let lines: Lines = Arc::default();
    let Some(mut run) = build("default.conf", &lines) else { return };
    let file = Arc::new(Mutex::new(Vec::new()));
    run.world.audit = fastrsc_server::audit::audit_log::AuditLog::open(Box::new(AuditMemory(file.clone())), 3, false);
    for line in ["player 0 alice", "player 1 bob", "pass 0 1 10 5", "link 0 1", "fail 1 refused", "run"] {
        run.exec(line);
    }
    let text = String::from_utf8(file.lock().unwrap().clone()).unwrap();
    let audit: Vec<&str> = text.lines().collect();
    assert_eq!(
        audit[..3],
        [
            "B\t7\t0\t3\t7\thand-overs",
            "H\t7\t0\t3\t100\talice\tI\t10\t0\t-5\ttest\t1",
            "H\t7\t0\t3\t101\tbob\tI\t10\t0\t5\ttest\t1"
        ]
    );
    let mut taken = audit[3..5].to_vec();
    taken.sort();
    assert_eq!(
        taken,
        ["T\t7\t0\t3\t100\talice\tautosave\t2\t100,101\t", "T\t7\t0\t3\t101\tbob\tautosave\t2\t100,101\t"]
    );
    let rest = &audit[5..];
    assert!(rest.contains(&"A\t7\t0\t3\t100\talice\tcommitted\t2\t"), "{rest:?}");
    let refused = rest.iter().position(|l| l.starts_with("A\t7\t0\t3\t101\tbob\trefused\t2\t")).expect("bob's answer");
    assert_eq!(rest[refused + 1], "F\t7\t0\t3\t101\tbob\tI\t10\t0\t5\ttest\t1\tpossible-loss\t2\t100");
    assert_eq!(rest.last(), Some(&"C\t7\t0\t3\t2\tsplit\t100\t101"));
    assert_eq!(rest.len(), 4, "{rest:?}");
}

/// A store that refuses every write of `lost`'s character as another world holds its session, and keeps the rest.
struct Lost {
    lost: String,
    rows: fastrsc_server::persist::memory::MemoryStore,
    /// Each save asked: its username, and whether it released the session.
    asked: Mutex<Vec<(String, bool)>>,
}

impl Lost {
    fn answer(&self, username: &str, release: bool) -> Completion<()> {
        self.asked.lock().unwrap().push((username.to_string(), release));
        if username == self.lost {
            return Completion::failed(StoreError::SessionLost("another world holds it".to_string()));
        }
        Completion::done(())
    }
}

impl CharacterStore for Lost {
    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        self.rows.load(username)
    }

    fn create(&self, n: NewCharacter) -> Completion<RowRef> {
        self.rows.create(n)
    }

    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32> {
        self.rows.registered_since(ip, since_sec)
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        self.rows.usernames()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        self.rows.accounts()
    }

    fn save(&self, row: RowRef) -> Completion<()> {
        self.answer(&row.username, false)
    }

    fn save_and_release(&self, row: RowRef) -> Completion<()> {
        self.answer(&row.username, true)
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        Completion::done(())
    }

    fn close(&self) {}
}

struct NoClock;

impl fastrsc_server::tick::WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

/// A lockstep world on `store`, its log into `lines`.
fn boot_on(store: Arc<dyn CharacterStore>, lines: &Lines) -> Option<GameServer> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for (k, v) in [("lockstep", "true"), ("boot_seed", "7"), ("clock_origin", "1750000000000")] {
        overrides.insert(k.to_string(), v.to_string());
    }
    let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
    let host = fastrsc_server::game_server::Host {
        secret: [0; 16],
        wall: Box::new(NoClock),
        log: Box::new(WorldLog(lines.clone())),
        sanction_lists: Box::new(fastrsc_server::net::packet_filter::MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: Some(store),
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    Some(GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots"))
}

/// A player as a login and its join leave it: loaded, its account fenced, in the world list.
fn admitted(server: &mut GameServer, name: &str, k: usize) -> PlayerId {
    let prayers = server.world.image.definitions.prayers.len();
    let mut q = Player::new(name.to_string(), username_to_hash(name), server.world.skills.count(), prayers);
    q.set_database_id(100 + k as i64);
    q.password = Some("pw".to_string());
    q.mob.x = 120 + k as i32;
    q.mob.y = 648;
    q.membership.admitted().expect("a loaded player");
    q.logged_in = true;
    q.level.fill(50);
    q.max_level.fill(50);
    q.xp.fill(101_333);
    let p = server.world.make_player(q);
    server.logins.fence.loaded(&server.world, p).expect("not fenced yet");
    server.world.hold_player(p);
    server.logins.fence.admitted(&server.world, p).expect("fenced");
    server.world.roster.put(&mut server.world.players, p, k).expect("a free slot");
    p
}

/// A save before the logout's that the store refuses as another world holds the session lets the player go at once:
/// out of the world, unsaved, its account free here, so nothing it holds can pass to a player this world saves
/// (`GameServer.sessionLost`, GameServer.java:2756-2779). The others' saves are written as asked.
#[test]
fn a_save_refused_as_its_session_lost_logs_the_player_out_unsaved() {
    let lines: Lines = Arc::default();
    let store = Arc::new(Lost { lost: "alice".to_string(), rows: Default::default(), asked: Mutex::default() });
    let Some(mut server) = boot_on(store.clone(), &lines) else { return };
    let alice = admitted(&mut server, "alice", 0);
    let bob = admitted(&mut server, "bob", 1);
    fastrsc_server::login::saves::queue_save(&mut server.world, alice, false);
    fastrsc_server::login::saves::queue_save(&mut server.world, bob, false);
    server.logins_continue(|logins, cx| logins.run_between_ticks(cx)).expect("the pass");
    let mut asked = store.asked.lock().unwrap().clone();
    asked.sort();
    assert_eq!(
        asked,
        [("alice".to_string(), false), ("bob".to_string(), false)],
        "each save asked once, in the pass's order"
    );
    let a = server.world.player(alice);
    assert!(a.session_lost, "alice is let go as its session is lost");
    assert!(!a.membership.in_world(), "alice is out of the world");
    assert!(!server.world.roster.has(&server.world.players, alice), "alice is out of the world list");
    assert!(server.logins.fence.of(alice).is_none(), "alice's account is free here");
    assert!(server.world.player(bob).membership.in_world(), "bob plays on");
    let log = lines.lock().unwrap().clone();
    assert!(log.iter().any(|l| l.starts_with("log let alice go unsaved: ")), "{log:#?}");
    assert!(log.iter().any(|l| l == "log logout name=alice unsaved online=1"), "{log:#?}");
    // Nothing more of alice is written: no logout save, at this pass or the next.
    for _ in 0..2 {
        server.logins_continue(|logins, cx| logins.run_between_ticks(cx)).expect("a pass");
    }
    assert_eq!(store.asked.lock().unwrap().len(), 2, "{:?}", store.asked.lock().unwrap());
}

/// A store that keeps each character's ignores as its last save's row left them, and counts the writes of a character
/// other than its saves.
#[derive(Default)]
struct Socials {
    rows: fastrsc_server::persist::memory::MemoryStore,
    /// Each write of a character but a save: the character's id.
    alone: Mutex<Vec<i64>>,
    /// Each save: the character's id, and whether it released the session.
    saves: Mutex<Vec<(i64, bool)>>,
    /// Each character's ignored hashes as stored, in the list's order.
    stored: Mutex<BTreeMap<i64, Vec<i64>>>,
}

impl Socials {
    fn alone(&self) -> usize {
        self.alone.lock().unwrap().len()
    }

    fn stored(&self, id: i64) -> Vec<i64> {
        self.stored.lock().unwrap().get(&id).cloned().unwrap_or_default()
    }

    fn row(&self, row: &RowRef, release: bool) -> Completion<()> {
        self.saves.lock().unwrap().push((row.id, release));
        self.stored.lock().unwrap().insert(row.id, row.ignores.iter().map(|i| i.hash).collect());
        Completion::done(())
    }
}

impl CharacterStore for Socials {
    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        self.rows.load(username)
    }

    fn create(&self, n: NewCharacter) -> Completion<RowRef> {
        self.rows.create(n)
    }

    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32> {
        self.rows.registered_since(ip, since_sec)
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        self.rows.usernames()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        self.rows.accounts()
    }

    fn save(&self, row: RowRef) -> Completion<()> {
        self.row(&row, false)
    }

    fn save_and_release(&self, row: RowRef) -> Completion<()> {
        self.row(&row, true)
    }

    fn save_max_skill(&self, id: i64, _skill: i32, _max: i32) -> Completion<()> {
        self.alone.lock().unwrap().push(id);
        Completion::done(())
    }

    fn save_cache(&self, id: i64, _cache: fastrsc_server::persist::CacheMap) -> Completion<()> {
        self.alone.lock().unwrap().push(id);
        Completion::done(())
    }

    fn close(&self) {}
}

/// `p`'s ignore packets as its client sends them: `+name` a delayed ignore (194), `-name` a removal (241).
fn ignores(server: &mut GameServer, p: PlayerId, ops: &[&str]) {
    use fastrsc_server::protocol::inbound::Op;
    for op in ops {
        let (kind, name) = match op.split_at(1) {
            ("+", name) => (Op::SocialAddDelayedIgnore, name),
            ("-", name) => (Op::SocialRemoveIgnore, name),
            _ => panic!("not an ignore op: {op}"),
        };
        let mut seams = fastrsc_server::player::packets::NotBuilt;
        let mut cx = fastrsc_server::player::packets::Cx { packets: &server.packets, seams: &mut seams };
        fastrsc_server::player::friends::handle(&mut server.world, p, kind, name, &mut cx).expect("the packet");
    }
}

fn pass(server: &mut GameServer) {
    server.logins_continue(|logins, cx| logins.run_between_ticks(cx)).expect("the pass");
}

fn listed(server: &GameServer, p: PlayerId) -> Vec<i64> {
    server.world.player(p).ignores.iter().copied().collect()
}

/// A player spamming its ignore list, as the load test's stressor does, 50 packets a tick for 40 ticks: nothing of it
/// is written until a save, which stores the list as it stands.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn socials_spam_is_written_by_the_saves_alone() {
    let lines: Lines = Arc::default();
    let store = Arc::new(Socials::default());
    let Some(mut server) = boot_on(store.clone(), &lines) else { return };
    let alice = admitted(&mut server, "alice", 0);
    let id = server.world.player(alice).database_id();
    let holds = server.world.player_holds(alice);
    let mut sent = 0;
    for _ in 0..40 {
        // Each name but the tick's last two taken off again at once: the list grows by two a tick.
        let ops: Vec<String> = (0..50)
            .map(|k| {
                if k % 2 == 1 && k < 48 {
                    return format!("-zq{sent}");
                }
                sent += 1;
                format!("+zq{sent}")
            })
            .collect();
        ignores(&mut server, alice, &ops.iter().map(String::as_str).collect::<Vec<_>>());
        pass(&mut server);
    }
    assert_eq!(store.alone(), 0, "nothing of alice written but by a save");
    assert!(store.saves.lock().unwrap().is_empty(), "no save asked");
    let waiting = fastrsc_server::player::friends::kept_delayed_ignores(server.world.player(alice))
        .map_or(0, |kept| kept.split(';').count() as u32);
    assert_eq!(server.world.player_holds(alice), holds + waiting, "nothing written holds alice");

    fastrsc_server::login::saves::queue_save(&mut server.world, alice, false);
    pass(&mut server);
    assert_eq!(store.saves.lock().unwrap().as_slice(), &[(id, false)], "the save");
    assert_eq!(store.stored(id), listed(&server, alice), "the save's row has the list as it stands");
    assert_eq!(store.alone(), 0);
}

/// Changes to the socials after the last save when the player logs out: the logout's final save stores the lists as
/// they are then, and nothing is written of them alone. A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn the_logouts_save_stores_the_socials_as_they_stand() {
    let lines: Lines = Arc::default();
    let store = Arc::new(Socials::default());
    let Some(mut server) = boot_on(store.clone(), &lines) else { return };
    let alice = admitted(&mut server, "alice", 0);
    let id = server.world.player(alice).database_id();
    ignores(&mut server, alice, &["+first", "+second"]);
    fastrsc_server::login::saves::queue_save(&mut server.world, alice, false);
    pass(&mut server);
    assert_eq!(store.stored(id), listed(&server, alice));

    ignores(&mut server, alice, &["+third", "-first", "+fourth", "-fourth"]);
    pass(&mut server);
    let list = listed(&server, alice);
    assert_ne!(store.stored(id), list, "the change waits for a save");
    fastrsc_server::login::saves::queue_save(&mut server.world, alice, true);
    pass(&mut server);
    assert_eq!(*store.saves.lock().unwrap().last().unwrap(), (id, true), "the logout's final save");
    assert_eq!(store.stored(id), list, "the final save's row has the lists as they stood");
    for _ in 0..4 {
        pass(&mut server);
    }
    assert_eq!(store.alone(), 0, "nothing written alone");
    assert!(!server.world.player(alice).membership.in_world(), "alice left");
}
