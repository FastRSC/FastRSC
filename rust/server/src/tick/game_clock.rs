//! A world's two clocks, in milliseconds.

/// The host's clock, which a live world's wall clock reads: `System.currentTimeMillis()`.
pub trait WallClock {
    fn millis(&self) -> i64;
}

enum Wall {
    Stepped(i64),
    Live(Box<dyn WallClock>),
}

/// A world's two clocks, in milliseconds. Upstream reads one, the host's (`System.currentTimeMillis()`); the
/// reference too off lockstep, and under lockstep counts a tick's length per tick from its clock origin (reference
/// Server.java:1481-1485).
///
/// - The game clock is for time elapsed within one world, where the time of day does not matter: combat, NPC AI,
///   stat restoration, ground items, menus, every in-world timer. It is [`GAME_EPOCH`] plus a tick's length per tick
///   counted, live and in lockstep alike, so a timer fires on its tick however the ticks' starts wander (design §2).
///   Nothing on it is stored, sent, or compared across worlds.
/// - The wall clock is for what time it is, and for every time that outlives a session: a stored stamp or end (bans,
///   mutes, IP sanctions, account and log stamps, a cache key's timer), a time on the bus, a calendar read. Live it
///   is the host's clock; in lockstep or with a set clock origin, the recorded one: the origin plus a tick's length
///   per tick.
///
/// The world that owns the clock gives each read its tick count.
pub struct GameClock {
    game_tick: i32,
    wall: Wall,
}

/// The game clock at tick 0: 10^15 ms, the year 33,658 as a date, so a game time that leaks into a stored or shown
/// time is plain at a glance, and a stamp of 0 reads as long ago, as upstream's "never" does.
pub const GAME_EPOCH: i64 = 1_000_000_000_000_000;

impl GameClock {
    /// Lockstep, or a set clock origin (a replay, a test): the wall clock `origin` plus a tick's length a tick.
    pub fn stepped(origin: i64, game_tick: i32) -> GameClock {
        GameClock { game_tick, wall: Wall::Stepped(origin) }
    }

    /// A live world: the wall clock `wall`, the host's.
    pub fn live(game_tick: i32, wall: Box<dyn WallClock>) -> GameClock {
        GameClock { game_tick, wall: Wall::Live(wall) }
    }

    /// The game time: [`GAME_EPOCH`] plus a tick's length per tick counted, between ticks the coming tick's.
    pub fn game(&self, tick: i64) -> i64 {
        GAME_EPOCH + tick * i64::from(self.game_tick)
    }

    /// The wall time.
    pub fn wall(&self, tick: i64) -> i64 {
        match &self.wall {
            Wall::Stepped(origin) => origin + tick * i64::from(self.game_tick),
            Wall::Live(wall) => wall.millis(),
        }
    }
}
