//! One tick's timings, for a host that keeps them.

/// One tick on the game thread: its phases' durations in nanoseconds and what the update phase handed to the
/// connections' writers. Nothing in the tick reads it; with no [`TickSink`], the tick reads no clock for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TickEvent {
    pub tick: i64,
    pub players: i32,
    pub npcs: i32,
    /// The custom walk polls, the backbone, the auction house, the pre-login pass, the login executor.
    pub between: i64,
    /// NPC stat restoration, the non-player events, the joins.
    pub events: i64,
    pub npc_ai: i64,
    /// Each player's packets, walk-to, events and step, in PID order.
    pub player_ticks: i64,
    /// Pidless catching and the global messages.
    pub global: i64,
    pub logouts: i64,
    /// Each player's view update, time-outs and flush.
    pub updates: i64,
    /// The flags' reset, event removal, the combat vacuum, the digest.
    pub cleanup: i64,
    /// Bytes handed to the connections' writers in the update phase.
    pub flushed: i64,
    /// Viewers whose scenery and boundary passes were skipped; whose passes ran because they stood in another
    /// 8-tile cell; because their visible regions changed; because an object nearby was added or removed.
    pub scenery_settled: i32,
    pub scenery_cell: i32,
    pub scenery_regions: i32,
    pub scenery_objects: i32,
}

/// Where a host keeps each tick's timings, and the monotonic clock they are read on.
pub trait TickSink {
    fn nanos(&self) -> i64;

    /// A tick starts: what the sink reads beside the clock at each end of it (its thread's CPU, say).
    fn begin(&mut self) {}

    fn tick(&mut self, e: &TickEvent);
}

/// A tick's timings under way.
pub struct Timing {
    pub event: TickEvent,
    mark: i64,
}

impl Timing {
    /// Starts the event and its first phase.
    pub fn start(now: i64) -> Timing {
        Timing { event: TickEvent::default(), mark: now }
    }

    /// The time since the last split, and the clock moved on to `now`.
    pub fn split(&mut self, now: i64) -> i64 {
        let d = now.wrapping_sub(self.mark);
        self.mark = now;
        d
    }
}
