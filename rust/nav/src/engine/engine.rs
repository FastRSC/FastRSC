//! `Engine`: the planner's hierarchical router over a [`ClusterGraph`], as far as estimates and the danger map go.
//!
//! Java's engine keeps much in caches that only save work: the thread's `ResolveMemo`, the class tables, the metric
//! and goal-label stores (which `NavCaches.none()` keeps nothing in) and the batch rows (which exist only over caches
//! that retain). Here an account is resolved, and its classes and labels computed, on every ask; the answers are the
//! same. The scratch sets are kept as Java keeps them, in a pool lent for the outermost call: the local field a set
//! last held answers [`Engine::plain_local_time`], so which set a call gets is observable.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{CollisionMap, FLOOR_HEIGHT, WIDTH};
use fastrsc_java::format::{Arg, format};

use super::cluster_geometry::{self, CLUSTER_SIZE, TOTAL_CLUSTERS};
use super::cluster_graph::{ClusterGraph, Transports};
use super::danger_field::DangerField;
use super::danger_map::DangerMap;
use super::flat_walk::FlatWalk;
use super::legs::Legs;
use super::local_field::LocalField;
use super::packed_cost::{self, INF};
use super::plain_routing::{PlainMetric, PlainRouting};
use super::plain_search::{Half, PlainSearch};
use super::static_target_tables::StaticTargetTables;
use super::step_masks::StepMasks;
use super::tracer::Tracer;
use super::{STEP_COST, TAG_BOUNDARY};
use crate::bank_site::{self, BankSite};
use crate::cache::NavCaches;
use crate::eligibility::eligibility_inputs::{Fact, Kind};
use crate::eligibility::prereq::Prereq;
use crate::eligibility::route_context::RouteContext;
use crate::eligibility::skill_breakpoints::SkillBreakpoints;
use crate::log;
use crate::nav_policy::NavPolicy;
use crate::planner_types::{DangerCharge, Exposure, NoExposure};
use crate::route::{Leg, Route};
use crate::traced_route::TracedRoute;
use crate::transports::all_transports;
use crate::travel_time::TravelTime;
use crate::walk::window_search;

mod hierarchy_search;
mod nearest;
mod plan;
mod trip_key;

pub use nearest::StaticCandidates;
pub use trip_key::TripKey;

pub use plan::{RoutingClass, Waypoint, fare_float, with_fares, with_floors};

const LOG: &str = "openrsc.nav.engine.Engine";

/// What a charged account's danger bases are multiplied by into weight.
const DANGER_SCALE: i32 = 100;

const SHARED_FIELDS: usize = 512;

/// How far the hierarchy's weight to an area may read under the window's own walk and still be that walk.
const SPAN_SLACK: i64 = 2 * STEP_COST as i64;

/// `NavInputs`: what an engine is built over.
pub struct NavInputs<'a> {
    pub server_data: &'a ServerData,
    pub transports: Transports,
    pub banks: Arc<Vec<BankSite>>,
    pub caches: NavCaches,
}

/// One cluster of the danger map: its first tile, and per tile row by row (`CLUSTER_SIZE` a side) the base a step onto
/// it is charged, the combat level from which it is not, `0` and `0` for none, and the combat level from which an
/// aggressor picks no target there, `0` for none and `0xFFFF` for any level, which no charge reflects
/// (NpcBehavior.java:387 and NpcBehavior.java:380 at df86308af).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DangerPlane {
    pub x0: i32,
    pub y0: i32,
    pub base: Vec<i16>,
    pub ceiling: Vec<i16>,
    pub exposure: Vec<i16>,
}

/// A destination's price: the weight every choice inside it is made by, and the time reported for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Price {
    weight: i64,
    time: i64,
}

impl Price {
    const NONE: Price = Price { weight: i64::MAX, time: i64::MAX };

    fn beats(&self, o: &Price) -> bool {
        self.weight < o.weight || (self.weight == o.weight && self.time < o.time)
    }

    /// Deci-ticks, or -1 for no route: a weight without a duration counts as none.
    fn deci(&self) -> i32 {
        if self.weight == i64::MAX || self.time >= i32::MAX as i64 { -1 } else { self.time as i32 }
    }
}

/// One routing class, the transports usable at what cost under which danger field, and the metric that prices it,
/// customized on first use. Java's class also carries its metric key and its parent, which only its caches read.
struct Klass {
    can_use: Arc<Vec<bool>>,
    t_costs: Arc<Vec<i32>>,
    danger: Arc<DangerField>,
    held: OnceLock<Arc<PlainMetric>>,
}

impl Klass {
    fn new(can_use: Arc<Vec<bool>>, t_costs: Arc<Vec<i32>>, danger: Arc<DangerField>) -> Arc<Klass> {
        Arc::new(Klass { can_use, t_costs, danger, held: OnceLock::new() })
    }

    fn metric(&self, e: &Engine<'_>) -> Arc<PlainMetric> {
        Arc::clone(
            self.held.get_or_init(|| Arc::new(e.routing.customize(e.map, &self.danger, &self.can_use, &self.t_costs))),
        )
    }

    /// Whether [`Klass::metric`] answers without customizing.
    fn metric_at_hand(&self) -> bool {
        self.held.get().is_some()
    }
}

/// One leg priced through the hierarchy: its weight, the time of the route the weight chose, and the query that
/// priced it.
#[derive(Clone)]
struct Comp {
    cost: i64,
    time: i64,
    klass: Arc<Klass>,
    from_tile: Option<Point>,
    goal_tile: Option<Point>,
    bank: i32,
}

impl Comp {
    fn priced_at(packed: i64, k: &Arc<Klass>) -> Comp {
        let mut c =
            Comp { cost: i64::MAX, time: i64::MAX, klass: Arc::clone(k), from_tile: None, goal_tile: None, bank: -1 };
        if packed != INF {
            c.cost = packed_cost::weight_of(packed) as i64;
            c.time = packed & 0xFFFF_FFFF;
        }
        c
    }
}

/// What a backward half from a goal reaches under one class: its ranks ascending, each one's cost to the goal and the
/// edge that set it. Empty for a blocked goal. `from_banks` holds, once asked, every bank's cost to the goal;
/// `owners`, for a set of goals, names the goal a seed label stands for.
struct GoalLabels {
    ranks: Vec<i32>,
    costs: Vec<i64>,
    preds: Vec<i32>,
    from_banks: OnceCell<Vec<i64>>,
    owners: Option<Vec<i32>>,
}

impl GoalLabels {
    fn none() -> GoalLabels {
        GoalLabels {
            ranks: Vec::new(),
            costs: Vec::new(),
            preds: Vec::new(),
            from_banks: OnceCell::new(),
            owners: None,
        }
    }
}

/// One account's resolution under one policy: its danger field, eligibility and costs, and the routing classes they
/// make.
struct Resolved {
    danger: Arc<DangerField>,
    can_use: Arc<Vec<bool>>,
    /// The banked class's vector, computed when the banked class is first asked for.
    can_use_banked: Option<Arc<Vec<bool>>>,
    /// The matched-prereq set that decided `can_use`; none where overrides or the all-eligible probe gave a vector of
    /// its own.
    matched: Option<Vec<i64>>,
    fact_bits: Option<Vec<i64>>,
    klass: Arc<Klass>,
    banked_known: bool,
    /// Whether a bank stop opens any transport the carried class refuses; known once `banked_known`.
    relaxed: bool,
    klass_b: Option<Arc<Klass>>,
    /// Whether banking only adds transports.
    banked_superset: bool,
    /// The terms a plan's funded shape draws its gates' items under where a bank stop opens nothing the pack shuts,
    /// made when first asked for.
    funded_terms: Option<Arc<Klass>>,
}

/// The from-side of the funded shape, shared by every destination of a batch.
#[derive(Default)]
struct FundedFrom {
    /// False when a bank stop opens no gate the pack cannot: the funded shape adds nothing.
    usable: bool,
    t_costs_b: Option<Arc<Vec<i32>>>,
    klass_b: Option<Arc<Klass>>,
    banked_superset: bool,
    banked_run: bool,
    /// Per bank, the weight of reaching it plus its stop; `i64::MAX` where it is out of reach.
    bank_reach: Vec<i64>,
    stops: Arc<Vec<i32>>,
    /// Per bank, the packed cost of reaching it under the carried class; `INF` for none.
    to_bank: Vec<i64>,
    /// The least of `bank_reach`.
    cheapest_stop: i64,
}

/// A policy's overrides resolved: the costs (the base costs themselves when unchanged), the transports prohibited and
/// lifted, and the bank stops' costs.
struct Overrides {
    costs: Arc<Vec<i32>>,
    prohibited: Vec<usize>,
    lifted: Vec<usize>,
    stops: Arc<Vec<i32>>,
}

/// The searches a query works in, lent for its outermost call.
struct Scratch {
    batch: PlainSearch,
    /// A walk's own search, apart from a plan's.
    walk_from: PlainSearch,
    rest: Rest,
}

struct Rest {
    search: PlainSearch,
    banked: PlainSearch,
    owner: Vec<i32>,
    flat: FlatWalk,
    /// The last local field this set's holder built, for the next walk from the same tile.
    local: Option<Arc<LocalField>>,
}

