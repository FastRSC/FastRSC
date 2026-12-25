//! `MomentumTieTest`: of two equally short ways, the walk keeps the way it was heading.

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_nav::planner_types::DangerCharge;
use fastrsc_nav::walk::step_view;
use fastrsc_nav::walk::window_search::{Momentum, WindowSearch};

use crate::real_defs;

// From FORK, two equally short ways lead round the trees to WEB.
const FORK: Point = Point::of(137, 139);

fn web() -> Rect {
    Rect::of_points(Point::of(176, 106), Point::of(176, 106))
}

#[test]
fn an_equal_tie_keeps_the_way_the_walk_was_heading() {
    let map = real_defs::server_data().collision_map();
    let mut search = WindowSearch::new(map);
    let plain = step_view::of_map(map, DangerCharge::NONE);

    let east = search.run(&plain, FORK, web(), None, None, true, Momentum { dx: 1, dy: 0 }).expect("east");
    let west = search.run(&plain, FORK, web(), None, None, true, Momentum { dx: -1, dy: 0 }).expect("west");
    assert_eq!(west.len(), east.len(), "the premise: the two ways round the trees are a tie");

    assert!(east[1].x > FORK.x, "heading east, the tie goes east: {:?}", &east[..4]);
    assert!(west[1].x < FORK.x, "heading west, the tie goes west: {:?}", &west[..4]);
}
