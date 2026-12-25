//! `openrsc.nav.walkfile.WalkFile`: a world's walker file (`<realm>.walk`): the world's traits, the static map's legal
//! steps, its traversal masks, the scenery and boundary defs, the transports, how each is taken and the facts their
//! gates read, the regions teleports are cast from, the banks and what opens them, the gear the gates refuse, the items
//! a crossing or a gate reads by what they are, and where aggressive NPCs make walking dangerous. Big-endian
//! throughout; a str is a u16 length and UTF-8. The layout is `WalkFile.java:53`'s.
//!
//! The two probe accounts are [`nav_probe::on_foot_facts`] and the all-eligible one at (0, 0). The steps are those of
//! the tiles a character can be on ([`reachable_steps`]); every other tile has none. The reach is every tile's
//! ([`reach`]). The masks are the server's as it boots ([`mask`]), the loc mask a part of the mask.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Write};

use fastrsc_account_data::container::{InventorySlot, inventory};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::defs::{boundary_locs, scenery_locs};
use fastrsc_game_data::geometry::{Point, TeleportRegion};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{
    CollisionMap, FLOOR_HEIGHT, FULL_BLOCK, HEIGHT, PROJECTILE_PASS, WALL_NORTH, WALL_SOUTH, WIDTH,
};
use fastrsc_game_data::world::loc_stamps;
use fastrsc_game_data::world_profile::WorldProfile;

use crate::charge::Charge;
use crate::eligibility::eligibility_inputs::Fact as GateFact;
use crate::eligibility::meals;
use crate::eligibility::route_context::RouteContext;
use crate::engine::DangerPlane;
use crate::nav_policy::{DangerAvoidance, NavPolicy};
use crate::pathfinder::Pathfinder;
use crate::planner::pathfinder_reach;
use crate::probe::nav_probe;
use crate::transport::{self, Fare};
use crate::transports::banks;
use crate::transports::engage_spec::{self, Action, EngageSpec, ItemSelector, Target};

const MAGIC: &[u8; 8] = b"RSCWALKA";

/// The world batches a repeated action: a skilling action's attempts one after another from a single click.
pub const TRAIT_BATCHING: i32 = 1;

/// A scenery def's footprint, in tiles, and its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneryDef {
    pub width: i32,
    pub height: i32,
    pub typ: i32,
}

/// The `checkAdjacentDistance` flags of a reach plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachFlags {
    pub ignore_projectile_allowed: bool,
    pub want_diag_check: bool,
}

/// The reach planes' flags, in the file's order: the three pairs the server asks.
pub const REACH_FLAGS: [ReachFlags; 3] = [
    ReachFlags { ignore_projectile_allowed: true, want_diag_check: false },
    ReachFlags { ignore_projectile_allowed: false, want_diag_check: true },
    ReachFlags { ignore_projectile_allowed: true, want_diag_check: true },
];

/// Where a region transport is cast from to find its landing, which is the same from any tile of its region.
const REGION_CAST_FROM: Point = Point { x: 120, y: 650 };

/// A fact a transport's gate reads. `skill` is the skill's ordinal, -1 for none; `on_foot` and `all_eligible` its truth
/// for the two probe accounts; `refuses_notes` whether it refuses an item's notes as well as the item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub kind: i32,
    pub kind_name: String,
    pub item: i32,
    pub skill: i32,
    pub threshold: i32,
    pub cache_key: String,
    pub on_foot: bool,
    pub all_eligible: bool,
    pub refuses_notes: bool,
}

/// Something a fare spends: an item, or a [`Charge`]. `id` is an item's id or a charge's negative id; `item` for a
/// charge the item that holds it, for an item `id`; `uses_key` for a charge the cache int counting the uses of the
/// item in use, empty for an item; `per_item` for a charge the charges an item holds, 0 for an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consumable {
    pub id: i32,
    pub item: i32,
    pub uses_key: String,
    pub per_item: i32,
}

impl Consumable {
    fn of(id: i32) -> Consumable {
        match Charge::of(id) {
            None => Consumable { id, item: id, uses_key: String::new(), per_item: 0 },
            Some(c) => Consumable { id, item: c.item(), uses_key: c.uses_key().to_string(), per_item: c.per_item() },
        }
    }
}

