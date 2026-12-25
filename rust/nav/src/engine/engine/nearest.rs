//! `Engine.nearest` and its candidates' labels (`Engine.java:2116`-`2595`).

use std::collections::HashSet;

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_game_data::world::collision_map::WIDTH;

use super::super::cluster_geometry;
use super::super::danger_field::DangerField;
use super::super::local_field::LocalField;
use super::super::packed_cost::{self, INF};
use super::super::plain_search::PlainSearch;
use super::super::static_target_tables::Targets;
use super::{Engine, FundedFrom, GoalLabels, Klass, Price, Resolved, Rest, Scratch};
use crate::eligibility::route_context::RouteContext;
use crate::nav_policy::NavPolicy;
use crate::planner_types::{Nearest, StaticTargets};
use crate::travel_time::TravelTime;
use crate::walk::window_search;

/// The candidates of one [`StaticTargets`] query ([`Engine::static_candidates`]).
pub struct StaticCandidates {
    targets: Targets,
}

impl StaticCandidates {
    /// How many objects its ids name, those it excepts too: each a candidate index below it.
    pub fn count(&self) -> i32 {
        self.targets.total
    }

    /// The indexes of the candidates the query excepts, ascending.
    pub fn excepted(&self) -> Vec<i32> {
        self.targets.excluded.clone()
    }

    /// Whether the query excepts every candidate.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// The tiles candidate `index` is engaged from, as `y * WIDTH + x`.
    pub fn engage(&self, index: i32) -> Vec<i32> {
        self.targets.engage(index).to_vec()
    }

    /// Candidate `index` as [`Engine::nearest`] answers it, reached in `time`.
    pub fn nearest(&self, index: i32, time: TravelTime) -> Nearest {
        self.targets.nearest(index, time)
    }
}

