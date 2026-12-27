//! A realm's walker inputs as the bake writes them (`<realm>.walk`): the static map's legal steps, the transports, how
//! each is taken and the facts their gates read, the regions teleports work from, the banks and what opens them, the
//! gear the gates refuse, the items a crossing or a gate reads by what they are, and where aggressive NPCs make walking
//! dangerous. Big-endian throughout.
//!
//! ```text
//! "RSCWALKA"  width height floor_height: i32, the world's traits: i32 (`TRAIT_*` bits)
//! steps       width * height bytes: per tile, bit (dy + 1) * 3 + dx + 1 (less one past the centre) per legal step
//! reach       three planes of width * height bytes, bit per neighbour as the steps', where the server's
//!             checkAdjacentDistance passes from the tile to it, with (ignoreProjectileAllowed, wantDiagCheck)
//!             (true, false), (false, true) and (true, true) in that order (`REACH_FLAGS`)
//! mask        width * height bytes: per tile, its traversal mask as the server boots the world (CollisionFlag bits)
//! loc mask    width * height bytes: per tile, the bits of its mask the static scenery and boundaries put there
//! scenery     n: i32, then per scenery def from id 0: width, height, type: u8
//! boundaries  n: i32, then per boundary def from id 0: door type: u8
//! facts       n: i32, then per fact: kind: u8, kind name: str, item, skill, threshold: i32, cache key: str,
//!             its truth for the on-foot and the all-eligible probe accounts: u8, u8, whether it refuses an item's
//!             notes as well as the item: u8; the facts the gates and the fares' conditions read
//! regions     n: i32, then per region a bitset of every tile, bit y * width + x
//! consumables n: i32, then per id a fare spends, ascending: id: i32, an item's id or a charge's negative one, and
//!             for a charge the item that holds it: i32, the player-cache int that counts the uses of the one in use:
//!             str, and the charges an item holds: i32 (`Consumable`)
//! transports  n: i32, then per transport: name, kind: str, cost, price: i32, its gate's postfix program (length:
//!             i32, ops: i32), usable by the two probes: u8, u8, its fare (n: u8, then per clause its condition's
//!             postfix program, length: i32, ops: i32, read over the facts' truth for the account a trip starts with,
//!             and what it spends, id, count: i32; `FareClause`), its boundary (id,
//!             x, y, dir: i32, -1 for none), its scenery anchor (x, y: i32), region: i32 (-1 for none), then for a
//!             region transport its landing (x, y: i32) and 0, else -1, -1 and its entries (n: i32, then per entry
//!             entry x, y and landing x, y: i32), then how it is taken (`Engage`): u8 0 when no interpreter takes it,
//!             1 for a bespoke script (its name: str), 2 for an engagement declared as data: its target (u8: 0
//!             scenery, its id, x, y: i32 and the other ids that answer it, n: u8 then i32 each; 1 a boundary, id,
//!             x, y, dir: i32; 2 NPCs, their server indexes and their ids, each n: u8 then i32 each; 3 the player),
//!             its action (u8: 0 the target's command, 1 an NPC's command, command: u8; 2 an item used on the
//!             target, 3 an item's own command, item: i32, -1 for the best cutter; 4 a spell cast, its id: i32),
//!             where it is sent from (u8: 0 on the entry, 1 in reach, 2 in view), whether it awaits its conversation
//!             and answers its menus in order: u8, u8, then its menus' keyword groups (n: u8, then per menu n: u8
//!             and each keyword: str); then the pairs of items its gate wants worn that displace each other (n: u8,
//!             then per pair both ids: i32)
//! banks       n: i32, then per bank x, y: i32, its chest x, y: i32 (-1, -1 for none), and its bankers (n: u8, then server index, NPC id: i32 each)
//! refusals    n: i32, then per kind of fact that refuses carried gear: its kind name: str, the items it refuses
//!             carried and the items whose notes it refuses (each n: i32, then i32 each)
//! items       the knife: i32, the melee weapons and the meals (each n: i32, then i32 each)
//! ladder      n: i32, then each aggression threshold, ascending: i32
//! danger      n: i32, then per 64-tile square of a floor with danger or exposure its first tile x, y: i32 and per
//!             tile, row by row, base: u8, ceiling: u16 and exposure: u16 (0, a threshold of the ladder, or `ANY_LEVEL`)
//! ```
//!
//! A str is a u16 length and UTF-8.

