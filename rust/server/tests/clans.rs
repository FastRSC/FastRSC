//! The clans against the Java server's own classes: tests/vectors/ClanVectors.java built a world and its players
//! field by field and wrote what `Clans` answered over a book in memory, one kept in tables that record each write
//! and a scripted one that stands for a deployment's: what was thrown, every player's outbox as bytes and what the
//! tables or the book were asked after each operation, then every clan; the same operations run here, and every
//! answer is compared.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::fault::Fault;
use fastrsc_server::model::mob::NO_DAMAGE;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::persist::Completion;
use fastrsc_server::persist::clan_tables::{ClanRow, ClanTables, Loaded, MemberRow};
use fastrsc_server::player::clans;
use fastrsc_server::player::packets::{self, Cx, NotBuilt, Packets};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::{Inbound, Op, Options};
use fastrsc_server::rng::Streams;
use fastrsc_server::social::clan_book::{ClanBook, Note, NoteKind, Refused};
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::clan_state::{self, ClanState, Effect};
use fastrsc_server::view::ViewUpdater;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

const VECTORS: &str = include_str!("vectors/clans.txt");

fn hex(s: &str) -> String {
    bytes(s.as_bytes())
}

fn bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn maybe_hex(s: Option<&str>) -> String {
    s.map_or("~".to_string(), hex)
}

/// A text from its UTF-8 bytes in hex, `-` when empty, `~` for none.
fn maybe_text(s: &str) -> Option<String> {
    match s {
        "~" => None,
        "-" => Some(String::new()),
        _ => {
            let bytes = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect();
            Some(String::from_utf8(bytes).expect("UTF-8"))
        }
    }
}

fn text(s: &str) -> String {
    maybe_text(s).expect("a text")
}

fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().expect("a number")
}

type Asked = Rc<RefCell<Vec<String>>>;

fn row(c: &ClanRow) -> String {
    let mut b = format!(
        "{},{},{},{},{},{},{},{},[",
        c.id,
        hex(&c.name),
        hex(&c.tag),
        maybe_hex(c.leader.as_deref()),
        c.kick_setting,
        c.invite_setting,
        c.allow_search_join,
        c.clan_points
    );
    for m in &c.members {
        b.push_str(&format!("{}:{}:{}:{};", hex(&m.username), m.rank, m.kills, m.deaths));
    }
    b + "]"
}

/// Tables that hold what a script stored and record each write.
struct Recording {
    stored: Vec<ClanRow>,
    next_id: i32,
    asked: Asked,
}

impl ClanTables for Recording {
    fn load_clans(&self) -> Completion<Loaded> {
        Completion::done(Loaded { clans: self.stored.clone(), next_id: self.next_id })
    }

    fn create_clan(&self, c: ClanRow) -> Completion<()> {
        self.asked.borrow_mut().push(format!("create:{}", row(&c)));
        Completion::done(())
    }

    fn save_clan(&self, c: ClanRow) -> Completion<()> {
        self.asked.borrow_mut().push(format!("save:{}", row(&c)));
        Completion::done(())
    }

    fn delete_clan(&self, id: i32) -> Completion<()> {
        self.asked.borrow_mut().push(format!("delete:{id}"));
        Completion::done(())
    }

    fn update_rank(&self, username: &str, rank: i32) -> Completion<()> {
        self.asked.borrow_mut().push(format!("rank:{}:{rank}", hex(username)));
        Completion::done(())
    }
}

fn op_text(op: &ClanOp) -> String {
    match op {
        ClanOp::Create { clan, name, tag, leader } => format!("C {clan} {} {} {}", hex(name), hex(tag), hex(leader)),
        ClanOp::Join { clan, username, group, preferred_icon } => {
            format!("J {clan} {} {group} {preferred_icon}", hex(username))
        }
        ClanOp::Leave { clan, username } => format!("L {clan} {}", hex(username)),
        ClanOp::Rank { clan, actor, username, rank } => format!("R {clan} {} {} {rank}", hex(actor), hex(username)),
        ClanOp::Settings { clan, actor, setting, state } => format!("S {clan} {} {setting} {state}", hex(actor)),
        ClanOp::Chat { clan, from, from_group, from_preferred_icon, text } => {
            format!("T {clan} {} {from_group} {from_preferred_icon} {}", hex(from), hex(text))
        }
    }
}

