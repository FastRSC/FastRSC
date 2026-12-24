//! `fastrsc.server.net.HostedMemoryAsks`: the website's asks of a user's kept memory, shown or edited
//! (docs/hosted-engine.md §10.1), each taken to whoever owns the store then: a seat's fleet, which takes it at its next
//! tick and changes the store live; a seat let go of, whose copy here the engine changes and its next save writes; or
//! the rows, read, changed by an engine with no seat and written back by compare-and-write, again on a race, the user
//! guarded so that no bot of theirs loads them meanwhile. A store passing between owners (a bot logging in, a save being
//! stored) is looked at again until it settles. An edit is made to the store as it is then, whatever was read before:
//! the later of it and a script's write stands. The JVM writes the rows; the engine renders, edits and checks the
//! stores. A deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::{self as ef, Malformed, MemoryAnswer};
use super::engine_link::EngineLink;
use super::engine_links::EngineLinks;
use super::engine_world::{self, Copy, Owner};
use crate::persist::character_store::CharacterStore;
use crate::persist::hosted_memory::{Kept, Loaded, User};
use fastrsc_map::json::Node;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The most asks waiting on the engine or the rows at once.
pub const MOST: usize = 64;
/// How long an ask waits for its answer.
pub const WAIT_MS: u64 = 4_000;
/// How long an ask waits for its store's owner to settle: within [`WAIT_MS`], with time left for a row's edit.
pub const SETTLE_MS: u64 = 3_000;
/// Between looks at a store settling.
pub const AGAIN_MS: u64 = 50;
pub const EDITS_MOST: usize = 256;
pub const EDIT_BYTES: usize = 60_000;

/// What answers an ask: once, on any thread, with the `memory` event's data.
pub type Answer = Box<dyn FnOnce(String) + Send>;

struct Ask {
    id: i64,
    user: i64,
    op: i32,
    store: i32,
    world: i32,
    character_id: i64,
    character: String,
    edits: Vec<u8>,
}

/// Where an ask's engine ask went.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Fleet,
    Copy,
    Row,
}

/// An ask on its way: answered once, by the engine, the rows or the time-out.
struct Pending {
    ask: Ask,
    settle_by: Instant,
    /// Guarded by the asks (`HostedMemoryAsks.java` guards these fields by its own lock).
    m: Mutex<Fields>,
}

struct Fields {
    answer: Option<Answer>,
    route: Option<Route>,
    /// A copy's, and what it held when asked of.
    copy: Option<Copy>,
    mark: i64,
    /// The rows as read.
    rows: Option<Loaded>,
    /// Whether it holds its user's guard; whether its rows are being read or its edit written.
    guarded: bool,
    reading: bool,
    writing: bool,
    answered: bool,
}

