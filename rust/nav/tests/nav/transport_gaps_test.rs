//! `TransportGapsTest`.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::transport::{Consumed, Transport};
use fastrsc_nav::transports::agility_obstacles::AgilityObstacles;
use fastrsc_nav::transports::item_uses::ItemUses;
use fastrsc_nav::transports::ladder_specials::LadderSpecials;
use fastrsc_nav::transports::npc_routes::NpcRoutes;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::real_defs;

/// The worlds each test runs on, Java's `@ValueSource(strings = {"uranium", "rsccoleslaw"})`.
const WORLDS: [&str; 2] = ["uranium", "rsccoleslaw"];

#[test]
fn branches_match_the_server() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        for stage in [0, 1, 2, -1] {
            let bot = bot(env, HashMap::new(), HashMap::from([(QuestId::TRIBAL_TOTEM.id(), stage)]), 52);
            let context = context(&bot, env);
            assert_eq!(
                stage == 0 || stage == 1,
                single(&NpcRoutes::CROMPERTY_TELEPORT_BLOCK_RPDT_DEPOT, env).prereq().test(&context),
                "{world}: stage {stage}"
            );
            assert_eq!(
                stage == 2 || stage == -1,
                single(&NpcRoutes::CROMPERTY_TELEPORT_BLOCK_HANDELMORT_MANSION, env).prereq().test(&context),
                "{world}: stage {stage}"
            );
        }
        for light in [-1, item_id::LIT_CANDLE, item_id::LIT_BLACK_CANDLE, item_id::LIT_TORCH] {
            let items = if light == -1 { HashMap::new() } else { HashMap::from([(light, 1)]) };
            let bot = bot(env, items, HashMap::new(), 52);
            let context = context(&bot, env);
            assert_eq!(
                light == -1,
                single(&LadderSpecials::TEMPLE_OF_IKOV_STAIRS_DOWN_UNLIT, env).prereq().test(&context),
                "{world}: light {light}"
            );
            assert_eq!(
                light != -1,
                single(&LadderSpecials::TEMPLE_OF_IKOV_STAIRS_DOWN, env).prereq().test(&context),
                "{world}: light {light}"
            );
        }
        for def in [
            AgilityObstacles::WILDERNESS_AGILITY_COURSE_STEPPING_STONES,
            AgilityObstacles::WILDERNESS_AGILITY_COURSE_LEDGE,
        ] {
            // Below 52 the course's roll always fails:
            // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/WildernessAgilityCourse.java#L188
            let t = single(&def, env);
            assert!(!t.prereq().test(&context(&bot(env, HashMap::new(), HashMap::new(), 51), env)), "{world}");
            assert!(t.prereq().test(&context(&bot(env, HashMap::new(), HashMap::new(), 52), env)), "{world}");
        }
        assert_eq!(
            Point::of(281, 665),
            single(&NpcRoutes::SHANTAY_PORT_SARIM_PRISON, env).destination_from(Point::of(63, 731)),
            "{world}"
        );
    }
}

#[test]
fn disk_works_from_every_random_black_hole_landing_and_spends_one_disk() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let disk = single(&ItemUses::DISK_OF_RETURNING, env);
        let carrier = bot(env, HashMap::from([(item_id::DISK_OF_RETURNING, 1)]), HashMap::new(), 1);
        let carried = context(&carrier, env);
        assert!(disk.prereq().test(&carried), "{world}");
        assert!(!disk.prereq().test(&context(&bot(env, HashMap::new(), HashMap::new(), 1), env)), "{world}");
        assert_eq!(vec![Consumed::new(item_id::DISK_OF_RETURNING, 1)], disk.consumes(carried.account), "{world}");
        // The black hole ladder lands on a random tile of a 5x5 around (305,3300):
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L230
        assert_eq!(25, disk.entries().len(), "{world}");
        for x in 303..=307 {
            for y in 3298..=3302 {
                assert!(disk.is_entry(x, y), "{world}: ({x}, {y})");
                assert_eq!(Point::of(311, 3348), disk.destination_from(Point::of(x, y)), "{world}: ({x}, {y})");
            }
        }
        assert!(!disk.is_entry(302, 3300), "{world}");
        assert!(!disk.is_entry(305, 3303), "{world}");
        assert!(!disk.is_entry(311, 3348), "{world}");
        assert!(!disk.entry_free(), "{world}");
    }
}

fn single(def: &dyn TransportDef, env: &ServerData) -> Box<dyn Transport> {
    let transports = def.expand(env);
    assert!(!transports.is_empty(), "{}", def.name());
    transports.into_iter().next().expect("not empty")
}

fn bot(env: &ServerData, items: HashMap<i32, i32>, quests: HashMap<i32, i32>, agility: i32) -> InputsProbeBot<'_> {
    InputsProbeBot::new(
        env,
        &HashMap::from([(Skill::AGILITY, agility)]),
        &items,
        &HashSet::new(),
        &HashMap::new(),
        &quests,
        CacheValues::default(),
    )
}

fn context<'a>(bot: &'a InputsProbeBot<'_>, env: &'a ServerData) -> RouteContext<'a> {
    RouteContext::new(bot, NavPolicy::default_policy(), env)
}
