//! `ScopedPool.java`: one world as one audience was last sent it, its [`ViewScope`] applied to every row, and what
//! each change changed for it, per class: the keys gone, the rows new to the audience or another mob's at a key it
//! holds, and the rows changed with what they were. A class the scope gives ids of its own ([`PublicIds`]) goes under
//! them, every other under the feed's keys. Trailing nulls are cut from rows.
//!
//! An id of the audience's own is a login's: given when its row is first sent and kept until the feed no longer holds
//! that login at the key, so a row back in sight comes back under the id it went under. A row sent whole carries its
//! last hit, line and bubble only while the game's client would still show them, and only those that came while the
//! audience held the row; a row whose hits are the bar's steps alone holds them only while the client draws the bar.

use crate::feed_world::{self, BAR_SHOWN_MS, CLASSES, Change, FeedWorld, KeySet};
use crate::long_long_map::LongLongMap;
use crate::public_ids::PublicIds;
use crate::row::{self, Cell, Row};
use crate::view_scope::{self, ViewScope};
use crate::world_wire::{Changes, Keys};
use fastrsc_world::LongMap;
use std::sync::Arc;

/// A failure Java throws as a `RuntimeException` partway through a frame: the hub ends the audience's viewers to be
/// seeded afresh ([`crate::map_hub`]'s restart).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed(pub String);

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// `Row.get(col)`: `Objects.checkIndex`'s failure past the row's end.
fn get(row: &Row, col: usize) -> Result<Cell, Failed> {
    if col >= row.len() {
        return Err(Failed(format!("Index {col} out of bounds for length {}", row.len())));
    }
    Ok(row.at(col))
}

/// A mob's id in a class with ids of the audience's own, and its name as the feed last gave it; one pending
/// (`pending_since` the epoch ms it became so, else -1) awaits a frame to find its login again.
#[derive(Clone, Debug)]
struct Session {
    id: i64,
    name: Option<Arc<str>>,
    pending_since: i64,
}

impl Session {
    fn new(id: i64, name: Option<Arc<str>>) -> Session {
        Session { id, name, pending_since: -1 }
    }

    fn pending(&self) -> bool {
        self.pending_since >= 0
    }
}

/// How long a pending id waits for its login: the feed's next frames, with room.
pub const PENDING_MS: i64 = 5 * 60_000;

/// No value at a key of the primitive maps, whose values are ticks.
const NONE: i64 = i64::MIN;

/// The event columns: each value's column, its tick's, how long the client shows the value, and how long a row sent
/// whole carries the tick.
const EVENTS: [[i64; 4]; 3] = [
    [row::DMG as i64, row::DMG_TICK as i64, feed_world::SPLAT_SHOWN_MS, BAR_SHOWN_MS],
    [row::MSG as i64, row::MSG_TICK as i64, feed_world::LINE_SHOWN_MS, feed_world::LINE_SHOWN_MS],
    [row::BUBBLE as i64, row::BUBBLE_TICK as i64, feed_world::BUBBLE_SHOWN_MS, feed_world::BUBBLE_SHOWN_MS],
];

