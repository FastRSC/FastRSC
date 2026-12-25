//! `DerivedQuestPlacementsTest`.

use std::collections::{BTreeMap, HashSet};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::engage_spec::Target;
use fastrsc_nav::transports::quest_obstacles::QuestObstacles;
use fastrsc_nav::transports::scenery_crossings::SceneryCrossings;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::derived_arms::{arms, placed};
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

fn set(items: &[&str]) -> HashSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Every tile of the Shilo tomb rocks climbs by its own row: y 3619 up, the rest down.
#[test]
fn shilo_cave_rocks_are_every_tile() {
    let expected = map(&[
        ("SHILO_CAVE_ROCKS@348_3617", "[(348, 3616), (349, 3616)] -> (348, 3620)"),
        ("SHILO_CAVE_ROCKS@349_3617", "[(348, 3616), (349, 3616)] -> (348, 3620)"),
        ("SHILO_CAVE_ROCKS@348_3619", "[(347, 3620), (348, 3620), (349, 3620)] -> (348, 3616)"),
        ("SHILO_CAVE_ROCKS@349_3619", "[(348, 3620), (349, 3620)] -> (348, 3616)"),
    ]);
    // The pile's middle row, y 3618, has no tile beside it to click from.
    for env in [uranium(), coleslaw()] {
        assert_eq!(expected, arms(&QuestObstacles::SHILO_CAVE_ROCKS, env), "{}", env.world().name());
    }
}

/// The statue beside the amulet's landing is a placement too, and bridges nothing.
#[test]
fn baxtorian_statue_beside_the_landing_declares_nothing() {
    for env in [uranium(), coleslaw()] {
        // Every tile beside the statue at (647,3266) already walks to the landing (647,3267).
        let statues = arms(&QuestObstacles::BAXTORIAN_STATUE_483_AMULET, env);
        assert_eq!(
            set(&["BAXTORIAN_STATUE_483_AMULET@665_3270"]),
            statues.keys().cloned().collect::<HashSet<String>>(),
            "{}",
            env.world().name()
        );
        assert!(
            statues["BAXTORIAN_STATUE_483_AMULET@665_3270"].ends_with("-> (647, 3267)"),
            "{}: {:?}",
            env.world().name(),
            statues
        );
    }
}

/// The rowboat and Scot Ruth's tunnel are Coleslaw's placements, and Uranium has none.
#[test]
fn coleslaw_only_placements_are_derived_on_coleslaw_only() {
    assert_eq!(
        map(&[("LUMBRIDGE_ROWBOAT_EDGEVILLE@119_642", "[(119, 644)] -> (206, 449)")]),
        arms(&SceneryCrossings::LUMBRIDGE_ROWBOAT_EDGEVILLE, coleslaw())
    );
    assert_eq!(
        map(&[("SCOT_RUTH_TUNNEL_CHAOS_ALTAR@223_3281", "[(222, 3281)] -> (331, 213)")]),
        arms(&SceneryCrossings::SCOT_RUTH_TUNNEL_CHAOS_ALTAR, coleslaw())
    );
    assert_eq!(BTreeMap::new(), arms(&SceneryCrossings::LUMBRIDGE_ROWBOAT_EDGEVILLE, uranium()));
    assert_eq!(BTreeMap::new(), arms(&SceneryCrossings::SCOT_RUTH_TUNNEL_CHAOS_ALTAR, uranium()));
}

/// The metallic gate's Coleslaw twin stays out: its handler's landings are the tomb's.
#[test]
fn shilo_metallic_gate_twin_is_not_a_crossing() {
    assert!(placed(coleslaw(), 577, 393, 172), "the premise: Coleslaw places a 577 at (393,172)");
    for t in all_transports::default_registry(coleslaw()).iter() {
        let on_twin = t.scenery_anchor() == Some(Point::of(393, 172))
            && t.engage_spec().is_some_and(|d| matches!(&d.target, Target::Scenery(s) if s.object_id == 577));
        assert!(!on_twin, "a crossing on the twin: {}", t.name());
    }
}

