//! `Engine.plan` and what it is built from (`Engine.java:3417`–`3500`, `3679`–`5740`): the route shapes a plan
//! ranks (direct, via a bank, funded), their fare and gate repairs, the stops they plan, and the route the winner
//! becomes; with `routeViolation`, the routing and danger classes, and `assemble` for another planner's waypoints.
//!
//! Java keeps a thread's last plans by their inputs where its caches retain (`PlanMemo`); a repeat gets the same
//! answer computed again here.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, MutableBank, NoteForm, inventory};
use fastrsc_account_data::eligibility::{AccountFacts, AccountView, Held};
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::fastutil::IntOpenHashSet;
use fastrsc_java::map::HashSet as JavaHashSet;
use fastrsc_java::priority_queue::PriorityQueue;

use super::hierarchy_search::Priced;
use super::{Engine, Klass, Resolved, Scratch};
use crate::charge::Charge;
use crate::eligibility::eligibility_inputs::{Fact, Kind};
use crate::eligibility::prereq::Prereq;
use crate::eligibility::route_context::RouteContext;
use crate::eligibility::{meals, melee_weapons};
use crate::engine::DangerClass;
use crate::engine::leg_search::{Link, Steps};
use crate::loadout_spec::{Item, LoadoutSpec, Manifest, Pack, Requirement, Settle};
use crate::nav_policy::NavPolicy;
use crate::packs;
use crate::route::{PlanRequest, PlanResult, Route, Step};

/// What a charged account's danger bases are multiplied by into weight.
const DANGER_SCALE: i32 = 100;

/// Closure sets the funded search prices per plan, the first included: a guard against a chain of blamed hops
/// turning one plan into many searches. A trip that exhausts it is no route, and says so.
const FUNDED_RESEARCH_BUDGET: i32 = 16;

/// Counts by item id in insertion order, as Java's `LinkedHashMap<Integer, Long>`.
type Counts = Vec<(i32, i64)>;

fn count_of(m: &[(i32, i64)], id: i32) -> Option<i64> {
    m.iter().find(|e| e.0 == id).map(|e| e.1)
}

/// `Map.merge`: `n` for a new id, at the end; else `f` of the old and `n`, in place.
fn merge(m: &mut Counts, id: i32, n: i64, f: impl Fn(i64, i64) -> i64) {
    match m.iter_mut().find(|e| e.0 == id) {
        Some(e) => e.1 = f(e.1, n),
        None => m.push((id, n)),
    }
}

fn merge_sum(m: &mut Counts, id: i32, n: i64) {
    merge(m, id, n, |a, b| a + b);
}

/// `Map.put`: replaces in place, or appends.
fn put(m: &mut Counts, id: i32, n: i64) {
    merge(m, id, n, |_, b| b);
}

fn remove(m: &mut Counts, id: i32) -> Option<i64> {
    let at = m.iter().position(|e| e.0 == id)?;
    Some(m.remove(at).1)
}

fn tree(m: &[(i32, i64)]) -> BTreeMap<i32, i64> {
    m.iter().copied().collect()
}

/// A plan's chosen shape with the weight it was chosen by; the route is built only for the winner.
struct Ranked<'r> {
    chosen: Option<Chosen<'r>>,
    weight: i64,
    time: i64,
    funded_capped: bool,
}

impl<'r> Ranked<'r> {
    fn none() -> Ranked<'r> {
        Ranked { chosen: None, weight: i64::MAX, time: i64::MAX, funded_capped: false }
    }

    fn capped() -> Ranked<'r> {
        Ranked { chosen: None, weight: i64::MAX, time: i64::MAX, funded_capped: true }
    }

    fn planned(&self) -> bool {
        self.chosen.is_some()
    }

    fn beats(&self, o: &Ranked<'_>) -> bool {
        self.weight < o.weight || (self.weight == o.weight && self.time < o.time)
    }
}

struct Chosen<'r> {
    request: PlanRequest<'r>,
    candidate: Candidate,
    goal_area: Area,
}

/// One priced route shape: its chain, and for a bank shape the stops along it.
struct Candidate {
    /// The weight shapes are ranked by, danger charge included: never reported.
    cost: i32,
    time: i64,
    /// What the stop at `bank_chain_index` does; none for no stop.
    stop_manifest: Option<Manifest>,
    /// The deposit shape's second stop, as a chain index; -1 for none.
    bank_chain_index2: i32,
    stop_manifest2: Option<Manifest>,
    chain: Vec<Link>,
    /// The leg a direct shape is; none for a bank shape.
    direct: Option<Priced>,
    /// Where in `chain` the stop is; 0 when it is the start tile, -1 for none.
    bank_chain_index: i32,
    debits: Counts,
    hop_order: Vec<i32>,
    ledger: Ledger,
}

impl Candidate {
    fn new(cost: i32, time: i64, chain: Vec<Link>) -> Candidate {
        Candidate {
            cost,
            time,
            stop_manifest: None,
            bank_chain_index2: -1,
            stop_manifest2: None,
            chain,
            direct: None,
            bank_chain_index: -1,
            debits: Vec::new(),
            hop_order: Vec::new(),
            ledger: Ledger { transports: Vec::new(), fares: Vec::new() },
        }
    }

    fn beats(&self, o: Option<&Candidate>) -> bool {
        match o {
            None => true,
            Some(o) => self.cost < o.cost || (self.cost == o.cost && self.time < o.time),
        }
    }
}

/// The first chain index past a stop at `stop`; -1, for no stop, is the whole chain.
fn past_stop(stop: i32) -> i32 {
    if stop <= 0 { 0 } else { stop + 1 }
}

/// The fares a chain spends, by chain index. A stop at index `k > 0` opens once the hops through `k` have paid; a stop
/// at index 0 is the start tile, ahead of every hop, a cast from it included.
struct Ledger {
    /// Each link's transport, `Link::NONE` for none.
    transports: Vec<i32>,
    fares: Vec<Counts>,
}

impl Ledger {
    fn fare_at(&self, index: i32) -> &Counts {
        &self.fares[index as usize]
    }

    /// What the hops at chain indices `from` up to `to` spend.
    fn spent(&self, from: i32, to: i32) -> Counts {
        let mut out = Counts::new();
        let mut i = from;
        while i < to && (i as usize) < self.fares.len() {
            for &(id, n) in &self.fares[i as usize] {
                merge_sum(&mut out, id, n);
            }
            i += 1;
        }
        out
    }

    /// What is spent before a stop at `stop` opens.
    fn before(&self, stop: i32) -> Counts {
        self.spent(0, past_stop(stop))
    }

    /// What is spent after a stop at `stop`.
    fn after(&self, stop: i32) -> Counts {
        self.spent(past_stop(stop), self.fares.len() as i32)
    }

    fn total(&self) -> Counts {
        self.spent(0, self.fares.len() as i32)
    }

    /// The first hop at chain indices `from` up to `to` whose fare, with those before it, `purse` cannot pay; -1 for
    /// none.
    fn first_overdrawn(&self, from: i32, to: i32, purse: &dyn Inventory, account: &dyn AccountFacts) -> i32 {
        let mut spent: HashMap<i32, i64> = HashMap::new();
        let mut i = from;
        while i < to && (i as usize) < self.fares.len() {
            for &(id, n) in &self.fares[i as usize] {
                let sum = *spent.entry(id).and_modify(|s| *s += n).or_insert(n);
                if sum > Charge::held_of(id, purse, account.cache_values()) {
                    return self.transports[i as usize];
                }
            }
            i += 1;
        }
        -1
    }

    /// The hops that spend item `id`, in chain order.
    fn spenders(&self, id: i32) -> Vec<i32> {
        (0..self.fares.len()).filter(|&i| count_of(&self.fares[i], id).is_some()).map(|i| self.transports[i]).collect()
    }
}

/// A stretch of a chain walked: the first hop whose gate is shut and the first whose fare the pack cannot pay, -1 for
/// none; the free slots the pack walked with must have for every gate on room to open; the pack at the shut gate, none
/// for none; and the pack at its end.
struct Segment<'r> {
    shut: i32,
    overdrawn: i32,
    room: i32,
    at_shut: Option<Pack<'r>>,
    end: Pack<'r>,
}

impl Segment<'_> {
    fn open(&self) -> bool {
        self.shut < 0 && self.overdrawn < 0
    }
}

/// The hops one attempt closes to the leg in (the carried class) and to the leg on (the granted class). A hop the
/// trip must not take is closed to both; one the purse alone cannot afford, to the leg in only: the stop belongs
/// before it.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Closures {
    carried: IntOpenHashSet,
    granted: IntOpenHashSet,
}

impl Closures {
    fn plus(&self, hop: i32, both: bool) -> Closures {
        let mut c = IntOpenHashSet::of_collection(self.carried.len(), self.carried.iter());
        c.add(hop);
        let mut g = self.granted.clone();
        if both {
            g = IntOpenHashSet::of_collection(self.granted.len(), self.granted.iter());
            g.add(hop);
        }
        Closures { carried: c, granted: g }
    }
}

/// A bank, the lightest leg to it and on from it, and the weight and time of both with its stop.
#[derive(Clone)]
struct BankPair {
    bank: usize,
    to: Priced,
    on: Priced,
    weight: i64,
    time: i64,
}

/// A chosen pair's legs as walked, and their weight and time with the stop: what the shape quotes.
struct Quote {
    to: Steps,
    on: Steps,
    weight: i64,
    time: i64,
}

/// One closure set priced: the hops closed, the carried and granted classes without them, and the lightest bank pair
/// under those, whose weight is a floor under any route its repair makes. `open` is the carried class's vector as the
/// account has it, which decides which hops need a grant.
struct Attempt {
    closed: Closures,
    open: Arc<Vec<bool>>,
    carried: Arc<Klass>,
    granted: Arc<Klass>,
    pair: BankPair,
}

/// One chain's repair: the candidate it made, or the hops to close, to both legs or the leg in; neither for a dead
/// end.
struct Repair {
    candidate: Option<Candidate>,
    close_both: Vec<i32>,
    close_carried: Vec<i32>,
}

impl Repair {
    fn of(c: Candidate) -> Repair {
        Repair { candidate: Some(c), close_both: Vec::new(), close_carried: Vec::new() }
    }

    fn close_both(hops: Vec<i32>) -> Repair {
        Repair { candidate: None, close_both: hops, close_carried: Vec::new() }
    }

    fn close_carried(hop: i32) -> Repair {
        Repair { candidate: None, close_both: Vec::new(), close_carried: vec![hop] }
    }
}

/// A stop planned: its manifest, none where its settle cannot meet the mins or the walk past it fails or arrives
/// outside the loadout; the walk past it, none where the settle could not meet the mins; and the gates past it whose
/// reopening did not fit beside the mins, one of which must go.
struct StopPlan<'r> {
    manifest: Option<Manifest>,
    past: Option<Segment<'r>>,
    unfit: Vec<i32>,
}

/// What a stop's settle is held to beyond the loadout: floors, caps, and the items whose notes it banks.
struct StopTerms {
    floors: Counts,
    caps: Counts,
    notes_banked: JavaHashSet<i32>,
}

/// What a gate refuses of a pack: the most of each item it allows, counted as the item, and the items whose notes it
/// refuses too.
struct Refusal {
    most: Counts,
    notes: JavaHashSet<i32>,
}

/// What a chain's gates read off the pack: ids, and whether any melee weapon or any meal will do.
struct GateItems {
    ids: IntOpenHashSet,
    melee: bool,
    meals: bool,
}

impl GateItems {
    fn reads(&self, id: i32, defs: &ServerData) -> bool {
        self.ids.contains(id)
            || (self.melee && melee_weapons::is_melee(defs, id))
            || (self.meals && meals::IDS.contains(&id))
    }
}

/// What `account`'s plans under a policy weigh: the transports it may take, in registry order; whether the policy
/// prices a transport or a bank stop apart from its own cost; per transport, what it may take after a stop at a bank,
/// where that opens one its pack shuts, else none; and what its walks are charged for danger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingClass {
    pub can_use: Vec<bool>,
    pub priced: bool,
    pub can_use_banked: Option<Vec<bool>>,
    pub danger: DangerClass,
}

