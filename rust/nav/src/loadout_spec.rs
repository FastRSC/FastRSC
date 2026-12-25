//! `LoadoutSpec`, `Settle` and `Manifest`: what a pack must hold to arrive, as data the planner takes apart, and one
//! bank stop worked out against it.
//!
//! A loadout is a list of bands, each `min <= target <= max`. An [`Item`] bands one item in counts; a [`Pool`] bands
//! any of several items in pack slots. A pack is accepted ([`LoadoutSpec::satisfied_by`]) when every band holds
//! between its min and max and every slot is claimed by some band. A stop ([`LoadoutSpec::settle_at`]) settles every
//! band to its target, a fill band to the room the others leave, as far as pack and bank allow. Bands claim a pack in
//! a fixed order: every Item before any Pool, each in declaration order, first each up to its min and then on up to
//! its ceiling.
//!
//! Java's `warnUnclaimed` logs at debug, which no log here carries; it is left out.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use fastrsc_account_data::container::{Bank, Inventory, InventorySlot, NoteForm};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

use crate::packs;

/// A pack as the planner carries it from step to step: the account's own, or a view over it.
pub type Pack<'a> = Held<'a, dyn Inventory + 'a>;

/// What one bank stop does. Counts are absolute pack targets: a `withdraw` entry raises what the pack holds to that
/// count and a `deposit` entry lowers it to that count, so re-applying a manifest to a pack already settled does
/// nothing. `withdraw` and `deposit` count the item itself; `notes` holds the target for the item's bank notes, for
/// every item whose notes the stop changes. `equip` is what is worn on leaving that was not worn on arriving.
///
/// Java keys these by `ItemId` in maps whose order is the JVM run's; here they are in id order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub withdraw: BTreeMap<i32, i64>,
    pub deposit: BTreeMap<i32, i64>,
    pub equip: BTreeSet<i32>,
    pub notes: BTreeMap<i32, i64>,
}

impl fmt::Display for Manifest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counts = |m: &BTreeMap<i32, i64>| {
            let rows: Vec<String> = m.iter().map(|(&id, n)| format!("{}={n}", item_constant(id))).collect();
            format!("{{{}}}", rows.join(", "))
        };
        let equip: Vec<String> = self.equip.iter().map(|&id| item_constant(id)).collect();
        write!(
            f,
            "Manifest[withdraw={}, deposit={}, equip=[{}]",
            counts(&self.withdraw),
            counts(&self.deposit),
            equip.join(", ")
        )?;
        if !self.notes.is_empty() {
            write!(f, ", notes={}", counts(&self.notes))?;
        }
        f.write_str("]")
    }
}

impl Manifest {
    pub fn is_empty(&self) -> bool {
        self.withdraw.is_empty() && self.deposit.is_empty() && self.equip.is_empty() && self.notes.is_empty()
    }
}

/// One bank stop worked out by [`LoadoutSpec::settle_at`]: what the stop does and the pack it leaves. `satisfiable`
/// is false when this stop cannot meet the loadout: a min the pack and bank together cannot fill, or mins that do
/// not fit in the pack; the manifest is then a best effort.
#[derive(Clone)]
pub struct Settle<'a> {
    pub satisfiable: bool,
    pub manifest: Manifest,
    pub projected: Pack<'a>,
}

/// As a [`Pool`]'s `max`: every slot the rest of the loadout leaves.
pub const REMAINING: i32 = i32::MAX;

/// As a [`Pool`]'s `max`: as many as the pack being checked holds, while it has a slot free.
pub const ROOM: i32 = i32::MAX - 1;

/// One band of a loadout.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Requirement {
    Item(Item),
    Pool(Pool),
}

impl Requirement {
    /// Whether the band takes the room the other bands leave.
    pub fn fill(&self) -> bool {
        match self {
            Requirement::Item(i) => i.fill,
            Requirement::Pool(p) => p.fill,
        }
    }

    fn min(&self) -> i64 {
        match self {
            Requirement::Item(i) => i.min,
            Requirement::Pool(p) => p.min as i64,
        }
    }
}

/// A band over one item, in counts; `i64::MAX` for no ceiling. `noted` bands the item's bank notes rather than the
/// item; `worn` has a stop put the item on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub item: i32,
    pub min: i64,
    pub target: i64,
    pub max: i64,
    pub worn: bool,
    pub noted: bool,
    pub fill: bool,
}

impl Item {
    /// Panics unless `0 <= min <= target <= max`, for a worn note, or for a note that fills, where Java throws
    /// `IllegalArgumentException`.
    pub fn full(item: i32, min: i64, target: i64, max: i64, worn: bool, noted: bool, fill: bool) -> Item {
        assert!(min >= 0 && target >= min && max >= target, "band must satisfy 0 <= min <= target <= max");
        assert!(!(noted && worn), "a note cannot be worn");
        assert!(!(noted && fill), "notes take one slot, so they cannot fill the pack");
        Item { item, min, target, max, worn, noted, fill }
    }

    pub fn noted(item: i32, min: i64, target: i64, max: i64, worn: bool, noted: bool) -> Item {
        Item::full(item, min, target, max, worn, noted, false)
    }

    pub fn new(item: i32, min: i64, target: i64, max: i64, worn: bool) -> Item {
        Item::full(item, min, target, max, worn, false, false)
    }

    /// This band with `min`, `target` and `max` in place of its own.
    pub fn with_band(&self, min: i64, target: i64, max: i64) -> Item {
        Item::full(self.item, min, target, max, self.worn, self.noted, self.fill)
    }

    fn claims(&self, slot: &InventorySlot) -> bool {
        slot.item == self.item && slot.noted == self.noted
    }

    fn held(&self, pack: &dyn Inventory) -> i64 {
        pack.count_form(if self.noted { NoteForm::NOTED } else { NoteForm::UNNOTED }, self.item)
    }
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}{}{}{}",
            item_id::name_of(self.item),
            band(self.min, self.target, self.max),
            if self.worn { " worn" } else { "" },
            if self.noted { " noted" } else { "" },
            if self.fill { " fill" } else { "" }
        )
    }
}

/// A band over any of `items`, in pack slots; the list order is the preference a stop fills by. A pool takes whole
/// slots, never a note; a stackable member's stack is one slot.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pool {
    pub items: Vec<i32>,
    pub min: i32,
    pub target: i32,
    pub max: i32,
    pub fill: bool,
}

impl Pool {
    /// Panics unless `0 <= min <= target <= max`, or for a [`REMAINING`] pool that fills.
    pub fn full(items: Vec<i32>, min: i32, target: i32, max: i32, fill: bool) -> Pool {
        assert!(min >= 0 && target >= min && max >= target, "band must satisfy 0 <= min <= target <= max");
        assert!(!(fill && max == REMAINING), "a pool that fills needs a max");
        Pool { items, min, target, max, fill }
    }

    pub fn new(items: Vec<i32>, min: i32, target: i32, max: i32) -> Pool {
        Pool::full(items, min, target, max, false)
    }

    pub fn with_band(&self, min: i32, target: i32, max: i32) -> Pool {
        Pool::full(self.items.clone(), min, target, max, self.fill)
    }

    fn unbounded(&self) -> bool {
        self.max == REMAINING
    }

    /// The most the pool holds of a pack that is `full` or not: see [`ROOM`].
    fn ceiling(&self, full: bool) -> i64 {
        if self.max == REMAINING || (self.max == ROOM && !full) {
            i64::MAX
        } else if self.max == ROOM {
            self.target as i64
        } else {
            self.max as i64
        }
    }
}