/// One clause of a transport's fare: `count` of `id` whenever `when`, a postfix program over the facts' indices,
/// holds. A fare's clauses add up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FareClause {
    pub when: Vec<i32>,
    pub id: i32,
    pub count: i32,
}

/// One of the planner's transports, as the walker reads it (`WalkFile.java:216`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transport {
    pub name: String,
    pub kind: String,
    pub cost: i32,
    pub price: i32,
    pub gate: Vec<i32>,
    pub on_foot: bool,
    pub all_eligible: bool,
    pub fares: Vec<FareClause>,
    pub boundary: Option<engage_spec::Boundary>,
    pub scenery: Option<Point>,
    pub region: i32,
    pub landing: Option<Point>,
    pub entries: Vec<Entry>,
    pub engage: Option<EngageSpec>,
    pub worn_apart: Vec<i32>,
}

/// A bank stop the planner plans, and what opens it: its chest, its bankers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bank {
    pub tile: Point,
    pub chest: Option<Point>,
    pub staff: Vec<Banker>,
}

/// A banker, by its spawn's server index and its NPC id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banker {
    pub index: i32,
    pub id: i32,
}

/// The gear a kind of fact refuses carried: `banned` unnoted, `noted` the items whose notes it refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind_name: String,
    pub banned: Vec<i32>,
    pub noted: Vec<i32>,
}

/// The items a crossing or a gate reads by what they are: the knife the best cutter picks first, the melee weapons it
/// picks from after, the meals whose carrying lets a Hits gate read the base level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Items {
    pub knife: i32,
    pub melee_weapons: Vec<i32>,
    pub meals: Vec<i32>,
}

/// An entry tile and the tile taking the transport from it lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub entry: Point,
    pub landing: Point,
}

#[derive(Clone, Debug)]
pub struct WalkFile {
    pub width: i32,
    pub height: i32,
    pub floor_height: i32,
    pub traits: i32,
    pub steps: Vec<u8>,
    pub reach: Vec<u8>,
    pub mask: Vec<u8>,
    pub loc_mask: Vec<u8>,
    pub scenery: Vec<SceneryDef>,
    pub door_types: Vec<u8>,
    pub facts: Vec<Fact>,
    pub regions: Vec<Vec<u8>>,
    pub consumables: Vec<Consumable>,
    pub transports: Vec<Transport>,
    pub banks: Vec<Bank>,
    pub refusals: Vec<Refusal>,
    pub items: Items,
    pub danger_ladder: Vec<i32>,
    pub danger: Vec<DangerPlane>,
}

/// Java's `LinkedHashMap<Fact, Integer>` of the facts' indices, in first-seen order.
#[derive(Default)]
struct FactIndex {
    order: Vec<GateFact>,
    index: HashMap<GateFact, i32>,
}

impl FactIndex {
    fn put_if_absent(&mut self, f: &GateFact) {
        if !self.index.contains_key(f) {
            self.index.insert(f.clone(), self.order.len() as i32);
            self.order.push(f.clone());
        }
    }

    fn get(&self, f: &GateFact) -> i32 {
        self.index[f]
    }
}

impl WalkFile {
    /// The walker file of `data`'s world, with `pf`'s transports; `pf` plans over `data`. An error where Java's
    /// planner or the file's checks throw.
    pub fn of(data: &ServerData, pf: &Pathfinder<'_>) -> Result<WalkFile, String> {
        let policy = NavPolicy::default_policy().with_danger(DangerAvoidance::OFF);
        let eligible_policy = policy.with_all_eligible();
        let on_foot = nav_probe::on_foot_facts(data, 0, 0);
        nav_probe::with_all_eligible_facts(pf, 0, 0, |all| {
            let foot = RouteContext::new(&on_foot, &policy, data);
            let eligible = RouteContext::new(all, &eligible_policy, data);
            WalkFile::of_with(data, pf, &foot, &eligible)
        })
    }

