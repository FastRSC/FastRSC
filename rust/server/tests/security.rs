//! The security settings' packets against the Java server's own `Packets` and `Logins`: tests/vectors/
//! SecurityVectors.java ran security.script on the PacketVectors world, its security the server's `Logins` on a
//! store that keeps one account's security rows in memory, and wrote every line; the same script runs here through
//! the packet handlers and [`Logins`], and every line is compared. recovery.script runs the same way: a forgotten
//! password's questions and a recovery attempt from a connection with no player, through [`Logins::submit`], and
//! registration.script an authentic client's registration from one.

#[path = "support/packet_run.rs"]
mod packet_run;
mod support;

use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::countdown::{Countdown, Process};
use fastrsc_server::fault::Fault;
use fastrsc_server::game_server::GameServer;
use fastrsc_server::handoff::Handoff;
use fastrsc_server::login::Logins;
use fastrsc_server::login::bank_pins::BankPins;
use fastrsc_server::login::generic_request::GenericRequest;
use fastrsc_server::login::logins::Cx as LoginCx;
use fastrsc_server::login::pre_login::PreLogin;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::game_world::Log;
use fastrsc_server::model::mob::Attribute;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::net::packet_filter::PacketFilter;
use fastrsc_server::net::{Connection, Frame, NetEvent};
use fastrsc_server::persist::character_store::{
    Account, CharacterStore, ContactDetails, ForRecovery, LoginData, Recovery, SecurityChange,
};
use fastrsc_server::persist::{Completion, NewCharacter, RowRef, StoreError};
use fastrsc_server::player::packets::{self, Cx, Screen, Seams};
use fastrsc_server::protocol::inbound::{self, Inbound};
use num_bigint::BigUint;
use packet_run::{Run, op, replay_with, thrown};
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use support::Out;

thread_local! {
    /// Where the store writes: the script's lines, on the test's own thread, which every store call is made on.
    static OUT: RefCell<Option<Out>> = const { RefCell::new(None) };
}

fn say(line: String) {
    OUT.with(|o| o.borrow().as_ref().expect("a script running").borrow_mut().push(line));
}

/// The world's log: a line without its "[name] tick n: ", as the server log's own lines have none.
struct Lines(Out);

impl Log for Lines {
    fn line(&self, text: &str) {
        let line = match text.find("] tick ") {
            Some(at) => &text[at + text[at..].find(": ").expect("a world's log line") + 2..],
            None => text,
        };
        self.0.borrow_mut().push(format!("log {line}"));
    }
}

#[derive(Default)]
struct Rows {
    password: String,
    recovery: Option<Recovery>,
    pending: Option<Recovery>,
    details: Option<ContactDetails>,
    failing: Option<String>,
    online: bool,
    no_account: bool,
    previous: Option<String>,
    earlier: Option<String>,
    answers: Option<Vec<String>>,
    /// The accounts the store holds, by name in any case.
    accounts: Vec<String>,
    /// The accounts the host made in the last hour.
    registered: i32,
}

/// One account's security rows, each call written.
#[derive(Default)]
struct Store(Mutex<Rows>);

fn shown_recovery(r: Option<&Recovery>) -> String {
    r.map_or("none".to_string(), |r| {
        format!("{} {} {} {}", r.questions.join("|"), r.answers.join("|"), r.date_set, r.ip_set)
    })
}

fn shown_details(d: Option<&ContactDetails>) -> String {
    d.map_or("none".to_string(), |d| {
        format!("{}|{}|{}|{} {} {}", d.full_name, d.zip_code, d.country, d.email, d.date_modified, d.ip)
    })
}

impl Store {
    fn rows(&self) -> std::sync::MutexGuard<'_, Rows> {
        self.0.lock().unwrap()
    }

    /// The call's answer, or its failure where the script asked for one.
    fn answer<T>(&self, call: &str, value: T) -> Completion<T> {
        let mut rows = self.rows();
        if rows.failing.as_deref() == Some(call) {
            rows.failing = None;
            say("store   -> refused".to_string());
            return Completion::failed(StoreError::IllegalState("refused".to_string()));
        }
        Completion::done(value)
    }
}

