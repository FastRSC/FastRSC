//! `fastrsc.backbone.bus.NoBus`: the bus of a world on its own: no other world reads it, so nothing posted is kept and
//! nothing arrives.

use super::endpoint::{Bus, Delivery, Endpoint, Mode, Snapshot};
use super::message::Message;
use crate::sql::{Conn, SqlError};
use fastrsc_server::persist::{Completion, StoreError};
use std::sync::Arc;

pub struct NoBus {
    mode: Mode,
}

impl NoBus {
    pub fn new(mode: Mode) -> NoBus {
        NoBus { mode }
    }
}

struct NoEndpoint {
    world: i32,
    instance: i64,
    mode: Mode,
    joined: Snapshot,
}

impl Endpoint for NoEndpoint {
    fn world(&self) -> i32 {
        self.world
    }

    fn instance(&self) -> i64 {
        self.instance
    }

    fn mode(&self) -> Mode {
        self.mode
    }

    fn joined(&self) -> &Snapshot {
        &self.joined
    }

    fn post(&self, _m: Message) {}

    fn post_within(&self, _c: &mut Conn, _m: &Message) -> Result<bool, SqlError> {
        Ok(true)
    }

    fn arrived(&self) -> Vec<Delivery> {
        Vec::new()
    }

    fn flush(&self) -> Completion<()> {
        Completion::done(())
    }

    fn catch_up(&self) -> Completion<()> {
        Completion::done(())
    }

    fn fenced(&self) -> bool {
        false
    }

    fn close(&self) {}
}

impl Bus for NoBus {
    fn join(&self, world: i32, instance: i64) -> Result<Arc<dyn Endpoint>, StoreError> {
        Ok(Arc::new(NoEndpoint { world, instance, mode: self.mode, joined: Snapshot { head: 0, state: Vec::new() } }))
    }

    /// No world reads it: an import into a world on its own reaches the world at its next boot.
    fn announce_within(&self, _c: &mut Conn, _m: &Message) -> Result<bool, SqlError> {
        Ok(true)
    }

    fn announce(&self, _m: Message) -> Result<(), StoreError> {
        Ok(())
    }

    fn close(&self) {}
}
