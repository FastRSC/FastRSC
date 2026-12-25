//! `AreaGoalTest`.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::bank_area::BankArea;
use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::probe::nav_probe;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route};

use crate::real_defs;
use crate::route_steps::describe_result;

fn plan<'r>(facts: &'r dyn AccountFacts, from: Point, to: Area) -> Route<'r> {
    let request = PlanRequest {
        account: facts,
        from,
        dest: Dest::Area(to),
        loadout: LoadoutSpec::any(),
        policy: NavPolicy::default_policy().clone(),
    };
    match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("plans from {from:?} into {to:?}: {}", describe_result(&other)),
    }
}

/// An area whose centre is an island plans into its reachable part.
#[test]
fn the_grand_tree_bank_plans_from_the_magic_door() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let map = env.collision_map();
    let grand_tree = Area::Rect(BankArea::GrandTreeSecondFloor.boxes()[0]);
    let centre = Point::of(716, 1401);
    assert!(!map.fully_blocked(centre.x, centre.y), "the centre is standable");
    assert!(
        map.component_id(centre.x, centre.y)
            != map.component_id(Location::BankGrandTree.x(), Location::BankGrandTree.z()),
        "and walled off from the bank floor: the area spans two walk components"
    );
    for from in [Point::of(708, 1395), Point::of(713, 1401)] {
        let facts = nav_probe::on_foot_facts(env, from.x, from.y);
        let route = plan(&facts, from, grand_tree);
        let estimate = pf.nav().estimate(&facts, from, &Dest::Area(grand_tree), NavPolicy::default_policy()).unwrap();
        assert!(estimate.raw() >= 0, "priced from {from:?}");
        assert_eq!(route.total_cost_deci, estimate.raw(), "plan and estimate agree from {from:?}");
        assert!(pf.nav().walk(from, &grand_tree).is_some(), "and walked from {from:?}");
    }
}

/// Every bank area plans from just outside it, no dearer than its stand tile.
#[test]
fn every_bank_area_plans_from_outside() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let map = env.collision_map();
    let policy = NavPolicy::default_policy();
    let mut failures = Vec::new();
    for &bank in Location::banks() {
        let Some(area) = bank.bank_area() else {
            continue;
        };
        let Some(from) = nearest_outside(map, bank, area) else {
            continue;
        };
        let facts = nav_probe::on_foot_facts(env, from.x, from.y);
        for &bx in area.boxes() {
            let request = PlanRequest {
                account: &facts,
                from,
                dest: Dest::Area(Area::Rect(bx)),
                loadout: LoadoutSpec::any(),
                policy: policy.clone(),
            };
            let r = pf.nav().plan(&request).expect("a plan");
            let holds_stand = bx.contains(bank.x(), bank.z());
            if !matches!(r, PlanResult::Planned(_)) {
                if holds_stand {
                    failures.push(format!("{bank:?} {bx:?} from {from:?}: {}", describe_result(&r)));
                }
                continue;
            }
            if holds_stand {
                let to_area = pf.nav().estimate(&facts, from, &Dest::Area(Area::Rect(bx)), policy).unwrap().raw();
                let to_stand = pf.nav().estimate(&facts, from, &Dest::from(bank.point()), policy).unwrap().raw();
                if to_area < 0 || to_area > to_stand {
                    failures.push(format!("{bank:?} from {from:?}: area {to_area} vs stand tile {to_stand}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn nearest_outside(map: &CollisionMap, bank: Location, area: BankArea) -> Option<Point> {
    let stand = map.component_id(bank.x(), bank.z());
    let mut best = None;
    let mut best_d = i32::MAX;
    for dz in -8..=8 {
        for dx in -10..=10 {
            let (x, z) = (bank.x() + dx, bank.z() + dz);
            if map.fully_blocked(x, z) || map.component_id(x, z) != stand || area.contains(x, z, 64) {
                continue;
            }
            let d = dx.abs().max(dz.abs());
            if d < best_d {
                best_d = d;
                best = Some(Point::of(x, z));
            }
        }
    }
    best
}

#[test]
fn a_long_area_is_entered_at_its_near_end() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let from = Point::of(126, 670);
    let field = Rect::of(128, 668, 160, 672);
    let facts = nav_probe::on_foot_facts(env, from.x, from.y);
    let policy = NavPolicy::default_policy();
    let deci = |d: Dest| pf.nav().estimate(&facts, from, &d, policy).unwrap().raw();
    let to_area = deci(Dest::Area(Area::Rect(field)));
    let to_near_end = deci(Dest::Area(Area::Point(Point::of(128, 670))));
    let to_centre = deci(Dest::Area(Area::Point(Point::of(144, 670))));
    assert!(to_area >= 0 && to_area <= to_near_end, "area {to_area} vs its near end {to_near_end}");
    assert!(to_area < to_centre, "area {to_area} vs its centre {to_centre}");
    let route = plan(&facts, from, Area::Rect(field));
    assert_eq!(to_area, route.total_cost_deci, "the plan agrees");
    let walk = pf.nav().walk(from, &Area::Rect(field)).expect("walks");
    assert!(walk.deci <= to_near_end, "and so does the walk: {walk:?}");
}

#[test]
fn a_walk_that_swings_wide_is_still_the_shortest() {
    let pf = real_defs::pathfinder();
    for (from, area, ticks) in [
        (Point::of(589, 525), Rect::of(571, 473, 577, 500), 63),
        (Point::of(40, 533), Rect::of(50, 535, 69, 539), 79),
        (Point::of(143, 667), Rect::of(142, 683, 151, 687), 65),
    ] {
        let walk = pf.nav().walk(from, &Area::Rect(area)).unwrap_or_else(|| panic!("walks from {from:?}"));
        assert_eq!(ticks * 10, walk.deci, "from {from:?} into {area:?}: {walk:?}");
    }
}