impl CharacterStore for Store {
    fn login_data(&self, username: &str) -> Completion<Option<LoginData>> {
        say(format!("store loginData {username}"));
        let password = self.rows().password.clone();
        self.answer("loginData", Some(LoginData { password, salt: String::new(), banned: 0 }))
    }

    fn contact_details(&self, username: &str) -> Completion<Option<ContactDetails>> {
        let details = self.rows().details.clone();
        say(format!("store contactDetails {username} -> {}", shown_details(details.as_ref())));
        self.answer("contactDetails", details)
    }

    fn put_contact_details(&self, username: &str, d: ContactDetails, insert: bool) -> Completion<()> {
        say(format!("store putContactDetails {username} {insert} {}", shown_details(Some(&d))));
        let failing = self.rows().failing.as_deref() == Some("putContactDetails");
        let f = self.answer("putContactDetails", ());
        if !failing {
            self.rows().details = Some(d);
        }
        f
    }

    fn change_password(&self, username: &str, hash: &str, previous: Option<&str>) -> Completion<()> {
        say(format!("store changePassword {username} {hash} {}", previous.unwrap_or("null")));
        let failing = self.rows().failing.as_deref() == Some("changePassword");
        let f = self.answer("changePassword", ());
        if !failing {
            self.rows().password = hash.to_string();
        }
        f
    }

    fn recovery(&self, username: &str, pending: bool) -> Completion<Option<Recovery>> {
        let r = if pending { self.rows().pending.clone() } else { self.rows().recovery.clone() };
        say(format!("store recovery {username} {pending} -> {}", shown_recovery(r.as_ref())));
        self.answer("recovery", r)
    }

    fn add_recovery(&self, username: &str, r: Recovery, pending: bool) -> Completion<()> {
        say(format!("store addRecovery {username} {pending} {}", shown_recovery(Some(&r))));
        let failing = self.rows().failing.as_deref() == Some("addRecovery");
        let f = self.answer("addRecovery", ());
        if !failing {
            if pending {
                self.rows().pending = Some(r);
            } else {
                self.rows().recovery = Some(r);
            }
        }
        f
    }

    fn cancel_recovery_change(&self, username: &str) -> Completion<()> {
        say(format!("store cancelRecoveryChange {username}"));
        let failing = self.rows().failing.as_deref() == Some("cancelRecoveryChange");
        let f = self.answer("cancelRecoveryChange", ());
        if !failing {
            self.rows().pending = None;
        }
        f
    }

    fn add_security_change(&self, username: &str, c: SecurityChange) -> Completion<()> {
        say(format!("store addSecurityChange {username} {} {} {} {}", c.event, c.time_sec, c.ip, c.message));
        self.answer("addSecurityChange", ())
    }

    fn for_recovery(&self, username: &str) -> Completion<Option<ForRecovery>> {
        let rows = self.rows();
        let r = rows.recovery.as_ref().map(|r| Recovery {
            answers: rows.answers.clone().unwrap_or_else(|| r.answers.clone()),
            previous: rows.previous.clone(),
            earlier: rows.earlier.clone(),
            ..r.clone()
        });
        let shown = if rows.no_account {
            "none".to_string()
        } else {
            format!(
                "{} {} {} {}",
                shown_recovery(r.as_ref()),
                rows.previous.as_deref().unwrap_or("null"),
                rows.earlier.as_deref().unwrap_or("null"),
                rows.online
            )
        };
        let read = (!rows.no_account).then(|| ForRecovery {
            data: LoginData { password: rows.password.clone(), salt: String::new(), banned: 0 },
            recovery: r,
            online: rows.online,
        });
        drop(rows);
        say(format!("store forRecovery {username} -> {shown}"));
        self.answer("forRecovery", read)
    }

