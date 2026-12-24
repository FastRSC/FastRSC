//! A login's own packets and events against the Java server's own classes: tests/vectors/WorldEntryVectors.java built
//! players field by field on `fastrsc.server.model.GameWorld` and wrote what `WorldEntry` and `PlayerEvents` answered;
//! the same operations run here, and every answer is compared. The world is not populated: the join's first view,
//! which is the view updater's own, is of the players admitted before.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::fault::Fault;
use fastrsc_server::login::admission;
use fastrsc_server::login::world_entry::{self, Peer, Seams};
use fastrsc_server::model::player::player::Force;
use fastrsc_server::model::player::{CacheValue, Item};
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::player::player_events;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::rng::Streams;
use fastrsc_server::view::ViewUpdater;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

const VECTORS: &str = include_str!("vectors/world_entry.txt");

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

fn boolean(s: &str) -> bool {
    s.parse().expect("a boolean")
}

/// What was thrown, as the generator writes it: `Throwable.toString`, its spaces underscores.
fn thrown(fault: &Fault) -> String {
    format!("!{}", fault.to_string().replace(' ', "_"))
}

fn tried(result: Result<(), Fault>) -> String {
    match result {
        Ok(()) => "ok".to_string(),
        Err(fault) => thrown(&fault),
    }
}

/// What the world entry reaches outside itself: the view updater's first view, the peers the script put online, and
/// the calls into content, which are noted.
struct Reached<'a> {
    view: &'a mut ViewUpdater,
    peers: &'a HashMap<i64, Peer>,
    calls: &'a mut Vec<&'static str>,
}

impl Seams for Reached<'_> {
    fn send_update_packets(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        self.view.start_updates(world);
        self.view.send_update_packets(world, p)
    }

    fn check_equipment(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        self.calls.push("checkEquipment");
        Ok(())
    }

    /// The generator's world has no market.
    fn collectable_items_notice(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        Ok(())
    }

    fn online(&mut self, _world: &GameWorld, _viewer: PlayerId, hash: i64) -> Result<Option<Peer>, Fault> {
        Ok(self.peers.get(&hash).cloned())
    }

    /// The generator's backbone holds no account and no other world.
    fn socials_changed(&mut self, _world: &mut GameWorld, _hash: i64) -> Result<(), Fault> {
        Ok(())
    }

    fn privacy_changed(&mut self, _world: &mut GameWorld, _p: PlayerId, _i: usize, _value: i32) -> Result<(), Fault> {
        Ok(())
    }

    fn private_block_changed(&mut self, _world: &mut GameWorld, _p: PlayerId, _index: i32) -> Result<(), Fault> {
        Ok(())
    }
}

struct Run {
    world: GameWorld,
    view: ViewUpdater,
    players: Vec<PlayerId>,
    peers: HashMap<i64, Peer>,
    calls: Vec<&'static str>,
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
    let view = ViewUpdater::new(&world);
    Some(Run { world, view, players: Vec::new(), peers: HashMap::new(), calls: Vec::new() })
}

impl Run {
    fn events(&self, p: PlayerId) -> String {
        let events = &self.world.events;
        let each: Vec<String> = events
            .player_events(p)
            .into_iter()
            .map(|id| {
                let e = events.get(id).expect("an event of the store");
                format!(
                    "{}/{}/{}/{}",
                    e.name().replace(' ', "_"),
                    e.delay_ticks(),
                    events.ticks_before_run(id).expect("an event of the store"),
                    e.running()
                )
            })
            .collect();
        format!("[{}]", each.join(","))
    }

    fn took(&mut self) -> String {
        let calls = std::mem::take(&mut self.calls);
        if calls.is_empty() { "-".to_string() } else { calls.join(",") }
    }

    fn taken(&mut self, p: PlayerId) -> String {
        hex(&self.world.player_mut(p).out.take())
    }