/// A place on a route another planner found over this engine's transports, for [`Engine::assemble`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waypoint {
    /// Walk onto `at`.
    Walk(Point),
    /// Take transport `transport`, its index in registry order, from `entry` to `landing`.
    Take { transport: i32, entry: Point, landing: Point },
}

/// Adds `stop` unless it moves nothing: a stop that moves nothing is no step of the trip.
fn add_stop<'r>(steps: &mut Vec<Step<'r>>, bank: Point, pack: Pack<'r>, leaving: Pack<'r>) {
    if !crate::route::bank_stop_manifest(&pack, &leaving).is_empty() {
        steps.push(Step::BankStop { bank, pack, leaving });
    }
}

fn loadout_min(loadout: &LoadoutSpec, item_id: i32) -> i64 {
    let mut min = 0;
    for r in loadout.requirements() {
        if let Requirement::Item(it) = r
            && it.item == item_id
        {
            min += it.min;
        }
    }
    min
}

/// `loadout` with the fares still owed folded in as bands, so a settle keeps them instead of shedding what no band
/// names. A fare merges into its item's band, since there is one band per id.
pub fn with_fares<'l>(loadout: &'l LoadoutSpec, debits: &[(i32, i64)]) -> Cow<'l, LoadoutSpec> {
    if debits.is_empty() {
        return Cow::Borrowed(loadout);
    }
    let mut owed = Counts::new();
    for &(id, n) in debits {
        // A charge is paid from the item that holds it, which no band counts it in.
        if Charge::of(id).is_none() {
            put(&mut owed, id, n);
        }
    }
    if owed.is_empty() {
        return Cow::Borrowed(loadout);
    }
    let mut out = Vec::with_capacity(loadout.requirements().len());
    for r in loadout.requirements() {
        // A fare is paid in the item, never in its notes.
        if let Requirement::Item(it) = r
            && !it.noted
            && let Some(fare) = remove(&mut owed, it.item)
        {
            out.push(Requirement::Item(it.with_band(
                it.min + fare,
                if it.target == i64::MAX { i64::MAX } else { it.target + fare },
                if it.max == i64::MAX { i64::MAX } else { it.max + fare },
            )));
            continue;
        }
        out.push(r.clone());
    }
    // An id no band named: the fare is its whole band.
    for (id, fare) in owed {
        out.push(Requirement::Item(Item::new(id, fare, fare, fare, false)));
    }
    Cow::Owned(LoadoutSpec::new(out, loadout.bank_when_full, loadout.anything, loadout.reserve, loadout.banks_unnamed))
}

/// `spec` holding each item of the caps in `terms` to at most that many, and each of its banked notes to none, never
/// below a min `loadout` insists on: a band of its own keeps what `held` carries up to the cap where it keeps what no
/// band names, and none of it otherwise.
fn with_caps<'l>(
    spec: &'l LoadoutSpec,
    terms: &StopTerms,
    loadout: &LoadoutSpec,
    held: &dyn Inventory,
) -> Cow<'l, LoadoutSpec> {
    if terms.caps.is_empty() && terms.notes_banked.is_empty() {
        return Cow::Borrowed(spec);
    }
    let mut out = Vec::with_capacity(spec.requirements().len() + terms.caps.len() + terms.notes_banked.len());
    let mut left = terms.caps.clone();
    let mut notes_left = JavaHashSet::from_collection(terms.notes_banked.iter().copied().collect::<Vec<_>>());
    for r in spec.requirements() {
        if let Requirement::Item(it) = r {
            let id = it.item;
            let cap = if it.noted { notes_left.remove(&id).then_some(0) } else { remove(&mut left, id) };
            if let Some(cap) = cap {
                let most = it.min.max(cap);
                out.push(Requirement::Item(it.with_band(it.min, it.target.min(most), it.max.min(most))));
                continue;
            }
        }
        out.push(r.clone());
    }
    for (id, cap) in left {
        let keep = if loadout.keeps_unnamed() { cap.min(held.count(id)) } else { 0 };
        out.push(Requirement::Item(Item::new(id, 0, keep, cap, false)));
    }
    for &id in notes_left.iter() {
        out.push(Requirement::Item(Item::noted(id, 0, 0, 0, false, true)));
    }
    Cow::Owned(LoadoutSpec::new(out, spec.bank_when_full, spec.anything, spec.reserve, spec.banks_unnamed))
}

/// Where `loadout` keeps what no band names, the bands `spec` adds for ids it does not name keep what `held` carries
/// of them, as the catch-all would: a fare or a floor sets a minimum, not a cap.
fn keeping_carried<'l>(spec: &'l LoadoutSpec, loadout: &LoadoutSpec, held: &dyn Inventory) -> Cow<'l, LoadoutSpec> {
    if !loadout.keeps_unnamed() || std::ptr::eq(spec, loadout) {
        return Cow::Borrowed(spec);
    }
    let mut out = Vec::with_capacity(spec.requirements().len());
    let mut raised = false;
    for r in spec.requirements() {
        if let Requirement::Item(it) = r
            && !it.noted
            && !loadout.named(it.item)
        {
            let carried = held.count(it.item);
            if carried > it.target {
                out.push(Requirement::Item(it.with_band(it.min, carried, it.max.max(carried))));
                raised = true;
                continue;
            }
        }
        out.push(r.clone());
    }
    if raised {
        Cow::Owned(LoadoutSpec::new(out, spec.bank_when_full, spec.anything, spec.reserve, spec.banks_unnamed))
    } else {
        Cow::Borrowed(spec)
    }
}

/// `loadout` with each item of `floors` held to at least that many of it, never its notes: a floor raises its item's
/// band, or is a band of its own.
pub fn with_floors<'l>(loadout: &'l LoadoutSpec, floors: &[(i32, i64)]) -> Cow<'l, LoadoutSpec> {
    if floors.is_empty() {
        return Cow::Borrowed(loadout);
    }
    let mut out = Vec::with_capacity(loadout.requirements().len() + floors.len());
    let mut left: Counts = floors.to_vec();
    for r in loadout.requirements() {
        if let Requirement::Item(it) = r
            && !it.noted
            && let Some(floor) = remove(&mut left, it.item)
        {
            out.push(Requirement::Item(it.with_band(it.min.max(floor), it.target.max(floor), it.max.max(floor))));
            continue;
        }
        out.push(r.clone());
    }
    for (id, floor) in left {
        out.push(Requirement::Item(Item::new(id, floor, floor, floor, false)));
    }
    Cow::Owned(LoadoutSpec::new(out, loadout.bank_when_full, loadout.anything, loadout.reserve, loadout.banks_unnamed))
}

/// `settled` with each of `fares` raised to everything owned of it, notes included, less what `settled` holds.
pub fn fare_float<'r>(
    settled: Pack<'r>,
    pack: &dyn Inventory,
    bank: &dyn Bank,
    fares: &[i32],
    sd: &'r ServerData,
) -> Pack<'r> {
    let mut raise = Counts::new();
    for &id in fares {
        let extra = pack.count_form(NoteForm::BOTH, id) + bank.count(id) - settled.count_form(NoteForm::BOTH, id);
        if extra > 0 && count_of(&raise, id).is_none() {
            raise.push((id, extra));
        }
    }
    if raise.is_empty() { settled } else { packs::adjust(settled, &raise, &[], sd) }
}

/// What a stop can draw of `id` as the item: the bank's stock, and the notes of it the pack carries, banked to come
/// back out.
fn drawable_stock(pack: &dyn Inventory, bank: &dyn Bank, id: i32) -> i64 {
    bank.count(id) + pack.count_form(NoteForm::NOTED, id)
}

/// `bank` after a stop that turned `pack` into `leaving`: what it drew out, what it banked in. What it banked comes
/// first, so a gate any item of a kind opens takes back what was carried. Java walks the packs' ids in fastutil's
/// hash order; these are in id order, which orders only the ids banked in among themselves.
fn bank_after<'r>(
    bank: &Held<'r, dyn Bank + 'r>,
    pack: &dyn Inventory,
    leaving: &dyn Inventory,
) -> Held<'r, dyn Bank + 'r> {
    let mut ids: Vec<i32> = pack.item_ids().iter().copied().collect();
    for &id in leaving.item_ids() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let mut deltas = Counts::new();
    for id in ids {
        let delta = pack.count_form(NoteForm::BOTH, id) - leaving.count_form(NoteForm::BOTH, id);
        if delta != 0 {
            deltas.push((id, delta));
        }
    }
    if deltas.is_empty() {
        return bank.clone();
    }
    let mut counts = Counts::new();
    for &(id, delta) in &deltas {
        if delta > 0 {
            put(&mut counts, id, 0);
        }
    }
    for s in bank.slots() {
        merge_sum(&mut counts, s.item, s.amount as i64);
    }
    for &(id, delta) in &deltas {
        merge_sum(&mut counts, id, delta);
    }
    let mut out = MutableBank::new();
    out.set_capacity(bank.capacity());
    let mut i = 0;
    for (id, n) in counts {
        if n > 0 {
            out.set_slot(i, BankSlot::new(i, id, n.min(i32::MAX as i64) as i32));
            i += 1;
        }
    }
    let frozen: Arc<dyn Bank> = out.snapshot();
    Held::from(frozen)
}

/// A grant stop's manifest over `pack` as the booth opens: `grants` drawn, `displaced` banked, and, where the bank
/// cannot cover a grant, that many of the item's notes banked to come back out as the item.
fn grant_stop(pack: &dyn Inventory, bank: &dyn Bank, grants: &[(i32, i64)], displaced: &[(i32, i64)]) -> Manifest {
    let mut notes = BTreeMap::new();
    for &(id, g) in grants {
        let noted = pack.count_form(NoteForm::NOTED, id);
        let from_notes = noted.min(0.max(g - bank.count(id)));
        if from_notes > 0 {
            notes.insert(id, noted - from_notes);
        }
    }
    Manifest {
        withdraw: target_map(pack, grants, true),
        deposit: target_map(pack, displaced, false),
        equip: BTreeSet::new(),
        notes,
    }
}

/// Deltas as absolute pack targets: the pack's count raised, or lowered and floored at 0.
fn target_map(pack: &dyn Inventory, deltas: &[(i32, i64)], raise: bool) -> BTreeMap<i32, i64> {
    deltas.iter().map(|&(id, n)| (id, if raise { pack.count(id) + n } else { 0.max(pack.count(id) - n) })).collect()
}

/// Appends `leg`, which starts from the bank node `chain` ends at, dropping its head where it repeats that node; a
/// head that opens with a cast from that tile, or that is another node the search seeded from it, is kept.
fn append_leg(chain: &mut Vec<Link>, leg: &[Link]) {
    let head = leg.first().expect("a leg has a link");
    let repeats = !head.hop() && head.at == chain.last().expect("a leg in has a link").at;
    chain.extend_from_slice(&leg[usize::from(repeats)..]);
}

fn hops_of(chain: &[Link]) -> Vec<i32> {
    chain.iter().filter(|l| l.hop()).map(|l| l.transport).collect()
}

/// The lightest of every bank's leg in, stop and leg on, the quicker on a tie; none when no bank has both legs. The
/// legs are index-aligned with the bank nodes.
fn best_bank_pair(to: &[Priced], on: &[Priced], stops: &[i32]) -> Option<BankPair> {
    let mut best: Option<BankPair> = None;
    for i in 0..to.len() {
        if to[i].weight() == i64::MAX || on[i].weight() == i64::MAX {
            continue;
        }
        let weight = to[i].weight() + stops[i] as i64 + on[i].weight();
        let time = to[i].time() + stops[i] as i64 + on[i].time();
        if best.as_ref().is_none_or(|b| weight < b.weight || (weight == b.weight && time < b.time)) {
            best = Some(BankPair { bank: i, to: to[i].clone(), on: on[i].clone(), weight, time });
        }
    }
    best
}

fn narrowed(can_use: &[bool], closed: &IntOpenHashSet) -> Option<Vec<bool>> {
    let mut out: Option<Vec<bool>> = None;
    for hop in closed.iter() {
        if can_use[hop as usize] {
            out.get_or_insert_with(|| can_use.to_vec())[hop as usize] = false;
        }
    }
    out
}

