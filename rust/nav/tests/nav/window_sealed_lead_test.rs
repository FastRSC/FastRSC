//! `WindowSealedLeadTest`, its plan and lead cases. `theWalkStaysOutOfTheGiantsBox` walks the trip with
//! `NavProbe.planBetween`, which waits for the probe's port.

use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::probe::nav_probe;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step};

use crate::real_defs;
use crate::route_steps::describe_result;

const FROM: Point = Point::of(110, 465);

fn to() -> Area {
    Area::Rect(Rect::of(100, 312, 100, 312))
}

/// A lead sealed in by danger names the plan's corridor.
#[test]
fn a_sealed_lead_names_the_plans_corridor() {
    let sd = real_defs::server_data();
    let nav = real_defs::pathfinder().nav();
    let facts = nav_probe::on_foot_facts(sd, FROM.x, FROM.y);
    let policy = NavPolicy::default_policy().clone();

    let request =
        PlanRequest { account: &facts, from: FROM, dest: Dest::Area(to()), loadout: LoadoutSpec::any(), policy };
    let plan = nav.plan(&request).expect("a plan");
    let PlanResult::Planned(route) = &plan else {
        panic!("{}", describe_result(&plan));
    };
    let corridor: Vec<Rect> = route
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Cross { span, .. } => Some(*span),
            _ => None,
        })
        .collect();
    assert!(!corridor.is_empty(), "the plan detours through seams: {}", describe_result(&plan));

    let lead = nav.walk_for(FROM, &to(), &facts, &request.policy).expect("a walk");
    assert_eq!(Some(&corridor), lead.as_ref().map(|l| &l.crossings), "lead {lead:?}");
}

/// A lead the field does not touch stays the window's own walk.
#[test]
fn an_untouched_lead_stays_local() {
    let sd = real_defs::server_data();
    let nav = real_defs::pathfinder().nav();
    let facts = nav_probe::on_foot_facts(sd, 120, 650);
    let lead = nav
        .walk_for(Point::of(120, 650), &Area::Rect(Rect::of(132, 660, 132, 660)), &facts, NavPolicy::default_policy())
        .expect("a walk");
    assert_eq!(Some(&Vec::new()), lead.as_ref().map(|l| &l.crossings), "lead {lead:?}");
}