impl Pending {
    fn f(&self) -> MutexGuard<'_, Fields> {
        self.m.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
struct State {
    /// The asks waiting, by their number on the engine's link.
    pending: HashMap<i32, Arc<Pending>>,
    next: i32,
}

pub struct HostedMemoryAsks {
    me: Weak<HostedMemoryAsks>,
    hub: Weak<EngineLinks>,
    state: Mutex<State>,
    rows: Mutex<Option<Arc<dyn CharacterStore>>>,
}

impl HostedMemoryAsks {
    pub fn new(hub: Weak<EngineLinks>) -> Arc<HostedMemoryAsks> {
        Arc::new_cyclic(|me| HostedMemoryAsks {
            me: me.clone(),
            hub,
            state: Mutex::new(State::default()),
            rows: Mutex::new(None),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hub(&self) -> Arc<EngineLinks> {
        self.hub.upgrade().expect("the asks' hub outlives them")
    }

    /// Where the rows are read and written: the first given stands.
    pub fn rows(&self, store: Arc<dyn CharacterStore>) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        if rows.is_none() {
            *rows = Some(store);
        }
    }

    fn store(&self) -> Option<Arc<dyn CharacterStore>> {
        self.rows.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// `then` run on a thread of its own after `ms`, while the asks stand.
    fn after(&self, ms: u64, then: impl FnOnce(&HostedMemoryAsks) + Send + 'static) {
        let me = self.me.clone();
        std::thread::Builder::new()
            .name("hosted-memory-ask".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                if let Some(me) = me.upgrade() {
                    then(&me);
                }
            })
            .expect("a memory ask's timer");
    }

    /// The website's ask `msg`, whose `id` its answer carries; `answer` takes the `memory` event's data.
    pub fn ask(&self, msg: &Node, answer: Answer) {
        let id = msg.path("id").as_long_or(0);
        let a = match parse(msg, id) {
            Ok(a) => a,
            Err(why) => {
                answer(outcome(id, "refused", &why));
                return;
            }
        };
        let n = {
            let mut s = self.lock();
            if s.pending.len() >= MOST {
                drop(s);
                answer(outcome(id, "unavailable", "too many asks: try again shortly"));
                return;
            }
            let mut number;
            loop {
                s.next = s.next.wrapping_add(1);
                number = s.next;
                if number != 0 && !s.pending.contains_key(&number) {
                    break;
                }
            }
            let fields = Fields {
                answer: Some(answer),
                route: None,
                copy: None,
                mark: 0,
                rows: None,
                guarded: false,
                reading: false,
                writing: false,
                answered: false,
            };
            s.pending.insert(
                number,
                Arc::new(Pending {
                    ask: a,
                    settle_by: Instant::now() + Duration::from_millis(SETTLE_MS),
                    m: Mutex::new(fields),
                }),
            );
            number
        };
        self.after(WAIT_MS, move |me| me.expire(n));
        self.route(n);
    }

    /// Ask `n` taken to its store's owner now.
    fn route(&self, n: i32) {
        let p = {
            let s = self.lock();
            let Some(p) = s.pending.get(&n).cloned() else { return };
            let mut f = p.f();
            if f.answered {
                return;
            }
            f.route = None;
            drop(f);
            p
        };
        let a = &p.ask;
        let hub = self.hub();
        if a.store != ef::STORE_BOT {
            // Before the seats are looked at: a load of theirs coming back from now on is dropped.
            self.guard(&hub, &p);
        }
        match self.holder(&hub, a) {
            Some(Owner::Fleet { link, seat, world }) => {
                self.unguard(&hub, &p);
                {
                    let _s = self.lock();
                    p.f().route = Some(Route::Fleet);
                }
                link.send(ef::memory_ask(
                    n,
                    a.op,
                    a.store,
                    world,
                    seat,
                    &format!("u{}", a.user),
                    &a.character,
                    &[],
                    &[],
                    &a.edits,
                ));
                return;
            }
            Some(Owner::Wait) => {
                self.unguard(&hub, &p);
                self.again(n, &p);
                return;
            }
            Some(Owner::Copy(c)) => {
                self.unguard(&hub, &p);
                let held = c.world.snapshot_of(&c);
                let l = hub.any_link();
                let Some(held) = held else {
                    self.again(n, &p);
                    return;
                };
                let Some(l) = l else {
                    self.finish(n, outcome(a.id, "unavailable", ""));
                    return;
                };
                {
                    let _s = self.lock();
                    let mut f = p.f();
                    f.route = Some(Route::Copy);
                    f.copy = Some(c);
                    f.mark = held.mark;
                }
                l.send(ef::memory_ask(
                    n,
                    a.op,
                    a.store,
                    a.world,
                    0,
                    &format!("u{}", a.user),
                    &a.character,
                    &held.base,
                    &held.log,
                    &a.edits,
                ));
                return;
            }
            None => {}
        }
        let Some(store) = self.store() else {
            self.unguard(&hub, &p);
            self.finish(n, outcome(a.id, "unavailable", ""));
            return;
        };
        self.guard(&hub, &p);
        {
            let _s = self.lock();
            let mut f = p.f();
            f.route = Some(Route::Row);
            f.rows = None;
            f.reading = true;
        }
        let me = self.me.clone();
        let pending = p.clone();
        store.hosted_memory_rows(a.user, a.character_id, &a.character, a.world).when_complete(move |m| {
            let Some(me) = me.upgrade() else { return };
            let p = pending;
            let a = &p.ask;
            let hub = me.hub();
            let l = if m.is_ok() { hub.any_link() } else { None };
            let rows = {
                let _s = me.lock();
                let mut f = p.f();
                f.reading = false;
                if let (false, Some(_), Ok(m)) = (f.answered, &l, &m) {
                    f.rows = Some(m.clone());
                }
                f.rows.clone()
            };
            let (Some(m), Some(l)) = (rows, l) else {
                // Answered meanwhile (its time-out ends the guard from here on), or no engine to ask.
                me.unguard(&hub, &p);
                me.finish(n, outcome(a.id, "unavailable", ""));
                return;
            };
            let (base, log) = if a.store == ef::STORE_USER {
                (engine_world::user_row(&m.user), Vec::new())
            } else {
                let k = if a.store == ef::STORE_BOT { &m.bot } else { &m.world };
                (k.base.clone(), k.log.clone())
            };
            l.send(ef::memory_ask(
                n,
                a.op,
                a.store,
                a.world,
                0,
                &format!("u{}", a.user),
                &a.character,
                &base,
                &log,
                &a.edits,
            ));
        });
    }

    /// Ask `n`, whose store is settling, looked at again shortly; unavailable once it has waited its while.
    fn again(&self, n: i32, p: &Pending) {
        if Instant::now() > p.settle_by {
            self.finish(n, outcome(p.ask.id, "unavailable", "in use: try again shortly"));
            return;
        }
        self.after(AGAIN_MS, move |me| me.route(n));
    }

    fn guard(&self, hub: &EngineLinks, p: &Pending) {
        {
            let _s = self.lock();
            let mut f = p.f();
            if f.guarded {
                return;
            }
            f.guarded = true;
        }
        hub.users().lock().guard(p.ask.user);
    }

    fn unguard(&self, hub: &EngineLinks, p: &Pending) {
        {
            let _s = self.lock();
            let mut f = p.f();
            if !f.guarded {
                return;
            }
            f.guarded = false;
        }
        hub.users().lock().unguard(p.ask.user);
    }

    /// Who holds `a`'s store across the hub's worlds: a fleet first, else a seat let go of; settling where any world
    /// says so or the user's memory has changes no save stored; none where none holds it.
    fn holder(&self, hub: &EngineLinks, a: &Ask) -> Option<Owner> {
        let mut copy = None;
        let mut settling = false;
        for w in hub.worlds() {
            match w.holder(a.store, a.user, a.world, &a.character) {
                Some(h @ Owner::Fleet { .. }) => return Some(h),
                Some(Owner::Wait) => settling = true,
                Some(h @ Owner::Copy(_)) if copy.is_none() => copy = Some(h),
                _ => {}
            }
        }
        if settling {
            return Some(Owner::Wait);
        }
        if copy.is_none() && a.store != ef::STORE_BOT && hub.users().lock().unstored(a.user, a.world) {
            return Some(Owner::Wait);
        }
        copy
    }

    /// The engine's answer to ask `a.ask`, on `l`'s reader thread.
    pub fn answered(&self, _l: &Arc<EngineLink>, a: MemoryAnswer) -> Result<(), Malformed> {
        let n = a.ask;
        let (p, route) = {
            let s = self.lock();
            let Some(p) = s.pending.get(&n).cloned() else { return Ok(()) };
            let f = p.f();
            let Some(route) = f.route else { return Ok(()) };
            if f.answered || route == Route::Row && f.rows.is_none() {
                return Ok(());
            }
            drop(f);
            (p, route)
        };
        let hub = self.hub();
        let ask = &p.ask;
        if a.outcome == ef::MEMORY_NOT_HELD {
            // Its seat's fleet let go of it since: taken to its owner now.
            self.unguard(&hub, &p);
            self.again(n, &p);
            return Ok(());
        }
        let shown = shown(ask.id, &a, route == Route::Fleet);
        let edited = ask.op == ef::EDIT && a.outcome == ef::MEMORY_DONE;
        if !edited || route == Route::Fleet {
            self.unguard(&hub, &p);
            self.finish(n, shown);
            return Ok(());
        }
        if route == Route::Copy {
            let (c, mark) = {
                let _s = self.lock();
                let f = p.f();
                (f.copy.clone().expect("a copy's ask"), f.mark)
            };
            if c.world.edited(&c, mark, a.part, &a.bytes)? {
                self.finish(n, shown);
            } else {
                // Its seat taken up or ended, or its copy changed, since: made again where the store is now.
                self.again(n, &p);
            }
            return Ok(());
        }
        {
            let _s = self.lock();
            let mut f = p.f();
            if f.answered {
                return Ok(());
            }
            f.writing = true;
        }
        let user = if ask.store == ef::STORE_USER { Some(engine_world::user(&a.bytes)?) } else { None };
        self.write(n, p, Arc::new(a), user, shown);
        Ok(())
    }

    /// Ask `n`'s edit, `a`, written to the rows read: where they still hold what was read, else made again on them as
    /// they are now; a user's memory the engine changed where it holds it written over an earlier version alone.
    fn write(&self, n: i32, p: Arc<Pending>, a: Arc<MemoryAnswer>, user: Option<User>, shown: String) {
        let ask = &p.ask;
        let was = {
            let _s = self.lock();
            p.f().rows.clone().expect("rows read")
        };
        let kept = if ask.store == ef::STORE_USER {
            None
        } else {
            let k = if ask.store == ef::STORE_BOT { &was.bot } else { &was.world };
            Some(if a.part == ef::PART_LOG {
                let mut log = k.log.clone();
                log.extend_from_slice(&a.bytes);
                Kept { base: k.base.clone(), log }
            } else {
                Kept { base: a.bytes.clone(), log: Vec::new() }
            })
        };
        let live = a.part == ef::MEMORY_LIVE;
        let Some(rows) = self.store() else { return };
        let me = self.me.clone();
        let (k, u) = (kept.clone(), user.clone());
        rows.hosted_memory_replace(
            ask.user,
            ask.character_id,
            &ask.character,
            ask.world,
            was,
            kept.unwrap_or(Kept::EMPTY),
            user.unwrap_or(User::NONE),
        )
        .when_complete(move |written| {
            let Some(me) = me.upgrade() else { return };
            let hub = me.hub();
            let ask = &p.ask;
            match written {
                Err(_) => {
                    me.wrote(&hub, &p);
                    me.finish(n, outcome(ask.id, "unavailable", ""));
                }
                Ok(true) => {
                    if ask.store != ef::STORE_BOT {
                        hub.users().lock().replaced(ask.user, ask.world, k.as_ref(), u);
                    }
                    me.wrote(&hub, &p);
                    me.finish(n, shown);
                }
                Ok(false) if live => {
                    let Some(rows) = me.store() else { return };
                    let then = me.me.clone();
                    rows.hosted_memory_rows(ask.user, 0, "", 0).when_complete(move |m| {
                        let Some(me) = then.upgrade() else { return };
                        let hub = me.hub();
                        let ask = &p.ask;
                        let at = u.as_ref().map_or(0, |u| u.version);
                        match m {
                            Ok(m) if m.user.version < at => {
                                {
                                    let _s = me.lock();
                                    p.f().rows = Some(m);
                                }
                                me.write(n, p, a, u, shown);
                            }
                            m => {
                                // Stored since at its version or past it, which holds the edit: done.
                                me.wrote(&hub, &p);
                                me.finish(n, if m.is_err() { outcome(ask.id, "unavailable", "") } else { shown });
                            }
                        }
                    });
                }
                Ok(false) => {
                    // The row changed since it was read: the edit made again on it as it is now.
                    me.wrote(&hub, &p);
                    me.route(n);
                }
            }
        });
    }

    /// Ask `p`'s edit written, or given up: its guard ends.
    fn wrote(&self, hub: &EngineLinks, p: &Pending) {
        {
            let _s = self.lock();
            p.f().writing = false;
        }
        self.unguard(hub, p);
    }

    /// Ask `n` unanswered past [`WAIT_MS`]: answered so, and let go of. Its guard ends here, unless its rows are being
    /// read or its edit written: once that is done.
    fn expire(&self, n: i32) {
        let (p, unguard, answer) = {
            let mut s = self.lock();
            let Some(p) = s.pending.remove(&n) else { return };
            let mut f = p.f();
            if f.answered {
                return;
            }
            f.answered = true;
            let unguard = !f.reading && !f.writing;
            let answer = f.answer.take();
            drop(f);
            (p, unguard, answer)
        };
        if unguard {
            self.unguard(&self.hub(), &p);
        }
        if let Some(answer) = answer {
            answer(outcome(p.ask.id, "unavailable", "no answer"));
        }
    }

    /// Ask `n` answered `json`, once.
    fn finish(&self, n: i32, json: String) {
        let answer = {
            let mut s = self.lock();
            let Some(p) = s.pending.remove(&n) else { return };
            let mut f = p.f();
            if f.answered {
                return;
            }
            f.answered = true;
            f.answer.take()
        };
        if let Some(answer) = answer {
            answer(json);
        }
    }

    /// How many asks wait; for a test.
    pub fn waiting(&self) -> usize {
        self.lock().pending.len()
    }
}

/// The website's `memory` event's data of the engine's answer `a`; `live` where a seat's fleet gave it.
fn shown(id: i64, a: &MemoryAnswer, live: bool) -> String {
    let outcome = match a.outcome {
        ef::MEMORY_DONE => "done",
        ef::MEMORY_REFUSED => "refused",
        _ => "unreadable",
    };
    let mut b = head(id, outcome, &a.why);
    b.push_str(&format!(",\"version\":\"{:016x}\"", a.version as u64));
    b.push_str(&format!(",\"live\":{live},\"kept\":{},\"cap\":{}", a.kept, a.cap));
    if !a.tree.is_empty() {
        // The engine's JSON as it came: the website reads it.
        b.push_str(",\"tree\":");
        b.push_str(&String::from_utf8_lossy(&a.tree));
    }
    b.push('}');
    b
}

fn outcome(id: i64, outcome: &str, why: &str) -> String {
    let mut b = head(id, outcome, why);
    b.push('}');
    b
}

/// An answer's JSON up to its why, its object open, written by hand as the JVM's is.
fn head(id: i64, outcome: &str, why: &str) -> String {
    let mut b = format!("{{\"id\":{id},\"outcome\":\"{outcome}\",\"why\":\"");
    for c in why.chars() {
        if c == '"' || c == '\\' {
            b.push('\\');
            b.push(c);
        } else if (c as u32) < 0x20 {
            b.push_str(&format!("\\u00{:x}{:x}", c as u32 >> 4, c as u32 & 15));
        } else {
            b.push(c);
        }
    }
    b.push('"');
    b
}

/// `msg` as an ask; why not for one that is not.
fn parse(msg: &Node, id: i64) -> Result<Ask, String> {
    let user = msg.path("user").as_long_or(0);
    if user <= 0 {
        return Err("no user".into());
    }
    let store = match msg.path("store").as_string_or("").as_str() {
        "bot" => ef::STORE_BOT,
        "world" => ef::STORE_WORLD,
        "user" => ef::STORE_USER,
        _ => return Err(format!("no store {}", msg.path("store").to_json())),
    };
    let world = if store == ef::STORE_WORLD { msg.path("world").as_int_or(0) } else { 0 };
    if store == ef::STORE_WORLD && (world <= 0 || world > 0xFFFF) {
        return Err(format!("no world {}", msg.path("world").to_json()));
    }
    let character_id = if store == ef::STORE_BOT { msg.path("characterId").as_long_or(0) } else { 0 };
    let character = if store == ef::STORE_BOT { msg.path("character").as_string_or("") } else { String::new() };
    if store == ef::STORE_BOT
        && (character_id <= 0 || character.is_empty() || fastrsc_java::string::length(&character) > 64)
    {
        return Err("no character".into());
    }
    let edits = match msg.get("edits") {
        None => None,
        Some(e) if e.is_null() => None,
        Some(e) => Some(e),
    };
    let Some(edits) = edits else {
        return Ok(Ask { id, user, op: ef::SHOW, store, world, character_id, character, edits: Vec::new() });
    };
    if !edits.is_array() || edits.size() > EDITS_MOST {
        return Err(format!("edits are a list of at most {EDITS_MOST}"));
    }
    let bytes = edits.to_json().into_bytes();
    if bytes.len() > EDIT_BYTES {
        return Err(format!("edits of at most {EDIT_BYTES} bytes"));
    }
    Ok(Ask { id, user, op: ef::EDIT, store, world, character_id, character, edits: bytes })
}