    fn of_with(
        data: &ServerData,
        pf: &Pathfinder<'_>,
        foot: &RouteContext<'_>,
        eligible: &RouteContext<'_>,
    ) -> Result<WalkFile, String> {
        let width = WIDTH;
        let height = HEIGHT;
        let engine = pf.nav();
        let ts = pf.transports();
        let mut fact_index = FactIndex::default();
        for t in ts.iter() {
            for f in t.prereq().facts() {
                fact_index.put_if_absent(f);
            }
        }
        for t in ts.iter() {
            for fare in declared_fares(t.as_ref()) {
                for f in fare.when.facts() {
                    fact_index.put_if_absent(f);
                }
            }
        }
        let mut facts = Vec::with_capacity(fact_index.order.len());
        for f in &fact_index.order {
            facts.push(Fact {
                kind: f.kind as i32,
                kind_name: format!("{:?}", f.kind),
                item: f.item_id,
                skill: f.skill.map_or(-1, |s| s as i32),
                threshold: f.threshold,
                cache_key: f.cache_key.clone().unwrap_or_default(),
                on_foot: f.test(foot),
                all_eligible: f.test(eligible),
                refuses_notes: f.refuses_notes(),
            });
        }

        let mut regions_of: Vec<TeleportRegion> = Vec::new();
        for t in ts.iter() {
            if let Some(r) = t.region()
                && !regions_of.contains(&r)
            {
                regions_of.push(r);
            }
        }
        let mut regions = Vec::with_capacity(regions_of.len());
        for r in &regions_of {
            let mut bits = vec![0u8; ((width * height + 7) / 8) as usize];
            for y in 0..height {
                for x in 0..width {
                    if r.contains(x, y) {
                        let i = y * width + x;
                        bits[(i >> 3) as usize] |= 1 << (i & 7);
                    }
                }
            }
            regions.push(bits);
        }

        let mut consumables: BTreeMap<i32, Consumable> = BTreeMap::new();
        let mut transports = Vec::with_capacity(ts.len());
        let mut index_of = |f: &GateFact| fact_index.get(f);
        for t in ts.iter() {
            let t = t.as_ref();
            let mut fares = Vec::new();
            for fare in declared_fares(t) {
                let id = fare.spent.id;
                if fare.spent.count <= 0 || fare.spent.count > i64::from(i32::MAX) {
                    return Err(format!("{} spends {} of {}", t.name(), fare.spent.count, id));
                }
                if id < 0 && Charge::of(id).is_none() {
                    return Err(format!("{} spends an unknown charge {}", t.name(), id));
                }
                consumables.entry(id).or_insert_with(|| Consumable::of(id));
                fares.push(FareClause { when: fare.when.compile(&mut index_of), id, count: fare.spent.count as i32 });
            }
            let region = match t.region() {
                None => -1,
                Some(r) => regions_of.iter().position(|o| *o == r).map_or(-1, |i| i as i32),
            };
            let mut entries = Vec::new();
            if region < 0 {
                for e in t.entries() {
                    entries.push(Entry { entry: e, landing: t.destination_from(e) });
                }
            }
            let prereq = t.prereq();
            transports.push(Transport {
                name: t.name().to_string(),
                kind: t.simple_name().to_string(),
                cost: t.cost(),
                price: t.price().max(0),
                gate: prereq.compile(&mut index_of),
                on_foot: prereq.test(foot),
                all_eligible: prereq.test(eligible),
                fares,
                boundary: t.boundary(),
                scenery: t.scenery_anchor(),
                region,
                landing: if region >= 0 { Some(t.destination_from(REGION_CAST_FROM)) } else { None },
                entries,
                engage: t.engage_spec(),
                worn_apart: worn_apart(t, data),
            });
        }
        let steps = reachable_steps(pf)?;
        let object_defs = data.object_defs();
        let mut scenery = Vec::with_capacity(object_defs.size() as usize);
        for id in 0..object_defs.size() {
            let d = object_defs.get(id).expect("an object def at every id");
            scenery.push(SceneryDef { width: d.width, height: d.height, typ: d.typ });
        }
        let door_defs = data.door_defs();
        let mut door_types = Vec::with_capacity(door_defs.size() as usize);
        for id in 0..door_defs.size() {
            door_types.push(u8(door_defs.door_type(id), "door type"));
        }
        Ok(WalkFile {
            width,
            height,
            floor_height: FLOOR_HEIGHT,
            traits: traits(data.world()),
            steps,
            reach: reach(data.collision_map()),
            mask: mask(data, false),
            loc_mask: mask(data, true),
            scenery,
            door_types,
            facts,
            regions,
            consumables: consumables.into_values().collect(),
            transports,
            banks: banks_of(data),
            refusals: refusals(data, &fact_index.order),
            items: items(data),
            danger_ladder: engine.danger_ladder(),
            danger: engine.danger_planes(),
        })
    }

