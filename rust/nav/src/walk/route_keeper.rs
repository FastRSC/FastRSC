//! `RouteKeeper`: keeps the route of the trip being walked, and re-guides the walk to its current place every tick.
//!
//! The route is planned once and kept while the walk follows it: the hops and bank stops it chose stand, and only
//! the walk to the next of them is asked again ([`Engine::walk_for`]), from the walker's tile: along the danger
//! field where the account is charged danger, else the plain walk. A place is done in one way only: a hop, by
//! standing on its landing; a bank stop or the arrival, by standing on it, which plans the trip again from there.
//!
//! The trip is planned again when its [`Engine::trip_key`] changes, when the walker moved further between calls
//! than a tick's walk, when the walk to the place grows by more than walking could explain, when it stops getting
//! shorter, or after [`RouteKeeper::invalidate`]. One instance per walker, asked once a tick.
//!
//! Java's `Planner.Leg` carries a note its planner keeps for the walk held; the engine sets none and reads none, so
//! the leg here has none (`RouteKeeper.java:214`).

use fastrsc_game_data::geometry::{Area, Point, Rect};

use super::window_search;
use crate::engine::{Engine, TripKey};
use crate::route::{Leg, PlanRequest, PlanResult, Route, Step};

/// Tiles the walker may move between calls and still be on the kept walk: one a tick, one spare.
const STRIDE: i32 = 2;

/// Deci-ticks the walk to the current place may grow in one call and still be a walk.
const JUMP_DECI: i32 = 200;

/// Calls the walk to the current place may go without getting shorter before the trip is replanned.
const STALL_TICKS: i32 = 50;

/// `'r` is how long the accounts of the requests asked live: the kept route's packs may borrow from them.
pub struct RouteKeeper<'e, 'a: 'r, 'r> {
    nav: &'e Engine<'a>,
    kept_key: Option<TripKey>,
    kept: Option<Route<'r>>,
    kept_from: Option<Point>,
    head: usize,
    rest: i32,
    last_asked: Option<Point>,
    best_lead: i32,
    since_improve: i32,
    plans: i32,
    leads: i32,
    walks: i32,
    field_lead: bool,
    held_lead: Option<Leg>,
    held_from: Option<Point>,
}