    fn state(&self, p: PlayerId) -> String {
        let p = self.world.player(p);
        let force = match p.unregister_force {
            None => "null",
            Some(Force::Forced) => "FORCED",
            Some(Force::WaitUntilCombatEnds) => "WAIT_UNTIL_COMBAT_ENDS",
            Some(Force::FailInCombat) => "FAIL_IN_COMBAT",
        };
        let mut b = format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} priv",
            p.mob.x,
            p.mob.y,
            p.changing_appearance,
            p.sleeping,
            p.open_pk_points,
            p.out.told_on_tutorial,
            p.out.told_on_black_hole,
            p.appearance_changed,
            p.prayer_drain,
            p.current_login,
            p.skull_event.is_some(),
            p.charge_event.is_some(),
            p.warned_to_move,
            p.unregister_requested,
            force,
            p.still_ticks,
            p.activity,
            p.hp_update
        );
        for v in p.privacy {
            b.push_str(&v.to_string());
        }
        b.push_str(" skin");
        for c in &p.unlocked_skin_colours {
            b.push(if *c { '1' } else { '0' });
        }
        b.push_str(" lv");
        for v in &p.level {
            b.push_str(&format!("{v}."));
        }
        b.push_str(" inv");
        for i in p.inventory.iter() {
            let (noted, wielded) = (if i.noted() { "n" } else { "" }, if i.wielded() { "w" } else { "" });
            b.push_str(&format!("{}*{}{noted}{wielded}.", i.id(), i.amount()));
        }
        b.push_str(" cache");
        for (key, value) in p.cache.iter() {
            let value = match value {
                CacheValue::Int(i) => format!("Integer:{i}"),
                CacheValue::Long(l) => format!("Long:{l}"),
                CacheValue::Bool(v) => format!("Boolean:{v}"),
                CacheValue::Str(s) => format!("String:{s}"),
                other => panic!("the script puts no {other:?}"),
            };
            b.push_str(&format!("{key}:{value};"));
        }
        b.replace(' ', "_")
    }

    fn send(&mut self, p: PlayerId, reattach: bool) -> String {
        let mut reached = Reached { view: &mut self.view, peers: &self.peers, calls: &mut self.calls };
        let sent = if reattach {
            world_entry::send_reattached(&mut self.world, p, &mut reached)
        } else {
            world_entry::send(&mut self.world, p, &mut reached)
        };
        format!("{} {} {}", tried(sent), self.took(), self.taken(p))
    }

    /// The login's level check of item `id` on the levels `mode` names: `u<n>` all at n, `a<n>` and `g<n>` all at 99
    /// but attack or agility at n, `x` three levels of 99.
    fn meets(&self, id: i32, mode: &str) -> String {
        let mut levels = vec![99; if mode == "x" { 3 } else { self.world.skills.count() }];
        if mode != "x" {
            let value: i32 = num(&mode[1..]);
            match &mode[..1] {
                "u" => levels.fill(value),
                "a" => levels[0] = value,
                "g" => levels[16] = value,
                other => panic!("no levels {other}"),
            }
        }
        let def = self.world.image.definitions.item(id).expect("an item of the world");
        match world_entry::meets_login_levels(&self.world.config, def, id, &levels) {
            Ok(meets) => meets.to_string(),
            Err(fault) => thrown(&fault),
        }
    }

    /// The operation done; its answer where it has one.
    fn exec(&mut self, a: &[&str]) -> Option<String> {
        if a[0] == "peer" {
            let world = (a[4] != "~").then(|| (text(a[4]), num(a[5])));
            let peer = Peer { block_private: num(a[2]), friends_with_viewer: boolean(a[3]), world };
            self.peers.insert(num(a[1]), peer);
            return None;
        }
        if a[0] == "player" {
            assert_eq!(num::<usize>(a[1]), self.players.len());
            let prayers = self.world.image.definitions.prayers.len();
            let p = self.world.make_player(Player::new(text(a[2]), num(a[3]), self.world.skills.count(), prayers));
            self.world.hold_player(p);
            self.players.push(p);
            return None;
        }
        if a[0] == "meets" {
            return Some(self.meets(num(a[1]), a[2]));
        }
        let p = self.players[num::<usize>(a[1])];
        let k = self.players.iter().position(|q| *q == p).expect("a player of the script") as i32;
        match a[0] {
            "profile" => {
                let limits = LoginLimits {
                    max_item_id: num(a[3]),
                    max_npc_id: num(a[4]),
                    max_scenery_id: num(a[5]),
                    max_boundary_id: num(a[6]),
                    max_animation_id: num(a[7]),
                    max_skin_color: num(a[8]),
                    android_client: boolean(a[9]),
                };
                let profile = ClientProfile::of(num(a[2]), limits, false).expect("a client's version");
                let family = profile.family;
                let image = self.world.image.clone();
                let q = self.world.player_mut(p);
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(image))),
                }
            }
            "pos" => {
                let q = self.world.player_mut(p);
                q.mob.x = num(a[2]);
                q.mob.y = num(a[3]);
            }
            "stat" => {
                let (q, skill) = (self.world.player_mut(p), num::<usize>(a[2]));
                q.level[skill] = num(a[3]);
                q.max_level[skill] = num(a[4]);
                q.xp[skill] = num(a[5]);
            }
            "misc" => {
                let q = self.world.player_mut(p);
                q.fatigue = num(a[2]);
                q.combat_style = num(a[3]);
                q.quest_points = num(a[4]);
                q.npc_kills = num(a[5]);
                q.iron_man = num(a[6]);
                q.iron_man_restriction = num(a[7]);
                q.group_id = num(a[8]);
                q.last_login = num(a[9]);
                q.last_recovery_change_request = num(a[10]);
                q.last_ip = text(a[11]);
                q.username_change_type = num(a[12]);
            }
            "flags" => {
                let q = self.world.player_mut(p);
                q.changing_appearance = boolean(a[2]);
                q.sleeping = boolean(a[3]);
            }
            "settings" => {
                let q = self.world.player_mut(p);
                q.game_settings = [boolean(a[2]), boolean(a[3]), boolean(a[4])];
                q.privacy = [num(a[5]), num(a[6]), num(a[7]), num(a[8]), num(a[9])];
            }
            "pray" => self.world.player_mut(p).prayers[num::<usize>(a[2])] = true,
            "inv" => {
                let item = Item::new(num(a[2]), num(a[3]), boolean(a[4]), boolean(a[5]));
                self.world.player_mut(p).inventory.push(item);
            }
            "eq" => {
                self.world.player_mut(p).equipment[num::<usize>(a[2])] =
                    Some(Item::new(num(a[3]), num(a[4]), false, true));
            }
            "preset" => {
                let q = self.world.player_mut(p);
                let (preset, slot) = (num::<usize>(a[3]), num::<usize>(a[4]));
                let item = Some(Item::new(num(a[5]), num(a[6]), boolean(a[7]), false));
                if boolean(a[2]) {
                    q.preset_equipment[preset][slot] = item;
                } else {
                    q.preset_inventory[preset][slot] = item;
                }
            }
            "quest" => self.world.player_mut(p).set_quest_stage(num(a[2]), num(a[3])).expect("a stage set"),
            "friend" => {
                let q = self.world.player_mut(p);
                q.friends.insert(num(a[2]), text(a[3]));
                if a[4] != "~" {
                    q.friend_former_names.insert(num(a[2]), text(a[4]));
                }
            }
            "ignore" => {
                let q = self.world.player_mut(p);
                q.ignores.push(num(a[2]));
                if a[3] != "~" {
                    q.ignore_former_hashes.insert(num(a[2]), num(a[3]));
                }
            }
            "cache" => {
                let value = match a[3] {
                    "i" => CacheValue::Int(num(a[4])),
                    "l" => CacheValue::Long(num(a[4])),
                    "b" => CacheValue::Bool(boolean(a[4])),
                    "s" => CacheValue::Str(text(a[4])),
                    other => panic!("no cache value {other}"),
                };
                self.world.player_mut(p).cache.put(a[2], value);
            }
            "times" => {
                let q = self.world.player_mut(p);
                q.last_client_activity = num(a[2]);
                q.last_moved = num(a[3]);
                q.last_save_time = num(a[4]);
                q.last_timed_event = num(a[5]);
            }
            "unlocked" => {
                let colours = world_entry::unlocked_skin_colours(self.world.player(p));
                self.world.player_mut(p).unlocked_skin_colours = colours;
            }
            "admit" => {
                let q = self.world.player_mut(p);
                q.index = num(a[2]);
                q.logged_in = true;
                self.world.regions.moved_player(&mut self.world.players, p);
            }
            "lvalidate" => return Some(tried(player_events::validate_login(self.world.player(p)))),
            "evalidate" => return Some(tried(player_events::validate(self.world.player(p)))),
            "validate" => return Some(tried(world_entry::validate(&self.world, self.world.player(p)))),
            "login" => {
                player_events::logged_in(&mut self.world, p).expect("a login the script validated");
                return Some(self.events(p));
            }
            "first" => {
                admission::first_login(&mut self.world, p);
                let q = self.world.player(p);
                return Some(format!("{} {} {}", q.mob.x, q.mob.y, q.changing_appearance));
            }
            "registered" => {
                player_events::registered(&mut self.world, p).expect("a registration the script validated");
                return Some(self.events(p));
            }
            "tregistered" => return Some(tried(player_events::registered(&mut self.world, p))),
            "send" => return Some(self.send(p, false)),
            "reattach" => return Some(self.send(p, true)),
            "state" => return Some(self.state(p)),
            "joined" => {
                player_events::joined(&mut self.world, p).expect("a join the script validated");
                return Some(self.events(p));
            }
            "tjoined" => return Some(tried(player_events::joined(&mut self.world, p))),
            "released" => {
                admission::released_name_explanation(&mut self.world, p).expect("lines sent");
                return Some(self.taken(p));
            }
            "run" => {
                for _ in 0..num::<u32>(a[2]) {
                    self.world.advance_tick();
                    self.world.run_player_events(p).expect("the player's events run");
                    self.world.events.cleanup();
                }
                return Some(format!("{} {}", self.events(p), self.taken(p)));
            }
            "timeouts" => {
                let mut saves = 0;
                for _ in 0..num::<u32>(a[2]) {
                    self.world.advance_tick();
                    player_events::update_timeouts(&mut self.world, p, &mut |_, _| {
                        saves += 1;
                        Ok(())
                    })
                    .expect("the time-outs checked");
                }
                return Some(format!("{saves} {}", self.taken(p)));
            }
            other => panic!("no operation {other}"),
        }
        None
    }
}

