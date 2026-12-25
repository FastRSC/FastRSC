//! `FieldWalkTest`: a danger field deeper than the view circle is walked round; one the circle swallows is cut
//! through.

use std::sync::OnceLock;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_nav::planner_types::DangerCharge;
use fastrsc_nav::walk::step_view::{self, StepView};
use fastrsc_nav::walk::window_search::{self, Momentum, WindowSearch};

use crate::real_defs;

const RANGE: i32 = 15;
const SPAN: i32 = 40;

fn map() -> &'static CollisionMap {
    real_defs::server_data().collision_map()
}

fn at(p: Point) -> Rect {
    Rect::of_points(p, p)
}

struct Round<'v> {
    plain: &'v dyn StepView,
    walled: Rect,
}

impl StepView for Round<'_> {
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.plain.can_step(fx, fy, tx, ty)
    }

    fn occupied(&self, x: i32, y: i32) -> bool {
        self.walled.contains(x, y)
    }

    fn extra(&self, _x: i32, _y: i32) -> i32 {
        0
    }
}

// 24 deep along the march, so from its near edge its far 9 columns are still beyond the circle.
fn deep_field(from: Point) -> Rect {
    Rect::of(from.x + 8, from.y - 6, from.x + 31, from.y + 6)
}

fn march_ends() -> (Point, Point) {
    static ENDS: OnceLock<(Point, Point)> = OnceLock::new();
    *ENDS.get_or_init(|| {
        assert_eq!(RANGE, real_defs::server_data().world().mob_range(), "the circle this test is written for");
        let plain = step_view::of_map(map(), DangerCharge::NONE);
        let mut search = WindowSearch::new(map());
        for z in (40..760).step_by(4) {
            for x in (40..330).step_by(4) {
                let from = Point::of(x, z);
                let to = Point::of(x + SPAN, z);
                if map().fully_blocked(from.x, from.y)
                    || map().fully_blocked(to.x, to.y)
                    || window_search::line(from, to, &plain, at(to), true).is_none()
                {
                    continue;
                }
                let round = Round { plain: &plain, walled: deep_field(from) };
                if search.run(&round, from, at(to), None, None, true, Momentum::NONE).is_some() {
                    return (from, to);
                }
            }
        }
        panic!("an open march of {SPAN} tiles somewhere on the surface, with a way round a field across it");
    })
}

fn march(field: Rect) -> Vec<Point> {
    let (a, b) = march_ends();
    let charge = DangerCharge::of(move |x, y| if field.contains(x, y) { 400 } else { 0 });
    let mut search = WindowSearch::new(map());
    let mut walk = vec![a];
    let mut pos = a;
    let mut momentum = Momentum::NONE;
    let mut path: Option<Vec<Point>> = None;
    let mut tick = 0;
    while tick < 300 && pos != b {
        let mut at_ = path.as_ref().and_then(|p| p.iter().position(|q| *q == pos));
        if at_.is_none_or(|i| i == path.as_ref().expect("a path").len() - 1) {
            let view = step_view::of_map(map(), step_view::beyond(charge.clone(), pos, RANGE));
            path = Some(search.run(&view, pos, at(b), None, None, true, momentum).expect("a way on"));
            at_ = Some(0);
        }
        let p = path.as_ref().expect("a path");
        let i = at_.expect("on the path");
        assert!(p.len() > i + 1, "a step on from {pos}");
        let next = p[i + 1];
        momentum = Momentum::of(pos, next);
        pos = next;
        walk.push(pos);
        tick += 1;
    }
    walk
}

fn inside(walk: &[Point], field: Rect) -> usize {
    walk.iter().filter(|p| field.contains(p.x, p.y)).count()
}

#[test]
fn a_deep_field_is_walked_round() {
    let (a, b) = march_ends();
    let field = deep_field(a);
    let walk = march(field);
    assert_eq!(b, *walk.last().expect("a walk"), "arrives");
    let deep = Rect::of(field.min_x + RANGE, field.min_y, field.max_x, field.max_y);
    assert_eq!(0, inside(&walk, deep), "never deeper than the circle reaches: {walk:?}");
}

#[test]
fn a_shallow_field_is_cut_through() {
    let (a, b) = march_ends();
    let field = Rect::of(a.x + 4, a.y - 14, a.x + 7, a.y + 14);
    let walk = march(field);
    assert_eq!(b, *walk.last().expect("a walk"), "arrives");
    assert!(inside(&walk, field) > 0, "cuts through it: {walk:?}");
    assert_eq!(SPAN as usize + 1, walk.len(), "and pays no ticks for it");
}
