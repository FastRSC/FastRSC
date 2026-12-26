//! `fastrsc.server.SqlLane`: upstream's SQL thread pool (`Server.submitSql`, Server.java:1087-1093), content's work
//! that reads the store and hands what it found back to the game as events (PlayerModerator.java:119-273), and the
//! staff commands' reads and writes of the store.
//!
//! Work asked for in a tick runs between that tick and the next, at the head of the next tick's boundary work, on
//! the game thread: the reference's SQL thread, started in the tick, has finished by the next. The events it adds
//! reach the world's store once it is done, in the order it added them, so they run in the next pass of the event
//! phase, as upstream's added from its SQL thread do. Content's work holds the world's content, which no other
//! thread may hold, so live it runs there too, where the Java server runs it on a worker. Its reads of the store
//! ([`work_read`]) are waited for in lockstep and test mode; live, a read the store has not answered leaves the work
//! where it is and the tick goes on, and once the store has answered the work runs again at a boundary from its
//! start, each read it made before handed the answer it had, until it ends: what the worker hands over once it is
//! done. So a work does nothing before its last read but read the world and add events (which wait for its end);
//! its reads ask the same of the store each time it runs, as they ask what it read before them.
//!
//! A staff command's read or write is waited for where it is asked in lockstep and test mode, and on the work; live
//! the tick goes on, and what it hands back runs at the next boundary, in the order asked (the Java game thread runs
//! each from its inbox as its future completes).

use crate::event::EventId;
use crate::fault::{Fault, Kind};
use crate::model::GameWorld;
use crate::persist::character_store::{AccountChange, ChangeOutcome, Rename, Renamed, Renaming};
use crate::persist::{CharacterStore, Completion, StoreError};
use std::any::Any;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Content's work on the lane, which runs again from its start after a read the store had yet to answer.
pub type Work = Box<dyn FnMut(&mut GameWorld) -> Result<(), Fault>>;

/// The answers a work's reads had, in the order it asked them, each a `Result<T, StoreError>`.
type Known = Vec<Rc<dyn Any>>;

/// The read a work waits for: its answer once the store has given it.
type Waiting = Box<dyn FnMut() -> Option<Rc<dyn Any>>>;

/// What runs once a store's answer is in, on the game thread.
pub type Then<T> = Box<dyn FnOnce(&mut GameWorld, Result<T, StoreError>) -> Result<(), Fault>>;

/// An answer the tick did not wait for: none while the store has not answered, else what it hands back.
type Answered = Box<dyn FnMut(&mut GameWorld) -> Option<Result<(), Fault>>>;

/// The world's SQL lane, `GameWorld.sql`.
pub struct SqlLane {
    store: Option<Arc<dyn CharacterStore>>,
    waits: bool,
    asked: Vec<Work>,
    /// The work now running: the events it adds wait for its end (`SqlLane.ADDED`).
    on_work: bool,
    added: Vec<EventId>,
    answers: Vec<Answered>,
    /// The running work's reads' answers so far, and how many of them it has asked for in this run.
    known: Known,
    reads: usize,
    /// The read the running work found unanswered, which leaves it where it is.
    waiting: Option<Waiting>,
}

impl Default for SqlLane {
    fn default() -> SqlLane {
        SqlLane::none()
    }
}

impl SqlLane {
    /// A world on its own: no store, and every read waited for.
    pub fn none() -> SqlLane {
        SqlLane {
            store: None,
            waits: true,
            asked: Vec::new(),
            on_work: false,
            added: Vec::new(),
            answers: Vec::new(),
            known: Vec::new(),
            reads: 0,
            waiting: None,
        }
    }

    /// The lane over the world's store; `waits` when the game thread waits for its work where it asks (lockstep,
    /// test mode).
    pub fn new(store: Arc<dyn CharacterStore>, waits: bool) -> SqlLane {
        SqlLane { store: Some(store), ..SqlLane::none() }.waiting(waits)
    }

    fn waiting(mut self, waits: bool) -> SqlLane {
        self.waits = waits;
        self
    }

