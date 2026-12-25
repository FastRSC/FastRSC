//! `DerivedDoorPlacementsTest`.

use std::collections::BTreeMap;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::special_door::SpecialDoor;

use crate::real_defs;

fn uranium() -> &'static ServerData {
    real_defs::server_data()
}

fn coleslaw() -> &'static ServerData {
    real_defs::server_data_of(real_defs::COLESLAW)
}

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn at(constant: &dyn TransportDef, tile: Point, env: &ServerData) -> BTreeMap<String, String> {
    let placement = all_transports::placement_key(constant.name(), tile);
    let mut out = BTreeMap::new();
    for t in constant.expand(env) {
        if t.placement_key().as_deref() == Some(placement.as_str()) {
            let e = t.entries()[0];
            out.insert(
                t.name().to_string(),
                format!(
                    "{} -> {} | {} | {}",
                    e,
                    t.destination_from(e),
                    t.prereq().description(),
                    t.engage_spec().expect("a declarative transport").describe()
                ),
            );
        }
    }
    out
}

fn assert_on_both_worlds(expected: BTreeMap<String, String>, constant: &dyn TransportDef, tile: Point) {
    for env in [uranium(), coleslaw()] {
        assert_eq!(expected, at(constant, tile, env), "{} on {}", constant.name(), env.world().name());
    }
}

/// The door in front of Velrak's cell opens with the jail keys, as the cell door does.
#[test]
fn velrak_front_door_is_derived() {
    // The handler takes every door 83 on y 3425:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/ScorpionCatcher.java#L571
    assert_on_both_worlds(
        map(&[
            (
                "DOOR_VELRAK_CELL@360_3425#lowToHigh",
                "(360, 3424) -> (360, 3425) | carrying ≥1 Jail keys | use item 595 on boundary 83 @(360,3425)",
            ),
            (
                "DOOR_VELRAK_CELL@360_3425#highToLow",
                "(360, 3425) -> (360, 3424) | carrying ≥1 Jail keys | use item 595 on boundary 83 @(360,3425)",
            ),
        ]),
        &SpecialDoor::DOOR_VELRAK_CELL,
        Point::of(360, 3425),
    );
}

/// Yanille's anvil hut door is one of the four listed picklocks: Thieving 16 in, a click out.
#[test]
fn yanille_anvil_hut_picklock_is_derived() {
    // The handler lists (581,761) and lets x 582 at y >= 761 through; the door is diagonal, so it
    // crosses from (581,760) to (581,762).
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/thieving/Thieving.java#L581
    assert_on_both_worlds(
        map(&[
            (
                "DOOR_THIEVE_PICKLOCK@581_761#lowToHigh",
                "(581, 760) -> (581, 762) | thieving ≥ 16 | interact(2) with boundary 94 @(581,761)",
            ),
            (
                "DOOR_THIEVE_PICKLOCK@581_761#highToLow",
                "(581, 762) -> (581, 760) | always | interact with boundary 94 @(581,761)",
            ),
        ]),
        &SpecialDoor::DOOR_THIEVE_PICKLOCK,
        Point::of(581, 761),
    );
}

/// An unlisted picklock door asks Thieving 1 of both sides.
#[test]
fn an_unlisted_picklock_asks_one() {
    // A door 94 the handler does not list keeps its default level and no free side:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/thieving/Thieving.java#L565
    assert_on_both_worlds(
        map(&[
            (
                "DOOR_THIEVE_PICKLOCK@565_586#lowToHigh",
                "(565, 585) -> (565, 586) | thieving ≥ 1 | interact(2) with boundary 94 @(565,586)",
            ),
            (
                "DOOR_THIEVE_PICKLOCK@565_586#highToLow",
                "(565, 586) -> (565, 585) | thieving ≥ 1 | interact(2) with boundary 94 @(565,586)",
            ),
        ]),
        &SpecialDoor::DOOR_THIEVE_PICKLOCK,
        Point::of(565, 586),
    );
}