use std::fmt;

mod write;

pub use write::Sections;

/// A side of the square each danger plane covers, in tiles.
pub const SIDE: u32 = 64;

/// The `checkAdjacentDistance` flags of the reach planes, `(ignoreProjectileAllowed, wantDiagCheck)` each, in order:
/// a walk-to-mob action and following, a projectile's path, and a pickpocket's follow radius (PathValidation.java:104-118,
/// WalkToMobAction.java:44, Mob.java:459, NpcBehavior.java:223, PathValidation.java:65, NpcCommand.java:38).
pub const REACH_FLAGS: [(bool, bool); 3] = [(true, false), (false, true), (true, true)];

/// The world batches a repeated action, a skilling action's attempts one after another from a single click
/// (`want_batching`).
pub const TRAIT_BATCHING: u32 = 1;

#[derive(Debug)]
pub struct Bad(pub String);

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a walker file: {}", self.0)
    }
}

impl std::error::Error for Bad {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub kind: u8,
    pub kind_name: String,
    pub item: i32,
    pub skill: i32,
    pub threshold: i32,
    pub cache_key: String,
    /// Its truth for the two probe accounts the oracle plans for: nothing at all, and nearly everything.
    pub probe: [bool; 2],
    /// Whether it refuses an item's notes as well as the item (EligibilityInputs.Fact.refusesNotes).
    pub refuses_notes: bool,
}

impl Fact {
    /// Whether a bank stop can change its truth: the facts that read the carried items
    /// (EligibilityInputs.java:304). Whoever knows the account reads these again for the pack it leaves a bank with.
    pub fn bank_relaxed(&self) -> bool {
        matches!(self.kind_name.as_str(), "CARRIED_AT_LEAST" | "ROOM_FOR" | "WEARING" | "CARRYING_MELEE_WEAPON")
            || self.bans_items()
            || (self.kind_name == "SKILL_AT_LEAST" && self.skill == SKILL_HITS)
    }

    /// Whether it refuses carried items, which a stop can bank (EligibilityInputs.java:314).
    pub fn bans_items(&self) -> bool {
        matches!(
            self.kind_name.as_str(),
            "NOT_CARRYING" | "NOT_CARRYING_COMBAT_GEAR" | "NOT_CARRYING_TOMB_BANNED" | "NOT_CARRYING_MAGE_ARENA_BANNED"
        )
    }

    /// A player-cache fact's truth for an account whose cache never held its key: a boolean off, and every int fact
    /// failing, "at least 0" and "exactly 0" too, since the gates' int facts name a value the key holds (the essence
    /// mine's exit opens neither arm while its key is unset). `None` for a fact of another kind.
    pub fn unset(&self) -> Option<bool> {
        match self.kind_name.as_str() {
            "CACHE_BOOL" => Some(self.threshold == 0),
            "CACHE_INT_AT_LEAST" | "CACHE_INT_EQUALS" => Some(false),
            _ => None,
        }
    }
}

/// The Hits skill's index, whose current-level gate carried food lifts (EligibilityInputs.java:366).
const SKILL_HITS: i32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub x: u32,
    pub y: u32,
    pub lx: u32,
    pub ly: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transport {
    pub name: String,
    pub kind: String,
    /// Deci-ticks a use takes.
    pub cost: u32,
    /// The weight a use adds beyond its time: what it spends.
    pub price: u32,
    pub gate: Vec<i32>,
    pub probe: [bool; 2],
    /// Whether a use may spend anything: it has a fare clause.
    pub consumes: bool,
    /// What a use spends: the clauses whose condition holds, summed (Transport.consumes).
    pub fares: Vec<FareClause>,
    /// Boundary id, x, y, dir; id -1 for none.
    pub boundary: [i32; 4],
    pub scenery: [i32; 2],
    /// The region it is cast from, or none for one taken from its entries.
    pub region: Option<u32>,
    /// A region transport's landing.
    pub landing: (u32, u32),
    pub entries: Vec<Entry>,
    pub engage: Engage,
    /// The pairs of items its gate wants worn that displace each other: of those, one is put on
    /// (Transport.wornGate(Inventory, ServerData)).
    pub worn_apart: Vec<(u16, u16)>,
}

