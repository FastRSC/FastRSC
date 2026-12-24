//! Players' movement, reach and triggers against the Java server's own classes: tests/vectors/ActionVectors.java ran
//! each script on `fastrsc.server.action`, `player.Walking` and `npc.NpcAi` with players built directly and wrote what
//! happened; the same script runs here, and every line is compared. The reach tests over tiles, objects and
//! boundaries, players' paths and steps, follows, walk-to actions, the region lists' orders, the NPCs' scans of
//! players and the triggers' dispatch.

mod support;

use fastrsc_server::Fault;
use fastrsc_server::action::{
    Arrival, CoreTriggers, Native, Type, actions, following, movement, reach, walk_to_action,
};
use fastrsc_server::content::{Content, Datum, ItemSource, NoContent, Trigger, TriggerKind};
use fastrsc_server::model::npc::Interaction;
use fastrsc_server::model::player::{CacheValue, Item, Player};
use fastrsc_server::model::regions::region_of;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, ObjectId, PlayerId};
use fastrsc_server::not_built::Mode;
use fastrsc_server::npc::npc_ai::{self, State};
use fastrsc_server::player::{player_tick, walking};
use fastrsc_server::rng::Streams;
use fastrsc_server::view;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use support::Out;

const PLAYERS: usize = 8;

const KINDS: [(TriggerKind, &str); 29] = [
    (TriggerKind::TalkNpc, "TALK_NPC"),
    (TriggerKind::OpNpc, "OP_NPC"),
    (TriggerKind::OpLoc, "OP_LOC"),
    (TriggerKind::OpBound, "OP_BOUND"),
    (TriggerKind::UseLoc, "USE_LOC"),
    (TriggerKind::UseBound, "USE_BOUND"),
    (TriggerKind::UseNpc, "USE_NPC"),
    (TriggerKind::UsePlayer, "USE_PLAYER"),
    (TriggerKind::TakeObj, "TAKE_OBJ"),
    (TriggerKind::AttackNpc, "ATTACK_NPC"),
    (TriggerKind::AttackPlayer, "ATTACK_PLAYER"),
    (TriggerKind::KillNpc, "KILL_NPC"),
    (TriggerKind::EscapeNpc, "ESCAPE_NPC"),
    (TriggerKind::Command, "COMMAND"),
    (TriggerKind::WearObj, "WEAR_OBJ"),
    (TriggerKind::RemoveObj, "REMOVE_OBJ"),
    (TriggerKind::TimedEvent, "TIMED_EVENT"),
    (TriggerKind::PlayerRangeNpc, "PLAYER_RANGE_NPC"),
    (TriggerKind::PlayerRangePlayer, "PLAYER_RANGE_PLAYER"),
    (TriggerKind::SpellNpc, "SPELL_NPC"),
    (TriggerKind::OpInv, "OP_INV"),
    (TriggerKind::DropObj, "DROP_OBJ"),
    (TriggerKind::SpellInv, "SPELL_INV"),
    (TriggerKind::SpellPlayer, "SPELL_PLAYER"),
    (TriggerKind::SpellLoc, "SPELL_LOC"),
    (TriggerKind::UseObj, "USE_OBJ"),
    (TriggerKind::UseInv, "USE_INV"),
    (TriggerKind::CatGrowth, "CAT_GROWTH"),
    (TriggerKind::WineFerment, "WINE_FERMENT"),
];

fn kind(name: &str) -> TriggerKind {
    KINDS.iter().find(|(_, n)| *n == name).expect("a trigger").0
}

/// The recording stand-in for a plugin class: it blocks the triggers the script names.
struct Recorder {
    out: Out,
    blocks: Rc<RefCell<HashSet<String>>>,
}