/// The second loose fence panel on y 705 pushes through like the first.
#[test]
fn second_loose_fence_panel_is_derived() {
    // The handler takes every fence 101 on y 705:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TreeGnomeVillage.java#L850
    assert_on_both_worlds(
        map(&[
            (
                "LOOSE_FENCE_TGV@634_705#lowToHigh",
                "(634, 704) -> (634, 705) | always | interact with boundary 101 @(634,705)",
            ),
            (
                "LOOSE_FENCE_TGV@634_705#highToLow",
                "(634, 705) -> (634, 704) | always | interact with boundary 101 @(634,705)",
            ),
        ]),
        &SpecialDoor::LOOSE_FENCE_TGV,
        Point::of(634, 705),
    );
}

/// The dig site's tent door is a tent door like Al Shabim's.
#[test]
fn dig_site_tent_door_is_derived() {
    // The handler takes every tent door 196:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L3210
    assert_on_both_worlds(
        map(&[
            (
                "TENT_DOOR_AL_SHABIM@9_537#lowToHigh",
                "(8, 537) -> (9, 537) | always | interact with boundary 196 @(9,537)",
            ),
            (
                "TENT_DOOR_AL_SHABIM@9_537#highToLow",
                "(9, 537) -> (8, 537) | always | interact with boundary 196 @(9,537)",
            ),
        ]),
        &SpecialDoor::TENT_DOOR_AL_SHABIM,
        Point::of(9, 537),
    );
}

/// A side test is read at every placement: the chamber of fear is free to leave by either door.
#[test]
fn fear_room_sides_are_read_per_placement() {
    // y 3335..3341 is inside the room, whichever door is left by:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L427
    let south = at(&SpecialDoor::DOOR_TEMPLE_IKOV_FEAR_ROOM, Point::of(533, 3335), uranium());
    let north = at(&SpecialDoor::DOOR_TEMPLE_IKOV_FEAR_ROOM, Point::of(533, 3342), uranium());
    assert_eq!(
        Some("(533, 3335) -> (533, 3334) | always | interact with boundary 104 @(533,3335)"),
        south.get("DOOR_TEMPLE_IKOV_FEAR_ROOM@533_3335#highToLow").map(String::as_str)
    );
    assert_eq!(
        Some("(533, 3341) -> (533, 3342) | always | interact with boundary 104 @(533,3342)"),
        north.get("DOOR_TEMPLE_IKOV_FEAR_ROOM@533_3342#lowToHigh").map(String::as_str)
    );
    assert_eq!(
        Some("(533, 3334) -> (533, 3335) | wearing Pendant of lucien | interact with boundary 104 @(533,3335)"),
        south.get("DOOR_TEMPLE_IKOV_FEAR_ROOM@533_3335#lowToHigh").map(String::as_str)
    );
}

/// The doors a handler opens free from one side are free from that side.
#[test]
fn free_sides_follow_the_server() {
    // Bravek's door opens from x < 648:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L632
    // the plague house's doors from y 606..611:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L563
    // the mourners' gate from x <= 630:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/BioHazard.java#L1155
    assert_eq!(
        Some("(647, 585) -> (648, 585) | always | interact with boundary 121 @(648,585)"),
        at(&SpecialDoor::DOOR_TO_BRAVEK, Point::of(648, 585), uranium())
            .get("DOOR_TO_BRAVEK@648_585#lowToHigh")
            .map(String::as_str)
    );
    assert_eq!(
        Some("(637, 606) -> (637, 605) | always | interact with boundary 123 @(637,606)"),
        at(&SpecialDoor::DOOR_INFECTED_ELENA, Point::of(637, 606), uranium())
            .get("DOOR_INFECTED_ELENA@637_606#highToLow")
            .map(String::as_str)
    );
    assert_eq!(
        Some("(635, 611) -> (635, 612) | always | interact with boundary 123 @(635,612)"),
        at(&SpecialDoor::DOOR_INFECTED_ELENA, Point::of(635, 612), uranium())
            .get("DOOR_INFECTED_ELENA@635_612#lowToHigh")
            .map(String::as_str)
    );
    assert_eq!(
        Some("(630, 1514) -> (631, 1514) | always | interact with scenery 504 @(631,1514)"),
        at(&SpecialDoor::GATE_MOURNERS_HOUSE, Point::of(631, 1514), uranium())
            .get("GATE_MOURNERS_HOUSE@631_1514#lowToHigh")
            .map(String::as_str)
    );
}