impl fmt::Display for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.items.iter().map(|&id| item_id::name_of(id)).collect();
        write!(
            f,
            "any({}) {}{}",
            names.join(","),
            band(self.min as i64, self.target as i64, self.max as i64),
            if self.fill { " fill" } else { "" }
        )
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Requirement::Item(i) => i.fmt(f),
            Requirement::Pool(p) => p.fmt(f),
        }
    }
}

fn band(min: i64, target: i64, max: i64) -> String {
    format!("{}..{}..{}", num(min), num(target), num(max))
}

fn num(v: i64) -> String {
    if v == i64::MAX || v == REMAINING as i64 {
        "*".to_string()
    } else if v == ROOM as i64 {
        "room".to_string()
    } else {
        v.to_string()
    }
}

/// What a pack must hold to arrive. `bank_when_full`: a full pack is itself not accepted. `anything`: slots no band
/// names are accepted too ([`LoadoutSpec::any`]). `reserve`: pack slots an accepted pack keeps free.
/// `banks_unnamed`: a stop deposits what `anything` accepted, instead of keeping what fits.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LoadoutSpec {
    requirements: Vec<Requirement>,
    pub bank_when_full: bool,
    pub anything: bool,
    pub reserve: i32,
    pub banks_unnamed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ceiling {
    MIN,
    MAX,
}

struct Claim {
    left: Vec<i64>,
    taken: Vec<i64>,
}

fn plus(a: i64, b: i64) -> i64 {
    if a == i64::MAX || b == i64::MAX || a > i64::MAX - b { i64::MAX } else { a + b }
}

fn form_key(id: i32, noted: bool) -> i32 {
    if noted { !id } else { id }
}

fn rank_of(pool: &Pool, item_id: i32) -> i32 {
    pool.items.iter().position(|&m| m == item_id).map_or(-1, |i| i as i32)
}

impl LoadoutSpec {
    /// Merges Item bands over one item in one form into one whose bounds are their sums. Panics for more than one
    /// band claiming the room the rest leave, where Java throws `IllegalArgumentException`.
    pub fn new(
        requirements: Vec<Requirement>,
        bank_when_full: bool,
        anything: bool,
        reserve: i32,
        banks_unnamed: bool,
    ) -> LoadoutSpec {
        let requirements = merge_duplicate_items(requirements);
        let unbounded =
            requirements.iter().filter(|r| matches!(r, Requirement::Pool(p) if p.max == REMAINING) || r.fill()).count();
        assert!(
            unbounded <= 1,
            "at most one band takes the room the rest leave (a REMAINING pool or a fill band) \u{2014} two have no \
             defined split between them; give all but one an explicit max"
        );
        LoadoutSpec { requirements, bank_when_full, anything, reserve, banks_unnamed }
    }

    /// Banking only when a band is violated, and keeping no slots free.
    pub fn of_requirements(requirements: Vec<Requirement>) -> LoadoutSpec {
        LoadoutSpec::new(requirements, false, false, 0, false)
    }

    pub fn of(reqs: Vec<Requirement>) -> LoadoutSpec {
        LoadoutSpec::new(reqs, false, false, 0, false)
    }

    /// The loadout of nothing: a pack holding anything is not accepted and a stop deposits it all.
    pub fn empty() -> LoadoutSpec {
        LoadoutSpec::new(Vec::new(), false, false, 0, false)
    }

    /// The loadout a pack describes: each item it holds, in each form, with its count as the target, no floor, no
    /// ceiling, and worn where it is worn.
    pub fn of_pack(pack: &dyn Inventory) -> LoadoutSpec {
        let mut keys: Vec<i32> = Vec::new();
        let mut items: HashMap<i32, Item> = HashMap::new();
        for s in pack.slots() {
            let key = form_key(s.item, s.noted);
            let prev = items.get(&key);
            let count = prev.map_or(0, |p| p.target) + s.amount as i64;
            let worn = prev.is_some_and(|p| p.worn) || s.equipped;
            if prev.is_none() {
                keys.push(key);
            }
            items.insert(key, Item::noted(s.item, 0, count, i64::MAX, worn, s.noted));
        }
        LoadoutSpec::new(keys.iter().map(|k| Requirement::Item(items[k])).collect(), false, false, 0, false)
    }

    /// The loadout one hop of a trip is taken under: [`LoadoutSpec::of_pack`] of the step's `pack`, with each item's
    /// min raised to what the rest of the trip needs of it, capped at its target and at what `held` holds.
    pub fn of_step(
        pack: &dyn Inventory,
        wears: &BTreeSet<i32>,
        held: &dyn Inventory,
        trip: &LoadoutSpec,
        fares: &HashMap<i32, i64>,
        defs: &ServerData,
    ) -> LoadoutSpec {
        let bare = LoadoutSpec::of_pack(pack);
        let mut out = Vec::with_capacity(bare.requirements.len());
        let mut changed = false;
        for r in &bare.requirements {
            let Requirement::Item(it) = r else { unreachable!("of_pack makes Items") };
            let min = step_floor(it, held, trip, fares);
            let worn = !it.noted && step_worn(it.item, wears, held, defs);
            let same = min == 0 && worn == it.worn;
            changed |= !same;
            out.push(if same { *r_item(r) } else { Item::noted(it.item, min, it.target, it.max, worn, it.noted) });
        }
        if changed {
            LoadoutSpec::new(out.into_iter().map(Requirement::Item).collect(), false, false, 0, false)
        } else {
            bare
        }
    }

    fn item_floor(&self, id: i32, noted: bool) -> i64 {
        let mut floor = 0;
        for r in &self.requirements {
            if let Requirement::Item(it) = r
                && it.item == id
                && it.noted == noted
            {
                floor = floor.max(it.min);
            }
        }
        floor
    }

