//! The walker as a bot host calls it (`Walk`): one realm's plans, steps and searches, behind one trait whatever runs
//! them, the walker linked in or its WebAssembly module in a sandbox. Beside it the data they take and give: a step's
//! commands and targets (`step`), a crossing's acts (`cross`), the reach rules (`engage`, `act`), the NPCs' facts
//! (`live`), sites (`sites`), the eight directions (`world`), and the bytes a module call carries them in (`wire`).
//!
//! A realm's walker is made once and shared by every thread of the realm's worlds. A thread keeps a `Scratch` of its
//! own; a bot keeps its navigators (`Nav`); profiles (`Profile`) are made from keys (`PlanKey`) a thread's `Keys`
//! gives. Each handle is the implementation's own: a walker takes only those it made.

pub mod act;
pub mod cross;
pub mod engage;
pub mod live;
pub mod sites;
pub mod step;
pub mod wire;
pub mod world;

use bot_inputs::{Fact, Items, Opener, Refusal, Transport};
use bot_view::View;
use std::any::Any;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub use live::Npcs;
pub use sites::Site;
pub use step::{Commands, Doors, Engage, Nearest, ReachedMob};

/// What a realm's map is to its bots' hosts, read once when the realm loads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    /// Per tile (`y * width + x`), the steps out of it on the static map: bit `d` toward `world::DX[d]`, `DY[d]`.
    pub exits: Vec<u8>,
    /// Per tile, a bit a tile: whether a step may end on it.
    pub standable: Vec<u64>,
    /// Per tile, its traversal mask (`act::WALL_NORTH`…`FULL_BLOCK_C`).
    pub mask: Vec<u8>,
    pub banks: Vec<(u32, u32)>,
    pub openers: Vec<Opener>,
    pub facts: Vec<Fact>,
    pub refusals: Vec<Refusal>,
    pub items: Items,
    pub transports: Vec<Transport>,
}

impl Map {
    #[inline]
    pub fn tile(&self, x: u32, y: u32) -> u32 {
        y * self.width + x
    }

    #[inline]
    pub fn xy(&self, t: u32) -> (u32, u32) {
        (t % self.width, t / self.width)
    }

    #[inline]
    pub fn exits(&self, t: u32) -> u8 {
        self.exits[t as usize]
    }

    #[inline]
    pub fn standable(&self, t: u32) -> bool {
        self.standable.get(t as usize / 64).is_some_and(|w| w >> (t % 64) & 1 != 0)
    }

    /// The traversal mask of (x, y); a tile off the map fully blocked.
    #[inline]
    pub fn mask(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as u32 >= self.width || y as u32 >= self.height {
            return act::FULL_BLOCK_A | act::FULL_BLOCK_B | act::FULL_BLOCK_C;
        }
        self.mask[(y as u32 * self.width + x as u32) as usize]
    }

    /// Whether (x, y) lies on the map.
    #[inline]
    pub fn holds(&self, x: u32, y: u32) -> bool {
        x < self.width && y < self.height
    }

    /// The bytes a walker's module answers its map in: the width and height (u32s, little-endian), each tile's exits,
    /// the standable bits (u64s), each tile's mask, then the inputs' sections (`bot_inputs::Sections`).
    pub fn write(&self) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(&self.width.to_le_bytes());
        o.extend_from_slice(&self.height.to_le_bytes());
        o.extend_from_slice(&self.exits);
        for w in &self.standable {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o.extend_from_slice(&self.mask);
        let sections = bot_inputs::Sections {
            facts: self.facts.clone(),
            transports: self.transports.clone(),
            banks: self.banks.clone(),
            openers: self.openers.clone(),
            refusals: self.refusals.clone(),
            items: self.items.clone(),
        };
        o.extend_from_slice(&sections.write());
        o
    }

    pub fn parse(b: &[u8]) -> Result<Map, String> {
        let short = || "a map's bytes cut short".to_owned();
        let u32_at = |at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().expect("4 bytes")));
        let (width, height) = (u32_at(0).ok_or_else(short)?, u32_at(4).ok_or_else(short)?);
        let tiles = (width as usize).checked_mul(height as usize).ok_or("a map past the address space")?;
        let words = tiles.div_ceil(64);
        let mut at: usize = 8;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = b.get(at..at.checked_add(n).ok_or_else(short)?).ok_or_else(short)?;
            at += n;
            Ok(s)
        };
        let exits = take(tiles)?.to_vec();
        let standable =
            take(words * 8)?.chunks_exact(8).map(|w| u64::from_le_bytes(w.try_into().expect("8 bytes"))).collect();
        let mask = take(tiles)?.to_vec();
        let rest = &b[at..];
        let s = bot_inputs::Sections::parse(rest).map_err(|e| format!("a map's sections: {}", e.0))?;
        Ok(Map {
            width,
            height,
            exits,
            standable,
            mask,
            banks: s.banks,
            openers: s.openers,
            facts: s.facts,
            refusals: s.refusals,
            items: s.items,
            transports: s.transports,
        })
    }
}