/// How a transport is taken (EngageSpec.java).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engage {
    /// By code of its own, which no interpreter has.
    Own,
    /// By the hand-written script it names (EngageSpec.BespokeScript).
    Bespoke(String),
    Declared(Spec),
}

/// An engagement declared as data: an action on a target, sent from `stand`, then its menus answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub target: Target,
    pub action: Action,
    pub stand: Stand,
    /// It starts a conversation that runs to its end before the player moves.
    pub awaits: bool,
    /// Menu N is answered by group N, rather than by whichever group matches.
    pub sequenced: bool,
    /// Keyword groups for the menus it opens.
    pub dialog: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Scenery anchored on `(x, y)`: `id`, or any of `also` standing there instead.
    Scenery { id: u32, x: u32, y: u32, also: Vec<u32> },
    /// A boundary on `(x, y)` facing `dir`, any direction when negative.
    Boundary { id: u32, x: u32, y: u32, dir: i32 },
    /// The NPCs of these spawns, by server index, whose ids are `ids`.
    Npcs { spawns: Vec<u32>, ids: Vec<u32> },
    /// The player: the action is on itself or its inventory.
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The target's command, 1 or 2.
    Interact(u8),
    /// An NPC's command, 1 or 2.
    NpcCommand(u8),
    UseItem(Item),
    /// An item's own command, such as rubbing an amulet.
    ItemCommand(Item),
    Cast(u32),
}

/// The item an item action uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Fixed(u32),
    /// A knife if one is carried, else the first melee weapon carried (`Items`).
    BestCutter,
}

/// Where the player must be before the action is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// On the transport's entry tile.
    OnEntry,
    /// Where the server takes the action on the target.
    InReach,
    /// Anywhere the target is in view.
    InView,
}

/// What opens a bank stop: its chest, or its bankers by server index and NPC id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opener {
    pub chest: Option<(u32, u32)>,
    pub staff: Vec<(u32, u32)>,
}

/// The gear a kind of fact refuses carried: `banned` unnoted, `noted` as notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind_name: String,
    pub banned: Vec<u32>,
    pub noted: Vec<u32>,
}

/// The items a crossing or a gate reads by what they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Items {
    /// The best cutter's first pick.
    pub knife: u32,
    pub melee_weapons: Vec<u32>,
    /// The foods whose carrying lets a Hits gate read the base level.
    pub meals: Vec<u32>,
}

/// One clause of a transport's fare (Transport.Fare): `count` of consumable `id` whenever `when`, a gate's postfix
/// program over the facts, holds for the account a trip starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FareClause {
    pub when: Vec<i32>,
    pub id: i32,
    pub count: u32,
}

/// Something a fare spends (WalkFile.Consumable): an item, by its id, or a charge an item holds (Charge), by a
/// negative id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consumable {
    pub id: i32,
    pub charge: Option<ChargeDef>,
}

/// A charge: `per_item` of them for each `item` carried, less the uses the player-cache int `uses_key` counts on the
/// one in use (0 untracked, held to 0..=`per_item`); none without the item (Charge.held).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChargeDef {
    pub item: u32,
    pub uses_key: String,
    pub per_item: u32,
}

