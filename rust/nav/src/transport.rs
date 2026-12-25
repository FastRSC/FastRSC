//! `openrsc.nav.Transport`: a way across the map that is not a walk.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;

use fastrsc_account_data::container::Inventory;
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::defs::ItemDefs;
use fastrsc_game_data::geometry::{Point, TeleportRegion};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::charge::Charge;
use crate::eligibility::eligibility_inputs::{EligibilityInputs, Kind};
use crate::eligibility::prereq::Prereq;
use crate::eligibility::route_context::RouteContext;
use crate::nav_policy::NavPolicy;
use crate::transports::engage_spec::{Boundary, EngageSpec};

/// `count` of what `id` names, taken by one use: an item id, or a [`Charge`]'s negative [`Charge::id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Consumed {
    pub id: i32,
    pub count: i64,
}

impl Consumed {
    pub fn new(id: i32, count: i64) -> Consumed {
        Consumed { id, count }
    }

    pub fn of_charge(charge: Charge, count: i64) -> Consumed {
        Consumed { id: charge.id(), count }
    }

    /// The item it takes, or none for a charge.
    pub fn item(&self) -> Option<i32> {
        if self.id >= 0 && item_id::name_by_id(self.id).is_some() { Some(self.id) } else { None }
    }

    /// The charge it takes, or none for an item.
    pub fn charge(&self) -> Option<Charge> {
        Charge::of(self.id)
    }
}

impl fmt::Display for Consumed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.charge() {
            Some(c) => write!(f, "Consumed[charge={c:?}, count={}]", self.count),
            None => {
                let item = self.item().and_then(item_id::name_by_id).unwrap_or("null");
                write!(f, "Consumed[item={item}, count={}]", self.count)
            }
        }
    }
}

/// One clause of a fare: `spent` whenever `when` holds for the account. A fare's clauses add up. `when` reads the
/// account alone, never the caller's policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fare {
    pub when: Prereq,
    pub spent: Consumed,
}

impl Fare {
    pub fn new(when: Prereq, spent: Consumed) -> Fare {
        for f in when.facts() {
            if f.kind == Kind::TELEPORT_SPELLS_ALLOWED || f.kind == Kind::TELEPORT_JEWELLERY_ALLOWED {
                panic!("a fare reads the account, not the policy: {f}");
            }
        }
        Fare { when, spent }
    }

    /// `spent` on every use.
    pub fn always(spent: Consumed) -> Fare {
        Fare::new(Prereq::always(), spent)
    }

    /// Each of `spent` on every use.
    pub fn always_each(spent: &[Consumed]) -> Vec<Fare> {
        spent.iter().map(|&c| Fare::always(c)).collect()
    }
}

/// `instanceof` for a transport: its concrete type.
pub trait AsAny: Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any> AsAny for T {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A way across the map that is not a walk: a door, gate, ladder, shortcut, ship, teleport. The planner treats it as
/// a directed edge from any entry tile to [`Transport::destination_from`], costing [`Transport::cost`], open to an
/// account only when [`Transport::prereq`] passes for it.
///
/// A transport is data: it reads no live state and does not act. Everything the planner reads of it is fixed once the
/// registry is assembled, so one instance serves every account and thread.
///
/// Java's `DeclarativeTransport` is [`Transport::engage_spec`]: some for a transport whose engagement is entirely its
/// [`EngageSpec`].
pub trait Transport: AsAny + Send + Sync {
    /// Whether it may be taken from `(x, y)`: one of its entries, or a tile of its region.
    fn is_entry(&self, x: i32, y: i32) -> bool;

    /// The tiles it may be taken from. Empty only for an [`Transport::entry_free`] transport.
    fn entries(&self) -> Vec<Point>;

    /// Where it may be taken from when that is a region rather than listed entries, as for a teleport; none for a
    /// transport taken from its [`Transport::entries`].
    fn region(&self) -> Option<TeleportRegion> {
        None
    }

    /// Whether it is taken anywhere in its [`Transport::region`] rather than from an entry tile.
    fn entry_free(&self) -> bool {
        self.region().is_some()
    }

    /// The tile taking it from `from` lands on.
    fn destination_from(&self, from: Point) -> Point;

    /// Whether [`Transport::destination_from`] differs between entries, as for a ladder that keeps the x it is
    /// climbed from. When it does, only a route hop's own entry lands on that hop's landing.
    fn landing_depends_on_entry(&self) -> bool {
        false
    }

    /// The wall object it goes through, by its id, tile and edge; none when it is not one. Describes the transport
    /// for maps and tools; the planner does not read it.
    fn boundary(&self) -> Option<Boundary> {
        None
    }

