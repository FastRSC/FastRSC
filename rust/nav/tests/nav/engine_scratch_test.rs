//! `EngineScratchTest`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::probe::nav_probe;
use fastrsc_nav::route::{PlanRequest, PlanResult};

use crate::real_defs;
use crate::route_steps::describe;

const CALLERS: usize = 400;

/// What a bot asks of the engine about one leg: its estimate, its plan's cost and steps, and its walk.
fn answer(from: Point, to: Rect) -> String {
    let env = real_defs::server_data();
    let nav = real_defs::pathfinder().nav();
    let facts = nav_probe::on_foot_facts(env, from.x, from.y);
    let dest = Dest::Area(Area::Rect(to));
    let policy = NavPolicy::default_policy();
    let estimate = nav.estimate(&facts, from, &dest, policy).expect("an estimate").raw();
    let request = PlanRequest { account: &facts, from, dest, loadout: LoadoutSpec::any(), policy: policy.clone() };
    let route = match nav.plan(&request).expect("a plan") {
        PlanResult::Planned(r) => describe(&r),
        PlanResult::NoRoute { .. } => "NoRoute".to_string(),
    };
    let walk = nav.walk(from, &Area::Rect(to));
    format!("{estimate} | {route} | {}", walk.map_or("no walk".to_string(), |w| format!("{w:?}")))
}

/// Many threads querying at once get the answers one thread gets, from a few scratch sets. Java's callers are
/// virtual threads, carried by as many platform threads as there are cores; here as many threads take the callers in
/// turn.
#[test]
fn concurrent_callers_match_one_caller_and_share_scratch() {
    let engine = real_defs::pathfinder().nav();
    let banks: Vec<Location> = Location::banks().iter().copied().filter(|b| b.bank_area().is_some()).take(12).collect();
    let mut queries = Vec::new();
    for &from in &banks {
        for &to in &banks {
            if from != to {
                queries.push((Point::of(from.x(), from.z()), to.bank_area().unwrap().boxes()[0]));
            }
        }
    }
    let alone: Vec<String> = queries.iter().map(|&(from, to)| answer(from, to)).collect();
    let before = engine.scratch_census();
    let together: Mutex<Vec<Option<String>>> = Mutex::new(vec![None; queries.len()]);
    let next_caller = AtomicUsize::new(0);
    let carriers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..carriers {
            s.spawn(|| {
                loop {
                    let caller = next_caller.fetch_add(1, Ordering::Relaxed);
                    if caller >= CALLERS {
                        break;
                    }
                    let mut i = caller % queries.len();
                    while i < queries.len() {
                        let got = answer(queries[i].0, queries[i].1);
                        together.lock().unwrap()[i] = Some(got);
                        i += CALLERS / 4;
                    }
                }
            });
        }
    });
    let together = together.into_inner().unwrap();
    for i in 0..queries.len() {
        assert_eq!(Some(&alone[i]), together[i].as_ref(), "query {i}");
    }
    let after = engine.scratch_census();
    assert_eq!(before[1], after[1], "no caller kept a scratch set outside a query");
    assert!(
        after[0] - before[0] < CALLERS / 4,
        "{} scratch sets for {CALLERS} callers: one per caller inside a query at once",
        after[0] - before[0]
    );
}
