//! `WorldLoader` (io/WorldLoader.java), as content reaches it: the world's reload.

use crate::api::io::world_loader::WorldLoader;
use crate::cx::Cx;
use crate::eng::{engine, world};
use crate::fault::{Fault, Result, Throwable};
use std::sync::Arc;

pub(crate) struct Loader;

/// `loadWorld` (WorldLoader.java:12-26), which `::reloadworld` runs in play (Admins.java:263-265): the landscape read
/// again from the map files under the data root, with every scenery and boundary's collision kept on it, a
/// deliberate deviation (design §2, U120). A read that fails throws, as the `UncheckedIOException` of its
/// `IOException` does.
pub fn world_loader_load_world(cx: &Cx, this: WorldLoader) -> Result<()> {
    cx.content().heap.get::<Loader>(this.0)?;
    let read = world(cx, |w| w.map_reader.as_ref().map(|read| read(w)));
    let map_only = match read {
        Some(Ok(map)) => map,
        Some(Err(e)) => return Err(Fault::with(Throwable::RuntimeException, e)),
        None => return Err(Fault::not_built("WorldLoader.loadWorld: the world has no data root to read its map from")),
    };
    engine(cx, |w| w.reload_landscape(Arc::new(map_only)))
}