    /// Writes the file to `out`.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        let mut o = io::BufWriter::with_capacity(1 << 16, out);
        o.write_all(MAGIC)?;
        int(&mut o, self.width)?;
        int(&mut o, self.height)?;
        int(&mut o, self.floor_height)?;
        int(&mut o, self.traits)?;
        o.write_all(&self.steps)?;
        o.write_all(&self.reach)?;
        o.write_all(&self.mask)?;
        o.write_all(&self.loc_mask)?;
        int(&mut o, self.scenery.len() as i32)?;
        for d in &self.scenery {
            o.write_all(&[u8(d.width, "scenery width"), u8(d.height, "scenery height"), u8(d.typ, "scenery type")])?;
        }
        int(&mut o, self.door_types.len() as i32)?;
        o.write_all(&self.door_types)?;
        int(&mut o, self.facts.len() as i32)?;
        for f in &self.facts {
            o.write_all(&[f.kind as u8])?;
            str(&mut o, &f.kind_name)?;
            int(&mut o, f.item)?;
            int(&mut o, f.skill)?;
            int(&mut o, f.threshold)?;
            str(&mut o, &f.cache_key)?;
            o.write_all(&[u8::from(f.on_foot), u8::from(f.all_eligible), u8::from(f.refuses_notes)])?;
        }
        int(&mut o, self.regions.len() as i32)?;
        for r in &self.regions {
            o.write_all(r)?;
        }
        int(&mut o, self.consumables.len() as i32)?;
        for c in &self.consumables {
            int(&mut o, c.id)?;
            if c.id < 0 {
                int(&mut o, c.item)?;
                str(&mut o, &c.uses_key)?;
                int(&mut o, c.per_item)?;
            }
        }
        int(&mut o, self.transports.len() as i32)?;
        for t in &self.transports {
            str(&mut o, &t.name)?;
            str(&mut o, &t.kind)?;
            int(&mut o, t.cost)?;
            int(&mut o, t.price)?;
            int(&mut o, t.gate.len() as i32)?;
            for &op in &t.gate {
                int(&mut o, op)?;
            }
            o.write_all(&[u8::from(t.on_foot), u8::from(t.all_eligible)])?;
            o.write_all(&[u8(t.fares.len() as i32, "fare clauses")])?;
            for f in &t.fares {
                int(&mut o, f.when.len() as i32)?;
                for &op in &f.when {
                    int(&mut o, op)?;
                }
                int(&mut o, f.id)?;
                int(&mut o, f.count)?;
            }
            let b = t.boundary.as_ref();
            int(&mut o, b.map_or(-1, |b| b.boundary_id))?;
            int(&mut o, b.map_or(-1, |b| b.x))?;
            int(&mut o, b.map_or(-1, |b| b.y))?;
            int(&mut o, b.map_or(-1, |b| b.dir))?;
            int(&mut o, t.scenery.map_or(-1, |p| p.x))?;
            int(&mut o, t.scenery.map_or(-1, |p| p.y))?;
            int(&mut o, t.region)?;
            match t.landing {
                Some(l) => {
                    int(&mut o, l.x)?;
                    int(&mut o, l.y)?;
                    int(&mut o, 0)?;
                }
                None => {
                    int(&mut o, -1)?;
                    int(&mut o, -1)?;
                    int(&mut o, t.entries.len() as i32)?;
                    for e in &t.entries {
                        int(&mut o, e.entry.x)?;
                        int(&mut o, e.entry.y)?;
                        int(&mut o, e.landing.x)?;
                        int(&mut o, e.landing.y)?;
                    }
                }
            }
            engage(&mut o, t.engage.as_ref())?;
            o.write_all(&[u8(t.worn_apart.len() as i32 / 2, "pairs worn apart")])?;
            for &id in &t.worn_apart {
                int(&mut o, id)?;
            }
        }
        int(&mut o, self.banks.len() as i32)?;
        for b in &self.banks {
            int(&mut o, b.tile.x)?;
            int(&mut o, b.tile.y)?;
            int(&mut o, b.chest.map_or(-1, |c| c.x))?;
            int(&mut o, b.chest.map_or(-1, |c| c.y))?;
            o.write_all(&[u8(b.staff.len() as i32, "bankers")])?;
            for s in &b.staff {
                int(&mut o, s.index)?;
                int(&mut o, s.id)?;
            }
        }
        int(&mut o, self.refusals.len() as i32)?;
        for r in &self.refusals {
            str(&mut o, &r.kind_name)?;
            ints(&mut o, &r.banned)?;
            ints(&mut o, &r.noted)?;
        }
        int(&mut o, self.items.knife)?;
        ints(&mut o, &self.items.melee_weapons)?;
        ints(&mut o, &self.items.meals)?;
        ints(&mut o, &self.danger_ladder)?;
        int(&mut o, self.danger.len() as i32)?;
        for d in &self.danger {
            int(&mut o, d.x0)?;
            int(&mut o, d.y0)?;
            for i in 0..d.base.len() {
                o.write_all(&[d.base[i] as u8])?;
                o.write_all(&d.ceiling[i].to_be_bytes())?;
                o.write_all(&d.exposure[i].to_be_bytes())?;
            }
        }
        o.flush()
    }
}

