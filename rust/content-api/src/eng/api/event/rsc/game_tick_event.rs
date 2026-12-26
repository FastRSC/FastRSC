//! `GameTickEvent` (event/rsc/GameTickEvent.java): an event content made, which is one of the engine's events whose
//! body is content's `run`.

use crate::api::event::delayed_event::{DelayedEvent, DelayedEventHooks};
use crate::api::event::restartable_delayed_event::{RestartableDelayedEvent, RestartableDelayedEventHooks};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::event::rsc::immediate_event::{ImmediateEvent, ImmediateEventHooks};
use crate::api::event::rsc::single_tick_event::{SingleTickEvent, SingleTickEventHooks};
use crate::api::event::single_event::{SingleEvent, SingleEventHooks};
use crate::api::model::entity::player::player::Player;
use crate::cx::{Cx, WorldContent};
use crate::eng::api::event::rsc::game_state_event::{self, States};
use crate::eng::rt::detached::{self, Draw};
use crate::eng::{handles, world};
use crate::fault::Result;
use crate::handle::{Handle, HandleType};
use fastrsc_server::event::{Body, Dedup, EventId, GameEvent, Listing, Stopper};
use fastrsc_server::fault::Fault as EngineFault;
use fastrsc_server::model::{GameWorld, MobRef, PlayerId};
use fastrsc_server::rng::StreamId;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// What the event's class overrides.
pub(crate) enum Run {
    Delayed(Rc<dyn DelayedEventHooks>),
    /// `SingleEvent.run` (SingleEvent.java:37-40): the action, then the event runs no longer.
    Single(Rc<dyn SingleEventHooks>),
    Restartable(Rc<dyn RestartableDelayedEventHooks>),
    /// `SingleTickEvent.run` (SingleTickEvent.java:9-12): the action, then the event runs no longer.
    Immediate(Rc<dyn ImmediateEventHooks>),
    /// `SingleTickEvent.run` (SingleTickEvent.java:21-24), of an anonymous class content made.
    Tick(Rc<dyn SingleTickEventHooks>),
    /// `GameStateEvent.run` (GameStateEvent.java:38-59).
    State(Rc<States>),
    /// A class of the facade's own whose `run` is its own: the projectile events, `ObjectRemover`,
    /// `UndergroundPassMessages` and the rest.
    Class(Rc<dyn ClassRun>),
    /// The `run` of a class of the facade's own (`FireCannonEvent`, `Mob`'s possession events).
    Facade(Rc<dyn FacadeRun>),
}

/// The `run` of an event class of the facade's own, and the name the store knows the event by.
pub(crate) trait ClassRun {
    /// `getClass().getName()`, or the engine's name for its own kind of one of exactly that kind (GameEvent.java:81-87).
    fn java_class(&self) -> &'static str;
    /// `run`, which stops the event itself where Java's does.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()>;
}

/// A `GameTickEvent` subclass the facade itself declares, whose fields its makers read ([`facade_of`]).
pub(crate) trait FacadeRun: Any {
    /// `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    /// `rngName()` (GameTickEvent.java): the class's simple name, an anonymous class's descriptor.
    fn rng_name(&self) -> &'static str;
    /// `run()`, `this` the event.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()>;
}

impl Run {
    /// `getClass().getName()` of the anonymous class.
    fn java_class(&self) -> &'static str {
        match self {
            Run::Delayed(hooks) => hooks.java_class(),
            Run::Single(hooks) => hooks.java_class(),
            Run::Restartable(hooks) => hooks.java_class(),
            Run::Immediate(hooks) => hooks.java_class(),
            Run::Tick(hooks) => hooks.java_class(),
            Run::State(states) => states.java_class,
            Run::Class(class) => class.java_class(),
            Run::Facade(run) => run.java_class(),
        }
    }

    fn once(&self) -> bool {
        matches!(self, Run::Single(_) | Run::Immediate(_) | Run::Tick(_))
    }
}