pub struct Engine<'a> {
    server_data: &'a ServerData,
    danger_map: Arc<DangerMap>,
    map: &'a CollisionMap,
    graph: Arc<ClusterGraph>,
    legs: Legs<'a>,
    transports: Transports,
    base_costs: Arc<Vec<i32>>,
    names: Vec<String>,
    policy_keys: Vec<[Vec<String>; 3]>,
    unique_prereqs: Vec<Prereq>,
    distinct_facts: Vec<Fact>,
    bank_relaxed_facts: Vec<usize>,
    pack_facts: Vec<usize>,
    room_facts: Vec<usize>,
    skill_breakpoints: SkillBreakpoints,
    prereq_programs: Vec<Vec<i32>>,
    longest_program: usize,
    prereq_of: Vec<usize>,
    bank_nodes: Vec<i32>,
    bank_tiles: Vec<Point>,
    bank_costs: Arc<Vec<i32>>,
    bank_by_name: HashMap<String, usize>,
    bank_names: HashSet<String>,
    danger_fields: Mutex<HashMap<i32, Arc<DangerField>>>,
    routing: Arc<PlainRouting>,
    scratch: Mutex<Vec<Scratch>>,
    /// How many scratch sets were ever made.
    scratch_made: AtomicUsize,
    step_masks: StepMasks<'a>,
    /// Recent local fields by origin tile, for any caller: one taken only for exactly the build it is, so a caller
    /// gets the field it would have built.
    shared_fields: Mutex<Vec<Option<Arc<LocalField>>>>,
    graph_shape: String,
    /// The class a walk is priced under: no transport, no danger.
    walk_klass: OnceLock<Arc<Klass>>,
    /// Per danger field's signature, the walk class charged by it.
    danger_walk_klasses: Mutex<HashMap<i32, Arc<Klass>>>,
    static_targets: StaticTargetTables,
}