/// `t`'s fare clauses. Java refuses a transport whose `consumes` is its own code rather than its clauses' sum
/// (`WalkFile.java:405`), by reflection; here [`transport::Transport::consumes`] has no override among the transports,
/// which is what that check holds them to.
pub fn declared_fares(t: &dyn transport::Transport) -> Vec<Fare> {
    t.fares()
}

/// The bank stops the planner plans ([`banks::tiles`]), each with what opens it ([`Location::bank_at`]).
pub fn banks_of(data: &ServerData) -> Vec<Bank> {
    let mut out = Vec::new();
    for &tile in banks::tiles(data).iter() {
        let Some(at) = Location::bank_at(tile.x, tile.y) else {
            out.push(Bank { tile, chest: None, staff: Vec::new() });
            continue;
        };
        let mut staff = Vec::new();
        for &index in at.npc_indexes() {
            if let Some(spawn) = data.npc_spawn_by_server_index(index) {
                staff.push(Banker { index, id: spawn.id });
            }
        }
        out.push(Bank { tile, chest: at.chest(), staff });
    }
    out
}

/// By kind, the gear the first of `facts` of that kind that refuses notes refuses, kinds in name order.
fn refusals(data: &ServerData, facts: &[GateFact]) -> Vec<Refusal> {
    let mut by_kind: BTreeMap<String, Refusal> = BTreeMap::new();
    for f in facts {
        if f.refuses_notes() {
            let k = format!("{:?}", f.kind);
            if let std::collections::btree_map::Entry::Vacant(e) = by_kind.entry(k.clone()) {
                e.insert(Refusal { kind_name: k, banned: refused(f, data, false), noted: refused(f, data, true) });
            }
        }
    }
    by_kind.into_values().collect()
}

/// The items `f` refuses carried, one of each alone in the pack, noted or not.
fn refused(f: &GateFact, data: &ServerData, noted: bool) -> Vec<i32> {
    let mut out = Vec::new();
    for id in 0..data.item_defs().size() {
        if item_id::name_by_id(id).is_none() {
            continue;
        }
        let pack = inventory::of(&[InventorySlot::new(0, id, 1, false, noted)]);
        if f.refused(pack.as_ref(), data).iter().any(|(r, _)| *r == id) {
            out.push(id);
        }
    }
    out
}