/// The facade's fields of an event content made, which outlive the engine's event.
pub(crate) struct Made {
    /// The engine's event; none while the constructor runs.
    id: Cell<Option<EventId>>,
    this: Cell<Option<Handle>>,
    pub(crate) owner: Option<MobRef>,
    /// `RestartableDelayedEvent.reset`, which content calls on the event it holds.
    pub(crate) reset: Option<Rc<dyn RestartableDelayedEventHooks>>,
    /// `getDescriptor`.
    pub(crate) descriptor: String,
    /// A `GameStateEvent`'s states.
    pub(crate) states: Option<Rc<States>>,
    /// The mobs the event names, which it holds until it stops, as Java's fields keep their objects.
    held: std::cell::RefCell<Vec<MobRef>>,
    /// The fields of a class of the facade's own.
    facade: Option<Rc<dyn Any>>,
    /// The regions the event was made under, which it holds while the store keeps it.
    pub(crate) lifetime: Rc<Lifetime>,
}

/// The regions an event was made under, and so what content made that its run reads: held while the store keeps
/// the event, or while an add of it waits; else content alone keeps them, and they go once it is done with them, as
/// Java's collector takes what nothing reaches.
pub(crate) struct Lifetime {
    regions: Vec<Weak<crate::regions::Region>>,
    held: RefCell<Vec<Rc<crate::regions::Region>>>,
}

impl Lifetime {
    /// The regions still here, for the event's run or its stop.
    fn alive(&self) -> Vec<Rc<crate::regions::Region>> {
        self.regions.iter().filter_map(Weak::upgrade).collect()
    }
}

impl Listing for Lifetime {
    fn listed(&self, in_store: bool) {
        if !in_store {
            // Out of the borrow: a region let go here may free objects whose own drops reach this one.
            let held = std::mem::take(&mut *self.held.borrow_mut());
            drop(held);
        } else if self.held.borrow().is_empty() {
            *self.held.borrow_mut() = self.alive();
        }
    }
}

/// What content keeps of an event it made, an object of the region the event was made in: it goes with the
/// region, after which nothing of content's reaches the event, and the event's maker lets it go
/// (`GameWorld::makers_gone`).
struct Maker {
    id: EventId,
    gone: Rc<RefCell<Vec<EventId>>>,
}

impl Drop for Maker {
    fn drop(&mut self) {
        self.gone.borrow_mut().push(self.id);
    }
}

impl Made {
    pub(crate) fn id(&self) -> EventId {
        self.id.get().expect("an event's id is set as it is made")
    }

    /// `getOwner` of an event whose owner is declared a player.
    pub(crate) fn owner_player(&self) -> Option<Player> {
        match self.owner {
            Some(MobRef::Player(p)) => Some(handles::player(p)),
            _ => None,
        }
    }

    pub(crate) fn this(&self) -> Handle {
        self.this.get().expect("an event's handle is set as it is made")
    }

    /// The event's handle for content that found it in the store, which may keep it past the store: its regions
    /// then live for the world's life.
    pub(crate) fn found(&self) -> Handle {
        for r in self.lifetime.alive() {
            r.pin();
        }
        self.this()
    }
}

struct Content {
    content: Rc<WorldContent>,
    made: Rc<Made>,
    run: Run,
    descriptor: String,
    /// `madeFor`: the player whose script, or whose event, made this one. What it hands over is that player's, and the
    /// two sides are saved together (docs/item-integrity.md §14),
    /// a deliberate deviation (design §2, D-handovers-saved-together). The engine's event holds the player's object
    /// while it is in the store (`GameEvent::made_for`), so the player is there for the run once it has left the world.
    made_for: Option<PlayerId>,
    /// `pluginStream`.
    plugin: Option<StreamId>,
}

impl Content {
    /// `rngStream` (GameTickEvent.java:89-102). An anonymous class has no simple name, so the stream is named by
    /// the descriptor.
    fn draw(&self, world: &GameWorld) -> Draw {
        if let Some(s) = self.plugin {
            return Draw::Stream(s);
        }
        let name = match &self.run {
            Run::Facade(run) => run.rng_name(),
            _ => &self.descriptor,
        };
        let purpose = format!("event:{name}");
        match self.made.owner {
            Some(MobRef::Npc(n)) => Draw::Named(format!("{purpose}@npc"), i64::from(world.npc(n).index)),
            Some(MobRef::Player(p)) => Draw::Named(purpose, world.player(p).username_hash),
            None => Draw::Named(purpose, 0),
        }
    }
}

