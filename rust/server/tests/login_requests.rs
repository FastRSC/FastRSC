//! The login package's leaf types against the Java server's own classes: tests/vectors/LoginRequestVectors.java wrote
//! login_requests.txt and login_requests-world.txt from them, and each line here is made again from its inputs and
//! compared.

mod support;

use fastrsc_prelogin::login::{Rev177, Rev203, Rev235};
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::login::authentic_recovery::AuthenticRecovery;
use fastrsc_server::login::authentic_register_request::AuthenticRegisterRequest;
use fastrsc_server::login::generic_request::GenericRequest;
use fastrsc_server::login::login_request::{self, ClientLimits, LoginRequest};
use fastrsc_server::login::register_request::{self, RegisterRequest};
use fastrsc_server::login::{admin_only_names, laned, session_tokens};
use fastrsc_server::model::{Player, PlayerId};
use fastrsc_server::persist::login_history::{
    self, Client, Closed, End, Event, Events, LoginHistory, Opened, Refused, Row, Session, Snapshot,
};
use fastrsc_server::persist::{Appearance, Slot};
use fastrsc_server::player::look::{self, Rules};
use fastrsc_server::player::xp;
use fastrsc_server::protocol::client_profile::ClientProfile;
use num_bigint::BigUint;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Display;
use std::sync::{Arc, Mutex};

const VECTORS: &str = include_str!("vectors/login_requests.txt");
const WORLD_VECTORS: &str = include_str!("vectors/login_requests-world.txt");

/// The connection's ordinal every request here is made on.
const SESSION: u32 = 7;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

/// A text's UTF-16 units from their hex.
fn units(s: &str) -> Vec<u16> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 4).map(|i| u16::from_str_radix(&s[4 * i..4 * i + 4], 16).expect("hex")).collect()
}

fn units_hex(units: &[u16]) -> String {
    if units.is_empty() {
        return "-".to_string();
    }
    units.iter().map(|u| format!("{u:04x}")).collect()
}

/// A text as the generator writes one: its UTF-16 units in hex, `-` when empty.
fn u(s: &str) -> String {
    units_hex(&s.encode_utf16().collect::<Vec<u16>>())
}

/// [`u`], `~` for none.
fn un(s: Option<&str>) -> String {
    s.map_or("~".to_string(), u)
}

fn nullable(s: &str) -> Option<String> {
    (s != "~").then(|| String::from_utf16(&units(s)).expect("well-formed text"))
}

fn text(s: &str) -> String {
    nullable(s).expect("a text")
}

fn texts(s: &str) -> Vec<String> {
    s.split(',').map(text).collect()
}

fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().expect("a number")
}

fn boolean(s: &str) -> bool {
    s.parse().expect("a boolean")
}

fn ints(s: &str) -> Vec<i32> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',').map(num).collect()
}

fn csv<T: Display>(a: &[T]) -> String {
    if a.is_empty() {
        return "-".to_string();
    }
    a.iter().map(T::to_string).collect::<Vec<String>>().join(",")
}

fn or_null<T: Display>(o: Option<T>) -> String {
    o.map_or("~".to_string(), |v| v.to_string())
}

fn profile(p: Option<ClientProfile>) -> String {
    p.map_or("~".to_string(), |p| {
        format!(
            "{}/{}/{}/{}/{}/{}/{}/{}/{}/{}",
            p.family.name(),
            p.version,
            p.web_socket,
            p.max_item_id,
            p.max_npc_id,
            p.max_scenery_id,
            p.max_boundary_id,
            p.max_animation_id,
            p.max_skin_color,
            p.android_client
        )
    })
}

fn limits(l: Option<&ClientLimits>) -> String {
    l.map_or("~".to_string(), |l| {
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            l.max_animation_id,
            l.max_item_id,
            l.max_npc_id,
            l.max_scenery_id,
            l.max_prayer_id,
            l.max_spell_id,
            l.max_skill_id,
            l.max_roof_id,
            l.max_texture_id,
            l.max_tile_id,
            l.max_boundary_id,
            l.max_tele_bubble_id,
            l.max_projectile_sprite,
            l.max_skin_color,
            l.max_hair_color,
            l.max_clothing_color,
            l.max_quest_id,
            l.number_of_sounds,
            l.supports_mod_sprites,
            l.max_dialogue_options,
            l.max_bank_items,
            u(&l.map_hash),
            l.android_client
        )
    })
}

