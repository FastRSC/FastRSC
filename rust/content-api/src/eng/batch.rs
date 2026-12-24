//! A script's batch (Functions.java:1096-1137): the engine's `Batch`, which the script's context and its player
//! hold.

use crate::cx::Cx;
use crate::eng::{engine, world};
use crate::fault::Result;
use fastrsc_server::model::GameWorld;
use fastrsc_server::player::batch::{Batch, BatchRef};

/// `Functions.startbatch` (Functions.java:1096-1110): the engine's batch, set on the player and the script.
pub(crate) fn start(cx: &Cx, total_batch: i32) -> Result<()> {
    let context = cx.context()?.clone();
    let owner = context.owner;
    let batch = engine(cx, |w: &mut GameWorld| {
        let batch = Batch::new(w, owner);
        batch.borrow_mut().initialize(w, total_batch);
        batch.borrow_mut().start(w)?;
        w.player_mut(owner).batch = Some(batch.clone());
        Ok(batch)
    })?;
    *context.batch.borrow_mut() = Some(batch);
    Ok(())
}

/// `sniffBatchFromCurrentThread` (Functions.java:1112-1119): the script's batch.
fn sniff(cx: &Cx) -> Result<Option<BatchRef>> {
    Ok(cx.context()?.batch.borrow().clone())
}

/// `Functions.updatebatch` (Functions.java:1130-1132).
pub(crate) fn update(cx: &Cx) -> Result<()> {
    if let Some(batch) = sniff(cx)? {
        engine(cx, |w| batch.borrow_mut().update(w))?;
    }
    Ok(())
}

/// `Functions.isbatchcomplete` (Functions.java:1134-1137): no batch counts as complete.
pub(crate) fn is_complete(cx: &Cx) -> Result<bool> {
    Ok(sniff(cx)?.is_none_or(|batch| batch.borrow().is_complete()))
}

/// `Functions.stopbatch` (Functions.java:1121-1124): off the player, then stopped.
pub(crate) fn stop(cx: &Cx) -> Result<()> {
    if let Some(batch) = sniff(cx)? {
        world(cx, |w| {
            let player = batch.borrow().player();
            w.player_mut(player).batch = None;
            batch.borrow_mut().stop(w);
        });
    }
    Ok(())
}

/// `Functions.updatebatchlocation` (Functions.java:1126-1128).
pub(crate) fn set_location(cx: &Cx, x: i32, y: i32) -> Result<()> {
    if let Some(batch) = sniff(cx)? {
        batch.borrow_mut().set_location(x, y);
    }
    Ok(())
}
