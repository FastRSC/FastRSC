//! `ClimbSceneryOverrideEntryTest`.

use std::sync::OnceLock;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_nav::transport::{self, Transport};
use fastrsc_nav::transports::scripted_ladder_transport::ScriptedLadderTransport;
use fastrsc_nav::transports::{climbs, ladder_specials};

use crate::real_defs;

struct Built {
    map: &'static CollisionMap,
    generated: Vec<Box<dyn Transport>>,
    specials: Vec<Box<dyn Transport>>,
}

fn build() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let env = real_defs::server_data();
        Built { map: env.collision_map(), generated: climbs::all(env), specials: ladder_specials::all(env) }
    })
}

/// The Mage Arena ladder stands on a blocked tile and has a tele point, which lands on a fixed tile whichever side it
/// is climbed from.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L113>.
#[test]
fn mage_arena_down_ladder_has_walkable_neighbour_entries() {
    let b = build();
    let map = b.map;
    assert!(map.fully_blocked(223, 110), "precondition: the ladder's own tile (223,110) is blocking scenery");

    let ladder = b
        .generated
        .iter()
        .filter(|t| t.is_entry(223, 109) || t.is_entry(224, 110) || t.is_entry(222, 110) || t.is_entry(223, 111))
        .find(|t| dest_of(t.as_ref(), 223, 110).x == 446);
    assert!(ladder.is_some(), "expected an override ladder transport with engageable neighbours of (223,110)");
    let ladder = ladder.unwrap();

    let entries = ladder.entries();
    assert!(!entries.is_empty(), "ladder must have at least one entry tile");
    for e in entries {
        assert!(!(e.x == 223 && e.y == 110), "no entry may sit on the blocked object tile (223,110)");
        assert!(!map.fully_blocked(e.x, e.y), "entry ({},{}) must be walkable", e.x, e.y);
        assert!(
            map.can_reach_scenery(e.x, e.y, 223, 223, 110, 110, None),
            "entry ({},{}) must be a tile the server takes the click from",
            e.x,
            e.y
        );
    }
}

#[test]
fn every_generated_ladder_has_at_least_one_standable_entry() {
    let b = build();
    let bad = without_standable_entry(b.map, &b.generated);
    assert!(bad.is_empty(), "generated ladders with no standable entry tile:{bad}");
}

#[test]
fn every_special_ladder_has_at_least_one_standable_entry() {
    let b = build();
    let bad = without_standable_entry(b.map, &b.specials);
    assert!(bad.is_empty(), "special ladders with no standable entry tile:{bad}");
}

fn without_standable_entry(map: &CollisionMap, transports: &[Box<dyn Transport>]) -> String {
    let mut bad = String::new();
    for t in transports {
        let mut any_standable = false;
        for e in t.entries() {
            if map.in_bounds(e.x, e.y) && !map.fully_blocked(e.x, e.y) {
                any_standable = true;
                break;
            }
        }
        if !any_standable {
            bad.push_str(&format!("\n  {} entries={}", t.name(), t.entries().len()));
        }
    }
    bad
}

/// The tele point of (446,3367) is read before the server's own branch for 1187, which would land on (222,110) and so
/// never runs.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L113>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L261>.
#[test]
fn brimstail_exit_matches_server_override_not_dead_code() {
    let b = build();
    for t in &b.specials {
        assert!(
            !(t.is_entry(446, 3367) || t.is_entry(445, 3367) || t.is_entry(447, 3367)),
            "specials must not hand-code the Brimstail override tile: {}",
            t.name()
        );
    }
    let ladder = b
        .generated
        .iter()
        .filter(|t| t.is_entry(445, 3367) || t.is_entry(447, 3367) || t.is_entry(446, 3366) || t.is_entry(446, 3368))
        .find(|t| dest_of(t.as_ref(), 446, 3367).x == 223 && dest_of(t.as_ref(), 446, 3367).y == 109);
    assert!(ladder.is_some(), "expected ClimbScenery override for (446,3367)→(223,109) with neighbour entries");
    for e in ladder.unwrap().entries() {
        assert!(!b.map.fully_blocked(e.x, e.y), "Brimstail entry ({},{}) must be walkable", e.x, e.y);
    }
}

#[test]
fn hardcoded_stairs_use_server_destination_not_formula() {
    let b = build();
    let cases: [[i32; 4]; 2] = [
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L54
        [576, 3529, 576, 3580],
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L58
        [605, 3509, 606, 3556],
    ];
    for c in cases {
        let [ox, oy, sx, sy] = c;
        let stair = b.specials.iter().find(|t| {
            let l = scripted_ladder(t.as_ref());
            l.object_x() == ox && l.object_y() == oy
        });
        assert!(stair.is_some(), "expected special for stairs @({ox},{oy})");
        let dest = stair.unwrap().destination_from(Point::of(ox, oy));
        assert!(
            dest.x == sx && dest.y == sy,
            "stairs @({ox},{oy}) must teleport to server dest ({sx},{sy}), got ({},{})",
            dest.x,
            dest.y
        );
    }
}

/// Java's cast `(ScriptedLadderTransport) t`, which throws for any other transport.
fn scripted_ladder(t: &dyn Transport) -> &ScriptedLadderTransport {
    transport::downcast::<ScriptedLadderTransport>(t).expect("a ScriptedLadderTransport")
}

fn dest_of(t: &dyn Transport, fx: i32, fy: i32) -> Point {
    t.destination_from(Point::of(fx, fy))
}