fn request(r: Option<LoginRequest>) -> String {
    let Some(r) = r else { return "~".to_string() };
    assert_eq!(r.session, SESSION);
    format!(
        "rec={} ver={} user={} pass={} arr={} lim={} r235={} keys={} sid={} uid={} key={} p0={} p1={} as={} as235={}",
        r.reconnecting,
        r.client_version,
        u(&r.username),
        u(&r.password),
        r.arrival,
        limits(r.limits.as_ref()),
        r.rev235.as_ref().map_or("~".to_string(), |b| csv(&b.nonces)),
        r.isaac_keys.map_or("~".to_string(), |k| csv(&k)),
        r.session_id,
        or_null(r.uid),
        u(&r.order_key()),
        profile(r.profile(false)),
        profile(r.profile(true)),
        profile(r.profile_as(10111, false)),
        profile(r.profile_as(235, true)),
    )
}

fn client(c: &Client) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        un(c.ip.as_deref()),
        c.port,
        c.web_socket,
        or_null(c.tls),
        un(c.user_agent.as_deref()),
        un(c.origin.as_deref()),
        un(c.forwarded_for.as_deref()),
        un(c.family.as_deref()),
        c.version,
        c.android,
        or_null(c.uid),
        un(c.hash.as_deref())
    )
}

/// A client from its twelve fields, in [`client`]'s order.
fn a_client(f: &[&str]) -> Client {
    Client {
        ip: nullable(f[0]),
        port: num(f[1]),
        web_socket: boolean(f[2]),
        tls: (f[3] != "~").then(|| boolean(f[3])),
        user_agent: nullable(f[4]),
        origin: nullable(f[5]),
        forwarded_for: nullable(f[6]),
        family: nullable(f[7]),
        version: num(f[8]),
        android: boolean(f[9]),
        uid: (f[10] != "~").then(|| num(f[10])),
        hash: nullable(f[11]),
    }
}

fn snapshot(s: Option<&Snapshot>) -> String {
    s.map_or("~".to_string(), |s| {
        format!(
            "{}/{}/{}/{}/{}/{}/{}",
            s.x,
            s.y,
            or_null(s.combat),
            s.total,
            or_null(s.coins),
            or_null(s.wealth),
            or_null(s.played_ms)
        )
    })
}

/// The writer's queue: what the game thread handed over, in its order.
struct Queue(Arc<Mutex<Vec<Event>>>);

impl Events for Queue {
    fn add(&mut self, e: Event) {
        self.0.lock().expect("the queue").push(e);
    }
}

/// What makes each line again, in the file's order: the history numbers its sessions from one line to the next.
struct Ours {
    keys: Option<RsaKeys>,
    history: LoginHistory,
    unkept: LoginHistory,
    queue: Arc<Mutex<Vec<Event>>>,
    /// A player of a world, for the requests that are a player's; none without the data root.
    player: Option<PlayerId>,
}

impl Ours {
    fn new(player: Option<PlayerId>) -> Ours {
        let queue = Arc::new(Mutex::new(Vec::new()));
        Ours {
            keys: None,
            history: LoginHistory::new(Box::new(Queue(queue.clone()))),
            unkept: LoginHistory::none(),
            queue,
            player,
        }
    }

    fn keys(&self) -> &RsaKeys {
        self.keys.as_ref().expect("the key's line comes first")
    }

    /// A generic request's line: its order key, and whether it is processed before and after it is marked so.
    fn generic(mut r: GenericRequest) -> String {
        let before = format!("{} {}", u(r.order_key()), r.processed());
        r.mark_processed();
        format!("{before} {}", r.processed())
    }

    /// The row the writer makes of the one event the history was handed.
    fn history_row(&mut self, session: Session, e: Event) -> String {
        self.history.add(e);
        let e = self.queue.lock().expect("the queue").pop().expect("the event handed over");
        match login_history::row(e, &|_| None) {
            Row::Open(o) => {
                assert_eq!(o.session, session);
                format!(
                    "open {} {} {} {} {} {} {} {}",
                    o.session.seq,
                    o.session.login_ms,
                    o.character_id,
                    u(&o.username),
                    client(&o.client),
                    o.reconnect,
                    o.response,
                    snapshot(o.at.as_ref())
                )
            }
            Row::Close(c) => format!(
                "close {} {} {} {} {} {}",
                c.session.seq,
                c.session.login_ms,
                c.logout_ms,
                c.end.db(),
                un(c.detail.as_deref()),
                snapshot(c.at.as_ref())
            ),
            Row::Refused(r) => format!(
                "refused {} {} {} {} {} {}",
                r.at_ms,
                u(&r.name),
                r.character_id,
                client(&r.client),
                r.reconnect,
                r.response
            ),
        }
    }