impl Native for Recorder {
    fn block(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<bool, Fault> {
        let name = t.kind.constant();
        let blocks = self.blocks.borrow().contains(&name);
        let who = world.player_name(t.player);
        self.out.borrow_mut().push(format!("native block {name} {who} {} {blocks}", t.data.len()));
        Ok(blocks)
    }

    fn run(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<(), Fault> {
        let who = world.player_name(t.player);
        self.out.borrow_mut().push(format!("native run {} {who} {}", t.kind.constant(), t.data.len()));
        Ok(())
    }
}

struct Run {
    world: GameWorld,
    players: [Option<PlayerId>; PLAYERS],
    blocks: Rc<RefCell<HashSet<String>>>,
}

fn build(a: &[&str], out: &Out) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for pair in &a[3..] {
        let (key, value) = pair.split_once('=').unwrap();
        overrides.insert(key.to_string(), value.to_string());
    }
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    support::log_to(&mut world, out);
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    // The sends are seams here, contained; the Java player's go to an outbox nobody reads.
    world.not_built = Mode::Contain;
    let blocks: Rc<RefCell<HashSet<String>>> = Rc::default();
    world.content = Rc::new(CoreTriggers {
        natives: vec![(
            "fastrsc.vectors.Recorder".to_string(),
            Rc::new(Recorder { out: out.clone(), blocks: blocks.clone() }) as Rc<dyn Native>,
        )],
    });
    Some(Run { world, players: [None; PLAYERS], blocks })
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn flag(s: &str) -> bool {
    s == "1"
}

fn thrown(e: &Fault) -> String {
    if e.exception == "fastrsc.server.Unreachable" {
        format!("threw {}: {}", e.exception, e.message.as_deref().unwrap_or("null"))
    } else {
        format!("threw {}", e.exception)
    }
}

fn tried<T: std::fmt::Display>(r: Result<T, Fault>) -> String {
    match r {
        Ok(v) => v.to_string(),
        Err(e) => thrown(&e),
    }
}

impl Run {
    fn p(&self, s: &str) -> PlayerId {
        self.players[s.parse::<usize>().unwrap()].expect("a player made")
    }

    fn npc(&self, s: &str) -> NpcId {
        self.world.npcs[s.parse::<usize>().unwrap()].expect("an NPC")
    }

    /// `p3` a player, `n12` the NPC at that index.
    fn mob(&self, s: &str) -> MobRef {
        if let Some(k) = s.strip_prefix('p') { MobRef::Player(self.p(k)) } else { MobRef::Npc(self.npc(&s[1..])) }
    }

    fn name(&self, m: Option<MobRef>) -> String {
        match m {
            None => "-".to_string(),
            Some(MobRef::Player(p)) => format!("p{}", self.world.player(p).index),
            Some(MobRef::Npc(n)) => format!("n{}", self.world.npc(n).index),
        }
    }

    fn player_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let mut line = format!(
            "p{} at={},{} sprite={} moved={} tele={} spr={} app={}/{} set={} was={} clicked={} act={} follow={}/{}/{} wta={} inter={} q=",
            q.index,
            q.mob.x,
            q.mob.y,
            q.mob.sprite,
            q.mob.has_moved,
            q.mob.teleporting,
            q.mob.sprite_changed,
            q.appearance_changed,
            q.appearance_id,
            q.path_set,
            q.was_walking,
            q.last_tile_clicked,
            q.activity,
            self.name(q.mob.following),
            q.mob.follow_event.is_some(),
            q.mob.end_follow_radius,
            q.walk_to_action.is_some(),
            self.name(q.interacting_npc.map(MobRef::Npc)),
        );
        for [x, y] in &q.walk_queue {
            line.push_str(&format!("{x},{y};"));
        }
        line.push_str(" ev=");
        for e in self.world.events.player_events(p) {
            line.push_str(self.world.events.get(e).expect("listed").name());
            line.push(';');
        }
        line
    }

    fn npc_line(&self, n: NpcId) -> String {
        let x = self.world.npc(n);
        let state = match x.state {
            State::Roam => "ROAM",
            State::Aggro => "AGGRO",
            State::Combat => "COMBAT",
            State::Retreat => "RETREAT",
            State::Tackle => "TACKLE",
            State::TackleRetreat => "TACKLE_RETREAT",
        };
        format!(
            "n{} id={} at={},{} sprite={} state={state} target={} hunt={}/{} exec={} path={} last={} inter={}",
            x.index,
            x.id,
            x.mob.x,
            x.mob.y,
            x.mob.sprite,
            self.name(x.target),
            self.name(x.hunt_target),
            x.hunt_caught,
            x.executed_aggro_script,
            x.path_len,
            self.name(x.mob.last_opponent),
            self.name(x.interacting_player.map(MobRef::Player)),
        )
    }

    fn tick(&mut self, out: &Out) {
        for p in self.players.into_iter().flatten() {
            if let Err(e) = player_tick::after_packets(&mut self.world, p) {
                out.borrow_mut().push(format!("p{} {}", self.world.player(p).index, thrown(&e)));
            }
        }
        self.world.run_non_player_events().expect("contained");
        self.world.events.cleanup();
        for p in self.players.into_iter().flatten() {
            out.borrow_mut().push(self.player_line(p));
            let q = self.world.player_mut(p);
            q.mob.has_moved = false;
            q.mob.teleporting = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
        }
        self.world.advance_tick();
    }

    fn object(&self, x: &str, y: &str) -> Option<ObjectId> {
        self.world.scenery_changes.at(&self.world.regions, int(x), int(y))
    }

    fn object_lines(&self, o: Option<ObjectId>, out: &Out) {
        let say = |line: String| out.borrow_mut().push(line);
        let Some(o) = o else {
            say("obj none".to_string());
            return;
        };
        let world = &self.world;
        let o = world.scenery_changes.get(o);
        let b = match reach::boundary(world, o) {
            Ok(b) => b,
            Err(e) => {
                say(format!("obj {} {}", o.id(), thrown(&e)));
                return;
            }
        };
        say(format!(
            "obj {} type={} dir={} at={},{} box={},{},{},{}",
            o.id(),
            o.r#type(),
            o.direction(),
            o.x(),
            o.y(),
            b[0],
            b[1],
            b[2],
            b[3]
        ));
        if b[2] - b[0] > 12 || b[3] - b[1] > 12 {
            return;
        }
        for y in b[1] - 2..=b[3] + 2 {
            let mut line = "  ".to_string();
            for x in b[0] - 2..=b[2] + 2 {
                let at = reach::at_object(world, x, y, o, false)
                    .and_then(|a| Ok(i32::from(a) + 2 * i32::from(reach::at_object(world, x, y, o, true)?)));
                match at {
                    Ok(at) => line.push_str(&at.to_string()),
                    Err(_) => line.push('X'),
                }
            }
            say(line);
        }
    }

    fn datum(&self, s: &str) -> Datum {
        let r = &s[1..];
        let pair = |r: &str| {
            let (x, y) = r.split_once(',').unwrap();
            (int(x), int(y))
        };
        match s.as_bytes()[0] {
            b'n' => Datum::Npc(self.npc(r)),
            b'p' => Datum::Player(self.p(r)),
            b'i' => Datum::Item(Item::new(int(r), 1, false, false)),
            b'g' => {
                let (x, y) = pair(r);
                Datum::GroundItem(self.world.ground.at(x, y)[0])
            }
            b'o' => {
                let (x, y) = pair(r);
                Datum::Object(self.world.scenery_changes.at(&self.world.regions, x, y).expect("an object"))
            }
            b'#' => Datum::Int(int(r)),
            b't' => Datum::Bool(true),
            b'f' => Datum::Bool(false),
            b's' => Datum::Text(r.to_string()),
            b'a' => Datum::Texts(if r.is_empty() { Vec::new() } else { r.split(',').map(str::to_string).collect() }),
            b'S' => Datum::Source(match r {
                "INVENTORY" => ItemSource::Inventory,
                "EQUIPMENT" => ItemSource::Equipment,
                "BANK" => ItemSource::Bank,
                other => panic!("no such source: {other}"),
            }),
            _ => panic!("no such datum: {s}"),
        }
    }

    fn walk_to(&mut self, p: PlayerId, arrival: Arrival, what: &'static str, out: &Out) {
        let out = out.clone();
        let action = self.world.walk_to_action(
            arrival,
            Box::new(move |w, p| {
                out.borrow_mut().push(format!("arrived {} {what} {}", w.player_name(p), w.tick()));
                Ok(())
            }),
        );
        self.world.set_walk_to_action(p, Some(action));
    }

    fn exec(&mut self, out: &Out, a: &[&str]) {
        let say = |line: String| out.borrow_mut().push(line);
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let mut q = Player::new(format!("p{k}"), 500 + k as i64, 18, 14);
                q.index = k as i32;
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                q.membership.admitted().expect("a loaded player");
                let p = self.world.make_player(q);
                self.world.hold_player(p);
                self.world.regions.moved_player(&mut self.world.players, p);
                self.players[k] = Some(p);
            }
            "place" => {
                let p = self.p(a[1]);
                let q = self.world.player_mut(p);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                self.world.regions.moved_player(&mut self.world.players, p);
            }
            "group" => self.world.player_mut(self.p(a[1])).group_id = int(a[2]),
            "cache" => {
                self.world.player_mut(self.p(a[1])).cache.put(a[2], CacheValue::Bool(flag(a[3])));
            }
            "cacheint" => {
                self.world.player_mut(self.p(a[1])).cache.put(a[2], CacheValue::Int(int(a[3])));
            }
            "attr" => {
                self.world.player_mut(self.p(a[1])).mob.attributes.put(a[2].to_string(), Rc::new(flag(a[3])));
            }
            "attrint" => {
                self.world.player_mut(self.p(a[1])).mob.attributes.put(a[2].to_string(), Rc::new(int(a[3])));
            }
            "inv" => self.world.player_mut(self.p(a[1])).inventory.push(Item::new(int(a[2]), 1, flag(a[3]), false)),
            "busy" => {
                let m = self.mob(a[1]);
                self.world.mob_mut(m).busy = flag(a[2]);
            }
            "level" => {
                let q = self.world.player_mut(self.p(a[1]));
                q.max_level[a[2].parse::<usize>().unwrap()] = int(a[3]);
                q.level[a[2].parse::<usize>().unwrap()] = int(a[3]);
            }
            "login" => {
                let now = self.world.game_time();
                self.world.player_mut(self.p(a[1])).last_login = now + a[2].parse::<i64>().unwrap();
            }
            "ctimer" => {
                let now = self.world.game_time();
                let m = self.mob(a[1]);
                self.world.mob_mut(m).combat_timer = now + a[2].parse::<i64>().unwrap();
            }
            "lastopp" => {
                let m = self.mob(a[1]);
                let other = (a[2] != "-").then(|| self.mob(a[2]));
                self.world.set_last_opponent(m, other);
            }
            "quest" => self.world.player_mut(self.p(a[1])).set_quest_stage(int(a[2]), int(a[3])).expect("a quest"),
            "adj" => say(format!(
                "adj {}",
                tried(reach::adjacent_distance(
                    &self.world,
                    int(a[1]),
                    int(a[2]),
                    int(a[3]),
                    int(a[4]),
                    flag(a[5]),
                    flag(a[6])
                ))
            )),
            "path" => {
                say(format!("path {}", tried(reach::path(&self.world, int(a[1]), int(a[2]), int(a[3]), int(a[4])))))
            }
            "step" => {
                let s = reach::next_step(&self.world, int(a[1]), int(a[2]), int(a[3]), int(a[4]))
                    .map(|s| s.map_or("none".to_string(), |(x, y)| format!("{x},{y}")));
                say(format!("step {}", tried(s)));
            }
            "reachm" => say(format!(
                "reachm {}",
                tried(reach::can_reach_mob(&self.world, int(a[1]), int(a[2]), int(a[3]), int(a[4])))
            )),
            "reachi" => say(format!(
                "reachi {}",
                tried(reach::can_reach_item(&self.world, int(a[1]), int(a[2]), int(a[3]), int(a[4])))
            )),
            "mask" => say(format!("mask {}", tried(self.world.traversal_mask(int(a[1]), int(a[2]))))),
            "obj" => {
                let booted = self.world.scenery_changes.booted();
                let loc = booted[a[1].parse::<usize>().unwrap() % booted.len()];
                let changes = &self.world.scenery_changes;
                let o = if loc.r#type == 0 {
                    changes.scenery_at(&self.world.regions, loc.x, loc.y)
                } else {
                    changes.boundary_at(&self.world.regions, loc.x, loc.y, loc.direction)
                };
                self.object_lines(o, out);
            }
            "objat" => self.object_lines(self.object(a[1], a[2]), out),
            "reg" => {
                let loc =
                    SceneryLoc { id: int(a[1]), x: int(a[2]), y: int(a[3]), direction: int(a[4]), r#type: int(a[5]) };
                say(format!("reg {}", tried(self.world.register_scenery(loc).map(|_| "ok"))));
            }
            "unreg" => {
                let line = match self.object(a[1], a[2]) {
                    None => "none".to_string(),
                    Some(o) => tried(self.world.unregister_scenery(o).map(|()| "ok")),
                };
                say(format!("unreg {line}"));
            }
            "walk" => {
                let p = self.p(a[1]);
                let (dx, dy): (Vec<i32>, Vec<i32>) = a[5..]
                    .iter()
                    .map(|c| {
                        let (x, y) = c.split_once(',').unwrap();
                        (int(x), int(y))
                    })
                    .unzip();
                let r = walking::walk_to(&mut self.world, p, int(a[3]), int(a[4]), &dx, &dy, flag(a[2]));
                say(format!("walk {}", tried(r.map(|()| "ok"))));
                say(self.player_line(p));
            }
            "walkent" => {
                let p = self.p(a[1]);
                let r = walking::walk_to_entity(&mut self.world, p, int(a[2]), int(a[3]));
                say(format!("walkent {}", tried(r.map(|()| "ok"))));
                say(self.player_line(p));
            }
            "walks" => {
                let p = self.p(a[1]);
                let r = walking::walk(&mut self.world, p, int(a[2]), int(a[3]));
                say(format!("walks {}", tried(r.map(|()| "ok"))));
                say(self.player_line(p));
            }
            "next" => {
                let m = self.mob(a[1]);
                let r = movement::next_movement(&mut self.world, m).map(|(x, y)| format!("{x},{y}"));
                say(format!("next {}", tried(r)));
            }
            "follow" => {
                let (m, t) = (self.mob(a[1]), self.mob(a[2]));
                let r = following::set(&mut self.world, m, t, int(a[3]), flag(a[4]), flag(a[5]));
                say(format!("follow {}", tried(r.map(|()| "ok"))));
            }
            "unfollow" => {
                let m = self.mob(a[1]);
                say(format!("unfollow {}", tried(following::reset(&mut self.world, m).map(|()| "ok"))));
            }
            "wtam" => {
                let r#type = match a[5] {
                    "OTHER" => Type::Other,
                    "ATTACK" => Type::Attack,
                    "ATTACKMAGIC" => Type::AttackMagic,
                    other => panic!("no such type: {other}"),
                };
                let arrival = Arrival::Mob {
                    mob: self.mob(a[2]),
                    radius: int(a[3]),
                    ignore_projectile_allowed: flag(a[4]),
                    r#type,
                };
                self.walk_to(self.p(a[1]), arrival, "mob", out);
            }
            "wtao" => match self.object(a[2], a[3]) {
                None => say("wtao none".to_string()),
                Some(object) => self.walk_to(self.p(a[1]), Arrival::Object { object }, "object", out),
            },
            "wtap" => self.walk_to(
                self.p(a[1]),
                Arrival::Point { x: int(a[2]), y: int(a[3]), radius: int(a[4]) },
                "point",
                out,
            ),
            "catch" => {
                // Pidless catching (GameStateUpdater.java:1400-1412).
                for p in self.players.into_iter().flatten() {
                    let pvp = self.world.player(p).walk_to_action.as_ref().is_some_and(|w| w.is_pvp_attack());
                    let r = (|| {
                        if pvp && walk_to_action::should_execute(&mut self.world, p)? {
                            walk_to_action::execute(&mut self.world, p)?;
                            return Ok(true);
                        }
                        Ok(false)
                    })();
                    say(format!("catch {} {}", self.world.player_name(p), tried(r)));
                }
            }
            "resetall" => {
                let p = self.p(a[1]);
                let r = actions::reset_all_but(&mut self.world, p, flag(a[2]), flag(a[3]));
                say(format!("resetall {}", tried(r.map(|()| "ok"))));
            }
            "interact" => {
                let interaction = match a[3] {
                    "NPC_TALK_TO" => Interaction::NpcTalkTo,
                    "NPC_USE_ITEM" => Interaction::NpcUseItem,
                    "NPC_GNOMEBALL_OP" => Interaction::NpcGnomeballOp,
                    "NPC_OP" => Interaction::NpcOp,
                    other => panic!("no such interaction: {other}"),
                };
                let (n, p) = (self.npc(a[1]), self.p(a[2]));
                actions::set_interactions(&mut self.world, n, p, interaction);
            }
            "tick" => self.tick(out),
            "state" => say(self.player_line(self.p(a[1]))),
            "region" => {
                let (x, y) = (int(a[1]), int(a[2]));
                let r = region_of(x, y);
                let mut line = format!("region {r} players");
                for q in self.world.regions.players(&self.world.players, r) {
                    line.push_str(&format!(" {}", self.world.player(q).index));
                }
                let at = self.world.regions.player_at(&self.world.players, x, y);
                line.push_str(&format!(" at {}", self.name(at.map(MobRef::Player))));
                say(line);
            }
            "view" => {
                let mut line = "view".to_string();
                for q in view::players_in_view(&self.world, int(a[1]), int(a[2])) {
                    line.push_str(&format!(" {}", self.world.player(q).index));
                }
                say(line);
            }
            "npc" => {
                let (x, y, r) = (int(a[2]), int(a[3]), int(a[4]));
                let n = self
                    .world
                    .register_npc(NpcLoc {
                        id: int(a[1]),
                        start_x: x,
                        start_y: y,
                        min_x: x - r,
                        max_x: x + r,
                        min_y: y - r,
                        max_y: y + r,
                    })
                    .expect("a free index");
                say(format!("npc {}", self.world.npc(n).index));
            }
            "npcgone" => self.world.unregister_npc(self.npc(a[1])).expect("an NPC of the list"),
            "clear" => {
                for k in 0..PLAYERS {
                    if let Some(p) = self.players[k].take() {
                        self.world.stop_player_events(p);
                        self.world.regions.remove_player(&mut self.world.players, p);
                    }
                }
                self.world.events.cleanup();
                for i in (0..self.world.npc_count).rev() {
                    if let Some(n) = self.world.npcs[i] {
                        self.world.unregister_npc(n).expect("an NPC of the list");
                    }
                }
            }
            "npcs" => {
                npc_ai::process(&mut self.world).expect("contained");
                for i in 0..self.world.npc_count {
                    if let Some(n) = self.world.npcs[i] {
                        say(self.npc_line(n));
                        let m = &mut self.world.npc_mut(n).mob;
                        m.has_moved = false;
                        m.sprite_changed = false;
                    }
                }
                self.world.advance_tick();
            }
            "drop" => {
                self.world.drop_item(int(a[1]), 1, false, None, int(a[2]), int(a[3]), false, 100);
            }
            "native" => {
                let mut blocks = self.blocks.borrow_mut();
                blocks.clear();
                blocks.extend(a[1..].iter().map(|s| s.to_string()));
            }
            "trigger" | "none" => {
                let p = self.p(a[1]);
                let data: Vec<Datum> = a[3..].iter().map(|s| self.datum(s)).collect();
                let trigger = Trigger { kind: kind(a[2]), player: p, data: &data };
                if a[0] == "none" {
                    say(format!("none {} {}", a[2], tried(NoContent.dispatch(&mut self.world, &trigger))));
                } else {
                    say(format!("trigger {} {}", a[2], tried(self.world.dispatch(&trigger))));
                    say(self.player_line(p));
                }
            }
            "stop" => {
                self.world.stop_player_events(self.p(a[1]));
                self.world.events.cleanup();
            }
            "run" => {
                let p = self.p(a[1]);
                say(format!("run {}", tried(self.world.run_player_events(p).map(|()| "ok"))));
                self.world.events.cleanup();
                say(self.player_line(p));
            }
            other => panic!("no such operation: {other}"),
        }
    }
}