    /// The loadout that accepts any pack: it claims whatever no band names. Bands added to it are still enforced.
    pub fn any() -> LoadoutSpec {
        LoadoutSpec::new(Vec::new(), false, true, 0, false)
    }

    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }

    /// Whether a stop keeps what no band names, as far as it fits.
    pub fn keeps_unnamed(&self) -> bool {
        self.anything && !self.banks_unnamed
    }

    /// This loadout as a stop leaves the pack: what `banks_unnamed` accepts is deposited there.
    pub fn after_a_bank(&self) -> LoadoutSpec {
        if self.banks_unnamed {
            LoadoutSpec::new(self.requirements.clone(), self.bank_when_full, false, self.reserve, false)
        } else {
            self.clone()
        }
    }

    /// Whether a band names `item`, or `anything` takes it.
    pub fn claims(&self, item: i32) -> bool {
        self.anything || self.named(item)
    }

    /// Whether a band names `item`.
    pub fn named(&self, item: i32) -> bool {
        self.requirements.iter().any(|r| match r {
            Requirement::Item(it) => it.item == item,
            Requirement::Pool(p) => p.items.contains(&item),
        })
    }

    /// Whether `count` of `item` aboard is within what this loadout accepts of that one item.
    pub fn tolerates(&self, item: i32, count: i64, server_data: &ServerData) -> bool {
        let stackable = server_data.is_stackable(item);
        let mut item_named = false;
        let mut cap = 0i64;
        for r in &self.requirements {
            if let Requirement::Item(it) = r
                && it.item == item
            {
                item_named = true;
                cap = plus(cap, it.max);
            }
        }
        let mut item_mins = 0i64;
        for r in &self.requirements {
            if let Requirement::Item(it) = r
                && it.item == item
            {
                item_mins = plus(item_mins, it.min);
            }
        }
        let mut named = item_named;
        for r in &self.requirements {
            if let Requirement::Pool(pool) = r
                && rank_of(pool, item) >= 0
            {
                named = true;
                if stackable {
                    let pool_takes_it = !item_named || (item_mins == 0 && pool.min > 0);
                    cap = if pool_takes_it { i64::MAX } else { cap };
                } else {
                    cap = plus(cap, pool.ceiling(false));
                }
            }
        }
        if named { count <= cap } else { self.anything }
    }

    /// Whether `pack` is accepted: every band within its min and max, every slot claimed, and, when asked for, the
    /// pack not full and `reserve` slots free.
    pub fn satisfied_by(&self, pack: &dyn Inventory) -> bool {
        if self.bank_when_full && pack.is_full() {
            return false;
        }
        if self.reserve > 0 && pack.empty_slots() < self.reserve {
            return false;
        }
        let slots = pack.slots();
        let full = pack.is_full();
        let c = self.claim(slots, Ceiling::MAX, full);
        let mut claimed = self.mins_met(&c);
        for (i, slot) in slots.iter().enumerate() {
            if c.left[i] == 0 {
                continue;
            }
            if !self.anything && !self.names_in_form(slot) {
                return false;
            }
            claimed &= !self.names_in_form(slot);
        }
        // The claim takes slots in a fixed order and can strand one another band wanted.
        claimed || self.assignable(slots, true, full)
    }

    /// Whether every band's min is met by `pack`.
    pub fn mins_met_by(&self, pack: &dyn Inventory) -> bool {
        self.mins_met(&self.claim(pack.slots(), Ceiling::MIN, false)) || self.assignable(pack.slots(), false, false)
    }

    fn assignable(&self, slots: &[InventorySlot], exact: bool, full: bool) -> bool {
        let n = slots.len();
        let mut item_of = vec![-1i32; n];
        let mut load = vec![0i64; self.requirements.len()];
        let mut flow = Vec::with_capacity(n);
        for (i, sl) in slots.iter().enumerate() {
            let mut pooled = false;
            for (r, req) in self.requirements.iter().enumerate() {
                match req {
                    Requirement::Item(it) if it.claims(sl) => item_of[i] = r as i32,
                    Requirement::Pool(pool) if !sl.noted && rank_of(pool, sl.item) >= 0 => pooled = true,
                    _ => {}
                }
            }
            if item_of[i] >= 0 && (!pooled || sl.amount > 1) {
                load[item_of[i] as usize] += sl.amount as i64;
            } else if item_of[i] >= 0 || pooled {
                flow.push(i);
            }
        }
        self.flows(slots, &flow, &item_of, &load, exact, full)
    }

    // A circulation with lower bounds over source -> slot -> band -> sink, each slot one unit: a band's floor is its
    // min less what is already fixed to it, its ceiling its max less that.
    fn flows(
        &self,
        slots: &[InventorySlot],
        flow: &[usize],
        item_of: &[i32],
        load: &[i64],
        exact: bool,
        full: bool,
    ) -> bool {
        let bands = self.requirements.len();
        let u = flow.len();
        let src = 0;
        let snk = 1;
        let slot0 = 2;
        let band0 = slot0 + u;
        let ss = band0 + bands;
        let tt = ss + 1;
        let v = tt + 1;
        let inf = u as i32 + 1;
        let mut cap = vec![vec![0i32; v]; v];
        let mut excess = vec![0i32; v];
        for (k, &i) in flow.iter().enumerate() {
            let sl = &slots[i];
            if exact {
                excess[slot0 + k] += 1;
                excess[src] -= 1;
            } else {
                cap[src][slot0 + k] = 1;
            }
            for r in 0..bands {
                let takes = match &self.requirements[r] {
                    Requirement::Item(_) => item_of[i] == r as i32 && sl.amount == 1,
                    Requirement::Pool(pool) => !sl.noted && rank_of(pool, sl.item) >= 0,
                };
                if takes {
                    cap[slot0 + k][band0 + r] = 1;
                }
            }
        }
        for r in 0..bands {
            let (min, max) = match &self.requirements[r] {
                Requirement::Item(it) => (it.min, it.max),
                Requirement::Pool(p) => (p.min as i64, p.ceiling(full)),
            };
            let lo = 0.max(min - load[r]);
            let hi = if exact { if max == i64::MAX { inf as i64 } else { max - load[r] } } else { inf as i64 };
            if hi < lo {
                return false;
            }
            let floor = lo.min(inf as i64) as i32;
            let ceil = hi.min(inf as i64) as i32;
            excess[snk] += floor;
            excess[band0 + r] -= floor;
            cap[band0 + r][snk] = ceil - floor;
        }
        cap[snk][src] = inf.wrapping_mul(4);
        let mut need = 0;
        for x in 0..ss {
            if excess[x] > 0 {
                cap[ss][x] = excess[x];
                need += excess[x];
            } else if excess[x] < 0 {
                cap[x][tt] = -excess[x];
            }
        }
        max_flow(&mut cap, ss, tt) == need
    }

    fn claim(&self, slots: &[InventorySlot], ceiling: Ceiling, full: bool) -> Claim {
        let n = slots.len();
        let mut left: Vec<i64> = slots.iter().map(|s| s.amount as i64).collect();
        let mut taken = vec![0i64; self.requirements.len()];
        let mut idx = vec![0usize; n];
        let mut rank = vec![0i32; n];
        let passes: &[Ceiling] = if ceiling == Ceiling::MIN { &[Ceiling::MIN] } else { &[Ceiling::MIN, Ceiling::MAX] };
        for &pass in passes {
            for (r, req) in self.requirements.iter().enumerate() {
                let Requirement::Item(item) = req else { continue };
                let cap = if pass == Ceiling::MIN { item.min } else { item.max };
                let mut i = 0;
                while i < n && taken[r] < cap {
                    if left[i] > 0 && item.claims(&slots[i]) {
                        let take = left[i].min(cap - taken[r]);
                        left[i] -= take;
                        taken[r] += take;
                    }
                    i += 1;
                }
            }
            for (r, req) in self.requirements.iter().enumerate() {
                let Requirement::Pool(pool) = req else { continue };
                let cap = if pass == Ceiling::MIN { pool.min as i64 } else { pool.ceiling(full) };
                let mut count = 0;
                for (i, sl) in slots.iter().enumerate() {
                    let rk = if sl.noted || left[i] != sl.amount as i64 { -1 } else { rank_of(pool, sl.item) };
                    if rk >= 0 {
                        idx[count] = i;
                        rank[count] = rk;
                        count += 1;
                    }
                }
                sort_by_rank_then_amount_desc(&mut idx, &mut rank, count, slots);
                let mut k = 0;
                while k < count && taken[r] < cap {
                    left[idx[k]] = 0;
                    taken[r] += 1;
                    k += 1;
                }
            }
        }
        Claim { left, taken }
    }

    fn mins_met(&self, c: &Claim) -> bool {
        self.requirements.iter().enumerate().all(|(r, req)| c.taken[r] >= req.min())
    }

    fn names_in_form(&self, slot: &InventorySlot) -> bool {
        self.requirements.iter().any(|r| match r {
            Requirement::Item(it) => it.claims(slot),
            Requirement::Pool(p) => !slot.noted && rank_of(p, slot.item) >= 0,
        })
    }

    /// Whether `pack` may be left as it is: [`LoadoutSpec::satisfied_by`] the [`LoadoutSpec::reachable`] loadout.
    pub fn accepts(&self, pack: &dyn Inventory, bank: &dyn Bank, server_data: &ServerData) -> bool {
        self.reachable(pack, bank, server_data).satisfied_by(pack)
    }

    /// This loadout with every min lowered to what `pack` and `bank` hold between them, and `reserve` raised by the
    /// slots the shortfall would take. Returns this loadout when nothing is short.
    pub fn reachable(&self, pack: &dyn Inventory, bank: &dyn Bank, server_data: &ServerData) -> LoadoutSpec {
        // One stock for every band, drawn in claim order: the Items' mins, then the pools from what is left.
        let mut stock: HashMap<i32, i64> = HashMap::new();
        let left = |stock: &mut HashMap<i32, i64>, id: i32| -> i64 {
            *stock.entry(id).or_insert_with(|| pack.count_form(NoteForm::BOTH, id) + bank.count(id))
        };
        let mut lowered: Vec<Option<Requirement>> = vec![None; self.requirements.len()];
        let mut touched: HashSet<i32> = HashSet::new();
        let mut changed = false;
        let mut reserved = self.reserve;
        for pass in 0..2 {
            for (idx, r) in self.requirements.iter().enumerate() {
                match r {
                    Requirement::Item(item) if pass == 0 && item.min > 0 => {
                        let id = item.item;
                        let own = left(&mut stock, id);
                        stock.insert(id, 0.max(own - item.min));
                        if own > 0 {
                            touched.insert(id);
                        }
                        if own < item.min {
                            lowered[idx] = Some(Requirement::Item(item.with_band(own, item.target, item.max)));
                            reserved += if item.noted || server_data.is_stackable(id) {
                                if own > 0 { 0 } else { 1 }
                            } else {
                                (item.min - own) as i32
                            };
                            changed = true;
                        }
                    }
                    Requirement::Pool(pool) if pass == 1 && pool.min > 0 => {
                        let mut slots = 0i64;
                        for &m in &pool.items {
                            if slots >= pool.min as i64 {
                                break;
                            }
                            let own = left(&mut stock, m);
                            if own <= 0 {
                                continue;
                            }
                            if server_data.is_stackable(m) {
                                if touched.contains(&m) {
                                    continue;
                                }
                                slots += 1;
                                stock.insert(m, 0);
                            } else {
                                let take = own.min(pool.min as i64 - slots);
                                slots += take;
                                stock.insert(m, own - take);
                            }
                        }
                        if slots < pool.min as i64 {
                            lowered[idx] = Some(Requirement::Pool(pool.with_band(slots as i32, pool.target, pool.max)));
                            reserved += (pool.min as i64 - slots) as i32;
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        if !changed {
            return self.clone();
        }
        let out = self.requirements.iter().zip(lowered).map(|(r, l)| l.unwrap_or_else(|| r.clone())).collect();
        LoadoutSpec::new(out, self.bank_when_full, self.anything, reserved, self.banks_unnamed)
    }

    /// Works out a bank stop from `pack` against `bank`: every band settled to its target as far as stock and the
    /// pack's room allow. In a debug build, panics where the settle breaks its own contract.
    pub fn settle_at<'a>(&self, pack: Pack<'a>, bank: &dyn Bank, server_data: &'a ServerData) -> Settle<'a> {
        self.settle_at_keeping(pack, bank, server_data, 0)
    }

    /// [`LoadoutSpec::settle_at`], leaving at least `keep_free` pack slots empty.
    pub fn settle_at_keeping<'a>(
        &self,
        pack: Pack<'a>,
        bank: &dyn Bank,
        server_data: &'a ServerData,
        keep_free: i32,
    ) -> Settle<'a> {
        let settle = self.settle(pack.clone(), bank, server_data, keep_free);
        // Java checks under assertions, as in its tests; debug builds and tests check here.
        if cfg!(debug_assertions)
            && let Some(broken) = self.settle_violation(&*pack, bank, keep_free, &settle, server_data)
        {
            panic!("settled a stop that breaks its contract: {broken} \u{2014} {self} over {:?}", pack.slots());
        }
        settle
    }

    /// [`LoadoutSpec::settle_at`] without its contract check.
    pub fn settle<'a>(
        &self,
        pack: Pack<'a>,
        bank: &dyn Bank,
        server_data: &'a ServerData,
        keep_free: i32,
    ) -> Settle<'a> {
        let mut stop = Stop::new(self, &*pack, bank, server_data, keep_free);
        // Items settle first, then bounded pools, so a pool naming an Item's item fills from what the Item leaves.
        for (idx, r) in self.requirements.iter().enumerate() {
            if let Requirement::Item(item) = r {
                if item.fill {
                    stop.hold_fill(item);
                } else {
                    stop.settle_item(idx, item);
                }
            }
        }
        for (idx, r) in self.requirements.iter().enumerate() {
            if let Requirement::Pool(pool) = r
                && !pool.unbounded()
                && !pool.fill
            {
                stop.settle_pool(idx, pool);
            }
        }
        for (idx, r) in self.requirements.iter().enumerate() {
            match r {
                Requirement::Pool(pool) if pool.unbounded() || pool.fill => stop.settle_pool(idx, pool),
                Requirement::Item(item) if item.fill => stop.settle_item(idx, item),
                _ => {}
            }
        }
        stop.take_wear_room();
        stop.keep_unnamed();
        stop.trim_withdrawals();
        stop.yield_held();
        let satisfiable = stop.satisfiable && stop.fits();
        let Stop { finals, equip, .. } = stop;
        build(pack, finals, equip, server_data, satisfiable)
    }

    /// The first way `settle` breaks its own contract, or none.
    pub fn settle_violation(
        &self,
        pack: &dyn Inventory,
        bank: &dyn Bank,
        keep_free: i32,
        settle: &Settle<'_>,
        server_data: &ServerData,
    ) -> Option<String> {
        for sl in pack.slots() {
            if !sl.noted && sl.amount > 1 && !server_data.is_stackable(sl.item) {
                return Some(format!(
                    "the pack holds {} {} in one slot, which does not stack",
                    sl.amount,
                    item_constant(sl.item)
                ));
            }
        }
        let left = &*settle.projected;
        for &w in settle.manifest.withdraw.keys() {
            let drawn = left.count_form(NoteForm::BOTH, w) - pack.count_form(NoteForm::BOTH, w);
            if drawn > bank.count(w) {
                return Some(format!("withdraws {drawn} {}, the bank holds {}", item_constant(w), bank.count(w)));
            }
        }
        for &e in &settle.manifest.equip {
            if left.count_form(NoteForm::UNNOTED, e) < 1 {
                return Some(format!("wears {}, which the pack does not end with", item_constant(e)));
            }
        }
        if !settle.satisfiable {
            return None;
        }
        let asked = self.reserve.max(keep_free);
        if left.empty_slots() < asked {
            return Some(format!("leaves {} slots free, {asked} asked", left.empty_slots()));
        }
        if !self.satisfied_by(left) {
            return Some(format!("leaves {:?}, which it refuses", left.slots()));
        }
        None
    }

    // Per form key, what the stop may deposit of an item in one form for a band to withdraw in the other, marking
    // those slots claimed. None on a world without notes.
    fn converted_forms(
        &self,
        slots: &[InventorySlot],
        claimed: &mut [bool],
        converted_slot: &mut [bool],
    ) -> Option<HashMap<i32, i64>> {
        let mut forms = slots.iter().any(|s| s.noted);
        forms |= self.requirements.iter().any(|r| matches!(r, Requirement::Item(it) if it.noted));
        if !forms {
            return None;
        }
        let mut converted = HashMap::new();
        for (i, sl) in slots.iter().enumerate() {
            let id = sl.item;
            let converts = if sl.noted {
                !self.band_for(id, true) && (self.band_for(id, false) || self.pooled(id))
            } else {
                self.band_for(id, true) && !self.band_for(id, false) && !self.pooled(id)
            };
            if !claimed[i] && !sl.equipped && converts {
                claimed[i] = true;
                converted_slot[i] = true;
                *converted.entry(form_key(id, !sl.noted)).or_insert(0) += sl.amount as i64;
            }
        }
        Some(converted)
    }

    fn pool_floors(&self, id: i32, pack: &dyn Inventory, bank: &dyn Bank, server_data: &ServerData) -> i64 {
        let mut floors = 0;
        for r in &self.requirements {
            if let Requirement::Pool(pool) = r
                && pool.min > 0
                && rank_of(pool, id) >= 0
            {
                let mut others = 0i64;
                for &m in &pool.items {
                    if m == id {
                        continue;
                    }
                    let own = pack.count_form(NoteForm::BOTH, m) + bank.count(m);
                    let item_targets = self.item_targets(m);
                    if server_data.is_stackable(m) {
                        others += if own > 0 && item_targets == 0 && !self.item_names(m) { 1 } else { 0 };
                    } else {
                        others += 0.max(own - item_targets);
                    }
                }
                floors += 0.max(pool.min as i64 - others);
            }
        }
        floors
    }

    fn other_form_mins(&self, id: i32, noted: bool) -> i64 {
        let mut sum = 0;
        for r in &self.requirements {
            if let Requirement::Item(it) = r
                && it.noted != noted
                && it.item == id
            {
                sum = plus(sum, it.min);
            }
        }
        sum
    }

    fn item_targets(&self, id: i32) -> i64 {
        let mut sum = 0;
        for r in &self.requirements {
            if let Requirement::Item(it) = r
                && !it.noted
                && it.item == id
            {
                sum = plus(sum, it.target);
            }
        }
        sum
    }

    fn item_names(&self, id: i32) -> bool {
        self.requirements.iter().any(|r| matches!(r, Requirement::Item(it) if !it.noted && it.item == id))
    }

    fn pooled(&self, id: i32) -> bool {
        self.requirements.iter().any(|r| matches!(r, Requirement::Pool(p) if rank_of(p, id) >= 0))
    }

    fn band_for(&self, id: i32, noted: bool) -> bool {
        self.requirements.iter().any(|r| matches!(r, Requirement::Item(it) if it.item == id && it.noted == noted))
    }

    /// A hash of the bands in declaration order, for cache keys; equal loadouts hash equal.
    pub fn fingerprint(&self) -> i64 {
        let mut h = 0xcbf29ce484222325u64 as i64;
        h = fnv(h, self.bank_when_full as i64);
        h = fnv(h, self.anything as i64);
        h = fnv(h, self.reserve as i64);
        for r in &self.requirements {
            match r {
                Requirement::Item(i) => {
                    h = fnv(h, 1);
                    h = fnv(h, i.item as i64);
                    h = fnv(h, i.min);
                    h = fnv(h, if i.fill { -1 } else { i.target });
                    h = fnv(h, i.max);
                    h = fnv(h, i.worn as i64);
                    if i.noted {
                        h = fnv(h, 3);
                    }
                }
                Requirement::Pool(p) => {
                    h = fnv(h, 2);
                    for &id in &p.items {
                        h = fnv(h, id as i64);
                    }
                    h = fnv(h, p.min as i64);
                    h = fnv(h, if p.fill { -1 } else { p.target as i64 });
                    h = fnv(h, p.max as i64);
                }
            }
        }
        if self.banks_unnamed { fnv(h, 4) } else { h }
    }
}

