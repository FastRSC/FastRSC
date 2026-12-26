//! `fastrsc.backbone.embed.PostedTap`: a world's endpoint as a lockstep host sees it: everything the world posts,
//! kept in order until the host takes it, a message written inside a store's transaction among them.

use crate::bus::{Delivery, Endpoint, Log, Message, Mode, Snapshot};
use crate::sql::{Conn, SqlError};
use fastrsc_server::persist::Completion;
use std::sync::{Arc, Mutex};

pub struct PostedTap {
    inner: Arc<dyn Endpoint>,
    posted: Mutex<Vec<Message>>,
}

impl PostedTap {
    pub fn new(inner: Arc<dyn Endpoint>) -> PostedTap {
        PostedTap { inner, posted: Mutex::new(Vec::new()) }
    }

    fn keep(&self, m: Message) {
        self.posted.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(m);
    }

    /// What was posted since the last take, in order: a uvarint count, then per message its addressee (0 every
    /// world), kind, whether it is keyed and if so its key (zigzag), epoch (zigzag) and retire flag, then its body
    /// (uvarint length, bytes). The bus's ids and the sender are left out: the sender is this world.
    pub fn take(&self) -> Vec<u8> {
        let batch = std::mem::take(&mut *self.posted.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let mut out = Vec::new();
        uvarint(&mut out, batch.len() as u64);
        for m in batch {
            // An int widened to a long, as Java's `uvarint(long)` takes it: -1 is ten bytes.
            uvarint(&mut out, i64::from(m.to) as u64);
            uvarint(&mut out, i64::from(m.kind) as u64);
            out.push(u8::from(m.key.is_some()));
            if let Some(k) = &m.key {
                uvarint(&mut out, zigzag(k.key));
                uvarint(&mut out, zigzag(k.epoch));
                out.push(u8::from(k.retire));
            }
            uvarint(&mut out, m.body.len() as u64);
            out.extend_from_slice(&m.body);
        }
        out
    }
}

fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn uvarint(out: &mut Vec<u8>, mut v: u64) {
    while v & !0x7F != 0 {
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    out.push(v as u8);
}

impl Endpoint for PostedTap {
    fn world(&self) -> i32 {
        self.inner.world()
    }

    fn instance(&self) -> i64 {
        self.inner.instance()
    }

    fn mode(&self) -> Mode {
        self.inner.mode()
    }

    fn joined(&self) -> &Snapshot {
        self.inner.joined()
    }

    fn post(&self, m: Message) {
        self.keep(m.clone());
        self.inner.post(m);
    }

    fn hold(&self, m: Message) {
        self.keep(m.clone());
        self.inner.hold(m);
    }

    fn post_ahead_of_held(&self, m: Message) {
        self.keep(m.clone());
        self.inner.post_ahead_of_held(m);
    }

    fn release(&self) {
        self.inner.release();
    }

    fn backlog(&self) -> usize {
        self.inner.backlog()
    }

    fn post_within(&self, c: &mut Conn, m: &Message) -> Result<bool, SqlError> {
        let written = self.inner.post_within(c, m)?;
        if written {
            self.keep(m.clone());
        }
        Ok(written)
    }

    fn arrived(&self) -> Vec<Delivery> {
        self.inner.arrived()
    }

    fn flush(&self) -> Completion<()> {
        self.inner.flush()
    }

    fn catch_up(&self) -> Completion<()> {
        self.inner.catch_up()
    }

    fn fenced(&self) -> bool {
        self.inner.fenced()
    }

    fn log(&self, log: Log) {
        self.inner.log(log);
    }

    fn fails_fast_by(&self, bug: crate::bus::endpoint::Bug) {
        self.inner.fails_fast_by(bug);
    }

    fn read_through(&self) -> i64 {
        self.inner.read_through()
    }

    fn close(&self) {
        self.inner.close();
    }
}
