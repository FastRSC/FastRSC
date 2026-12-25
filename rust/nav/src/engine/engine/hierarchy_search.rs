//! `Engine.HierarchySearch` and the legs it prices (`Engine.java:1488`–`1870`): from a tile to each bank, from each
//! bank to a goal, and from a tile straight to a goal, over the engine's own graph, with the exact walks near a leg's
//! start. Terms are [`Klass`]es: the resolved account's own where they are its, else new ones.
//!
//! Java reads the resolved account a plan runs for off its thread (`resolveTl`); here it is handed in.

use std::sync::Arc;

use fastrsc_game_data::geometry::{Area, Point};

use super::{Comp, Engine, Klass, Resolved, Scratch};
use crate::engine::DangerClass;
use crate::engine::TAG_BOUNDARY;
use crate::engine::danger_field::DangerField;
use crate::engine::leg_search::{Link, Steps};

/// A leg priced: a hierarchy leg to or from a bank, or a direct one.
#[derive(Clone)]
pub(super) enum Priced {
    Comp(Comp),
    Direct(DirectLeg),
}

impl Priced {
    pub(super) fn weight(&self) -> i64 {
        match self {
            Priced::Comp(c) => c.cost,
            Priced::Direct(d) => d.weight,
        }
    }

    pub(super) fn time(&self) -> i64 {
        match self {
            Priced::Comp(c) => c.time,
            Priced::Direct(d) => d.time,
        }
    }
}

/// A direct leg: the local window's exact walk where `links` is empty, else the hierarchy's route.
#[derive(Clone)]
pub(super) struct DirectLeg {
    from: Point,
    goal: Point,
    weight: i64,
    time: i64,
    links: Vec<Link>,
}

impl<'a> Engine<'a> {
    fn tile_to_goal(&self, sc: &mut Scratch, from: Point, goal: Point, k: &Arc<Klass>) -> Comp {
        let rest = &mut sc.rest;
        let g = self.goal_labels(rest, goal, k);
        if !g.ranks.is_empty() {
            self.run_from_tile(&mut rest.search.forward, from, k);
        }
        self.to_goal(&rest.search, from, goal, k, &g)
    }

    /// Tile to every bank, index-aligned with the bank nodes.
    fn tile_to_banks(&self, sc: &mut Scratch, from: Point, k: &Arc<Klass>) -> Vec<Comp> {
        let s = &mut sc.rest.search;
        self.run_from_tile(&mut s.forward, from, k);
        let best = self.meet_banks(&s.forward, k.metric(self).to_bank_labels());
        (0..self.bank_nodes.len())
            .map(|i| {
                let mut c = Comp::priced_at(best[i], k);
                c.from_tile = Some(from);
                c.bank = i as i32;
                c
            })
            .collect()
    }

    /// Every bank to a goal tile, index-aligned with the bank nodes; all unpriced for a blocked goal.
    fn banks_to_goal(&self, sc: &mut Scratch, goal: Point, k: &Arc<Klass>) -> Vec<Comp> {
        let g = self.goal_labels(&mut sc.rest, goal, k);
        let best = self.backs_to(&g, k);
        (0..self.bank_nodes.len())
            .map(|i| {
                let mut c = Comp::priced_at(best[i], k);
                c.goal_tile = Some(goal);
                c.bank = i as i32;
                c
            })
            .collect()
    }

    /// `raw`, a chain of a leg that starts at `start`, as links: each hop's entry is read off the link before.
    fn links_of(&self, raw: &[[i32; 2]], start: Point) -> Vec<Link> {
        let mut out = Vec::with_capacity(raw.len());
        let mut prev = start;
        for link in raw {
            let node = link[0];
            let tag = link[1];
            let at = self.node_point(node);
            if tag >= 0 {
                let entry = self.entry_tile_of(tag, prev);
                out.push(Link {
                    at,
                    transport: tag,
                    entry: Some(entry),
                    landing: Some(self.landing_tile_of(tag, entry, at)),
                    span: None,
                });
            } else if tag == TAG_BOUNDARY {
                out.push(Link {
                    at,
                    transport: Link::NONE,
                    entry: None,
                    landing: None,
                    span: Some(self.span_of(node)),
                });
            } else {
                out.push(Link::waypoint(at));
            }
            prev = at;
        }
        out
    }

