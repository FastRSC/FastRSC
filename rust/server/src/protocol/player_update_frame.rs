//! A SEND_UPDATE_PLAYERS, or a retro client's appearances, kept within the client's read buffer
//! (`ClientProfile.max_packet_length`), a deliberate deviation (design §2, U101). Its count, the short after the
//! opcode, is the entries put in it, a muted line written as nothing included (GameStateUpdater.java:799). A
//! generator writes each entry between [`PlayerUpdateFrame::mark`] and [`PlayerUpdateFrame::entry`], its
//! appearances with [`PlayerUpdateFrame::appearances`]. One per generator, for the game thread.
//!
//! An authentic client is sent every appearance before the tick's other updates,
//! a deliberate deviation (design §2, U103). Those others are written first into [`PlayerUpdateFrame::events`], so
//! the appearances leave them room, and then put after the appearances by [`PlayerUpdateFrame::append_events`].

use super::outbox::Outbox;
use super::view_generator::{PlayerUpdates, ViewPlayer};
use crate::fault::Fault;
use std::collections::BTreeSet;

/// One family's appearance entry of the second player for the first, the viewer, at an epoch.
pub type AppearanceWriter<'w> = dyn FnMut(&mut Outbox, &dyn ViewPlayer, &dyn ViewPlayer, i32) -> Result<(), Fault> + 'w;

#[derive(Default)]
pub struct PlayerUpdateFrame {
    opcode: i32,
    limit: i32,
    count_at: usize,
    count: i32,
    from: usize,
    /// The tick's other updates, written ahead of the appearances, and where each ends.
    events: Outbox,
    event_ends: Vec<usize>,
}

impl PlayerUpdateFrame {
    pub fn new() -> PlayerUpdateFrame {
        PlayerUpdateFrame::default()
    }

    /// Begins the packet in `o`, which every call up to [`PlayerUpdateFrame::end`] is given; its count to come.
    pub fn begin(&mut self, o: &mut Outbox, opcode: i32, limit: i32) {
        self.opcode = opcode;
        self.limit = limit;
        o.begin(opcode);
        self.count_at = o.position();
        o.write_short(0);
        self.count = 0;
    }

    /// Before an entry.
    pub fn mark(&mut self, o: &Outbox) {
        self.from = o.position();
    }

    /// After an entry the tick must send: one that takes the packet past the buffer goes in another packet, begun
    /// after this one. A chat, a hit, a bubble or a projectile belongs to its tick, as does a pinned appearance
    /// (`PlayerUpdates.pinned`); the client reads each packet on its own.
    pub fn entry(&mut self, o: &mut Outbox) {
        if o.frame_length() > self.limit && self.count > 0 {
            let n = o.position() - self.from;
            let e = o.copy(self.from, n);
            o.truncate(self.from);
            self.end(o);
            self.begin(o, self.opcode, self.limit);
            o.write(&e);
        }
        self.count += 1;
    }

    /// `u`'s appearances, in their order, while the packet stays within the buffer with `reserve` bytes still to
    /// come after them. Once one does not fit, it and every later one wait in `u.deferred`, in their order, but the
    /// `u.pinned`, which go in the tick as [entries](PlayerUpdateFrame::entry) do.
    pub fn appearances<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
        reserve: i32,
        w: &mut AppearanceWriter<'_>,
    ) -> Result<(), Fault> {
        let mut pinned: Option<BTreeSet<i32>> = None;
        for i in 0..u.appearances.len() {
            let a = u.appearances[i];
            if let Some(p) = &pinned
                && !p.contains(&a.index())
            {
                u.deferred.push(a);
                continue;
            }
            self.mark(o);
            w(o, viewer, a, epoch)?;
            if pinned.is_some() {
                self.entry(o);
            } else if o.frame_length() + reserve > self.limit {
                o.truncate(self.from);
                let p = u.pinned(viewer);
                if p.contains(&a.index()) {
                    self.mark(o);
                    w(o, viewer, a, epoch)?;
                    self.entry(o);
                } else {
                    u.deferred.push(a);
                }
                pinned = Some(p);
            } else {
                self.count += 1;
            }
        }
        Ok(())
    }

    /// Where the tick's other updates are written ahead of the appearances, empty;
    /// [`PlayerUpdateFrame::event_end`] after each.
    pub fn events(&mut self) -> &mut Outbox {
        self.events.reset();
        self.event_ends.clear();
        &mut self.events
    }

    /// [`PlayerUpdateFrame::events`] as it stands, to write the next update into.
    pub fn events_mut(&mut self) -> &mut Outbox {
        &mut self.events
    }

    /// After an update written into [`PlayerUpdateFrame::events`].
    pub fn event_end(&mut self) {
        self.event_ends.push(self.events.position());
    }

    /// The bytes the updates in [`PlayerUpdateFrame::events`] take.
    pub fn events_length(&self) -> i32 {
        self.events.position() as i32
    }

    /// The updates written into [`PlayerUpdateFrame::events`], each an [`PlayerUpdateFrame::entry`], in their order.
    pub fn append_events(&mut self, o: &mut Outbox) {
        let mut start = 0;
        for i in 0..self.event_ends.len() {
            let end = self.event_ends[i];
            self.mark(o);
            o.write_from(&self.events, start, end - start);
            self.entry(o);
            start = end;
        }
    }

    /// Ends the packet with its count.
    pub fn end(&mut self, o: &mut Outbox) {
        o.put_short(self.count_at, self.count);
        o.end();
    }
}