/// The mine door the handler matches by its tile is its stated constant's, not the default's.
#[test]
fn tourist_trap_mine_door_special_is_excepted() {
    for env in [uranium(), coleslaw()] {
        assert_eq!(
            map(&[("TOURIST_TRAP_MINE_DOORS_958_ENTER_MINE@81_801", "[(81, 801), (82, 801)] -> (82, 3630)")]),
            arms(&QuestObstacles::TOURIST_TRAP_MINE_DOORS_958_ENTER_MINE, env),
            "{}",
            env.world().name()
        );
        let exits = arms(&QuestObstacles::TOURIST_TRAP_MINE_DOORS_958_EXIT_MINE, env);
        assert!(!exits.is_empty(), "{}", env.world().name());
        assert!(exits.values().all(|arm| arm.ends_with("-> (82, 802)")), "{}", env.world().name());
    }
}

/// A family stated one row per placement is now one constant, each placement by its tile.
#[test]
fn collapsed_families_keep_every_placement() {
    let expected: Vec<(&dyn TransportDef, HashSet<String>)> = vec![
        (
            &QuestObstacles::HAZEEL_CULT_SEWER_RAFT_BACK,
            set(&[
                "HAZEEL_CULT_SEWER_RAFT_BACK@589_3409",
                "HAZEEL_CULT_SEWER_RAFT_BACK@600_3410",
                "HAZEEL_CULT_SEWER_RAFT_BACK@621_3409",
                "HAZEEL_CULT_SEWER_RAFT_BACK@621_3422",
                "HAZEEL_CULT_SEWER_RAFT_BACK@622_3436",
                "HAZEEL_CULT_SEWER_RAFT_BACK@622_3464",
            ]),
        ),
        (
            &QuestObstacles::UNDERGROUND_PASS_CAGE_LEVER_801,
            set(&["UNDERGROUND_PASS_CAGE_LEVER_801@689_3444", "UNDERGROUND_PASS_CAGE_LEVER_801@689_3453"]),
        ),
        (
            &QuestObstacles::DIGSITE_EXPLOSIVE_BRICK_1096,
            set(&["DIGSITE_EXPLOSIVE_BRICK_1096@13_3337", "DIGSITE_EXPLOSIVE_BRICK_1096@14_3337"]),
        ),
        (
            &QuestObstacles::LEGENDS_QUEST_CRAWL_ROCK_1151,
            set(&[
                "LEGENDS_QUEST_CRAWL_ROCK_1151@451_873",
                "LEGENDS_QUEST_CRAWL_ROCK_1151@452_872",
                "LEGENDS_QUEST_CRAWL_ROCK_1151@453_873",
            ]),
        ),
        (
            &SceneryCrossings::ENTRANA_SHIP_PORT_SARIM_242,
            set(&["ENTRANA_SHIP_PORT_SARIM_242@419_571", "ENTRANA_SHIP_PORT_SARIM_242@421_571"]),
        ),
        (
            &SceneryCrossings::ARDOUGNE_WALL_GATEWAY,
            set(&["ARDOUGNE_WALL_GATEWAY@622_588", "ARDOUGNE_WALL_GATEWAY@624_588"]),
        ),
    ];
    for env in [uranium(), coleslaw()] {
        for (constant, names) in &expected {
            assert_eq!(
                *names,
                arms(*constant, env).keys().cloned().collect::<HashSet<String>>(),
                "{} {}",
                env.world().name(),
                constant.name()
            );
        }
    }
    // The handler picks the side by the player's x, so each half lands on its own far side:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L162
    assert_eq!(
        map(&[
            ("ARDOUGNE_WALL_GATEWAY@622_588", "[(622, 588)] -> (626, 588)"),
            ("ARDOUGNE_WALL_GATEWAY@624_588", "[(624, 588)] -> (620, 589)"),
        ]),
        arms(&SceneryCrossings::ARDOUGNE_WALL_GATEWAY, uranium())
    );
}