/// An item as Java's `ItemId` prints: its constant's name.
fn item_constant(id: i32) -> String {
    item_id::name_by_id(id).map_or_else(|| id.to_string(), str::to_string)
}

fn r_item(r: &Requirement) -> &Item {
    match r {
        Requirement::Item(i) => i,
        Requirement::Pool(_) => unreachable!("of_pack makes Items"),
    }
}

impl fmt::Display for LoadoutSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("loadout[")?;
        for (i, r) in self.requirements.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{r}")?;
        }
        f.write_str("]")?;
        if self.anything {
            f.write_str(if self.banks_unnamed { "+anythingTillABank" } else { "+anything" })?;
        }
        if self.bank_when_full {
            f.write_str("+bankWhenFull")?;
        }
        if self.reserve > 0 {
            write!(f, "+reserve{}", self.reserve)?;
        }
        Ok(())
    }
}

fn merge_duplicate_items(requirements: Vec<Requirement>) -> Vec<Requirement> {
    let mut first_index: HashMap<i32, usize> = HashMap::new();
    let mut out: Vec<Requirement> = Vec::with_capacity(requirements.len());
    for r in requirements {
        if let Requirement::Item(it) = &r {
            let key = form_key(it.item, it.noted);
            if let Some(&at) = first_index.get(&key) {
                let Requirement::Item(prev) = &out[at] else { unreachable!("an Item's index") };
                out[at] = Requirement::Item(Item::full(
                    prev.item,
                    plus(prev.min, it.min),
                    plus(prev.target, it.target),
                    plus(prev.max, it.max),
                    prev.worn || it.worn,
                    prev.noted,
                    prev.fill || it.fill,
                ));
                continue;
            }
            first_index.insert(key, out.len());
        }
        out.push(r);
    }
    out
}