    /// Tile to tile: the local window's exact walk unless the hierarchy's is a different route, ranked at the lighter
    /// of the two weights, as `price_tile` chooses. None when neither reaches.
    fn direct_leg(&self, sc: &mut Scratch, from: Point, goal: Point, k: &Arc<Klass>) -> Option<DirectLeg> {
        let mut tile_best = i64::MAX;
        let mut tile_time = i64::MAX;
        if let Some(local) = self.local_field(&mut sc.rest, from, goal, &k.danger)
            && local.weight(goal.x, goal.y) != i32::MAX
        {
            tile_best = local.weight(goal.x, goal.y) as i64;
            tile_time = local.time(goal.x, goal.y) as i64;
        }
        let comp = self.tile_to_goal(sc, from, goal, k);
        if tile_best == i64::MAX && comp.cost == i64::MAX {
            return None;
        }
        let exact = tile_best != i64::MAX;
        let lighter = comp.cost < tile_best || (comp.cost == tile_best && comp.time < tile_time);
        let chain = if lighter { self.chain(&mut sc.rest, &comp, None) } else { None };
        let different = if lighter && exact {
            self.different_route_time(&mut sc.rest, from, goal, chain.as_deref(), comp.time, tile_best, &k.danger)
        } else {
            -1
        };
        if lighter && (!exact || different >= 0) {
            return Some(DirectLeg {
                from,
                goal,
                weight: comp.cost,
                time: if exact { different } else { comp.time },
                links: self.links_of(chain.as_deref().unwrap_or(&[]), from),
            });
        }
        Some(DirectLeg { from, goal, weight: tile_best.min(comp.cost), time: tile_time, links: Vec::new() })
    }

    /// The field of `danger`: `hint` when it is that field.
    fn field_of(&self, danger: DangerClass, hint: Option<&Arc<DangerField>>) -> Arc<DangerField> {
        if let Some(h) = hint
            && h.danger_class() == danger
        {
            return Arc::clone(h);
        }
        let rung = if danger.scale == 0 { 0 } else { self.danger_map.rung_of(danger.gate) };
        self.danger_field(rung, danger.scale)
    }

    /// These arrays' class: the resolved account's own when they are its.
    fn klass_for(
        &self,
        current: Option<&Resolved>,
        can_use: Arc<Vec<bool>>,
        t_costs: Arc<Vec<i32>>,
        danger: Arc<DangerField>,
    ) -> Arc<Klass> {
        if let Some(r) = current
            && Arc::ptr_eq(&r.danger, &danger)
            && Arc::ptr_eq(&r.klass.t_costs, &t_costs)
            && *r.can_use == *can_use
        {
            return Arc::clone(&r.klass);
        }
        Klass::new(can_use, t_costs, danger)
    }

    /// `HierarchySearch.terms`: the terms of `can_use` at `costs` under `danger`. `from`, when given, is terms of the
    /// same danger these differ from in a few transports. Java's class starts its metric from its parent's, which
    /// saves work and changes no weight; this routing customizes each class whole.
    pub(super) fn search_terms(
        &self,
        current: Option<&Resolved>,
        can_use: Arc<Vec<bool>>,
        costs: Arc<Vec<i32>>,
        danger: DangerClass,
        from: Option<&Arc<Klass>>,
    ) -> Arc<Klass> {
        if let Some(parent) = from {
            return Klass::new(can_use, costs, self.field_of(danger, Some(&parent.danger)));
        }
        let field = self.field_of(danger, current.map(|r| &r.danger));
        if let Some(r) = current
            && let Some(b) = &r.klass_b
            && Arc::ptr_eq(&b.can_use, &can_use)
            && Arc::ptr_eq(&b.t_costs, &costs)
            && Arc::ptr_eq(&b.danger, &field)
        {
            return Arc::clone(b);
        }
        self.klass_for(current, can_use, costs, field)
    }