    /// The anchor tile of the scenery object it uses; none when it uses none. Like [`Transport::boundary`], a
    /// description the planner does not read.
    fn scenery_anchor(&self) -> Option<Point> {
        None
    }

    /// The item ids its gate needs worn (`WEARING` facts), in declaration order.
    fn worn_gate(&self) -> Vec<i32> {
        let mut out = Vec::new();
        for f in self.eligibility_inputs().facts() {
            if f.kind == Kind::WEARING && !out.contains(&f.item_id) {
                out.push(f.item_id);
            }
        }
        out
    }

    /// [`Transport::worn_gate`] with alternatives narrowed to one: of gate items that cannot be worn together, the
    /// one `pack` wears, else one it carries, else the first declared.
    fn worn_gate_for(&self, pack: &dyn Inventory, server_data: &ServerData) -> Vec<i32> {
        let gate = self.worn_gate();
        let mut out = Vec::new();
        for &id in &gate {
            let mut pick = id;
            for &other in &gate {
                if other != id && (server_data.displaces(id, other) || server_data.displaces(other, id)) {
                    pick = preferred_of(pick, other, pack, &gate);
                }
            }
            if !out.contains(&pick) {
                out.push(pick);
            }
        }
        out
    }

    /// The highest current Hits level the gate asks for, or 0 for none. The planner passes such a gate on base Hits
    /// while food is carried, so this is the level to eat up to before taking it.
    fn hits_gate(&self) -> i32 {
        let mut need = 0;
        for f in self.eligibility_inputs().facts() {
            if f.food_lifts() {
                need = need.max(f.threshold);
            }
        }
        need
    }

    /// Who may take it. [`Prereq::always`], the default, opens it to every account.
    fn prereq(&self) -> Prereq {
        Prereq::always()
    }

    /// The facts [`Transport::prereq`] reads, which the planner keys its per-account caches on. Derived from the
    /// prereq; a transport that overrides it must name every fact its gate reads.
    fn eligibility_inputs(&self) -> EligibilityInputs {
        self.prereq().inputs()
    }

    /// What one use takes from the pack, as clauses that add up: fares, tolls, runes, keys, charges. Plain data, so
    /// a walker file can carry it; [`Transport::consumes`] is what they come to for an account.
    fn fares(&self) -> Vec<Fare> {
        Vec::new()
    }

    /// What one use takes from `account`: the [`Transport::fares`] whose condition holds for it, read as a gate is,
    /// summed per id, in the order the clauses first name each. A condition that wants what a bank stop could draw
    /// reads [`Kind::OWNED_AT_LEAST`]. An implementation declares [`Transport::fares`] and leaves this alone.
    fn consumes(&self, account: &dyn AccountFacts) -> Vec<Consumed> {
        let fares = self.fares();
        if fares.is_empty() {
            return Vec::new();
        }
        let ctx = RouteContext::new(account, NavPolicy::default_policy(), account.server_data());
        let mut order: Vec<i32> = Vec::new();
        let mut sum: HashMap<i32, i64> = HashMap::new();
        for f in &fares {
            if f.when.is_always() || f.when.test(&ctx) {
                match sum.get_mut(&f.spent.id) {
                    Some(n) => *n += f.spent.count,
                    None => {
                        order.push(f.spent.id);
                        sum.insert(f.spent.id, f.spent.count);
                    }
                }
            }
        }
        order.into_iter().map(|id| Consumed::new(id, sum[&id])).collect()
    }

    /// What taking it costs a route, in deci-ticks (10 to a tick, the cost of one walked tile): about the ticks it
    /// takes, approach, dialogue and server delay included.
    fn cost(&self) -> i32;

    /// The weight one use adds beyond [`Transport::cost`], in deci-ticks: what it spends, so a route takes it only to
    /// save that much walking. Never part of a route's reported time. 0, the default, for one that spends nothing; a
    /// negative price counts as 0.
    fn price(&self) -> i32 {
        0
    }

    /// The id routes name it by: for a registry transport, its constant, or `CONSTANT#arm` when the constant has
    /// more than one arm.
    fn name(&self) -> &str;

    /// Sets [`Transport::name`]; the registry calls it once while assembling. Panics for a transport that is not a
    /// registry entry.
    fn assign_name(&mut self, _name: String) {
        panic!("{} is not a registry transport", short_type_name(std::any::type_name::<Self>()));
    }

