//! The socials against the Java server's own classes: tests/vectors/SocialVectors.java built a world and its players
//! field by field and wrote what `Chat`, `WordFilter`, `GlobalChat` and `Friends` answered, every player's outbox as
//! bytes after each operation; the same operations run here, and every answer is compared.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::persist::character_store::Account;
use fastrsc_server::player::packets::{Cx, NotBuilt, Packets};
use fastrsc_server::player::word_filter::{self, Files, WordFilter};
use fastrsc_server::player::{chat, friends, global_chat};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::Op;
use fastrsc_server::rng::Streams;
use fastrsc_server::social::backbone::LocalBackbone;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

const VECTORS: &str = include_str!("vectors/social.txt");

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A text from its UTF-8 bytes in hex, `-` when empty.
fn text(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    let bytes = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().expect("a number")
}

fn maybe<T: std::str::FromStr>(s: &str) -> Option<T>
where
    T::Err: std::fmt::Debug,
{
    (s != "~").then(|| num(s))
}

/// What was thrown, as the generator writes it: `Throwable.toString`, its spaces underscores.
fn thrown(fault: &Fault) -> String {
    format!("!{}", fault.to_string().replace(' ', "_"))
}

/// The word lists a script gave, in place of a data root's files.
struct Lists(HashMap<String, Vec<String>>);

impl Files for Lists {
    fn read(&self, file: &str) -> Option<Vec<String>> {
        self.0.get(file).cloned()
    }

    fn write(&self, _file: &str, _lines: &[String]) -> bool {
        true
    }
}

struct Run {
    world: GameWorld,
    packets: Packets,
    players: Vec<PlayerId>,
    words: HashMap<String, Vec<String>>,
    accounts: Vec<Account>,
    /// Each player's holds beside those of its waiting delayed ignores, as the last step left them.
    others: Vec<i64>,
}

fn build(conf: &str) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let world = GameWorld::new(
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
    Some(Run { world, packets, players: Vec::new(), words: HashMap::new(), accounts: Vec::new(), others: Vec::new() })
}

impl Run {
    /// Each delayed ignore of a player that waits holds it, as its event reads it: a waiting one stopped (replaced,
    /// or its name taken off the list) lets its player go. A social packet changes no other hold, so across one
    /// each player's holds beside its waiting delayed ignores stay as they were.
    fn holds_balance(&mut self, line: usize, op: &str) {
        for (k, p) in self.players.iter().enumerate() {
            let player = self.world.player(*p);
            let waiting = fastrsc_server::player::friends::kept_delayed_ignores(player)
                .map_or(0, |kept| kept.split(';').count() as i64);
            let others = i64::from(self.world.player_holds(*p)) - waiting;
            if op.starts_with("social ") && k < self.others.len() {
                assert_eq!(
                    others, self.others[k],
                    "line {line}: {op}: {}'s holds beside its {waiting} waiting delayed ignores changed",
                    player.username
                );
            }
            if k < self.others.len() {
                self.others[k] = others;
            } else {
                self.others.push(others);
            }
        }
    }

    fn takes(&mut self) -> String {
        let each: Vec<String> =
            self.players.clone().into_iter().map(|p| hex(&self.world.player_mut(p).out.take())).collect();
        each.join("/")
    }

    fn tried(&mut self, result: Result<(), Fault>) -> String {
        let result = match result {
            Ok(()) => "ok".to_string(),
            Err(fault) => thrown(&fault),
        };
        format!("{result} {}", self.takes())
    }

    fn state(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let mut b = String::new();
        for (h, n) in &q.friends {
            let former = q.friend_former_names.get(h).map_or("?", String::as_str);
            b.push_str(&format!("{h}:{}:{},", hex(n.as_bytes()), hex(former.as_bytes())));
        }
        b.push_str(" [");
        for h in q.ignores.iter() {
            let former = q.ignore_former_hashes.get(h).map_or("null".to_string(), i64::to_string);
            b.push_str(&format!("{h}:{former},"));
        }
        let line = match &q.mob.chat {
            None => "~".to_string(),
            Some(c) => format!("{}:{}", hex(c.message.as_bytes()), c.muted),
        };
        let cache = |key: &str| match q.cache.get(key) {
            None => "null".to_string(),
            Some(CacheValue::Long(l)) => l.to_string(),
            Some(CacheValue::Int(i)) => i.to_string(),
            Some(CacheValue::Bool(v)) => v.to_string(),
            Some(CacheValue::Str(s)) => s.clone(),
            Some(other) => format!("{other:?}"),
        };
        b.push_str(&format!(
            "] {} {line} {} {} {} {}",
            q.private_messages.len(),
            cache("say_delay"),
            cache("setting_block_global_friend"),
            q.unregister_requested,
            self.world.social.friend_index.count()
        ));
        b
    }