    fn add_recovery_attempt(&self, username: &str, time_sec: i64, ip: &str) -> Completion<()> {
        say(format!("store addRecoveryAttempt {username} {time_sec} {ip}"));
        self.answer("addRecoveryAttempt", ())
    }

    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        let rows = self.rows();
        let found = rows.accounts.iter().any(|a| a.eq_ignore_ascii_case(username));
        let id = rows.accounts.len() as i64;
        drop(rows);
        say(format!("store load {username} -> {}", if found { "found" } else { "none" }));
        self.answer("load", found.then(|| row(id, username, "", "0.0.0.0", 0, 0, vec![0; 18], &[0; 18])))
    }

    fn create(&self, c: NewCharacter) -> Completion<RowRef> {
        let list = |v: &[i32]| format!("[{}]", v.iter().map(i32::to_string).collect::<Vec<_>>().join(", "));
        say(format!(
            "store create {} {} {} {} {} {} {} {} {} {} {}",
            c.username,
            c.password,
            c.creation_ip,
            c.last_ip,
            c.group_id,
            c.x,
            c.y,
            c.created_at,
            c.last_login,
            list(&c.level),
            list(&c.xp)
        ));
        let failing = self.rows().failing.as_deref() == Some("create");
        let id = self.rows().accounts.len() as i64 + 1;
        let f = self.answer("create", row(id, &c.username, &c.password, &c.last_ip, c.x, c.y, c.level.clone(), &c.xp));
        if !failing {
            self.rows().accounts.push(c.username);
        }
        f
    }

    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32> {
        let registered = self.rows().registered;
        say(format!("store registeredSince {ip} {since_sec} -> {registered}"));
        self.answer("registeredSince", registered)
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        unimplemented!()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        unimplemented!()
    }

    fn save(&self, _row: RowRef) -> Completion<()> {
        unimplemented!()
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        unimplemented!()
    }

    fn close(&self) {}
}

/// A row of the players table's defaults (core.sqlite:234-275), as a made account's reads.
#[allow(clippy::too_many_arguments)]
fn row(id: i64, username: &str, password: &str, last_ip: &str, x: i32, y: i32, level: Vec<i32>, xp: &[i32]) -> RowRef {
    use fastrsc_server::persist::character_row::{Appearance, CacheMap, CharacterRow, Counts, Settings};
    Arc::new(CharacterRow {
        id,
        username: username.to_string(),
        password: password.to_string(),
        group_id: 10,
        x,
        y,
        created_at: 0,
        last_login: 0,
        last_ip: last_ip.to_string(),
        fatigue: 0,
        combat_style: 0,
        quest_points: 0,
        max_level: level.clone(),
        level,
        xp: CharacterRow::xp(xp),
        inventory: Vec::new(),
        equipment: Vec::new(),
        bank: Vec::new(),
        cache: CacheMap::new(),
        quests: Vec::new(),
        kills: Vec::new(),
        appearance: Appearance {
            hair_colour: 2,
            top_colour: 8,
            trouser_colour: 14,
            skin_colour: 0,
            head_sprite: 1,
            body_sprite: 2,
            male: true,
        },
        counts: Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
        settings: Settings::DEFAULT,
        iron_man: None,
        friends: Vec::new(),
        ignores: Vec::new(),
        presets: None,
        exp_caps: None,
        account_version: 0,
        account_banned: 0,
        user_flags: Default::default(),
        recovery_change_set: 0,
        socials: Default::default(),
    })
}

/// The server's `Logins` and what it works with.
struct Security {
    logins: Logins,
    pre: PreLogin,
    countdown: Countdown,
    store: Arc<Store>,
}

/// The packet handlers' seams, the security members the server's: `Entry`'s forwarding.
struct Entry<'a> {
    logins: &'a mut Logins,
    pre: &'a mut PreLogin,
    countdown: &'a Countdown,
}

