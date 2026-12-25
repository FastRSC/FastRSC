//! `NotAClimbTest`.

use std::fmt;

use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transport::Transport;
use fastrsc_nav::transports::climbs::Climbs;
use fastrsc_nav::transports::engage_spec::Target;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::real_defs;

struct Scripted {
    id: i32,
    x: i32,
    z: i32,
    handler: &'static str,
}

impl fmt::Display for Scripted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Scripted[id={}, x={}, z={}, handler={}]", self.id, self.x, self.z, self.handler)
    }
}

const fn scripted(id: i32, x: i32, z: i32, handler: &'static str) -> Scripted {
    Scripted { id, x, z, handler }
}

const URANIUM_SCRIPTED: [Scripted; 9] = [
    scripted(130, 223, 3385, "ErnestTheChicken: trapdoor, off-by-one landing"),
    scripted(41, 316, 546, "Ladders.java:89 Rising Sun Inn, Carol's gate"),
    scripted(629, 576, 3529, "Ladders.java:54 fixed landing"),
    scripted(621, 605, 3509, "Ladders.java:58 fixed landing"),
    scripted(199, 312, 3348, "Ladders.java:221 disk of returning"),
    scripted(369, 534, 3371, "TempleOfIkov: stairs up, fixed landing"),
    scripted(649, 683, 2396, "GnomeAgilityCourse: the landing, fixed"),
    scripted(677, 495, 563, "BarbarianAgilityCourse:113 net, fixed landing"),
    scripted(709, 305, 118, "WildernessAgilityCourse: same-floor climb"),
];

/// No generic climb is a scripted ladder or a lateral obstacle that only looks like one.
#[test]
fn no_climb_is_an_exception() {
    let env = real_defs::server_data();
    let climbs = Climbs::CLIMB.expand(env);
    for s in &URANIUM_SCRIPTED {
        assert!(placed(env, s.id, s.x, s.z), "the premise: {s} is placed");
        assert!(!climbs_at(&climbs, s.id, s.x, s.z), "a generic climb on {s}");
    }
}

/// Coleslaw's lava forge ladder is the custom quest's, not a generic climb.
#[test]
fn coleslaws_scripted_ladder_is_not_a_climb() {
    let env = real_defs::server_data_of(real_defs::COLESLAW);
    assert!(placed(env, 5, 329, 3418), "the premise: the forge ladder is placed on Coleslaw");
    assert!(!climbs_at(&Climbs::CLIMB.expand(env), 5, 329, 3418), "Ladders.java:69 scripts it");
}

/// Ordinary ladders are generic climbs.
#[test]
fn ordinary_ladders_are_climbs() {
    let climbs = Climbs::CLIMB.expand(real_defs::server_data());
    assert!(climbs_at(&climbs, 5, 102, 532), "a Varrock ladder");
    assert!(climbs_at(&climbs, 342, 611, 601), "the Ardougne paladins' stairs: guarded, then generic");
}

fn placed(env: &ServerData, id: i32, x: i32, z: i32) -> bool {
    env.scenery_locs().iter().any(|l| l.id == id && l.pos.x == x && l.pos.y == z)
}

fn climbs_at(climbs: &[Box<dyn Transport>], id: i32, x: i32, z: i32) -> bool {
    for t in climbs {
        // Java's cast to `DeclarativeTransport`, which throws for any other transport.
        let spec = t.engage_spec().expect("a DeclarativeTransport");
        if let Target::Scenery(s) = &spec.target
            && s.object_id == id
            && s.x == x
            && s.y == z
        {
            return true;
        }
    }
    false
}
