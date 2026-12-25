//! `GameStateEvent` (event/rsc/GameStateEvent.java): an event that runs a numbered state each time it is due, each
//! state naming the next and its delay.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_state_event::{GameStateEvent, GameStateEventHooks, StateEventContext};
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Run};
use crate::eng::{handles, world};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::event::EventId;
use fastrsc_server::model::MobRef;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const STATE_WAITING_FOR_NOTIFY: i32 = -1;
const STATE_ENDED: i32 = -2;
const STATE_CLEANUP: i32 = -3;

type Task = Rc<dyn Fn(&Cx) -> Result<Option<StateEventContext>>>;

/// A state event's own fields.
pub(crate) struct States {
    pub(crate) java_class: &'static str,
    /// `eventState`.
    state: Cell<i32>,
    tasks: RefCell<HashMap<i32, Task>>,
    owner: Option<MobRef>,
    descriptor: String,
    /// A refusal of the port its cleanup state met in a stop, for the stop's caller.
    pub(crate) refused: RefCell<Option<Fault>>,
    /// The region the event was made in, whose objects its states may hold ([`crate::regions`]).
    region: u64,
}

/// A `StateEventContext`'s fields.
struct Next {
    state: i32,
    delay: i32,
}

fn states(cx: &Cx, this: GameStateEvent) -> Result<Rc<States>> {
    Ok(event::made(cx, this.0)?.states.clone().expect("a state event has its states"))
}

/// `new GameStateEvent(world, owner, initTickDelay, descriptor)` (GameStateEvent.java:27-30): its states are added
/// by `init`, at once.
pub fn game_state_event_new_with(
    cx: &Cx,
    _world: World,
    owner: Mob,
    init_tick_delay: i32,
    descriptor: &str,
    hooks: Rc<dyn GameStateEventHooks>,
) -> Result<GameStateEvent> {
    let owner = handles::mob_ref(owner)?;
    let states = Rc::new(States {
        java_class: hooks.java_class(),
        state: Cell::new(0),
        tasks: RefCell::default(),
        owner: Some(owner),
        descriptor: descriptor.to_string(),
        refused: RefCell::default(),
        region: crate::regions::current(),
    });
    let this: GameStateEvent = event::make(
        cx,
        Some(owner),
        i64::from(init_tick_delay),
        descriptor,
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::State(states),
    )?;
    hooks.init(cx, this)?;
    Ok(this)
}

/// A refusal of the port in the event's own catches (GameStateEvent.java, `refusal`): it stops the tick, or
/// contained is caught as any other exception is.
fn refusal(cx: &Cx, s: &States, f: &Fault) -> Result<()> {
    if f.is(Throwable::UnsupportedOperationException) {
        return crate::eng::engine(cx, |w| {
            let who = fastrsc_server::not_built::who(w, s.owner);
            w.contain(f.to_engine(), &who, &format!("the event {}", s.descriptor))
        });
    }
    Ok(())
}

/// `Throwable.toString()`.
fn thrown(f: &Fault) -> String {
    match &f.message {
        Some(m) => format!("{}: {m}", f.kind.java_name()),
        None => f.kind.java_name().to_string(),
    }
}

/// `action(state)` (GameStateEvent.java:78-86) over the task `addStateInternal` wrapped (:101-114): what a state
/// throws is logged and the event's end, a missing state's `NullPointerException` among it. The log's line for the
/// missing state has no message: Java's is the JVM's own description of the null.
fn action(cx: &Cx, s: &States, state: i32) -> Result<Option<StateEventContext>> {
    let task = s.tasks.borrow().get(&state).cloned();
    let Some(task) = task else {
        world(cx, |w| w.log(&format!("action() for Event \"{}\": null", s.descriptor)));
        return Ok(None);
    };
    match task(cx) {
        Ok(next) => Ok(next),
        Err(f) if f.is(Throwable::Exception) => {
            refusal(cx, s, &f)?;
            let message = f.message.as_deref().unwrap_or("null");
            world(cx, |w| {
                w.log(&format!("addState() for Event \"{}\": {message} ({})", s.descriptor, thrown(&f)));
            });
            Ok(None)
        }
        Err(f) => Err(f),
    }
}

/// `setState` (GameStateEvent.java:164-170): a negative state other than the three markers is refused, logged.
fn set_state(cx: &Cx, s: &States, state: i32) {
    if state < 0 && state != STATE_CLEANUP && state != STATE_ENDED && state != STATE_WAITING_FOR_NOTIFY {
        world(cx, |w| w.log(&format!("Invalid setState({state}) for Event \"{}\"", s.descriptor)));
        return;
    }
    s.state.set(state);
}

/// `run` (GameStateEvent.java:38-59): a state whose delay is 0 runs the next at once.
pub(crate) fn run(cx: &Cx, id: EventId, s: &States) -> Result<()> {
    loop {
        let state = s.state.get();
        if state == STATE_WAITING_FOR_NOTIFY {
            return Ok(());
        }
        if state == STATE_ENDED {
            return stop_id(cx, id, s);
        }
        let Some(next) = action(cx, s, state)? else {
            return stop_id(cx, id, s);
        };
        let next = cx.content().heap.get::<Next>(next.0)?;
        set_state(cx, s, next.state);
        world(cx, |w| w.events.set_delay_ticks(id, i64::from(next.delay)));
        if next.delay != 0 {
            return Ok(());
        }
    }
}

/// `stop` (GameStateEvent.java:61-68) of the event `id`: the store's stop, whose stopper runs the cleanup.
fn stop_id(cx: &Cx, id: EventId, s: &States) -> Result<()> {
    world(cx, |w| w.stop_event(id));
    match s.refused.take() {
        Some(f) => Err(f),
        None => Ok(()),
    }
}

/// The cleanup state, run once the event's flag is cleared (GameStateEvent.java:64-67).
pub(crate) fn cleanup(cx: &Cx, s: &States) -> Result<()> {
    if s.tasks.borrow().contains_key(&STATE_CLEANUP) {
        set_state(cx, s, STATE_CLEANUP);
        action(cx, s, STATE_CLEANUP)?;
    }
    Ok(())
}

/// `addState` (GameStateEvent.java:88-95): a negative state is refused, logged.
pub fn game_state_event_add_state<R0: Into<Option<StateEventContext>>>(
    cx: &Cx,
    this: GameStateEvent,
    state: i32,
    block: impl Fn(&Cx) -> Result<R0> + 'static,
) -> Result<()> {
    let s = states(cx, this)?;
    if state < 0 {
        world(cx, |w| w.log(&format!("Invalid addState({state}) for Event \"{}\"", s.descriptor)));
        return Ok(());
    }
    crate::regions::written(s.region);
    s.tasks.borrow_mut().insert(state, Rc::new(move |cx: &Cx| block(cx).map(Into::into)));
    Ok(())
}

/// `invokeNextState(delay)`: `new StateEventContext(getState() + 1, delay)`.
pub fn game_state_event_invoke_next_state(cx: &Cx, this: GameStateEvent, delay: i32) -> Result<StateEventContext> {
    let state = states(cx, this)?.state.get().wrapping_add(1);
    Ok(cx.content().heap.alloc(Next { state, delay }))
}