/// The seams the Java classes do not have: a send, which the Java player's outbox takes, and the Rowdy Guard's
/// line at its catch, which is combat's.
fn seam(line: &str) -> bool {
    line.starts_with("log NOT BUILT, contained: a send of ")
        || (line.starts_with("log ") && line.contains("Combat.rowdySpotted: combat is not built"))
}

fn replay(name: &str, script: &str, expected: &str) {
    let out: Out = Rc::default();
    let mut run = None;
    for line in script.lines() {
        out.borrow_mut().push(format!("> {line}"));
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let Some(r) = build(&a, &out) else { return };
            run = Some(r);
        } else {
            run.as_mut().expect("a world first").exec(&out, &a);
        }
    }
    out.borrow_mut().retain(|l| !seam(l));
    support::same(name, expected, &out.borrow());
}

#[test]
fn reach_decides_as_the_java_reach() {
    replay("actions-reach", include_str!("vectors/actions-reach.script"), include_str!("vectors/actions-reach.txt"));
}

#[test]
fn players_walk_follow_and_arrive_as_the_java_players() {
    replay("actions-walk", include_str!("vectors/actions-walk.script"), include_str!("vectors/actions-walk.txt"));
}

#[test]
fn npcs_scan_players_as_the_java_npcs() {
    replay("actions-aggro", include_str!("vectors/actions-aggro.script"), include_str!("vectors/actions-aggro.txt"));
}

#[test]
fn triggers_dispatch_as_the_java_core_triggers() {
    replay(
        "actions-dispatch",
        include_str!("vectors/actions-dispatch.script"),
        include_str!("vectors/actions-dispatch.txt"),
    );
}