    /// Live: the game thread no longer waits for the store where it asks ([`crate::game_server::GameServer::go_live`]).
    pub fn go_live(&mut self) {
        self.waits = false;
    }

    /// The store the host attached after the boot.
    pub fn store_at(&mut self, store: Arc<dyn CharacterStore>) {
        self.store = Some(store);
    }

    /// The world's store, for content's staff commands' writes and the loads they wait on: a world with none has
    /// a null lane, as the Java world alone has.
    pub fn store(&self) -> Result<Arc<dyn CharacterStore>, Fault> {
        self.store.clone().ok_or_else(Fault::null_pointer)
    }

    /// Whether this is the lane of a world on its own, where the Java world has none.
    pub fn is_null(&self) -> bool {
        self.store.is_none()
    }

    /// Whether the game thread waits for the store where it asks (lockstep and test mode).
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// Whether the content now running is the lane's work, which may wait for the store as long as it likes.
    pub fn on_work(&self) -> bool {
        self.on_work
    }

    /// `submitSql(runnable)`: the work, for the next boundary.
    pub fn submit(&mut self, work: Work) {
        self.asked.push(work);
    }

    /// `SqlLane.added`: takes an event the running work adds, to hand over once the work is done; false off the
    /// work.
    pub fn added(&mut self, e: EventId) -> bool {
        if !self.on_work {
            return false;
        }
        self.added.push(e);
        true
    }

    /// Whether anything waits for the boundary.
    pub fn pending(&self) -> bool {
        !self.asked.is_empty() || !self.answers.is_empty()
    }
}

/// The store's failure as the lane's join gives it: a refusal of the port as it is, anything else a
/// `StoreFailure`, as upstream's become a `GameDatabaseException`.
pub fn failure(e: StoreError) -> Fault {
    if matches!(e, StoreError::Unreachable(_)) {
        return Fault::from(e);
    }
    Fault::new(Kind::Runtime, "fastrsc.server.SqlLane$StoreFailure", Some(e.to_string()))
}

/// `SqlLane.runBetweenTicks`: the answers that have come, in the order asked, then the work asked for since the
/// last boundary, in the order asked. A refusal of the port in the work fails where it is thrown, contained or
/// stopping the tick; anything else ends the work with what it had added, logged as the pool's future keeps it and
/// nobody reads it (Server.java:1087-1089).
pub fn run_between_ticks(world: &mut GameWorld) -> Result<(), Fault> {
    let mut answers = std::mem::take(&mut world.sql.answers);
    let mut left = Vec::new();
    let mut failed = None;
    for mut a in answers.drain(..) {
        if failed.is_some() {
            left.push(a);
            continue;
        }
        match a(world) {
            None => left.push(a),
            Some(Ok(())) => {}
            Some(Err(e)) => failed = Some(e),
        }
    }
    left.append(&mut world.sql.answers);
    world.sql.answers = left;
    if let Some(e) = failed {
        return Err(e);
    }
    let batch = std::mem::take(&mut world.sql.asked);
    for work in batch {
        if let Some(waiting) = run_work(world, work, Vec::new())? {
            world.sql.answers.push(waiting);
        }
    }
    Ok(())
}

