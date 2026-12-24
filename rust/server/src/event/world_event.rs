//! An event with no owner that runs once.

use super::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::GameWorld;

/// An event with no owner that runs once, upstream's `SingleEvent` (event/SingleEvent.java): a delay of 0 runs it in
/// the next event phase after it was added.
pub struct WorldEvent<F> {
    action: F,
}

impl<F: FnMut(&mut GameWorld) -> Result<(), Fault> + 'static> WorldEvent<F> {
    /// The event, for the store to hold.
    pub fn of(descriptor: &str, delay_ticks: i64, action: F) -> GameEvent {
        GameEvent::new(None, descriptor, Dedup::AllowMultiple, delay_ticks, Box::new(WorldEvent { action }))
    }
}

impl<F: FnMut(&mut GameWorld) -> Result<(), Fault> + 'static> Body for WorldEvent<F> {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        (self.action)(world)?;
        world.stop_event(id);
        Ok(())
    }
}
