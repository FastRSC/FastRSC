//! `StringPullTest`: across open ground the walk is the straight line; a pull keeps what the walk detoured round.

use std::sync::OnceLock;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_nav::planner_types::DangerCharge;
use fastrsc_nav::walk::step_view::{self, StepView};
use fastrsc_nav::walk::window_search::{self, Momentum, WindowSearch};

use crate::real_defs;

fn map() -> &'static CollisionMap {
    real_defs::server_data().collision_map()
}

fn at(p: Point) -> Rect {
    Rect::of_points(p, p)
}

/// An open 17x6 pair somewhere between Lumbridge and Al Kharid.
fn pair() -> (Point, Point) {
    static PAIR: OnceLock<(Point, Point)> = OnceLock::new();
    *PAIR.get_or_init(|| {
        let plain = step_view::of_map(map(), DangerCharge::NONE);
        for z in (600..720).step_by(3) {
            for x in (60..200).step_by(3) {
                let from = Point::of(x, z);
                // Both axes move, unequally, so a stair of cardinals and diagonals is as short as the line.
                let to = Point::of(x + 17, z + 6);
                if map().fully_blocked(from.x, from.y) || map().fully_blocked(to.x, to.y) {
                    continue;
                }
                if window_search::line(from, to, &plain, at(to), true).is_some() {
                    return (from, to);
                }
            }
        }
        panic!("an open 17x6 pair somewhere between Lumbridge and Al Kharid");
    })
}

fn adjacent(walk: &[Point]) {
    let plain = step_view::of_map(map(), DangerCharge::NONE);
    for w in walk.windows(2) {
        let (p, q) = (w[0], w[1]);
        assert_eq!(Point::chebyshev(p.x, p.y, q.x, q.y), 1, "one tile a tick: {p} -> {q}");
        assert!(plain.can_step(p.x, p.y, q.x, q.y), "a legal step: {p} -> {q}");
    }
}

#[test]
fn open_ground_walks_the_line() {
    let (a, b) = pair();
    let plain = step_view::of_map(map(), DangerCharge::NONE);
    let walk = WindowSearch::new(map()).run(&plain, a, at(b), None, None, true, Momentum::NONE).expect("a walk");
    let line = window_search::line(a, b, &plain, at(b), true).expect("the line");
    assert_eq!(Point::chebyshev(a.x, a.y, b.x, b.y) as usize + 1, walk.len(), "as many ticks as the distance");
    assert_eq!(line, walk[1..], "and every tile on the line");
    adjacent(&walk);
}

#[test]
fn a_pull_keeps_the_detour() {
    let (a, b) = pair();
    let mid_x = (a.x + b.x) / 2;
    let strip = Rect::of(mid_x, a.y.min(b.y) - 3, mid_x, a.y.max(b.y) + 3);
    let charge = DangerCharge::of(move |x, y| if strip.contains(x, y) { 500 } else { 0 });
    let charged = step_view::of_map(map(), charge.clone());
    let walk = WindowSearch::new(map()).run(&charged, a, at(b), None, None, true, Momentum::NONE).expect("a walk");
    adjacent(&walk);
    let paid: i64 = walk.iter().map(|p| charge.at(p.x, p.y) as i64).sum();
    let line = window_search::line(a, b, &charged, at(b), true).expect("the line");
    let line_pays: i64 = line.iter().map(|p| charge.at(p.x, p.y) as i64).sum();
    assert!(line_pays > 0, "the premise: the straight line crosses the strip");
    assert!(paid < line_pays, "the walk pays {paid} where the line would pay {line_pays}");
}

struct Blocked<'v> {
    plain: &'v dyn StepView,
    body: Point,
}

impl StepView for Blocked<'_> {
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.plain.can_step(fx, fy, tx, ty)
    }

    fn occupied(&self, x: i32, y: i32) -> bool {
        x == self.body.x && y == self.body.y
    }

    fn extra(&self, _x: i32, _y: i32) -> i32 {
        0
    }
}

#[test]
fn a_body_on_the_line_is_not_walked_through() {
    let (a, b) = pair();
    let plain = step_view::of_map(map(), DangerCharge::NONE);
    let line = window_search::line(a, b, &plain, at(b), true).expect("the line");
    let body = line[line.len() / 2];
    let blocked = Blocked { plain: &plain, body };
    let walk = WindowSearch::new(map()).run(&blocked, a, at(b), None, None, true, Momentum::NONE).expect("a walk");
    adjacent(&walk);
    assert!(walk.iter().all(|p| *p != body), "steps round the body: {walk:?}");
}