/// One run of `work`, its reads answered `known` so far: ended, with what it added handed over; or left at a read
/// the store has yet to answer, what it added let go, and the answer that runs it again once that read is answered.
fn run_work(world: &mut GameWorld, mut work: Work, known: Known) -> Result<Option<Answered>, Fault> {
    world.sql.on_work = true;
    world.sql.known = known;
    world.sql.reads = 0;
    let done = work(world);
    world.sql.on_work = false;
    let added = std::mem::take(&mut world.sql.added);
    let mut known = std::mem::take(&mut world.sql.known);
    if let Some(mut waiting) = world.sql.waiting.take() {
        not_taken(world, &added);
        let mut work = Some(work);
        return Ok(Some(Box::new(move |world| {
            known.push(waiting()?);
            match run_work(world, work.take().expect("a work runs again once"), std::mem::take(&mut known)) {
                Ok(None) => Some(Ok(())),
                Ok(Some(again)) => {
                    world.sql.answers.push(again);
                    Some(Ok(()))
                }
                Err(e) => Some(Err(e)),
            }
        })));
    }
    match done {
        Ok(()) => {}
        Err(e) if e.kind == Kind::Unsupported => {
            world.contain(e.clone(), "the world", "the SQL pool's work")?;
            world.log_line(&format!("the SQL thread: {e}"));
        }
        Err(e) if e.is_runtime() => world.log_line(&format!("the SQL thread: {e}")),
        Err(e) => {
            // An `Error` fails the pool's future, which hands it over wrapped: nothing the work added is.
            world.log_line(&format!("the SQL thread: java.util.concurrent.CompletionException: {e}"));
            not_taken(world, &added);
            return Ok(None);
        }
    }
    for id in added {
        // A stopped event the arena has let go is taken as added, as content's own add takes it.
        if world.events.get(id).is_some() && !world.add_made_event(id) {
            world.events.not_taken(id);
        }
    }
    Ok(None)
}

/// The events a work asked to add that it does not hand over: their makers hear they are out of the store.
fn not_taken(world: &mut GameWorld, added: &[EventId]) {
    for &id in added {
        world.events.not_taken(id);
    }
}

/// A read the lane's work makes of the store, where it runs ([`work_read`]).
pub enum WorkRead<T> {
    /// Its answer, which this run of the work had before or which the store has given.
    Known(Result<T, StoreError>),
    /// The read asked where the game thread waits for the store (lockstep and test mode), to be joined.
    Join(Completion<T>),
}

/// The lane's work's next read of the store, which `ask` asks where this run of the work had no answer for it
/// before: its answer where known; else, live, the work left where it is (a failure it is to pass up, which the lane
/// takes back), to run again once the store has answered (`SqlLane.playerIps`, `linkedPlayers`).
pub fn work_read<T: Clone + 'static>(
    world: &mut GameWorld,
    ask: impl FnOnce(&Arc<dyn CharacterStore>) -> Completion<T>,
) -> Result<WorkRead<T>, Fault> {
    let lane = &mut world.sql;
    let k = lane.reads;
    lane.reads += 1;
    if let Some(known) = lane.known.get(k) {
        let got = known.downcast_ref::<Result<T, StoreError>>().expect("a work asks the same of each run");
        return Ok(WorkRead::Known(got.clone()));
    }
    let f = ask(&lane.store()?);
    if lane.waits || !lane.on_work {
        return Ok(WorkRead::Join(f));
    }
    let mut f = Some(f);
    if let Some(got) = f.as_mut().and_then(Completion::take) {
        lane.known.push(Rc::new(got.clone()));
        return Ok(WorkRead::Known(got));
    }
    lane.waiting = Some(Box::new(move || {
        let got = f.as_mut()?.take()?;
        f = None;
        Some(Rc::new(got) as Rc<dyn Any>)
    }));
    Err(Fault::new(Kind::Error, "fastrsc.server.SqlLane$Waiting", Some("the store has yet to answer".to_string())))
}

/// `SqlLane.read`: a staff command's read of the store, `then` on the game thread with its value, or with its
/// failure once that is logged. Waited for here in lockstep and test mode, on the lane's work, and once it is done;
/// live, the tick goes on while it is read.
pub fn read<T: Send + 'static>(
    world: &mut GameWorld,
    f: Completion<T>,
    what: &str,
    then: Then<T>,
) -> Result<(), Fault> {
    read_within(world, f, what, None, then)
}