    /// None for a line another test makes: a player's request without a world.
    fn result(&mut self, kind: &str, f: &[&str]) -> Option<String> {
        Some(match kind {
            "key" => {
                self.keys = Some(RsaKeys::new(num::<BigUint>(f[0]), num::<BigUint>(f[1]), num::<BigUint>(f[2])));
                return None;
            }
            "login" => request(LoginRequest::parse(SESSION, &unhex(f[1]), self.keys(), num(f[0]))),
            "of235" => {
                let block = Rev235 {
                    version: num(f[1]),
                    keys: ints(f[4]).try_into().expect("four keys"),
                    password: text(f[3]),
                    nonces: ints(f[5]).try_into().expect("twelve nonces"),
                    username: text(f[2]),
                };
                request(Some(LoginRequest::of235(SESSION, boolean(f[0]), block, num(f[6]))))
            }
            "ofLegacy" => {
                let block = Rev203 {
                    version: num(f[1]),
                    keys: ints(f[4]).try_into().expect("four keys"),
                    username: text(f[2]),
                    password: text(f[3]),
                };
                request(Some(LoginRequest::of_legacy(SESSION, boolean(f[0]), &block, num(f[5]))))
            }
            "of177" => {
                let block = Rev177 {
                    version: num(f[1]),
                    username: text(f[2]),
                    password: text(f[3]),
                    session_id: num(f[4]),
                    errored: boolean(f[5]),
                };
                request(Some(LoginRequest::of177(SESSION, boolean(f[0]), &block, num(f[6]))))
            }
            "ofRetro" => request(Some(LoginRequest::of_retro(
                SESSION,
                boolean(f[0]),
                num(f[1]),
                text(f[2]),
                text(f[3]),
                num(f[4]),
            ))),
            "register" => {
                let r = RegisterRequest::parse(SESSION, &unhex(f[1]), num(f[0]));
                assert_eq!(r.session, SESSION);
                format!("{} {} {} {} {}", u(&r.username), u(&r.password), u(&r.email), r.arrival, u(r.order_key()))
            }
            "disallowed" => register_request::disallowed(&text(f[0]), boolean(f[1]), boolean(f[2])).to_string(),
            "authreg" => {
                let keys = self.keys();
                let read = AuthenticRegisterRequest::parse(
                    SESSION,
                    &unhex(f[3]),
                    num(f[0]),
                    &|b| keys.decrypt(b),
                    num(f[1]),
                    num(f[2]),
                );
                match read {
                    Err(_) => "throws".to_string(),
                    Ok(None) => "~".to_string(),
                    Ok(Some(r)) => format!(
                        "{} {} {} {} {} {} {} {}",
                        u(&r.request.username),
                        u(&r.request.password),
                        r.request.version,
                        r.request.arrival,
                        hex(r.before),
                        r.blocks,
                        r.errored,
                        u(r.request.order_key())
                    ),
                }
            }
            "recovery" => {
                let keys = self.keys();
                match AuthenticRecovery::read(&unhex(f[1]), &|b| keys.decrypt(b), num(f[0])) {
                    Err(_) => "throws".to_string(),
                    Ok(None) => "~".to_string(),
                    Ok(Some(r)) => {
                        let mut parts = vec![u(&r.username), u(&r.old_password), u(&r.new_password)];
                        parts.extend(r.answers.iter().map(|a| u(a)));
                        parts.push(r.errored.to_string());
                        parts.join(" ")
                    }
                }
            }
            "generic" if f[0] == "attempt" => Ours::generic(GenericRequest::recovery_attempt(
                SESSION,
                text(f[1]),
                text(f[2]),
                text(f[3]),
                texts(f[4]),
                num(f[5]),
            )),
            "generic" => {
                let p = self.player?;
                Ours::generic(match f[0] {
                    "verify" => GenericRequest::bank_pin_verify(p, text(f[1]), num(f[2])),
                    "change" => GenericRequest::bank_pin_change(p, nullable(f[1]), nullable(f[2]), num(f[3])),
                    "password" => GenericRequest::password_change(p, text(f[1]), text(f[2]), num(f[3])),
                    "questions" => GenericRequest::recovery_change(p, texts(f[1]), texts(f[2]), num(f[3])),
                    other => panic!("no generic request {other}"),
                })
            }
            "order" => (laned::order(&text(f[0]), num(f[1]), &text(f[2]), num(f[3])) as i32).to_string(),
            "adminonly" => admin_only_names::holds(&text(f[0])).to_string(),
            "token" => {
                let password = text(f[0]);
                format!(
                    "{} {} {}",
                    session_tokens::shaped(&password),
                    session_tokens::lookup(&password).map_or("~".to_string(), |d| hex(&d)),
                    hex(&session_tokens::digest(&password))
                )
            }
            "mint" => {
                let mut draws = ints(f[0]).into_iter();
                assert_eq!(draws.len(), session_tokens::LENGTH);
                u(&session_tokens::mint(&mut |bound| {
                    assert_eq!(bound, 62);
                    draws.next().expect("a draw a character")
                }))
            }
            "xp" => {
                let (uncapped, v) = (boolean(f[0]), num::<i64>(f[1]));
                format!(
                    "{} {} {} {} {} {} {}",
                    xp::set(uncapped, v),
                    xp::from_int(uncapped, v as i32),
                    xp::as_int(v),
                    xp::authentic_wire(v),
                    xp::custom_wire(v),
                    xp::stored(v),
                    xp::loaded(uncapped, v)
                )
            }
            "xpadd" => xp::add(boolean(f[0]), num(f[1]), num(f[2])).to_string(),
            "cut" => {
                let given = units(f[0]);
                let cut = login_history::cut_utf16(&given);
                // A cut inside a code point outside the BMP keeps its first half in units, which the store gets as
                // `?`, as the str's cut has it.
                let mut whole = cut.to_vec();
                if let Some(last @ 0xd800..=0xdbff) = whole.last_mut() {
                    *last = u16::from(b'?');
                }
                assert_eq!(u(&login_history::cut(&text(f[0]))), units_hex(&whole), "cut {}", f[0]);
                units_hex(cut)
            }
            "total" => login_history::total(&ints(f[0])).to_string(),
            "end" => End::VALUES[num::<usize>(f[0])].db().to_string(),
            "constants" => format!("{} {}", login_history::CAPACITY, login_history::MAX_TEXT),
            "keeps" => format!("{} {}", self.unkept.keeps(), self.history.keeps()),
            "history" => {
                let ms: i64 = num(f[1]);
                let session = self.history.next(ms);
                assert_eq!(self.unkept.next(ms), session);
                let e = match f[0] {
                    "opened" => Event::Opened(Opened {
                        session,
                        character_id: num(f[2]),
                        username: text(f[3]),
                        client: a_client(&f[4..16]),
                        reconnect: boolean(f[16]),
                        response: num(f[17]),
                        row: None,
                    }),
                    "closed" => Event::Closed(Closed {
                        session,
                        logout_ms: num(f[2]),
                        end: End::VALUES[num::<usize>(f[3])],
                        detail: nullable(f[4]),
                        row: None,
                        x: num(f[5]),
                        y: num(f[6]),
                        max_level: ints(f[7]),
                    }),
                    "refused" => Event::Refused(Refused {
                        at_ms: ms,
                        name: text(f[3]),
                        character_id: num(f[2]),
                        client: a_client(&f[4..16]),
                        reconnect: boolean(f[16]),
                        response: num(f[17]),
                    }),
                    other => panic!("no event {other}"),
                };
                self.unkept.add(e.clone());
                assert!(self.queue.lock().expect("the queue").is_empty(), "a history that keeps nothing queued");
                self.history_row(session, e)
            }
            other => panic!("no kind {other}"),
        })
    }
}