fn op_of(a: &[&str]) -> ClanOp {
    let clan = num(a[1]);
    match a[0] {
        "C" => ClanOp::Create { clan, name: text(a[2]), tag: text(a[3]), leader: text(a[4]) },
        "J" => ClanOp::Join { clan, username: text(a[2]), group: num(a[3]), preferred_icon: num(a[4]) },
        "L" => ClanOp::Leave { clan, username: text(a[2]) },
        "R" => ClanOp::Rank { clan, actor: text(a[2]), username: text(a[3]), rank: num(a[4]) },
        "S" => ClanOp::Settings { clan, actor: text(a[2]), setting: num(a[3]), state: num(a[4]) },
        "T" => ClanOp::Chat {
            clan,
            from: text(a[2]),
            from_group: num(a[3]),
            from_preferred_icon: num(a[4]),
            text: text(a[5]),
        },
        other => panic!("no clan op {other}"),
    }
}

/// A book that stands for a deployment's: its state its own, who is online elsewhere as the script says.
struct Scripted {
    state: ClanState,
    elsewhere: Rc<RefCell<HashSet<String>>>,
    asked: Asked,
}

impl ClanBook for Scripted {
    fn state(&self) -> &ClanState {
        &self.state
    }

    fn submit(&mut self, op: ClanOp) -> Result<Effect, Fault> {
        self.asked.borrow_mut().push(format!("submit:{}", op_text(&op).replace(' ', ",")));
        let id = op.clan();
        self.state.apply(op, id)
    }

    fn online_elsewhere(&self, username: &str) -> bool {
        self.elsewhere.borrow().contains(&fastrsc_java::string::to_lower_case(username))
    }

    fn invite(&mut self, inviter: &str, inviter_group: i32, invited: &str) -> bool {
        self.asked.borrow_mut().push(format!("invite:{}:{inviter_group}:{}", hex(inviter), hex(invited)));
        self.elsewhere.borrow().contains(&fastrsc_java::string::to_lower_case(invited))
    }

    fn note(&mut self, to: &str, line: Note) {
        let kind = match line.kind {
            NoteKind::Message => 0,
            NoteKind::Box => 1,
            NoteKind::BigBox => 2,
        };
        self.asked.borrow_mut().push(format!("note:{}:{kind}:{}", hex(to), hex(&line.text)));
    }
}

fn reason(s: &str) -> Option<&'static str> {
    let given = maybe_text(s)?;
    let all = [
        clan_state::NAME_TAKEN,
        clan_state::IN_A_CLAN,
        clan_state::NOT_THE_LEADER,
        clan_state::ALREADY_THE_LEADER,
        clan_state::NO_SUCH_CLAN,
        clan_state::FULL,
        clan_state::JOINER_IN_A_CLAN,
        clan_state::NOT_A_MEMBER,
        clan_state::UNCHANGED,
    ];
    Some(all.into_iter().find(|r| *r == given).expect("a refusal's reason"))
}

struct Run {
    world: GameWorld,
    updater: ViewUpdater,
    packets: Packets,
    players: Vec<PlayerId>,
    asked: Asked,
    elsewhere: Rc<RefCell<HashSet<String>>>,
}

fn build(conf: &str, book: &str, next_id: i32, stored: Vec<ClanRow>) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    let packets = Packets {
        security_change_millis: 0,
        password_changes: true,
        test_capability: true,
        keys: Arc::new(loaded.keys),
        jag_words: fastrsc_server::protocol::JagWords::load(&data_root),
        relabel_misses: Default::default(),
    };
    let asked: Asked = Rc::default();
    let elsewhere: Rc<RefCell<HashSet<String>>> = Rc::default();
    match book {
        "memory" => {}
        "tables" => {
            let tables = Recording { stored, next_id, asked: asked.clone() };
            clans::keep_in(&mut world, Box::new(tables), Arc::new(|_| {})).expect("the tables load");
        }
        "scripted" => {
            let book = Scripted { state: ClanState::default(), elsewhere: elsewhere.clone(), asked: asked.clone() };
            clans::wire(&mut world, Some(Box::new(book)));
        }
        other => panic!("no book {other}"),
    }
    let updater = ViewUpdater::new(&world);
    Some(Run { world, updater, packets, players: Vec::new(), asked, elsewhere })
}

