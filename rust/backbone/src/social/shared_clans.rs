//! `fastrsc.backbone.social.SharedClans`: the deployment's clans as one clan world holds them (design §8): one set
//! across every realm and world, kept in Postgres ([`clan_store`]) and followed over the bus. Game thread only, but for
//! the writes, which run on a thread of their own live and in the host's step in lockstep.
//!
//! - **Here at once.** An op this world submits applies to what its players see at once, as upstream's does, and
//!   waits to be written.
//! - **One order.** Each op is checked and applied by the record and put on the bus in one transaction
//!   ([`clan_store::apply`]), to every clan world and back to this one. Every world applies every op in the bus's
//!   order to its `confirmed` clans, which are the same everywhere; another world's op is shown to this world's
//!   players as it applies ([`ClanEvent::Arrived`]).
//! - **Settling.** While this world's own ops are on their way, its players see `confirmed` with those ops after it.
//!   At each tick boundary the view is made again from `confirmed`; an op the record refused, or one another world's
//!   came before, can leave the players shown otherwise, and they are told ([`ClanBook::settle`]).
//! - **A world that boots** loads the record after it joined the bus; an op it then reads that the record already
//!   held is passed over by the clan's version.

use super::clan_store::{self, Verdict};
use super::wire::{self, ClanInvite, ClanMessage, ClanNote};
use crate::bus::{ALL_WORLDS, Endpoint, Message, Mode};
use crate::database::Database;
use crate::outage::Outage;
use crate::sql::{Failure, P, get};
use fastrsc_server::fault::Fault;
use fastrsc_server::persist::StoreError;
use fastrsc_server::social::clan_book::{ClanBook, ClanEvent, Log, Note, NoteKind, Refused};
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::clan_state::{ClanState, Effect};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Orders the record's transactions with the bus's writes when the bus is not in the database (worlds in one
/// process).
static MEMORY_ORDER: Mutex<()> = Mutex::new(());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What waits to be written, in the order made: an op for the record, or a plain message, and its number, this
/// world's next from 1, which its transaction leaves on the world's row so that one asked again after its commit's
/// answer was lost is not written twice.
#[derive(Clone, Debug)]
struct Item {
    op: Option<ClanOp>,
    plain: Option<Message>,
    number: i64,
}

/// The writer's own: what the live writer's thread and the host's step share, in the order Java's fields are.
struct Writer {
    endpoint: Arc<dyn Endpoint>,
    db: Database,
    world: i32,
    instance: i64,
    outbox: Mutex<VecDeque<Item>>,
    /// Live: whether a writer is running; one at a time, so the writes keep their order.
    writing: Option<AtomicBool>,
    /// The numbers of the ops the writer gave up ([`Writer::drain_live`]), whose echo never comes: the writer's to
    /// add, the game thread's to take out of `pending` before it matches an echo to its op.
    given_up: Mutex<VecDeque<i64>>,
    own: Mutex<Own>,
    /// The writer's failures: an outage waited out, anything else settled at once.
    outage: Outage,
}

/// Writer's only.
struct Own {
    /// A clan this world makes is known here by a negative id until the record gives it one, so it is never taken
    /// for a clan another world made meanwhile. The record's ids, by this world's: an op written after a create names
    /// its clan by the record's (0 for a create refused, which names no clan).
    assigned: HashMap<i32, i32>,
    /// The message the last attempt at the item being written put on the bus, or would post after the commit on a
    /// bus outside the database: one that landed with its answer lost is posted so when asked again.
    attempted: Option<Message>,
}

pub struct SharedClans {
    writer: Arc<Writer>,
    world: i32,
    instance: i64,
    online_elsewhere: Rc<dyn Fn(&str) -> bool>,
    clan_world_of: Rc<dyn Fn(&str) -> i32>,
    confirmed: ClanState,
    /// What the players see; none while it is `confirmed` itself.
    visible: Option<ClanState>,
    /// This world's ops not yet read back from the bus, in the order submitted.
    pending: VecDeque<Item>,
    refused: Vec<Refused>,
    /// The same as the writer's `assigned`, game thread's: what the record gave each of this world's creates read
    /// back while ops on it are pending.
    made_as: HashMap<i32, i32>,
    unconfirmed: i32,
    /// The last item's number.
    items: i64,
    settling: bool,
}

impl SharedClans {
    /// `online_elsewhere`: whether a player of this name is online on another clan world; `clan_world_of`: the
    /// number of the other clan world a player of this name is online on, 0 for none.
    pub fn new(
        endpoint: Arc<dyn Endpoint>,
        db: Database,
        online_elsewhere: Rc<dyn Fn(&str) -> bool>,
        clan_world_of: Rc<dyn Fn(&str) -> i32>,
    ) -> Result<SharedClans, StoreError> {
        let world = endpoint.world();
        let instance = endpoint.instance();
        let confirmed = clan_store::load(&db)?;
        let writing = (endpoint.mode() == Mode::Live).then(|| AtomicBool::new(false));
        let writer = Arc::new(Writer {
            endpoint,
            db,
            world,
            instance,
            outbox: Mutex::new(VecDeque::new()),
            writing,
            given_up: Mutex::new(VecDeque::new()),
            own: Mutex::new(Own { assigned: HashMap::new(), attempted: None }),
            outage: Outage::stderr(&format!("clans of world {world}")),
        });
        Ok(SharedClans {
            writer,
            world,
            instance,
            online_elsewhere,
            clan_world_of,
            confirmed,
            visible: None,
            pending: VecDeque::new(),
            refused: Vec::new(),
            made_as: HashMap::new(),
            unconfirmed: 0,
            items: 0,
            settling: false,
        })
    }

    fn enqueue(&self, it: Item) {
        Writer::enqueue(&self.writer, it);
    }

    /// Whether `confirmed` already holds the op, as the record it loaded had it.
    fn included(&self, cm: &ClanMessage) -> bool {
        let c = self.confirmed.clan(cm.clan);
        match cm.op {
            ClanOp::Create { .. } => c.is_some(),
            ClanOp::Chat { .. } => c.is_none(),
            _ => c.is_none_or(|c| c.version >= cm.version),
        }
    }

    /// The ops the writer gave up out of `pending`: refused, as the record would refuse an op it could not decide,
    /// since none of them was written.
    fn forget_given_up(&mut self) {
        while let Some(n) = lock(&self.writer.given_up).pop_front() {
            if let Some(at) = self.pending.iter().position(|it| it.number == n) {
                let it = self.pending.remove(at).expect("a pending item");
                let op = it.op.expect("a pending item is an op");
                if let ClanOp::Create { clan, .. } = &op {
                    self.made_as.insert(*clan, 0);
                }
                self.refused.push(Refused { op, reason: None });
                self.settling = true;
            }
        }
    }
}

impl ClanBook for SharedClans {
    fn state(&self) -> &ClanState {
        self.visible.as_ref().unwrap_or(&self.confirmed)
    }

    fn submit(&mut self, op: ClanOp) -> Result<Effect, Fault> {
        let op = match op {
            ClanOp::Create { name, tag, leader, .. } => {
                self.unconfirmed = self.unconfirmed.wrapping_add(1);
                ClanOp::Create { clan: self.unconfirmed.wrapping_neg(), name, tag, leader }
            }
            op => op,
        };
        let visible = self.visible.get_or_insert_with(|| self.confirmed.copy());
        let e = visible.apply(op.clone(), op.clan())?;
        self.items += 1;
        let it = Item { op: Some(op), plain: None, number: self.items };
        self.pending.push_back(it.clone());
        self.enqueue(it);
        Ok(e)
    }

    fn online_elsewhere(&self, username: &str) -> bool {
        (self.online_elsewhere)(username)
    }

    fn invite(&mut self, inviter: &str, inviter_group: i32, invited: &str) -> bool {
        let to = (self.clan_world_of)(invited);
        if to == 0 {
            return false;
        }
        let i = ClanInvite { inviter: inviter.to_string(), inviter_group, invited: invited.to_string() };
        let body = wire::clan_invite(&i).expect("an invitation's names are written");
        self.items += 1;
        self.enqueue(Item { op: None, plain: Some(Message::of(to, wire::CLAN_INVITE, body)), number: self.items });
        true
    }

    fn note(&mut self, to: &str, line: Note) {
        let at = (self.clan_world_of)(to);
        if at != 0 {
            let kind = match line.kind {
                NoteKind::Message => 0,
                NoteKind::Box => 1,
                NoteKind::BigBox => 2,
            };
            let n = ClanNote { to: to.to_string(), kind, text: line.text };
            let body = wire::clan_note(&n).expect("a line for a player is written");
            self.items += 1;
            self.enqueue(Item { op: None, plain: Some(Message::of(at, wire::CLAN_NOTE, body)), number: self.items });
        }
    }

    // ---- the tick boundary ----

    /// Before what arrived is applied: the players' view is `confirmed` again while it is.
    fn begin(&mut self) {
        if self.visible.is_some() {
            self.visible = None;
            self.settling = true;
        }
    }

    /// One clan message, in the bus's order.
    fn received(&mut self, kind: i32, from: i32, instance: i64, body: &[u8]) -> Result<Vec<ClanEvent>, Fault> {
        let mut events = Vec::new();
        match kind {
            wire::CLAN => {
                let cm = wire::read_clan(body)?;
                let mine = from == self.world && instance == self.instance;
                if mine {
                    // Every op given up before this one was written is known by now.
                    self.forget_given_up();
                    self.pending.pop_front();
                    if let ClanOp::Create { clan, .. } = &cm.op {
                        self.made_as.insert(*clan, if cm.accepted { cm.clan } else { 0 });
                    }
                    if !cm.accepted {
                        // The record decided on the clans at this point of the bus's order, which confirmed now
                        // holds: its reason is this one, or none when it could not decide the op.
                        let reason = self.confirmed.refusal(&cm.op);
                        self.refused.push(Refused { op: cm.op.clone(), reason });
                    }
                    self.settling = true;
                }
                if !cm.accepted || self.included(&cm) {
                    return Ok(events);
                }
                let chat = matches!(cm.op, ClanOp::Chat { .. });
                let mut e = self.confirmed.apply(cm.op, cm.clan)?;
                if !chat {
                    self.confirmed.set_version(&mut e, cm.version);
                }
                if !mine {
                    events.push(ClanEvent::Arrived(e));
                }
            }
            wire::CLAN_INVITE => {
                let i = wire::read_clan_invite(body)?;
                events.push(ClanEvent::Invited {
                    inviter: i.inviter,
                    inviter_group: i.inviter_group,
                    invited: i.invited,
                });
            }
            wire::CLAN_NOTE => {
                let n = wire::read_clan_note(body)?;
                // Clans.java:627-631: a kind but the boxes' is a message.
                let kind = match n.kind {
                    1 => NoteKind::Box,
                    2 => NoteKind::BigBox,
                    _ => NoteKind::Message,
                };
                events.push(ClanEvent::Noted { to: n.to, line: Note { kind, text: n.text } });
            }
            _ => return Err(Fault::illegal_argument(format!("not a clan message: {kind}"))),
        }
        Ok(events)
    }

    /// After what arrived: this world's ops still on their way applied after `confirmed`, and the players told.
    fn settle(&mut self) -> Option<Vec<Refused>> {
        self.forget_given_up();
        if !self.pending.is_empty() {
            let mut visible = self.confirmed.copy();
            for it in &self.pending {
                let mut op = it.op.clone().expect("a pending item is an op");
                if op.clan() < 0 && !matches!(op, ClanOp::Create { .. }) {
                    let id = self.made_as.get(&op.clan()).copied().unwrap_or(op.clan());
                    op = with_clan(op, id);
                }
                if visible.refusal(&op).is_none() {
                    let id = op.clan();
                    if let Err(f) = visible.apply(op, id) {
                        panic!("an op its refusal accepts throws: {f}");
                    }
                }
            }
            self.visible = Some(visible);
        }
        if self.pending.is_empty() {
            self.made_as.clear();
        }
        let told = self.settling.then(|| self.refused.clone());
        self.refused.clear();
        self.settling = false;
        told
    }

    // ---- the writes ----

    /// Lockstep: writes everything submitted, in order, now, until the instance is found down, after which nothing
    /// more of it is written, as on a live world. Game thread, in the host's step. A failure the record cannot settle
    /// (the database out of reach, or the refusal itself unwritable) is the host's.
    fn drain(&mut self) -> Result<(), Fault> {
        while let Some(it) = self.writer.peek() {
            if !self.writer.write(&it)? {
                return Ok(());
            }
            self.writer.poll();
        }
        Ok(())
    }

    /// Where the writer's failures are logged: the world's log.
    fn log(&mut self, log: Log) {
        self.writer.outage.log(log);
    }
}

impl Writer {
    fn peek(&self) -> Option<Item> {
        lock(&self.outbox).front().cloned()
    }

    fn poll(&self) {
        lock(&self.outbox).pop_front();
    }

    fn enqueue(me: &Arc<Writer>, it: Item) {
        lock(&me.outbox).push_back(it);
        if let Some(writing) = &me.writing
            && writing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok()
        {
            let writer = me.clone();
            std::thread::Builder::new()
                .name(format!("clans-{}", me.world))
                .spawn(move || writer.drain_live())
                .expect("the clans' writer starts");
        }
    }

    /// Live: writes what is queued, in order, until the world is fenced. An outage is waited out and logged; an item
    /// the database fails on otherwise is never tried again ([`Writer::write`]).
    fn drain_live(&self) {
        let writing = self.writing.as_ref().expect("a live writer");
        let mut backoff = 50u64;
        loop {
            while let Some(it) = self.peek() {
                match self.write(&it) {
                    Ok(false) => return,
                    Ok(true) => {
                        self.outage.reached();
                        self.poll();
                        backoff = 50;
                    }
                    Err(e) => {
                        if !self.outage.wait_out(&e) {
                            // Not even its refusal could be written: the item is given up, loudly.
                            self.outage.line(&format!("could not write {}, given up: {e}", self.describe(&it)));
                            if it.op.is_some() {
                                lock(&self.given_up).push_back(it.number);
                            }
                            self.poll();
                            continue;
                        }
                        std::thread::sleep(Duration::from_millis(backoff));
                        backoff = (backoff * 2).min(2_000);
                    }
                }
            }
            writing.store(false, Ordering::SeqCst);
            // An item queued after the last peek and before the flag fell starts no writer of its own.
            if lock(&self.outbox).is_empty()
                || writing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err()
            {
                return;
            }
        }
    }

    /// One item, as [`Writer::write_as`] writes it. When the database fails on it for any reason but an outage (the
    /// record failing on the op, a statement the database refuses), trying again would fail again: the failure is
    /// logged once, and an op goes on the bus as refused instead, so every world passes over it and this one settles
    /// its view; a plain message is dropped. An outage is returned, to be waited out.
    #[must_use = "false: the instance is no longer up, and nothing was written"]
    fn write(&self, it: &Item) -> Result<bool, StoreError> {
        match self.write_as(it, false) {
            Ok(up) => Ok(up),
            Err(e) => {
                if Outage::out_of_reach(&e) {
                    return Err(e);
                }
                let settled = if it.op.is_some() { ", refused" } else { ", dropped" };
                self.outage.line(&format!("the record failed on {}{settled}: {e}", self.describe(it)));
                self.write_as(it, true)
            }
        }
    }

    fn describe(&self, it: &Item) -> String {
        match (&it.op, &it.plain) {
            (Some(op), _) => format!("op {}", op_text(&recorded(&lock(&self.own).assigned, op))),
            (None, Some(m)) => format!("message {} to world {}", m.kind, m.to),
            (None, None) => unreachable!("an item is an op or a message"),
        }
    }

    /// One item in one transaction, which first checks this world's instance is up, as the bus's writes do, and
    /// leaves the item's number on the world's row: an op through the record with its verdict on the bus, a plain
    /// message on the bus; with `refuse`, the op as refused, and no plain message. An item whose number the row holds
    /// already landed in an attempt whose answer was lost, and is not written again. False when the instance is no
    /// longer up, and nothing is written.
    #[must_use = "false: the instance is no longer up, and nothing was written"]
    fn write_as(&self, it: &Item, refuse: bool) -> Result<bool, StoreError> {
        let _order = lock(&MEMORY_ORDER);
        let mut own = lock(&self.own);
        let own = &mut *own;
        let (world, instance) = (self.world, self.instance);
        let up = self.db.tx(|c| {
            if c.update(
                "UPDATE worlds SET clan_item = ? WHERE number = ? AND instance = ? AND up AND clan_item < ?",
                &[P::Long(it.number), P::Int(world), P::Long(instance), P::Long(it.number)],
            )? == 0
            {
                let rows = c.query(
                    "SELECT up AND instance = ? FROM worlds WHERE number = ?",
                    &[P::Long(instance), P::Int(world)],
                )?;
                return Ok(match rows.first() {
                    Some(rs) => get::bool(rs, 1)?,
                    None => false,
                });
            }
            own.attempted = None;
            if it.plain.is_some() && refuse {
                return Ok(true);
            }
            let m = match &it.plain {
                Some(m) => m.clone(),
                None => {
                    let op = recorded(&own.assigned, it.op.as_ref().expect("an item is an op or a message"));
                    let v = if refuse {
                        Verdict { accepted: false, clan: op.clan(), version: 0, refusal: None }
                    } else {
                        clan_store::apply(c, &op)?
                    };
                    if let ClanOp::Create { clan, .. } = &op {
                        own.assigned.insert(*clan, if v.accepted { v.clan } else { 0 });
                    }
                    let cm = ClanMessage { op, accepted: v.accepted, clan: v.clan, version: v.version };
                    let body = wire::clan(&cm).map_err(|f| Failure::Thrown(StoreError::IllegalState(f.to_string())))?;
                    Message::of(ALL_WORLDS, wire::CLAN, body)
                }
            };
            own.attempted = if self.endpoint.post_within(c, &m)? { None } else { Some(m) };
            Ok(true)
        })?;
        if up && let Some(m) = own.attempted.take() {
            self.endpoint.post(m);
        }
        own.attempted = None;
        Ok(up)
    }
}

/// `op` as the record takes it: a clan this world made named by the record's id once it has one.
fn recorded(assigned: &HashMap<i32, i32>, op: &ClanOp) -> ClanOp {
    if op.clan() < 0 && !matches!(op, ClanOp::Create { .. }) {
        with_clan(op.clone(), assigned.get(&op.clan()).copied().unwrap_or(0))
    } else {
        op.clone()
    }
}

/// `op` about clan `id`.
fn with_clan(op: ClanOp, id: i32) -> ClanOp {
    match op {
        o @ ClanOp::Create { .. } => o,
        ClanOp::Join { username, group, preferred_icon, .. } => {
            ClanOp::Join { clan: id, username, group, preferred_icon }
        }
        ClanOp::Leave { username, .. } => ClanOp::Leave { clan: id, username },
        ClanOp::Rank { actor, username, rank, .. } => ClanOp::Rank { clan: id, actor, username, rank },
        ClanOp::Settings { actor, setting, state, .. } => ClanOp::Settings { clan: id, actor, setting, state },
        ClanOp::Chat { from, from_group, from_preferred_icon, text, .. } => {
            ClanOp::Chat { clan: id, from, from_group, from_preferred_icon, text }
        }
    }
}

/// `op` as Java's record writes itself (`ClanOp.toString`), for the writer's lines.
pub fn op_text(op: &ClanOp) -> String {
    match op {
        ClanOp::Create { clan, name, tag, leader } => {
            format!("Create[clan={clan}, name={name}, tag={tag}, leader={leader}]")
        }
        ClanOp::Join { clan, username, group, preferred_icon } => {
            format!("Join[clan={clan}, username={username}, group={group}, preferredIcon={preferred_icon}]")
        }
        ClanOp::Leave { clan, username } => format!("Leave[clan={clan}, username={username}]"),
        ClanOp::Rank { clan, actor, username, rank } => {
            format!("Rank[clan={clan}, actor={actor}, username={username}, rank={rank}]")
        }
        ClanOp::Settings { clan, actor, setting, state } => {
            format!("Settings[clan={clan}, actor={actor}, setting={setting}, state={state}]")
        }
        ClanOp::Chat { clan, from, from_group, from_preferred_icon, text } => format!(
            "Chat[clan={clan}, from={from}, fromGroup={from_group}, fromPreferredIcon={from_preferred_icon}, text={text}]"
        ),
    }
}