impl world_entry::Seams for Entry<'_> {}

impl Seams for Entry<'_> {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }

    fn login_attempt(&mut self, world: &mut GameWorld, ip: &str) -> Result<(), Fault> {
        let mut cx = LoginCx { world, pre: self.pre, countdown: self.countdown };
        self.logins.login_attempt(&mut cx, ip);
        Ok(())
    }

    fn change_password(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        old: &str,
        new: &str,
    ) -> Result<Attribute, Fault> {
        let request: Attribute = self.logins.change_password(world, p, old, new);
        Ok(request)
    }

    fn change_recovery(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        questions: &[String],
        answers: &[String],
    ) -> Result<Attribute, Fault> {
        let request: Attribute = self.logins.change_recovery(world, p, questions, answers);
        Ok(request)
    }

    fn cancel_recovery_change(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let mut cx = LoginCx { world, pre: self.pre, countdown: self.countdown };
        self.logins.cancel_recovery_change(&mut cx, p)
    }

    fn recovery_screen(&mut self, world: &mut GameWorld, p: PlayerId, screen: Screen) -> Result<(), Fault> {
        let mut cx = LoginCx { world, pre: self.pre, countdown: self.countdown };
        self.logins.recovery_screen(&mut cx, p, screen)
    }

    fn details_screen(&mut self, world: &mut GameWorld, p: PlayerId, screen: Screen) -> Result<(), Fault> {
        let mut cx = LoginCx { world, pre: self.pre, countdown: self.countdown };
        self.logins.details_screen(&mut cx, p, screen)
    }

    fn set_details(&mut self, world: &mut GameWorld, p: PlayerId, details: &[String]) -> Result<(), Fault> {
        let mut cx = LoginCx { world, pre: self.pre, countdown: self.countdown };
        self.logins.set_details(&mut cx, p, details)
    }
}

fn texts(s: &str) -> Option<Vec<String>> {
    (s != "~").then(|| {
        s.split(',')
            .map(|t| {
                if t == "-" {
                    String::new()
                } else {
                    let bytes: Vec<u8> =
                        (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
                    String::from_utf8(bytes).unwrap()
                }
            })
            .collect()
    })
}

fn security(run: &mut Run, a: &[&str]) -> Security {
    let keys = Arc::new(RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32)));
    security_with(run, a, keys)
}

fn security_with(run: &mut Run, a: &[&str], keys: Arc<RsaKeys>) -> Security {
    let store = Arc::new(Store(Mutex::new(Rows { password: "oldpw".to_string(), ..Rows::default() })));
    let handoff = Handoff::Waiting { contain: |s: &mut GameServer, e, who, what| s.world.contain(e, who, what) };
    let mut logins = Logins::new(&run.world, store.clone(), handoff, keys, false, 0, 0, 0);
    logins.account_recovery = a[1] == "on";
    let pre = PreLogin::new(&run.world, Vec::new(), PacketFilter::new(run.world.config.clone()), None);
    let countdown = Countdown::new(Arc::new(Process::default()), Box::new(|_| {}));
    Security { logins, pre, countdown, store }
}

fn stored(run: &Run, s: &Security, a: &[&str]) {
    let now = run.world.wall_time() / 1000;
    let none = a[2] == "-";
    let at = if none { 0 } else { now - a[2].parse::<i64>().unwrap() * 86400 };
    let five: Vec<String> = (1..=5).map(|i| format!("q{i}")).collect();
    let recovery = || {
        (!none).then(|| Recovery {
            questions: five.clone(),
            answers: five.clone(),
            date_set: at,
            ip_set: "10.0.0.9".to_string(),
            previous: None,
            earlier: None,
        })
    };
    let mut rows = s.store.rows();
    match a[1] {
        "password" => rows.password = a[2].to_string(),
        "recovery" => rows.recovery = recovery(),
        "pending" => rows.pending = recovery(),
        "details" => {
            rows.details = (!none).then(|| ContactDetails {
                full_name: "Old Name".to_string(),
                zip_code: "1234".to_string(),
                country: "NL".to_string(),
                email: "old@example.org".to_string(),
                date_modified: at,
                ip: "10.0.0.9".to_string(),
            })
        }
        other => panic!("no such row: {other}"),
    }
}