impl Run {
    fn takes(&mut self) -> String {
        let each: Vec<String> =
            self.players.clone().into_iter().map(|p| bytes(&self.world.player_mut(p).out.take())).collect();
        each.join("/")
    }

    fn tried(&mut self, result: Result<(), Fault>) -> String {
        let result = match result {
            Ok(()) => "ok".to_string(),
            Err(fault) => format!("!{}", fault.exception),
        };
        let asked = std::mem::take(&mut *self.asked.borrow_mut()).join("&");
        format!("{result} {} | {asked}", self.takes())
    }

    fn inside(&self, p: PlayerId) -> bool {
        self.world.roster.has(&self.world.players, p)
    }

    fn state(&self) -> String {
        let s = self.world.social.clans.state();
        let mut b = s.next_id().to_string();
        for c in s.clans() {
            b.push_str(&format!(
                " {},{},{},{},{}.{}.{},{},{},[",
                c.id,
                hex(&c.name),
                hex(&c.tag),
                maybe_hex(c.leader().map(|l| l.username.as_str())),
                c.settings[0],
                c.settings[1],
                c.settings[2],
                c.points,
                c.version
            ));
            for m in &c.members {
                b.push_str(&format!("{}:{}:{}:{};", hex(&m.username), m.rank, m.kills, m.deaths));
            }
            b.push(']');
        }
        b.push_str(" |");
        for p in &self.players {
            let q = self.world.player(*p);
            b.push_str(&format!(
                " {}{}{}{}",
                clans::clan_of(&self.world, *p).map_or("~".to_string(), |c| c.id.to_string()),
                if clans::invited(&self.world, *p) { "i" } else { "" },
                if q.unregister_requested { "u" } else { "" },
                if q.appearance_changed { "a" } else { "" }
            ));
        }
        b
    }

    /// The update phase for every player in the world, then the cleanup of the update flags.
    fn view(&mut self) -> String {
        self.updater.start_updates(&mut self.world);
        let mut each = Vec::new();
        for p in self.players.clone() {
            if !self.inside(p) {
                each.push(".".to_string());
                continue;
            }
            let mut thrown = String::new();
            if let Err(e) = self.updater.send_update_packets(&mut self.world, p) {
                thrown = format!("!{}:", e.exception);
                self.world.player_mut(p).out.drop_frame();
            }
            each.push(format!("{thrown}{}", bytes(&self.world.player_mut(p).out.take())));
        }
        for p in &self.players {
            let q = self.world.player_mut(*p);
            q.mob.has_moved = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
            q.mob.teleporting = false;
            q.mob.chat = None;
            q.mob.plugin_chat = false;
            q.mob.projectile = None;
            q.mob.damage_update = NO_DAMAGE;
            q.action_bubble = -1;
            q.hp_update = -1;
        }
        self.world.advance_tick();
        each.join("/")
    }