impl Body for Content {
    /// `invoke` (GameTickEvent.java:82-86).
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> std::result::Result<(), EngineFault> {
        let draw = self.draw(world);
        let result = {
            let _bound = self.content.event.bind(self.made_for, draw, self.plugin);
            let cx = Cx::new(self.content.clone());
            let this = self.made.this();
            let regions = self.made.lifetime.alive();
            let _in = crate::regions::enter_held(&regions);
            cx.lend(world, || match &self.run {
                Run::Delayed(hooks) => hooks.run(&cx, DelayedEvent::of(this)),
                Run::Single(hooks) => hooks.action(&cx, SingleEvent::of(this)),
                Run::Restartable(hooks) => hooks.run(&cx, RestartableDelayedEvent::of(this)),
                Run::Immediate(hooks) => hooks.action(&cx, ImmediateEvent::of(this)),
                Run::Tick(hooks) => hooks.action(&cx, SingleTickEvent::of(this)),
                Run::State(states) => game_state_event::run(&cx, id, states),
                Run::Class(class) => class.run(&cx, this),
                Run::Facade(run) => run.run(&cx, this),
            })
        };
        result.map_err(|f| f.to_engine())?;
        if self.run.once() {
            world.stop_event(id);
        }
        Ok(())
    }

    fn shared(&self) -> Option<Rc<dyn Any>> {
        Some(self.made.clone())
    }
}

/// Java keeps a stopped event for as long as content holds it; here the arena lets it go once it has stopped and
/// left the store, after which it reads as a stopped event.
struct Release {
    made: Rc<Made>,
    content: Rc<WorldContent>,
}

impl Stopper for Release {
    /// A state event's `stop` runs its cleanup state after the flag is cleared (GameStateEvent.java:61-68). What
    /// the cleanup throws past its own catch is a refusal of the port, which is the tick's to end on at the
    /// event's next run.
    fn stopped(&mut self, world: &mut GameWorld) {
        if let Some(states) = &self.made.states {
            let cx = Cx::new(self.content.clone());
            let regions = self.made.lifetime.alive();
            let _in = crate::regions::enter_held(&regions);
            if let Err(f) = cx.lend(world, || game_state_event::cleanup(&cx, states)) {
                states.refused.replace(Some(f));
            }
        }
        for m in self.made.held.take() {
            world.release_mob(Some(m));
        }
        world.events.release(self.made.id());
    }

    fn dropped(&mut self, world: &mut GameWorld) {
        for m in self.made.held.take() {
            world.release_mob(Some(m));
        }
    }
}

/// A mob the event's fields name, held until the event stops.
pub(crate) fn hold(cx: &Cx, event: Handle, m: MobRef) -> Result<()> {
    let made = made(cx, event)?;
    world(cx, |w| w.hold_mob(Some(m)));
    made.held.borrow_mut().push(m);
    Ok(())
}

