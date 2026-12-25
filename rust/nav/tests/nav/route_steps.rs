//! What the plan tests read off a route, as their Java classes do inline.

use fastrsc_game_data::geometry::{Area, Point};
use fastrsc_nav::route::{PlanResult, Route, Step};

/// A route's steps, for an assertion message.
pub fn describe(route: &Route<'_>) -> String {
    let steps: Vec<String> = route
        .steps
        .iter()
        .map(|s| match s {
            Step::Cross { span, .. } => format!("Cross[{span:?}]"),
            Step::Hop { transport, entry, landing, fare, .. } => {
                format!("Hop[{transport} {entry:?}->{landing:?} fare={fare:?}]")
            }
            Step::BankStop { bank, .. } => format!("BankStop[{bank:?}]"),
            Step::Arrive { target, .. } => format!("Arrive[{target:?}]"),
        })
        .collect();
    format!("{steps:?} in {} deci", route.total_cost_deci)
}

/// A plan's result, for an assertion message.
pub fn describe_result(r: &PlanResult<'_>) -> String {
    match r {
        PlanResult::Planned(route) => format!("Planned[{}]", describe(route)),
        PlanResult::NoRoute { limit } => format!("NoRoute[{limit:?}]"),
    }
}

/// The tile of the route's first bank stop.
pub fn stop_of(route: &Route<'_>) -> Point {
    route
        .steps
        .iter()
        .find_map(|s| match s {
            Step::BankStop { bank, .. } => Some(*bank),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no bank stop: {}", describe(route)))
}

/// The area the route arrives in.
pub fn arrival_of(route: &Route<'_>) -> Area {
    match route.steps.last() {
        Some(Step::Arrive { target, .. }) => *target,
        _ => panic!("a route ends arriving: {}", describe(route)),
    }
}