impl Engine<'_> {
    /// The landscape objects `statics` names as [`Engine::nearest`]'s candidates, each by its index among every object
    /// of its ids: a function of the kind and ids alone, so one index names one object in every query.
    pub fn static_candidates(&self, statics: &StaticTargets) -> StaticCandidates {
        StaticCandidates { targets: self.static_targets.select(self.map, statics) }
    }

    /// The estimate of the any-of of every candidate, and which one won: the goals in `live`, and the landscape
    /// objects `statics` names. None when none is reachable. The landscape objects are searched together rather than
    /// priced one by one.
    ///
    /// The winner is chosen by weight, like any option of one destination. For a choice between separate
    /// destinations by time, use [`Engine::estimate_batch`].
    pub fn nearest(
        &self,
        account: &dyn AccountFacts,
        from: Point,
        live: &[Dest],
        statics: &StaticTargets,
        policy: &NavPolicy,
    ) -> Result<Option<Nearest>, String> {
        let mut sc = self.take_scratch();
        let out = self.nearest_leased(&mut sc, account, from, live, statics, policy);
        self.give_scratch(sc);
        out
    }

    fn nearest_leased(
        &self,
        sc: &mut Scratch,
        account: &dyn AccountFacts,
        from: Point,
        live: &[Dest],
        statics: &StaticTargets,
        policy: &NavPolicy,
    ) -> Result<Option<Nearest>, String> {
        if !self.map.in_bounds(from.x, from.y) {
            return Ok(None);
        }
        // A destination's price is the lightest of its local walk, its hierarchy route and its funded route, so the
        // least over many is the least of three minima, each found at once: the local field read at every nearby
        // engage tile, one backward half seeded from every candidate, and the funded shape met against the
        // candidates' banked labels. The winner alone is then priced as any destination is.
        let ts = self.static_targets.select(self.map, statics);
        let ctx = RouteContext::new(account, policy, self.server_data);
        let mut r = self.resolve(&ctx, policy)?;
        let Scratch { batch: from_side, rest, .. } = sc;
        self.run_from_tile(&mut from_side.forward, from, &r.klass);
        let mut funded = self.funded_from(&ctx, from, policy, &mut r, from_side)?;
        let mut near: Vec<i32> = Vec::new();
        let mut far = None;
        if !ts.is_empty() {
            let mut widest = [-1, -1];
            ts.for_each_near(from, window_search::LOCAL_RADIUS_MAX, |g| {
                let mut any = false;
                for &tile in ts.engage(g) {
                    let tx = tile % WIDTH;
                    let ty = tile / WIDTH;
                    if LocalField::radius_for(from, Point::of(tx, ty)) < 0 {
                        continue;
                    }
                    any = true;
                    let d = Point::chebyshev(from.x, from.y, tx, ty);
                    if d > widest[0] {
                        widest[0] = d;
                        widest[1] = tile;
                    }
                }
                if any {
                    near.push(g);
                }
            });
            if widest[0] >= 0 {
                far = Some(Point::of(widest[1] % WIDTH, widest[1] / WIDTH));
            }
        }
        let local = match far {
            None => None,
            Some(far) => self.local_field(rest, from, far, &r.danger),
        };

        let mut best = Price::NONE;
        let mut best_live = -1;
        for (i, d) in live.iter().enumerate() {
            let p = self.price_dest(rest, from, d, &r, &mut funded, from_side);
            if p.deci() >= 0 && p.beats(&best) {
                best = p;
                best_live = i as i32;
            }
        }
        let mut lead = Price::NONE;
        let mut winner = -1;
        if !ts.is_empty() {
            if let Some(local) = &local {
                for &g in &near {
                    for &tile in ts.engage(g) {
                        let tx = tile % WIDTH;
                        let ty = tile / WIDTH;
                        if LocalField::radius_for(from, Point::of(tx, ty)) < 0 {
                            continue;
                        }
                        let w = local.weight(tx, ty);
                        if w != i32::MAX {
                            let p = Price { weight: w as i64, time: local.time(tx, ty) as i64 };
                            if p.beats(&lead) {
                                lead = p;
                                winner = g;
                            }
                        }
                    }
                }
            }
            let labels = self.target_labels(rest, &ts, &r.klass);
            let at = self.meet_index(&from_side.forward, &labels);
            if at >= 0 {
                let at = at as usize;
                let p = from_side.forward.dist(labels.ranks[at]) + labels.costs[at];
                let via = Price { weight: packed_cost::weight_of(p) as i64, time: p & 0xFFFF_FFFF };
                if via.beats(&lead) {
                    lead = via;
                    winner = self.owner_at(&labels, at);
                }
            }
            // No funded weight is under the cheapest stop: the banked labels matter only when it could undercut.
            if funded.usable && funded.cheapest_stop <= best.weight.min(lead.weight) {
                let klass_b = std::sync::Arc::clone(funded.klass_b.as_ref().expect("usable"));
                let banked = self.target_labels(rest, &ts, &klass_b);
                if !banked.ranks.is_empty() {
                    let via = self.price_funded(&funded, &banked);
                    if via.deci() >= 0 && via.beats(&lead) {
                        lead = via;
                        winner = self.funded_owner(&funded, &banked);
                    }
                }
            }
        }
        if winner >= 0 && best.weight >= lead.weight {
            let tiles = self.winning_tiles(rest, ts.engage(winner), lead, from, &r, &funded, from_side);
            let exact = self.price_dest(rest, from, &tiles, &r, &mut funded, from_side);
            if exact.deci() >= 0 && exact.beats(&best) {
                return Ok(Some(ts.nearest(winner, TravelTime::of_deci(exact.deci()))));
            }
        }
        Ok(if best_live < 0 {
            None
        } else {
            Some(Nearest { live: best_live, id: -1, x: -1, y: -1, dir: -1, time: TravelTime::of_deci(best.deci()) })
        })
    }

    /// The winner's tiles that can still carry its price: those whose direct weight is the winning one. Where a bank
    /// stop could undercut the win, every tile stays.
    #[allow(clippy::too_many_arguments)]
    fn winning_tiles(
        &self,
        rest: &mut Rest,
        tiles: &[i32],
        lead: Price,
        from: Point,
        r: &Resolved,
        funded: &FundedFrom,
        from_side: &PlainSearch,
    ) -> Dest {
        if funded.usable && funded.cheapest_stop <= lead.weight {
            return Targets::dest(tiles);
        }
        let mut keep = Vec::new();
        for &tile in tiles {
            let goal = Point::of(tile % WIDTH, tile / WIDTH);
            let mut w = i64::MAX;
            if let Some(local) = self.local_field(rest, from, goal, &r.danger)
                && local.weight(goal.x, goal.y) != i32::MAX
            {
                w = local.weight(goal.x, goal.y) as i64;
            }
            let g = self.goal_labels(rest, goal, &r.klass);
            if !g.ranks.is_empty() {
                let p = self.meet_labels(&from_side.forward, &g);
                if p != INF {
                    w = w.min(packed_cost::weight_of(p) as i64);
                }
            }
            if w == lead.weight {
                keep.push(tile);
            }
        }
        Targets::dest(if keep.is_empty() { tiles } else { &keep })
    }

    /// One backward half seeded from every engage tile of every candidate, each node keeping its lightest seed: each
    /// label is the cost to the nearest candidate, and its seed's owner names which. Min-plus is linear, so meeting
    /// these is meeting each candidate's own labels and keeping the least.
    fn target_labels(&self, rest: &mut Rest, ts: &Targets, k: &Klass) -> GoalLabels {
        let all = self.target_seeds(ts, &k.danger);
        let half = &mut rest.search.backward;
        half.reset();
        let owner = &mut rest.owner;
        let mut seeded = false;
        // The clusters holding an excepted candidate's tile are reduced again without it.
        let mut dirty = HashSet::new();
        for &g in &ts.excluded {
            for &tile in ts.engage(g) {
                dirty.insert(cluster_geometry::cluster_of(tile % WIDTH, tile / WIDTH));
            }
        }
        for c in 0..all.clusters.len() {
            let gc = all.clusters[c];
            let reduced;
            let (cost, from) = if dirty.contains(&gc) {
                let mut cost = vec![0; all.cost[c].len()];
                let mut from = vec![0; all.cost[c].len()];
                self.reduce_seeds(gc, &all.tiles[c], Some(ts), &k.danger, &mut cost, &mut from);
                reduced = (cost, from);
                (&reduced.0, &reduced.1)
            } else {
                (&all.cost[c], &all.owner[c])
            };
            let first = self.graph.cluster_first_node(gc);
            for m in 0..cost.len() {
                if cost[m] != INF && half.seed(first + m as i32, cost[m]) {
                    owner[self.routing.rank_of(first + m as i32) as usize] = from[m];
                    seeded = true;
                }
            }
        }
        if !seeded {
            return GoalLabels::none();
        }
        half.run(&k.metric(self));
        let mut g = GoalLabels::none();
        let mut owners = Vec::new();
        for i in 0..half.size() {
            let r = half.rank_at(i);
            let d = half.dist(r);
            if d != INF {
                g.ranks.push(r);
                g.preds.push(half.pred(r));
                owners.push(if half.pred(r) < 0 { owner[r as usize] } else { -1 });
                g.costs.push(d);
            }
        }
        g.owners = Some(owners);
        g
    }

    /// A target set's seeds reduced per cluster: on each node of each cluster an engage tile lies in, the least walk
    /// cost over those tiles and its candidate. `tiles[c]` keeps cluster `clusters[c]`'s (candidate, tile) pairs in
    /// seeding order, so it can be reduced again without some of them.
    fn target_seeds(&self, ts: &Targets, danger: &DangerField) -> TargetSeeds {
        // In first-seen cluster order, as Java's linked map keeps them.
        let mut order: Vec<i32> = Vec::new();
        let mut pairs_of: std::collections::HashMap<i32, Vec<i32>> = std::collections::HashMap::new();
        ts.for_each_of_ids(|g| {
            for &tile in ts.engage(g) {
                let gc = cluster_geometry::cluster_of(tile % WIDTH, tile / WIDTH);
                let pairs = pairs_of.entry(gc).or_insert_with(|| {
                    order.push(gc);
                    Vec::new()
                });
                pairs.push(g);
                pairs.push(tile);
            }
        });
        let mut out = TargetSeeds { clusters: Vec::new(), cost: Vec::new(), owner: Vec::new(), tiles: Vec::new() };
        for gc in order {
            let tiles = pairs_of.remove(&gc).expect("seen");
            let nodes = self.graph.cluster_node_count(gc) as usize;
            let mut cost = vec![0; nodes];
            let mut owner = vec![0; nodes];
            self.reduce_seeds(gc, &tiles, None, danger, &mut cost, &mut owner);
            out.clusters.push(gc);
            out.cost.push(cost);
            out.owner.push(owner);
            out.tiles.push(tiles);
        }
        out
    }

    /// Cluster `gc`'s least seed per node over `pairs`, less what `except` excepts; ties keep the first.
    fn reduce_seeds(
        &self,
        gc: i32,
        pairs: &[i32],
        except: Option<&Targets>,
        danger: &DangerField,
        cost: &mut [i64],
        owner: &mut [i32],
    ) {
        cost.fill(INF);
        owner.fill(-1);
        let mut times = vec![0; cost.len()];
        for &[g, tile] in pairs.as_chunks::<2>().0 {
            if except.is_some_and(|e| e.is_excluded(g)) {
                continue;
            }
            let Some(seeds) = self.goal_seeds(Point::of(tile % WIDTH, tile / WIDTH), gc, danger, &mut times) else {
                continue;
            };
            for m in 0..seeds.len() {
                if seeds[m] != i32::MAX {
                    let p = packed_cost::pack(seeds[m], times[m]);
                    if p < cost[m] {
                        cost[m] = p;
                        owner[m] = g;
                    }
                }
            }
        }
    }

    /// The candidate [`Engine::price_funded`] reached over `g_b`, or -1.
    fn funded_owner(&self, f: &FundedFrom, g_b: &GoalLabels) -> i32 {
        let klass_b = f.klass_b.as_ref().expect("usable");
        let backs = self.backs_to(g_b, klass_b);
        let mut bank = -1i32;
        let mut best = i64::MAX;
        let mut best_time = i64::MAX;
        for i in 0..self.bank_nodes.len() {
            let to = f.to_bank[i];
            let back = backs[i];
            if to == INF || back == INF {
                continue;
            }
            let total = packed_cost::weight_of(to) as i64 + f.stops[i] as i64 + packed_cost::weight_of(back) as i64;
            let time = (to & 0xFFFF_FFFF) + f.stops[i] as i64 + (back & 0xFFFF_FFFF);
            if total < best || (total == best && time < best_time) {
                best = total;
                best_time = time;
                bank = i as i32;
            }
        }
        if bank < 0 {
            return -1;
        }
        let metric = klass_b.metric(self);
        let labels = metric.from_bank_labels();
        let banks = self.bank_nodes.len();
        let slot_of = self.routing.bank_slots();
        let mut min = INF;
        let mut at = -1i32;
        for (j, &rank) in g_b.ranks.iter().enumerate() {
            let slot = slot_of[rank as usize];
            if slot < 0 {
                continue;
            }
            let via = labels[slot as usize * banks + bank as usize] + g_b.costs[j];
            if via < min {
                min = via;
                at = j as i32;
            }
        }
        if at < 0 { -1 } else { self.owner_at(g_b, at as usize) }
    }
}

/// `Engine.TargetSeeds`.
struct TargetSeeds {
    clusters: Vec<i32>,
    cost: Vec<Vec<i64>>,
    owner: Vec<Vec<i32>>,
    tiles: Vec<Vec<i32>>,
}
