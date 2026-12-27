//! The NPCs' facts a walk reads, and which of them block a player.

use bot_view::View;

/// How far from a player the server shows NPCs, in tiles: `view_distance: 2` (uranium.conf:104, rsccoleslaw.conf:106)
/// times 8, less one (Mob.java:369).
pub const NPC_VIEW: u32 = 15;

/// Half-side of the square the bodies are stamped in round the bot (Berth.RADIUS): the view and the ghosts' steps past
/// it.
pub const RADIUS: u32 = NPC_VIEW + 3;

/// Which live NPCs a player may not step onto, by the world's `npc_blocking` mode (0 to 4, PathValidation.java:672-684):
/// uranium.conf:200 sets 2, rsccoleslaw.conf:202 sets 0, and the server's default is 2 (ServerConfiguration.java:606).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocking {
    None,
    /// An aggressive NPC (`NpcFact::is_aggressive`) blocks a player under twice its level plus one.
    AggressiveToLevel,
    /// Any aggressive NPC.
    Aggressive,
    Attackable,
    All,
}

impl Blocking {
    /// The mode `mode` selects; `None` for one the server does not know, as it does.
    pub fn of_mode(mode: u32) -> Blocking {
        match mode {
            1 => Blocking::AggressiveToLevel,
            2 => Blocking::Aggressive,
            3 => Blocking::Attackable,
            4 => Blocking::All,
            _ => Blocking::None,
        }
    }

    /// The mode that selects it (`of_mode`).
    pub fn mode(self) -> u32 {
        match self {
            Blocking::None => 0,
            Blocking::AggressiveToLevel => 1,
            Blocking::Aggressive => 2,
            Blocking::Attackable => 3,
            Blocking::All => 4,
        }
    }
}

/// An NPC definition as the walk reads it, from the world's NPC definitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcFact {
    pub attackable: bool,
    pub aggressive: bool,
    pub level: u16,
}

/// The world's NPC definitions and its blocking mode, read only and shared by every bot of the world.
#[derive(Clone, Debug)]
pub struct Npcs {
    facts: Vec<Option<NpcFact>>,
    pub blocking: Blocking,
    /// How far from the bot an NPC bears on its walk at most, in tiles: its body inside the square (`RADIUS`).
    pub reach: u32,
}

impl NpcFact {
    /// The server's `isAggressive`: aggressive and attackable (NPCDef.java:191-193).
    pub fn is_aggressive(&self) -> bool {
        self.aggressive && self.attackable
    }
}

impl Npcs {
    pub fn new(facts: Vec<Option<NpcFact>>, blocking: Blocking) -> Npcs {
        Npcs { facts, blocking, reach: RADIUS }
    }

    /// The facts by NPC id.
    pub fn facts(&self) -> &[Option<NpcFact>] {
        &self.facts
    }

    /// None known, none blocking.
    pub fn none() -> Npcs {
        Npcs::new(Vec::new(), Blocking::None)
    }

    /// Whether the facts know NPCs of `id`.
    pub fn knows(&self, id: u16) -> bool {
        self.fact(id).is_some()
    }

    pub fn fact(&self, id: u16) -> Option<NpcFact> {
        self.facts.get(id as usize).copied().flatten()
    }

    /// Whether a live NPC of `id` blocks a player of `level` (0: unknown, below every NPC's). An unknown id blocks
    /// only under `All` (PathValidation.java:672-684).
    pub fn blocks(&self, id: u16, level: u32) -> bool {
        self.fact_blocks(self.fact(id), level)
    }

    pub fn fact_blocks(&self, f: Option<NpcFact>, level: u32) -> bool {
        match self.blocking {
            Blocking::None => false,
            Blocking::AggressiveToLevel => f.is_some_and(|f| f.is_aggressive() && level < 2 * f.level as u32 + 1),
            Blocking::Aggressive => f.is_some_and(|f| f.is_aggressive()),
            Blocking::Attackable => f.is_some_and(|f| f.attackable),
            Blocking::All => true,
        }
    }

    /// Whether an NPC of `id` may block a player of some level: an NPC kept as a ghost once it leaves the view
    /// (MutableGameState.despawnNpc).
    pub fn ghosts(&self, id: u16) -> bool {
        self.blocks(id, 0)
    }
}

/// The skills `combat_level` reads: Attack, Defense, Strength, Hits, Ranged, Prayer and Magic, in the server's order.
pub const COMBAT_SKILLS: usize = 7;

/// The combat level of the view's base levels, with Ranged, Prayer and Magic counting (Formulae.java:424,
/// AccountFacts.combatLevel); 0 when Attack, Defense, Strength and Hits are all 0 or unknown.
pub fn combat_level(view: &View) -> u32 {
    combat_level_of(|i| view.skills.get(i).map_or(0, |&(_, b)| b as u32))
}

/// `combat_level` of the base levels `base` gives by skill, in the server's order.
pub fn combat_level_of(base: impl Fn(usize) -> u32) -> u32 {
    let (att, def, str, hits, range, pray, magic) = (base(0), base(1), base(2), base(3), base(4), base(5), base(6));
    if att + def + str + hits == 0 {
        return 0;
    }
    let attack = (att + str) as f64;
    let defense = (def + hits) as f64;
    let mage = (pray + magic) as f64 / 8.0;
    let level = if attack < range as f64 * 1.5 {
        (2.0 * defense + 3.0 * range as f64) / 8.0 + mage
    } else {
        (attack + defense) / 4.0 + mage
    };
    level.floor() as u32
}
