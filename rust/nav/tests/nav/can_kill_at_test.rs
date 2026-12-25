//! `CanKillAtTest`: a wall whose failed jump can kill is not jumped on the hits it would kill.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult};

use crate::real_defs;

// Either side of the Legends' ruined wall, whose failed jump deals 6:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L121
const WEST: Point = Point::of(455, 3729);

const EAST: Point = Point::of(457, 3727);

#[test]
fn a_wall_that_can_kill_is_not_jumped_on_the_hits_it_would_kill() {
    assert!(!plans(6), "6 damage on a failed jump kills on 6 hits");
    assert!(plans(7), "and cannot on 7");
}

fn plans(hits: i32) -> bool {
    let bot = maxed_on(hits);
    let request = PlanRequest {
        account: &bot,
        from: WEST,
        dest: EAST.into(),
        loadout: LoadoutSpec::any(),
        policy: NavPolicy::default_policy().clone(),
    };
    matches!(real_defs::pathfinder().nav().plan(&request).expect("a plan"), PlanResult::Planned(_))
}

fn maxed_on(hits: i32) -> InputsProbeBot<'static> {
    let skills: HashMap<Skill, i32> =
        Skill::VALUES.iter().map(|&s| (s, if s == Skill::HITS { hits } else { 99 })).collect();
    let quests: HashMap<i32, i32> = (0..60).map(|q| (q, -1)).collect();
    InputsProbeBot::new(
        real_defs::server_data(),
        &skills,
        &HashMap::new(),
        &HashSet::new(),
        &HashMap::new(),
        &quests,
        CacheValues::empty().clone(),
    )
}