/// Makes every line of the file again, but those `ours` leaves to another test; the count of each kind made.
fn made_again(ours: &mut Ours) -> BTreeMap<&'static str, usize> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for line in VECTORS.lines() {
        let (inputs, theirs) = line.split_once(" => ").unwrap_or((line, ""));
        let mut fields: Vec<&str> = inputs.split(' ').collect();
        let kind = fields.remove(0);
        let Some(made) = ours.result(kind, &fields) else { continue };
        *seen.entry(kind).or_default() += 1;
        if made != theirs {
            wrong.push(format!("{inputs}\n  theirs {theirs}\n  ours   {made}"));
        }
    }
    let shown: Vec<&str> = wrong.iter().take(40).map(String::as_str).collect();
    assert!(wrong.is_empty(), "{} of {} lines differ:\n{}", wrong.len(), VECTORS.lines().count(), shown.join("\n"));
    seen
}

#[test]
fn every_vector_is_made_again() {
    let seen = made_again(&mut Ours::new(None));
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [
            ("adminonly", 23),
            ("authreg", 1437),
            ("constants", 1),
            ("cut", 17),
            ("disallowed", 4120),
            ("end", 11),
            ("generic", 30),
            ("history", 60),
            ("keeps", 1),
            ("login", 1870),
            ("mint", 20),
            ("of177", 34),
            ("of235", 34),
            ("ofLegacy", 34),
            ("ofRetro", 34),
            ("order", 1444),
            ("recovery", 1096),
            ("register", 540),
            ("token", 15),
            ("total", 7),
            ("xp", 62),
            ("xpadd", 1922),
        ]
    );
}