impl<'e, 'a: 'r, 'r> RouteKeeper<'e, 'a, 'r> {
    pub fn new(nav: &'e Engine<'a>) -> Self {
        RouteKeeper {
            nav,
            kept_key: None,
            kept: None,
            kept_from: None,
            head: 0,
            rest: 0,
            last_asked: None,
            best_lead: i32::MAX,
            since_improve: 0,
            plans: 0,
            leads: 0,
            walks: 0,
            field_lead: false,
            held_lead: None,
            held_from: None,
        }
    }

    /// Full plans of the trip asked of the planner so far.
    pub fn plans(&self) -> i32 {
        self.plans
    }

    /// Walks along the danger field asked of the planner so far.
    pub fn leads(&self) -> i32 {
        self.leads
    }

    /// Walks asked of the planner so far for an account charged no danger.
    pub fn walks(&self) -> i32 {
        self.walks
    }

    /// The kept route as the planner gave it, before any re-guiding; none when none is kept.
    pub fn kept(&self) -> Option<&Route<'r>> {
        self.kept.as_ref()
    }

    /// The tile [`RouteKeeper::kept`] was planned from.
    pub fn kept_from(&self) -> Option<Point> {
        self.kept_from
    }

    /// Whether a route is kept for `request`'s trip, which [`RouteKeeper::plan`] would re-guide.
    pub fn keeps(&self, request: &PlanRequest<'_>) -> bool {
        self.kept.is_some() && self.kept_key.is_some() && self.kept_key == self.nav.trip_key(request)
    }

    /// Drops the kept route: the next [`RouteKeeper::plan`] plans the trip afresh.
    pub fn invalidate(&mut self) {
        self.kept = None;
        self.kept_from = None;
        self.kept_key = None;
        self.field_lead = false;
        self.held_lead = None;
        self.held_from = None;
        self.best_lead = i32::MAX;
        self.since_improve = 0;
    }

    /// Whether the route last returned is guided along the danger field. A search walking it then charges the field
    /// beyond what the walker can see (`step_view::beyond`), or it cuts through the field the guidance went round.
    pub fn lead_follows_field(&self) -> bool {
        self.field_lead
    }

    /// The route for `request`: the kept one, or a fresh plan, with the walk to its current place guided from
    /// `request`'s tile. A planner answer other than a planned route is returned as it is and drops the kept route.
    /// The route's `total_cost_deci` is the walk to the current place plus the kept route's cost beyond it.
    pub fn plan(&mut self, request: &PlanRequest<'r>) -> Result<PlanResult<'r>, String> {
        let pos = request.from;
        let key = self.nav.trip_key(request);
        let previous = self.last_asked;
        self.last_asked = Some(pos);
        let mut keep = self.kept.is_some()
            && key.is_some()
            && key == self.kept_key
            && previous.is_some_and(|p| Point::chebyshev(p.x, p.y, pos.x, pos.y) <= STRIDE);
        let mut crossed = false;
        if keep {
            let route = self.kept.as_ref().expect("kept");
            while let Step::Hop { landing, .. } = &route.steps[self.head]
                && *landing == pos
            {
                match place(route, self.head + 1) {
                    None => {
                        // A route ends in its arrival, so there is always a next place; plan again if not.
                        keep = false;
                        break;
                    }
                    Some(next) => {
                        self.head = next;
                        crossed = true;
                        self.best_lead = i32::MAX;
                        self.since_improve = 0;
                    }
                }
            }
        }
        if keep {
            let stop = &self.kept.as_ref().expect("kept").steps[self.head];
            if settles(stop) && stands_on(stop, Some(pos)) {
                // What happens on a bank stop or the arrival changes the pack: the next plan states the trip from
                // the far side of it.
                keep = false;
            }
        }
        let mut lead = None;
        let mut steadied = false;
        if keep {
            let stop = self.kept.as_ref().expect("kept").steps[self.head].clone();
            lead = self.lead(request, &stop)?;
            keep = match &lead {
                Some(l) => crossed || self.on_plan(l.deci),
                None => false,
            };
            if keep && crossed {
                // The walk from the landing was part of rest; it is the lead now.
                let deci = lead.as_ref().expect("kept").deci;
                self.rest -= deci;
                self.best_lead = deci;
            }
            steadied = keep && !crossed;
        }
        if !keep {
            let r = self.nav.plan(request)?;
            self.plans += 1;
            let PlanResult::Planned(planned) = r else {
                self.invalidate();
                return Ok(r);
            };
            self.kept_from = Some(pos);
            self.kept_key = key;
            self.head = place(&planned, 0).expect("a route ends in its arrival");
            self.field_lead = false;
            self.best_lead = i32::MAX;
            self.since_improve = 0;
            let stop = planned.steps[self.head].clone();
            let on = stands_on(&stop, Some(pos));
            self.kept = Some(planned.clone());
            lead = if on { None } else { self.lead(request, &stop)? };
            self.held_lead = None;
            self.held_from = None;
            match &lead {
                None => {
                    // Standing on the place is a walk of nothing, a baseline that catches a jump next call.
                    self.rest = planned.total_cost_deci;
                    self.best_lead = if on { 0 } else { i32::MAX };
                    return Ok(PlanResult::Planned(planned));
                }
                Some(l) => {
                    self.rest = planned.total_cost_deci - l.deci;
                    self.best_lead = l.deci;
                }
            }
        }
        let lead = lead.expect("a lead");
        let guide = if steadied { self.steady(lead, pos) } else { self.hold(lead, pos) };
        Ok(PlanResult::Planned(self.guided(&guide)))
    }

    /// `fresh`, unless it turns to another corridor without beating the held lead: then the held lead's seams at
    /// `fresh`'s duration. A lead's cost wobbles by a few tiles from one tile to the next where it reads a seam's
    /// span as one place, so neighbouring tiles can each lead the other way, and a walk whose steps land a tick late
    /// would trade them. Another corridor wins once it beats the held one less a tick for every tile walked since.
    fn steady(&mut self, fresh: Leg, pos: Point) -> Leg {
        if let (Some(held), Some(from)) = (&self.held_lead, self.held_from)
            && !same_corridor(held, &fresh)
        {
            let walked = window_search::STEP_COST * Point::chebyshev(from.x, from.y, pos.x, pos.y);
            if fresh.deci >= held.deci - walked {
                // The held corridor leads on.
                return Leg::new(held.crossings.clone(), fresh.deci);
            }
        }
        self.hold(fresh, pos)
    }

    fn hold(&mut self, lead: Leg, pos: Point) -> Leg {
        self.held_lead = Some(lead.clone());
        self.held_from = Some(pos);
        lead
    }

    fn on_plan(&mut self, lead_deci: i32) -> bool {
        if self.best_lead == i32::MAX {
            self.best_lead = lead_deci;
            self.since_improve = 0;
            return true;
        }
        if lead_deci > self.best_lead + JUMP_DECI {
            return false;
        }
        if lead_deci < self.best_lead {
            self.best_lead = lead_deci;
            self.since_improve = 0;
            return true;
        }
        // A walk of nothing is a place being driven, which takes as many ticks as the server gives it.
        if lead_deci == 0 {
            return true;
        }
        self.since_improve += 1;
        self.since_improve <= STALL_TICKS
    }

    /// The walk from `request`'s tile to `stop`; none when nothing on foot reaches it.
    fn lead(&mut self, request: &PlanRequest<'_>, stop: &Step<'_>) -> Result<Option<Leg>, String> {
        let area = stop_area(stop);
        let pos = request.from;
        let charged = request.policy.charges_danger(request.account.stats());
        if charged {
            self.leads += 1;
        } else {
            self.walks += 1;
        }
        // Uncharged too: of walks that cost the same, the planner may take the one less exposed.
        let lead = self.nav.walk_for(pos, &area, request.account, &request.policy)?;
        self.field_lead = charged && lead.is_some();
        Ok(lead)
    }

    fn guided(&self, lead: &Leg) -> Route<'r> {
        let route = self.kept.as_ref().expect("kept");
        let steps = &route.steps;
        let mut out = Vec::with_capacity(lead.crossings.len() + steps.len() - self.head);
        for &span in &lead.crossings {
            out.push(Step::Cross { span, pack: steps[self.head].pack().clone() });
        }
        out.extend(steps[self.head..].iter().cloned());
        Route { steps: out, total_cost_deci: self.rest + lead.deci, debits: route.debits.clone() }
    }
}

fn same_corridor(held: &Leg, fresh: &Leg) -> bool {
    let Some(first) = fresh.crossings.first() else {
        return true;
    };
    held.crossings.iter().any(|r: &Rect| {
        r.min_x <= first.min_x && r.min_y <= first.min_y && r.max_x >= first.max_x && r.max_y >= first.max_y
    })
}

fn place(route: &Route<'_>, from: usize) -> Option<usize> {
    (from..route.steps.len()).find(|&i| !matches!(route.steps[i], Step::Cross { .. }))
}

/// Whether standing on `stop` finishes it: a hop is finished by its landing instead.
fn settles(stop: &Step<'_>) -> bool {
    !matches!(stop, Step::Hop { .. })
}

fn stop_area(stop: &Step<'_>) -> Area {
    match stop {
        Step::Hop { entry, .. } => Area::from(*entry),
        Step::BankStop { bank, .. } => Area::from(*bank),
        Step::Arrive { target, .. } => *target,
        Step::Cross { span, .. } => panic!("a seam is not a stop: {span:?}"),
    }
}

fn stands_on(stop: &Step<'_>, pos: Option<Point>) -> bool {
    pos.is_some_and(|p| stop_area(stop).contains(p.x, p.y))
}
