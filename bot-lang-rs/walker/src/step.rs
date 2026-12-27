//! A bot's step as the host reads it: the commands a tick sends, what it acts on, and the doors any player opens.

/// The doors and gates any player opens for good with a click, by id: the server swaps them for their open forms with
/// no timer (DoorAction.java:268, :460 for boundaries; :1166, :1196 for scenery). A host fills it from its game data.
#[derive(Clone, Debug, Default)]
pub struct Doors {
    /// Boundary ids.
    pub walls: Vec<u16>,
    /// Scenery ids, each with its width and height as its def gives them.
    pub gates: Vec<(u16, u8, u8)>,
}

/// A click on a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A boundary on the edge `(x, y, dir)`.
    Wall { x: u16, y: u16, dir: u8 },
    /// A scenery anchored at `(x, y)`.
    Scenery { x: u16, y: u16 },
}

/// What the host acts on: a mob by its server index, or a thing by where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Npc(u16),
    Player(u16),
    Scenery { x: u16, y: u16, id: u16, dir: u8 },
    Wall { x: u16, y: u16, id: u16, dir: u8 },
    Ground { x: u16, y: u16, id: u16 },
}

/// The action the host takes on its target, by the reach its handler tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// On a mob within the rule's reach: talk, an NPC's command, a melee attack or an item used on it
    /// (`Rule::Melee`), a ranged attack (`Rule::Range`), a trade (`Rule::Trade`).
    Mob(crate::engage::Rule),
    /// A spell on a mob or a ground item, within `SPELL_RANGE` and a projectile's line (SpellHandler.java:1378); on
    /// a mob, cast at once in a fight (EngageOps.castOn), where the server drops one out of reach
    /// (WalkToAction.java:94-96).
    Cast,
    /// A scenery's or a boundary's command, or an item used on one (`act::at_scenery`, `act::at_boundary`).
    Object,
    /// A spell on scenery: the server tests no reach (SpellHandler.java:522-536); the scenery is in view.
    CastOnScenery,
    /// A ground item taken, an item used on it, or a tinderbox used on it; a take's widening is the step's to read.
    Ground(crate::act::GroundAct),
}

/// An action the host takes this tick: on `target`, with `act`'s reach. `breaks_off` sends a walk onto the bot's own
/// tile ahead of it in a fight, which ends the fight once the server lets it (EngageOps.engageClick's `breakOff`,
/// StayWalk.ahead).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engage {
    pub target: Target,
    pub act: Act,
    pub breaks_off: bool,
}

/// The most targets `nearest_engaged` takes in one call.
pub const MAX_NEAREST_TARGETS: usize = 256;

/// The farthest a mob is shown a bot, by truncated pythagoras: `VIEW_DISTANCE * 8 - 1` (ViewUpdater.mobInRange,
/// Mob.withinRange, Mob.java:367-372; `view_distance: 2`), the authentic client's 15 (`withinAuthenticRange`) not
/// tested past it at that view distance.
pub const MOB_VIEW: u32 = 15;

/// Whether the server shows a bot on `(bx, by)` a mob on `(x, y)` (`MOB_VIEW`).
pub fn in_mob_view(bx: u32, by: u32, x: u32, y: u32) -> bool {
    let (dx, dy) = (bx.abs_diff(x) as u64, by.abs_diff(y) as u64);
    dx * dx + dy * dy < (MOB_VIEW as u64 + 1).pow(2)
}

/// `nearest_engaged`'s answer: the target's index and its steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nearest {
    pub target: usize,
    pub steps: u32,
}

/// A mob `reached_mobs` is asked of: its tile, and the reach it is acted on from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachedMob {
    pub x: u16,
    pub y: u16,
    pub reach: MobReach,
}

/// The reach of an action on a mob: a melee one's (`engage::Rule::Melee`), or a projectile's line from the tile to the
/// mob, and with `both` back, of a radius (at most `near::LINES_MOST`) by the server's distance or, `square`, on
/// either axis (`Rule::Range` is neither, `Rule::Trade` both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobReach {
    Melee,
    Line { radius: u32, square: bool, both: bool },
}

/// A command the step sends this tick, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// Walk over `Commands::tiles`, the next one first.
    Walk,
    /// Click a door.
    Click(Click),
    /// The host's action (`Engage`).
    Fire,
    /// Take the transport now: the bot stands on its entry, or anywhere for a cast. For a host that takes its
    /// crossings itself (`Navigator::take_crossings` not called), and for one no interpreter takes (`cross::declared`).
    Take { transport: u32, landing: u32 },
    /// A crossing's command (`cross::Act`).
    Cross(crate::cross::Act),
    /// The crossing's tries ended the same way `cross::FAILS` times in a row; it is tried on, the route planned again.
    /// One nothing here takes (`cross::step`'s error: no item, not reached, worn) keeps its route and is begun again.
    /// `note` says what a routine of the walker's gave up on (`bespoke`), or `Note::None`.
    Stuck { transport: u32, why: crate::cross::Why, note: crate::cross::Note },
    /// Bank here; call `Navigator::banked` once done.
    Bank { at: u32 },
    /// Send nothing this tick: this NPC blocks the walk's next tile, no walk round it found (`Command::NpcBlocking`).
    NpcBlocking { npc: u16, id: u16 },
    /// Send nothing this tick.
    Wait,
    /// The bot stands on a goal tile.
    Arrived,
    /// No route reaches the goal from here, or the target is not in view.
    NoRoute,
}

/// A tick's commands, at most `MAX_COMMANDS`, a walk among them at most once. Kept by the host, so its room stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commands {
    pub outs: Vec<Out>,
    pub tiles: Vec<u32>,
}

/// The most commands a tick sends.
pub const MAX_COMMANDS: usize = 4;

impl Commands {
    pub fn clear(&mut self) {
        self.outs.clear();
        self.tiles.clear();
    }

    pub fn walk(&mut self, tiles: &[u32]) {
        debug_assert!(!self.outs.contains(&Out::Walk), "one walk a tick");
        self.tiles.extend_from_slice(tiles);
        self.push(Out::Walk);
    }

    pub fn push(&mut self, out: Out) {
        debug_assert!(self.outs.len() < MAX_COMMANDS);
        self.outs.push(out);
    }

    /// The walk's first tile, when its only command is a walk clicking no door: a walk the action may ride.
    pub fn plain_walk(&self) -> Option<u32> {
        (self.outs == [Out::Walk]).then(|| self.tiles.first().copied()).flatten()
    }
}

/// A new plan's price in work units (`Navigator::allow`), whatever planner runs it (the table's on a host, a search
/// of the graph's in the lab or hbj) and however long it runs: four shares of 2000 units (a share 42 us of one core,
/// a bot's per tick at 12k bots). A plan is bounded by construction (round 31: the hosted plan's whole worst case,
/// cold, under the price's time), so counted work is no part of it; lab and live charge the same.
pub const PLAN_PRICE: u64 = 4 * 2000;