    fn exec(&mut self, a: &[&str]) -> Option<String> {
        match a[0] {
            "words" => {
                self.words.insert(format!("{}.txt", a[1]), a[2..].iter().map(|w| text(w)).collect());
                return None;
            }
            "loaded" => {
                let mut filter = WordFilter::new(Box::new(Lists(std::mem::take(&mut self.words))));
                filter.load(&|_| {});
                filter.space_filtering = maybe(a[1]);
                self.world.social.word_filter = filter;
                return None;
            }
            "account" => {
                self.accounts.push(Account { username: text(a[1]), former_name: text(a[2]), group_id: num(a[3]) });
                return None;
            }
            "backbone" => {
                let accounts = std::mem::take(&mut self.accounts);
                self.world.social.backbone = Box::new(LocalBackbone::new(accounts));
                self.world.social.check_index = true;
                return None;
            }
            "player" => {
                assert_eq!(num::<usize>(a[1]), self.players.len());
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = Player::new(text(a[2]), num(a[3]), self.world.skills.count(), prayers);
                let version: i32 = num(a[4]);
                let profile = ClientProfile::of(version, LoginLimits::NONE, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                q.client_version = version;
                let k = self.players.len() as i32;
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                q.group_id = num(a[5]);
                q.mob.x = num(a[6]);
                q.mob.y = num(a[7]);
                let level: i32 = num(a[8]);
                q.max_level.iter_mut().for_each(|l| *l = level);
                q.level.iter_mut().for_each(|l| *l = level);
                let p = self.world.make_player(q);
                self.world.hold_player(p);
                self.players.push(p);
                return None;
            }
            "renamed" => {
                let done = friends::renamed(&mut self.world, &text(a[1]), &text(a[2]), num(a[3]));
                return Some(self.tried(done));
            }
            "global" => {
                let players = self.world.roster.by_index().to_vec();
                let done = global_chat::process(&mut self.world, &players);
                return Some(self.tried(done));
            }
            _ => {}
        }
        let p = self.players[num::<usize>(a[1])];
        let mut seams = NotBuilt;
        let mut cx = Cx { packets: &self.packets, seams: &mut seams };
        let world = &mut self.world;
        let done = match a[0] {
            "former" => {
                world.player_mut(p).former_name = text(a[2]);
                return None;
            }
            "friend" => {
                let q = world.player_mut(p);
                q.friends.insert(num(a[2]), text(a[3]));
                q.friend_former_names.insert(num(a[2]), text(a[4]));
                return None;
            }
            "ignore" => {
                let q = world.player_mut(p);
                q.ignores.push(num(a[2]));
                q.ignore_former_hashes.insert(num(a[2]), 0);
                return None;
            }
            "privacy" => {
                world.player_mut(p).privacy[num::<usize>(a[2])] = num(a[3]);
                return None;
            }
            "mute" => {
                let flags = &mut world.player_mut(p).flags;
                flags.mute_expires = maybe(a[2]);
                flags.global_mute = maybe(a[3]);
                flags.shadow_mute = maybe(a[4]);
                return None;
            }
            "cache" => {
                let value = match a[3] {
                    "i" => CacheValue::Int(num(a[4])),
                    "l" => CacheValue::Long(num(a[4])),
                    "b" => CacheValue::Bool(num(a[4])),
                    "s" => CacheValue::Str(text(a[4])),
                    other => panic!("no cache value {other}"),
                };
                world.player_mut(p).cache.put(a[2], value);
                return None;
            }
            "tongues" => {
                world.player_mut(p).speak_tongues = num(a[2]);
                return None;
            }
            "icon" => {
                world.player_mut(p).preferred_icon = num(a[2]);
                return None;
            }
            "state" => return Some(self.state(p)),
            "filter" => return Some(hex(word_filter::filter(world, p, &text(a[2]), "public chat").as_bytes())),
            "admit" => {
                world.player_mut(p).logged_in = true;
                world
                    .roster
                    .put(&mut world.players, p, num(a[2]))
                    .and_then(|()| friends::entered(world, p))
                    .and_then(|()| friends::logged_in(world, p))
            }
            "leave" => friends::left(world, p).and_then(|()| {
                let index = world.player(p).index;
                world.roster_take(p);
                // The Java player keeps its index out of the list.
                world.player_mut(p).index = index;
                friends::logged_out(world, p)
            }),
            "say" => {
                world.player_mut(p).mob.chat = None;
                chat::handle(world, p, &chat::client_line(&text(a[2])), &mut cx)
            }
            "social" => {
                let op = match a[2] {
                    "SOCIAL_ADD_FRIEND" => Op::SocialAddFriend,
                    "SOCIAL_REMOVE_FRIEND" => Op::SocialRemoveFriend,
                    "SOCIAL_ADD_IGNORE" => Op::SocialAddIgnore,
                    "SOCIAL_REMOVE_IGNORE" => Op::SocialRemoveIgnore,
                    "SOCIAL_ADD_DELAYED_IGNORE" => Op::SocialAddDelayedIgnore,
                    other => panic!("no social packet {other}"),
                };
                friends::handle(world, p, op, &text(a[3]), &mut cx)
            }
            "pm" => global_chat::private_message(world, p, &text(a[2]), &chat::client_line(&text(a[3])), &mut cx),
            "queue" => friends::process_message_queue(world, p, &mut cx),
            "block" => world_entry::set_privacy_setting(world, p, 1, num(a[2]), &mut friends::SocialSeams),
            other => panic!("no operation {other}"),
        };
        Some(self.tried(done))
    }
}

fn pure(a: &[&str]) -> Option<String> {
    match a[0] {
        "strip" => Some(hex(chat::strip_bad_characters(&text(a[1])).as_bytes())),
        "upper" => Some(match chat::upper_case_all_first(&chat::strip_bad_characters(&text(a[1]))) {
            Ok(cased) => hex(cased.as_bytes()),
            Err(fault) => format!("!{}", fault.to_string().split(':').next().expect("a class")),
        }),
        _ => None,
    }
}

#[test]
fn every_answer_is_given_again() {
    let mut run: Option<Run> = None;
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut public = false;
    for (n, line) in VECTORS.lines().enumerate() {
        let (op, theirs) = match line.split_once(" = ") {
            Some((op, theirs)) => (op, Some(theirs)),
            None => (line, None),
        };
        let a: Vec<&str> = op.split(' ').collect();
        *seen.entry(a[0]).or_default() += 1;
        let ours = if let Some(made) = pure(&a) {
            Some(made)
        } else if a[0] == "world" {
            run = build(a[1]);
            public = run.is_none();
            None
        } else if public {
            continue;
        } else {
            let run = run.as_mut().expect("a world before its players");
            let made = run.exec(&a);
            run.holds_balance(n + 1, op);
            made
        };
        if ours.as_deref() != theirs {
            wrong.push(format!(
                "line {}: {op}\n  theirs {}\n  ours   {}",
                n + 1,
                theirs.unwrap_or("<no answer>"),
                ours.as_deref().unwrap_or("<no answer>")
            ));
            if wrong.len() == 12 {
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
            ("account", 36),
            ("admit", 179),
            ("backbone", 7),
            ("block", 238),
            ("cache", 19),
            ("filter", 13060),
            ("former", 3),
            ("friend", 99),
            ("global", 930),
            ("icon", 3),
            ("ignore", 9),
            ("leave", 151),
            ("loaded", 7),
            ("mute", 55),
            ("player", 34),
            ("pm", 1093),
            ("privacy", 9),
            ("queue", 6411),
            ("renamed", 6),
            ("say", 964),
            ("social", 1143),
            ("state", 3228),
            ("strip", 88),
            ("tongues", 3),
            ("upper", 3001),
            ("words", 21),
            ("world", 7),
        ]
    );
}