    /// The arm of its constant this transport is, when it knows (`lowToHigh` for a door), or none for the registry
    /// to derive. A transport that names its arm keeps it even as its constant's only one.
    fn arm(&self) -> Option<String> {
        None
    }

    /// The key a [`NavPolicy`] names every arm of this transport's constant by. Defaults to [`Transport::name`],
    /// right for a constant with a single arm.
    fn cost_override_key(&self) -> String {
        self.name().to_string()
    }

    /// The key of this one arm (`CONSTANT#lowToHigh`, `CONSTANT@x_y`), which is its [`Transport::name`]; none when
    /// the name carries no arm or placement.
    fn arm_key(&self) -> Option<String> {
        let n = self.name();
        if n.contains('#') || n.contains('@') { Some(n.to_string()) } else { None }
    }

    /// The key of its placement, `CONSTANT@x_y`: every arm of that object on that tile. None for a transport not
    /// derived from placements of an object.
    fn placement_key(&self) -> Option<String> {
        let n = self.name();
        let at = n.find('@')?;
        match n[at..].find('#') {
            None => Some(n.to_string()),
            Some(arm) => Some(n[..at + arm].to_string()),
        }
    }

    /// The key of its direction at every placement of its constant, `CONSTANT#lowToHigh` for
    /// `CONSTANT@x_y#lowToHigh`; none when it has no placement or its arm is not a direction.
    fn family_arm_key(&self) -> Option<String> {
        let n = self.name();
        let at = n.find('@')?;
        let arm = at + n[at..].find('#')?;
        let direction = &n[arm + 1..];
        if direction == "lowToHigh" || direction == "highToLow" {
            Some(format!("{}{}", &n[..at], &n[arm..]))
        } else {
            None
        }
    }

    /// Every key a policy may address it by, in three tiers, most specific first: its arm or name; its placement and
    /// its direction everywhere; its whole constant. A tier may be empty. The first tier the policy names decides,
    /// and within it a prohibit beats a price. A lift is ignored when any tier prohibits it.
    fn policy_keys(&self) -> [Vec<String>; 3] {
        let mut arm: Vec<String> = Vec::with_capacity(2);
        for k in [self.arm_key(), Some(self.name().to_string())].into_iter().flatten() {
            if !arm.contains(&k) {
                arm.push(k);
            }
        }
        let mut placement: Vec<String> = Vec::with_capacity(2);
        for k in [self.placement_key(), self.family_arm_key()].into_iter().flatten() {
            if !arm.contains(&k) {
                placement.push(k);
            }
        }
        let constant = self.cost_override_key();
        let whole = if arm.contains(&constant) || placement.contains(&constant) { Vec::new() } else { vec![constant] };
        [arm, placement, whole]
    }

    /// A caveat for people that the gate cannot express, or none. What it requires is read off
    /// [`Transport::prereq`] instead ([`requirement_text`]).
    fn note(&self) -> Option<String> {
        None
    }

    /// Java's `DeclarativeTransport.engageSpec()`: the same value on every call, an engagement being fixed when the
    /// transport is built; none for a transport that is not declarative.
    fn engage_spec(&self) -> Option<EngageSpec> {
        None
    }

    /// Java's `getClass().getSimpleName()`: its type's name, which the walker file carries as its kind.
    fn simple_name(&self) -> &'static str {
        short_type_name(std::any::type_name::<Self>())
    }
}

/// `t instanceof T`. Call it on the `dyn Transport`, never on its box: a box is `Any` too.
pub fn downcast<T: Transport>(t: &dyn Transport) -> Option<&T> {
    t.as_any().downcast_ref::<T>()
}

/// [`downcast`], for a transport the registry is still assembling.
pub fn downcast_mut<T: Transport>(t: &mut dyn Transport) -> Option<&mut T> {
    t.as_any_mut().downcast_mut::<T>()
}

fn short_type_name(full: &str) -> &str {
    full.rsplit("::").next().unwrap_or(full)
}

fn preferred_of(a: i32, b: i32, pack: &dyn Inventory, gate: &[i32]) -> i32 {
    if pack.is_equipped(a) != pack.is_equipped(b) {
        return if pack.is_equipped(a) { a } else { b };
    }
    if (pack.count(a) > 0) != (pack.count(b) > 0) {
        return if pack.count(a) > 0 { a } else { b };
    }
    let index = |id: i32| gate.iter().position(|&g| g == id).map_or(-1, |i| i as i64);
    if index(a) <= index(b) { a } else { b }
}