    fn exec(&mut self, a: &[&str]) -> Option<String> {
        let world = &mut self.world;
        match a[0] {
            "player" => {
                assert_eq!(num::<usize>(a[1]), self.players.len());
                let prayers = world.image.definitions.prayers.len();
                let mut q = Player::new(text(a[2]), num(a[3]), 18, prayers);
                let version: i32 = num(a[4]);
                let profile = ClientProfile::of(version, LoginLimits::NONE, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                q.client_version = version;
                let k = self.players.len() as i32;
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(world.image.clone()))),
                }
                q.group_id = num(a[5]);
                q.mob.x = num(a[6]);
                q.mob.y = num(a[7]);
                let p = world.make_player(q);
                world.hold_player(p);
                self.players.push(p);
                return None;
            }
            "state" => return Some(self.state()),
            "view" => return Some(self.view()),
            "find" => {
                return Some(clans::by_name_or_tag(world, &text(a[1])).map_or("~".to_string(), |c| c.id.to_string()));
            }
            "refused" => {
                return Some(maybe_hex(world.social.clans.state().refusal(&op_of(&a[1..]))));
            }
            "pass" => {
                let done = (0..num::<i32>(a[1])).try_for_each(|_| world.run_non_player_events());
                return Some(self.tried(done));
            }
            "shutdown" => {
                clans::shutdown(world);
                return Some(self.tried(Ok(())));
            }
            "elsewhere" => {
                let (name, online): (String, bool) = (text(a[1]), num(a[2]));
                let key = fastrsc_java::string::to_lower_case(&name);
                if online {
                    self.elsewhere.borrow_mut().insert(key);
                } else {
                    self.elsewhere.borrow_mut().remove(&key);
                }
                let done = clans::elsewhere(world, &name, online);
                return Some(self.tried(done));
            }
            "remote" => {
                let done = world
                    .social
                    .clans
                    .book_mut()
                    .submit(op_of(&a[1..]))
                    .and_then(|effect| clans::arrived(world, &effect));
                return Some(self.tried(done));
            }
            "silent" => {
                let done = world.social.clans.book_mut().submit(op_of(&a[1..])).map(|_| ());
                return Some(self.tried(done));
            }
            "invited" => {
                let done = clans::invited_from(world, &text(a[1]), num(a[2]), &text(a[3]));
                return Some(self.tried(done));
            }
            "noted" => {
                let kind = [NoteKind::Message, NoteKind::Box, NoteKind::BigBox][num::<usize>(a[2])];
                let done = clans::noted(world, &text(a[1]), &Note { kind, text: text(a[3]) });
                return Some(self.tried(done));
            }
            "reconcile" => {
                let refused: Vec<Refused> = a[1..]
                    .split(|s| *s == ";")
                    .filter(|r| !r.is_empty())
                    .map(|r| Refused { reason: reason(r[0]), op: op_of(&r[1..]) })
                    .collect();
                let done = clans::reconciled(world, &refused);
                return Some(self.tried(done));
            }
            _ => {}
        }
        let p = self.players[num::<usize>(a[1])];
        let mut seams = NotBuilt;
        let mut cx = Cx { packets: &self.packets, seams: &mut seams };
        let done = match a[0] {
            "blocks" => {
                let cache = &mut world.player_mut(p).cache;
                match a[2] {
                    "~" => {
                        cache.remove("p_block_invites");
                    }
                    value => {
                        cache.put("p_block_invites", CacheValue::Bool(num(value)));
                    }
                }
                return None;
            }
            "icon" => {
                world.player_mut(p).preferred_icon = num(a[2]);
                return None;
            }
            "unregistering" => {
                world.player_mut(p).unregistering = num(a[2]);
                return None;
            }
            "move" => {
                let q = world.player_mut(p);
                q.mob.x = num(a[2]);
                q.mob.y = num(a[3]);
                q.mob.teleporting = true;
                if world.roster.has(&world.players, p) {
                    world.regions.moved_player(&mut world.players, p);
                }
                return None;
            }
            "allowed" => {
                return Some(match clans::allowed(world, num(a[2]), p) {
                    Ok(allowed) => allowed.to_string(),
                    Err(fault) => format!("!{}", fault.exception),
                });
            }
            "admit" => {
                let q = world.player_mut(p);
                q.logged_in = true;
                q.unregistering = false;
                world.roster.put(&mut world.players, p, num(a[2])).expect("a free slot");
                world.regions.moved_player(&mut world.players, p);
                clans::attach(world, p)
            }
            "leave" => {
                let index = world.player(p).index;
                world.roster_take(p);
                // The Java player keeps its index out of the list.
                world.player_mut(p).index = index;
                world.regions.remove_player(&mut world.players, p);
                clans::unattach(world, p)
            }
            "opt" => {
                let o = Options {
                    op: Op::InterfaceOptions,
                    index: 11,
                    value: num(a[2]),
                    value2: num(a[3]),
                    value3: num(a[4]),
                    slot: 0,
                    to: 0,
                    pin: None,
                    id: 0,
                    amount: 0,
                    price: 0,
                    name: maybe_text(a[5]),
                    tag: maybe_text(a[6]),
                    player: maybe_text(a[7]),
                };
                clans::handle(world, p, &o, &mut cx)
            }
            "chat" => clans::message_chat(world, p, &text(a[2])),
            "invite" => clans::create_invite(world, p, self.players[num::<usize>(a[2])]),
            "accept" => clans::accept(world, p),
            "join" => {
                let c = clans::by_name_or_tag(world, &text(a[2])).expect("a clan found the line before");
                clans::join_request(world, c, p)
            }
            "kick" => {
                let c = clans::clan_of(world, p).expect("the kicker's clan");
                clans::remove_player(world, &c, Some(&text(a[2])))
            }
            other => panic!("no operation {other}"),
        };
        Some(self.tried(done))
    }
}

