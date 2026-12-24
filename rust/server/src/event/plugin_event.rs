//! A plugin's action as upstream queues it: where content's scripts enter the store.

use super::{Body, Dedup, EventId, GameEvent, Stopper};
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef, PlayerId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The plugin's run, upstream's `PluginTask` as its `PluginTickEvent` drives it. Content's side of the seam: a
/// script is one of these, polled once each run of its event, and the engine knows nothing else of it.
pub trait Task: 'static {
    /// One run of the event (PluginTickEvent.java:27-58): true once the plugin has finished.
    fn tick(&mut self, world: &mut GameWorld) -> Result<bool, Fault>;

    /// The event stopped (a logout, an exception): the plugin never runs again (PluginTickEvent.java:61-64). A stop
    /// the task's own tick makes reaches here once that tick returns, before anything else of the event's run; a
    /// task that must hear of it inside the call gives a [`Task::stopper`] instead.
    fn stop(&mut self, _world: &mut GameWorld) {}

    /// Asked once, as the event is made: what hears of each stop in place of [`Task::stop`], at once, a stop the
    /// task's own tick makes among them. None for a task that [`Task::stop`] serves.
    fn stopper(&mut self) -> Option<Box<dyn Stopper>> {
        None
    }
}

/// The task between its event's run and its stop.
struct Shared {
    task: RefCell<Box<dyn Task>>,
    /// Stops that came while the task's tick was under way.
    owed: Cell<u32>,
}

impl Shared {
    fn settle(&self, world: &mut GameWorld) {
        while self.owed.get() > 0 {
            self.owed.set(self.owed.get() - 1);
            self.task.borrow_mut().stop(world);
        }
    }
}

struct TaskStop(Rc<Shared>);

impl Stopper for TaskStop {
    fn stopped(&mut self, world: &mut GameWorld) {
        match self.0.task.try_borrow_mut() {
            Ok(mut task) => task.stop(world),
            Err(_) => self.0.owed.set(self.0.owed.get() + 1),
        }
    }
}

/// A plugin's action as upstream queues it (`PluginHandler.invokePluginAction`, PluginHandler.java: 232-305): a
/// `PluginTickEvent` named `<Plugin class>.on<Trigger>`, one per player and name, no delay, so it runs in the
/// player's event pass every tick from the one it was queued in. Each run is one run of its task; the event stops on
/// the tick the task finishes (the reference retires a finished plugin on its own tick in lockstep, reference
/// PluginTickEvent.java:55-62), and leaves the store at that tick's cleanup. Until then a second one under the same
/// name is refused, so a second click of the same kind does nothing while the first plugin runs.
pub struct PluginEvent {
    shared: Rc<Shared>,
}

impl PluginEvent {
    /// The event, for the store to hold.
    pub fn of(owner: PlayerId, username_hash: i64, plugin_name: &str, mut task: Box<dyn Task>) -> GameEvent {
        let own = task.stopper();
        let shared = Rc::new(Shared { task: RefCell::new(task), owed: Cell::new(0) });
        let stopper = own.unwrap_or_else(|| Box::new(TaskStop(shared.clone())));
        GameEvent::new(Some(MobRef::Player(owner)), plugin_name, Dedup::OnePerMob, 0, Box::new(PluginEvent { shared }))
            .of_player(username_hash)
            .on_stop(stopper)
    }

    /// A plugin that finishes in its first run.
    pub fn once(
        owner: PlayerId,
        username_hash: i64,
        plugin_name: &str,
        action: impl FnOnce(&mut GameWorld) -> Result<(), Fault> + 'static,
    ) -> GameEvent {
        PluginEvent::of(owner, username_hash, plugin_name, Box::new(Once(Some(Box::new(action)))))
    }
}

type Action = Box<dyn FnOnce(&mut GameWorld) -> Result<(), Fault>>;

struct Once(Option<Action>);

impl Task for Once {
    fn tick(&mut self, world: &mut GameWorld) -> Result<bool, Fault> {
        if let Some(action) = self.0.take() {
            action(world)?;
        }
        Ok(true)
    }
}

impl Body for PluginEvent {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let done = self.shared.task.borrow_mut().tick(world);
        self.shared.settle(world);
        if done? {
            world.stop_event(id);
        }
        Ok(())
    }
}
