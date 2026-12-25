//! `DerivedAgilityPlacementsTest`.

use std::collections::BTreeMap;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::agility_obstacles::AgilityObstacles;

use crate::derived_arms::{arms_at, placed};
use crate::real_defs;

fn worlds() -> Vec<&'static ServerData> {
    vec![real_defs::server_data(), real_defs::server_data_of(real_defs::COLESLAW)]
}

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect()
}

/// the second rock 760, facing 6, lands each side where doRock puts it
#[test]
fn second_rock_760() {
    for env in worlds() {
        assert_eq!(
            map(&[
                ("UNDERGROUND_PASS_ROCK_760@681_3459#680_3459", "[(680, 3459)] -> (681, 3460)"),
                ("UNDERGROUND_PASS_ROCK_760@681_3459#682_3459", "[(682, 3459)] -> (682, 3460)"),
            ]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_ROCK_760, env, Point::of(681, 3459))
        );
    }
}

/// the spear rocks' second lane is disarmed across like the first
#[test]
fn spear_rock_second_lane() {
    for env in worlds() {
        assert_eq!(
            map(&[
                ("UNDERGROUND_PASS_SPEAR_ROCK_806@695_3449#694_3448", "[(694, 3448), (694, 3449)] -> (696, 3449)"),
                ("UNDERGROUND_PASS_SPEAR_ROCK_806@695_3449#696_3448", "[(696, 3448), (696, 3449)] -> (694, 3449)"),
            ]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_SPEAR_ROCK_806, env, Point::of(695, 3449))
        );
        assert_eq!(
            map(&[
                ("UNDERGROUND_PASS_SPEAR_ROCK_811@715_3448#714_3447", "[(714, 3447), (714, 3448)] -> (716, 3448)"),
                ("UNDERGROUND_PASS_SPEAR_ROCK_811@715_3448#716_3447", "[(716, 3447), (716, 3448)] -> (714, 3448)"),
            ]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_SPEAR_ROCK_811, env, Point::of(715, 3448))
        );
    }
}

/// every tile of a stalactite takes the rope to its id's landing
#[test]
fn stalactite_tiles() {
    for env in worlds() {
        assert_eq!(
            map(&[("UNDERGROUND_PASS_STALACTITE_771_ROPE@697_3435", "[(698, 3435), (698, 3436)] -> (695, 3435)")]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_STALACTITE_771_ROPE, env, Point::of(697, 3435))
        );
        assert_eq!(
            map(&[("UNDERGROUND_PASS_STALACTITE_799_ROPE@679_3435", "[(678, 3434), (678, 3435)] -> (682, 3436)")]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_STALACTITE_799_ROPE, env, Point::of(679, 3435))
        );
    }
}

/// the blessed spider swamp's west tile, which the first throw deletes, is never a crossing
#[test]
fn swamp_west_tile_is_left_out() {
    for env in worlds() {
        // The first throw spawns rocks onto (714,3418), which deletes the swamp placed there for good:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L141
        assert!(placed(env, 795, 714, 3418), "the premise: the west swamp tile is placed");
        assert_eq!(
            map(&[]),
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_BLESSED_SPIDER_SWAMP_795_USE_ROCKS, env, Point::of(714, 3418))
        );
        assert_eq!(
            2,
            arms_at(&AgilityObstacles::UNDERGROUND_PASS_BLESSED_SPIDER_SWAMP_795_USE_ROCKS, env, Point::of(715, 3418))
                .len(),
            "the east tile still crosses both ways"
        );
    }
}

/// the Shilo rocks climb up from the x-450 column and down from the other
#[test]
fn shilo_rocks_by_column() {
    for env in worlds() {
        assert_eq!(
            map(&[("SHILO_ROCKS_CLIMB@450_827", "[(449, 828)] -> (452, 829)")]),
            arms_at(&AgilityObstacles::SHILO_ROCKS_CLIMB, env, Point::of(450, 827))
        );
        assert_eq!(
            map(&[("SHILO_ROCKS_CLIMB@451_827", "[(452, 827), (452, 828)] -> (449, 828)")]),
            arms_at(&AgilityObstacles::SHILO_ROCKS_CLIMB, env, Point::of(451, 827))
        );
    }
}

/// the Barbarian ledge balances only from its x-498 tile, as the handler checks
#[test]
fn barbarian_ledge_only_at_x498() {
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/BarbarianAgilityCourse.java#L120
    for env in worlds() {
        assert!(
            arms_at(&AgilityObstacles::BARBARIAN_AGILITY_LEDGE_678_BALANCE_ACROSS, env, Point::of(499, 1506))
                .is_empty(),
            "the ledge's east tile does nothing (BarbarianAgilityCourse.java:120)"
        );
        assert_eq!(
            vec!["BARBARIAN_AGILITY_LEDGE_678_BALANCE_ACROSS@498_1506".to_string()],
            arms_at(&AgilityObstacles::BARBARIAN_AGILITY_LEDGE_678_BALANCE_ACROSS, env, Point::of(498, 1506))
                .into_keys()
                .collect::<Vec<_>>()
        );
    }
}