/// An operation that reads no world.
fn pure(a: &[&str]) -> Option<String> {
    Some(match a[0] {
        "idle" => {
            let timer = player_events::idle_timer(num(a[1]), num(a[2]));
            format!("{} {}", timer.counts_fights, timer.time_out_ticks)
        }
        "recovery" => world_entry::days_since_recovery_change(num(a[1]), num(a[2])).to_string(),
        "influence" => world_entry::influence(num(a[1]), num(a[2])).to_string(),
        _ => return None,
    })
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
            run.as_mut().expect("a world before its players").exec(&a)
        };
        if ours.as_deref() != theirs {
            wrong.push(format!(
                "line {}: {op}\n  theirs {}\n  ours   {}",
                n + 1,
                theirs.unwrap_or("<no answer>"),
                ours.as_deref().unwrap_or("<no answer>")
            ));
            // What follows a login that differs differs for it.
            if wrong.len() == 12 {
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines differ, the first:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(
        seen.into_iter().filter(|(_, n)| *n > 0).collect::<Vec<_>>(),
        [
            ("admit", 378),
            ("cache", 2751),
            ("eq", 163),
            ("evalidate", 375),
            ("first", 354),
            ("flags", 240),
            ("friend", 1737),
            ("idle", 7),
            ("ignore", 598),
            ("influence", 9),
            ("inv", 3561),
            ("joined", 354),
            ("login", 354),
            ("lvalidate", 378),
            ("meets", 13544),
            ("misc", 318),
            ("peer", 30),
            ("player", 381),
            ("pos", 294),
            ("pray", 726),
            ("preset", 1967),
            ("profile", 381),
            ("quest", 3071),
            ("reattach", 120),
            ("recovery", 6),
            ("registered", 354),
            ("released", 354),
            ("run", 184),
            ("send", 378),
            ("settings", 240),
            ("stat", 7056),
            ("state", 1172),
            ("timeouts", 178),
            ("times", 62),
            ("tjoined", 21),
            ("tregistered", 21),
            ("unlocked", 354),
            ("validate", 375),
            ("world", 3),
        ]
    );
}
