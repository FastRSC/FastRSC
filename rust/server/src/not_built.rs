//! What a "not built" refusal does.

use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, MobRef};

/// `not_built`: `stop` or `contain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Stop,
    Contain,
}

/// An `Unreachable`'s message starts so: a branch no caller takes, a guard inside a built member or a seam's default
/// before the boot sets it. It is no gap, so its message names the invariant that keeps it from being reached.
pub const UNREACHABLE_PREFIX: &str = "unreachable: ";

/// An `Unreachable`: `invariant` is why no caller gets here.
pub fn unreachable(invariant: &str) -> Fault {
    Fault::new(Kind::Unsupported, "fastrsc.server.Unreachable", Some(format!("{UNREACHABLE_PREFIX}{invariant}")))
}

/// A mob as the log names it: a player by its name, an NPC as `Npc.toString`, the world for none.
pub fn who(world: &GameWorld, m: Option<MobRef>) -> String {
    match m {
        None => "the world".to_string(),
        Some(MobRef::Npc(n)) => world.npc(n).to_string(),
        Some(MobRef::Player(p)) => format!("player {}", world.player_name(p)),
    }
}

impl GameWorld {
    /// What a "not built" refusal does: an `UnsupportedOperationException`, which fastrsc throws for a facade member
    /// or an engine path it has not ported. In tests and replays it stops the tick, so the gap shows
    /// ([`Mode::Stop`]). Live it is contained as upstream contains a plugin's exception ([`Mode::Contain`]): logged
    /// with the player and the action, and only that action fails, as `PluginHandler`'s task logs what its plugin
    /// throws and returns (PluginHandler.java:254-272), a throwing block counts as not blocking (:204-216), an event
    /// that throws is logged and stopped (GameTickEvent.java:57-64) and one player's tick that throws is skipped
    /// for the rest of that tick (Server.java:673-685); the tick and every other player go on.
    ///
    /// Gives `e` back when stopping; when containing, logs it loudly, naming `who` (the player, the NPC or the
    /// world) and `action` (the packet, plugin, event or phase), and returns for the caller to end that action as
    /// upstream's catch there ends it.
    pub fn contain(&mut self, e: Fault, who: &str, action: &str) -> Result<(), Fault> {
        if self.not_built == Mode::Stop {
            return Err(e);
        }
        let message = e.message.as_deref().unwrap_or("null");
        if e.exception == "fastrsc.server.Unreachable" {
            self.metrics.unreachable_contained();
            self.log(&format!("UNREACHABLE, contained: {action} of {who} failed: {message}"));
        } else {
            self.metrics.not_built_contained();
            self.log(&format!("NOT BUILT, contained: {action} of {who} failed: {message}"));
        }
        Ok(())
    }
}