#[derive(Default)]
pub struct Input {
    pub width: u32,
    pub height: u32,
    pub floor_height: u32,
    /// `TRAIT_*` bits.
    pub traits: u32,
    pub steps: Vec<u8>,
    /// The `REACH_FLAGS` planes, `width * height` bytes each.
    pub reach: Vec<u8>,
    /// Each tile's traversal mask as the world boots, and the part of it the static locs put there.
    pub mask: Vec<u8>,
    pub loc_mask: Vec<u8>,
    /// The scenery defs by id.
    pub scenery: Vec<SceneryDef>,
    /// The boundary defs' door types by id: 1 for one that blocks.
    pub boundaries: Vec<u8>,
    pub facts: Vec<Fact>,
    pub regions: Vec<Vec<u8>>,
    /// Every id a fare spends, ascending.
    pub consumables: Vec<Consumable>,
    pub transports: Vec<Transport>,
    pub banks: Vec<(u32, u32)>,
    /// What opens each of `banks`.
    pub openers: Vec<Opener>,
    pub refusals: Vec<Refusal>,
    pub items: Items,
    pub ladder: Vec<u32>,
    pub danger: Vec<DangerPlane>,
}

/// An exposure no level reaches: an NPC there attacks any level.
pub const ANY_LEVEL: u16 = u16::MAX;

/// One 64-tile square's danger: per tile, row by row, the base a step onto it is charged, the combat level from
/// which it is not, and the level from which an NPC would not attack a bot standing there (`exposure`, `ANY_LEVEL`
/// for none), which no charge reflects and which may reach tiles of no charge.
pub struct DangerPlane {
    pub x0: u32,
    pub y0: u32,
    pub base: Vec<u8>,
    pub ceiling: Vec<u16>,
    pub exposure: Vec<u16>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Bad> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len()).ok_or_else(|| Bad("truncated".into()))?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn i32(&mut self) -> Result<i32, Bad> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u32(&mut self, what: &str) -> Result<u32, Bad> {
        u32::try_from(self.i32()?).map_err(|_| Bad(format!("a negative {what}")))
    }
    fn u8(&mut self) -> Result<u8, Bad> {
        Ok(self.take(1)?[0])
    }
    fn ids(&mut self, n: usize, what: &str) -> Result<Vec<u32>, Bad> {
        (0..n).map(|_| self.u32(what)).collect()
    }
    fn str(&mut self) -> Result<String, Bad> {
        let n = u16::from_be_bytes(self.take(2)?.try_into().unwrap()) as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| Bad("a string that is not UTF-8".into()))
    }
}