/// [`read`] of a read that fails once `limit_ms` of wall time pass unanswered (`orTimeout`), live; waited for, it is
/// answered whenever the store answers.
pub fn read_within<T: Send + 'static>(
    world: &mut GameWorld,
    f: Completion<T>,
    what: &str,
    limit_ms: Option<i64>,
    then: Then<T>,
) -> Result<(), Fault> {
    if world.sql.waits || world.sql.on_work || f.is_done() {
        let got = f.join();
        if let Err(e @ StoreError::Unreachable(_)) = got {
            // A refusal of the port is thrown where the read is asked, as the lane's join throws it.
            return Err(Fault::from(e));
        }
        if let Err(e) = &got {
            world.log_line(&format!("could not read {what}: {e}"));
        }
        return then(world, got);
    }
    let what = what.to_string();
    let deadline = limit_ms.map(|l| world.wall_time().saturating_add(l));
    let mut f = Some(f);
    let mut then = Some(then);
    world.sql.answers.push(Box::new(move |world| {
        let got = match f.as_mut()?.take() {
            Some(got) => {
                if let Err(e) = &got {
                    world.log_line(&format!("could not read {what}: {e}"));
                }
                got
            }
            None if deadline.is_some_and(|d| world.wall_time() > d) => {
                world.log_line(&format!("could not read {what}: {TIMEOUT}"));
                Err(StoreError::Rejected(TIMEOUT.to_string()))
            }
            None => return None,
        };
        f = None;
        Some(then.take().expect("an answer runs once")(world, got))
    }));
    Ok(())
}

/// What a read past its limit fails with, as `orTimeout`'s `TimeoutException` prints.
const TIMEOUT: &str = "java.util.concurrent.TimeoutException";

/// `SqlLane.write`: a staff command's write, which upstream makes on the plugin thread while the game thread waits:
/// waited for here in lockstep and test mode, and on the lane's work, its failure thrown into the command; live,
/// left to finish on its lane, after which a failure is logged on the game thread. The world's in-memory reads
/// (`StaffIndex`) have taken it already.
pub fn write(world: &mut GameWorld, f: Completion<()>, what: &str) -> Result<(), Fault> {
    if world.sql.waits || world.sql.on_work {
        return f.join().map_err(failure);
    }
    let what = what.to_string();
    let mut f = Some(f);
    world.sql.answers.push(Box::new(move |world| {
        let got = f.as_mut()?.take()?;
        f = None;
        if let Err(e) = got {
            world.log_line(&format!("could not write {what}: {e}"));
        }
        Some(Ok(()))
    }));
    Ok(())
}

/// What runs on the game thread once, when a change or a rename first waits for the database.
pub type OutOfReach = Box<dyn FnOnce(&mut GameWorld) -> Result<(), Fault>>;

/// What runs on the game thread with what came of a change or a rename.
pub type Done<T> = Box<dyn FnOnce(&mut GameWorld, T) -> Result<(), Fault>>;

/// The store's failure as the lane logs it: `CompletionException`'s cause.
fn cause(e: &StoreError) -> String {
    e.to_string()
}

/// An answer queued for the boundary: `then` with `f`'s value or failure once it is in.
fn queued<T: 'static>(
    world: &mut GameWorld,
    f: Completion<T>,
    then: impl FnOnce(&mut GameWorld, Result<T, StoreError>) -> Result<(), Fault> + 'static,
) {
    let mut f = Some(f);
    let mut then = Some(then);
    world.sql.answers.push(Box::new(move |world| {
        let got = f.as_mut()?.take()?;
        f = None;
        Some(then.take().expect("an answer runs once")(world, got))
    }));
}

/// `SqlLane.change` (SqlLane.java:204-226): a staff command's account change of a target another world holds
/// (docs/account-changes.md §4.9): `then` on the game thread with its outcome once it commits; before it,
/// `out_of_reach` once when the change waits for the database. Waited for here in lockstep and test mode, and on the
/// lane's work. A failure other than an outage is logged, and `then` does not run.
pub fn change(
    world: &mut GameWorld,
    change: AccountChange,
    out_of_reach: OutOfReach,
    then: Done<ChangeOutcome>,
) -> Result<(), Fault> {
    let store = world.sql.store()?;
    if world.sql.waits || world.sql.on_work {
        let waited = Arc::new(AtomicBool::new(false));
        let mark = waited.clone();
        let o = store
            .change_account(change, Some(Box::new(move || mark.store(true, Ordering::SeqCst))))
            .join()
            .map_err(failure)?;
        if waited.load(Ordering::SeqCst) {
            out_of_reach(world)?;
        }
        return then(world, o);
    }
    let (waiting_done, waiting) = Completion::<()>::pair();
    let username = change.username.clone();
    let f = store.change_account(change, Some(Box::new(move || waiting_done.complete(Ok(())))));
    // The store lets the reminder go unrun once it no longer waits: then nothing is told.
    queued(world, waiting, move |world, waited| if waited.is_ok() { out_of_reach(world) } else { Ok(()) });
    queued(world, f, move |world, got| match got {
        Err(e) => {
            world.log_line(&format!("could not change {username}'s account: {}", cause(&e)));
            Ok(())
        }
        Ok(o) => then(world, o),
    });
    Ok(())
}