#[test]
fn every_answer_is_given_again() {
    let mut run: Option<Run> = None;
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut stored = Vec::new();
    let mut public = false;
    for (n, line) in VECTORS.lines().enumerate() {
        let (op, theirs) = match line.split_once(" = ") {
            Some((op, theirs)) => (op, Some(theirs)),
            None => (line, None),
        };
        let a: Vec<&str> = op.split(' ').collect();
        *seen.entry(a[0]).or_default() += 1;
        let ours = if a[0] == "store" {
            let members = a[9..]
                .iter()
                .map(|m| {
                    let m: Vec<&str> = m.split(':').collect();
                    MemberRow { username: text(m[0]), rank: num(m[1]), kills: num(m[2]), deaths: num(m[3]) }
                })
                .collect();
            stored.push(ClanRow {
                id: num(a[1]),
                name: text(a[2]),
                tag: text(a[3]),
                leader: maybe_text(a[4]),
                kick_setting: num(a[5]),
                invite_setting: num(a[6]),
                allow_search_join: num(a[7]),
                clan_points: num(a[8]),
                members,
            });
            None
        } else if a[0] == "world" {
            run = build(a[1], a[2], num(a[3]), std::mem::take(&mut stored));
            public = run.is_none();
            None
        } else if public {
            continue;
        } else {
            run.as_mut().expect("a world before its players").exec(&a)
        };
        if ours.as_deref() != theirs {
            wrong.push(format!(
                "line {}: {op}\n  theirs {}\n  ours   {}",
                n + 1,
                theirs.unwrap_or("<no answer>"),
                ours.as_deref().unwrap_or("<no answer>")
            ));
            if wrong.len() == 6 {
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines differ, the first:\n{}", wrong.len(), wrong.join("\n"));
    if public {
        return;
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [
            ("accept", 210),
            ("admit", 398),
            ("allowed", 367),
            ("blocks", 286),
            ("chat", 779),
            ("elsewhere", 280),
            ("find", 290),
            ("icon", 12),
            ("invite", 329),
            ("invited", 308),
            ("join", 59),
            ("kick", 97),
            ("leave", 325),
            ("move", 201),
            ("noted", 187),
            ("opt", 6898),
            ("pass", 195),
            ("player", 84),
            ("reconcile", 332),
            ("refused", 296),
            ("remote", 514),
            ("shutdown", 6),
            ("silent", 133),
            ("state", 13337),
            ("store", 9),
            ("unregistering", 198),
            ("view", 800),
            ("world", 6),
        ]
    );
}

/// 199's option 11 through the packets' own dispatch (Packets.java:667): a world without clans passes it over, one
/// with them hands it to the clans. Not from the Java classes: the dispatch is the port's own.
#[test]
fn a_world_without_clans_passes_the_clan_options_over() {
    for (conf, made) in [("default.conf", 0), ("rsccabbage.conf", 1)] {
        let Some(mut run) = build(conf, "memory", 0, Vec::new()) else { return };
        run.exec(&["player", "0", &hex("Alice"), "1", "10111", "10", "120", "500"]);
        run.exec(&["admit", "0", "1"]);
        let p = run.players[0];
        let o = Options {
            op: Op::InterfaceOptions,
            index: 11,
            value: 0,
            value2: 0,
            value3: 0,
            slot: 0,
            to: 0,
            pin: None,
            id: 0,
            amount: 0,
            price: 0,
            name: Some("Reds".to_string()),
            tag: Some("RD".to_string()),
            player: None,
        };
        let mut seams = NotBuilt;
        let mut cx = Cx { packets: &run.packets, seams: &mut seams };
        packets::handle(&mut run.world, p, &Inbound::Options(o), &mut cx).expect("handled");
        assert_eq!(run.world.social.clans.state().clans().len(), made, "{conf}");
        assert_eq!(run.world.player_mut(p).out.take().is_empty(), made == 0, "{conf}");
    }
}
