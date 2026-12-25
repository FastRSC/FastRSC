//! `RouteFollower`: turns a [`Route`] into this tick's aim: which of its steps to head for from where the walker
//! stands, and a walk that reaches it.
//!
//! A seam crossing ([`Step::Cross`]) is a line to cross, not a place to stand on, so the aim is the furthest seam
//! ahead that the [`WindowSearch`] window reaches, and the walk cuts past the nearer ones. A hop or a bank stop bounds
//! that look-ahead: it is aimed at, never past.
//!
//! Not thread-safe: it holds one [`WindowSearch`].

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::route::{Route, Step};
use crate::walk::step_view::StepView;
use crate::walk::window_search::{Momentum, WindowSearch};

/// What this tick's walk should do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Walk toward `target`, the target of route step `step`. `corridor`, when set, is the bounding box of the route's
    /// targets up to it, which the search window must cover; `onward`, when set, is the target after a seam, which
    /// prices where it is crossed. `path` is the walk that proved the target reachable, starting on the walker's
    /// tile, or none when the aim was not searched.
    Walk { step: i32, target: Rect, corridor: Option<Rect>, onward: Option<Rect>, path: Option<Vec<Point>> },
    /// The route's first step, a hop or a bank stop, which the view drives from here ([`StepView::drives`]). Java's
    /// `Delegate` holds the step; this holds its index, 0.
    Delegate { step: usize },
}

pub struct RouteFollower<'m> {
    search: WindowSearch<'m>,
}

impl<'m> RouteFollower<'m> {
    pub fn new(map: &'m CollisionMap) -> RouteFollower<'m> {
        RouteFollower { search: WindowSearch::new(map) }
    }

    /// The search aims are proven with; a host's own searches through it share its cached heuristic.
    pub fn search(&mut self) -> &mut WindowSearch<'m> {
        &mut self.search
    }

    /// The aim for a host still walking a path it searched earlier toward `committed`. While that still holds the
    /// target of the route's first place or of a seam before it, the aim names it without a search and the walk's
    /// path is none. A first hop the view reports open still takes precedence.
    pub fn aim(
        &mut self,
        route: &Route<'_>,
        pos: Point,
        view: &dyn StepView,
        momentum: Momentum,
        committed: Option<Rect>,
    ) -> Aim {
        let steps = &route.steps;
        let step = &steps[0];
        let first_open = matches!(step, Step::Hop { .. }) && steps.len() > 1 && view.crossing_open(step);
        if let Some(committed) = committed
            && !first_open
        {
            for (i, s) in steps.iter().enumerate() {
                // A seam planned again from a step on may come back narrower, inside the one committed to.
                let held = if matches!(s, Step::Cross { .. }) {
                    holds(committed, step_target(s))
                } else {
                    step_target(s) == Some(committed)
                };
                if held {
                    if matches!(s, Step::Hop { .. } | Step::BankStop { .. }) {
                        return if i == 0 {
                            place(s, 0, pos, view)
                        } else {
                            walk(i, committed, corridor(route, i), None, None)
                        };
                    }
                    if matches!(s, Step::Arrive { .. }) && i == 0 {
                        // No corridor, as for an uncommitted arrival: a one-step corridor is the target itself, and
                        // any corridor replaces the window's local square.
                        return walk(0, committed, None, None, None);
                    }
                    return walk(i, committed, corridor(route, i), onward_of(route, i), None);
                }
                if !matches!(s, Step::Cross { .. }) {
                    break;
                }
            }
        }
        // The route was planned on the static map; a crossing the view shows open is walked past.
        if let Step::Hop { landing, .. } = step
            && first_open
        {
            return self
                .reach(route, 1, pos, view, momentum)
                .unwrap_or_else(|| walk(0, Rect::of_points(*landing, *landing), None, None, None));
        }
        match step {
            Step::Hop { .. } | Step::BankStop { .. } => place(step, 0, pos, view),
            Step::Cross { span, .. } => {
                let mut furthest = 1;
                while furthest < steps.len() && matches!(steps[furthest], Step::Cross { .. }) {
                    furthest += 1;
                }
                let mut i = furthest.min(steps.len() - 1);
                while i >= 1 {
                    if let Some(open) = self.reach(route, i, pos, view, momentum) {
                        return open;
                    }
                    i -= 1;
                }
                walk(0, *span, None, onward_of(route, 0), None)
            }
            Step::Arrive { target, .. } => walk(
                0,
                Rect { min_x: target.min_x(), min_y: target.min_y(), max_x: target.max_x(), max_y: target.max_y() },
                None,
                None,
                None,
            ),
        }
    }

    fn reach(
        &mut self,
        route: &Route<'_>,
        i: usize,
        pos: Point,
        view: &dyn StepView,
        momentum: Momentum,
    ) -> Option<Aim> {
        let target = step_target(&route.steps[i])?;
        let corridor = corridor(route, i);
        let onward = onward_of(route, i);
        let path = self.search.run(view, pos, target, corridor, onward, true, momentum)?;
        if path.len() >= 2 { Some(walk(i, target, corridor, onward, Some(path))) } else { None }
    }
}

fn walk(step: usize, target: Rect, corridor: Option<Rect>, onward: Option<Rect>, path: Option<Vec<Point>>) -> Aim {
    Aim::Walk { step: step as i32, target, corridor, onward, path }
}

fn place(place: &Step<'_>, index: usize, pos: Point, view: &dyn StepView) -> Aim {
    if view.drives(place, pos) {
        return Aim::Delegate { step: index };
    }
    walk(0, step_target(place).expect("a place has a tile"), None, None, None)
}

fn holds(outer: Rect, inner: Option<Rect>) -> bool {
    inner.is_some_and(|inner| {
        outer.min_x <= inner.min_x
            && outer.min_y <= inner.min_y
            && outer.max_x >= inner.max_x
            && outer.max_y >= inner.max_y
    })
}

/// The tiles a route step heads for: an arrival's area, a seam's span, a hop's entry or a bank stop's tile.
pub fn step_target(step: &Step<'_>) -> Option<Rect> {
    Some(match step {
        Step::Arrive { target, .. } => {
            Rect { min_x: target.min_x(), min_y: target.min_y(), max_x: target.max_x(), max_y: target.max_y() }
        }
        Step::Cross { span, .. } => *span,
        Step::Hop { entry, .. } => Rect::of_points(*entry, *entry),
        Step::BankStop { bank, .. } => Rect::of_points(*bank, *bank),
    })
}

fn onward_of(route: &Route<'_>, i: usize) -> Option<Rect> {
    let steps = &route.steps;
    if !matches!(steps[i], Step::Cross { .. }) || i + 1 >= steps.len() {
        return None;
    }
    step_target(&steps[i + 1])
}

fn corridor(route: &Route<'_>, through: usize) -> Option<Rect> {
    let mut b: Option<Rect> = None;
    let mut i = 0;
    while i <= through && i < route.steps.len() {
        if let Some(r) = step_target(&route.steps[i]) {
            b = Some(match b {
                None => r,
                Some(b) => Rect {
                    min_x: b.min_x.min(r.min_x),
                    min_y: b.min_y.min(r.min_y),
                    max_x: b.max_x.max(r.max_x),
                    max_y: b.max_y.max(r.max_y),
                },
            });
        }
        i += 1;
    }
    b
}
