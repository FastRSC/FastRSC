//! The context every translated function takes: which script runs, and the world it may touch for the length of
//! one call.
//!
//! Content never holds a borrow of the world across a wait. The engine lends its world to the context around each
//! poll of a script and around each synchronous `block*` call ([`Cx::lend`]); a facade call takes it for that call
//! alone ([`Cx::with_world`]).

use crate::fault::{Fault, Result, Throwable};
use crate::script::ScriptState;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::rc::Rc;

/// What one world keeps for its content: the statics Java holds per class, made at first use as a class
/// initializer runs, and the plugin instances by type.
#[derive(Default)]
pub struct WorldContent {
    statics: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
    plugins: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
    /// The objects content made, which a handle names by its place here.
    pub(crate) heap: crate::eng::handles::Heap,
    /// Each player's running plugins, upstream's `Player.ownedPlugins`.
    pub(crate) owned: crate::eng::context::Owned,
    /// The quests, minigames and shops the plugins registered as they loaded.
    pub(crate) registered: crate::eng::registered::Registered,
    /// The stream an open `Rng.scope` names, which every draw takes over the script's (`Detached.scoped`).
    pub(crate) scoped: Cell<Option<fastrsc_server::rng::StreamId>>,
    /// `SystemUtil.embedded`: the world's test capability, set as the content is installed (`ContentModule.triggers`).
    pub(crate) embedded: Cell<bool>,
    /// What the content event now running binds for its body.
    pub(crate) event: crate::eng::rt::detached::Bound,
    /// The world's sanction commands in their turns (`StaffRank.inTurn`).
    pub(crate) sanctions: crate::eng::api::util::staff_rank::Sanctions,
    /// The world's UUIDs and each mob's (`World.randomUUID`, `Mob.getUUID`).
    pub(crate) uuids: crate::eng::ext::java::util::uuid::Uuids,
    /// The players `Player.setSuspiciousPlayer` flagged, the facade player's field (Player.java:332-334).
    pub(crate) suspicious: RefCell<std::collections::HashSet<fastrsc_server::model::PlayerId>>,
    /// The sleep word a moderator queued for each player and who queued it, the facade player's fields
    /// (Player.java:378-381).
    pub(crate) sleepwords: RefCell<
        HashMap<fastrsc_server::model::PlayerId, Rc<crate::eng::api::model::entity::player::sleepword::Queued>>,
    >,
}

impl WorldContent {
    /// Forgets the instance of a plugin class that could not be loaded.
    pub(crate) fn forget_plugin(&self, instance: &Rc<dyn Any>) {
        self.plugins.borrow_mut().remove(&(**instance).type_id());
    }

    /// Each player's running plugins.
    pub fn owned(&self) -> &crate::eng::context::Owned {
        &self.owned
    }

    /// The objects content has made that the world's heap holds now.
    pub fn objects(&self) -> usize {
        self.heap.len()
    }
}

/// A class's static fields that are not constants.
pub trait Statics: Sized + 'static {
    /// The class initializer.
    fn init(cx: &Cx) -> Result<Self>;
}

struct Inner {
    content: Rc<WorldContent>,
    script: Option<Rc<ScriptState>>,
    /// What the running plugin knows besides its code; none off a plugin's task.
    context: Option<Rc<crate::eng::context::ScriptContext>>,
    /// The world lent, one cell for a context, its clones and its detached copies alike: what one takes, none of the
    /// others can reach, and none holds it past its lend.
    world: Rc<Cell<Option<NonNull<dyn Any>>>>,
}

/// The context of a call. Cheap to clone; never `Send`.
#[derive(Clone)]
pub struct Cx(Rc<Inner>);

impl Cx {
    /// A context with no script: a `block*` call, an event's body.
    pub fn new(content: Rc<WorldContent>) -> Cx {
        Cx(Rc::new(Inner { content, script: None, context: None, world: Rc::new(Cell::new(None)) }))
    }

    pub(crate) fn of_script(
        content: Rc<WorldContent>,
        script: Rc<ScriptState>,
        context: Option<Rc<crate::eng::context::ScriptContext>>,
    ) -> Cx {
        Cx(Rc::new(Inner { content, script: Some(script), context, world: Rc::new(Cell::new(None)) }))
    }

    /// `PluginTask.getContextPluginTask().getScriptContext()`: the running plugin's context, the
    /// `NullPointerException` of [`Cx::task`] off a plugin's task.
    pub(crate) fn context(&self) -> Result<&Rc<crate::eng::context::ScriptContext>> {
        self.0
            .context
            .as_ref()
            .ok_or_else(|| Fault::with(Throwable::NullPointerException, "no plugin task on this thread"))
    }

    /// What this world keeps for its content.
    pub(crate) fn content(&self) -> &Rc<WorldContent> {
        &self.0.content
    }

    /// This context with no script, Java's `Detached.NO_SCRIPT`: a `delay` in it returns at once, and a draw is
    /// refused. It shares this context's world: lent to either, it is lent to both, and taken by either, it is taken
    /// from both.
    pub fn detached(&self) -> Cx {
        Cx(Rc::new(Inner { content: self.0.content.clone(), script: None, context: None, world: self.0.world.clone() }))
    }

    pub fn is_detached(&self) -> bool {
        self.0.script.is_none()
    }

    pub(crate) fn script_state(&self) -> Option<&Rc<ScriptState>> {
        self.0.script.as_ref()
    }

