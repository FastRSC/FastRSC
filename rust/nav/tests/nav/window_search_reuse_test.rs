//! `WindowSearchReuseTest`: a search run after others walks as a fresh one.

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_nav::planner_types::DangerCharge;
use fastrsc_nav::walk::step_view;
use fastrsc_nav::walk::window_search::{Momentum, WindowSearch};

use crate::real_defs;

#[test]
fn a_search_run_after_others_walks_as_a_fresh_one() {
    let map = real_defs::server_data().collision_map();
    let plain = step_view::of_map(map, DangerCharge::NONE);
    let mut reused = WindowSearch::new(map);
    let walks = [
        (Point::of(137, 139), Point::of(176, 106)),
        (Point::of(122, 648), Point::of(130, 640)),
        (Point::of(122, 648), Point::of(160, 620)),
        (Point::of(137, 139), Point::of(140, 141)),
        (Point::of(216, 450), Point::of(225, 440)),
        (Point::of(122, 648), Point::of(130, 640)),
    ];
    for _round in 0..2 {
        for &(from, to) in &walks {
            let target = Rect::of_points(to, to);
            let fresh = WindowSearch::new(map).run(&plain, from, target, None, None, true, Momentum::NONE);
            let again = reused.run(&plain, from, target, None, None, true, Momentum::NONE);
            assert!(fresh.is_some(), "{from} to {to}");
            assert_eq!(fresh, again, "{from} to {to}");
        }
    }
}