/// What a change changed for an audience, by class in [`CLASSES`]' order.
pub type Delta = Vec<(&'static str, Changes)>;

pub struct ScopedPool {
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    scope: ViewScope,
    /// Per class, by the feed's key, the row as the audience was last sent it.
    sent: Vec<LongMap<Arc<Row>>>,
    /// Per class with ids of the audience's own, by the feed's key, the login it holds.
    own: Vec<Option<LongMap<Session>>>,
    /// Per class, the keys the audience holds under, which a frame's ranks count among.
    held: Vec<Keys>,
    /// Per class, by the feed's key, the tick from which the audience has held the row as this mob's.
    since: Vec<LongLongMap>,
    /// Per class, by the feed's key, the tick of the hit whose bar a row the audience holds shows.
    bars: Vec<LongLongMap>,
    /// Per class, by the feed's key, the tick from which a hit gives a held row a bar, where later than `since`'s.
    bars_from: Vec<LongLongMap>,
}

/// The place of class `cls` in [`CLASSES`].
pub fn class_of(cls: &str) -> usize {
    CLASSES.iter().position(|c| *c == cls).unwrap_or_else(|| panic!("no class {cls}"))
}

impl ScopedPool {
    /// A pool of `scope`, the time read from `clock`, epoch ms.
    pub fn new(scope: ViewScope, clock: Arc<dyn Fn() -> i64 + Send + Sync>) -> ScopedPool {
        ScopedPool {
            own: CLASSES.iter().map(|c| scope.own_ids(c).then(LongMap::new)).collect(),
            clock,
            scope,
            sent: CLASSES.iter().map(|_| LongMap::new()).collect(),
            held: CLASSES.iter().map(|_| Keys::empty()).collect(),
            since: CLASSES.iter().map(|_| LongLongMap::new()).collect(),
            bars: CLASSES.iter().map(|_| LongLongMap::new()).collect(),
            bars_from: CLASSES.iter().map(|_| LongLongMap::new()).collect(),
        }
    }

    pub fn scope(&self) -> &ViewScope {
        &self.scope
    }

    /// What `change` of `world` changed for this audience, by class; none when nothing.
    pub fn delta(&mut self, world: &FeedWorld, change: &Change, ids: &mut PublicIds) -> Result<Option<Delta>, Failed> {
        let tick = world.tick();
        let mut out = Vec::with_capacity(CLASSES.len());
        let mut any = false;
        for (ci, cls) in CLASSES.iter().enumerate() {
            let changed = change.keys(cls);
            let renewed = change.renewed_keys(cls);
            let touched = touched(world, change, changed, &self.sent[ci], &self.bars[ci]);
            if change.emptied
                && let Some(mine) = &mut self.own[ci]
            {
                // A lost feed may come back with the same logins: each waits for its next full snapshot.
                let now = (self.clock)();
                for i in 0..mine.slots() {
                    if let Some(x) = mine.at(i)
                        && !x.pending()
                    {
                        let s = Session { pending_since: now, ..x.clone() };
                        let k = mine.key_at(i);
                        mine.put(k, s);
                    }
                }
            }
            let mut c = Changes::new(self.held[ci].clone());
            for &key in &touched {
                let feed = world.row(cls, key).cloned();
                let name = match &feed {
                    None => None,
                    Some(f) => get(f, row::NAME)?.as_str().map(Arc::from),
                };
                let is_renewed = !renewed.is_empty() && renewed.contains(key);
                let ended = match &mut self.own[ci] {
                    None => None,
                    Some(mine) => ended_login(&*self.clock, mine, key, feed.as_ref(), &name, change, is_renewed),
                };
                let mut now = match &feed {
                    None => None,
                    Some(f) => cut(self.scope.row(cls, f))?,
                };
                let before = self.sent[ci].get(key).cloned();
                let mine = self.own[ci].as_ref();
                let held_as = match mine {
                    None => key,
                    Some(m) => match &ended {
                        Some(e) => e.id,
                        None => {
                            if before.is_none() {
                                -1
                            } else {
                                m.get(key).expect("a held row's login").id
                            }
                        }
                    },
                };
                let whole = now.as_ref().is_some_and(|n| {
                    before.is_none()
                        || (if mine.is_none() { is_renewed } else { ended.is_some() })
                        || !before.as_ref().expect("before").same_at(n, 1)
                });
                if now.is_none() || whole {
                    self.bars_from[ci].remove(key, NONE);
                }
                if let Some(n) = now.take() {
                    let bar_since = if whole {
                        tick
                    } else {
                        self.since[ci].get(key, tick).max(self.bars_from[ci].get(key, i64::MIN))
                    };
                    now = Some(bar_shown(world, n, bar_since)?);
                }
                match &mut now {
                    None => {
                        if before.is_some() {
                            self.sent[ci].remove(key);
                            self.since[ci].remove(key, NONE);
                            c.gone(held_as);
                        }
                    }
                    Some(n) if whole => {
                        self.since[ci].put(key, tick);
                        let mut id = key;
                        if let Some(mine) = &mut self.own[ci] {
                            if before.is_some() && ended.is_some() {
                                c.gone(held_as);
                            }
                            let s = match mine.get(key) {
                                Some(s) => s.clone(),
                                None => {
                                    let s = Session::new(ids.next(), name.clone());
                                    mine.put(key, s.clone());
                                    s
                                }
                            };
                            id = s.id;
                            Arc::make_mut(n).set_num(row::KEY, id);
                        }
                        c.full(id, shown(world, n, Some(tick)));
                        self.sent[ci].put(key, n.clone());
                    }
                    Some(n) => {
                        let before = before.as_ref().expect("a row held");
                        if !same_columns(before, n) {
                            if self.own[ci].is_some() {
                                Arc::make_mut(n).set_num(row::KEY, held_as);
                            }
                            // A login through a full snapshot: a hit, line or bubble from the frames it stands for may
                            // have come while the row was hidden, so it is not sent; the pool keeps it, so it is not
                            // sent later either.
                            let sending =
                                if is_renewed { Arc::new(without_new_events(before, n, tick)) } else { n.clone() };
                            if sending.at(row::DMG_TICK).is_null() && !n.at(row::DMG_TICK).is_null() {
                                // Its hit was not sent, so neither is a bar for it, now or later.
                                self.bars_from[ci].put(key, tick);
                                *n = bar_shown(world, n.clone(), tick)?;
                            }
                            if !same_columns(before, &sending) {
                                c.patch(held_as, before.clone(), sending);
                            }
                            self.sent[ci].put(key, n.clone());
                        }
                    }
                }
                let bar_at = match &now {
                    Some(n) if view_scope::bar_only(n) => get(n, row::DMG_TICK)?.as_long(),
                    _ => None,
                };
                match bar_at {
                    Some(at) => self.bars[ci].put(key, at),
                    None => {
                        self.bars[ci].remove(key, NONE);
                    }
                }
            }
            if change.full
                && let Some(mine) = &mut self.own[ci]
            {
                let mut gone = Vec::new();
                for i in 0..mine.slots() {
                    if let Some(x) = mine.at(i)
                        && (x.pending() || world.row(cls, mine.key_at(i)).is_none())
                    {
                        gone.push(mine.key_at(i));
                    }
                }
                for k in gone {
                    mine.remove(k);
                }
            }
            any |= !c.empty();
            self.held[ci] = c.after();
            out.push((*cls, c));
        }
        Ok(any.then_some(out))
    }

    /// Forgets every row the audience was sent and every login's id, as a new audience holds none.
    pub fn forget(&mut self) {
        self.forget_rows();
        for mine in self.own.iter_mut().flatten() {
            mine.clear();
        }
    }

    fn forget_rows(&mut self) {
        self.sent.iter_mut().for_each(LongMap::clear);
        self.since.iter_mut().for_each(LongLongMap::clear);
        self.bars.iter_mut().for_each(LongLongMap::clear);
        self.bars_from.iter_mut().for_each(LongLongMap::clear);
        self.held.iter_mut().for_each(|h| *h = Keys::empty());
    }

    /// Forgets every row the audience was sent and takes `world`'s afresh, as a full snapshot: each login still at its
    /// key under the same name keeps its id.
    pub fn rebuild(&mut self, world: &FeedWorld, ids: &mut PublicIds) -> Result<(), Failed> {
        self.forget_rows();
        let mut keys = Vec::new();
        for (ci, cls) in CLASSES.iter().enumerate() {
            let mut now = world.keys(cls);
            if let Some(mine) = &self.own[ci] {
                for i in 0..mine.slots() {
                    if mine.at(i).is_some() {
                        now.push(mine.key_at(i));
                    }
                }
            }
            keys.push((*cls, KeySet::of(now)));
        }
        let change = Change { keys: keys.clone(), renewed: keys, full: true, ..Change::default() };
        self.delta(world, &change, ids)?;
        Ok(())
    }

    /// The key the audience holds the feed's `key` of `cls` under; -1 when it holds no such row.
    pub fn key(&self, cls: &str, key: i64) -> i64 {
        let ci = class_of(cls);
        if self.sent[ci].get(key).is_none() {
            return -1;
        }
        match &self.own[ci] {
            None => key,
            Some(mine) => mine.get(key).expect("a held row's login").id,
        }
    }

    /// The feed's key of the login the audience knows by `id` of `cls`; -1 for an id it gives no login it holds.
    pub fn feed_key(&self, cls: &str, id: i64) -> i64 {
        let Some(mine) = &self.own[class_of(cls)] else { return id };
        for i in 0..mine.slots() {
            if let Some(x) = mine.at(i)
                && x.id == id
                && !x.pending()
            {
                return mine.key_at(i);
            }
        }
        -1
    }

    /// A row of `cls` as the audience holds it, by the key it holds it under; only for a class with no ids of the
    /// audience's own.
    pub fn held(&self, cls: &str, key: i64) -> Option<Arc<Row>> {
        let ci = class_of(cls);
        assert!(self.own[ci].is_none(), "{cls} goes under the audience's own ids");
        self.sent[ci].get(key).cloned()
    }

    /// Everything this audience holds of `world`, each row a full record.
    pub fn seed(&self, world: &FeedWorld) -> Delta {
        let mut out = Vec::with_capacity(CLASSES.len());
        for (ci, cls) in CLASSES.iter().enumerate() {
            let mut c = Changes::new(Keys::empty());
            let rows = &self.sent[ci];
            for i in 0..rows.slots() {
                if let Some(r) = rows.at(i) {
                    let key = rows.key_at(i);
                    let id = match &self.own[ci] {
                        None => key,
                        Some(mine) => mine.get(key).expect("a held row's login").id,
                    };
                    c.full(id, shown(world, r, Some(self.since[ci].get(key, NONE))));
                }
            }
            out.push((*cls, c));
        }
        out
    }
}

/// The keys of a class a change touches for this audience, each once: those it changed, then each whose bar the
/// game's client no longer draws, then for a change that emptied the world, every key the audience holds.
fn touched(
    world: &FeedWorld,
    change: &Change,
    changed: &KeySet,
    was: &LongMap<Arc<Row>>,
    bar: &LongLongMap,
) -> Vec<i64> {
    let mut out: Vec<i64> = changed.iter().collect();
    for i in 0..bar.slots() {
        if bar.used(i) && !world.showing(bar.value_at(i), BAR_SHOWN_MS) && !changed.contains(bar.key_at(i)) {
            out.push(bar.key_at(i));
        }
    }
    if change.emptied {
        let mut seen = LongLongMap::new();
        for &k in &out {
            seen.put(k, 1);
        }
        for i in 0..was.slots() {
            if was.at(i).is_some() && !seen.contains_key(was.key_at(i)) {
                out.push(was.key_at(i));
            }
        }
    }
    out
}

/// Whether two rows hold the same values in every column but the key, a missing column holding null.
fn same_columns(a: &Row, b: &Row) -> bool {
    (1..a.len().max(b.len())).all(|col| a.same_at(b, col))
}

/// `now` without each hit, line and bubble from before `tick` that `before` has not; without such a hit's bar too.
fn without_new_events(before: &Row, now: &Row, tick: i64) -> Row {
    let mut out = now.clone();
    let bar = view_scope::bar_only(&out);
    for e in EVENTS {
        let (value, at_col) = (e[0] as usize, e[1] as usize);
        if let Some(at) = out.long(at_col)
            && at < tick
            && before.long(at_col) != Some(at)
        {
            out.clear(value);
            out.clear(at_col);
            if bar && value == row::DMG {
                out.clear(row::HP);
            }
        }
    }
    out
}

/// `row` without its hits when they are the bar's steps alone and the client draws no bar: for no hit since `from`,
/// nor within [`BAR_SHOWN_MS`] of the last frame read.
fn bar_shown(world: &FeedWorld, row: Arc<Row>, from: i64) -> Result<Arc<Row>, Failed> {
    if !view_scope::bar_only(&row)
        || row.long(row::DMG_TICK).is_some_and(|at| at >= from && world.showing(at, BAR_SHOWN_MS))
    {
        return Ok(row);
    }
    let mut out = Arc::unwrap_or_clone(row);
    out.clear(row::HP);
    Ok(cut(Some(Arc::new(out)))?.expect("a row"))
}

/// `row` as a full record of it is sent: without a hit, line or bubble from before `from`, or that the game's client
/// would no longer show, a hit's tick kept while its bar shows; and without hits that are the bar's steps alone while
/// there is no bar. Trailing nulls cut, the key kept.
fn shown(world: &FeedWorld, row: &Arc<Row>, from: Option<i64>) -> Arc<Row> {
    let mut out: Option<Row> = None;
    for e in EVENTS {
        let (value_col, tick_col) = (e[0] as usize, e[1] as usize);
        if let Some(at) = row.long(tick_col) {
            let before = from.is_some_and(|f| at < f);
            let value = !before && world.showing(at, e[2]);
            let tick = !before && world.showing(at, e[3]);
            if !value || !tick {
                let o = out.get_or_insert_with(|| (**row).clone());
                if !value {
                    o.clear(value_col);
                }
                if !tick {
                    o.clear(tick_col);
                }
            }
        }
    }
    let dmg_tick_after = out.as_ref().map_or_else(|| row.has(row::DMG_TICK), |o| o.has(row::DMG_TICK));
    if view_scope::bar_only(row) && !dmg_tick_after {
        out.get_or_insert_with(|| (**row).clone()).clear(row::HP);
    }
    match out {
        None => row.clone(),
        Some(mut o) => {
            let mut last = o.len().saturating_sub(1);
            while last > 0 && !o.has(last) {
                last -= 1;
            }
            o.resize(last + 1);
            Arc::new(o)
        }
    }
}

/// `row` without its trailing nulls, none for none; a scoped row needs its key and id.
fn cut(row: Option<Arc<Row>>) -> Result<Option<Arc<Row>>, Failed> {
    let Some(row) = row else { return Ok(None) };
    if row.len() >= 2 && row.has(row.len() - 1) {
        return Ok(Some(row));
    }
    let mut r = Arc::unwrap_or_clone(row);
    if r.cut().len() < 2 {
        return Err(Failed(format!("a scoped row needs its key and id: {r}")));
    }
    Ok(Some(Arc::new(r)))
}

/// The login at `key` that `change` ended, taken out of `mine`; none when none did.
fn ended_login(
    clock: &dyn Fn() -> i64,
    mine: &mut LongMap<Session>,
    key: i64,
    feed: Option<&Arc<Row>>,
    name: &Option<Arc<str>>,
    change: &Change,
    renewed: bool,
) -> Option<Session> {
    let s = mine.get(key)?.clone();
    if s.pending() {
        if change.emptied {
            return None;
        }
        // The same login only under the same name, and only soon after.
        if feed.is_none() || clock() - s.pending_since > PENDING_MS || s.name != *name {
            mine.remove(key);
            return Some(s);
        }
        mine.put(key, Session::new(s.id, name.clone()));
        return None;
    }
    if feed.is_none() || (renewed && (!change.full || s.name != *name)) {
        mine.remove(key);
        return Some(s);
    }
    if s.name != *name {
        mine.put(key, Session::new(s.id, name.clone()));
    }
    None
}
