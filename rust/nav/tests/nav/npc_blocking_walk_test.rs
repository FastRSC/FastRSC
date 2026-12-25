//! `NpcBlockingWalkTest`: the world's `npc_blocking` rule decides whether an aggressor's tile is a wall, and the
//! berth keeps the walk out of its reach either way.

use std::sync::OnceLock;

use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::server_rules::NpcBlocking;
use fastrsc_nav::planner_types::DangerCharge;
use fastrsc_nav::walk::berth::{self, Sighting};
use fastrsc_nav::walk::step_view;
use fastrsc_nav::walk::window_search::{self, Momentum, WindowSearch};

use crate::real_defs;

// Low enough for every aggressive NPC to attack it.
const COMBAT_LEVEL: i32 = 3;

#[derive(Clone, Copy)]
struct Npc {
    x: i32,
    z: i32,
    def: &'static NpcDef,
}

impl Sighting for Npc {
    fn x(&self) -> i32 {
        self.x
    }

    fn z(&self) -> i32 {
        self.z
    }

    fn def(&self) -> Option<&NpcDef> {
        Some(self.def)
    }
}

/// The NPC, and the walk from six tiles west of it to six east.
fn setup() -> (Npc, Point, Point) {
    static SETUP: OnceLock<(Npc, Point, Point)> = OnceLock::new();
    *SETUP.get_or_init(|| {
        let env = real_defs::server_data();
        let map = env.collision_map();
        let plain = step_view::of_map(map, DangerCharge::NONE);
        for s in env.npc_spawns() {
            let Some(d) = env.npc(s.id) else {
                continue;
            };
            if !d.aggressive || !d.attackable || d.combat_level * 2 < COMBAT_LEVEL {
                continue;
            }
            let mut open = true;
            let mut dz = -3;
            while dz <= 3 && open {
                let a = Point::of(s.start_x - 6, s.start_z + dz);
                let b = Point::of(s.start_x + 6, s.start_z + dz);
                open = !map.fully_blocked(a.x, a.y)
                    && window_search::line(a, b, &plain, Rect::of_points(b, b), true).is_some();
                dz += 1;
            }
            if open {
                return (
                    Npc { x: s.start_x, z: s.start_z, def: d },
                    Point::of(s.start_x - 6, s.start_z),
                    Point::of(s.start_x + 6, s.start_z),
                );
            }
        }
        panic!("an aggressive spawn on open ground");
    })
}

fn walk(rule: NpcBlocking, berth_on: bool) -> Option<Vec<Point>> {
    let (npc, from, to) = setup();
    let map = real_defs::server_data().collision_map();
    let b = berth::build(from, &[npc], COMBAT_LEVEL, rule);
    let view = step_view::among_npcs(map, DangerCharge::NONE, &b, berth_on);
    WindowSearch::new(map).run(&view, from, Rect::of_points(to, to), None, None, true, Momentum::NONE)
}

fn nearest(path: &[Point], npc: Npc) -> i32 {
    path.iter().map(|p| Point::chebyshev(p.x, p.y, npc.x, npc.z)).min().unwrap_or(i32::MAX)
}

// Uranium's npc_blocking is 2: every aggressive NPC blocks.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/uranium.conf#L200
#[test]
fn uranium_walks_round_the_aggressors_tile() {
    let (npc, _, _) = setup();
    let path = walk(NpcBlocking::Aggressive, false).expect("a way round");
    assert!(!path.contains(&Point::of(npc.x, npc.z)), "the server refuses the step onto it: {path:?}");
}

// Coleslaw's npc_blocking is 0: no NPC blocks.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/rsccoleslaw.conf#L202
#[test]
fn coleslaw_walks_over_the_aggressors_tile() {
    let (npc, _, _) = setup();
    let path = walk(NpcBlocking::None, false).expect("a walk");
    assert!(path.contains(&Point::of(npc.x, npc.z)), "no NPC blocks, so the straight way: {path:?}");
}

#[test]
fn coleslaw_still_berths_the_aggressor() {
    let (npc, _, _) = setup();
    let path = walk(NpcBlocking::None, true).expect("a walk");
    assert!(nearest(&path, npc) >= 2, "it still attacks, so the walk keeps out of its reach: {path:?}");
}