fn step_floor(it: &Item, held: &dyn Inventory, trip: &LoadoutSpec, fares: &HashMap<i32, i64>) -> i64 {
    let need =
        trip.item_floor(it.item, it.noted) + if it.noted { 0 } else { fares.get(&it.item).copied().unwrap_or(0) };
    it.target.min(it.held(held)).min(need)
}

fn step_worn(id: i32, wears: &BTreeSet<i32>, held: &dyn Inventory, defs: &ServerData) -> bool {
    if wears.contains(&id) {
        return true;
    }
    if !held.is_equipped(id) {
        return false;
    }
    !wears.iter().any(|&gate| held.count(gate) > 0 && defs.displaces(gate, id))
}

fn max_flow(cap: &mut [Vec<i32>], s: usize, t: usize) -> i32 {
    let v = cap.len();
    let mut total = 0;
    let mut prev = vec![-1i32; v];
    let mut queue = vec![0usize; v];
    loop {
        prev.fill(-1);
        prev[s] = s as i32;
        let mut head = 0;
        let mut tail = 0;
        queue[tail] = s;
        tail += 1;
        while head < tail && prev[t] < 0 {
            let x = queue[head];
            head += 1;
            for y in 0..v {
                if prev[y] < 0 && cap[x][y] > 0 {
                    prev[y] = x as i32;
                    queue[tail] = y;
                    tail += 1;
                }
            }
        }
        if prev[t] < 0 {
            return total;
        }
        let mut push = i32::MAX;
        let mut y = t;
        while y != s {
            push = push.min(cap[prev[y] as usize][y]);
            y = prev[y] as usize;
        }
        let mut y = t;
        while y != s {
            let p = prev[y] as usize;
            cap[p][y] -= push;
            cap[y][p] += push;
            y = p;
        }
        total += push;
    }
}

fn sort_by_amount_desc(idx: &mut [usize], count: usize, slots: &[InventorySlot]) {
    for i in 1..count {
        let v = idx[i];
        let amt = slots[v].amount;
        let mut j = i as isize - 1;
        while j >= 0 && slots[idx[j as usize]].amount < amt {
            idx[(j + 1) as usize] = idx[j as usize];
            j -= 1;
        }
        idx[(j + 1) as usize] = v;
    }
}

fn sort_by_rank_then_amount_desc(idx: &mut [usize], rank: &mut [i32], count: usize, slots: &[InventorySlot]) {
    for i in 1..count {
        let vi = idx[i];
        let vr = rank[i];
        let amt = slots[vi].amount;
        let mut j = i as isize - 1;
        while j >= 0 && (rank[j as usize] > vr || (rank[j as usize] == vr && slots[idx[j as usize]].amount < amt)) {
            idx[(j + 1) as usize] = idx[j as usize];
            rank[(j + 1) as usize] = rank[j as usize];
            j -= 1;
        }
        idx[(j + 1) as usize] = vi;
        rank[(j + 1) as usize] = vr;
    }
}

