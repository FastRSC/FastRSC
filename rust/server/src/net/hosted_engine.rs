//! The game thread's side of the hosted engine's links (docs/hosted-engine.md §2): the world as its host attached it
//! to the links ([`HostedEngine`], `net::engine_world::EngineWorld` in a host), and what the world's links ask of the
//! game as a tick ends ([`TickHooks`], `EngineWorld.Hooks` in Java), each seat named by its accept ordinal. The engine
//! holds no link: a host without one attaches none. A deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::Out;
use crate::feed::engine_wire::EngineWire;
use crate::persist::hosted_memory::Loaded;

/// The world as the hosted engine's links serve it.
pub trait HostedEngine {
    /// Whether any link is served: the world's feed is then wanted for its WORLD sections.
    fn served(&self) -> bool;

    /// Whether a link waits for a snapshot of the world: the next sample is to be a full one.
    fn wants_snapshot(&self) -> bool;

    /// Whether a seat's bot cares about chat: the WORLD sections carry it.
    fn wants_chat(&self) -> bool;

    /// Tick `tick` ends: each link is sent the world's frame, its WORLD section from `world`.
    fn tick_end(&self, tick: i32, world: Option<&mut EngineWire>, hooks: &mut dyn TickHooks);

    /// Leaves the links: the world is closing.
    fn close(&self);
}

/// What the links ask of the game as a tick ends, on the game thread.
pub trait TickHooks {
    /// The player of seat `seat` as `out` takes it, `[index, x, y, flags]` (`EngineFrames.WALKING`); false for a seat
    /// with no player in the world.
    fn self_of(&mut self, seat: u32, out: &mut [i32; 4]) -> bool;

    /// The indices of the NPCs the world hides from the player of `seat` (`ViewUpdater.npcHidden`), as
    /// `HostedGenerator.HIDDEN_NPCS` has them, onto `out`. Called for a seat in the world, each tick.
    fn hidden_npcs(&mut self, seat: u32, out: &mut Vec<i32>);

    /// The player of `seat`, in the world, has its views checked: from the next tick on, what its view holds into
    /// `records` (`HostedGenerator.VIEW_CHECK`).
    fn check_view(&mut self, seat: u32, records: &mut Out);

    /// The bot of `seat`, in the world, cares about `interests` from the next tick on.
    fn interests(&mut self, seat: u32, interests: i32);

    /// The memory of the hosted bot of `seat`, its player in the world, as kept: to `done`, on the game thread, none
    /// where it could not be read.
    fn load_memory(&mut self, seat: u32, done: Box<dyn FnOnce(Option<Loaded>) + Send>);

    /// The slots of the world a login may take now: those its players and the joins held for it leave. A host with no
    /// limit takes any.
    fn free_slots(&mut self) -> i64 {
        i64::MAX
    }
}
