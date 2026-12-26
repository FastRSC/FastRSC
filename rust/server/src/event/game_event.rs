//! A tick event.

use crate::fault::Fault;
use crate::model::{GameWorld, MobRef, PlayerId};
use std::any::{Any, TypeId};

/// An event object: its place in the store's arena, good for as long as the store holds it or its maker does
/// ([`super::EventStore::release`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventId {
    pub(super) index: u32,
    pub(super) generation: u32,
}

/// `DuplicationStrategy`: what makes two events the same for the store's de-duplication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dedup {
    /// One per owner and name; a player is the same owner across logins (`new UUID(0, usernameHash)`,
    /// Player.java:452).
    OnePerMob,
    /// One per name.
    OnePerServer,
    /// Never a duplicate.
    AllowMultiple,
}

/// What an event does: upstream's subclass of `GameTickEvent`. While it runs it is out of the store, which it
/// reaches, with the rest of the world, through `world`; it reaches its own countdown and flag through `id`.
pub trait Body: Any {
    /// The event's class, which the store files it by.
    fn kind(&self) -> TypeId {
        TypeId::of::<Self>()
    }

    /// `run()`.
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault>;

    /// `instanceof PoisonEvent e ? e.power`: a poison event's power, none for any other event.
    fn poison_power(&self) -> Option<i32> {
        None
    }

    /// `((PoisonEvent) e).power = power`: nothing for any other event.
    fn set_poison_power(&mut self, _power: i32) {}

    /// The fields of the event's class that whoever finds it in the store reads and sets (a shooting's target):
    /// none for an event with none.
    fn shared(&self) -> Option<std::rc::Rc<dyn Any>> {
        None
    }
}

/// What a subclass's `stop()` does past clearing the flag (`PluginTickEvent.stop`, PluginTickEvent.java:61-64): told
/// at each stop, at once, a stop the event's own run makes among them, as the override runs inside the call. It is
/// apart from the [`Body`], which is out of the store while it runs: what the two share, they share between them.
pub trait Stopper {
    fn stopped(&mut self, world: &mut GameWorld);

    /// The event let go by its maker before it stopped, nothing of the maker's reaching it any longer, as Java's
    /// collector takes such an event: what it holds is let go with it. Its `stop()` is not run.
    fn dropped(&mut self, _world: &mut GameWorld) {}
}

/// What the maker of an event hears of its place in the store: in it from an accepted add, out of it as it leaves.
/// The maker keeps what the event's run reads for as long as the store keeps the event.
pub trait Listing {
    fn listed(&self, in_store: bool);
}

/// A tick event, upstream's `GameTickEvent` (event/rsc/GameTickEvent.java): run when its countdown reaches zero,
/// then counted down again from its delay. A delay of 0 or 1 runs it every tick it is processed. It stays in the
/// store until the cleanup after it has stopped.
pub struct GameEvent {
    /// The mob it belongs to: a player's runs in that player's tick, an NPC's or none's in the event phase.
    pub(super) owner: Option<MobRef>,
    /// A player owner's username hash, which names it to the store's de-duplication.
    pub(super) owner_hash: i64,
    /// The de-duplication name: the event's class, or a plugin event's plugin name (`GameTickKey.resolveName`).
    pub(super) name: String,
    pub(super) dedup: Dedup,
    pub(super) delay_ticks: i64,
    pub(super) ticks_before_run: i64,
    /// `GameTickEvent.running`, which upstream's events set themselves.
    pub(super) running: bool,
    pub(super) times_ran: i32,
    /// None while its run is under way.
    pub(super) body: Option<Box<dyn Body>>,
    /// The subclass's `stop()`; none for an event that only clears the flag, and while it is being told of a stop.
    pub(super) stopper: Option<Box<dyn Stopper>>,
    /// Whether the store's pass schedules it: while it is one of the store's events with no player owner. Otherwise
    /// its countdown is [`GameEvent::ticks_before_run`]'s field itself. Scheduled, its countdown is `zero_at` less
    /// the passes that have visited it ([`super::EventStore::visits`]).
    pub(super) wheel: bool,
    /// Its place in the store's insertion order.
    pub(super) seq: i64,
    pub(super) zero_at: i64,
    /// Moved on by each schedule, so the store's older entries for it are passed over.
    pub(super) r#gen: i32,
    /// Out of the store in a pass that has yet to reach it, whose snapshot still holds it.
    pub(super) leaving: bool,
    /// Put back in the store while `leaving`: its place from the next pass on; -1 for none.
    pub(super) requeue: i64,
    /// `GameTickEvent.madeFor`: the player whose script, or whose event, made this one, whose object the event
    /// holds while it is in the store, as Java's field keeps it: what its run lays or takes is that player's, in the
    /// world or gone from it.
    pub(super) made_for: Option<PlayerId>,
    /// Whether the store holds `made_for`'s object for it.
    pub(super) holds_made_for: bool,
    /// Told of the event's place in the store.
    pub(super) listing: Option<std::rc::Rc<dyn Listing>>,
}