pub fn items(data: &ServerData) -> Items {
    let mut melee = Vec::new();
    for id in 0..data.item_defs().size() {
        if data.item(id).is_some_and(|d| d.is_melee_weapon()) {
            melee.push(id);
        }
    }
    let mut meals: Vec<i32> = meals::IDS.to_vec();
    meals.sort_unstable();
    Items { knife: item_id::KNIFE, melee_weapons: melee, meals }
}

/// The map's static steps ([`CollisionMap::static_steps`]) of the tiles a character can be on, every other tile's
/// cleared: what [`pathfinder_reach::components`] reaches for the all-eligible probe, every transport and teleport
/// open, from the first login and respawn points, and what the transports lead on to from each tile a plugin puts a
/// player down on ([`placements`](super::placements)). A fully blocked landing or placement keeps the steps that lead
/// into a reached component.
pub fn reachable_steps(pf: &Pathfinder<'_>) -> Result<Vec<u8>, String> {
    let policy = NavPolicy::new(DangerAvoidance::OFF, true, true, HashMap::new(), true);
    let data = pf.server_data();
    let map = data.collision_map();
    let mut reached = vec![false; map.component_count() as usize + 1];
    for from in [data.world().first_login(), data.world().respawn()] {
        let comps = nav_probe::with_all_eligible_facts(pf, from.x, from.y, |facts: &dyn AccountFacts| {
            pathfinder_reach::components(pf, facts, from, &policy)
        })?;
        for c in comps {
            reached[c as usize] = true;
        }
    }
    // Only ever added to and read as a set: Java's HashSet order is not observed.
    let mut blocked: HashSet<Point> = HashSet::new();
    let mut landed: Vec<Point> = super::placements::ALL.iter().map(|p| p.tile).collect();
    while !landed.is_empty() {
        let mut fresh: Vec<i32> = Vec::new();
        for p in &landed {
            if !map.in_bounds(p.x, p.y) {
                continue;
            }
            if map.component_id(p.x, p.y) != 0 {
                fresh.push(map.component_id(p.x, p.y));
                continue;
            }
            blocked.insert(*p);
            for d in 0..9 {
                let nx = p.x + d % 3 - 1;
                let ny = p.y + d / 3 - 1;
                if d != 4 && map.component_id(nx, ny) != 0 && map.can_step(p.x, p.y, nx, ny) {
                    fresh.push(map.component_id(nx, ny));
                }
            }
        }
        fresh.retain(|&c| !reached[c as usize]);
        for &c in &fresh {
            reached[c as usize] = true;
        }
        landed = Vec::new();
        for t in pf.transports().iter() {
            for e in t.entries() {
                if map.in_bounds(e.x, e.y) && fresh.contains(&map.component_id(e.x, e.y)) {
                    landed.push(t.destination_from(e));
                }
            }
        }
    }
    blocked.extend(landings(pf));
    let steps = map.static_steps();
    let mut kept = vec![0u8; steps.len()];
    for i in 0..steps.len() {
        let i32_i = i as i32;
        if reached[map.component_id(i32_i % WIDTH, i32_i / WIDTH) as usize] {
            kept[i] = steps[i];
        }
    }
    for p in &blocked {
        if !map.in_bounds(p.x, p.y) || map.component_id(p.x, p.y) != 0 {
            continue;
        }
        let i = (p.y * WIDTH + p.x) as usize;
        let mut bit = 0;
        for d in 0..9 {
            if d == 4 {
                continue;
            }
            let to = map.component_id(p.x + d % 3 - 1, p.y + d / 3 - 1);
            if (steps[i] & (1 << bit)) != 0 && reached[to as usize] {
                kept[i] |= 1 << bit;
            }
            bit += 1;
        }
    }
    Ok(kept)
}