/// What `t` requires, in words: its gate in the world's item names, then its note; none for neither.
pub fn requirement_text(t: &dyn Transport, items: &ItemDefs) -> Option<String> {
    let gate = t.prereq();
    let derived = if gate.is_always() { None } else { Some(gate.display(Some(items))) };
    let note = t.note();
    match derived {
        None => note,
        Some(d) => Some(match note {
            None => d,
            Some(n) => format!("{d} \u{2014} {n}"),
        }),
    }
}

/// The tiles the server accepts a click on a walk-on scenery object (definition type 2 or 3) from: its footprint,
/// turned by `direction`, widened by one tile on the side it faces. Walls do not matter for these objects.
///
/// Returns `[minX, maxX, minY, maxY]`, inclusive.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/GameObject.java#L67>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L202>.
pub fn walk_on_boundary(x: i32, y: i32, direction: i32, def_width: i32, def_height: i32) -> [i32; 4] {
    let (mut w, mut h) =
        if direction == 0 || direction == 4 { (def_width, def_height) } else { (def_height, def_width) };
    let mut min_x = x;
    let mut min_y = y;
    match direction {
        0 => {
            min_x -= 1;
            w += 1;
        }
        4 => w += 1,
        2 => h += 1,
        6 => {
            min_y -= 1;
            h += 1;
        }
        _ => {}
    }
    [min_x, min_x + w - 1, min_y, min_y + h - 1]
}

/// Every in-bounds tile of `rect`, a [`walk_on_boundary`] result, blocked ones included: the server checks only that
/// the player stands inside it, and a player can stand on a blocked tile another transport lands on.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L203>.
pub fn enumerate_walk_on_entries(map: &CollisionMap, rect: [i32; 4]) -> Vec<Point> {
    let mut out = Vec::new();
    for y in rect[2]..=rect[3] {
        for x in rect[0]..=rect[1] {
            if map.in_bounds(x, y) {
                out.push(Point::of(x, y));
            }
        }
    }
    out
}

/// The entries of a one-tile object at `(ladder_x, ladder_y)`: the tile itself when not fully blocked, and each
/// neighbour not fully blocked that the server takes a click on it from (`CollisionMap::can_reach_scenery`), judged on
/// the static map.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L205>.
pub fn enumerate_entries(map: &CollisionMap, ladder_x: i32, ladder_y: i32) -> Vec<Point> {
    let mut out = Vec::with_capacity(9);
    if map.in_bounds(ladder_x, ladder_y) && !map.fully_blocked(ladder_x, ladder_y) {
        out.push(Point::of(ladder_x, ladder_y));
    }
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = ladder_x + dx;
            let ny = ladder_y + dy;
            if !map.in_bounds(nx, ny) {
                continue;
            }
            if map.fully_blocked(nx, ny) {
                continue;
            }
            if !map.can_reach_scenery(nx, ny, ladder_x, ladder_x, ladder_y, ladder_y, None) {
                continue;
            }
            out.push(Point::of(nx, ny));
        }
    }
    out
}

/// The entries of a `w` x `h` object anchored at `(x, y)`, already turned by its direction: each tile in or around
/// it, not fully blocked, that the server takes a click on the footprint from (`CollisionMap::can_reach_scenery`).
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L205>.
pub fn enumerate_entries_rect(map: &CollisionMap, x: i32, y: i32, w: i32, h: i32) -> Vec<Point> {
    let mut out = Vec::with_capacity((2 * (w + h) + w * h).max(0) as usize);
    let max_x = x + w - 1;
    let max_y = y + h - 1;
    for ny in y - 1..=max_y + 1 {
        for nx in x - 1..=max_x + 1 {
            if !map.in_bounds(nx, ny) {
                continue;
            }
            if map.fully_blocked(nx, ny) {
                continue;
            }
            if map.can_reach_scenery(nx, ny, x, max_x, y, max_y, None) {
                out.push(Point::of(nx, ny));
            }
        }
    }
    out
}

/// The entries of one object of definition size `width` x `height` placed with `direction`: [`enumerate_entries`]
/// for one tile, else [`enumerate_entries_rect`] over the turned footprint. For an obstacle placed as several
/// one-tile objects, call [`enumerate_entries`] per object instead.
pub fn entries_for(map: &CollisionMap, ex: i32, ey: i32, width: i32, height: i32, direction: i32) -> Vec<Point> {
    if width * height <= 1 {
        return enumerate_entries(map, ex, ey);
    }
    let swap = direction != 0 && direction != 4;
    let fw = if swap { height } else { width };
    let fh = if swap { width } else { height };
    enumerate_entries_rect(map, ex, ey, fw, fh)
}
