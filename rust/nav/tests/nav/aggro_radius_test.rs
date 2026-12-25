//! `AggroRadiusTest`: the NPCs the server gives their own aggro radius, and the berth rings that start at it.

use fastrsc_game_data::data::npc_id;
use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::server_rules::NpcBlocking;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::walk::berth::{self, Sighting};
use fastrsc_nav::walk::walk_yield::{Action, Decision};
use fastrsc_nav::walk::r#yield::{self, Yield};

use crate::real_defs;

struct Seen<'d> {
    def: &'d NpcDef,
    x: i32,
    z: i32,
}

impl Sighting for Seen<'_> {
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

impl r#yield::Sighting for Seen<'_> {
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

const POS: Point = Point::of(100, 100);

fn decide(npc: Seen<'_>) -> Decision {
    let goal = Rect::of(110, 100, 110, 100);
    let chunk = [POS, Point::of(101, 100), Point::of(102, 100), Point::of(103, 100), Point::of(104, 100)];
    let mut y = Yield::new();
    let live = [npc];
    y.roll(&live, &[]);
    let yes = |_: i32, _: i32, _: i32, _: i32| true;
    y.decide(POS, goal, &chunk, &live, &[], 3, false, i32::MAX, NavPolicy::default_policy(), -1, &yes, &yes, &yes)
}

fn bandit() -> &'static NpcDef {
    let bandit = real_defs::server_data().npc(npc_id::BANDIT_AGGRESSIVE).expect("the camp bandit");
    assert!(bandit.aggressive && bandit.attackable, "the premise: the camp bandit aggroes");
    bandit
}

fn plain() -> &'static NpcDef {
    let env = real_defs::server_data();
    (0..900)
        .filter_map(|id| env.npc(id))
        .find(|d| {
            d.aggressive && d.attackable && d.combat_level >= 20 && berth::aggro_radius(Some(d)) == r#yield::AGGRO_RANGE
        })
        .expect("an aggressor of the default range")
}

#[test]
fn the_three_npcs_the_server_gives_their_own_radius() {
    let env = real_defs::server_data();
    assert_eq!(2, berth::aggro_radius(env.npc(npc_id::BANDIT_AGGRESSIVE)));
    assert_eq!(10, berth::aggro_radius(env.npc(npc_id::BLACK_KNIGHT)));
    assert_eq!(3, berth::aggro_radius(env.npc(npc_id::UNDEADONE)));
    assert_eq!(r#yield::AGGRO_RANGE, berth::aggro_radius(Some(plain())));
    assert_eq!(r#yield::AGGRO_RANGE, berth::aggro_radius(None));
}

#[test]
fn a_bandit_two_tiles_from_the_walk_is_a_graze() {
    let past = decide(Seen { def: plain(), x: 103, z: 102 });
    assert_eq!(Action::Advance, past.action, "two tiles clears a default aggressor's range");

    let bandit2 = decide(Seen { def: bandit(), x: 103, z: 102 });
    assert_ne!(Action::Advance, bandit2.action, "a bandit aggroes from two tiles");
}

#[test]
fn a_bandits_rings_start_at_its_own_range() {
    let at = Point::of(100, 100);
    let wide = berth::build(at, &[Seen { def: bandit(), x: 105, z: 100 }], 3, NpcBlocking::None);
    let narrow = berth::build(at, &[Seen { def: plain(), x: 105, z: 100 }], 3, NpcBlocking::None);

    assert_eq!(berth::BERTH_COST, wide.cost(103, 100), "two tiles: inside a bandit's range");
    assert_eq!(berth::NEAR_COST, narrow.cost(103, 100), "two tiles: one past a default range");
    assert_eq!(berth::FAR_COST, wide.cost(101, 100), "four tiles: the bandit's outer ring");
    assert_eq!(0, narrow.cost(101, 100), "four tiles: past a default aggressor's rings");
    assert!(wide.in_reach(102, 100), "three tiles: in a bandit's range once it steps");
    assert!(!narrow.in_reach(102, 100));
}