/// The reach planes ([`REACH_FLAGS`]) of every tile of `map`. Each bit is [`CollisionMap::check_adjacent_distance`]
/// from the tile to that neighbour on its floor, on the static map.
pub fn reach(map: &CollisionMap) -> Vec<u8> {
    let tiles = (WIDTH * HEIGHT) as usize;
    let mut out = vec![0u8; REACH_FLAGS.len() * tiles];
    for i in 0..tiles {
        let x = i as i32 % WIDTH;
        let y = i as i32 / WIDTH;
        let mut bit = 0;
        for d in 0..9 {
            if d == 4 {
                continue;
            }
            let nx = x + d % 3 - 1;
            let ny = y + d / 3 - 1;
            if map.in_bounds(nx, ny) && ny / FLOOR_HEIGHT == y / FLOOR_HEIGHT {
                for (k, flags) in REACH_FLAGS.iter().enumerate() {
                    if map.check_adjacent_distance(
                        x,
                        y,
                        nx,
                        ny,
                        flags.ignore_projectile_allowed,
                        flags.want_diag_check,
                        None,
                    ) {
                        out[k * tiles + i] |= 1 << bit;
                    }
                }
            }
            bit += 1;
        }
    }
    out
}

/// `world`'s `TRAIT_*` bits.
pub fn traits(world: &WorldProfile) -> i32 {
    if world.rules().batching { TRAIT_BATCHING } else { 0 }
}

/// Every tile's traversal mask as the server boots `data`'s world, or with `locs` the part of it its static locs put
/// there (`WalkFile.java:615`): [`CollisionMap::flags`] or [`CollisionMap::object_flags`] without
/// [`PROJECTILE_PASS`], the standing generic free doors the map reads open stamped closed, as the server spawns them,
/// a tile of no sector every [`FULL_BLOCK`] bit, and the walls the map seals each floor's seam with left out where no
/// loc stands there.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/world/region/TileValue.java#L6>.
pub fn mask(data: &ServerData, locs: bool) -> Vec<u8> {
    let map = data.collision_map();
    let mut out = vec![0u8; (WIDTH * HEIGHT) as usize];
    for (i, cell) in out.iter_mut().enumerate() {
        let x = i as i32 % WIDTH;
        let y = i as i32 / WIDTH;
        let mut f = if locs { map.object_flags(x, y) } else { map.flags(x, y) };
        if !locs && !map.in_sector(x, y) {
            f |= FULL_BLOCK;
        }
        if !locs && y + 1 < HEIGHT && (y + 1) % FLOOR_HEIGHT == 0 {
            f &= !(WALL_SOUTH & !map.object_flags(x, y));
        }
        if !locs && y > 0 && y % FLOOR_HEIGHT == 0 {
            f &= !(WALL_NORTH & !map.object_flags(x, y));
        }
        *cell = (f & !PROJECTILE_PASS) as u8;
    }
    let mut closed = |x: i32, y: i32, bits: i32| out[(y * WIDTH + x) as usize] |= bits as u8;
    let index = map.static_loc_index();
    let object_defs = data.object_defs();
    for id in 0..object_defs.size() {
        if !object_defs.is_generic_free_door(id) {
            continue;
        }
        for &h in index.scenery_with_id(id) {
            if index.scenery_stands(h) {
                let l = scenery_locs::Loc {
                    id,
                    pos: Point::of(index.scenery_x(h), index.scenery_y(h)),
                    direction: index.scenery_dir(h),
                };
                loc_stamps::enumerate_scenery(&l, object_defs, true, &mut closed);
            }
        }
    }
    let door_defs = data.door_defs();
    for id in 0..door_defs.size() {
        if !door_defs.is_generic_free_door(id) {
            continue;
        }
        for &h in index.boundaries_with_id(id) {
            if index.boundary_stands(h) {
                let l = boundary_locs::Loc {
                    id,
                    pos: Point::of(index.boundary_x(h), index.boundary_y(h)),
                    direction: index.boundary_dir(h),
                };
                loc_stamps::enumerate_boundary(&l, door_defs, true, &mut closed);
            }
        }
    }
    out
}

/// Every transport's landing: from each entry, or for a region transport from [`REGION_CAST_FROM`]. Read as a set.
fn landings(pf: &Pathfinder<'_>) -> HashSet<Point> {
    let mut out = HashSet::new();
    for t in pf.transports().iter() {
        let from = if t.region().is_some() { vec![REGION_CAST_FROM] } else { t.entries() };
        for e in from {
            out.insert(t.destination_from(e));
        }
    }
    out
}