impl<'a> Engine<'a> {
    /// Builds the graph, the danger map and the routing: seconds on the full map. An error, Java's
    /// `IllegalStateException` or `IllegalArgumentException`, when two banks share a name, a bank shares one with a
    /// declared transport, or a transport gates on what a route cannot model.
    pub fn new(inputs: NavInputs<'a>) -> Result<Engine<'a>, String> {
        let server_data = inputs.server_data;
        let danger_map =
            Arc::new(DangerMap::build(server_data.npc_spawns(), |id| server_data.npc(id), server_data.collision_map()));
        let map = server_data.collision_map();
        let transports = inputs.transports;
        let graph = ClusterGraph::build(server_data, &transports, &inputs.banks);
        let n = transports.len();
        let mut base_costs = vec![0; n];
        let mut names = Vec::with_capacity(n);
        let mut policy_keys = Vec::with_capacity(n);
        // Transports share gates heavily (door pairs, quest families): the gate trees are deduplicated, so one pass
        // over the unique set classifies an account.
        let mut uniq: HashMap<Prereq, usize> = HashMap::new();
        let mut unique_prereqs: Vec<Prereq> = Vec::new();
        let mut prereq_of = vec![0; n];
        for (i, t) in transports.iter().enumerate() {
            let p = t.prereq();
            let at = match uniq.get(&p) {
                Some(&at) => at,
                None => {
                    require_routable(t.as_ref())?;
                    uniq.insert(p.clone(), unique_prereqs.len());
                    unique_prereqs.push(p);
                    unique_prereqs.len() - 1
                }
            };
            prereq_of[i] = at;
            base_costs[i] = t.cost().max(0);
            names.push(t.name().to_owned());
            policy_keys.push(t.policy_keys());
        }
        let legs = Legs::new(map, Arc::clone(&graph), &inputs.caches);
        let mut fact_numbers: HashMap<Fact, i32> = HashMap::new();
        let mut distinct_facts: Vec<Fact> = Vec::new();
        let mut prereq_programs = Vec::with_capacity(unique_prereqs.len());
        let mut longest = 1;
        for p in &unique_prereqs {
            let program = p.compile(&mut |f| {
                *fact_numbers.entry(f.clone()).or_insert_with(|| {
                    distinct_facts.push(f.clone());
                    distinct_facts.len() as i32 - 1
                })
            });
            longest = longest.max(program.len());
            prereq_programs.push(program);
        }
        // A gate that reads a fact negated wants it false, which the banked reading (true) would never give.
        let mut negated: HashSet<&Fact> = HashSet::new();
        for p in &unique_prereqs {
            negated.extend(p.negated_facts());
        }
        let mut relaxed = Vec::new();
        let mut pack_read = Vec::new();
        let mut room = Vec::new();
        for (i, f) in distinct_facts.iter().enumerate() {
            if f.kind == Kind::ROOM_FOR {
                room.push(i);
            }
            if f.bank_relaxed() && !negated.contains(f) {
                relaxed.push(i);
            }
            if f.reads_pack() {
                pack_read.push(i);
            }
        }
        let skill_breakpoints = SkillBreakpoints::of(&distinct_facts);
        let bank_count = graph.bank_node_count() as usize;
        let mut bank_nodes = vec![0; bank_count];
        let mut bank_costs = vec![0; bank_count];
        let mut bank_by_name = HashMap::new();
        let mut bank_names = HashSet::new();
        let mut site_at: HashMap<Point, &BankSite> = HashMap::new();
        for b in inputs.banks.iter() {
            site_at.insert(b.tile, b);
            bank_names.insert(b.name.clone());
        }
        let mut bank_at = Vec::with_capacity(bank_count);
        for i in 0..bank_count {
            bank_nodes[i] = graph.bank_node(i as i32);
            let at = Point::of(graph.node_x(bank_nodes[i]), graph.node_y(bank_nodes[i]));
            bank_at.push(at);
            let Some(site) = site_at.get(&at) else {
                return Err(format!("bank node {at} is no bank's stand tile"));
            };
            bank_costs[i] = site.cost;
            if all_transports::declares(&site.name) || bank_by_name.insert(site.name.clone(), i).is_some() {
                return Err(format!("bank name '{}' is not a unique cost-override key", site.name));
            }
        }
        let t0 = std::time::Instant::now();
        let danger_fields = Mutex::new(HashMap::new());
        let routing = Arc::new(PlainRouting::new(Arc::clone(&graph)));
        let mut e = Engine {
            server_data,
            danger_map,
            map,
            graph,
            legs,
            transports,
            base_costs: Arc::new(base_costs),
            names,
            policy_keys,
            unique_prereqs,
            distinct_facts,
            bank_relaxed_facts: relaxed,
            pack_facts: pack_read,
            room_facts: room,
            skill_breakpoints,
            prereq_programs,
            longest_program: longest,
            prereq_of,
            bank_nodes,
            bank_tiles: bank_at,
            bank_costs: Arc::new(bank_costs),
            bank_by_name,
            bank_names,
            danger_fields,
            routing,
            scratch: Mutex::new(Vec::new()),
            scratch_made: AtomicUsize::new(0),
            step_masks: StepMasks::new(map),
            shared_fields: Mutex::new(vec![None; SHARED_FIELDS]),
            graph_shape: String::new(),
            walk_klass: OnceLock::new(),
            danger_walk_klasses: Mutex::new(HashMap::new()),
            static_targets: StaticTargetTables::new(),
        };
        // Every field a metric can be customized under: each rung with avoidance on (danger_for's key).
        for rung in 0..=e.danger_map.rung_of(i32::MAX) {
            e.danger_field(rung, DANGER_SCALE);
        }
        e.graph_shape = e.describe_graph_shape();
        log::info(LOG, || {
            format!(
                "nav: engine loaded — {} transports, {} unique prereqs, {} nodes, {} banks; {}; routing in {}ms: {}",
                e.transports.len(),
                e.unique_prereqs.len(),
                e.graph.total_nodes(),
                e.bank_nodes.len(),
                e.graph_shape,
                t0.elapsed().as_millis(),
                e.routing.describe()
            )
        });
        Ok(e)
    }

    /// The banks' stand tiles, in the order per-bank answers are given in.
    pub fn bank_tiles(&self) -> &[Point] {
        &self.bank_tiles
    }

    pub fn graph(&self) -> &Arc<ClusterGraph> {
        &self.graph
    }

    pub fn transports(&self) -> &Transports {
        &self.transports
    }

    pub fn danger_map(&self) -> &DangerMap {
        &self.danger_map
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The distinct facts that read the pack.
    pub fn pack_facts(&self) -> &[usize] {
        &self.pack_facts
    }

    pub fn room_facts(&self) -> &[usize] {
        &self.room_facts
    }

    pub fn skill_breakpoints(&self) -> &SkillBreakpoints {
        &self.skill_breakpoints
    }

    /// The danger map's clusters that have danger or exposure, in cluster order.
    pub fn danger_planes(&self) -> Vec<DangerPlane> {
        let cells = (CLUSTER_SIZE * CLUSTER_SIZE) as usize;
        let mut planes = Vec::new();
        for c in 0..self.danger_map.cluster_count() {
            let base = self.danger_map.base_cells(c);
            let exposure = self.danger_map.exposure_cells(c);
            if base.is_some() || exposure.is_some() {
                planes.push(DangerPlane {
                    x0: cluster_geometry::min_x(c),
                    y0: cluster_geometry::min_y(c),
                    base: base.map_or_else(|| vec![0; cells], <[i16]>::to_vec),
                    ceiling: match base {
                        None => vec![0; cells],
                        Some(_) => self.danger_map.ceil_cells(c).expect("a ceiling beside every base").to_vec(),
                    },
                    exposure: exposure.map_or_else(|| vec![0; cells], <[i16]>::to_vec),
                });
            }
        }
        planes
    }

    /// The raw danger penalty `account` is charged at `(x, y)` under `policy`, 0 for none (`Engine.java:1971`).
    pub fn danger_at(&self, account: &dyn AccountFacts, policy: &NavPolicy, x: i32, y: i32) -> Result<i32, String> {
        Ok(self.danger_field_of(account, policy)?.raw_penalty_at(x, y))
    }

    /// The danger field [`Engine::danger_at`] reads, resolved once: Java resolves on each call through its resolution
    /// cache, so one resolution serves every tile alike.
    pub fn danger_field_of(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> Result<Arc<DangerField>, String> {
        let ctx = RouteContext::new(account, policy, self.server_data);
        Ok(self.resolve(&ctx, policy)?.danger)
    }

    /// The tiles `Planner.exposure` names for `account` under `policy`. This engine breaks no ties by them: its own
    /// exposure is [`NO_EXPOSURE`].
    pub fn exposure_of(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> Box<dyn Exposure> {
        if !self.danger_map.any_exposure() {
            return Box::new(NoExposure);
        }
        let gate = self.danger_class(account, policy).gate;
        Box::new(EngineExposure { map: Arc::clone(&self.danger_map), gate })
    }

    /// What `account` is charged for the danger of each tile under `policy`: [`DangerCharge::NONE`] where its field
    /// charges nothing.
    pub fn danger_charge(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> Result<DangerCharge, String> {
        let danger = self.danger_field_of(account, policy)?;
        Ok(if danger.any_danger() { DangerCharge::of_field(danger) } else { DangerCharge::NONE })
    }

    /// The tiles a plain walk through `route`'s steps crosses from `from`, each unbroken run pulled straight, for
    /// drawing.
    pub fn trace(&self, from: Point, route: &Route<'_>) -> TracedRoute {
        Tracer::new(self.map, &self.graph).trace(from, route, true)
    }

    /// [`Engine::trace`] before its runs are pulled straight: every tile the walk through the route's steps crosses.
    pub fn trace_unpulled(&self, from: Point, route: &Route<'_>) -> TracedRoute {
        Tracer::new(self.map, &self.graph).trace(from, route, false)
    }

    /// The largest raw penalty any tile can carry (`Engine.java:2032`).
    pub fn danger_ceiling(&self) -> i32 {
        super::danger_map::TILE_CAP
    }

    /// The danger map's rung ladder: the distinct aggression thresholds, ascending.
    pub fn danger_ladder(&self) -> Vec<i32> {
        self.danger_map.ladder.clone()
    }

    fn describe_graph_shape(&self) -> String {
        let mut counts = vec![0; TOTAL_CLUSTERS as usize];
        let mut populated = 0usize;
        for (c, slot) in counts.iter_mut().enumerate() {
            *slot = self.graph.cluster_node_count(c as i32);
            if *slot > 0 {
                populated += 1;
            }
        }
        let mut non_empty: Vec<i32> = counts.iter().copied().filter(|&v| v > 0).collect();
        non_empty.sort_unstable();
        if populated == 0 {
            return "clusters: none populated".to_owned();
        }
        let total: i64 = non_empty.iter().map(|&v| v as i64).sum();
        format(
            "clusters: %d populated of %d, nodes/cluster mean=%.1f p50=%d p75=%d p90=%d p99=%d max=%d",
            &[
                Arg::Int(populated as i32),
                Arg::Int(counts.len() as i32),
                Arg::Double(total as f64 / populated as f64),
                Arg::Int(non_empty[populated / 2]),
                Arg::Int(non_empty[populated * 3 / 4]),
                Arg::Int(non_empty[(populated as f64 * 0.9) as usize]),
                Arg::Int(non_empty[(populated as f64 * 0.99) as usize]),
                Arg::Int(non_empty[populated - 1]),
            ],
        )
        .expect("a fixed format")
    }

    fn danger_field(&self, rung: i32, scale: i32) -> Arc<DangerField> {
        let key = (rung << 11) | scale;
        let mut fields = self.danger_fields.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            fields.entry(key).or_insert_with(|| Arc::new(DangerField::new(Arc::clone(&self.danger_map), rung, scale))),
        )
    }

    fn plain_danger(&self) -> Arc<DangerField> {
        self.danger_field(0, 0)
    }

    fn danger_for(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> Arc<DangerField> {
        let scale = if policy.charges_danger(account.stats()) { DANGER_SCALE } else { 0 };
        // By rung, not level: every bot between two thresholds shares one field. Nothing is charged with a policy
        // that spares the account, so there every bot is rung 0.
        let rung = if scale == 0 { 0 } else { self.danger_map.rung_of(account.stats().combat_level()) };
        self.danger_field(rung, scale)
    }

    /// `account` resolved under `policy`.
    fn resolve(&self, ctx: &RouteContext<'_>, policy: &NavPolicy) -> Result<Resolved, String> {
        let danger = self.danger_for(ctx.account, policy);
        let mut matched = None;
        let mut fact_bits = None;
        let (can_use, t_costs) = if policy.assume_all_eligible {
            let can_use = self.all_eligible(policy);
            if policy.cost_overrides.is_empty() {
                (can_use, Arc::clone(&self.base_costs))
            } else {
                let mut can_use = can_use;
                let costs = self.costs_for(policy, &mut can_use)?;
                (can_use, costs)
            }
        } else if policy.cost_overrides.is_empty() {
            let bits = self.fact_bits(ctx);
            let m = self.matched_from(&bits);
            let can_use = self.can_use_from(&m);
            matched = Some(m);
            fact_bits = Some(bits);
            (can_use, Arc::clone(&self.base_costs))
        } else {
            let bits = self.fact_bits(ctx);
            // An override can clear an entry (PROHIBITIVE), so this account's vector is a copy of its own.
            let mut can_use = self.can_use_from(&self.matched_from(&bits));
            fact_bits = Some(bits);
            let costs = self.costs_for(policy, &mut can_use)?;
            (can_use, costs)
        };
        let can_use = Arc::new(can_use);
        let klass = Klass::new(Arc::clone(&can_use), Arc::clone(&t_costs), Arc::clone(&danger));
        Ok(Resolved {
            danger,
            can_use,
            can_use_banked: None,
            matched,
            fact_bits,
            klass,
            banked_known: false,
            relaxed: false,
            klass_b: None,
            banked_superset: false,
            funded_terms: None,
        })
    }

    /// Every transport usable by fiat, for `assume_all_eligible`: the gates bypassed, bar the ones the policy itself
    /// shuts.
    fn all_eligible(&self, policy: &NavPolicy) -> Vec<bool> {
        (0..self.prereq_of.len()).map(|i| !self.policy_gated(policy, i)).collect()
    }

    /// Whether `policy` itself shuts transport `i`, a teleport of a kind it disallows; no bypass opens it.
    fn policy_gated(&self, policy: &NavPolicy, i: usize) -> bool {
        let spells_shut = !policy.teleport_spells;
        let jewellery_shut = !policy.teleport_jewellery;
        if !spells_shut && !jewellery_shut {
            return false;
        }
        let inputs = self.unique_prereqs[self.prereq_of[i]].inputs();
        (spells_shut && inputs.any_fact_of_kind(Kind::TELEPORT_SPELLS_ALLOWED))
            || (jewellery_shut && inputs.any_fact_of_kind(Kind::TELEPORT_JEWELLERY_ALLOWED))
    }

    /// Every distinct fact's truth for `ctx`, bit `i` for `distinct_facts[i]`. All are read: a fact read is a total,
    /// effect-free function of the frozen account.
    fn fact_bits(&self, ctx: &RouteContext<'_>) -> Vec<i64> {
        let mut bits = vec![0i64; self.distinct_facts.len().div_ceil(64)];
        for (i, f) in self.distinct_facts.iter().enumerate() {
            if f.test(ctx) {
                bits[i >> 6] |= 1i64 << (i & 63);
            }
        }
        bits
    }

    /// `carried` with the facts a bank stop can change read again as banked.
    fn banked_fact_bits(&self, ctx: &RouteContext<'_>, carried: &[i64]) -> Vec<i64> {
        let mut bits = carried.to_vec();
        for &i in &self.bank_relaxed_facts {
            if self.distinct_facts[i].test_banked(ctx) {
                bits[i >> 6] |= 1i64 << (i & 63);
            } else {
                bits[i >> 6] &= !(1i64 << (i & 63));
            }
        }
        bits
    }

    fn matched_from(&self, fact_bits: &[i64]) -> Vec<i64> {
        let mut matched = vec![0i64; self.unique_prereqs.len().div_ceil(64)];
        let mut stack = vec![false; self.longest_program];
        for (i, program) in self.prereq_programs.iter().enumerate() {
            if Prereq::run(program, fact_bits, &mut stack) {
                matched[i >> 6] |= 1i64 << (i & 63);
            }
        }
        matched
    }

    fn can_use_from(&self, matched: &[i64]) -> Vec<bool> {
        self.prereq_of.iter().map(|&p| (matched[p >> 6] & (1i64 << (p & 63))) != 0).collect()
    }

    /// The transport costs `policy` prices by. A `PROHIBITIVE` override clears `can_use` instead, and `LIFTED` sets
    /// it, where the policy itself does not shut the transport. An error when an override names no declared transport
    /// or bank, or prices a bank stop outside [`bank_site::COST_RULE`].
    fn costs_for(&self, policy: &NavPolicy, can_use: &mut [bool]) -> Result<Arc<Vec<i32>>, String> {
        if policy.cost_overrides.is_empty() {
            return Ok(Arc::clone(&self.base_costs));
        }
        let ov = self.resolve_overrides(&policy.cost_overrides)?;
        for &i in &ov.prohibited {
            can_use[i] = false;
        }
        for &i in &ov.lifted {
            can_use[i] = !self.policy_gated(policy, i);
        }
        Ok(ov.costs)
    }

    fn stop_costs(&self, policy: &NavPolicy) -> Result<Arc<Vec<i32>>, String> {
        if policy.cost_overrides.is_empty() {
            Ok(Arc::clone(&self.bank_costs))
        } else {
            Ok(self.resolve_overrides(&policy.cost_overrides)?.stops)
        }
    }

    fn resolve_overrides(&self, overrides: &HashMap<String, i32>) -> Result<Overrides, String> {
        let mut costs = (*self.base_costs).clone();
        let mut prohibited = Vec::new();
        let mut lifted = Vec::new();
        let mut unmatched: HashSet<&str> = overrides.keys().map(String::as_str).collect();
        for (i, cost) in costs.iter_mut().enumerate() {
            // The most specific tier a policy names decides: a price there beats a prohibit further out, a prohibit
            // wins within the tier, and a lift never overrules a prohibit.
            let mut hit: Option<&str> = None;
            let mut fenced = false;
            let mut fenced_anywhere = false;
            for tier in &self.policy_keys[i] {
                let deciding = hit.is_none();
                for key in tier {
                    let Some(&v) = overrides.get(key) else {
                        continue;
                    };
                    unmatched.remove(key.as_str());
                    let prohibit = v == NavPolicy::PROHIBITIVE;
                    fenced_anywhere |= prohibit;
                    if deciding {
                        hit = hit.or(Some(key));
                        fenced |= prohibit;
                    }
                }
            }
            if fenced {
                prohibited.push(i);
            } else if let Some(hit) = hit {
                let o = overrides[hit];
                if o == NavPolicy::LIFTED {
                    if fenced_anywhere {
                        prohibited.push(i);
                    } else {
                        lifted.push(i);
                    }
                } else {
                    *cost = o;
                }
            }
        }
        // A bank's name re-prices a stop there: a bank is priced, never prohibited or lifted. Java walks its
        // unmatched set in hash order; an error names the first bad key it meets, which here may be another.
        let mut stops = Arc::clone(&self.bank_costs);
        let mut keys: Vec<&str> = unmatched.iter().copied().collect();
        keys.sort_unstable();
        for key in keys {
            if !self.bank_names.contains(key) {
                continue;
            }
            unmatched.remove(key);
            let o = overrides[key];
            if !bank_site::valid_cost(o) {
                return Err(format!("cost override '{key}' = {o} — {}", bank_site::COST_RULE));
            }
            let Some(&bank) = self.bank_by_name.get(key) else {
                continue;
            };
            Arc::make_mut(&mut stops)[bank] = o;
        }
        // A declared transport this world lacks may be named; any other key is a typo.
        let mut rest: Vec<&str> = unmatched.into_iter().collect();
        rest.sort_unstable();
        for key in rest {
            if !all_transports::declares(key) {
                return Err(format!("cost override '{key}' names no transport"));
            }
        }
        let costs = if costs == *self.base_costs { Arc::clone(&self.base_costs) } else { Arc::new(costs) };
        Ok(Overrides { costs, prohibited, lifted, stops })
    }

    fn take_scratch(&self) -> Scratch {
        if let Some(s) = self.scratch.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            return s;
        }
        self.scratch_made.fetch_add(1, Ordering::Relaxed);
        Scratch {
            batch: self.routing.search(),
            walk_from: self.routing.search(),
            rest: Rest {
                search: self.routing.search(),
                banked: self.routing.search(),
                owner: vec![0; self.routing.node_count() as usize],
                flat: FlatWalk::default(),
                local: None,
            },
        }
    }

    fn give_scratch(&self, s: Scratch) {
        self.scratch.lock().unwrap_or_else(|e| e.into_inner()).push(s);
    }

    /// How many query scratch sets were ever made, and how many of them are out of the pool (`scratchCensus`). A set
    /// is lent for one call and back when it returns, so with no query running the second is 0; Java's counts the sets
    /// a thread pins outside any query.
    pub fn scratch_census(&self) -> [usize; 2] {
        let pooled = self.scratch.lock().unwrap_or_else(|e| e.into_inner()).len();
        let made = self.scratch_made.load(Ordering::Relaxed);
        [made, made - pooled]
    }

    /// Every transport sharing `transport`'s gate, by name, in declaration order; `transport` alone when none has it.
    pub fn same_gate(&self, transport: &str) -> Vec<String> {
        let mut by_gate: Vec<Vec<String>> = vec![Vec::new(); self.unique_prereqs.len()];
        for (i, name) in self.names.iter().enumerate() {
            let group = &mut by_gate[self.prereq_of[i]];
            if !group.contains(name) {
                group.push(name.clone());
            }
        }
        match self.names.iter().position(|n| n == transport) {
            Some(i) => by_gate[self.prereq_of[i]].clone(),
            None => vec![transport.to_string()],
        }
    }

    /// The gate of the first transport named `transport`; none for a name no transport has.
    pub fn gate_of(&self, transport: &str) -> Option<Prereq> {
        self.names.iter().position(|n| n == transport).map(|i| self.transports[i].prereq())
    }

    fn walk_klass(&self) -> Arc<Klass> {
        Arc::clone(self.walk_klass.get_or_init(|| {
            Klass::new(Arc::new(vec![false; self.transports.len()]), Arc::clone(&self.base_costs), self.plain_danger())
        }))
    }

    /// The uncharged walk from `from` into `to`; none when nothing reaches it.
    pub fn walk(&self, from: Point, to: &Area) -> Option<Leg> {
        let mut sc = self.take_scratch();
        let out = self.walk_leased(&mut sc, from, to);
        self.give_scratch(sc);
        out
    }

    fn walk_leased(&self, sc: &mut Scratch, from: Point, to: &Area) -> Option<Leg> {
        if !self.map.in_bounds(from.x, from.y) {
            return None;
        }
        let k = self.walk_klass();
        let Scratch { walk_from, rest, .. } = sc;
        self.walk_into(rest, from, to, &k, walk_from, false)
    }

    /// The walk from `from` into `to` for `account`, charged by its danger where `policy` charges it.
    pub fn walk_for(
        &self,
        from: Point,
        to: &Area,
        account: &dyn AccountFacts,
        policy: &NavPolicy,
    ) -> Result<Option<Leg>, String> {
        let mut sc = self.take_scratch();
        let out = self.walk_for_leased(&mut sc, from, to, account, policy);
        self.give_scratch(sc);
        out
    }

    fn walk_for_leased(
        &self,
        sc: &mut Scratch,
        from: Point,
        to: &Area,
        account: &dyn AccountFacts,
        policy: &NavPolicy,
    ) -> Result<Option<Leg>, String> {
        if !policy.charges_danger(account.stats()) {
            return Ok(self.walk_leased(sc, from, to));
        }
        if !self.map.in_bounds(from.x, from.y) {
            return Ok(None);
        }
        let ctx = RouteContext::new(account, policy, self.server_data);
        let field = self.resolve(&ctx, policy)?.danger;
        let k = Arc::clone(
            self.danger_walk_klasses.lock().unwrap_or_else(|e| e.into_inner()).entry(field.signature()).or_insert_with(
                || Klass::new(Arc::new(vec![false; self.transports.len()]), Arc::clone(&self.base_costs), field),
            ),
        );
        let Scratch { walk_from, rest, .. } = sc;
        Ok(self.walk_into(rest, from, to, &k, walk_from, true))
    }

    /// The walk to `goal` under a charged walk class: the local window's plain walk where it gets there, else the
    /// hierarchy's.
    fn charged_walk(
        &self,
        rest: &mut Rest,
        from: Point,
        goal: Point,
        k: &Arc<Klass>,
        s: &mut PlainSearch,
    ) -> Option<Leg> {
        if from == goal {
            return Some(Leg::new(Vec::new(), 0));
        }
        let local_time = self.plain_local_time(rest, from, goal);
        if local_time != i64::MAX {
            return Some(Leg::new(Vec::new(), local_time as i32));
        }
        self.hierarchy_walk(rest, from, goal, k, s)
    }

    fn hierarchy_walk(
        &self,
        rest: &mut Rest,
        from: Point,
        goal: Point,
        k: &Arc<Klass>,
        s: &mut PlainSearch,
    ) -> Option<Leg> {
        let g = self.goal_labels(rest, goal, k);
        if !g.ranks.is_empty() {
            self.run_from_tile(&mut s.forward, from, k);
        }
        let comp = self.to_goal(s, from, goal, k, &g);
        if comp.cost == i64::MAX {
            return None;
        }
        let chain = self.chain(rest, &comp, Some(s)).unwrap_or_default();
        Some(Leg::new(self.spans_of(&chain), comp.time.min(i32::MAX as i64) as i32))
    }

    fn spans_of(&self, chain: &[[i32; 2]]) -> Vec<Rect> {
        chain.iter().skip(1).filter(|c| c[1] == TAG_BOUNDARY).map(|c| self.span_of(c[0])).collect()
    }

    /// The uncharged walk to `goal`: the local window's unless the hierarchy's is a different, lighter one.
    fn plain_walk(&self, rest: &mut Rest, from: Point, goal: Point, s: &mut PlainSearch) -> Option<Leg> {
        if from == goal {
            return Some(Leg::new(Vec::new(), 0));
        }
        let k = self.walk_klass();
        let local_time = self.plain_local_time(rest, from, goal);
        let g = self.goal_labels(rest, goal, &k);
        if !g.ranks.is_empty() {
            self.run_from_tile(&mut s.forward, from, &k);
        }
        let comp = self.to_goal(s, from, goal, &k, &g);
        if comp.cost < local_time {
            let chain = self.chain(rest, &comp, Some(s));
            let time = if local_time == i64::MAX {
                comp.time
            } else {
                self.different_route_time(rest, from, goal, chain.as_deref(), comp.time, local_time, &k.danger)
            };
            if time >= 0 {
                return Some(Leg::new(self.spans_of(chain.as_deref().unwrap_or(&[])), time as i32));
            }
        }
        if local_time == i64::MAX { None } else { Some(Leg::new(Vec::new(), local_time as i32)) }
    }

    /// The walk into `a` under `k`, a walk-only class, charged or not. Its local part is the plain walk to the area's
    /// nearest tile inside the walker's window. Charged, it is taken where the window charges nothing or its charged
    /// walk is no heavier than the hierarchy's; else the leg names the hierarchy's seams.
    fn walk_into(
        &self,
        rest: &mut Rest,
        from: Point,
        a: &Area,
        k: &Arc<Klass>,
        s: &mut PlainSearch,
        charged: bool,
    ) -> Option<Leg> {
        if a.contains(from.x, from.y) {
            return Some(Leg::new(Vec::new(), 0));
        }
        let mut local = i64::MAX;
        let mut local_tile: Option<Point> = None;
        let win = window_search::window(self.map, from, Rect::of(a.min_x(), a.min_y(), a.max_x(), a.max_y()), None);
        if charged
            && let Some(w) = win
            && k.danger.intersects(w.min_x, w.min_y, w.max_x, w.max_y)
            && let Some(sealed) = self.sealed_window(rest, from, a, k, s, w)
        {
            return Some(sealed);
        }
        if let Some(w) = win {
            let steps = rest.flat.steps_into(
                &self.step_masks,
                w.min_x,
                w.min_y,
                w.max_x,
                w.max_y,
                from.x,
                from.y,
                a.min_x(),
                a.min_y(),
                a.max_x(),
                a.max_y(),
            );
            if steps >= 0 {
                local = steps as i64 * STEP_COST as i64;
                local_tile = Some(Point::of(rest.flat.reached % 65536, rest.flat.reached / 65536));
            }
        }
        if charged && local_tile.is_some() {
            return Some(Leg::new(Vec::new(), local as i32));
        }
        let via = self.hierarchy_entry(rest, from, a, k, s, local, local);
        if via >= 0 {
            return if charged {
                self.charged_walk(rest, from, tile_of(via), k, s)
            } else {
                self.plain_walk(rest, from, tile_of(via), s)
            };
        }
        if local_tile.is_some() {
            return Some(Leg::new(Vec::new(), local as i32));
        }
        let goal = self.primary_tile_of(a)?;
        if !self.map.in_bounds(goal.x, goal.y) {
            return None;
        }
        if charged { self.charged_walk(rest, from, goal, k, s) } else { self.plain_walk(rest, from, goal, s) }
    }

    /// The charged walk into `a` for a window the field reaches into: the window's own where it is no heavier than
    /// the hierarchy's, else the hierarchy's, seams and all. None when neither reaches.
    fn sealed_window(
        &self,
        rest: &mut Rest,
        from: Point,
        a: &Area,
        k: &Arc<Klass>,
        s: &mut PlainSearch,
        win: Rect,
    ) -> Option<Leg> {
        let best = self.hierarchy_best(rest, from, a, k, s);
        let window = rest.flat.weight_into(
            &self.step_masks,
            &k.danger,
            win.min_x,
            win.min_y,
            win.max_x,
            win.max_y,
            from.x,
            from.y,
            a.min_x(),
            a.min_y(),
            a.max_x(),
            a.max_y(),
            best.map_or(i64::MAX, |b| b[0] + SPAN_SLACK),
        );
        if window >= 0 {
            return Some(Leg::new(Vec::new(), rest.flat.reached_steps * STEP_COST));
        }
        let b = best?;
        self.hierarchy_walk(rest, from, tile_of(b[2] as i32), k, s)
    }

    /// One destination's estimate: a batch of one, as a single estimate is exactly its batch's answer.
    pub fn estimate(
        &self,
        account: &dyn AccountFacts,
        from: Point,
        dest: &Dest,
        policy: &NavPolicy,
    ) -> Result<TravelTime, String> {
        Ok(TravelTime::of_deci(self.estimate_batch(account, from, std::slice::from_ref(dest), policy)?[0]))
    }

    /// `estimateBatch` in deci-ticks (`TravelTimes.ofDeci`), -1 for no route.
    pub fn estimate_batch(
        &self,
        account: &dyn AccountFacts,
        from: Point,
        dests: &[Dest],
        policy: &NavPolicy,
    ) -> Result<Vec<i32>, String> {
        let mut sc = self.take_scratch();
        let out = self.estimate_deci_leased(&mut sc, account, from, dests, policy);
        self.give_scratch(sc);
        out
    }

    fn estimate_deci_leased(
        &self,
        sc: &mut Scratch,
        account: &dyn AccountFacts,
        from: Point,
        dests: &[Dest],
        policy: &NavPolicy,
    ) -> Result<Vec<i32>, String> {
        let mut out = vec![-1; dests.len()];
        if !self.map.in_bounds(from.x, from.y) {
            return Ok(out);
        }
        let ctx = RouteContext::new(account, policy, self.server_data);
        let mut r = self.resolve(&ctx, policy)?;
        // One from-side for the whole batch: each destination pays only its own backward half.
        let Scratch { batch: from_side, rest, .. } = sc;
        self.run_from_tile(&mut from_side.forward, from, &r.klass);
        let mut funded = self.funded_from(&ctx, from, policy, &mut r, from_side)?;
        for (i, d) in dests.iter().enumerate() {
            out[i] = self.price_dest(rest, from, d, &r, &mut funded, from_side).deci();
        }
        Ok(out)
    }

    /// The funded shape's from-side for `from`, or an unusable one when it cannot help. `from_side`'s forward half
    /// must already have run from `from` under `r`'s class.
    fn funded_from(
        &self,
        ctx: &RouteContext<'_>,
        _from: Point,
        policy: &NavPolicy,
        r: &mut Resolved,
        from_side: &PlainSearch,
    ) -> Result<FundedFrom, String> {
        let mut f = FundedFrom { cheapest_stop: i64::MAX, ..FundedFrom::default() };
        if self.bank_nodes.is_empty() || policy.assume_all_eligible {
            return Ok(f);
        }
        self.ensure_banked(ctx, r, policy)?;
        if !r.relaxed {
            return Ok(f);
        }
        let klass_b = Arc::clone(r.klass_b.as_ref().expect("a banked class where banking relaxes"));
        f.t_costs_b = Some(Arc::clone(&klass_b.t_costs));
        f.klass_b = Some(klass_b);
        f.banked_superset = r.banked_superset;
        // The leg to a bank is the walk the account can make now, under the carried class; only the leg on may use
        // the banked one.
        f.to_bank = self.meet_banks(&from_side.forward, r.klass.metric(self).to_bank_labels());
        f.stops = self.stop_costs(policy)?;
        f.bank_reach = vec![0; self.bank_nodes.len()];
        for i in 0..self.bank_nodes.len() {
            f.bank_reach[i] = if f.to_bank[i] == INF {
                i64::MAX
            } else {
                packed_cost::weight_of(f.to_bank[i]) as i64 + f.stops[i] as i64
            };
            f.cheapest_stop = f.cheapest_stop.min(f.bank_reach[i]);
        }
        f.usable = true;
        Ok(f)
    }

    /// Settles `r`'s banked class once: whether it opens anything, the class, and whether it closes none.
    fn ensure_banked(&self, ctx: &RouteContext<'_>, r: &mut Resolved, policy: &NavPolicy) -> Result<(), String> {
        if r.banked_known {
            return Ok(());
        }
        if let Some(matched) = &r.matched {
            // Every unique prereq gates some transport, so comparing the matched sets word by word answers both
            // opens and closes, and the banked class is shared like the carried one.
            let bits = self.banked_fact_bits(ctx, r.fact_bits.as_ref().expect("fact bits beside the matched set"));
            let matched_b = self.matched_from(&bits);
            let mut opens = false;
            let mut closes = false;
            for w in 0..matched_b.len() {
                opens |= (matched_b[w] & !matched[w]) != 0;
                closes |= (matched[w] & !matched_b[w]) != 0;
            }
            let can_use_b = Arc::new(self.can_use_from(&matched_b));
            r.can_use_banked = Some(Arc::clone(&can_use_b));
            r.relaxed = opens;
            if opens {
                r.klass_b = Some(Klass::new(can_use_b, Arc::clone(&self.base_costs), Arc::clone(&r.danger)));
                r.banked_superset = !closes;
            }
        } else {
            if r.can_use_banked.is_none() {
                let carried = match &r.fact_bits {
                    None => self.fact_bits(ctx),
                    Some(b) => b.clone(),
                };
                let bits = self.banked_fact_bits(ctx, &carried);
                r.can_use_banked = Some(Arc::new(self.can_use_from(&self.matched_from(&bits))));
            }
            let mut can_use_b = (**r.can_use_banked.as_ref().expect("set above")).clone();
            for (i, &usable) in can_use_b.iter().enumerate() {
                if r.relaxed {
                    break;
                }
                r.relaxed = usable && !r.can_use[i];
            }
            if r.relaxed {
                let costs = self.costs_for(policy, &mut can_use_b)?;
                let klass_b = Klass::new(Arc::new(can_use_b), costs, Arc::clone(&r.danger));
                let mut superset = true;
                for i in 0..r.can_use.len() {
                    if !superset {
                        break;
                    }
                    superset = !r.can_use[i] || klass_b.can_use[i];
                }
                r.klass_b = Some(klass_b);
                r.banked_superset = superset;
            }
        }
        r.banked_known = true;
        Ok(())
    }

    /// A goal priced through the best bank stop, `g_b` its labels under the banked class. `Price::NONE` where no bank
    /// both reaches us and opens the way.
    fn price_funded(&self, f: &FundedFrom, g_b: &GoalLabels) -> Price {
        let backs = self.backs_to(g_b, f.klass_b.as_ref().expect("usable"));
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
            }
        }
        Price { weight: best, time: best_time }
    }

    /// A floor under every weight [`Engine::price_funded`] can give: each bank's reach plus its way on with every
    /// transport usable. `i64::MAX` where no bank reaches the goal even so; `i64::MIN`, no floor, when the banked
    /// class's costs are not the base costs.
    fn funded_floor(&self, rest: &mut Rest, goal: Point, r: &Resolved, f: &FundedFrom) -> i64 {
        if !f.t_costs_b.as_ref().is_some_and(|c| Arc::ptr_eq(c, &self.base_costs)) {
            return i64::MIN;
        }
        let open =
            Klass::new(Arc::new(vec![true; self.prereq_of.len()]), Arc::clone(&self.base_costs), Arc::clone(&r.danger));
        let g = self.goal_labels(rest, goal, &open);
        let backs = self.backs_to(&g, &open);
        let mut floor = i64::MAX;
        for (i, &back) in backs.iter().enumerate() {
            if f.bank_reach[i] != i64::MAX && back != INF {
                floor = floor.min(f.bank_reach[i] + packed_cost::weight_of(back) as i64);
            }
        }
        floor
    }

    /// A floor under every funded weight: the goal direct under the banked class, plus the cheapest stop. `i64::MIN`,
    /// no floor, where banking closes any transport, `i64::MAX` where the banked class cannot reach the goal.
    fn banked_direct_floor(&self, rest: &mut Rest, from: Point, f: &mut FundedFrom, g_b: &GoalLabels) -> i64 {
        if !f.banked_superset {
            return i64::MIN;
        }
        if g_b.ranks.is_empty() {
            return i64::MAX;
        }
        if !f.banked_run {
            self.run_from_tile(&mut rest.banked.forward, from, f.klass_b.as_ref().expect("usable"));
            f.banked_run = true;
        }
        let p = self.meet_labels(&rest.banked.forward, g_b);
        if p == INF {
            i64::MAX
        } else {
            packed_cost::weight_of(p) as i64 + f.stops.iter().map(|&c| c as i64).min().unwrap_or(i64::MAX)
        }
    }

    /// Seeds `half` at a tile: its walk to each node of its cluster, and each cast source whose region holds it.
    fn seed_from_tile(&self, half: &mut Half, from: Point, danger: &DangerField) {
        half.reset();
        let sc = cluster_geometry::cluster_of(from.x, from.y);
        let first = self.graph.cluster_first_node(sc);
        let mut times = vec![0; self.graph.cluster_node_count(sc) as usize];
        let costs = self.legs.costs_at(sc, from.x, from.y, true, Some(danger), Some(&mut times));
        for (m, &c) in costs.iter().enumerate() {
            if c != i32::MAX {
                half.seed(first + m as i32, packed_cost::pack(c, times[m]));
            }
        }
        for src in 0..self.graph.cast_source_count() {
            if self.graph.cast_source_region(src).is_some_and(|r| r.contains(from.x, from.y)) {
                half.seed(self.routing.first_source() + src, 0);
            }
        }
    }

    /// `half` run from `from` under `k`, unless it still holds exactly that run.
    fn run_from_tile(&self, half: &mut Half, from: Point, k: &Klass) {
        let m = k.metric(self);
        if half.holds(&m, from) {
            return;
        }
        self.seed_from_tile(half, from, &k.danger);
        half.run(&m);
        half.hold(&m, from);
    }

    /// Seeds `half` at a goal tile: each node's walk to it. False for a goal that is fully blocked.
    fn seed_to_tile(&self, half: &mut Half, goal: Point, danger: &DangerField) -> bool {
        half.reset();
        let gc = cluster_geometry::cluster_of(goal.x, goal.y);
        let mut times = vec![0; self.graph.cluster_node_count(gc) as usize];
        let Some(seeds) = self.goal_seeds(goal, gc, danger, &mut times) else {
            return false;
        };
        let first = self.graph.cluster_first_node(gc);
        for (j, &s) in seeds.iter().enumerate() {
            if s != i32::MAX {
                half.seed(first + j as i32, packed_cost::pack(s, times[j]));
            }
        }
        true
    }

    fn to_goal(&self, from_side: &PlainSearch, from: Point, goal: Point, k: &Arc<Klass>, g: &GoalLabels) -> Comp {
        let mut c = if g.ranks.is_empty() {
            Comp::priced_at(INF, k)
        } else {
            Comp::priced_at(self.meet_labels(&from_side.forward, g), k)
        };
        c.from_tile = Some(from);
        c.goal_tile = Some(goal);
        c
    }

    /// The cheapest route from `forward`'s seeds to `g`'s goal, packed; `INF` for none.
    fn meet_labels(&self, forward: &Half, g: &GoalLabels) -> i64 {
        let mut best = INF;
        for (i, &r) in g.ranks.iter().enumerate() {
            if forward.reached(r) {
                let via = forward.dist(r) + g.costs[i];
                if via < best {
                    best = via;
                }
            }
        }
        best
    }

    fn goal_labels(&self, rest: &mut Rest, goal: Point, k: &Klass) -> GoalLabels {
        let half = &mut rest.search.backward;
        if !self.seed_to_tile(half, goal, &k.danger) {
            return GoalLabels::none();
        }
        half.run(&k.metric(self));
        let n = half.size();
        let mut g = GoalLabels::none();
        for i in 0..n {
            let r = half.rank_at(i);
            let d = half.dist(r);
            if d != INF {
                g.ranks.push(r);
                g.preds.push(half.pred(r));
                g.costs.push(d);
            }
        }
        g
    }

    fn meet_banks(&self, half: &Half, labels: &[i64]) -> Vec<i64> {
        let banks = self.bank_nodes.len();
        let mut best = vec![INF; banks];
        let slot_of = self.routing.bank_slots();
        for j in 0..half.size() {
            let r = half.rank_at(j);
            let slot = slot_of[r as usize];
            let d = half.dist(r);
            if slot < 0 || d == INF {
                continue;
            }
            let base = slot as usize * banks;
            for (i, b) in best.iter_mut().enumerate() {
                let l = labels[base + i];
                if l != INF && d + l < *b {
                    *b = d + l;
                }
            }
        }
        best
    }

    /// Per bank, the packed cost from it to `g`'s goal under `k`, `INF` for none: kept on `g`.
    fn backs_to<'g>(&self, g: &'g GoalLabels, k: &Klass) -> std::borrow::Cow<'g, [i64]> {
        if let Some(held) = g.from_banks.get() {
            return std::borrow::Cow::Borrowed(held);
        }
        let banks = self.bank_nodes.len();
        let mut best = vec![INF; banks];
        // An empty label set is shared by every blocked goal in Java: nothing is kept on it.
        if g.ranks.is_empty() {
            return std::borrow::Cow::Owned(best);
        }
        let metric = k.metric(self);
        let labels = metric.from_bank_labels();
        let slot_of = self.routing.bank_slots();
        for (j, &rank) in g.ranks.iter().enumerate() {
            let slot = slot_of[rank as usize];
            if slot < 0 {
                continue;
            }
            let d = g.costs[j];
            let base = slot as usize * banks;
            for (i, b) in best.iter_mut().enumerate() {
                let via = labels[base + i] + d;
                if via < *b {
                    *b = via;
                }
            }
        }
        std::borrow::Cow::Borrowed(g.from_banks.get_or_init(|| best))
    }

