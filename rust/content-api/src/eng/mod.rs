//! The facade's bodies, over the engine: each function here is what the Java facade's member of its module and
//! name does (`content-api/src/main/java/fastrsc/content/api`), on the engine's own functions. The translator's
//! signatures under [`crate::api`] call them (`RustFacade.built`): a `pub fn` at a line's start here is a facade
//! member, a method's under its type's name and the method's (`player_message`), the receiver after the context;
//! what the facade's bodies share is `pub(crate)`.
//!
//! A body takes the world for the length of one engine call ([`world`], [`engine`]) and never across a wait.

pub mod api;
pub mod batch;
pub mod context;
pub mod ext;
pub mod handles;
pub mod objects;
pub mod registered;
pub mod rt;

use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_server::model::GameWorld;

/// Runs `f` on the world lent to the context.
pub(crate) fn world<R>(cx: &Cx, f: impl FnOnce(&mut GameWorld) -> R) -> R {
    cx.with_world(f)
}

/// Runs an engine call on the world lent to the context: what it throws is content's to catch, or its plugin's end.
pub(crate) fn engine<R>(
    cx: &Cx,
    f: impl FnOnce(&mut GameWorld) -> std::result::Result<R, fastrsc_server::fault::Fault>,
) -> Result<R> {
    cx.with_world(f).map_err(Into::into)
}