#[test]
fn security_settings() {
    let mut state: Option<Security> = None;
    let mut logged = false;
    replay_with(
        "security",
        include_str!("vectors/security.script"),
        include_str!("vectors/security.txt"),
        &mut |run, out, a| {
            if !logged {
                OUT.with(|o| *o.borrow_mut() = Some(out.clone()));
                run.world.log_to(Box::new(Lines(out.clone())));
                logged = true;
            }
            let say = |s: String| out.borrow_mut().push(s);
            match a[0] {
                "security" => state = Some(security(run, a)),
                "stored" => stored(run, state.as_ref().expect("security first"), a),
                "storefail" => state.as_ref().expect("security first").store.rows().failing = Some(a[1].to_string()),
                "sec" => {
                    let s = state.as_mut().expect("security first");
                    let p = run.p(a[1]);
                    let packet = Inbound::SecuritySettings(inbound::SecuritySettings {
                        op: op(a[2]),
                        passwords: texts(a[3]),
                        questions: texts(a[4]),
                        answers: texts(a[5]),
                        details: texts(a[6]),
                    });
                    let mut seams = Entry { logins: &mut s.logins, pre: &mut s.pre, countdown: &s.countdown };
                    let mut cx = Cx { packets: &run.packets, seams: &mut seams };
                    match packets::handle(&mut run.world, p, &packet, &mut cx) {
                        Ok(()) => say("in ok".to_string()),
                        Err(e) => say(format!("in {}", thrown(&e))),
                    }
                    run.dump(out);
                }
                "run" => {
                    let s = state.as_mut().expect("security first");
                    let mut cx = LoginCx { world: &mut run.world, pre: &mut s.pre, countdown: &s.countdown };
                    if let Err(e) = s.logins.run_between_ticks(&mut cx) {
                        say(format!("run {}", thrown(&e)));
                    }
                    run.dump(out);
                }
                "pin" => {
                    let p = run.p(a[1]);
                    run.world.verify_bank_pin(p, a[2].to_string());
                }
                "asked" => {
                    let p = run.p(a[1]);
                    let q = run.world.player(p);
                    let asked = q.mob.attributes.get(&a[2].to_string()).map_or("none".to_string(), |r| {
                        r.downcast_ref::<RefCell<GenericRequest>>().expect("a request").borrow().processed().to_string()
                    });
                    say(format!("asked p{} {} {asked}", q.index, a[2]));
                }
                _ => return false,
            }
            true
        },
    );
}

/// A connection with no player, whose writes and close are written.
struct Conn {
    ordinal: u32,
    host: String,
    port: u16,
    client: Client,
    out: Out,
}

impl Connection for Conn {
    fn ordinal(&self) -> u32 {
        self.ordinal
    }

    fn host_address(&self) -> String {
        self.host.clone()
    }

    fn write(&self, bytes: Vec<u8>) {
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.out.borrow_mut().push(format!("conn {} write {hex}", self.ordinal));
    }

    fn close(&self) {
        self.out.borrow_mut().push(format!("conn {} close", self.ordinal));
    }

    fn close_after_writes(&self) {
        unimplemented!()
    }

    fn joined(&self, _joined: bool) {
        unimplemented!()
    }

    fn authentic(&self, _isaac: Isaac, _check: Option<OpcodeCheck>) {
        unimplemented!()
    }

    fn plain(&self, _framing: Framing) {
        unimplemented!()
    }

    fn client_port(&self) -> u16 {
        self.port
    }

