//! The view of a crowd past both caps against the Java server's: EngineCrowdViewTest.java put 320 players and 320 NPCs
//! about a viewer by the corner of four regions, for some ticks of steps, fights, teleports, logouts and NPCs gone,
//! and froze each tick's mobs and what the view held, in its order, in `engine-crowd-vectors.txt`, read here in place.
//! Each tick's mobs are put back as the file has them, the moves into a region list in their order (each mob's last
//! move), and the view the Rust updater makes is held to the file's, with the view's own checks and without them.
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! A missing data root fails the test.

#![forbid(unsafe_code)]

mod support;

use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::rng::Streams;
use fastrsc_server::view::ViewUpdater;
use fastrsc_world::spawn::NpcLoc;
use std::collections::BTreeMap;
use std::path::PathBuf;

const CROWD: usize = 320;
const X: i32 = 140;
const Y: i32 = 668;
const NPC_ID: i32 = 11;

fn vectors() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/view/engine-crowd-vectors.txt");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn num(s: &str) -> i64 {
    s.parse().unwrap_or_else(|e| panic!("{s} is no number: {e}"))
}

/// A mob as a tick's line has it.
struct Line {
    index: usize,
    x: i32,
    y: i32,
    last_move: i64,
    flags: i64,
}

fn line(a: &[&str]) -> Line {
    Line { index: num(a[1]) as usize, x: num(a[2]) as i32, y: num(a[3]) as i32, last_move: num(a[4]), flags: num(a[5]) }
}

/// The mob a region list moves, in last-move order.
enum Moving {
    Player(PlayerId),
    Npc(NpcId),
}

struct Crowd {
    world: GameWorld,
    updater: ViewUpdater,
    players: Vec<PlayerId>,
    npcs: Vec<NpcId>,
    last_moves: Vec<i64>,
}

/// None in the public mode without the data root.
fn crowd(checks: bool) -> Option<Crowd> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(loaded.config, loaded.image, Streams::seeded(1), 0, duration_tick);
    let skills = SkillTable::of(&world.config);
    let mut players = Vec::new();
    for i in 0..=CROWD {
        let mut p = Player::new(format!("crowd{i}"), 1000 + i as i64, skills.count(), 0);
        p.index = i as i32;
        p.logged_in = true;
        p.max_level.copy_from_slice(&skills.min_levels);
        let id = world.make_player(p);
        world.hold_player(id);
        players.push(id);
    }
    let mut npcs = Vec::new();
    for i in 0..CROWD {
        let loc = NpcLoc { id: NPC_ID, start_x: X, start_y: Y, min_x: X - 3, max_x: X + 3, min_y: Y - 3, max_y: Y + 3 };
        let n = world.register_npc(loc).expect("an NPC registers");
        assert_eq!(world.npc(n).index, i as i32, "NPCs take the indices in order");
        npcs.push(n);
    }
    let mut updater = ViewUpdater::new(&world);
    updater.check_packed(checks);
    Some(Crowd { world, updater, players, npcs, last_moves: vec![0; 2 * CROWD + 1] })
}

impl Crowd {
    /// The mobs as a tick's lines have them, those moved into a region list since moved again in their order, the
    /// NPCs gone out of their regions.
    fn put(&mut self, ps: &[Line], ns: &[Line]) {
        let mut moving = Vec::new();
        let anyone = MobRef::Player(self.players[0]);
        for l in ps {
            let p = self.players[l.index];
            let q = self.world.player_mut(p);
            q.mob.x = l.x;
            q.mob.y = l.y;
            q.logged_in = l.flags & 64 == 0;
            let fighting = l.flags & 1 != 0;
            q.mob.opponent = fighting.then_some(anyone);
            q.mob.sprite = if fighting { 8 } else { 0 };
            q.mob.teleporting = l.flags & 8 != 0;
            q.mob.has_moved = l.flags & 16 != 0;
            if l.last_move != self.last_moves[l.index] {
                self.last_moves[l.index] = l.last_move;
                moving.push((l.last_move, Moving::Player(p)));
            }
        }
        let mut present = vec![false; CROWD];
        for l in ns {
            present[l.index] = true;
            let n = self.npcs[l.index];
            let s = self.world.npc_mut(n);
            s.mob.x = l.x;
            s.mob.y = l.y;
            let fighting = l.flags & 1 != 0;
            s.mob.opponent = fighting.then_some(anyone);
            s.mob.sprite = if fighting { 8 } else { 0 };
            s.mob.teleporting = l.flags & 8 != 0;
            s.respawning = l.flags & 16 != 0;
            let k = CROWD + 1 + l.index;
            if l.last_move != self.last_moves[k] {
                self.last_moves[k] = l.last_move;
                moving.push((l.last_move, Moving::Npc(n)));
            }
        }
        for (i, &n) in self.npcs.iter().enumerate() {
            if !present[i] && !self.world.npc(n).mob.removed {
                self.world.npc_mut(n).mob.removed = true;
                self.world.regions.remove(&mut self.world.npc_arena, n);
            }
        }
        moving.sort_by_key(|(last_move, _)| *last_move);
        for (_, m) in moving {
            match m {
                Moving::Player(p) => self.world.regions.moved_player(&mut self.world.players, p),
                Moving::Npc(n) => self.world.regions.moved(&mut self.world.npc_arena, n),
            }
        }
    }

    /// The viewer's update, and its view's lines.
    fn view(&mut self) -> [String; 2] {
        let viewer = self.players[0];
        self.updater.start_updates(&mut self.world);
        self.updater.send_update_packets(&mut self.world, viewer).expect("the view updates");
        self.world.player_mut(viewer).out.take();
        let v = &self.world.player(viewer).view;
        let mut players = "V players".to_string();
        for p in v.players() {
            players.push_str(&format!(" {}", self.world.player(p).index));
        }
        let mut npcs = "V npcs".to_string();
        for n in v.npcs() {
            npcs.push_str(&format!(" {}", self.world.npc(n).index));
        }
        [players, npcs]
    }
}

fn run(checks: bool) {
    let text = vectors();
    let Some(mut c) = crowd(checks) else { return };
    let mut ps = Vec::new();
    let mut ns = Vec::new();
    let mut want: Vec<String> = Vec::new();
    let mut tick = String::new();
    let (mut most_players, mut most_npcs, mut ticks) = (0, 0, 0);
    for l in text.lines() {
        let a: Vec<&str> = l.split(' ').collect();
        match a[0] {
            "#" => {}
            "tick" => tick = l.to_string(),
            "P" => ps.push(line(&a)),
            "N" => ns.push(line(&a)),
            "V" => {
                want.push(l.to_string());
                if a[1] != "npcs" {
                    continue;
                }
                c.put(&ps, &ns);
                let got = c.view();
                assert_eq!(got[0], want[0], "{tick}: the players in view");
                assert_eq!(got[1], want[1], "{tick}: the NPCs in view");
                let v = &c.world.player(c.players[0]).view;
                most_players = most_players.max(v.players().count());
                most_npcs = most_npcs.max(v.npcs().count());
                ps.clear();
                ns.clear();
                want.clear();
                ticks += 1;
            }
            other => panic!("no line {other}"),
        }
    }
    assert_eq!(ticks, 6, "the ticks");
    assert_eq!(most_players, 255, "the players' cap binds");
    assert_eq!(most_npcs, 255, "the NPCs' cap binds");
}

#[test]
fn the_views_of_a_crowd_past_both_caps_are_the_vectors() {
    run(false);
}

#[test]
fn the_views_of_a_crowd_past_both_caps_are_the_vectors_with_the_checks() {
    run(true);
}
