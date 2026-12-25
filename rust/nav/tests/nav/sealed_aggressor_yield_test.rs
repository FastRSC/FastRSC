//! `SealedAggressorYieldTest`: an aggressor walled off from the walk is not yielded to.

use fastrsc_game_data::data::npc_id;
use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::walk::berth;
use fastrsc_nav::walk::walk_yield::{Action, ConnectCheck, Decision};
use fastrsc_nav::walk::r#yield::{self, Yield};

use crate::real_defs;

const POS: Point = Point::of(397, 851);
const COMBAT_LEVEL: i32 = 93;

struct Seen {
    def: &'static NpcDef,
    x: i32,
    z: i32,
}

impl berth::Sighting for Seen {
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

impl r#yield::Sighting for Seen {
    fn id(&self) -> i32 {
        self.def.id
    }

    fn server_index(&self) -> i32 {
        1
    }

    fn in_combat(&self) -> bool {
        false
    }
}

fn undead() -> &'static NpcDef {
    let env = real_defs::server_data();
    let map = env.collision_map();
    let undead = env.npc(npc_id::UNDEADONE).expect("an Undead One");
    assert_eq!(3, berth::aggro_radius(Some(undead)), "the premise: an Undead One aggroes from three tiles");
    assert!(!map.can_step(394, 851, 393, 851), "the premise: a wall between the gate tile and the pen");
    assert_ne!(map.component_id(392, 851), map.component_id(396, 851), "the premise: the pen walks nowhere near");
    undead
}

fn sighting(x: i32, z: i32) -> Seen {
    Seen { def: undead(), x, z }
}

fn decide(npc: Seen, connect: &ConnectCheck<'_>) -> Decision {
    let map = real_defs::server_data().collision_map();
    let gate = Rect::of(394, 851, 394, 851);
    let chunk = [POS, Point::of(396, 851), Point::of(395, 851), Point::of(394, 851)];
    let mut y = Yield::new();
    let live = [npc];
    y.roll(&live, &[]);
    y.decide(
        POS,
        gate,
        &chunk,
        &live,
        &[],
        COMBAT_LEVEL,
        false,
        i32::MAX,
        NavPolicy::default_policy(),
        -1,
        &|fx, fy, tx, ty| map.can_step(fx, fy, tx, ty),
        &|fx, fy, tx, ty| map.can_reach_mob(fx, fy, tx, ty, None),
        connect,
    )
}

#[test]
fn an_undead_one_penned_behind_the_wall_lets_the_walk_through() {
    let map = real_defs::server_data().collision_map();
    let d = decide(sighting(392, 851), &r#yield::by_component(map));
    assert_eq!(Action::Advance, d.action, "it can never reach the walk");
}

#[test]
fn read_wall_blind_it_holds_the_walk() {
    let d = decide(sighting(392, 851), &|_, _, _, _| true);
    assert_ne!(Action::Advance, d.action, "three tiles, two of them its reach");
}

#[test]
fn an_undead_one_on_the_walkers_side_still_holds_it() {
    let map = real_defs::server_data().collision_map();
    let d = decide(sighting(396, 848), &r#yield::by_component(map));
    assert_ne!(Action::Advance, d.action, "this one can walk up to us");
}