impl GameEvent {
    /// [`Body::poison_power`] of its body; none while it runs.
    pub fn poison_power(&self) -> Option<i32> {
        self.body.as_ref().and_then(|b| b.poison_power())
    }

    /// [`Body::set_poison_power`] of its body; nothing while it runs.
    pub fn set_poison_power(&mut self, power: i32) {
        if let Some(b) = self.body.as_mut() {
            b.set_poison_power(power);
        }
    }

    /// [`Body::shared`] of its body; none while it runs.
    pub fn shared(&self) -> Option<std::rc::Rc<dyn Any>> {
        self.body.as_ref().and_then(|b| b.shared())
    }

    /// An event named `name`: upstream names every event but a plugin's by its class
    /// (`String.valueOf(event.getClass())`, GameTickEventStore.java:167-172), each anonymous class its own, so two
    /// kinds of event never share a name.
    pub fn new(
        owner: Option<MobRef>,
        name: impl Into<String>,
        dedup: Dedup,
        delay_ticks: i64,
        body: Box<dyn Body>,
    ) -> GameEvent {
        GameEvent {
            owner,
            name: name.into(),
            dedup,
            delay_ticks,
            ticks_before_run: delay_ticks,
            running: true,
            times_ran: 0,
            body: Some(body),
            stopper: None,
            owner_hash: 0,
            wheel: false,
            seq: 0,
            zero_at: 0,
            r#gen: 0,
            leaving: false,
            requeue: -1,
            made_for: None,
            holds_made_for: false,
            listing: None,
        }
    }

    /// An event a player owns: `username_hash` is the player's.
    pub fn of_player(mut self, username_hash: i64) -> GameEvent {
        assert!(matches!(self.owner, Some(MobRef::Player(_))), "a player's hash for an event no player owns");
        self.owner_hash = username_hash;
        self
    }

    /// An event made for `player` (`GameTickEvent.madeFor`).
    pub fn made_for(mut self, player: Option<PlayerId>) -> GameEvent {
        self.made_for = player;
        self
    }

    /// The event with what its maker hears of its place in the store.
    pub fn on_listed(mut self, listing: std::rc::Rc<dyn Listing>) -> GameEvent {
        self.listing = Some(listing);
        self
    }

    /// The event with its subclass's `stop()`.
    pub fn on_stop(mut self, stopper: Box<dyn Stopper>) -> GameEvent {
        self.stopper = Some(stopper);
        self
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn times_ran(&self) -> i32 {
        self.times_ran
    }

    /// The de-duplication name; an engine event's is upstream's descriptor for it.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn dedup(&self) -> Dedup {
        self.dedup
    }

    pub fn owner(&self) -> Option<MobRef> {
        self.owner
    }

    pub fn delay_ticks(&self) -> i64 {
        self.delay_ticks
    }

    /// `setDelayTicks` of an event no store schedules, one not yet added among them; the store's own is
    /// [`super::EventStore::set_delay_ticks`].
    pub fn set_delay_ticks(&mut self, ticks: i64) {
        assert!(!self.wheel, "the event {} is the store's to count down", self.name);
        self.delay_ticks = ticks;
        self.ticks_before_run = ticks;
    }
}