    /// The tile of `area` a route from `from` enters it by: `from` itself inside it, else the one cheapest to reach.
    /// None when `area` has no tile to stand on.
    pub(super) fn search_entry_tile(
        &self,
        sc: &mut Scratch,
        from: Point,
        area: &Area,
        k: &Arc<Klass>,
    ) -> Option<Point> {
        // Java's from-side is the set's own search, whose forward half this one is; the backward half the area's
        // labels are built in is another set's, which no answer reads once they are copied out.
        std::mem::swap(&mut sc.batch, &mut sc.rest.search);
        let out = self.entry_tile(&mut sc.rest, from, area, k, &k.danger, &mut sc.batch);
        std::mem::swap(&mut sc.batch, &mut sc.rest.search);
        out
    }

    pub(super) fn search_from_tile(&self, sc: &mut Scratch, from: Point, k: &Arc<Klass>) -> Vec<Priced> {
        self.tile_to_banks(sc, from, k).into_iter().map(Priced::Comp).collect()
    }

    pub(super) fn search_to_goal(&self, sc: &mut Scratch, goal: Point, k: &Arc<Klass>) -> Vec<Priced> {
        self.banks_to_goal(sc, goal, k).into_iter().map(Priced::Comp).collect()
    }

    pub(super) fn search_direct(&self, sc: &mut Scratch, from: Point, goal: Point, k: &Arc<Klass>) -> Option<Priced> {
        self.direct_leg(sc, from, goal, k).map(Priced::Direct)
    }

    /// The steps of `leg`, which this search priced and which is reachable.
    pub(super) fn search_steps(&self, sc: &mut Scratch, leg: &Priced) -> Steps {
        match leg {
            Priced::Direct(d) => Steps { links: d.links.clone(), weight: d.weight, time: d.time },
            Priced::Comp(c) => {
                let raw = self.chain(&mut sc.rest, c, None).expect("an unreachable leg has no steps");
                let start = c.from_tile.unwrap_or_else(|| self.bank_tiles[c.bank as usize]);
                Steps { links: self.links_of(&raw, start), weight: c.cost, time: c.time }
            }
        }
    }

    /// The time to report for `direct` once a plan has chosen it, its steps quoted at `quoted`.
    pub(super) fn search_reported_time(&self, sc: &mut Scratch, direct: &Priced, quoted: i64) -> i64 {
        let Priced::Direct(d) = direct else {
            panic!("a direct leg is the search's direct leg");
        };
        // The local window's walk is reported as walked, as an estimate reports it.
        if !d.links.is_empty() {
            return quoted;
        }
        let walked = self.plain_local_time(&mut sc.rest, d.from, d.goal);
        if walked != i64::MAX { walked } else { quoted }
    }

    pub(super) fn node_point(&self, node: i32) -> Point {
        Point::of(self.graph.node_x(node), self.graph.node_y(node))
    }

    /// The transport's real entry tile nearest `near`, where the chain's node can be a tile or two off every entry.
    /// An entry-free transport keeps `near`.
    pub(super) fn entry_tile_of(&self, tag: i32, near: Point) -> Point {
        let t = &self.transports[tag as usize];
        let entries = t.entries();
        if t.entry_free() || entries.is_empty() {
            return near;
        }
        let mut best = near;
        let mut best_d = i32::MAX;
        for e in entries {
            let d = (e.x - near.x).abs().max((e.y - near.y).abs());
            if d < best_d {
                best_d = d;
                best = e;
            }
        }
        best
    }

    /// The transport's real landing from `entry`, not the nearest node; `node_fallback` for an entry-free one.
    pub(super) fn landing_tile_of(&self, tag: i32, entry: Point, node_fallback: Point) -> Point {
        let t = &self.transports[tag as usize];
        if !t.entry_free() { t.destination_from(entry) } else { node_fallback }
    }
}
