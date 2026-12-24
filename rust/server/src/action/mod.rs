//! What a player does beyond its walk: the reach tests, the walk-to action a packet sets and the tick runs on
//! arrival, following, the resets, and the core's stand-in for the triggers no content takes.

pub mod actions;
pub mod core_triggers;
pub mod following;
pub mod movement;
pub mod reach;
pub mod walk_to_action;

pub use core_triggers::{CoreTriggers, Native, Waiting};
pub use walk_to_action::{Arrival, Type, WalkToAction, WalkToId};