/// The requests that are a player's, which only a world makes one for.
#[test]
fn a_players_generic_requests_are_made_again() {
    let out = support::Out::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let p = world.make_player(Player::new("alice", 1, 18, 14));
    let seen = made_again(&mut Ours::new(Some(p)));
    assert_eq!(seen["generic"], 150);
}

/// A slot list: `id` or `id:wielded`, `;` between, `-` for none.
fn slots(s: &str) -> Vec<Slot> {
    if s == "-" {
        return Vec::new();
    }
    s.split(';')
        .enumerate()
        .map(|(at, slot)| {
            let (id, wielded) = slot.split_once(':').unwrap_or((slot, "false"));
            Slot { slot: at as i32, id: num(id), amount: 1, noted: false, wielded: boolean(wielded) }
        })
        .collect()
}

#[test]
fn every_vector_over_a_realms_definitions_is_made_again() {
    let Some(data_root) = support::common::data_root() else { return };
    let mut realms = HashMap::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for line in WORLD_VECTORS.lines() {
        let (inputs, theirs) = line.split_once(" => ").expect("a result");
        let mut f: Vec<&str> = inputs.split(' ').collect();
        let kind = f.remove(0);
        *seen.entry(kind).or_default() += 1;
        let mut realm = |conf: &str| {
            realms
                .entry(conf.to_string())
                .or_insert_with(|| {
                    let loaded =
                        fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
                    (loaded.config, loaded.image)
                })
                .clone()
        };
        let made = match kind {
            "uncapped" => xp::uncapped(&realm(f[0]).0).to_string(),
            "limits" => hex(&login_request::world_limits(&realm(f[0]).1.definitions, num(f[1]))),
            "look" => {
                let (_, image) = realm(f[0]);
                let rules = Rules {
                    definitions: &image.definitions,
                    equipment_tab: boolean(f[1]),
                    custom_sprites: boolean(f[2]),
                };
                let a: Vec<&str> = f[3].split(',').collect();
                let appearance = Appearance {
                    hair_colour: num(a[0]),
                    top_colour: num(a[1]),
                    trouser_colour: num(a[2]),
                    skin_colour: num(a[3]),
                    head_sprite: num(a[4]),
                    body_sprite: num(a[5]),
                    male: boolean(a[6]),
                };
                let (inventory, equipment) = (slots(f[4]), slots(f[5]));
                let mut worn = [0; look::SPRITES];
                look::base(&mut worn, appearance.head_sprite, appearance.body_sprite);
                let stored = rules.stored(&appearance, &inventory, &equipment);
                match stored.and_then(|look| rules.wear(&mut worn, &inventory, &equipment).map(|()| look)) {
                    Ok(look) => format!(
                        "{} {} {} {}",
                        csv(&look),
                        csv(&worn),
                        look::token(&look, 0, true),
                        look::token(&look, 0, false)
                    ),
                    Err(fault) => format!("throws {}", fault.exception),
                }
            }
            "token" => {
                let (look, at) = (ints(f[0]), num(f[1]));
                format!("{} {}", look::token(&look, at, true), look::token(&look, at, false))
            }
            other => panic!("no kind {other}"),
        };
        if made != theirs {
            wrong.push(format!("{inputs}\n  theirs {theirs}\n  ours   {made}"));
        }
    }
    let shown: Vec<&str> = wrong.iter().take(40).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} of {} lines differ:\n{}",
        wrong.len(),
        WORLD_VECTORS.lines().count(),
        shown.join("\n")
    );
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [("limits", 12), ("look", 8544), ("token", 4), ("uncapped", 2)]);
}