/// An implementation's own state behind a handle, looked at as itself.
pub trait State: Any + Send {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any + Send> State for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A thread's room for its bots' searches, and the work they did (`Walk::work`).
pub struct Scratch(pub Box<dyn State>);

/// A thread's keys of its profiles: what of an account decides its plans.
pub struct Keys(pub Box<dyn State>);

/// One navigator of one bot: a route toward its goals and the walk along it, or the walk toward a thing it acts on.
pub trait NavState: Send {
    fn clone_nav(&self) -> Box<dyn NavState>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// What its next step may spend, in the walker's work units.
    fn allow(&mut self, work: u64);
    /// What its last step bought: a new plan's flat price (`step::PLAN_PRICE`), or nothing.
    fn priced(&self) -> u64;
    /// Its last plan's own counted work.
    fn plan_work(&self) -> u64;
    /// The plans it made.
    fn plans(&self) -> u32;
    /// Whether a plan waits for an allowance that covers it.
    fn pending(&self) -> bool;
    /// The bytes it holds.
    fn bytes(&self) -> usize;
    /// The way whose gate decided its last no route, where one did.
    fn lacking(&self) -> Option<u32>;
    /// The crossing under way: its transport and landing.
    fn crossing(&self) -> Option<(u32, u32)>;
    /// The bank stop its last step asked for is done.
    fn banked(&mut self);
    /// Of its goals, it goes to the one its trip reaches cheapest.
    fn cheapest_goal(&mut self);
    /// It takes its crossings itself, on a world of `tick_ms` ticks.
    fn take_crossings(&mut self, tick_ms: u32);
    /// The stretch its walk holds as of its last step: its tiles, the bot's place on them, and a serial that changes
    /// exactly when they do.
    fn held_stretch(&self) -> (&[u32], usize, u32);
}

pub struct Nav(pub Box<dyn NavState>);

impl Clone for Nav {
    fn clone(&self) -> Nav {
        Nav(self.0.clone_nav())
    }
}

impl std::ops::Deref for Nav {
    type Target = dyn NavState;
    fn deref(&self) -> &(dyn NavState + 'static) {
        &*self.0
    }
}

impl std::ops::DerefMut for Nav {
    fn deref_mut(&mut self) -> &mut (dyn NavState + 'static) {
        &mut *self.0
    }
}

/// A key of what decides an account's plans: equal keys plan alike.
pub trait KeyState: Any + Send + Sync {
    fn clone_key(&self) -> Box<dyn KeyState>;
    fn eq_key(&self, other: &dyn KeyState) -> bool;
    fn hash_key(&self, h: &mut dyn Hasher);
    fn as_any(&self) -> &dyn Any;
}

impl<T: Any + Send + Sync + Clone + Eq + Hash> KeyState for T {
    fn clone_key(&self) -> Box<dyn KeyState> {
        Box::new(self.clone())
    }
    fn eq_key(&self, other: &dyn KeyState) -> bool {
        other.as_any().downcast_ref::<T>().is_some_and(|o| o == self)
    }
    fn hash_key(&self, mut h: &mut dyn Hasher) {
        self.hash(&mut h)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub struct PlanKey(pub Box<dyn KeyState>);

impl Clone for PlanKey {
    fn clone(&self) -> PlanKey {
        PlanKey(self.0.clone_key())
    }
}

impl PartialEq for PlanKey {
    fn eq(&self, other: &PlanKey) -> bool {
        self.0.eq_key(&*other.0)
    }
}

impl Eq for PlanKey {}

impl Hash for PlanKey {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash_key(h)
    }
}

/// The transports an account may take and the fares it may pay, as its plans read them. Shared, never changed.
#[derive(Clone)]
pub struct Profile(pub Arc<dyn Any + Send + Sync>);

/// One realm's walker. Its calls are each answered as the walker linked in answers them: the same answer, the same
/// state left in the handles, the same work counted.
pub trait Walk: Send + Sync {
    /// The realm's map as its hosts read it.
    fn map(&self) -> Map;
    /// The doors any player opens and the NPCs' facts, which its steps and searches walk by: set once, before any.
    fn rules(&mut self, doors: &Doors, npcs: &Npcs);