/// `new GameTickEvent(world, owner, ticks, descriptor, duplicationStrategy)` (GameTickEvent.java:46-55) of an
/// anonymous class of `F`. The store names an event by its class (GameEvent.java:71), which is the binary name
/// the hooks carry.
pub(crate) fn make<F: HandleType + 'static>(
    cx: &Cx,
    owner: Option<MobRef>,
    ticks: i64,
    descriptor: &str,
    strategy: DuplicationStrategy,
    run: Run,
) -> Result<F> {
    let made_for = detached::acting(cx);
    let plugin = detached::plugin_stream(cx);
    let name = run.java_class().to_string();
    let dedup = match strategy {
        DuplicationStrategy::ONE_PER_MOB => Dedup::OnePerMob,
        DuplicationStrategy::ONE_PER_SERVER => Dedup::OnePerServer,
        DuplicationStrategy::ALLOW_MULTIPLE => Dedup::AllowMultiple,
    };
    let reset = match &run {
        Run::Restartable(hooks) => Some(hooks.clone()),
        _ => None,
    };
    let states = match &run {
        Run::State(states) => Some(states.clone()),
        _ => None,
    };
    let facade = match &run {
        Run::Facade(run) => Some(run.clone() as Rc<dyn Any>),
        _ => None,
    };
    let lifetime = Rc::new(Lifetime {
        regions: crate::regions::held().iter().map(Rc::downgrade).collect(),
        held: RefCell::default(),
    });
    let this: F = cx.content().heap.alloc(Made {
        lifetime: lifetime.clone(),
        id: Cell::new(None),
        this: Cell::new(None),
        owner,
        reset,
        descriptor: descriptor.to_string(),
        states,
        held: Default::default(),
        facade,
    });
    let made = made(cx, this.handle())?;
    made.this.set(Some(this.handle()));
    let body = Content {
        content: cx.content().clone(),
        made: made.clone(),
        run,
        descriptor: descriptor.to_string(),
        made_for,
        plugin,
    };
    let id = world(cx, |w| {
        let mut event = GameEvent::new(owner, name, dedup, ticks, Box::new(body))
            .on_stop(Box::new(Release { made: made.clone(), content: cx.content().clone() }))
            .on_listed(lifetime);
        if let Some(MobRef::Player(p)) = owner {
            event = event.of_player(w.player(p).username_hash);
        }
        let id = w.events.make(event.made_for(made_for));
        (id, w.events.maker_gone_queue())
    });
    let (id, gone) = id;
    made.id.set(Some(id));
    let _maker: GameTickEvent = cx.content().heap.alloc(Maker { id, gone });
    Ok(this)
}

/// `getDescriptor` of an event of the store's that content made; none for an engine event.
pub fn descriptor(event: &GameEvent) -> Option<String> {
    Some(event.shared()?.downcast::<Made>().ok()?.descriptor.clone())
}

/// The fields of the event `id` of the facade's class `T`, while it is the store's or its maker's; none for another
/// event.
pub(crate) fn facade_of<T: 'static>(w: &GameWorld, id: EventId) -> Option<Rc<T>> {
    w.events.get(id)?.shared()?.downcast::<Made>().ok()?.facade.clone()?.downcast::<T>().ok()
}

/// The fields of `event`, an event of the facade's class `T`; a `ClassCastException` for another.
pub(crate) fn facade<T: 'static>(cx: &Cx, event: Handle) -> Result<Rc<T>> {
    made(cx, event)?
        .facade
        .clone()
        .and_then(|f| f.downcast::<T>().ok())
        .ok_or_else(|| crate::fault::Fault::new(crate::fault::Throwable::ClassCastException))
}

/// `setDelayTicks` (GameTickEvent.java) of the event content made.
pub(crate) fn set_delay_ticks(cx: &Cx, event: Handle, ticks: i64) -> Result<()> {
    let id = made(cx, event)?.id();
    world(cx, |w| w.events.set_delay_ticks(id, ticks));
    Ok(())
}

/// `GameEventHandler.add` of the event content made.
pub(crate) fn add(cx: &Cx, event: Handle) -> Result<()> {
    let id = made(cx, event)?.id();
    world(cx, |w| {
        if w.events.get(id).is_some() {
            w.add_made_event(id);
        }
    });
    Ok(())
}

/// The fields of an event content made.
pub(crate) fn made(cx: &Cx, event: Handle) -> Result<Rc<Made>> {
    cx.content().heap.get::<Made>(event)
}

/// `stop` (GameTickEvent.java:118-125); a state event's, with what its cleanup state refused.
pub(crate) fn stop(cx: &Cx, event: Handle) -> Result<()> {
    let made = made(cx, event)?;
    let id = made.id();
    world(cx, |w| w.stop_event(id));
    match made.states.as_ref().and_then(|s| s.refused.take()) {
        Some(f) => Err(f),
        None => Ok(()),
    }
}

/// `running`.
pub(crate) fn running(cx: &Cx, event: Handle) -> Result<bool> {
    let id = made(cx, event)?.id();
    Ok(world(cx, |w| w.events.running(id)))
}

pub fn game_tick_event_stop(cx: &Cx, this: GameTickEvent) -> Result<()> {
    stop(cx, this.0)
}