impl Input {
    pub fn parse(b: &[u8]) -> Result<Input, Bad> {
        let mut c = Cursor { b, at: 0 };
        if c.take(8)? != b"RSCWALKA" {
            return Err(Bad("no RSCWALKA header".into()));
        }
        let width = c.u32("width")?;
        let height = c.u32("height")?;
        let floor_height = c.u32("floor height")?;
        let traits = c.u32("traits")?;
        if traits & !TRAIT_BATCHING != 0 {
            return Err(Bad(format!("traits {traits:#x}")));
        }
        if width == 0 || floor_height == 0 || height % floor_height != 0 || width > 1 << 14 || height > 1 << 16 {
            return Err(Bad(format!("a {width} x {height} map of floors {floor_height} high")));
        }
        let tiles = (width * height) as usize;
        let steps = c.take(tiles)?.to_vec();
        let reach = c.take(REACH_FLAGS.len() * tiles)?.to_vec();
        let mask = c.take(tiles)?.to_vec();
        let loc_mask = c.take(tiles)?.to_vec();
        if let Some(t) = (0..tiles).find(|&t| loc_mask[t] & !mask[t] != 0) {
            return Err(Bad(format!("tile {t}'s loc mask {:#x} outside its mask {:#x}", loc_mask[t], mask[t])));
        }
        let n = c.u32("scenery def count")?;
        let mut scenery = Vec::with_capacity(n.min(1 << 16) as usize);
        for _ in 0..n {
            scenery.push(SceneryDef { width: c.u8()?, height: c.u8()?, kind: c.u8()? });
        }
        let n = c.u32("boundary def count")?;
        let boundaries = c.take(n as usize)?.to_vec();
        let facts = read_facts(&mut c)?;
        let n = c.u32("region count")?;
        let mut regions = Vec::with_capacity(n as usize);
        for _ in 0..n {
            regions.push(c.take(tiles.div_ceil(8))?.to_vec());
        }
        let n = c.u32("consumable count")?;
        let mut consumables: Vec<Consumable> = Vec::with_capacity(n.min(1 << 16) as usize);
        for _ in 0..n {
            let id = c.i32()?;
            if consumables.last().is_some_and(|l| l.id >= id) {
                return Err(Bad(format!("consumables not ascending at {id}")));
            }
            let charge = if id < 0 {
                let item = c.u32("charge item")?;
                let uses_key = c.str()?;
                let per_item = c.u32("charges per item")?;
                if per_item == 0 {
                    return Err(Bad(format!("charge {id} holds none an item")));
                }
                Some(ChargeDef { item, uses_key, per_item })
            } else {
                None
            };
            consumables.push(Consumable { id, charge });
        }
        let transports = read_transports(&mut c, width, height, regions.len(), Some(&consumables))?;
        let (banks, openers, refusals, items) = read_banks_and_rest(&mut c)?;
        let n = c.u32("rung count")?;
        let mut ladder = Vec::with_capacity(n.min(1 << 16) as usize);
        for _ in 0..n {
            let t = c.u32("threshold")?;
            if ladder.last().is_some_and(|&l| l >= t) {
                return Err(Bad(format!("a ladder not ascending at {t}")));
            }
            ladder.push(t);
        }
        let n = c.u32("danger square count")?;
        let mut danger = Vec::with_capacity(n.min(1 << 16) as usize);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..n {
            let (x0, y0) = (c.u32("x")?, c.u32("y")?);
            // A square starts on the 64-tile grid of its own floor, inside the map, once.
            if x0 % SIDE != 0
                || (y0 % floor_height) % SIDE != 0
                || x0 >= width
                || y0 >= height
                || !seen.insert((x0, y0))
            {
                return Err(Bad(format!(
                    "a danger square at ({x0}, {y0}): squares start every {SIDE} tiles of a {width} x {height} map's \
                     floors {floor_height} high, once each"
                )));
            }
            let mut base = Vec::with_capacity((SIDE * SIDE) as usize);
            let mut ceiling = Vec::with_capacity((SIDE * SIDE) as usize);
            let mut exposure = Vec::with_capacity((SIDE * SIDE) as usize);
            for _ in 0..SIDE * SIDE {
                base.push(c.u8()?);
                ceiling.push(u16::from_be_bytes(c.take(2)?.try_into().unwrap()));
                exposure.push(u16::from_be_bytes(c.take(2)?.try_into().unwrap()));
            }
            let rung = |v: u16| v == 0 || ladder.binary_search(&(v as u32)).is_ok();
            if let Some(&c) = ceiling.iter().find(|&&c| !rung(c)) {
                return Err(Bad(format!("a ceiling of {c} at ({x0}, {y0}) that is no rung's")));
            }
            if let Some(&e) = exposure.iter().find(|&&e| e != ANY_LEVEL && !rung(e)) {
                return Err(Bad(format!("an exposure of {e} at ({x0}, {y0}) that is no rung's")));
            }
            danger.push(DangerPlane { x0, y0, base, ceiling, exposure });
        }
        if c.at != b.len() {
            return Err(Bad(format!("{} bytes past the danger", b.len() - c.at)));
        }
        Ok(Input {
            width,
            height,
            floor_height,
            traits,
            steps,
            reach,
            mask,
            loc_mask,
            scenery,
            boundaries,
            facts,
            regions,
            consumables,
            transports,
            banks,
            openers,
            refusals,
            items,
            ladder,
            danger,
        })
    }
}

fn read_facts(c: &mut Cursor) -> Result<Vec<Fact>, Bad> {
    let n = c.u32("fact count")?;
    let mut facts = Vec::with_capacity(n as usize);
    for _ in 0..n {
        facts.push(Fact {
            kind: c.u8()?,
            kind_name: c.str()?,
            item: c.i32()?,
            skill: c.i32()?,
            threshold: c.i32()?,
            cache_key: c.str()?,
            probe: [c.u8()? != 0, c.u8()? != 0],
            refuses_notes: c.u8()? != 0,
        });
    }
    Ok(facts)
}