    fn client(&self) -> Client {
        self.client
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn account(s: &Security, a: &[&str]) {
    let text = |t: &str| (t != "~").then(|| texts(t).expect("a text").remove(0));
    let mut rows = s.store.rows();
    match a[1] {
        "online" => rows.online = a[2] == "true",
        "noaccount" => rows.no_account = a[2] == "true",
        "previous" => rows.previous = text(a[2]),
        "earlier" => rows.earlier = text(a[2]),
        "answers" => rows.answers = texts(a[2]),
        "exists" => rows.accounts.push(a[2].to_string()),
        "registered" => rows.registered = a[2].parse().unwrap(),
        other => panic!("no such field: {other}"),
    }
}

#[test]
fn recovery_from_a_connection_with_no_player() {
    connections("recovery", include_str!("vectors/recovery.script"), include_str!("vectors/recovery.txt"));
}

/// An authentic client's registration from a connection with no player, its lines Java's (registration.script):
/// U163's blank password and name of hash 0 answered UNSUCCESSFUL, a deliberate deviation (design §2, U163), and
/// 190's packet refused, a deliberate deviation (design §2, U65).
#[test]
fn authentic_registration_from_a_connection_with_no_player() {
    connections("registration", include_str!("vectors/registration.script"), include_str!("vectors/registration.txt"));
}

/// A script of connections with no player, each line against Java's.
fn connections(name: &str, script: &str, expected: &str) {
    let mut state: Option<Security> = None;
    let mut keys: Option<Arc<RsaKeys>> = None;
    replay_with(name, script, expected, &mut |run, out, a| {
        let say = |s: String| out.borrow_mut().push(s);
        match a[0] {
            "rsa" => {
                let n = |t: &str| t.parse::<BigUint>().unwrap();
                keys = Some(Arc::new(RsaKeys::new(n(a[1]), n(a[2]), n(a[3]))));
            }
            "security" => {
                // Each world is the script's own: its log and the store's lines go to the script's lines.
                OUT.with(|o| *o.borrow_mut() = Some(out.clone()));
                run.world.log_to(Box::new(Lines(out.clone())));
                state = Some(security_with(run, a, keys.clone().expect("rsa first")));
            }
            "stored" => stored(run, state.as_ref().expect("security first"), a),
            "storefail" => state.as_ref().expect("security first").store.rows().failing = Some(a[1].to_string()),
            "account" => account(state.as_ref().expect("security first"), a),
            "connect" => {
                let s = state.as_mut().expect("security first");
                let conn = Conn {
                    ordinal: a[1].parse().unwrap(),
                    host: a[2].to_string(),
                    port: a[3].parse().unwrap(),
                    client: if a[4] == "custom" { Client::Custom } else { Client::Authentic },
                    out: out.clone(),
                };
                s.pre.on(&mut run.world, NetEvent::Accepted(Box::new(conn))).expect("accepted");
            }
            "frame" => {
                let s = state.as_mut().expect("security first");
                let k: u32 = a[1].parse().unwrap();
                let payload = unhex(a[3]);
                let length = payload.len() as i32;
                s.pre.session_mut(k).expect("connected").login_frame =
                    Some(Frame::read(a[2].parse().unwrap(), payload, length, false));
                let mut cx = LoginCx { world: &mut run.world, pre: &mut s.pre, countdown: &s.countdown };
                if let Err(e) = s.logins.submit(&mut cx, k) {
                    say(format!("frame {}", thrown(&e)));
                }
            }
            "run" => {
                let s = state.as_mut().expect("security first");
                let mut cx = LoginCx { world: &mut run.world, pre: &mut s.pre, countdown: &s.countdown };
                if let Err(e) = s.logins.run_between_ticks(&mut cx) {
                    say(format!("run {}", thrown(&e)));
                }
                run.dump(out);
            }
            _ => return false,
        }
        true
    });
}
