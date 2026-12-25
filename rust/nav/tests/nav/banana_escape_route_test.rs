//! `BananaEscapeRouteTest`: a bot on Karamja too poor for the ships and with no teleport still has a way off: the
//! banana plantation.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};

use crate::real_defs;
use crate::route_steps::describe_result;

const PLANTATION: Point = Point::of(340, 706);

fn account(coins: i32) -> InputsProbeBot<'static> {
    let skills: HashMap<Skill, i32> = Skill::VALUES.iter().map(|&sk| (sk, 70)).collect();
    let items = if coins > 0 { HashMap::from([(item_id::COINS, coins)]) } else { HashMap::new() };
    InputsProbeBot::new(
        real_defs::server_data(),
        &skills,
        &items,
        &HashSet::new(),
        &HashMap::new(),
        &HashMap::new(),
        CacheValues::empty().clone(),
    )
}

/// The hops of the route `a` plans to Port Sarim. Java explains a missing route with `NoRouteReport`, which waits for
/// the diagnose port; the result is the message here.
fn hops(a: &InputsProbeBot<'_>) -> Vec<String> {
    let request = PlanRequest {
        account: a,
        from: PLANTATION,
        dest: Dest::Area(Area::Rect(Rect::of(266, 645, 272, 651))),
        loadout: LoadoutSpec::any(),
        policy: NavPolicy::default_policy().clone(),
    };
    let route: Route<'_> = match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("no route: {}", describe_result(&other)),
    };
    route
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Hop { transport, .. } => Some(transport.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn under_the_fare_the_way_off_is_the_plantation() {
    for coins in [0, 29] {
        let hops = hops(&account(coins));
        assert!(hops.iter().any(|h| h.starts_with("BANANA_ESCAPE_")), "{coins} coins: {hops:?}");
    }
}

#[test]
fn with_the_fare_the_ship_is_the_way() {
    let hops = hops(&account(30));
    assert!(hops.iter().all(|h| !h.starts_with("BANANA_ESCAPE_")), "{hops:?}");
}