/// `SqlLane.rename` (SqlLane.java:236-271): `renamePlayer` and `insertFormerName` (MySqlGameDatabase.java:179-221,
/// :2838-2852) as the store makes them ([`CharacterStore::rename`]): `then` on the game thread with what became of
/// the rename; before it, `out_of_reach` once when the rename waits for the database. Waited for here in lockstep and
/// test mode, and left to finish on its lane live, so a logout it follows is not held up. A failure other than an
/// outage is logged, and `then` does not run: a player's logout goes on whatever became of its rename. The completion
/// answered is done on the game thread once `then` has run, or failed with the failure once it is logged.
pub fn rename(
    world: &mut GameWorld,
    r: Rename,
    how: Renaming,
    out_of_reach: OutOfReach,
    then: Done<Renamed>,
) -> Result<Completion<()>, Fault> {
    let store = world.sql.store()?;
    let old_name = r.old_name.clone();
    if world.sql.waits || world.sql.on_work {
        let waited = Arc::new(AtomicBool::new(false));
        let mark = waited.clone();
        let o = match store.rename(r, how, Some(Box::new(move || mark.store(true, Ordering::SeqCst)))).join() {
            Ok(o) => o,
            Err(e @ StoreError::Unreachable(_)) => return Err(Fault::from(e)),
            Err(e) => {
                world.log_line(&format!("could not rename {old_name}: {}", cause(&e)));
                return Ok(Completion::failed(e));
            }
        };
        if waited.load(Ordering::SeqCst) {
            out_of_reach(world)?;
        }
        then(world, o)?;
        return Ok(Completion::done(()));
    }
    let (answered_done, answered) = Completion::<()>::pair();
    let (waiting_done, waiting) = Completion::<()>::pair();
    let f = store.rename(r, how, Some(Box::new(move || waiting_done.complete(Ok(())))));
    queued(world, waiting, move |world, waited| if waited.is_ok() { out_of_reach(world) } else { Ok(()) });
    queued(world, f, move |world, got| match got {
        Err(e) => {
            world.log_line(&format!("could not rename {old_name}: {}", cause(&e)));
            answered_done.complete(Err(e));
            Ok(())
        }
        Ok(o) => {
            let done = then(world, o);
            answered_done.complete(Ok(()));
            done
        }
    });
    Ok(answered)
}

/// `SqlLane.writeAnswered` (SqlLane.java:274-287): a staff command's write whose outcome it answers, as upstream
/// answers once its statement has run: `then` on the game thread with the write's failure, none once it is written.
/// Waited for here in lockstep and test mode, and on the lane's work.
pub fn write_answered(world: &mut GameWorld, f: Completion<()>, then: Done<Option<StoreError>>) -> Result<(), Fault> {
    if world.sql.waits || world.sql.on_work {
        let failure = match f.join() {
            Ok(()) => None,
            Err(e @ StoreError::Unreachable(_)) => return Err(Fault::from(e)),
            Err(e) => Some(e),
        };
        return then(world, failure);
    }
    queued(world, f, move |world, got| then(world, got.err()));
    Ok(())
}

/// `SqlLane.answer`: the store's answer for a caller that waits for it its own way.
pub fn answer<T>(f: Completion<T>) -> Result<T, Fault> {
    f.join().map_err(failure)
}
