//! `YieldFightGraceTest`: only the walker's own retreat leaves a grace in which no NPC aggroes.

use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::walk::berth;
use fastrsc_nav::walk::walk_yield::{Action, Decision};
use fastrsc_nav::walk::r#yield::{self, Yield};

use crate::real_defs;

const POS: Point = Point::of(100, 100);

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

fn aggressor() -> Seen {
    let env = real_defs::server_data();
    let def = (0..900)
        .filter_map(|id| env.npc(id))
        .find(|d| d.aggressive && d.attackable && d.combat_level >= 60)
        .expect("an aggressive definition to stand beside the walk");
    Seen { def, x: 102, z: 101 }
}

fn tick(y: &mut Yield, in_combat: bool, since_retreat: i32) -> Decision {
    let goal = Rect::of(110, 100, 110, 100);
    let chunk = [POS, Point::of(101, 100), Point::of(102, 100), Point::of(103, 100), Point::of(104, 100)];
    let live = [aggressor()];
    y.roll(&live, &[]);
    let yes = |_: i32, _: i32, _: i32, _: i32| true;
    y.decide(
        POS,
        goal,
        &chunk,
        &live,
        &[],
        3,
        in_combat,
        since_retreat,
        NavPolicy::default_policy(),
        -1,
        &yes,
        &yes,
        &yes,
    )
}

#[test]
fn a_bot_that_never_fought_is_not_in_a_fights_grace() {
    let mut y = Yield::new();
    for i in 0..10 {
        tick(&mut y, false, i32::MAX);
        assert_ne!("RAN_AWAY", y.branch(), "tick {i}");
    }
}

#[test]
fn a_fight_that_ends_without_a_retreat_leaves_no_grace() {
    let mut y = Yield::new();
    for _ in 0..4 {
        tick(&mut y, true, i32::MAX);
        assert_eq!("FIGHTING", y.branch());
    }
    let after = tick(&mut y, false, i32::MAX);
    assert_ne!("RAN_AWAY", y.branch(), "a won fight leaves the next aggro check free to fire");
    assert_ne!(Action::Advance, after.action, "so the graze beside the walk is yielded to at once");
}

#[test]
fn our_own_retreat_covers_the_steps_the_npcs_judge_within_five_ticks() {
    let mut y = Yield::new();
    tick(&mut y, true, i32::MAX);
    for since in 0..=3 {
        let d = tick(&mut y, false, since);
        assert_eq!("RAN_AWAY", y.branch(), "{since} ticks after the retreat");
        assert_eq!(Action::Advance, d.action);
    }
    let judged = tick(&mut y, false, 4);
    assert_ne!("RAN_AWAY", y.branch(), "a walk sent now is judged on the sixth tick, past the wait");
    assert_ne!(Action::Advance, judged.action);
}
