//! `ExposureTieTest`: of two equal ways, the one onto fewer exposed tiles wins over momentum.

use std::collections::HashSet;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_nav::planner_types::{DangerCharge, Exposure, NO_EXPOSURE};
use fastrsc_nav::walk::step_view::{self, StepView};
use fastrsc_nav::walk::window_search::{Momentum, WindowSearch};

use crate::real_defs;

// From FORK, two equally short ways lead round the trees to WEB.
const FORK: Point = Point::of(137, 139);

fn web() -> Rect {
    Rect::of_points(Point::of(176, 106), Point::of(176, 106))
}

struct Reached(HashSet<Point>);

impl Exposure for Reached {
    fn at(&self, x: i32, y: i32) -> bool {
        self.0.contains(&Point::of(x, y))
    }

    fn any_in(&self, _b: Rect) -> bool {
        true
    }
}

#[test]
fn of_two_equal_ways_the_one_onto_fewer_exposed_tiles_wins_over_momentum() {
    let map = real_defs::server_data().collision_map();
    let mut search = WindowSearch::new(map);
    let plain = step_view::of_map(map, DangerCharge::NONE);
    let heading_east = Momentum { dx: 1, dy: 0 };

    let east = search.run(&plain, FORK, web(), None, None, true, heading_east).expect("east");
    assert!(east[1].x > FORK.x, "the premise: heading east, the tie goes east");
    let west = search.run(&plain, FORK, web(), None, None, true, Momentum { dx: -1, dy: 0 }).expect("west");
    // Aggressors reach two tiles either side of the east way, and nowhere on the west one.
    let west_tiles: HashSet<Point> = west.iter().copied().collect();
    let mut reached = HashSet::new();
    for p in &east[1..east.len() - 1] {
        for dy in -2..=2 {
            for dx in -2..=2 {
                let q = Point::of(p.x + dx, p.y + dy);
                if !west_tiles.contains(&q) {
                    reached.insert(q);
                }
            }
        }
    }
    let aggressors_east = Reached(reached);

    let exposed = step_view::exposed_to(&plain, &aggressors_east);
    let away = search.run(&exposed, FORK, web(), None, None, true, heading_east).expect("away");
    assert_eq!(east.len(), away.len(), "no step dearer for the exposure");
    assert!(away[1].x < FORK.x, "the walk turns from the exposed way: {:?}", &away[..4]);
    assert!(away.iter().all(|p| !aggressors_east.at(p.x, p.y)), "and steps onto none of it");
}

/// Java checks `exposedTo` hands back the view itself; here the wrapper answers as the view does.
#[test]
fn a_view_exposed_nowhere_is_the_view_itself() {
    let map = real_defs::server_data().collision_map();
    let plain = step_view::of_map(map, DangerCharge::NONE);
    let exposed = step_view::exposed_to(&plain, &NO_EXPOSURE);
    for (x, y) in [(137, 139), (176, 106), (0, 0)] {
        assert_eq!(plain.exposed(x, y), exposed.exposed(x, y));
        assert_eq!(plain.extra(x, y), exposed.extra(x, y));
    }
    let b = Rect::of(130, 100, 180, 140);
    assert_eq!(plain.exposes_any(b), exposed.exposes_any(b));
}