fn fnv(mut h: i64, v: i64) -> i64 {
    for i in 0..8 {
        h = (h ^ (((v as u64) >> (i * 8)) as i64 & 0xFF)).wrapping_mul(0x100000001b3);
    }
    h
}

fn keeps_any(keep: &[bool], slots: &[InventorySlot], id: i32) -> bool {
    slots.iter().enumerate().any(|(i, s)| keep[i] && s.item == id)
}

fn build<'a>(
    pack: Pack<'a>,
    mut finals: Finals,
    equip: Vec<i32>,
    server_data: &'a ServerData,
    satisfiable: bool,
) -> Settle<'a> {
    for sl in pack.slots() {
        finals.touch(form_key(sl.item, sl.noted));
    }
    let mut manifest = Manifest::default();
    for i in 0..finals.size() {
        let key = finals.id(i);
        if key < 0 && finals.has(!key) {
            continue;
        }
        let id = if key < 0 { !key } else { key };
        let end = finals.of(id);
        let live = pack.count_form(NoteForm::UNNOTED, id);
        if end != live {
            if end > live {
                manifest.withdraw.insert(id, end);
            } else {
                manifest.deposit.insert(id, end);
            }
        }
        let noted_end = finals.of(!id);
        if noted_end != pack.count_form(NoteForm::NOTED, id) {
            manifest.notes.insert(id, noted_end);
        }
    }
    // A band trimmed to none is not put on.
    for e in equip {
        if finals.of(e) > 0 {
            manifest.equip.insert(e);
        }
    }
    let projected = packs::apply(pack, &manifest, server_data);
    Settle { satisfiable, manifest, projected }
}

/// What a stop did to one band, in the band's units; a pool's withdrawals are rows of the stop's.
#[derive(Clone, Default)]
struct Band {
    drawn: i64,
    fin: i64,
    draw_slots: i32,
    off_pack: i32,
    fill: i32,
    rows_from: usize,
    rows_to: usize,
    trimmed: i64,
}

#[derive(Default)]
struct Finals {
    ids: Vec<i32>,
    counts: Vec<i64>,
}

impl Finals {
    fn index_of(&self, id: i32) -> Option<usize> {
        self.ids.iter().position(|&x| x == id)
    }

    fn intern(&mut self, id: i32) -> usize {
        if let Some(at) = self.index_of(id) {
            return at;
        }
        self.ids.push(id);
        self.counts.push(0);
        self.ids.len() - 1
    }

    fn add(&mut self, id: i32, count: i64) {
        let at = self.intern(id);
        self.counts[at] += count;
    }

    fn touch(&mut self, id: i32) {
        self.intern(id);
    }

    fn of(&self, id: i32) -> i64 {
        self.index_of(id).map_or(0, |at| self.counts[at])
    }

    fn has(&self, id: i32) -> bool {
        self.index_of(id).is_some()
    }

    fn size(&self) -> usize {
        self.ids.len()
    }

    fn id(&self, i: usize) -> i32 {
        self.ids[i]
    }
}

#[derive(Default)]
struct Withdrawals {
    ids: Vec<i32>,
    amounts: Vec<i64>,
}

impl Withdrawals {
    fn add(&mut self, id: i32, amount: i64) {
        self.ids.push(id);
        self.amounts.push(amount);
    }

    fn holds(&self, id: i32) -> bool {
        self.ids.contains(&id)
    }

    /// What the rows draw of `id` from the bank, in either form.
    fn drawn(&self, id: i32) -> i64 {
        self.ids.iter().zip(&self.amounts).filter(|(x, _)| **x == id || **x == !id).map(|(_, a)| a).sum()
    }

    fn size(&self) -> usize {
        self.ids.len()
    }

    fn id(&self, row: usize) -> i32 {
        self.ids[row]
    }

    fn amount(&self, row: usize) -> i64 {
        self.amounts[row]
    }
}

/// One stop being worked out: what each slot and band keeps and draws, and the pack slots planned.
struct Stop<'s> {
    spec: &'s LoadoutSpec,
    slots: &'s [InventorySlot],
    finals: Finals,
    equip: Vec<i32>,
    // Per put-on, the pack slots its band already gave back for the copy leaving the pack.
    off_pack_credit: HashMap<i32, i32>,
    // The put-ons that come from the bank, so through a free pack slot.
    worn_from_bank: Vec<i32>,
    satisfiable: bool,
    pack: &'s dyn Inventory,
    bank: &'s dyn Bank,
    defs: &'s ServerData,
    n: usize,
    // Under bank_when_full a full pack is not accepted, so with no slot kept free the bands and the catch-all stop
    // one short of full.
    room: i32,
    claimed: Vec<bool>,
    keep: Vec<bool>,
    kept_by_pool: Vec<usize>,
    bands: Vec<Band>,
    wd: Withdrawals,
    converted: Option<HashMap<i32, i64>>,
    converted_slot: Vec<bool>,
    scratch: Vec<usize>,
    rank: Vec<i32>,
    // The order bands give way in: a fill band first, then the last declared.
    give_way: Vec<usize>,
    // The fill Item's own copies, held for it from the Items pass on.
    fill_held: Vec<bool>,
    planned: i32,
}