    /// The bank `(x, y)` opens, by its index among the map's banks; whether it lies in a bank's area; and whether a
    /// bank stands there only on Kimchi.
    fn bank_at(&self, x: u32, y: u32) -> Option<usize>;
    fn in_bank_area(&self, x: u32, y: u32) -> bool;
    fn kimchi_only_bank(&self, x: u32, y: u32) -> bool;
    /// Whether a projectile's line passes from `(fx, fy)` to `(tx, ty)` (PathValidation.checkPath).
    fn line(&self, fx: u32, fy: u32, tx: u32, ty: u32) -> bool;
    /// The lines of fire from `(x, y)`: bit `(dy + r) * (2r + 1) + dx + r` for each tile within `r` by truncated
    /// pythagoras whose line from it passes. `r` is at most 5.
    fn fire_lines(&self, x: u32, y: u32, r: u32) -> u128;
    /// Tile `t`'s walking component; and per walking component, its component of the map (`u16::MAX` for none).
    fn component(&self, t: u32) -> Option<u16>;
    fn map_components(&self) -> Vec<u16>;
    /// The steps from `(x, y)` to where `site` is acted on, as its baked distances give them (`sites::FAR` past
    /// them); none for no such site.
    fn site_steps(&self, site: &Site, x: u32, y: u32) -> Option<u8>;
    /// The gate the realm's cut assumed open on transport `t`, in place of its own.
    fn assumed(&self, t: u32) -> Option<Vec<i32>>;

    /// A thread's scratch, and the work done with it so far, never reset.
    fn scratch(&self) -> Scratch;
    fn work(&self, s: &Scratch) -> u64;

    /// A thread's keys: of every transport the realm has.
    fn keys(&self) -> Keys;
    /// The key of an account that passes the realm's facts as `truth` says, carrying `pack` (item, amount).
    fn plan_key(&self, keys: &mut Keys, truth: &[bool], pack: &[(u32, u32)]) -> PlanKey;
    /// The profile of `key`, one of `keys`' own.
    fn profile(&self, keys: &Keys, key: &PlanKey) -> Option<Profile>;
    /// Why the realm's planner cannot plan for `p`, where it cannot.
    fn refuses(&self, p: &Profile) -> Option<String>;
    /// Whether two profiles plan alike, their funds too; and whether they share their funds' room.
    fn same_profile(&self, a: &Profile, b: &Profile) -> bool;
    fn same_funds(&self, a: &Profile, b: &Profile) -> bool;

    /// A new navigator.
    fn navigator(&self) -> Nav;
    /// `nav`'s commands this tick toward any of `goals`, for a bot `view` shows, planning as `p` (named `key` by the
    /// bot: another key plans again), into `out`.
    #[allow(clippy::too_many_arguments)]
    fn step(&self, nav: &mut Nav, s: &mut Scratch, p: &Profile, key: u64, view: &View, goals: &[u32], out: &mut Commands);
    /// `nav`'s commands this tick that take the action `e`.
    #[allow(clippy::too_many_arguments)]
    fn engage(&self, nav: &mut Nav, s: &mut Scratch, p: &Profile, key: u64, view: &View, e: &Engage, out: &mut Commands);
    /// The work `nav`'s last call spent.
    fn spent(&self, nav: &Nav, s: &Scratch) -> u64;

    /// Of `targets`, the one the bot `view` shows reaches soonest within `radius` steps, `prefer` among those as near;
    /// a shortest walk to it into `walk`.
    #[allow(clippy::too_many_arguments)]
    fn nearest_engaged(
        &self,
        s: &mut Scratch,
        view: &View,
        targets: &[Engage],
        radius: u32,
        prefer: Option<usize>,
        walk: &mut Vec<u32>,
    ) -> Option<Nearest>;
    /// Per mob of `targets`, the fewest steps from `from` to a tile it is acted on from, within `radius`, into `out`.
    #[allow(clippy::too_many_arguments)]
    fn reached_mobs(
        &self,
        s: &mut Scratch,
        from: u32,
        targets: &[ReachedMob],
        radius: u32,
        steps: bool,
        out: &mut Vec<Option<u32>>,
    );
    /// The most work `reached_mobs` of `targets` does.
    fn reached_mobs_most(&self, targets: &[ReachedMob], radius: u32, steps: bool) -> u64;
    /// The steps from `from` to `(x, y)`, or beside it where no step ends on it, within `radius`.
    fn reachable(&self, s: &mut Scratch, from: u32, x: u32, y: u32, radius: u32) -> Option<u32>;
}