/// The pairs of items `t`'s gate wants worn that displace each other, a pair's ids in turn.
pub fn worn_apart(t: &dyn transport::Transport, data: &ServerData) -> Vec<i32> {
    let worn = t.worn_gate();
    let mut pairs = Vec::new();
    for i in 0..worn.len() {
        for j in i + 1..worn.len() {
            let a = worn[i];
            let b = worn[j];
            if data.displaces(a, b) || data.displaces(b, a) {
                pairs.push(a);
                pairs.push(b);
            }
        }
    }
    pairs
}

fn engage(o: &mut impl Write, spec: Option<&EngageSpec>) -> io::Result<()> {
    let Some(spec) = spec else {
        return o.write_all(&[0]);
    };
    if let Action::Bespoke(script) = &spec.action {
        o.write_all(&[1])?;
        return str(o, &format!("{script:?}"));
    }
    o.write_all(&[2])?;
    match &spec.target {
        Target::Scenery(sc) => {
            o.write_all(&[0])?;
            int(o, sc.object_id)?;
            int(o, sc.x)?;
            int(o, sc.y)?;
            o.write_all(&[u8(sc.also_ids.len() as i32, "other scenery ids")])?;
            for &id in &sc.also_ids {
                int(o, id)?;
            }
        }
        Target::Boundary(b) => {
            o.write_all(&[1])?;
            int(o, b.boundary_id)?;
            int(o, b.x)?;
            int(o, b.y)?;
            int(o, b.dir)?;
        }
        Target::Npcs(n) => {
            o.write_all(&[2])?;
            small_ints(o, &n.server_indexes, "NPC spawns")?;
            small_ints(o, &n.npc_ids, "NPC ids")?;
        }
        Target::SELF => o.write_all(&[3])?,
    }
    match &spec.action {
        Action::Interact(command) => o.write_all(&[0, *command as u8])?,
        Action::NpcCommand(command) => o.write_all(&[1, *command as u8])?,
        Action::UseItem(s) => {
            o.write_all(&[2])?;
            int(o, item(s))?;
        }
        Action::ItemCommand(s) => {
            o.write_all(&[3])?;
            int(o, item(s))?;
        }
        Action::Cast(spell) => {
            o.write_all(&[4])?;
            int(o, *spell)?;
        }
        Action::Bespoke(_) => unreachable!("written above"),
    }
    o.write_all(&[spec.stand as u8, u8::from(spec.awaits_dialog), u8::from(spec.sequenced_dialog)])?;
    o.write_all(&[u8(spec.dialog.len() as i32, "menus")])?;
    for group in &spec.dialog {
        o.write_all(&[u8(group.len() as i32, "keywords")])?;
        for k in group {
            str(o, k)?;
        }
    }
    Ok(())
}

/// The item `s` names; -1 for the best cutter.
fn item(s: &ItemSelector) -> i32 {
    match s {
        ItemSelector::Fixed(id) => *id,
        ItemSelector::BestCutter => -1,
    }
}

fn int(o: &mut impl Write, v: i32) -> io::Result<()> {
    o.write_all(&v.to_be_bytes())
}

fn ints(o: &mut impl Write, vs: &[i32]) -> io::Result<()> {
    int(o, vs.len() as i32)?;
    for &v in vs {
        int(o, v)?;
    }
    Ok(())
}

fn small_ints(o: &mut impl Write, vs: &[i32], what: &str) -> io::Result<()> {
    o.write_all(&[u8(vs.len() as i32, what)])?;
    for &v in vs {
        int(o, v)?;
    }
    Ok(())
}

/// `v` as a u8; panics past one, as Java throws (`WalkFile.java:920`).
fn u8(v: i32, what: &str) -> u8 {
    if (v & !0xFF) != 0 {
        panic!("{what} {v} for a u8");
    }
    v as u8
}

fn str(o: &mut impl Write, s: &str) -> io::Result<()> {
    let b = s.as_bytes();
    o.write_all(&(b.len() as u16).to_be_bytes())?;
    o.write_all(b)
}