/// `account` carrying `pack` instead.
fn carrying<'s>(account: &'s dyn AccountFacts, pack: &'s dyn Inventory) -> AccountView<'s> {
    AccountView::new(account, Some(Held::Borrowed(pack)), None, None, None)
}

fn hits_of(request: &PlanRequest<'_>) -> i32 {
    request.account.stats().level(Skill::HITS)
}

impl<'a> Engine<'a> {
    /// Plans `request`: the lightest route shape whose pack the loadout accepts on arrival. An error, Java's
    /// `IllegalArgumentException`, for a cost override that names nothing or prices a bank stop outside its rule, or a
    /// destination that is neither an area nor a set of them.
    pub fn plan<'r>(&self, request: &PlanRequest<'r>) -> Result<PlanResult<'r>, String>
    where
        'a: 'r,
    {
        let mut sc = self.take_scratch();
        let out = self.plan_leased(&mut sc, request);
        self.give_scratch(sc);
        out
    }

    fn plan_leased<'r>(&self, sc: &mut Scratch, request: &PlanRequest<'r>) -> Result<PlanResult<'r>, String>
    where
        'a: 'r,
    {
        let ranked = self.plan_ranked(sc, request)?;
        let result = match ranked.chosen {
            None => PlanResult::NoRoute {
                limit: ranked
                    .funded_capped
                    .then(|| format!("funded re-search capped at {FUNDED_RESEARCH_BUDGET} closure sets")),
            },
            Some(c) => PlanResult::Planned(self.build_route(&c.request, &c.candidate, c.goal_area)),
        };
        // Java checks every plan under assertions, as in its tests; debug builds and tests check here.
        if cfg!(debug_assertions)
            && let PlanResult::Planned(route) = &result
            && let Some(broken) = self.route_violation_leased(sc, request, route)
        {
            panic!("planned a route that cannot be walked: {broken} \u{2014} {}", describe_route(route));
        }
        Ok(result)
    }

    fn plan_ranked<'r>(&self, sc: &mut Scratch, request: &PlanRequest<'r>) -> Result<Ranked<'r>, String>
    where
        'a: 'r,
    {
        let from = request.from;
        if !self.map.in_bounds(from.x, from.y) {
            return Ok(Ranked::none());
        }
        let account = request.account;
        let sd = self.server_data;
        // A min the pack and bank cannot fill is lowered once, here, so every shape plans the same contract.
        let request = PlanRequest {
            account,
            from,
            dest: request.dest.clone(),
            loadout: request.loadout.reachable(account.inventory(), account.bank(), sd),
            policy: request.policy.clone(),
        };
        if let Dest::AnyOf(any) = &request.dest {
            let mut best = Ranked::none();
            let mut capped = false;
            for a in any.options() {
                let r = self.plan_ranked(
                    sc,
                    &PlanRequest {
                        account,
                        from,
                        dest: Dest::Area(*a),
                        loadout: request.loadout.clone(),
                        policy: request.policy.clone(),
                    },
                )?;
                capped |= r.funded_capped;
                if r.planned() && r.beats(&best) {
                    best = r;
                }
            }
            return Ok(if best.planned() || !capped { best } else { Ranked::capped() });
        }
        let Dest::Area(goal_area) = &request.dest else {
            return Err("a plan's destination is an area or any of several".to_owned());
        };
        let goal_area = *goal_area;
        let ctx = RouteContext::new(account, &request.policy, sd);
        let mut r = self.resolve(&ctx, &request.policy)?;
        let danger = r.danger.danger_class();
        let t_costs = Arc::clone(&r.klass.t_costs);
        let terms = self.search_terms(Some(&r), Arc::clone(&r.can_use), Arc::clone(&t_costs), danger, None);
        let goal = match self.search_entry_tile(sc, from, &goal_area, &terms) {
            Some(g) if self.map.in_bounds(g.x, g.y) => g,
            _ => return Ok(Ranked::none()),
        };

        let can_use = Arc::new((*r.can_use).clone());
        let loadout = &request.loadout;
        let pack: Pack<'r> = Held::Borrowed(account.inventory());

        // Shape A, direct: legal when the arrival contract holds on the pack less the chain's fares. Fares that sum
        // past the purse or breach the loadout are repaired by closing consuming hops; a band the pack fails before
        // any spend is the funded shape's to meet.
        let mut direct = self.direct_candidate(sc, &r, &ctx, danger, &can_use, &t_costs, from, goal);
        let loadout_repairable = loadout.satisfied_by(&*pack);
        let mut fare_starved = false;
        if let Some(d) = &direct
            && self.fare_violation(d, &ctx, &*pack, loadout, loadout_repairable).is_some()
        {
            fare_starved = true;
            let first = direct.take().expect("checked above");
            direct = self.repair_fares(
                sc,
                &r,
                &ctx,
                danger,
                &can_use,
                &t_costs,
                from,
                goal,
                first,
                &*pack,
                loadout,
                loadout_repairable,
            );
        }
        let direct_ok =
            direct.as_ref().is_some_and(|d| loadout.satisfied_by(&*self.project_pack(pack.clone(), &[], &d.debits)));
        if direct.is_some() && !direct_ok {
            fare_starved = true;
        }

        // Every bank shape starts with a walk to a bank under this class and a stop, so a direct route lighter than
        // the lightest such pair beats them all, whatever the rest would cost.
        let stops_cannot_win = direct_ok && {
            let k = self.search_terms(Some(&r), Arc::clone(&can_use), Arc::clone(&t_costs), danger, None);
            let stops = self.stop_costs(&request.policy)?;
            (direct.as_ref().expect("direct_ok").cost as i64) < self.cheapest_stop(sc, from, &k, &stops)
        };
        let mut via_bank = None;
        let settle = if stops_cannot_win { None } else { Some(loadout.settle_at(pack.clone(), account.bank(), sd)) };
        if let Some(settle) = &settle
            && settle.satisfiable
            && !settle.manifest.is_empty()
        {
            // Shape B, via a bank: the leg on priced under the class of the pack the loadout's settle leaves, the stop
            // planned at the booth. It has no fare repair: a leg in the purse cannot pay, or a stop that cannot settle
            // with the fares past it, drops it for the funded shape, which can close hops.
            via_bank =
                self.bank_via_candidate(sc, &request, &r, &ctx, danger, &can_use, &t_costs, from, goal, settle)?;
            if via_bank.as_ref().is_some_and(|v| v.stop_manifest.is_none()) {
                via_bank = None;
                fare_starved = true;
            }
        }

        // Shape C, funded: a withdraw stop grants the credentials and fares the pack lacks.
        let mut funded_capped = false;
        let funded = if stops_cannot_win {
            None
        } else {
            self.funded_candidate(
                sc,
                &request,
                &mut r,
                &ctx,
                danger,
                &can_use,
                &t_costs,
                from,
                goal,
                fare_starved,
                &mut funded_capped,
            )?
        };

        let mut best_c: Option<Candidate> = if direct_ok { direct } else { None };
        if let Some(v) = via_bank
            && v.beats(best_c.as_ref())
        {
            best_c = Some(v);
        }
        if let Some(f) = funded
            && f.beats(best_c.as_ref())
        {
            best_c = Some(f);
        }
        if let Some(c) = &mut best_c
            && let Some(d) = &c.direct
        {
            c.time = self.search_reported_time(sc, d, c.time);
        }
        if let Some(c) = best_c {
            assert!(
                c.time != i64::MAX && c.time < i32::MAX as i64,
                "a route shape priced a weight with no duration: {}",
                c.cost
            );
            let (weight, time) = (c.cost as i64, c.time);
            return Ok(Ranked {
                chosen: Some(Chosen { request, candidate: c, goal_area }),
                weight,
                time,
                funded_capped: false,
            });
        }
        Ok(if funded_capped { Ranked::capped() } else { Ranked::none() })
    }

    /// The lightest walk from `from` to a bank under `k` plus that bank's stop; `i64::MAX` when none.
    fn cheapest_stop(&self, sc: &mut Scratch, from: Point, k: &Arc<Klass>, stops: &[i32]) -> i64 {
        let mut best = i64::MAX;
        for (i, leg) in self.search_from_tile(sc, from, k).iter().enumerate() {
            if leg.weight() != i64::MAX {
                best = best.min(leg.weight() + stops[i] as i64);
            }
        }
        best
    }

    /// `c`'s chain read off once it is whole: its hops, its ledger, and the fares of them all.
    fn seal(&self, c: &mut Candidate, account: &dyn AccountFacts, policy: &NavPolicy) {
        c.hop_order = hops_of(&c.chain);
        c.ledger = Ledger {
            transports: c.chain.iter().map(|l| l.transport).collect(),
            fares: c
                .chain
                .iter()
                .map(|l| if l.hop() { self.fare_of(l.transport, account, policy) } else { Counts::new() })
                .collect(),
        };
        c.debits = c.ledger.total();
    }

    /// The hops of `c` at chain indices `from` up to `to` walked with `leaving` as [`Engine::build_route`] walks them:
    /// each puts on what its gate reads, is tested unless the policy lifts it or bypasses every gate, then pays its
    /// fare.
    fn walk_segment<'r>(
        &self,
        c: &Candidate,
        from: i32,
        to: i32,
        leaving: Pack<'r>,
        request: &PlanRequest<'r>,
    ) -> Segment<'r>
    where
        'a: 'r,
    {
        let sd = self.server_data;
        let account = request.account;
        let gated = !request.policy.assume_all_eligible;
        let mut pack = leaving.clone();
        let mut shut = -1;
        let mut at_shut = None;
        let mut overdrawn = -1;
        let mut room = 0;
        let mut i = from;
        while i < to && (i as usize) < c.chain.len() {
            let tag = c.chain[i as usize].transport;
            if tag < 0 {
                i += 1;
                continue;
            }
            let wears: BTreeSet<i32> = self.transports[tag as usize].worn_gate_for(&*pack, sd).into_iter().collect();
            pack = packs::wear(pack, &wears, sd);
            if gated && !self.lifted(&request.policy, tag) {
                let gate = &self.unique_prereqs[self.prereq_of[tag as usize]];
                if shut < 0 {
                    let view = carrying(account, &*pack);
                    if !gate.test(&RouteContext::new(&view, &request.policy, sd)) {
                        shut = tag;
                        at_shut = Some(pack.clone());
                    }
                }
                if !self.room_facts.is_empty() {
                    let freed = leaving.used_slots() - pack.used_slots();
                    for f in gate.facts() {
                        if f.kind == Kind::ROOM_FOR {
                            room = (room as i64)
                                .max(pack.new_slots_for(sd, f.item_id, f.threshold as i64) - freed as i64)
                                as i32;
                        }
                    }
                }
            }
            let fare = c.ledger.fare_at(i);
            for &(id, n) in fare {
                let spent_before =
                    if Charge::of(id).is_some() { count_of(&c.ledger.spent(0, i), id).unwrap_or(0) } else { 0 };
                let have = Charge::held_of(id, &*pack, account.cache_values()) - spent_before;
                if overdrawn < 0 && have < n {
                    overdrawn = tag;
                }
            }
            pack = packs::consume(pack, fare, sd);
            i += 1;
        }
        Segment { shut, overdrawn, room, at_shut, end: pack }
    }

    /// [`Engine::walk_segment`] from past a stop at `stop` to the arrival.
    fn walk_past<'r>(&self, c: &Candidate, stop: i32, leaving: Pack<'r>, request: &PlanRequest<'r>) -> Segment<'r>
    where
        'a: 'r,
    {
        self.walk_segment(c, past_stop(stop), c.chain.len() as i32, leaving, request)
    }

    /// The consuming hops of `c` one of which must go, or none when its fares are fine: those that spend an item the
    /// pack cannot cover the chain's total of, else, where the pack met the loadout before any spend, every consuming
    /// hop if the spend breaches it. Fares only add, so every chain that does not fail leaves one of them out, which
    /// makes [`Engine::repair_fares`] exact.
    fn fare_violation(
        &self,
        c: &Candidate,
        facts: &RouteContext<'_>,
        pack: &dyn Inventory,
        loadout: &LoadoutSpec,
        loadout_repairable: bool,
    ) -> Option<IntOpenHashSet> {
        let mut overdrawn = IntOpenHashSet::new();
        for &(id, n) in &c.debits {
            if n > Charge::held_of(id, pack, facts.account.cache_values()) {
                overdrawn.add(id);
            }
        }
        let mut hops = IntOpenHashSet::new();
        for &t in &c.hop_order {
            for d in self.transports[t as usize].consumes(facts.account) {
                if overdrawn.is_empty() || overdrawn.contains(d.id) {
                    hops.add(t);
                }
            }
        }
        if !overdrawn.is_empty() {
            return Some(hops);
        }
        let breaches = loadout_repairable && !c.debits.is_empty() && {
            let held: Pack<'_> = Held::Borrowed(pack);
            !loadout.satisfied_by(&*self.project_pack(held, &[], &c.debits))
        };
        if breaches { Some(hops) } else { None }
    }

    /// The lightest direct chain whose fares the pack pays and the loadout survives, or none. Best-first over sets of
    /// closed consuming hops: a failing chain is replaced by one child per hop [`Engine::fare_violation`] names, closed
    /// on top of the parent's. A child's chain is the lightest under its closures, so the first chain popped that does
    /// not fail is the lightest of all.
    #[allow(clippy::too_many_arguments)]
    fn repair_fares(
        &self,
        sc: &mut Scratch,
        r: &Resolved,
        facts: &RouteContext<'_>,
        danger: DangerClass,
        can_use: &Arc<Vec<bool>>,
        t_costs: &Arc<Vec<i32>>,
        from: Point,
        goal: Point,
        first: Candidate,
        pack: &dyn Inventory,
        loadout: &LoadoutSpec,
        loadout_repairable: bool,
    ) -> Option<Candidate> {
        let mut open =
            PriorityQueue::new(
                |x: &(Candidate, Vec<i32>), y: &(Candidate, Vec<i32>)| {
                    if x.0.cost != y.0.cost { x.0.cost.cmp(&y.0.cost) } else { x.0.time.cmp(&y.0.time) }
                },
            );
        let mut seen: std::collections::HashSet<Vec<i32>> = std::collections::HashSet::new();
        open.add((first, Vec::new()));
        seen.insert(Vec::new());
        while let Some((c, closed_before)) = open.poll() {
            let Some(culprits) = self.fare_violation(&c, facts, pack, loadout, loadout_repairable) else {
                return Some(c);
            };
            for hop in culprits.iter() {
                let mut closed = closed_before.clone();
                closed.push(hop);
                closed.sort_unstable();
                if !seen.insert(closed.clone()) {
                    continue;
                }
                let mut alt = (**can_use).clone();
                for &t in &closed {
                    alt[t as usize] = false;
                }
                if let Some(child) = self.direct_candidate(sc, r, facts, danger, &Arc::new(alt), t_costs, from, goal) {
                    open.add((child, closed));
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn direct_candidate(
        &self,
        sc: &mut Scratch,
        r: &Resolved,
        facts: &RouteContext<'_>,
        danger: DangerClass,
        can_use: &Arc<Vec<bool>>,
        t_costs: &Arc<Vec<i32>>,
        from: Point,
        goal: Point,
    ) -> Option<Candidate> {
        let k = self.search_terms(Some(r), Arc::clone(can_use), Arc::clone(t_costs), danger, None);
        let leg = self.search_direct(sc, from, goal, &k)?;
        let steps = self.search_steps(sc, &leg);
        let mut c = Candidate::new(steps.weight as i32, steps.time, steps.links);
        c.direct = Some(leg);
        self.seal(&mut c, facts.account, facts.policy);
        Some(c)
    }

    /// Shape C, searched to completion: the trip priced under the banked class through the best bank, then repaired
    /// ([`Engine::repair_funded`]). A repair that fails names the hops to blame, and the trip is priced again with
    /// each closed, lightest floor first ([`Attempt`]). An attempt's floor is its unrepaired weight, closing hops only
    /// raises it and a one-stop repair keeps it, so the first repair to succeed is the lightest unless it needed a
    /// second stop; at most [`FUNDED_RESEARCH_BUDGET`] attempts are priced.
    #[allow(clippy::too_many_arguments)]
    fn funded_candidate<'r>(
        &self,
        sc: &mut Scratch,
        request: &PlanRequest<'r>,
        r: &mut Resolved,
        ctx: &RouteContext<'_>,
        danger: DangerClass,
        can_use: &Arc<Vec<bool>>,
        t_costs: &Arc<Vec<i32>>,
        from: Point,
        goal: Point,
        fare_starved: bool,
        capped: &mut bool,
    ) -> Result<Option<Candidate>, String>
    where
        'a: 'r,
    {
        if self.bank_nodes.is_empty() {
            return Ok(None);
        }
        self.ensure_banked(ctx, r, &request.policy)?;
        // The bank opens nothing and the direct fares were affordable: nothing to fund.
        if !r.relaxed && !fare_starved {
            return Ok(None);
        }
        let carried = self.search_terms(Some(&*r), Arc::clone(can_use), Arc::clone(t_costs), danger, None);
        let klass_b = if r.relaxed {
            let b = Arc::clone(r.klass_b.as_ref().expect("a banked class where banking relaxes"));
            self.search_terms(Some(&*r), Arc::clone(&b.can_use), Arc::clone(&b.t_costs), danger, None)
        } else {
            let mut can_use_b = (**r.can_use_banked.as_ref().expect("settled by ensure_banked")).clone();
            let costs = self.costs_for(&request.policy, &mut can_use_b)?;
            self.funded_terms(r, Arc::new(can_use_b), costs, danger, &carried)
        };
        let to_bank0 = self.search_from_tile(sc, from, &carried);
        let stops = self.stop_costs(&request.policy)?;

        let mut open = PriorityQueue::new(|a: &Attempt, b: &Attempt| {
            a.pair.weight.cmp(&b.pair.weight).then(a.pair.time.cmp(&b.pair.time))
        });
        let mut seen: std::collections::HashSet<Closures> = std::collections::HashSet::new();
        let nothing = Closures { carried: IntOpenHashSet::new(), granted: IntOpenHashSet::new() };
        seen.insert(nothing.clone());
        if let Some(first) =
            self.attempt(sc, r, nothing, can_use, t_costs, &carried, &klass_b, danger, from, goal, &to_bank0, &stops)
        {
            open.add(first);
        }
        let mut priced = 1;
        while let Some(a) = open.poll() {
            let rep = self.repair_funded(sc, request, r, ctx, danger, &a, from, goal)?;
            if let Some(c) = rep.candidate {
                return Ok(Some(c));
            }
            let both_n = rep.close_both.len();
            for i in 0..both_n + rep.close_carried.len() {
                let both = i < both_n;
                let hop = if both { rep.close_both[i] } else { rep.close_carried[i - both_n] };
                let closed = a.closed.plus(hop, both);
                if !seen.insert(closed.clone()) {
                    continue;
                }
                if priced == FUNDED_RESEARCH_BUDGET {
                    *capped = true;
                    continue;
                }
                priced += 1;
                if let Some(next) = self
                    .attempt(sc, r, closed, can_use, t_costs, &carried, &klass_b, danger, from, goal, &to_bank0, &stops)
                {
                    open.add(next);
                }
            }
        }
        Ok(None)
    }

    /// The terms a plan's funded shape draws its gates' items under where a bank stop opens nothing the pack shuts,
    /// kept on `r` when first made.
    fn funded_terms(
        &self,
        r: &mut Resolved,
        can_use_b: Arc<Vec<bool>>,
        t_costs_b: Arc<Vec<i32>>,
        danger: DangerClass,
        carried: &Arc<Klass>,
    ) -> Arc<Klass> {
        if let Some(b) = &r.funded_terms
            && b.danger.danger_class() == danger
            && *b.can_use == *can_use_b
            && *b.t_costs == *t_costs_b
        {
            return Arc::clone(b);
        }
        let k = self.search_terms(Some(&*r), can_use_b, t_costs_b, danger, Some(carried));
        if r.funded_terms.is_none() {
            r.funded_terms = Some(Arc::clone(&k));
        }
        k
    }

    #[allow(clippy::too_many_arguments)]
    fn attempt(
        &self,
        sc: &mut Scratch,
        r: &Resolved,
        closed: Closures,
        can_use0: &Arc<Vec<bool>>,
        t_costs: &Arc<Vec<i32>>,
        carried0: &Arc<Klass>,
        granted0: &Arc<Klass>,
        danger: DangerClass,
        from: Point,
        goal: Point,
        to_bank0: &[Priced],
        stops: &[i32],
    ) -> Option<Attempt> {
        let mut carried = Arc::clone(carried0);
        let mut to_bank = Cow::Borrowed(to_bank0);
        if let Some(n) = narrowed(can_use0, &closed.carried) {
            carried = self.search_terms(Some(r), Arc::new(n), Arc::clone(t_costs), danger, Some(carried0));
            to_bank = Cow::Owned(self.search_from_tile(sc, from, &carried));
        }
        let mut granted = Arc::clone(granted0);
        if let Some(n) = narrowed(&granted0.can_use, &closed.granted) {
            granted = self.search_terms(Some(r), Arc::new(n), Arc::clone(&granted0.t_costs), danger, Some(granted0));
        }
        let pair = best_bank_pair(&to_bank, &self.search_to_goal(sc, goal, &granted), stops)?;
        Some(Attempt { closed, open: Arc::clone(can_use0), carried, granted, pair })
    }

    /// Attempt `a`'s chain repaired: each hop the carried class refuses gets its gate itemized against the bank, the
    /// chain's fares must be fundable, and the stop settles the arrival loadout keeping what the gates past it read
    /// ([`Engine::plan_stop`]), else a second, deposit stop sheds it past the gated section. Where it fails, it names
    /// what to close.
    #[allow(clippy::too_many_arguments)]
    fn repair_funded<'r>(
        &self,
        sc: &mut Scratch,
        request: &PlanRequest<'r>,
        r: &Resolved,
        facts: &RouteContext<'_>,
        danger: DangerClass,
        a: &Attempt,
        from: Point,
        goal: Point,
    ) -> Result<Repair, String>
    where
        'a: 'r,
    {
        let stops = self.stop_costs(&request.policy)?;
        let q = self.quote(sc, &a.pair, &stops);
        let mut c = self.assemble_quote(q, request);
        let account = request.account;
        let pack: Pack<'r> = Held::Borrowed(account.inventory());
        let bank: Held<'r, dyn Bank + 'r> = Held::Borrowed(account.bank());

        // The leg in pays from the purse alone: the hop it runs out at goes to the leg in, so the stop moves ahead of
        // it.
        let overdrawn = c.ledger.first_overdrawn(0, past_stop(c.bank_chain_index), &*pack, account);
        if overdrawn >= 0 {
            return Ok(Repair::close_carried(overdrawn));
        }

        let mut grants = Counts::new();
        for &t in &c.hop_order {
            if a.open[t as usize] {
                continue;
            }
            if !self.grant_for(t, facts, &pack, &*bank, &mut grants) {
                return Ok(Repair::close_both(vec![t]));
            }
        }
        for &(id, n) in &c.debits {
            if Charge::of(id).is_some() {
                // A stop draws no charge: the leg in pays from the pack, the walk past the stop from what it leaves.
                continue;
            }
            // The fare and the loadout's own floor for the item, from what the bank has left after the gates'.
            let granted = count_of(&grants, id).unwrap_or(0);
            let shortfall = n + loadout_min(&request.loadout, id) - pack.count(id) - granted;
            if shortfall > 0 && drawable_stock(&*pack, &*bank, id) - granted < shortfall {
                return Ok(Repair::close_both(c.ledger.spenders(id)));
            }
        }
        let floors: Counts = grants.iter().map(|&(id, n)| (id, pack.count(id) + n)).collect();
        let at_stop = self.project_pack(pack.clone(), &[], &c.ledger.before(c.bank_chain_index));
        let stop = self.plan_stop(request, &c, c.bank_chain_index, at_stop.clone(), &*bank, &floors);
        c.stop_manifest = stop.manifest;
        if c.stop_manifest.is_some() {
            return Ok(Repair::of(c));
        }
        if let Some(two_stops) =
            self.deposit_shape(sc, request, r, facts, danger, a, &pack, &bank, from, goal, &c.debits)?
        {
            return Ok(Repair::of(two_stops));
        }
        if !stop.unfit.is_empty() {
            return Ok(Repair::close_both(stop.unfit));
        }
        let Some(past) = stop.past else {
            // The mins and the room the gates past ask do not fit the pack together.
            return Ok(Repair::close_both(self.room_short_past(&c, c.bank_chain_index, &*at_stop)));
        };
        if past.shut >= 0 {
            return Ok(Repair::close_both(vec![past.shut]));
        }
        if past.overdrawn >= 0 {
            return Ok(Repair::close_both(vec![past.overdrawn]));
        }
        let granted: Vec<i32> = grants.iter().map(|e| e.0).collect();
        Ok(Repair::close_both(self.offending_hops(&request.loadout, &c, &granted, &*past.end, hits_of(request))))
    }

    /// The stop at chain index `k` of `c`: the arrival loadout settled over `at_stop`, the pack as the booth opens,
    /// with the fares past it folded in, each item of `floors` held to at least its count, and the room the gates
    /// past it ask kept free. For a gate past it that is shut, the stop also banks what the gate refuses and draws what
    /// opens it, and is settled again.
    fn plan_stop<'r>(
        &self,
        request: &PlanRequest<'r>,
        c: &Candidate,
        k: i32,
        at_stop: Pack<'r>,
        bank: &dyn Bank,
        floors: &[(i32, i64)],
    ) -> StopPlan<'r>
    where
        'a: 'r,
    {
        let mut terms = StopTerms { floors: floors.to_vec(), caps: Counts::new(), notes_banked: JavaHashSet::new() };
        let mut reopened: Vec<i32> = Vec::new();
        let after = c.ledger.after(k);
        loop {
            let fared = with_fares(&request.loadout, &after);
            let floored = with_floors(&fared, &terms.floors);
            let kept = keeping_carried(&floored, &request.loadout, &*at_stop);
            let spec = with_caps(&kept, &terms, &request.loadout, &*at_stop);
            let settle = self.settle_keeping_room(&spec, at_stop.clone(), bank, c, k, request);
            if !settle.satisfiable {
                return StopPlan { manifest: None, past: None, unfit: reopened };
            }
            let leaving = settle.projected.clone();
            let past = self.walk_past(c, k, leaving.clone(), request);
            if past.shut >= 0
                && !reopened.contains(&past.shut)
                && self.reopen(
                    past.shut,
                    request,
                    &*at_stop,
                    bank,
                    &leaving,
                    past.at_shut.as_ref().expect("a shut gate's pack"),
                    &mut terms,
                )
            {
                reopened.push(past.shut);
                continue;
            }
            let arrives = past.open() && request.loadout.satisfied_by(&*past.end);
            return StopPlan { manifest: arrives.then_some(settle.manifest), past: Some(past), unfit: Vec::new() };
        }
    }

    /// What the stop that left `leaving` must also do for gate `tag`, met with `at_gate`, to open, added to `terms`:
    /// bank what the gate refuses, and draw what it lacks (one arm of an OR gate will do). False when the gate refuses
    /// nothing and no grant opens it.
    #[allow(clippy::too_many_arguments)]
    fn reopen<'r>(
        &self,
        tag: i32,
        request: &PlanRequest<'r>,
        at_stop: &dyn Inventory,
        bank: &dyn Bank,
        leaving: &Pack<'r>,
        at_gate: &Pack<'r>,
        terms: &mut StopTerms,
    ) -> bool
    where
        'a: 'r,
    {
        let refused = self.refused_by(tag, &**at_gate);
        let mut back = Counts::new();
        let view = carrying(request.account, &**at_gate);
        let facts = RouteContext::new(&view, &request.policy, self.server_data);
        let bank_now: Held<'_, dyn Bank + '_> = Held::Borrowed(bank);
        let after = bank_after(&bank_now, at_stop, &**leaving);
        let draws = self.grant_for(tag, &facts, at_gate, &*after, &mut back) && !back.is_empty();
        // The gate's counts, moved back to the stop over what the hops between spend.
        for &(id, most) in &refused.most {
            merge(&mut terms.caps, id, 0.max(leaving.count(id) - (at_gate.count(id) - most)), i64::min);
        }
        terms.notes_banked.add_all(refused.notes.iter().copied());
        if draws {
            for &(id, n) in &back {
                merge(&mut terms.floors, id, leaving.count(id) + n, i64::max);
            }
        }
        draws || !refused.most.is_empty()
    }

    fn refused_by(&self, tag: i32, pack: &dyn Inventory) -> Refusal {
        let mut most = Counts::new();
        let mut notes = JavaHashSet::new();
        for f in self.unique_prereqs[self.prereq_of[tag as usize]].facts() {
            let refused = f.refused(pack, self.server_data);
            for &(id, n) in &refused {
                merge(&mut most, id, n, i64::min);
            }
            if f.refuses_notes() {
                for &(id, _) in &refused {
                    if pack.count_form(NoteForm::NOTED, id) > 0 {
                        notes.add(id);
                    }
                }
            }
        }
        Refusal { most, notes }
    }

    /// `pack` with what `refused` names banked; and whether that is another pack.
    fn without_refused<'r>(&self, pack: &Pack<'r>, refused: &Refusal) -> (Pack<'r>, bool)
    where
        'a: 'r,
    {
        let mut banked = Counts::new();
        for &(id, most) in &refused.most {
            if pack.count(id) > most {
                banked.push((id, pack.count(id) - most));
            }
        }
        let changed = !banked.is_empty();
        let out = if changed { self.project_pack(pack.clone(), &[], &banked) } else { pack.clone() };
        if refused.notes.is_empty() {
            return (out, changed);
        }
        let kept: Vec<InventorySlot> =
            out.slots().iter().filter(|s| !s.noted || !refused.notes.contains(&s.item)).copied().collect();
        (Held::from(inventory::of_worn_off_pack(&kept, out.worn_off_pack())), true)
    }

    /// The hops of `c` whose gates read something the arrival holds and the loadout refuses: a chain that does not
    /// read the item has no reason to carry it.
    fn offending_hops(
        &self,
        loadout: &LoadoutSpec,
        c: &Candidate,
        granted: &[i32],
        arrival: &dyn Inventory,
        hits: i32,
    ) -> Vec<i32> {
        let mut offending = IntOpenHashSet::new();
        let read = self.gate_items(c, 0, c.chain.len() as i32, hits);
        for s in arrival.slots() {
            let id = s.item;
            if (granted.contains(&id) || read.reads(id, self.server_data))
                && !loadout.tolerates(id, arrival.count(id), self.server_data)
            {
                offending.add(id);
            }
        }
        let mut culprits = Vec::new();
        if offending.is_empty() {
            return culprits;
        }
        for &t in &c.hop_order {
            if !culprits.contains(&t) && self.gate_reads_any(t, &offending, hits) {
                culprits.push(t);
            }
        }
        culprits
    }

    /// Whether transport `t`'s gate reads any of `ids`: by id, as a melee weapon, or as a meal where its Hits gate is
    /// above `hits`.
    fn gate_reads_any(&self, t: i32, ids: &IntOpenHashSet, hits: i32) -> bool {
        for f in self.unique_prereqs[self.prereq_of[t as usize]].facts() {
            match f.kind {
                Kind::CARRIED_AT_LEAST | Kind::WEARING => {
                    if ids.contains(f.item_id) {
                        return true;
                    }
                }
                Kind::CARRYING_MELEE_WEAPON => {
                    if ids.iter().any(|id| melee_weapons::is_melee(self.server_data, id)) {
                        return true;
                    }
                }
                Kind::SKILL_AT_LEAST
                    if f.food_lifts() && hits < f.threshold && ids.iter().any(|id| meals::IDS.contains(&id)) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn deposit_shape<'r>(
        &self,
        sc: &mut Scratch,
        request: &PlanRequest<'r>,
        r: &Resolved,
        facts: &RouteContext<'_>,
        danger: DangerClass,
        a: &Attempt,
        pack: &Pack<'r>,
        bank: &Held<'r, dyn Bank + 'r>,
        from: Point,
        goal: Point,
        chain_fares: &[(i32, i64)],
    ) -> Result<Option<Candidate>, String>
    where
        'a: 'r,
    {
        let sd = self.server_data;
        let withdraw = &a.pair;
        let can_use = &a.open;
        // Leg 2a, withdraw bank to deposit bank, under the granted class; leg 2b, on to the goal, under the class of
        // the pack the deposit stop leaves. That pack is first priced with every fare the account owns aboard, which
        // opens a hop gated on carrying its own fare but can overfill it and close a gate on free room; when no
        // deposit bank reaches the goal, it is priced again as the arrival loadout with the chain's fares folded in.
        let leaves = request.loadout.settle_at(pack.clone(), &**bank, sd).projected;
        let owed_spec = with_fares(&request.loadout, chain_fares);
        let owed = owed_spec.settle_at(pack.clone(), &**bank, sd).projected;
        let mut class_packs = vec![self.with_fare_float(leaves, &**pack, &**bank, request.account), owed.clone()];
        let mid_comp = self.search_from_tile(sc, self.bank_tiles[withdraw.bank], &a.granted);
        let stops = self.stop_costs(&request.policy)?;
        let mut deposit = None;
        let mut back_comp = Vec::new();
        let mut k = 0;
        while k < class_packs.len() {
            let class_pack = class_packs[k].clone();
            let mut settled = self.settled_terms(r, facts, &request.policy, danger, &class_pack, &a.carried)?;
            if let Some(n) = narrowed(&settled.can_use, &a.closed.granted) {
                settled = self.search_terms(Some(r), Arc::new(n), Arc::clone(&settled.t_costs), danger, Some(&settled));
            }
            back_comp = self.search_to_goal(sc, goal, &settled);
            deposit = best_bank_pair(&mid_comp, &back_comp, &stops);
            if deposit.is_some() {
                break;
            }
            if k == 1 {
                // Last, the owed pack keeping the most room any gate asks, so a full one does not shut them all.
                let room = self.room_any_gate_wants(&*owed);
                if room > owed.empty_slots() {
                    let roomy = owed_spec.settle_at_keeping(pack.clone(), &**bank, sd, room);
                    if roomy.satisfiable {
                        class_packs.push(roomy.projected);
                    }
                }
            }
            k += 1;
        }
        let Some(deposit) = deposit else {
            return Ok(None);
        };
        let leg_in = self.search_steps(sc, &withdraw.to);
        let on = self.quote(sc, &deposit, &stops);
        let stop_w = stops[withdraw.bank] as i64;
        let mut c = self.assemble_legs(
            leg_in.weight + stop_w + on.weight,
            leg_in.time + stop_w + on.time,
            request,
            &[&leg_in.links, &on.to.links, &on.on.links],
        );
        if deposit.bank == withdraw.bank {
            // Both stops at one booth are one visit to it.
            c.cost -= stops[deposit.bank];
            c.time -= stops[deposit.bank] as i64;
        }
        let mut grants = Counts::new();
        let mut i = c.bank_chain_index + 1;
        while i <= c.bank_chain_index2 {
            let tag = c.chain[i as usize].transport;
            if tag >= 0 && !can_use[tag as usize] && !self.grant_for(tag, facts, pack, &**bank, &mut grants) {
                return Ok(None);
            }
            i += 1;
        }
        let debits = c.debits.clone();
        for &(id, n) in &debits {
            if Charge::of(id).is_some() {
                continue;
            }
            let granted = count_of(&grants, id).unwrap_or(0);
            let have = pack.count(id) + granted;
            let shortfall = n - have;
            if shortfall > 0 {
                if drawable_stock(&**pack, &**bank, id) - granted < shortfall {
                    return Ok(None);
                }
                merge_sum(&mut grants, id, shortfall);
            }
        }
        if grants.is_empty() {
            // Nothing to draw: the very state this shape leaves once its first stop is done.
            return self.deposit_only(sc, request, a, pack, &**bank, from, &back_comp);
        }
        let k1 = c.bank_chain_index;
        let k2 = c.bank_chain_index2;
        let hits = hits_of(request);
        let at_stop1 = self.project_pack(pack.clone(), &[], &c.ledger.before(k1));
        // What no contract claims sheds at the withdraw stop, freeing slots the displacement would take.
        let shed = self.shed_at_withdraw_stop(&request.loadout, &c, &*at_stop1, &grants, &debits, hits);
        // Stop one makes the room the section up to stop two asks; stop two makes the rest.
        let need = self.slots_needed(&*at_stop1, &grants)
            + self
                .walk_segment(&c, past_stop(k1), past_stop(k2), self.granted_view(at_stop1.clone(), &grants), request)
                .room;
        // Stop one keeps what the gates up to stop two read; stop two draws back what the gates past it read.
        let mut kept = IntOpenHashSet::of_collection(shed.len(), shed.iter().map(|e| e.0));
        let section = self.gate_items(&c, past_stop(k1), past_stop(k2), hits);
        for s in at_stop1.slots() {
            if section.reads(s.item, sd) {
                kept.add(s.item);
            }
        }
        let deficit = need - at_stop1.empty_slots() - self.shed_slots(&*at_stop1, &shed);
        let Some(mut displaced) = self.displacement_for(&*at_stop1, deficit, &grants, &debits, &kept) else {
            return Ok(None);
        };
        if !shed.is_empty() {
            for &(id, n) in &shed {
                put(&mut displaced, id, n);
            }
        }
        let stop1 = grant_stop(&*at_stop1, &**bank, &grants, &displaced);
        let leaving1 = packs::apply(at_stop1.clone(), &stop1, sd);
        let between = self.walk_segment(&c, past_stop(k1), past_stop(k2), leaving1.clone(), request);
        if !between.open() {
            return Ok(None);
        }
        // Stop two is the arrival loadout's own stop over the pack and bank stop one leaves, so a plan made again
        // with the first stop done finds this same trip.
        let bank2 = bank_after(bank, &*at_stop1, &*leaving1);
        let Some(stop2) = self.plan_stop(request, &c, k2, between.end.clone(), &*bank2, &[]).manifest else {
            return Ok(None);
        };
        c.stop_manifest = Some(stop1);
        c.stop_manifest2 = Some(stop2);
        Ok(Some(c))
    }

    /// [`Engine::deposit_shape`] without its withdraw stop: the carried leg straight to the deposit bank, whose stop
    /// settles the arrival loadout with the fares still owed folded in.
    #[allow(clippy::too_many_arguments)]
    fn deposit_only<'r>(
        &self,
        sc: &mut Scratch,
        request: &PlanRequest<'r>,
        a: &Attempt,
        pack: &Pack<'r>,
        bank: &dyn Bank,
        from: Point,
        back_comp: &[Priced],
    ) -> Result<Option<Candidate>, String>
    where
        'a: 'r,
    {
        let stops = self.stop_costs(&request.policy)?;
        let to = self.search_from_tile(sc, from, &a.carried);
        let Some(pair) = best_bank_pair(&to, back_comp, &stops) else {
            return Ok(None);
        };
        let q = self.quote(sc, &pair, &stops);
        let mut c = self.assemble_quote(q, request);
        if c.ledger.first_overdrawn(0, past_stop(c.bank_chain_index), &**pack, request.account) >= 0 {
            return Ok(None);
        }
        let at_stop = self.project_pack(pack.clone(), &[], &c.ledger.before(c.bank_chain_index));
        c.stop_manifest = self.plan_stop(request, &c, c.bank_chain_index, at_stop, bank, &[]).manifest;
        Ok(if c.stop_manifest.is_none() { None } else { Some(c) })
    }

    /// `settled` with every item a transport can take from `account` raised to all of it owned: the most a stop could
    /// hold.
    fn with_fare_float<'r>(
        &self,
        settled: Pack<'r>,
        pack: &dyn Inventory,
        bank: &dyn Bank,
        account: &dyn AccountFacts,
    ) -> Pack<'r>
    where
        'a: 'r,
    {
        let mut fares: Vec<i32> = Vec::new();
        for t in self.transports.iter() {
            for d in t.consumes(account) {
                // A charge is not an item a stop can hold more of.
                if d.charge().is_none() && !fares.contains(&d.id) {
                    fares.push(d.id);
                }
            }
        }
        fare_float(settled, pack, bank, &fares, self.server_data)
    }

    /// What the withdraw stop can bank on the spot: pack items no contract between here and the goal claims: no fare,
    /// no grant, nothing the arrival loadout names, and none of the chain's gate items, since a credential carried in
    /// is among neither the grants nor the fares. Worn slots never shed, nor notes, which a manifest's targets do not
    /// bank.
    fn shed_at_withdraw_stop(
        &self,
        arrival: &LoadoutSpec,
        c: &Candidate,
        pack: &dyn Inventory,
        grants: &[(i32, i64)],
        debits: &[(i32, i64)],
        hits: i32,
    ) -> Counts {
        let mut keep = IntOpenHashSet::new();
        keep.add_all(grants.len(), grants.iter().map(|e| e.0));
        keep.add_all(debits.len(), debits.iter().map(|e| e.0));
        let gates = self.gate_items(c, past_stop(c.bank_chain_index), c.chain.len() as i32, hits);
        let mut shed = Counts::new();
        for s in pack.slots() {
            let id = s.item;
            if s.equipped || s.noted || keep.contains(id) || arrival.named(id) || gates.reads(id, self.server_data) {
                continue;
            }
            merge_sum(&mut shed, id, s.amount as i64);
        }
        shed
    }

    /// The [`GateItems`] of the hops at chain indices `from` up to `to`; a Hits gate above `hits` reads every meal.
    fn gate_items(&self, c: &Candidate, from: i32, to: i32, hits: i32) -> GateItems {
        let mut ids = IntOpenHashSet::new();
        let mut melee = false;
        let mut meals = false;
        let mut i = from;
        while i < to && (i as usize) < c.chain.len() {
            let tag = c.chain[i as usize].transport;
            i += 1;
            if tag < 0 {
                continue;
            }
            for f in self.unique_prereqs[self.prereq_of[tag as usize]].facts() {
                match f.kind {
                    Kind::CARRIED_AT_LEAST | Kind::WEARING => {
                        ids.add(f.item_id);
                    }
                    Kind::CARRYING_MELEE_WEAPON => melee = true,
                    Kind::SKILL_AT_LEAST => meals |= f.food_lifts() && hits < f.threshold,
                    _ => {}
                }
            }
        }
        GateItems { ids, melee, meals }
    }

    fn shed_slots(&self, pack: &dyn Inventory, shed: &[(i32, i64)]) -> i32 {
        if shed.is_empty() {
            return 0;
        }
        pack.slots().iter().filter(|s| !s.equipped && !s.noted && count_of(shed, s.item).is_some()).count() as i32
    }

    fn slots_needed(&self, pack: &dyn Inventory, grants: &[(i32, i64)]) -> i32 {
        let mut need = 0;
        for &(id, n) in grants {
            need += if self.server_data.is_stackable(id) {
                if pack.pack_count(id) > 0 { 0 } else { 1 }
            } else {
                n.min(30) as i32
            };
        }
        need
    }

    /// When the withdrawal does not fit beside the pack, the slots to bank: never a worn one, a note (which a
    /// manifest's targets do not bank), a grant, a fare or an id in `kept`, cheapest first, whole slots. Empty when
    /// nothing need move, none when even every such slot frees too little.
    fn displacement_for(
        &self,
        pack: &dyn Inventory,
        deficit: i32,
        grants: &[(i32, i64)],
        debits: &[(i32, i64)],
        kept: &IntOpenHashSet,
    ) -> Option<Counts> {
        if deficit <= 0 {
            return Some(Counts::new());
        }
        let eligible: Vec<InventorySlot> = pack
            .slots()
            .iter()
            .filter(|s| {
                !(s.equipped
                    || s.noted
                    || count_of(grants, s.item).is_some()
                    || count_of(debits, s.item).is_some()
                    || kept.contains(s.item))
            })
            .copied()
            .collect();
        self.cheapest_slots(eligible, deficit)
    }

    /// The `deficit` cheapest whole slots of `eligible` as counts by id, or none when there are fewer.
    fn cheapest_slots(&self, mut eligible: Vec<InventorySlot>, deficit: i32) -> Option<Counts> {
        if (eligible.len() as i64) < deficit as i64 {
            return None;
        }
        eligible.sort_by_key(|s| self.slot_value(s));
        let mut victims = Counts::new();
        for v in &eligible[..deficit as usize] {
            merge_sum(&mut victims, v.item, v.amount as i64);
        }
        Some(victims)
    }

    fn base_price(&self, item_id: i32) -> i64 {
        self.server_data.item(item_id).map_or(i64::MAX, |d| d.base_price as i64)
    }

    /// What banking `s` gives up: its item's base price, a stack's for all of it.
    fn slot_value(&self, s: &InventorySlot) -> i64 {
        self.server_data
            .item(s.item)
            .map_or(i64::MAX, |d| (d.base_price as i64).max(d.base_price as i64 * s.amount as i64))
    }

    /// The hops past chain index `chain_index` that want more free slots than `leaving` has.
    fn room_short_past(&self, c: &Candidate, chain_index: i32, leaving: &dyn Inventory) -> Vec<i32> {
        let mut hops = Vec::new();
        let free = 30 - leaving.used_slots();
        for i in (if chain_index <= 0 { 0 } else { chain_index as usize + 1 })..c.chain.len() {
            let tag = c.chain[i].transport;
            if tag < 0 || hops.contains(&tag) {
                continue;
            }
            for f in self.unique_prereqs[self.prereq_of[tag as usize]].facts() {
                if f.kind == Kind::ROOM_FOR
                    && leaving.new_slots_for(self.server_data, f.item_id, f.threshold as i64) > free as i64
                {
                    hops.push(tag);
                    break;
                }
            }
        }
        hops
    }

    /// Whether transport `t`'s gate opens to `ctx` with its room read as made, the stop's to make.
    fn opens_bar_room(&self, t: i32, ctx: &RouteContext<'_>) -> bool {
        let p = self.prereq_of[t as usize];
        if self.room_facts.is_empty() {
            return self.unique_prereqs[p].test(ctx);
        }
        let mut bits = self.fact_bits(ctx);
        for &i in &self.room_facts {
            bits[i >> 6] |= 1i64 << (i & 63);
        }
        Prereq::run(&self.prereq_programs[p], &bits, &mut vec![false; self.longest_program])
    }

    /// The most free slots any gate on free room asks of `pack`.
    fn room_any_gate_wants(&self, pack: &dyn Inventory) -> i32 {
        let mut want = 0i64;
        for &i in &self.room_facts {
            let f = &self.distinct_facts[i];
            want = want.max(pack.new_slots_for(self.server_data, f.item_id, f.threshold as i64));
        }
        want as i32
    }

    /// `loadout` settled over `at_stop` with the room the gates past chain index `chain_index` want kept free, read
    /// off the pack each settle leaves, since the fares it draws decide which stacks the hops before a gate empty.
    fn settle_keeping_room<'r>(
        &self,
        loadout: &LoadoutSpec,
        at_stop: Pack<'r>,
        bank: &dyn Bank,
        c: &Candidate,
        chain_index: i32,
        request: &PlanRequest<'r>,
    ) -> Settle<'r>
    where
        'a: 'r,
    {
        let sd = self.server_data;
        let mut settle = loadout.settle_at(at_stop.clone(), bank, sd);
        let mut keep = 0;
        let mut round = 0;
        while round < 3 && settle.satisfiable {
            let want = self.walk_past(c, chain_index, settle.projected.clone(), request).room;
            if want <= settle.projected.empty_slots() || want <= keep {
                break;
            }
            keep = want;
            settle = loadout.settle_at_keeping(at_stop.clone(), bank, sd, keep);
            round += 1;
        }
        settle
    }

    /// `pack` with the grants added, its slots agreeing with its counts: a gate may read either.
    fn granted_view<'r>(&self, pack: Pack<'r>, grants: &[(i32, i64)]) -> Pack<'r>
    where
        'a: 'r,
    {
        packs::adjust(pack, grants, &[], self.server_data)
    }

    /// Whether `t`'s gate opens to `facts`' account carrying `pack` with `grants` added.
    fn opens_granted(&self, t: i32, facts: &RouteContext<'_>, pack: &Pack<'_>, grants: &[(i32, i64)]) -> bool {
        let view_pack = packs::adjust(pack.clone(), grants, &[], self.server_data);
        let view = carrying(facts.account, &*view_pack);
        self.opens_bar_room(t, &facts.with_account(&view))
    }

    /// Itemizes transport `t`'s gate against the bank into `grants`: one grant alone where one opens it, so an OR
    /// gate draws only the arm the bank has, else grantable facts that open it together, none of them spare and the
    /// dearest dropped first. The gate is read with what it refuses of `carried_pack` banked. False when no grant opens
    /// it.
    fn grant_for(
        &self,
        t: i32,
        carried: &RouteContext<'_>,
        carried_pack: &Pack<'_>,
        bank: &dyn Bank,
        grants: &mut Counts,
    ) -> bool {
        let prereq = &self.unique_prereqs[self.prereq_of[t as usize]];
        let refused = self.refused_by(t, &**carried_pack);
        let (pack, changed) = self.without_refused(carried_pack, &refused);
        let view = changed.then(|| carrying(carried.account, &*pack));
        let facts = match &view {
            Some(v) => carried.with_account(v),
            None => *carried,
        };
        let mut flipped = Counts::new();
        for f in prereq.facts() {
            if let Some(g) = self.grant_of(f, &facts, &*pack, bank)
                && g > 0
            {
                put(&mut flipped, self.grant_item_of(f, bank), g);
            }
        }
        remove(&mut flipped, -1);
        if flipped.is_empty() {
            // Nothing to draw: the gate opens only if all it lacks is what the stop banks, room included.
            return (!self.room_facts.is_empty() || changed) && self.opens_granted(t, &facts, &pack, grants);
        }
        for &(id, n) in &flipped {
            let mut one = grants.clone();
            merge(&mut one, id, n, i64::max);
            if self.opens_granted(t, &facts, &pack, &one) {
                merge(grants, id, n, i64::max);
                return true;
            }
        }
        let mut all = grants.clone();
        for &(id, n) in &flipped {
            merge(&mut all, id, n, i64::max);
        }
        if !self.opens_granted(t, &facts, &pack, &all) {
            return false;
        }
        // An AND of OR gates (a bow and arrows) opens on one arm of each: draw no more than that.
        let mut kept = flipped.clone();
        let mut dearest_first: Vec<i32> = flipped.iter().map(|e| e.0).collect();
        dearest_first.sort_by_key(|&id| std::cmp::Reverse(self.base_price(id)));
        for id in dearest_first {
            let mut without = grants.clone();
            for &(k, n) in &kept {
                if k != id {
                    merge(&mut without, k, n, i64::max);
                }
            }
            if self.opens_granted(t, &facts, &pack, &without) {
                remove(&mut kept, id);
            }
        }
        for (id, n) in kept {
            merge(grants, id, n, i64::max);
        }
        true
    }

    /// The bank-coverable shortfall for one fact, or none when it passes already or cannot be granted.
    fn grant_of(&self, f: &Fact, facts: &RouteContext<'_>, pack: &dyn Inventory, bank: &dyn Bank) -> Option<i64> {
        if f.test(facts) {
            return None;
        }
        match f.kind {
            Kind::CARRIED_AT_LEAST | Kind::WEARING => {
                let need_to = if f.kind == Kind::WEARING { 1 } else { f.threshold as i64 };
                let shortfall = need_to - pack.count(f.item_id);
                if shortfall <= 0 || drawable_stock(pack, bank, f.item_id) < shortfall { None } else { Some(shortfall) }
            }
            Kind::CARRYING_MELEE_WEAPON => (melee_weapons::first_banked(bank, self.server_data) >= 0).then_some(1),
            // One meal aboard lifts a Hits gate to the base level; below that no food helps.
            Kind::SKILL_AT_LEAST => (f.food_lifts()
                && facts.account.stats().base_level(f.skill.expect("a skill fact names its skill")) >= f.threshold
                && meals::best_banked(bank, self.server_data) >= 0)
                .then_some(1),
            _ => None,
        }
    }

    fn grant_item_of(&self, f: &Fact, bank: &dyn Bank) -> i32 {
        if f.kind == Kind::CARRYING_MELEE_WEAPON {
            return melee_weapons::first_banked(bank, self.server_data);
        }
        if f.food_lifts() {
            return meals::best_banked(bank, self.server_data);
        }
        f.item_id
    }

    #[allow(clippy::too_many_arguments)]
    fn bank_via_candidate<'r>(
        &self,
        sc: &mut Scratch,
        request: &PlanRequest<'r>,
        r: &Resolved,
        facts: &RouteContext<'_>,
        danger: DangerClass,
        can_use: &Arc<Vec<bool>>,
        t_costs: &Arc<Vec<i32>>,
        from: Point,
        goal: Point,
        settle: &Settle<'r>,
    ) -> Result<Option<Candidate>, String>
    where
        'a: 'r,
    {
        if self.bank_nodes.is_empty() {
            return Ok(None);
        }
        // The leg on is priced under the class of the pack the stop leaves: banking a credential closes its gates.
        let outbound = self.search_terms(Some(r), Arc::clone(can_use), Arc::clone(t_costs), danger, None);
        let settled = self.settled_terms(r, facts, &request.policy, danger, &settle.projected, &outbound)?;
        let stops = self.stop_costs(&request.policy)?;
        let to = self.search_from_tile(sc, from, &outbound);
        let on = self.search_to_goal(sc, goal, &settled);
        let Some(pair) = best_bank_pair(&to, &on, &stops) else {
            return Ok(None);
        };
        let q = self.quote(sc, &pair, &stops);
        let mut c = self.assemble_quote(q, request);
        let pack: Pack<'r> = Held::Borrowed(request.account.inventory());
        if c.ledger.first_overdrawn(0, past_stop(c.bank_chain_index), &*pack, request.account) < 0 {
            let at_stop = self.project_pack(pack, &[], &c.ledger.before(c.bank_chain_index));
            let stop = self.plan_stop(request, &c, c.bank_chain_index, at_stop, request.account.bank(), &[]).manifest;
            c.stop_manifest = stop.filter(|m| !m.is_empty());
        }
        Ok(Some(c))
    }

    /// `pair` quoted at its legs' own prices, which the search reads off their routes.
    fn quote(&self, sc: &mut Scratch, pair: &BankPair, stops: &[i32]) -> Quote {
        let to = self.search_steps(sc, &pair.to);
        let on = self.search_steps(sc, &pair.on);
        let stop = stops[pair.bank] as i64;
        let (weight, time) = (to.weight + stop + on.weight, to.time + stop + on.time);
        Quote { to, on, weight, time }
    }

    fn assemble_quote(&self, q: Quote, request: &PlanRequest<'_>) -> Candidate {
        self.assemble_legs(q.weight, q.time, request, &[&q.to.links, &q.on.links])
    }

    /// A candidate over `legs`, each starting at the bank the one before ends at: the first join is its stop, the
    /// second its second stop.
    fn assemble_legs(&self, cost: i64, time: i64, request: &PlanRequest<'_>, legs: &[&[Link]]) -> Candidate {
        let mut c = Candidate::new(cost as i32, time, legs[0].to_vec());
        if c.chain.len() == 1 && c.chain[0].hop() {
            // A leg in that is one cast landing on the bank: index 0 is the start tile, so the stop gets its own.
            c.chain.push(Link::waypoint(c.chain[0].at));
        }
        for (l, leg) in legs.iter().enumerate().skip(1) {
            if l == 1 {
                c.bank_chain_index = c.chain.len() as i32 - 1;
            } else {
                c.bank_chain_index2 = c.chain.len() as i32 - 1;
            }
            append_leg(&mut c.chain, leg);
        }
        self.seal(&mut c, request.account, &request.policy);
        c
    }

    /// The class of `projected`, the pack a stop leaves, derived from `parent`, the class of the leg in: only the
    /// facts that read the pack are read again. An all-eligible probe bypasses the gates here as on the leg in.
    fn settled_terms(
        &self,
        r: &Resolved,
        facts: &RouteContext<'_>,
        policy: &NavPolicy,
        danger: DangerClass,
        projected: &Pack<'_>,
        parent: &Arc<Klass>,
    ) -> Result<Arc<Klass>, String> {
        if policy.assume_all_eligible {
            let mut all = self.all_eligible(policy);
            let costs = self.costs_for(policy, &mut all)?;
            return Ok(self.search_terms(Some(r), Arc::new(all), costs, danger, Some(parent)));
        }
        let view = carrying(facts.account, &**projected);
        let settled_facts = facts.with_account(&view);
        let carried = r.fact_bits.as_ref().expect("fact bits beside a gated class");
        let can_use = self.can_use_from(&self.matched_from(&self.pack_fact_bits(&settled_facts, carried)));
        if !policy.cost_overrides.is_empty() {
            let mut can_use2 = can_use;
            let costs = self.costs_for(policy, &mut can_use2)?;
            return Ok(self.search_terms(Some(r), Arc::new(can_use2), costs, danger, Some(parent)));
        }
        // Java tells the parent's vector by identity, which its class table gives one matched set; by value it is
        // the same class.
        if can_use == *parent.can_use {
            return Ok(Arc::clone(parent));
        }
        Ok(self.search_terms(Some(r), Arc::new(can_use), Arc::clone(&self.base_costs), danger, Some(parent)))
    }

    /// `carried` with the facts that read the pack read again against `settled`.
    fn pack_fact_bits(&self, settled: &RouteContext<'_>, carried: &[i64]) -> Vec<i64> {
        let mut bits = carried.to_vec();
        for &i in &self.pack_facts {
            if self.distinct_facts[i].test(settled) {
                bits[i >> 6] |= 1i64 << (i & 63);
            } else {
                bits[i >> 6] &= !(1i64 << (i & 63));
            }
        }
        bits
    }

    /// Whether `policy` lifts transport `tag`'s gate. Its overrides were read before this is asked.
    fn lifted(&self, policy: &NavPolicy, tag: i32) -> bool {
        if policy.cost_overrides.is_empty() || self.policy_gated(policy, tag as usize) {
            return false;
        }
        self.resolve_overrides(&policy.cost_overrides).expect("overrides already read").lifted.contains(&(tag as usize))
    }

    /// What one use of transport `t` spends from `account`, per id. A charge is left out where `policy` opens the
    /// transport whatever its gate says: the gate is what holds the item, and so the charges.
    fn fare_of(&self, t: i32, account: &dyn AccountFacts, policy: &NavPolicy) -> Counts {
        let mut fare = Counts::new();
        let opened = policy.assume_all_eligible || self.lifted(policy, t);
        for d in self.transports[t as usize].consumes(account) {
            if opened && d.charge().is_some() {
                continue;
            }
            merge_sum(&mut fare, d.id, d.count);
        }
        fare
    }

    /// `pack` with `grants` in and `debits` out, a view whose slots agree with its counts.
    fn project_pack<'r>(&self, pack: Pack<'r>, grants: &[(i32, i64)], debits: &[(i32, i64)]) -> Pack<'r>
    where
        'a: 'r,
    {
        packs::adjust(pack, grants, debits, self.server_data)
    }

    fn build_route<'r>(&self, request: &PlanRequest<'r>, c: &Candidate, goal_area: Area) -> Route<'r>
    where
        'a: 'r,
    {
        let sd = self.server_data;
        let mut steps: Vec<Step<'r>> = Vec::new();
        let mut pack: Pack<'r> = Held::Borrowed(request.account.inventory());
        // The withdraw stop, and the deposit stop too, can be the start tile, which the loop below never visits: both
        // manifests, in order, at the one booth.
        let stop2_at_start = c.bank_chain_index2 == 0 && c.stop_manifest2.is_some();
        if c.bank_chain_index == 0
            && let Some(m) = &c.stop_manifest
        {
            let mut leaving = packs::apply(pack.clone(), m, sd);
            if stop2_at_start {
                leaving = packs::apply(leaving, c.stop_manifest2.as_ref().expect("checked above"), sd);
            }
            add_stop(&mut steps, c.chain[0].at, pack.clone(), leaving.clone());
            pack = leaving;
        }
        // A cast from the start tile rides on the chain's root, which the loop below never visits either.
        if let Some(seed) = c.chain.first()
            && seed.hop()
        {
            pack = self.hop_step(&mut steps, request, seed, pack);
        }
        for i in 1..c.chain.len() {
            let link = &c.chain[i];
            let stop1 = c.bank_chain_index >= 0 && i as i32 == c.bank_chain_index && c.stop_manifest.is_some();
            let stop2 = c.bank_chain_index2 >= 0 && i as i32 == c.bank_chain_index2 && c.stop_manifest2.is_some();
            if link.transport >= 0 {
                pack = self.hop_step(&mut steps, request, link, pack);
            } else if let Some(span) = link.span {
                steps.push(Step::Cross { span, pack: pack.clone() });
            }
            if stop1 || stop2 {
                let mut leaving = pack.clone();
                if stop1 {
                    leaving = packs::apply(leaving, c.stop_manifest.as_ref().expect("stop1"), sd);
                }
                if stop2 {
                    leaving = packs::apply(leaving, c.stop_manifest2.as_ref().expect("stop2"), sd);
                }
                add_stop(&mut steps, link.at, pack.clone(), leaving.clone());
                pack = leaving;
            }
        }
        steps.push(Step::Arrive { target: goal_area, pack });
        assert!(
            c.time != i64::MAX && c.time < i32::MAX as i64,
            "a route shape priced a weight with no duration: {}",
            c.cost
        );
        // The route reports its duration, never the weight it was chosen by.
        Route { steps, total_cost_deci: c.time as i32, debits: tree(&c.debits) }
    }

    /// One hop of a route: the pack wears the crossing's gate, so a step says what is on the body, then pays the
    /// fare. Returns the pack after it.
    fn hop_step<'r>(
        &self,
        steps: &mut Vec<Step<'r>>,
        request: &PlanRequest<'r>,
        link: &Link,
        pack: Pack<'r>,
    ) -> Pack<'r>
    where
        'a: 'r,
    {
        let sd = self.server_data;
        let tag = link.transport;
        let fare = self.fare_of(tag, request.account, &request.policy);
        let wears: BTreeSet<i32> = self.transports[tag as usize].worn_gate_for(&*pack, sd).into_iter().collect();
        let pack = packs::wear(pack, &wears, sd);
        steps.push(Step::Hop {
            transport: self.names[tag as usize].clone(),
            entry: link.entry.expect("a hop's entry"),
            landing: link.landing.expect("a hop's landing"),
            fare: tree(&fare),
            wears,
            pack: pack.clone(),
        });
        packs::consume(pack, &fare, sd)
    }

    /// The first way `route` cannot be walked as it projects, or none: a hop whose gate its pack fails (unless the
    /// policy lifts it), a fare its pack cannot pay, a stop that overfills the pack or draws more than the bank holds
    /// by then, or an arrival the request's loadout refuses. An error for overrides that name nothing.
    pub fn route_violation(&self, request: &PlanRequest<'_>, route: &Route<'_>) -> Result<Option<String>, String> {
        if !request.policy.cost_overrides.is_empty() {
            self.resolve_overrides(&request.policy.cost_overrides)?;
        }
        let mut sc = self.take_scratch();
        let out = self.route_violation_leased(&mut sc, request, route);
        self.give_scratch(sc);
        Ok(out)
    }

    fn route_violation_leased(
        &self,
        _sc: &mut Scratch,
        request: &PlanRequest<'_>,
        route: &Route<'_>,
    ) -> Option<String> {
        let account = request.account;
        let policy = &request.policy;
        let mut drawn: HashMap<i32, i64> = HashMap::new();
        let mut charged: HashMap<i32, i64> = HashMap::new();
        for step in &route.steps {
            let pack = step.pack();
            match step {
                Step::Hop { transport, fare, .. } => {
                    if !policy.assume_all_eligible && !self.hop_opens(transport, pack, account, policy) {
                        return Some(format!("{transport} is shut to its pack {:?}", pack.slots()));
                    }
                    for (&id, &n) in fare {
                        if let Some(charge) = Charge::of(id) {
                            let left = charge.held(&**pack, account.cache_values()) - charged.get(&id).unwrap_or(&0);
                            if left < n {
                                return Some(format!(
                                    "{transport} costs {n} {}, its pack holds {left}",
                                    Charge::name_of(id)
                                ));
                            }
                            *charged.entry(id).or_insert(0) += n;
                            continue;
                        }
                        let held = pack.count_form(NoteForm::UNNOTED, id);
                        if held < n {
                            return Some(format!("{transport} costs {n} of item {id}, the pack holds {held}"));
                        }
                    }
                }
                Step::BankStop { bank, leaving, .. } => {
                    if leaving.used_slots() > leaving.capacity() {
                        return Some(format!("the stop at {bank} leaves {} slots used", leaving.used_slots()));
                    }
                    let mut ids: Vec<i32> = leaving.item_ids().iter().copied().collect();
                    for &id in pack.item_ids() {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                    for id in ids {
                        let delta = leaving.count_form(NoteForm::BOTH, id) - pack.count_form(NoteForm::BOTH, id);
                        let net = *drawn.entry(id).and_modify(|d| *d += delta).or_insert(delta);
                        if net > account.bank().count(id) {
                            return Some(format!(
                                "the stop at {bank} draws item {id} to {net} past the start, the bank holds {}",
                                account.bank().count(id)
                            ));
                        }
                    }
                }
                Step::Arrive { pack: arrived, .. } => {
                    let loadout = request.loadout.reachable(account.inventory(), account.bank(), self.server_data);
                    if !loadout.satisfied_by(&**arrived) {
                        return Some(format!("the arrival pack {:?} fails {loadout}", arrived.slots()));
                    }
                }
                Step::Cross { .. } => {}
            }
        }
        None
    }

    fn hop_opens(&self, transport: &str, pack: &Pack<'_>, account: &dyn AccountFacts, policy: &NavPolicy) -> bool {
        let view = carrying(account, &**pack);
        let ctx = RouteContext::new(&view, policy, self.server_data);
        for (tag, name) in self.names.iter().enumerate() {
            if name == transport
                && (self.lifted(policy, tag as i32) || self.unique_prereqs[self.prereq_of[tag]].test(&ctx))
            {
                return true;
            }
        }
        false
    }

    /// `account`'s danger class under `policy`: its own rung, whether it is charged or not.
    pub fn danger_class(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> DangerClass {
        let stats = account.stats();
        DangerClass {
            gate: self.danger_map.representative_cl(self.danger_map.rung_of(stats.combat_level())),
            scale: if policy.charges_danger(stats) { DANGER_SCALE } else { 0 },
        }
    }

    /// Per tile of `banks`, the deci-ticks a stop at the bank standing there takes under no cost overrides; -1 for a
    /// tile no bank of this engine stands on.
    pub fn stop_costs_at(&self, banks: &[Point]) -> Vec<i32> {
        let at: HashMap<Point, i32> =
            self.bank_tiles.iter().zip(self.bank_costs.iter()).map(|(&t, &c)| (t, c)).collect();
        banks.iter().map(|b| at.get(b).copied().unwrap_or(-1)).collect()
    }

    /// The routing class of `account` under `policy`.
    pub fn routing_class(&self, account: &dyn AccountFacts, policy: &NavPolicy) -> Result<RoutingClass, String> {
        let ctx = RouteContext::new(account, policy, self.server_data);
        let mut r = self.resolve(&ctx, policy)?;
        let mut banked = None;
        if !self.bank_nodes.is_empty() && !policy.assume_all_eligible {
            self.ensure_banked(&ctx, &mut r, policy)?;
            if r.relaxed {
                // What the bank opens, under the policy's prohibits and lifts as the account's own set is.
                let mut b = (**r.can_use_banked.as_ref().expect("settled by ensure_banked")).clone();
                self.costs_for(policy, &mut b)?;
                if b.iter().zip(r.can_use.iter()).any(|(&opened, &own)| opened && !own) {
                    banked = Some(b);
                }
            }
        }
        Ok(RoutingClass {
            can_use: (*r.can_use).clone(),
            priced: self.priced(policy)?,
            can_use_banked: banked,
            danger: self.danger_class(account, policy),
        })
    }

    /// Whether `policy` prices a transport or a bank stop off its base cost; a prohibit or a lift does not. An error
    /// for overrides that name nothing.
    pub fn priced(&self, policy: &NavPolicy) -> Result<bool, String> {
        if policy.cost_overrides.is_empty() {
            return Ok(false);
        }
        let ov = self.resolve_overrides(&policy.cost_overrides)?;
        Ok(!Arc::ptr_eq(&ov.costs, &self.base_costs) || !Arc::ptr_eq(&ov.stops, &self.bank_costs))
    }

    /// The route of `request` through `waypoints`, arriving in `arrival`, as this engine's own routes carry it: each
    /// walk a seam of its one tile, each hop with its fare, the items its gate wears and the pack projected for it.
    /// None when the pack cannot walk it as projected: a hop its pack shuts, a fare it cannot pay, or an arrival the
    /// request's loadout refuses. `time_deci` is the route's duration.
    pub fn assemble<'r>(
        &self,
        request: &PlanRequest<'r>,
        waypoints: &[Waypoint],
        time_deci: i32,
        arrival: Area,
    ) -> Result<Option<Route<'r>>, String>
    where
        'a: 'r,
    {
        if !request.policy.cost_overrides.is_empty() {
            self.resolve_overrides(&request.policy.cost_overrides)?;
        }
        let sd = self.server_data;
        let mut steps: Vec<Step<'r>> = Vec::with_capacity(waypoints.len() + 1);
        let mut pack: Pack<'r> = Held::Borrowed(request.account.inventory());
        let mut debits = Counts::new();
        for w in waypoints {
            match *w {
                Waypoint::Walk(at) => steps.push(Step::Cross { span: Rect::of_points(at, at), pack: pack.clone() }),
                Waypoint::Take { transport: tag, entry, landing } => {
                    let fare = self.fare_of(tag, request.account, &request.policy);
                    let wears: BTreeSet<i32> =
                        self.transports[tag as usize].worn_gate_for(&*pack, sd).into_iter().collect();
                    pack = packs::wear(pack, &wears, sd);
                    steps.push(Step::Hop {
                        transport: self.names[tag as usize].clone(),
                        entry,
                        landing,
                        fare: tree(&fare),
                        wears,
                        pack: pack.clone(),
                    });
                    pack = packs::consume(pack, &fare, sd);
                    for &(item, n) in &fare {
                        merge_sum(&mut debits, item, n);
                    }
                }
            }
        }
        steps.push(Step::Arrive { target: arrival, pack });
        let route = Route { steps, total_cost_deci: time_deci, debits: tree(&debits) };
        Ok(if self.route_violation(request, &route)?.is_none() { Some(route) } else { None })
    }
}

/// A route's steps for an assertion message.
fn describe_route(route: &Route<'_>) -> String {
    let steps: Vec<String> = route
        .steps
        .iter()
        .map(|s| match s {
            Step::Cross { span, .. } => format!("Cross[{span:?}]"),
            Step::Hop { transport, entry, landing, .. } => format!("Hop[{transport} {entry}->{landing}]"),
            Step::BankStop { bank, .. } => format!("BankStop[{bank}]"),
            Step::Arrive { target, .. } => format!("Arrive[{target:?}]"),
        })
        .collect();
    format!("Route[steps={steps:?}, totalCostDeci={}]", route.total_cost_deci)
}