/// The transports, each on a map `width` by `height` with `regions` regions; where `consumables` is given, each fare
/// spends one of them.
fn read_transports(
    c: &mut Cursor,
    width: u32,
    height: u32,
    regions: usize,
    consumables: Option<&[Consumable]>,
) -> Result<Vec<Transport>, Bad> {
    let n = c.u32("transport count")?;
    let mut transports = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let name = c.str()?;
        let kind = c.str()?;
        let cost = c.u32("cost")?;
        let price = c.u32("price")?;
        let len = c.u32("gate length")?;
        let mut gate = Vec::with_capacity(len as usize);
        for _ in 0..len {
            gate.push(c.i32()?);
        }
        let probe = [c.u8()? != 0, c.u8()? != 0];
        let n = c.u8()?;
        let mut fares = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let len = c.u32("condition length")?;
            let mut when = Vec::with_capacity(len.min(1 << 16) as usize);
            for _ in 0..len {
                when.push(c.i32()?);
            }
            let id = c.i32()?;
            let count = c.i32()?;
            if count <= 0 || consumables.is_some_and(|k| k.binary_search_by_key(&id, |k| k.id).is_err()) {
                return Err(Bad(format!("{name} spends {count} of {id}, no consumable of the file's")));
            }
            fares.push(FareClause { when, id, count: count as u32 });
        }
        let consumes = !fares.is_empty();
        let boundary = [c.i32()?, c.i32()?, c.i32()?, c.i32()?];
        let scenery = [c.i32()?, c.i32()?];
        let region = c.i32()?;
        let region = if region < 0 {
            None
        } else if (region as usize) < regions {
            Some(region as u32)
        } else {
            return Err(Bad(format!("{name} names region {region}")));
        };
        let (lx, ly) = (c.i32()?, c.i32()?);
        let n = c.u32("entry count")?;
        let mut entries = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let e = Entry { x: c.u32("x")?, y: c.u32("y")?, lx: c.u32("x")?, ly: c.u32("y")? };
            if e.x >= width || e.lx >= width || e.y >= height || e.ly >= height {
                return Err(Bad(format!("{name} has an entry off the map")));
            }
            entries.push(e);
        }
        let landing = if region.is_some() {
            if lx < 0 || ly < 0 || lx as u32 >= width || ly as u32 >= height {
                return Err(Bad(format!("{name} lands off the map")));
            }
            (lx as u32, ly as u32)
        } else {
            (0, 0)
        };
        let engage = engage(c, &name)?;
        let n = c.u8()?;
        let mut worn_apart = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let (a, b) = (c.i32()?, c.i32()?);
            if !(0..=u16::MAX as i32).contains(&a) || !(0..=u16::MAX as i32).contains(&b) {
                return Err(Bad(format!("{name}: an item worn apart")));
            }
            worn_apart.push((a as u16, b as u16));
        }
        transports.push(Transport {
            engage,
            worn_apart,
            name,
            kind,
            cost,
            price,
            gate,
            probe,
            consumes,
            fares,
            boundary,
            scenery,
            region,
            landing,
            entries,
        });
    }
    Ok(transports)
}