    /// A priced leg's chain, read out of the query that priced it; none if it never priced.
    fn chain(&self, rest: &mut Rest, c: &Comp, s: Option<&mut PlainSearch>) -> Option<Vec<[i32; 2]>> {
        if c.cost == i64::MAX {
            return None;
        }
        if c.from_tile.is_none() {
            // Out of a bank: both sides are kept labels, so no half runs.
            let g = self.goal_labels(rest, c.goal_tile.expect("a leg out of a bank has a goal"), &c.klass);
            let s = s.unwrap_or(&mut rest.search);
            return s.chain_from_bank(c.bank, &g.ranks, &g.costs, &g.preds);
        }
        let g = c.goal_tile.map(|goal| self.goal_labels(rest, goal, &c.klass));
        let s = s.unwrap_or(&mut rest.search);
        self.run_from_tile(&mut s.forward, c.from_tile.expect("checked above"), &c.klass);
        match g {
            Some(g) => s.chain_to_labels(&g.ranks, &g.costs, &g.preds),
            None => s.chain_to_bank(c.bank),
        }
    }

    /// One destination priced: an `AnyOf` by its lightest option, as a plan chooses; an area at its entry tile.
    fn price_dest(
        &self,
        rest: &mut Rest,
        from: Point,
        dest: &Dest,
        r: &Resolved,
        funded: &mut FundedFrom,
        from_side: &mut PlainSearch,
    ) -> Price {
        if let Dest::AnyOf(any) = dest {
            let mut best = Price::NONE;
            for a in any.options() {
                let p = self.price_dest(rest, from, &Dest::Area(*a), r, funded, from_side);
                if p.deci() >= 0 && p.beats(&best) {
                    best = p;
                }
            }
            return best;
        }
        let goal = match dest {
            Dest::Area(a) => self.entry_tile(rest, from, a, &r.klass, &r.danger, from_side),
            _ => self.primary_tile(dest),
        };
        match goal {
            Some(goal) if self.map.in_bounds(goal.x, goal.y) => self.price_tile(rest, from, goal, r, funded, from_side),
            _ => Price::NONE,
        }
    }

