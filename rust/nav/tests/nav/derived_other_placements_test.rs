//! `DerivedOtherPlacementsTest`.

use std::collections::{BTreeMap, HashSet};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::climbs::Climbs;
use fastrsc_nav::transports::ladder_specials::LadderSpecials;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::derived_arms::arms;
use crate::real_defs;

fn worlds() -> [&'static ServerData; 2] {
    [real_defs::server_data(), real_defs::server_data_of(real_defs::COLESLAW)]
}

/// Java's `Map.toString()`: `{k=v, k=v}`.
fn java_map(m: &BTreeMap<String, String>) -> String {
    let parts: Vec<String> = m.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("{{{}}}", parts.join(", "))
}

fn set(items: &[&str]) -> HashSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Brimstail's southern cave mouth is the same crossing as the one the row was written for.
#[test]
fn brimstails_southern_cave_mouth_is_derived() {
    // The handler lands every cave 667 on (730,3334):
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/grandtree/Brimstail.java#L40
    for env in worlds() {
        let caves = arms(&LadderSpecials::BRIMSTAIL_CAVE_STRONGHOLD, env);
        assert_eq!(
            Some("[(696, 634)] -> (730, 3334)"),
            caves.get("BRIMSTAIL_CAVE_STRONGHOLD@694_632").map(String::as_str),
            "{}: {}",
            env.world().name(),
            java_map(&caves)
        );
        assert!(
            caves.contains_key("BRIMSTAIL_CAVE_STRONGHOLD@731_501"),
            "{}: {}",
            env.world().name(),
            java_map(&caves)
        );
    }
}

/// Every Lady Lumbridge ladder leaves for Port Sarim; the two a Crandor boarding lands by, for Crandor.
#[test]
fn ship_ladders_land_by_lumb_lady() {
    // Every ship's ladder lands by where the ship was boarded:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L367
    // and a Crandor boarding puts the player by the two at y 3473:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L376
    for env in worlds() {
        assert_eq!(
            set(&["@259_3473", "@259_3494", "@281_3473", "@281_3494"]),
            placements(&LadderSpecials::LADY_LUMBRIDGE_LEAVE_SHIP_LADDER, env),
            "{}",
            env.world().name()
        );
        assert_eq!(
            set(&["@259_3473", "@281_3473"]),
            placements(&LadderSpecials::LADY_LUMBRIDGE_LEAVE_SHIP_LADDER_CRANDOR, env),
            "{}",
            env.world().name()
        );
        assert!(
            arms(&LadderSpecials::LADY_LUMBRIDGE_LEAVE_SHIP_LADDER, env).values().all(|a| a.ends_with("-> (259, 641)"))
        );
        assert!(
            arms(&LadderSpecials::LADY_LUMBRIDGE_LEAVE_SHIP_LADDER_CRANDOR, env)
                .values()
                .all(|a| a.ends_with("-> (409, 638)"))
        );
    }
}

fn placements(constant: &dyn TransportDef, env: &ServerData) -> HashSet<String> {
    let mut out = HashSet::new();
    for name in arms(constant, env).keys() {
        let at = name.find('@').expect("a placement name");
        let end = name.find('#').unwrap_or(name.len());
        out.insert(name[at..end].to_string());
    }
    out
}

/// The White Wolf Mountain stairs the handler checks by tile stay the stated special's.
#[test]
fn white_wolf_stairs_special_wins_its_tile() {
    // (426,458) leads east, every other placement west:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/FishingContest.java#L712
    for env in worlds() {
        let west: HashSet<String> = arms(&LadderSpecials::WHITE_WOLF_MOUNTAIN_STAIRS_DOWN, env).into_keys().collect();
        assert_eq!(set(&["WHITE_WOLF_MOUNTAIN_STAIRS_DOWN@385_466"]), west, "{}", env.world().name());
        let east = arms(&LadderSpecials::WHITE_WOLF_MOUNTAIN_STAIRS_DOWN_E, env);
        assert!(!east.is_empty(), "{}", env.world().name());
        assert!(east.values().all(|a| a.ends_with("-> (426, 3294)")), "{}", env.world().name());
    }
}

/// No generic climb doubles a placement a scripted climb owns.
#[test]
fn no_generic_climb_on_a_scripted_placement() {
    for env in worlds() {
        let mut scripted: HashSet<Option<Point>> = HashSet::new();
        for l in LadderSpecials::VALUES {
            for t in l.expand(env) {
                scripted.insert(t.scenery_anchor());
            }
        }
        for climb in Climbs::CLIMB.expand(env) {
            assert!(
                !scripted.contains(&climb.scenery_anchor()),
                "{}: {} climbs a scripted placement",
                env.world().name(),
                climb.name()
            );
        }
    }
}

/// No telepoint stands on a placement Ladders.java scripts after its telepoint lookup.
#[test]
fn no_tele_point_preempts_an_id_matched_branch() {
    // The tele point is looked up before these ids' own branches:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L111
    let after_tele_points: HashSet<i32> = [487, 488, 349, 348, 776, 199].into_iter().collect();
    for env in worlds() {
        let tele_points: HashSet<Point> = env.object_tele_points().iter().map(|p| Point::of(p.x, p.y)).collect();
        let mut placed = 0;
        for loc in env.scenery_locs() {
            if after_tele_points.contains(&loc.id) {
                placed += 1;
                assert!(
                    !tele_points.contains(&Point::of(loc.pos.x, loc.pos.y)),
                    "{}: a telepoint on {:?}",
                    env.world().name(),
                    loc
                );
            }
        }
        assert_eq!(6, placed, "{}: the premise, one placement of each", env.world().name());
    }
}