fn read_banks_and_rest(c: &mut Cursor) -> Result<(Vec<(u32, u32)>, Vec<Opener>, Vec<Refusal>, Items), Bad> {
    let n = c.u32("bank count")?;
    let mut banks = Vec::with_capacity(n as usize);
    let mut openers = Vec::with_capacity(n as usize);
    for _ in 0..n {
        banks.push((c.u32("x")?, c.u32("y")?));
        let chest = match (c.i32()?, c.i32()?) {
            (-1, -1) => None,
            (x, y) if x >= 0 && y >= 0 => Some((x as u32, y as u32)),
            (x, y) => return Err(Bad(format!("a bank chest at ({x}, {y})"))),
        };
        let n = c.u8()?;
        let staff =
            (0..n).map(|_| Ok((c.u32("banker index")?, c.u32("banker id")?))).collect::<Result<_, Bad>>()?;
        openers.push(Opener { chest, staff });
    }
    let n = c.u32("refusal count")?;
    let mut refusals = Vec::with_capacity(n.min(64) as usize);
    for _ in 0..n {
        let kind_name = c.str()?;
        let n = c.u32("item count")? as usize;
        let banned = c.ids(n, "item")?;
        let n = c.u32("item count")? as usize;
        let noted = c.ids(n, "item")?;
        refusals.push(Refusal { kind_name, banned, noted });
    }
    let knife = c.u32("knife")?;
    let n = c.u32("item count")? as usize;
    let melee_weapons = c.ids(n, "item")?;
    let n = c.u32("item count")? as usize;
    let meals = c.ids(n, "item")?;
    let items = Items { knife, melee_weapons, meals };
    Ok((banks, openers, refusals, items))
}

fn engage(c: &mut Cursor, name: &str) -> Result<Engage, Bad> {
    let bad = |what: String| Bad(format!("{name}'s engagement: {what}"));
    match c.u8()? {
        0 => return Ok(Engage::Own),
        1 => return Ok(Engage::Bespoke(c.str()?)),
        2 => {}
        k => return Err(bad(format!("kind {k}"))),
    }
    let target = match c.u8()? {
        0 => {
            let (id, x, y) = (c.u32("scenery id")?, c.u32("x")?, c.u32("y")?);
            let n = c.u8()? as usize;
            Target::Scenery { id, x, y, also: c.ids(n, "scenery id")? }
        }
        1 => Target::Boundary { id: c.u32("boundary id")?, x: c.u32("x")?, y: c.u32("y")?, dir: c.i32()? },
        2 => {
            let n = c.u8()? as usize;
            let spawns = c.ids(n, "server index")?;
            let n = c.u8()? as usize;
            Target::Npcs { spawns, ids: c.ids(n, "NPC id")? }
        }
        3 => Target::Own,
        k => return Err(bad(format!("target {k}"))),
    };
    let item = |v: i32| match v {
        -1 => Ok(Item::BestCutter),
        v if v >= 0 => Ok(Item::Fixed(v as u32)),
        v => Err(bad(format!("item {v}"))),
    };
    let command = |v: u8| if v == 1 || v == 2 { Ok(v) } else { Err(bad(format!("command {v}"))) };
    let action = match c.u8()? {
        0 => Action::Interact(command(c.u8()?)?),
        1 => Action::NpcCommand(command(c.u8()?)?),
        2 => Action::UseItem(item(c.i32()?)?),
        3 => Action::ItemCommand(item(c.i32()?)?),
        4 => Action::Cast(c.u32("spell")?),
        k => return Err(bad(format!("action {k}"))),
    };
    let stand = match c.u8()? {
        0 => Stand::OnEntry,
        1 => Stand::InReach,
        2 => Stand::InView,
        k => return Err(bad(format!("stand {k}"))),
    };
    let (awaits, sequenced) = (c.u8()? != 0, c.u8()? != 0);
    let menus = c.u8()?;
    let mut dialog = Vec::with_capacity(menus as usize);
    for _ in 0..menus {
        let n = c.u8()?;
        dialog.push((0..n).map(|_| c.str()).collect::<Result<_, _>>()?);
    }
    Ok(Engage::Declared(Spec { target, action, stand, awaits, sequenced, dialog }))
}

/// A scenery definition, as the reach reads it: its size, unturned, and its type (1 a full block, 2 and 3 gates).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneryDef {
    pub width: u8,
    pub height: u8,
    pub kind: u8,
}

impl SceneryDef {
    /// A gate: scenery that stands between two tiles, reached from inside its widened rectangle only.
    pub fn gate(self) -> bool {
        self.kind == 2 || self.kind == 3
    }
}
