//! `PlacementDerivedTransportsTest`.

use std::collections::BTreeMap;

use fastrsc_nav::transports::climbs::Climbs;
use fastrsc_nav::transports::ladder_specials::LadderSpecials;
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::wall_crossings::WallCrossings;

use crate::derived_arms::arms;
use crate::real_defs::{self, COLESLAW};

/// Death Island's magic portal leaves for the portal's landing, on Coleslaw only
#[test]
fn death_island_portal_is_derived_on_coleslaw() {
    let coleslaw = real_defs::server_data_of(COLESLAW);
    let uranium = real_defs::server_data();
    let portals = arms(&WallCrossings::MAGIC_PORTAL_149, coleslaw);
    assert_eq!(
        Some("[(971, 165), (972, 165)] -> (362, 1515)"),
        portals.get("MAGIC_PORTAL_149@972_165").map(String::as_str),
        "the island's north portal tile: {portals:?}"
    );
    assert_eq!(
        Some("[(971, 166), (972, 166)] -> (362, 1515)"),
        portals.get("MAGIC_PORTAL_149@972_166").map(String::as_str),
        "the island's south portal tile: {portals:?}"
    );
    assert!(
        arms(&WallCrossings::MAGIC_PORTAL_149, uranium).keys().all(|n| !n.contains("@972_")),
        "Uranium loads no custom-quest boundaries, so it has no island portal"
    );
}

/// the Wizards' Guild portals are the same six crossings on both worlds
#[test]
fn wizards_guild_portals_are_unchanged() {
    let expected: BTreeMap<String, String> = [
        ("MAGIC_PORTAL_147@602_2642", "[(602, 2641), (602, 2642)] -> (212, 695)"),
        ("MAGIC_PORTAL_147@603_2642", "[(603, 2641), (603, 2642)] -> (212, 695)"),
        ("MAGIC_PORTAL_148@599_2645", "[(598, 2645), (599, 2645)] -> (511, 1452)"),
        ("MAGIC_PORTAL_148@599_2646", "[(598, 2646), (599, 2646)] -> (511, 1452)"),
        ("MAGIC_PORTAL_149@602_2650", "[(602, 2649), (602, 2650)] -> (362, 1515)"),
        ("MAGIC_PORTAL_149@603_2650", "[(603, 2649), (603, 2650)] -> (362, 1515)"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for env in [real_defs::server_data(), real_defs::server_data_of(COLESLAW)] {
        let mut guild = BTreeMap::new();
        for portal in
            [WallCrossings::MAGIC_PORTAL_147, WallCrossings::MAGIC_PORTAL_148, WallCrossings::MAGIC_PORTAL_149]
        {
            for (name, arm) in arms(&portal, env) {
                if !name.contains("@972_") {
                    guild.insert(name, arm);
                }
            }
        }
        assert_eq!(expected, guild, "{}", env.world().name());
    }
}

/// Death Island's farmhouse ladder is a generic climb, on Coleslaw only
#[test]
fn death_island_ladder_is_derived_on_coleslaw() {
    let island: Vec<String> = Climbs::CLIMB
        .expand(real_defs::server_data_of(COLESLAW))
        .iter()
        .map(|t| t.name().to_string())
        .filter(|n| n == "CLIMB@973_162" || n == "CLIMB@973_1106")
        .collect();
    assert_eq!(vec!["CLIMB@973_162", "CLIMB@973_1106"], island);
    assert!(Climbs::CLIMB.expand(real_defs::server_data()).iter().all(|t| !t.name().starts_with("CLIMB@973_")));
}

/// a placement a scripted climb states by its tile is the script's, not a generic climb
#[test]
fn a_scripted_placement_wins_its_tile() {
    let uranium = real_defs::server_data();
    // The server scripts the stairs 41 at (316,546) by their tile:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L89
    assert!(
        Climbs::CLIMB.expand(uranium).iter().all(|t| t.name() != "CLIMB@316_546"),
        "the inn's stairs are no generic climb"
    );
    assert_eq!(1, LadderSpecials::RISING_SUN_INN_UPSTAIRS.expand(uranium).len(), "they are the special's");
    assert!(Climbs::CLIMB.expand(uranium).iter().any(|t| t.name() == "CLIMB@358_492"), "another 41 is a generic climb");
}