    /// The exact local walks around `from`, when `goal` is within a window's reach; none beyond.
    fn local_field(
        &self,
        rest: &mut Rest,
        from: Point,
        goal: Point,
        danger: &Arc<DangerField>,
    ) -> Option<Arc<LocalField>> {
        let radius = LocalField::radius_for(from, goal);
        if radius < 0 {
            return None;
        }
        if let Some(f) = &rest.local
            && f.serves(from, Some(danger), radius)
        {
            return Some(Arc::clone(f));
        }
        let at = shared_field_slot(from);
        let shared = self.shared_fields.lock().unwrap_or_else(|e| e.into_inner())[at].clone();
        let f = match shared {
            Some(f) if f.is_build_of(from, Some(danger), radius) => f,
            _ => {
                let f = Arc::new(LocalField::build(&self.step_masks, self.map, Some(Arc::clone(danger)), from, radius));
                self.shared_fields.lock().unwrap_or_else(|e| e.into_inner())[at] = Some(Arc::clone(&f));
                f
            }
        };
        rest.local = Some(Arc::clone(&f));
        Some(f)
    }

    /// The time of the hierarchy's route `chain` when it is a different route from the exact local walk of weight
    /// `local_weight`, else -1. A walk-only route is priced through entrance spans, a tile or two short where it hugs
    /// a cluster corner, so reading lighter is not enough: it may be the local walk itself. Told apart by walking the
    /// window `window_search::window` gives its seams.
    #[allow(clippy::too_many_arguments)]
    fn different_route_time(
        &self,
        rest: &mut Rest,
        from: Point,
        goal: Point,
        chain: Option<&[[i32; 2]]>,
        chain_time: i64,
        local_weight: i64,
        danger: &Arc<DangerField>,
    ) -> i64 {
        let Some(chain) = chain else {
            return -1;
        };
        // A route that takes a transport is a different route by construction.
        if chain.iter().any(|link| link[1] >= 0) {
            return chain_time;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (goal.x, goal.y, goal.x, goal.y);
        for link in &chain[1..] {
            if link[1] == TAG_BOUNDARY {
                let s = self.span_of(link[0]);
                x0 = x0.min(s.min_x);
                y0 = y0.min(s.min_y);
                x1 = x1.max(s.max_x);
                y1 = y1.max(s.max_y);
            }
        }
        let Some(bx) = window_search::window(
            self.map,
            from,
            Rect::of_points(goal, goal),
            Some(Rect { min_x: x0, min_y: y0, max_x: x1, max_y: y1 }),
        ) else {
            return -1;
        };
        // A box charging no tile prices as the plain walk, which a goal-directed search finds without filling it.
        if Arc::ptr_eq(danger, &self.plain_danger()) || !danger.charges_any_in(bx.min_x, bx.min_y, bx.max_x, bx.max_y) {
            let steps = rest.flat.steps(
                &self.step_masks,
                bx.min_x,
                bx.min_y,
                bx.max_x,
                bx.max_y,
                from.x,
                from.y,
                goal.x,
                goal.y,
            );
            return if steps >= 0 && (steps as i64 * STEP_COST as i64) < local_weight {
                (steps * STEP_COST) as i64
            } else {
                -1
            };
        }
        let walk = LocalField::over(&self.step_masks, Some(Arc::clone(danger)), from, bx);
        if (walk.weight(goal.x, goal.y) as i64) < local_weight { walk.time(goal.x, goal.y) as i64 } else { -1 }
    }

    /// The plain walk's exact time inside the local window around `from`, or `i64::MAX` beyond the window or with no
    /// walk in it.
    fn plain_local_time(&self, rest: &mut Rest, from: Point, goal: Point) -> i64 {
        let radius = LocalField::radius_for(from, goal);
        if radius < 0 {
            return i64::MAX;
        }
        if let Some(own) = &rest.local
            && own.serves_plain(from, radius)
        {
            let w = own.weight(goal.x, goal.y);
            return if w == i32::MAX { i64::MAX } else { w as i64 };
        }
        let steps = rest.flat.steps(
            &self.step_masks,
            0.max(from.x - radius),
            0.max(from.y - radius),
            (self.map.width() - 1).min(from.x + radius),
            (self.map.height() - 1).min(from.y + radius),
            from.x,
            from.y,
            goal.x,
            goal.y,
        );
        if steps < 0 { i64::MAX } else { steps as i64 * STEP_COST as i64 }
    }

    /// Tile to tile: the lightest of the local window's exact walk, the hierarchy's route, and the funded route, which
    /// stops at a bank for the gate item it lacks. Ranked by weight; the winner's own time is reported.
    fn price_tile(
        &self,
        rest: &mut Rest,
        from: Point,
        goal: Point,
        r: &Resolved,
        funded: &mut FundedFrom,
        from_side: &mut PlainSearch,
    ) -> Price {
        let mut best = i64::MAX;
        let mut best_time = i64::MAX;
        let local = self.local_field(rest, from, goal, &r.danger);
        let exact = local.as_ref().is_some_and(|l| l.weight(goal.x, goal.y) != i32::MAX);
        if let Some(l) = local.as_ref().filter(|_| exact) {
            best = l.weight(goal.x, goal.y) as i64;
            best_time = l.time(goal.x, goal.y) as i64;
        }
        let best_local = best;
        let mut via_hierarchy = false;
        let g = self.goal_labels(rest, goal, &r.klass);
        if !g.ranks.is_empty() {
            let p = self.meet_labels(&from_side.forward, &g);
            if p != INF {
                let cost = packed_cost::weight_of(p) as i64;
                let time = p & 0xFFFF_FFFF;
                // Against an exact local walk, the hierarchy's time counts only when its route is a different one; its
                // lighter weight still ranks, since the funded arm below is priced through the hierarchy too.
                let lighter = cost < best || (cost == best && time < best_time);
                if lighter {
                    best = cost;
                    if !exact {
                        best_time = time;
                        via_hierarchy = true;
                    } else {
                        let comp = self.to_goal(from_side, from, goal, &r.klass, &g);
                        let chain = self.chain(rest, &comp, Some(from_side));
                        let different =
                            self.different_route_time(rest, from, goal, chain.as_deref(), time, best_local, &r.danger);
                        if different >= 0 {
                            best_time = different;
                            via_hierarchy = true;
                        }
                    }
                }
            }
        }
        let direct = Price { weight: best, time: best_time };
        if direct.deci() < 0 {
            // Nothing direct, but a bank stop may hold the key.
            if !funded.usable {
                return Price::NONE;
            }
            let g_b = self.goal_labels(rest, goal, funded.klass_b.as_ref().expect("usable"));
            if self.banked_direct_floor(rest, from, funded, &g_b) == i64::MAX {
                return Price::NONE;
            }
            return self.price_funded(funded, &g_b);
        }
        // No funded weight is under the cheapest stop, nor under the all-usable floor, nor under the goal priced
        // direct under the banked class plus a stop: each rules the funded shape out more cheaply.
        if funded.usable && funded.cheapest_stop <= best {
            let klass_b = Arc::clone(funded.klass_b.as_ref().expect("usable"));
            if !klass_b.metric_at_hand() && self.funded_floor(rest, goal, r, funded) > best {
                return self.walked_direct(rest, from, goal, direct, via_hierarchy);
            }
            let g_b = self.goal_labels(rest, goal, &klass_b);
            if self.banked_direct_floor(rest, from, funded, &g_b) > best {
                return self.walked_direct(rest, from, goal, direct, via_hierarchy);
            }
            let via_bank = self.price_funded(funded, &g_b);
            if via_bank.deci() >= 0 && via_bank.beats(&direct) {
                return via_bank;
            }
        }
        self.walked_direct(rest, from, goal, direct, via_hierarchy)
    }

    /// `direct`'s time as walked when it is the local window's walk: the plain walk's. A route the hierarchy chose
    /// keeps its own time.
    fn walked_direct(&self, rest: &mut Rest, from: Point, goal: Point, direct: Price, via_hierarchy: bool) -> Price {
        if direct.deci() < 0 || via_hierarchy {
            return direct;
        }
        let walked = self.plain_local_time(rest, from, goal);
        if walked == i64::MAX { direct } else { Price { weight: direct.weight, time: walked } }
    }

    /// Each node's walk to `goal`, filling `out_times`; none for a fully blocked goal, which no walk ends on.
    fn goal_seeds(&self, goal: Point, gc: i32, danger: &DangerField, out_times: &mut [i32]) -> Option<Vec<i32>> {
        if self.map.fully_blocked(goal.x, goal.y) {
            None
        } else {
            Some(self.legs.costs_at(gc, goal.x, goal.y, false, Some(danger), Some(out_times)))
        }
    }

    /// The one tile `dest` is seeded from where nothing finer applies: an area's centre when standable, else its
    /// standable tile nearest the centre; an `AnyOf`'s first option's; else none.
    fn primary_tile(&self, dest: &Dest) -> Option<Point> {
        match dest {
            Dest::Area(a) => self.primary_tile_of(a),
            Dest::AnyOf(any) if !any.options().is_empty() => self.primary_tile_of(&any.options()[0]),
            _ => None,
        }
    }

    fn primary_tile_of(&self, a: &Area) -> Option<Point> {
        let cx = (a.min_x() + a.max_x()) / 2;
        let cy = (a.min_y() + a.max_y()) / 2;
        if !self.map.fully_blocked(cx, cy) {
            return Some(Point::of(cx, cy));
        }
        let mut best = None;
        let mut best_d = i32::MAX;
        for y in a.min_y()..=a.max_y() {
            for x in a.min_x()..=a.max_x() {
                if self.map.in_bounds(x, y) && !self.map.fully_blocked(x, y) {
                    let d = (x - cx).abs().max((y - cy).abs());
                    if d < best_d {
                        best_d = d;
                        best = Some(Point::of(x, y));
                    }
                }
            }
        }
        best
    }

    /// The tile of `a` cheapest to reach from `from` under `k`: `from` itself when inside, else the lightest of its
    /// entry tiles, by the local window's walk where it reaches and the hierarchy met against the area's labels, else
    /// the primary tile. One tile for plans, estimates and walks alike.
    fn entry_tile(
        &self,
        rest: &mut Rest,
        from: Point,
        a: &Area,
        k: &Arc<Klass>,
        danger: &Arc<DangerField>,
        from_side: &mut PlainSearch,
    ) -> Option<Point> {
        if a.contains(from.x, from.y) {
            return Some(from);
        }
        let tiles = self.entry_tiles(a);
        if tiles.is_empty() {
            return self.primary_tile_of(a);
        }
        if tiles.len() == 1 {
            return Some(tile_of(tiles[0]));
        }
        let mut best_w = i64::MAX;
        let mut best_t = i64::MAX;
        let mut best = -1;
        let mut far = None;
        let mut reach = -1;
        for &t in &tiles {
            let p = tile_of(t);
            if LocalField::radius_for(from, p) >= 0 {
                let d = Point::chebyshev(from.x, from.y, p.x, p.y);
                if d > reach {
                    reach = d;
                    far = Some(p);
                }
            }
        }
        let local = far.and_then(|far| self.local_field(rest, from, far, danger));
        if let Some(local) = local {
            for &t in &tiles {
                let p = tile_of(t);
                if LocalField::radius_for(from, p) < 0 {
                    continue;
                }
                let w = local.weight(p.x, p.y);
                if w != i32::MAX {
                    let time = local.time(p.x, p.y) as i64;
                    if (w as i64) < best_w || (w as i64 == best_w && time < best_t) {
                        best_w = w as i64;
                        best_t = time;
                        best = t;
                    }
                }
            }
        }
        let via = self.hierarchy_entry(rest, from, a, k, from_side, best_w, best_t);
        if via >= 0 {
            Some(tile_of(via))
        } else if best >= 0 {
            Some(tile_of(best))
        } else {
            self.primary_tile_of(a)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hierarchy_entry(
        &self,
        rest: &mut Rest,
        from: Point,
        a: &Area,
        k: &Arc<Klass>,
        from_side: &mut PlainSearch,
        best_w: i64,
        best_t: i64,
    ) -> i32 {
        match self.hierarchy_best(rest, from, a, k, from_side) {
            Some(b) if b[0] < best_w || (b[0] == best_w && b[1] < best_t) => b[2] as i32,
            _ => -1,
        }
    }

    /// The hierarchy's lightest way into `a` as `[weight, time, tile]`; none when it reaches none.
    fn hierarchy_best(
        &self,
        rest: &mut Rest,
        from: Point,
        a: &Area,
        k: &Arc<Klass>,
        from_side: &mut PlainSearch,
    ) -> Option<[i64; 3]> {
        let g = self.area_labels(rest, a, k);
        if g.ranks.is_empty() {
            return None;
        }
        self.run_from_tile(&mut from_side.forward, from, k);
        let at = self.meet_index(&from_side.forward, &g);
        if at < 0 {
            return None;
        }
        let p = from_side.forward.dist(g.ranks[at as usize]) + g.costs[at as usize];
        Some([packed_cost::weight_of(p) as i64, p & 0xFFFF_FFFF, self.owner_at(&g, at as usize) as i64])
    }

    /// The tiles a route can first stand on in `a`, as `y * WIDTH + x`: its walkable edge tiles, which a walk in
    /// crosses, and its walkable graph nodes, where a transport lands.
    fn entry_tiles(&self, a: &Area) -> Vec<i32> {
        let mut out = Vec::new();
        let mut y = a.min_y();
        while y <= a.max_y() {
            let edge_row = y == a.min_y() || y == a.max_y();
            let mut x = a.min_x();
            while x <= a.max_x() {
                if !(edge_row || x == a.min_x() || x == a.max_x()) {
                    x = a.max_x() - 1;
                    x += 1;
                    continue;
                }
                if self.map.component_id(x, y) != 0 {
                    out.push(y * WIDTH + x);
                }
                x += 1;
            }
            y += 1;
        }
        let step = CLUSTER_SIZE;
        let mut seen = HashSet::new();
        let mut y = a.min_y();
        while y < a.max_y() + step {
            let mut x = a.min_x();
            while x < a.max_x() + step {
                let gc = cluster_geometry::cluster_of(x.min(a.max_x()), y.min(a.max_y()));
                if seen.insert(gc) {
                    let first = self.graph.cluster_first_node(gc);
                    for n in first..first + self.graph.cluster_node_count(gc) {
                        let nx = self.graph.node_x(n);
                        let ny = self.graph.node_y(n);
                        let edge = nx == a.min_x() || nx == a.max_x() || ny == a.min_y() || ny == a.max_y();
                        if !edge && a.contains(nx, ny) && self.map.component_id(nx, ny) != 0 {
                            out.push(ny * WIDTH + nx);
                        }
                    }
                }
                x += step;
            }
            y += step;
        }
        out
    }

    /// `a`'s labels under `k`: one backward half seeded from every entry tile, owners the tiles.
    fn area_labels(&self, rest: &mut Rest, a: &Area, k: &Klass) -> GoalLabels {
        let tiles = self.entry_tiles(a);
        let half = &mut rest.search.backward;
        half.reset();
        let owner = &mut rest.owner;
        let mut seeded = false;
        // In first-seen cluster order, as Java's linked map keeps them.
        let mut by_cluster: Vec<(i32, Vec<i32>)> = Vec::new();
        for &t in &tiles {
            let gc = cluster_geometry::cluster_of(t % WIDTH, t / WIDTH);
            match by_cluster.iter_mut().find(|(c, _)| *c == gc) {
                Some((_, ts)) => ts.push(t),
                None => by_cluster.push((gc, vec![t])),
            }
        }
        for (gc, ts) in &by_cluster {
            let gc = *gc;
            let nodes = self.graph.cluster_node_count(gc) as usize;
            let mut cost = vec![INF; nodes];
            let mut from = vec![0; nodes];
            let mut times = vec![0; nodes];
            for &t in ts {
                let Some(seeds) = self.goal_seeds(tile_of(t), gc, &k.danger, &mut times) else {
                    continue;
                };
                for m in 0..seeds.len() {
                    if seeds[m] != i32::MAX {
                        let p = packed_cost::pack(seeds[m], times[m]);
                        if p < cost[m] {
                            cost[m] = p;
                            from[m] = t;
                        }
                    }
                }
            }
            let first = self.graph.cluster_first_node(gc);
            for m in 0..nodes {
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

    fn meet_index(&self, forward: &Half, g: &GoalLabels) -> i32 {
        let mut best = INF;
        let mut at = -1;
        for (i, &r) in g.ranks.iter().enumerate() {
            if forward.reached(r) {
                let via = forward.dist(r) + g.costs[i];
                if via < best {
                    best = via;
                    at = i as i32;
                }
            }
        }
        at
    }

    /// The candidate `g`'s entry `i` descends from: down its preds to the seed, whose owner was kept.
    fn owner_at(&self, g: &GoalLabels, mut i: usize) -> i32 {
        while g.preds[i] >= 0 {
            i = g.ranks.binary_search(&self.routing.tail(g.preds[i])).expect("a labelled rank");
        }
        g.owners.as_ref().expect("an area's labels name owners")[i]
    }

    fn span_of(&self, node: i32) -> Rect {
        let w = WIDTH;
        let lo = self.graph.node_span_lo(node);
        let hi = self.graph.node_span_hi(node);
        Rect {
            min_x: (lo % w).min(hi % w),
            min_y: (lo / w).min(hi / w),
            max_x: (lo % w).max(hi % w),
            max_y: (lo / w).max(hi / w),
        }
    }
}

/// Refuses a gate on a fact the planner cannot model: what is banked, or the account's groups.
/// `Engine.exposureOf`'s exposure: the danger map's exposed tiles for one gate.
struct EngineExposure {
    map: Arc<DangerMap>,
    gate: i32,
}

impl Exposure for EngineExposure {
    fn at(&self, x: i32, y: i32) -> bool {
        let c = cluster_geometry::cluster_of(x, y);
        if c < 0 || c >= self.map.cluster_count() || !self.map.exposes_in(c, self.gate) {
            return false;
        }
        let idx = (y - cluster_geometry::min_y(c)) * CLUSTER_SIZE + (x - cluster_geometry::min_x(c));
        self.map.exposes_at(c, idx, self.gate)
    }

    fn any_in(&self, b: Rect) -> bool {
        // Cluster by cluster: a floor's last row of clusters is short of the others.
        let mut y = b.min_y;
        while y <= b.max_y {
            let row = cluster_geometry::cluster_of(b.min_x, y);
            let mut x = b.min_x;
            while x <= b.max_x {
                let c = cluster_geometry::cluster_of(x, y);
                if c < self.map.cluster_count() && self.map.exposes_in(c, self.gate) {
                    return true;
                }
                let next = cluster_geometry::max_x(c);
                if next <= x {
                    break;
                }
                x = next;
            }
            let next = cluster_geometry::max_y(row).min((y.div_euclid(FLOOR_HEIGHT) + 1) * FLOOR_HEIGHT);
            if next <= y {
                break;
            }
            y = next;
        }
        false
    }
}

fn require_routable(t: &dyn crate::transport::Transport) -> Result<(), String> {
    for f in t.prereq().facts() {
        if f.kind == Kind::OWNED_AT_LEAST || f.kind == Kind::IN_GROUP {
            return Err(format!("{} gates on {:?}, which a route cannot model", t.name(), f.kind));
        }
    }
    Ok(())
}

fn tile_of(tile: i32) -> Point {
    Point::of(tile % WIDTH, tile / WIDTH)
}

pub fn shared_field_slot(from: Point) -> usize {
    let h = from.x.wrapping_mul(0x9E3779B1u32 as i32).wrapping_add(from.y.wrapping_mul(0x85EBCA77u32 as i32));
    ((h ^ ((h as u32) >> 15) as i32) & (SHARED_FIELDS as i32 - 1)) as usize
}