    /// Runs `f` with `world` lent to this context. A panic that unwinds out of `f` also closes the `Rng.scope`s it
    /// left open, which the translated `try`-with-resources closes only as its body returns.
    pub fn lend<W: Any, R>(&self, world: &mut W, f: impl FnOnce() -> R) -> R {
        // A call no script is under is a region of its own, which goes after the world is back.
        let _region = crate::regions::enter_outermost();
        struct Back<'a> {
            world: &'a Cell<Option<NonNull<dyn Any>>>,
            lent: Option<NonNull<dyn Any>>,
            scoped: &'a Cell<Option<fastrsc_server::rng::StreamId>>,
            outer: Option<fastrsc_server::rng::StreamId>,
        }
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.world.set(self.lent);
                if std::thread::panicking() {
                    self.scoped.set(self.outer);
                }
            }
        }
        let lent: &mut dyn Any = world;
        let scoped = &self.0.content.scoped;
        let _back = Back {
            world: &self.0.world,
            lent: self.0.world.replace(Some(NonNull::from(lent))),
            scoped,
            outer: scoped.get(),
        };
        f()
    }

    /// Runs `f` on the world lent to this context. The world is taken for the call, so a facade body that calls
    /// back into content must do so outside `f`.
    ///
    /// # Panics
    /// When no world is lent, when it is already taken, or when it is not a `W`: each a bug of the engine's.
    pub fn with_world<W: Any, R>(&self, f: impl FnOnce(&mut W) -> R) -> R {
        struct Back<'a>(&'a Cell<Option<NonNull<dyn Any>>>, NonNull<dyn Any>);
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.0.set(Some(self.1));
            }
        }
        // Every facade call that reaches the world passes here: where a plugin's recursion is stopped
        // (`Script.java:108`'s catch of an `Error`).
        fastrsc_server::stack::check();
        let mut taken = self.0.world.take().expect("no world is lent to this context, or it is in use");
        let back = Back(&self.0.world, taken);
        // SAFETY: the pointer was made in `lend` from a `&mut W` that outlives the closure `lend` runs, and `lend`
        // puts the cell back as it was before that borrow ends. The cell is the only place the pointer is kept, shared
        // by every clone and detached copy of this context (`Rc`, so never across threads): taking it out for the
        // length of `f` leaves no second way to reach the world, so this is the only reference to it, and a copy kept
        // past the `lend` finds the cell as it was before it.
        let world = unsafe { taken.as_mut() }.downcast_mut::<W>().expect("the lent world is of another type");
        let r = f(world);
        drop(back);
        r
    }

    /// A read of the running task's context: off a task (`Detached`) there is none, and the read is the
    /// `NullPointerException` of `Detached.noTask`.
    pub fn task(&self) -> Result<()> {
        if self.is_detached() {
            return Err(Fault::with(crate::fault::Throwable::NullPointerException, "no plugin task on this thread"));
        }
        Ok(())
    }

    /// `x instanceof T` on handles: the engine knows each object's class.
    pub fn instance_of<T: crate::handle::HandleType + 'static>(&self, x: impl Into<crate::handle::Obj>) -> bool {
        crate::eng::handles::instance_of::<T>(&self.0.content.heap, x.into())
    }

    /// `(T) x` on handles: a `ClassCastException` when the object is no `T`.
    pub fn cast<T: crate::handle::HandleType + 'static>(&self, x: impl Into<crate::handle::Obj>) -> Result<T> {
        crate::eng::handles::cast(&self.0.content.heap, x.into())
    }

    /// The statics of a class, made at their first use.
    pub fn statics<T: Statics>(&self) -> Result<Rc<T>> {
        let id = TypeId::of::<T>();
        if let Some(found) = self.0.content.statics.borrow().get(&id) {
            return Ok(found.clone().downcast::<T>().expect("statics are stored by their type"));
        }
        let made = Rc::new(T::init(self)?);
        crate::regions::escaped();
        self.0.content.statics.borrow_mut().insert(id, made.clone());
        Ok(made)
    }

    /// Registers the instance the registry made of a plugin class.
    pub fn register_plugin<T: Any>(&self, plugin: Rc<T>) {
        crate::regions::escaped();
        self.0.content.plugins.borrow_mut().insert(TypeId::of::<T>(), plugin);
    }

    /// The registry's instance of a plugin class.
    pub fn plugin<T: Any>(&self) -> Result<Rc<T>> {
        let found = self.0.content.plugins.borrow().get(&TypeId::of::<T>()).cloned();
        match found {
            Some(p) => Ok(p.downcast::<T>().expect("plugins are stored by their type")),
            // Every plugin class is made at boot; one that is not waits for what its making or loading reaches.
            None => {
                Err(Fault::not_built(&format!("the plugin class {}, which was not made", std::any::type_name::<T>())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Cx, WorldContent};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    /// A detached copy shares its context's world: lent to the context, the copy reaches it; taken by the context, the
    /// copy cannot; kept past the lend, the copy reaches nothing.
    #[test]
    fn a_detached_copy_reaches_the_world_only_while_its_context_could() {
        let cx = Cx::new(Rc::new(WorldContent::default()));
        let copy = cx.detached();
        let mut world = 7u32;
        cx.lend(&mut world, || {
            assert_eq!(copy.with_world(|w: &mut u32| *w), 7, "lent to the copy too");
            cx.with_world(|_: &mut u32| {
                let nested = catch_unwind(AssertUnwindSafe(|| copy.with_world(|w: &mut u32| *w)));
                assert!(nested.is_err(), "taken from the copy too");
            });
            let late = cx.detached();
            assert_eq!(late.with_world(|w: &mut u32| *w), 7, "a copy made under the lend");
        });
        let after = catch_unwind(AssertUnwindSafe(|| copy.with_world(|w: &mut u32| *w)));
        assert!(after.is_err(), "a copy kept past the lend reaches nothing");
        assert_eq!(world, 7);
    }
}