impl<'s> Stop<'s> {
    fn new(
        spec: &'s LoadoutSpec,
        pack: &'s dyn Inventory,
        bank: &'s dyn Bank,
        defs: &'s ServerData,
        keep_free: i32,
    ) -> Stop<'s> {
        let slots = pack.slots();
        let n = slots.len();
        // The reserve is wanted on arrival and the kept room on the way, so the same slots serve both.
        let capacity = pack.capacity() - spec.reserve.max(keep_free);
        let room = if spec.bank_when_full && spec.reserve.max(keep_free) == 0 { capacity - 1 } else { capacity };
        let mut claimed = vec![false; n];
        let mut converted_slot = vec![false; n];
        let converted = spec.converted_forms(slots, &mut claimed, &mut converted_slot);
        let mut give_way = Vec::with_capacity(spec.requirements.len());
        for (idx, r) in spec.requirements.iter().enumerate() {
            if r.fill() {
                give_way.push(idx);
            }
        }
        for idx in (0..spec.requirements.len()).rev() {
            if !spec.requirements[idx].fill() {
                give_way.push(idx);
            }
        }
        Stop {
            spec,
            slots,
            finals: Finals::default(),
            equip: Vec::new(),
            off_pack_credit: HashMap::new(),
            worn_from_bank: Vec::new(),
            satisfiable: true,
            pack,
            bank,
            defs,
            n,
            room,
            claimed,
            keep: vec![false; n],
            kept_by_pool: vec![0; n],
            bands: vec![Band::default(); spec.requirements.len()],
            wd: Withdrawals::default(),
            converted,
            converted_slot,
            scratch: vec![0; n],
            rank: vec![0; n],
            give_way,
            fill_held: vec![false; n],
            planned: 0,
        }
    }

    fn converted_of(&self, key: i32) -> i64 {
        self.converted.as_ref().map_or(0, |c| c.get(&key).copied().unwrap_or(0))
    }

    /// What a fill band settles to: the room the bands before it leave, within its min and max.
    fn fill_to(&self, min: i64, max: i64) -> i64 {
        min.max(max.min((self.room - self.planned) as i64))
    }

    fn fits(&self) -> bool {
        self.planned <= self.room
    }

    /// Holds a fill Item's copies for it before the pools settle, bar what a pool naming the item, or a band over it
    /// in the other form, needs of them for its min.
    fn hold_fill(&mut self, item: &Item) {
        let id = item.item;
        let stacks = item.noted || self.defs.is_stackable(id);
        let mut have = 0i64;
        let mut mine_count = 0;
        for i in 0..self.n {
            if !self.claimed[i] && item.claims(&self.slots[i]) {
                self.scratch[mine_count] = i;
                mine_count += 1;
                have += self.slots[i].amount as i64;
            }
        }
        sort_by_amount_desc(&mut self.scratch, mine_count, self.slots);
        let hold = have
            - ((if stacks { 0 } else { self.spec.pool_floors(id, self.pack, self.bank, self.defs) })
                + self.spec.other_form_mins(id, item.noted));
        let mut held = 0i64;
        let mut k = 0;
        while k < mine_count && held < hold {
            let i = self.scratch[k];
            let amt = self.slots[i].amount as i64;
            if held + amt <= hold || stacks {
                // Kept as far as a pool can tell, so none draws a stack onto it; settle_item decides.
                self.claimed[i] = true;
                self.keep[i] = true;
                self.fill_held[i] = true;
                held += amt;
            }
            k += 1;
        }
    }

    fn settle_item(&mut self, idx: usize, item: &Item) {
        let id = item.item;
        let key = form_key(id, item.noted);
        let stacks = item.noted || self.defs.is_stackable(id);
        let mut have = 0i64;
        let mut mine_count = 0;
        for i in 0..self.n {
            if (!self.claimed[i] || self.fill_held[i]) && item.claims(&self.slots[i]) {
                self.keep[i] = false;
                self.scratch[mine_count] = i;
                mine_count += 1;
                have += self.slots[i].amount as i64;
            }
        }
        sort_by_amount_desc(&mut self.scratch, mine_count, self.slots);

        let banked = self.bank.count(id) - self.wd.drawn(id) + self.converted_of(key);
        let supply = have + banked;
        // What a pool naming this item, or a band over it in the other form, still needs for its min is left to it;
        // a fill band left it when it held its copies.
        let for_others = if item.fill {
            0
        } else {
            (if stacks { 0 } else { self.spec.pool_floors(id, self.pack, self.bank, self.defs) })
                + self.spec.other_form_mins(id, item.noted)
        };
        let target = if !item.fill {
            item.target
        } else if stacks {
            item.max
        } else {
            self.fill_to(item.min, item.max)
        };
        let mut fin = target.min(item.min.min(supply).max(supply - for_others));
        if fin < item.min {
            self.satisfiable = false;
            fin = item.max.min(have + banked);
        }

        let mut kept = 0i64;
        let mut kept_slots = 0i32;
        let mut k = 0;
        while k < mine_count && kept < fin {
            let i = self.scratch[k];
            let amt = self.slots[i].amount as i64;
            if kept + amt <= fin {
                self.keep[i] = true;
                self.claimed[i] = true;
                kept += amt;
                kept_slots += self.pack.takes_pack_slot(&self.slots[i]) as i32;
            } else if stacks {
                self.keep[i] = true;
                self.claimed[i] = true;
                kept = fin;
                kept_slots += self.pack.takes_pack_slot(&self.slots[i]) as i32;
            }
            k += 1;
        }
        // Added to what a pool drew of the item, which only a fill band settles after.
        self.finals.add(key, fin);
        let withdrawn = fin - kept;
        let mut slots_taken = kept_slots;
        if withdrawn > 0 {
            let cost = if stacks { if kept_slots > 0 { 0 } else { 1 } } else { withdrawn as i32 };
            self.wd.add(key, withdrawn);
            slots_taken += cost;
            self.bands[idx].drawn = withdrawn;
            self.bands[idx].draw_slots = cost;
        }
        self.bands[idx].fin = fin;

        let mut put_on = false;
        if item.worn && fin >= 1 {
            let already_worn = (0..mine_count).any(|k| self.slots[self.scratch[k]].equipped);
            if !already_worn {
                if !self.equip.contains(&id) {
                    self.equip.push(id);
                }
                put_on = true;
            }
        }
        // With an equipment tab the copy put on leaves the pack, a stack whole (Equipment.java:415).
        if put_on && self.pack.worn_off_pack() && !item.noted {
            let band = &mut self.bands[idx];
            band.off_pack = if stacks { slots_taken } else { 1.min(slots_taken) };
            if stacks {
                band.draw_slots = 0;
            }
            slots_taken -= band.off_pack;
            self.off_pack_credit.insert(id, band.off_pack);
            if kept == 0 && !self.worn_from_bank.contains(&id) {
                self.worn_from_bank.push(id);
            }
        }
        self.planned += slots_taken;
    }

    fn settle_pool(&mut self, idx: usize, pool: &Pool) {
        let mut cand_count = 0;
        for i in 0..self.n {
            let rk = if self.claimed[i] || self.slots[i].noted { -1 } else { rank_of(pool, self.slots[i].item) };
            if rk >= 0 {
                self.claimed[i] = true;
                self.scratch[cand_count] = i;
                self.rank[cand_count] = rk;
                cand_count += 1;
            }
        }
        sort_by_rank_then_amount_desc(&mut self.scratch, &mut self.rank, cand_count, self.slots);

        let target = if pool.fill {
            self.fill_to(pool.min as i64, pool.max as i64) as i32
        } else if pool.unbounded() {
            (cand_count as i32).min(0.max(self.room - self.planned))
        } else {
            pool.target
        };
        let mut fill = 0i32;
        let mut off_pack = 0i32;
        let mut cursor = 0;
        self.bands[idx].rows_from = self.wd.size();
        let mut rk = 0;
        while rk < pool.items.len() && fill < target {
            let id = pool.items[rk];
            while cursor < cand_count && self.rank[cursor] == rk as i32 && fill < target {
                let sl = self.scratch[cursor];
                self.keep[sl] = true;
                self.kept_by_pool[sl] = idx + 1;
                self.finals.add(self.slots[sl].item, self.slots[sl].amount as i64);
                fill += 1;
                off_pack += if self.pack.takes_pack_slot(&self.slots[sl]) { 0 } else { 1 };
                cursor += 1;
            }
            let avail = self.bank.count(id) - self.wd.drawn(id) + self.converted_of(id);
            if avail <= 0 || fill >= target {
                rk += 1;
                continue;
            }
            if self.defs.is_stackable(id) {
                if !self.wd.holds(id) && !keeps_any(&self.keep, self.slots, id) {
                    self.wd.add(id, avail);
                    self.finals.add(id, avail);
                    fill += 1;
                }
            } else {
                let take = avail.min((target - fill) as i64);
                self.wd.add(id, take);
                self.finals.add(id, take);
                fill += take as i32;
            }
            rk += 1;
        }
        if fill < pool.min {
            self.satisfiable = false;
        }
        self.bands[idx].rows_to = self.wd.size();
        self.bands[idx].fill = fill;
        self.planned += fill - off_pack;
    }

    // With an equipment tab, a wear moves what it displaces into the pack, and the server refuses it without room
    // for them, so their room is taken before the catch-all's (Equipment.java:393 at df86308af). A put-on from the
    // bank passes through a free pack slot, so the stop keeps one, unless the only such put-on displaces gear into
    // the slot it held.
    fn take_wear_room(&mut self) {
        let mut displaces_into_its_slot = false;
        for &put in &self.equip {
            let mut displaced = 0;
            for i in 0..self.n {
                let sl = &self.slots[i];
                let stays =
                    self.keep[i] || (self.spec.keeps_unnamed() && !self.claimed[i] && !self.spec.names_in_form(sl));
                if stays && !self.pack.takes_pack_slot(sl) && self.defs.displaces(put, sl.item) {
                    displaced += 1;
                }
            }
            let credited = if self.off_pack_credit.get(&put).copied().unwrap_or(0) > 0 { 1 } else { 0 };
            self.planned += 0.max(displaced - (1 - credited));
            displaces_into_its_slot |= displaced > 0 && self.worn_from_bank.contains(&put);
        }
        if self.worn_from_bank.len() > 1 || (self.worn_from_bank.len() == 1 && !displaces_into_its_slot) {
            self.room = self.room.min(self.pack.capacity() - 1);
        }
    }

    // The catch-all keeps only what fits beside the bands, and nothing when a full pack under bank_when_full is why
    // the stop is made; what it does not keep is deposited.
    fn keep_unnamed(&mut self) {
        if !self.spec.keeps_unnamed() {
            return;
        }
        let freeing_slots = self.spec.bank_when_full && self.pack.is_full();
        for i in 0..self.n {
            let sl = self.slots[i];
            let costs = self.pack.takes_pack_slot(&sl);
            if !self.converted_slot[i] || !sl.noted || (costs && (freeing_slots || self.planned >= self.room)) {
                continue;
            }
            // Only the notes a band draws, past the bank's own stock, come back out as the item; the catch-all
            // keeps the rest as notes.
            let id = sl.item;
            let used = (sl.amount as i64).min(0.max(self.wd.drawn(id) - self.bank.count(id)));
            if used < sl.amount as i64 {
                self.finals.add(form_key(id, true), sl.amount as i64 - used);
                self.planned += costs as i32;
            }
        }
        for i in 0..self.n {
            if !self.claimed[i] {
                self.claimed[i] = true;
                let sl = self.slots[i];
                let costs = self.pack.takes_pack_slot(&sl);
                if self.spec.names_in_form(&sl) || (costs && (freeing_slots || self.planned >= self.room)) {
                    continue;
                }
                self.keep[i] = true;
                self.finals.add(form_key(sl.item, sl.noted), sl.amount as i64);
                self.planned += costs as i32;
            }
        }
    }

    // Over the pack: withdrawals give way, a fill band first, then the last declared, never below a min.
    fn trim_withdrawals(&mut self) {
        let mut k = 0;
        while k < self.give_way.len() && self.planned > self.room {
            let idx = self.give_way[k];
            k += 1;
            match &self.spec.requirements[idx] {
                Requirement::Pool(pool) => {
                    let band = &mut self.bands[idx];
                    let mut row = band.rows_to as isize - 1;
                    while row >= band.rows_from as isize && self.planned > self.room {
                        let give =
                            (band.fill as i64 - band.trimmed - pool.min as i64).min((self.planned - self.room) as i64);
                        if give <= 0 {
                            break;
                        }
                        let id = self.wd.id(row as usize);
                        let stack = self.defs.is_stackable(id);
                        let cut =
                            if stack { self.wd.amount(row as usize) } else { give.min(self.wd.amount(row as usize)) };
                        let freed = if stack { 1 } else { cut as i32 };
                        self.finals.add(id, -cut);
                        band.trimmed += freed as i64;
                        self.planned -= freed;
                        row -= 1;
                    }
                }
                Requirement::Item(item) => {
                    let band = &mut self.bands[idx];
                    if band.drawn <= 0 {
                        continue;
                    }
                    let id = item.item;
                    let key = form_key(id, item.noted);
                    // The copy put on takes no pack slot, so cutting it frees none.
                    let floor = item.min.max(band.fin - band.drawn).max(if band.off_pack > 0 { 1 } else { 0 });
                    if item.noted || self.defs.is_stackable(id) {
                        if band.draw_slots == 1 && floor == 0 {
                            self.finals.add(key, -band.drawn);
                            band.trimmed = band.drawn;
                            self.planned -= 1;
                        }
                        continue;
                    }
                    let cut = (band.fin - floor).min((self.planned - self.room) as i64);
                    if cut > 0 {
                        self.finals.add(id, -cut);
                        band.trimmed = cut;
                        self.planned -= cut as i32;
                    }
                }
            }
        }
    }

    // Still over the room: held items above a min give way too, onto stacks the bank holds before new ones. Never
    // part of a stack, which frees no slot, nor a worn band, since depositing an item takes off a worn copy
    // (Inventory.java:314 at df86308af).
    fn yield_held(&mut self) {
        // The bank's room for new stacks: its free slots, plus one per withdrawal that empties a stack, less one per
        // item deposited that it holds none of (Bank.java:200 at df86308af).
        let mut opened: HashSet<i32> = HashSet::new();
        let mut new_stacks = self.bank.empty_slots();
        let mut emptied: HashSet<i32> = HashSet::new();
        for row in 0..self.wd.size() {
            let key = self.wd.id(row);
            let id = if key < 0 { !key } else { key };
            let has = self.bank.count(id);
            let drawn_now = self.finals.of(id) + self.finals.of(!id) - self.pack.count_form(NoteForm::BOTH, id);
            if has > 0 && drawn_now >= has && emptied.insert(id) {
                new_stacks += 1;
            }
        }
        let mut held: HashMap<i32, i64> = HashMap::new();
        for sl in self.slots {
            *held.entry(form_key(sl.item, sl.noted)).or_insert(0) += sl.amount as i64;
        }
        for (&key, &count) in &held {
            let id = if key < 0 { !key } else { key };
            if count > self.finals.of(key) && self.bank.count(id) <= 0 && opened.insert(id) {
                new_stacks -= 1;
            }
        }
        let mut yielded = vec![false; self.n];
        let mut pass = 0;
        while pass < 2 && self.planned > self.room {
            let new_ok = pass == 1;
            pass += 1;
            let mut k = 0;
            while k < self.give_way.len() && self.planned > self.room {
                let idx = self.give_way[k];
                k += 1;
                match &self.spec.requirements[idx] {
                    Requirement::Pool(pool) => {
                        let mut rk = pool.items.len() as isize - 1;
                        while rk >= 0 && self.planned > self.room {
                            let id = pool.items[rk as usize];
                            rk -= 1;
                            if self.defs.is_stackable(id)
                                || !(self.bank.count(id) > 0 || (new_ok && (opened.contains(&id) || new_stacks > 0)))
                            {
                                continue;
                            }
                            let mut i = 0;
                            while i < self.n
                                && self.planned > self.room
                                && self.bands[idx].fill as i64 - self.bands[idx].trimmed > pool.min as i64
                            {
                                let sl = self.slots[i];
                                if self.kept_by_pool[i] == idx + 1
                                    && !yielded[i]
                                    && sl.item == id
                                    && !sl.equipped
                                    && self.pack.takes_pack_slot(&sl)
                                {
                                    if self.bank.count(id) <= 0 && opened.insert(id) {
                                        new_stacks -= 1;
                                    }
                                    yielded[i] = true;
                                    self.finals.add(id, -(sl.amount as i64));
                                    self.bands[idx].trimmed += 1;
                                    self.planned -= 1;
                                }
                                i += 1;
                            }
                        }
                    }
                    Requirement::Item(item) => {
                        if item.worn || item.noted {
                            continue;
                        }
                        let id = item.item;
                        if self.defs.is_stackable(id)
                            || !(self.bank.count(id) > 0 || (new_ok && (opened.contains(&id) || new_stacks > 0)))
                        {
                            continue;
                        }
                        let band = &mut self.bands[idx];
                        let cut = (band.fin - band.trimmed - item.min).min((self.planned - self.room) as i64);
                        if cut > 0 {
                            if self.bank.count(id) <= 0 && opened.insert(id) {
                                new_stacks -= 1;
                            }
                            self.finals.add(id, -cut);
                            band.trimmed += cut;
                            self.planned -= cut as i32;
                        }
                    }
                }
            }
        }
    }
}
