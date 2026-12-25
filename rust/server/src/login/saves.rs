//! The executor's saves (PlayerSaveRequest): a pass's batch, each player's row, the store's answers, and a logout's
//! departure at its pass.
//!
//! A trade's and a duel's saves commit together, and so do those of players an item passed between
//! (docs/item-integrity.md §13, §14): the joints, the pass's groups, the rows a hand-over rides.
//!
//! Each save taken writes its `T` line in the audit log, and each answer its `A` line (Logins.java:575-600,
//! :1167-1201).
//!
//! Not built: the staff edits a save carries and the login history's close; a player whose session another world
//! holds.

use super::joint::JointId;
use super::logins::{Cx, Logins, Save};
use crate::fault::{Fault, Kind};
use crate::model::player::Player;
use crate::model::player::player::BANK_PRESETS;
use crate::model::player::player_cache::CacheValue;
use crate::model::{GameWorld, PlayerId};
use crate::ops::world_metrics::Saved;
use crate::persist::StaffEditDone;
use crate::persist::character_row::{
    Appearance, CharacterRow, Counts, Friend, Ignore, IronMan, JavaKey, Preset, RowRef, Settings, Slot,
};
use crate::persist::character_store::{Asked, ToSave, UserFlags};
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use crate::persist::handover::Handover;
use crate::persist::login_history::{self, Closed, End, Event};
use crate::player::xp;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// How long a save the store refused waits before it is asked again, in game time.
const RETRY_FAILED_MS: i64 = 10_000;
/// How long a save the database was out of reach for waits before it is asked again, in game time.
const RETRY_UNREACHED_MS: i64 = 2_000;
/// How often the log reminds that saves still wait, in game time.
const REMIND_UNREACHED_MS: i64 = 60_000;

/// The most characters a pass's group holds before the pass splits by joint: what one transaction commits today.
pub const MOST_CHARACTERS_A_GROUP: usize = 256;
/// How often a stop asks again for the saves the store refused, and how long it waits between.
const STOP_TRIES: i32 = 5;
const STOP_PAUSE_MS: u64 = 2_000;
/// `Logins.Unwritable`: a save not made, the player's row, or that of one its saves go with, cannot be built.
const UNWRITABLE: &str = "fastrsc.server.login.Logins$Unwritable";
/// `Logins.Unsettled`: a save not made, an auction house operation of the player's, or of one its saves go with,
/// is not settled.
const UNSETTLED: &str = "fastrsc.server.login.Logins$Unsettled";

/// Joints of these sizes, in order, into groups of at most `most` characters each: a joint is never split, one
/// larger than `most` is a group of its own. Each joint's group, from 0.
pub fn split(sizes: &[usize], most: usize) -> Vec<i32> {
    let mut out = Vec::with_capacity(sizes.len());
    let (mut group, mut size) = (0, 0);
    for &n in sizes {
        if size > 0 && size + n > most {
            group += 1;
            size = 0;
        }
        out.push(group);
        size += n;
    }
    out
}

/// The saves the database was out of reach for.
#[derive(Default)]
pub(super) struct Unreached {
    saves: Vec<Save>,
    retry_at: i64,
    since: Option<i64>,
    remind_at: i64,
}

/// `Logins.queueSave` (Logins.java:2525-2528), wherever the save is asked: the save requests are a set of (player,
/// logout) (LoginExecutor.java:50, PlayerSaveRequest.java:85-98), so a save asked for again before its pass is one
/// save, and each takes its place in the arrivals as it is asked.
pub fn queue_save(world: &mut GameWorld, p: PlayerId, logout: bool) {
    world.player_mut(p).durable_save = true;
    queue(world, p, logout, false);
}

fn queue(world: &mut GameWorld, p: PlayerId, logout: bool, periodic: bool) {
    if world.saves.iter().any(|s| s.player == p && s.logout == logout) {
        return;
    }
    world.arrivals += 1;
    world.saves.push(Save { player: p, logout, arrival: world.arrivals, periodic, linked: false });
}

impl Logins {
    /// [`queue_save`].
    pub fn queue_save(&mut self, world: &mut GameWorld, p: PlayerId, logout: bool) {
        queue_save(world, p, logout);
    }

    /// The autosave interval's save, which the store may commit lazily unless another save was asked of the player.
    pub fn queue_periodic_save(&mut self, world: &mut GameWorld, p: PlayerId) {
        queue(world, p, false, true);
    }

    /// The pass's saves (reference LoginExecutor.java:111-128): the batch sorted by username then arrival and
    /// shuffled on `login-order`. A save writes what the player is as the pass takes it.
    pub(super) fn save_pass(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        self.save_max_skills(cx)?;
        self.save_caches(cx)?;
        self.save_socials(cx)?;
        self.commits_durable(cx.world);
        self.retry_unreached(cx.world);
        self.retry_failed(cx.world);
        self.settle_linked(cx.world);
        let pass = cx.world.save_pass;
        cx.world.save_pass += 1;
        if cx.world.saves.is_empty() && self.settling.is_empty() {
            self.sweep_joints(cx.world);
            return Ok(());
        }
        let by_name = |world: &GameWorld, a: &Save, b: &Save| {
            fastrsc_java::string::compare_to(&world.player(a.player).username, &world.player(b.player).username).cmp(&0)
        };
        let mut batch = std::mem::take(&mut cx.world.saves);
        batch.sort_by(|a, b| by_name(cx.world, a, b).then(a.arrival.cmp(&b.arrival)));
        Self::shuffle(cx.world, &mut batch)?;
        // The saves a hand-over asked for come after the shuffle and take no part in it, so the draws of
        // login-order are the same whatever was handed over.
        let mut settling = std::mem::take(&mut self.settling);
        settling.sort_by(|a, b| by_name(cx.world, a, b));
        batch.append(&mut settling);
        // The players whose logout this pass takes, in the batch's order. Each leaves the world at this pass, its
        // final row taken as it leaves, whatever then becomes of the save,
        // a deliberate deviation (design §2, D-logout-leaves-at-its-pass).
        let mut leave = Vec::new();
        let mut final_in: Vec<PlayerId> = Vec::new();
        for sv in &batch {
            if sv.logout && !final_in.contains(&sv.player) {
                final_in.push(sv.player);
                if cx.world.player(sv.player).membership.in_world() {
                    leave.push(sv.player);
                }
            }
        }
        // A pass holds at most a player's save and its logout save (PlayerSaveRequest.java:85-98), and both write
        // the player as the pass takes it: the logout's alone is written. A departing player's other saves are its
        // final's.
        batch.retain(|sv| sv.logout || !(final_in.contains(&sv.player) || cx.world.player(sv.player).departing));
        self.hold_unready(cx.world, &mut batch);
        let built = self.build_rows(cx.world, &mut batch)?;
        // Saves asked for together (a trade's, a duel's) commit in one transaction,
        // a deliberate deviation (design §2, D-joint-saves). Every joint of the pass goes as one group: one
        // transaction, each lane asked of once; past MOST_CHARACTERS_A_GROUP characters the pass splits by joint
        // (docs/item-integrity.md §14.3). Each save names its joint within the group, so an outage leaves each joint's
        // members to be written together, not the pass's.
        let mut order: Vec<JointId> = Vec::new();
        for sv in &batch {
            if let Some(j) = cx.world.player(sv.player).joint
                && !order.contains(&j)
            {
                order.push(j);
            }
        }
        let sizes: Vec<usize> = order.iter().map(|j| cx.world.joints.get(*j).members.len()).collect();
        let parts = split(&sizes, MOST_CHARACTERS_A_GROUP);
        let first_group = self.group_count + 1;
        let mut groups: BTreeMap<JointId, (i32, i64)> = BTreeMap::new();
        for (k, j) in order.iter().enumerate() {
            groups.insert(*j, (first_group + parts[k], k as i64 + 1));
            self.group_count = self.group_count.max(first_group + parts[k]);
        }
        let mut clusters: BTreeMap<JointId, Arc<Mutex<Cluster>>> = BTreeMap::new();
        let mut of: Vec<Option<Arc<Mutex<Cluster>>>> = Vec::with_capacity(batch.len());
        let mut rows = Vec::with_capacity(batch.len());
        let mut joints: Vec<Option<JointId>> = Vec::with_capacity(batch.len());
        for (sv, row) in batch.iter().zip(built) {
            let p = sv.player;
            let release = sv.logout;
            let player = cx.world.player_mut(p);
            let j = player.joint;
            let (group, joint) = j.map_or((0, 0), |j| groups[&j]);
            let staff_edits = player.staff_edits.clone();
            // A save carrying staff edits is never a lazy one: the edits' marks ride its commit
            // (docs/staff-edits.md §4).
            let periodic = sv.periodic && !release && !player.durable_save && staff_edits.is_empty();
            let handovers = std::mem::take(&mut player.handovers);
            // A hosted bot's memory as its seat holds it, in the same transaction, with a periodic or final save; a
            // durable one tells the seat and writes none (docs/hosted-engine.md §10):
            // a deliberate deviation (design §2, D-hosted-engine).
            let kind = if release {
                crate::persist::hosted_memory::FINAL
            } else if periodic {
                crate::persist::hosted_memory::PERIODIC
            } else {
                crate::persist::hosted_memory::DURABLE
            };
            let hosted = player.hosted_memory.as_ref().and_then(|s| s.take(kind));
            rows.push(ToSave { row, release, periodic, group, handovers, joint, staff_edits, hosted });
            player.durable_save = false;
            let hash = player.username_hash;
            if release {
                history_closed(cx.world, p, Some(&rows[rows.len() - 1].row));
                self.fence.set_asked(p, true);
            }
            joints.push(j);
            // The cluster's number in the audit log, taken as the pass first meets the joint.
            let c = j.map(|j| clusters.entry(j).or_insert_with(|| Cluster::new(cx.world, j)).clone());
            let kind = if release {
                "logout"
            } else if periodic {
                "autosave"
            } else {
                "save"
            };
            taken(cx.world, p, pass, kind, c.as_ref(), &rows[rows.len() - 1].handovers);
            of.push(c);
            self.store_calls += 1;
            self.last_save.insert(hash, self.store_calls);
            self.touched.insert(hash, self.store_calls);
        }
        for j in groups.keys() {
            for m in cx.world.joints.members(*j) {
                cx.world.player_mut(m).joint = None;
                self.joint_asked.insert(m, *j);
            }
        }
        for j in joints.iter().flatten() {
            cx.world.joints.get_mut(*j).asked += 1;
        }
        let carried: Vec<Vec<Handover>> = rows.iter().map(|r| r.handovers.clone()).collect();
        let edits: Vec<Vec<StaffEditDone>> = rows.iter().map(|r| r.staff_edits.clone()).collect();
        let hosted: Vec<_> = rows.iter().map(|r| r.hosted.clone()).collect();
        // Before the store has the saves: a save it commits covers no change whose line the file was not handed.
        cx.world.audit.flush();
        let done = self.ask(cx.world, rows);
        let answers = done.saves.into_iter().zip(done.durable).zip(joints).zip(carried).zip(edits).zip(hosted).zip(of);
        for (sv, ((((((save, durable), j), rides), edits), hosted), c)) in batch.into_iter().zip(answers) {
            let hash = cx.world.player(sv.player).username_hash;
            self.then(cx, save, move |logins, cx, answer| {
                if let Some(j) = j
                    && logins.joint_asked.get(&sv.player) == Some(&j)
                {
                    logins.joint_asked.remove(&sv.player);
                }
                logins.touch(hash);
                answered(cx.world, sv.player, pass, c.as_deref(), rides, answer.as_ref().err());
                // The engine reads no clock: the time from the asking to the answer is not measured here.
                let outcome = match &answer {
                    Ok(_) => Saved::Written,
                    Err(e) if e.out_of_reach() => Saved::Unreachable,
                    Err(StoreError::SessionLost(_)) => Saved::SessionLost,
                    Err(_) => Saved::Failed,
                };
                cx.world.metrics.saved(0, outcome);
                if let Some(j) = j {
                    if matches!(&answer, Err(e) if !matches!(e, StoreError::SessionLost(_))) {
                        rejoin(cx.world, j);
                    }
                    cx.world.joints.get_mut(j).asked -= 1;
                }
                if answer.is_ok() {
                    logins.committed(cx.world, sv.player, pass, durable, edits);
                    if let Some(hosted) = &hosted
                        && let Some(memory) = &cx.world.player(sv.player).hosted_memory
                    {
                        memory.stored(hosted);
                    }
                }
                logins.saved(cx, sv, answer.err())
            })?;
            // The player leaves here, whatever its save: once the store has answered, where the game thread waits
            // for it (lockstep, test mode), after that answer's work as upstream's pass removes it after its save
            // and any rename it ran (PlayerSaveRequest.java:43-46); live, before the answer comes.
            if sv.logout && cx.world.player(sv.player).membership.in_world() {
                self.depart(cx, sv.player)?;
            }
        }
        // A logout whose final save this pass held back (a joint not ready) leaves too.
        for p in leave {
            if cx.world.player(p).membership.in_world() {
                self.depart(cx, p)?;
            }
        }
        self.commits_durable(cx.world);
        self.sweep_joints(cx.world);
        Ok(())
    }

    /// The joints nothing points at any more are let go.
    fn sweep_joints(&mut self, world: &mut GameWorld) {
        if world.joints.is_empty() {
            return;
        }
        let kept: BTreeSet<JointId> = self.joint_asked.values().copied().collect();
        world.joints_sweep(&kept);
    }

    /// Each save's row, in the batch's order, before any is handed to the store (Logins.java:807-848). A row that
    /// cannot be built is a programming bug: its player is held unwritable ([`Logins::unwritable_for`]), its save
    /// and those of the rest of its joint out of `batch`, so nothing passed between them is written on one side
    /// alone.
    fn build_rows(&mut self, world: &mut GameWorld, batch: &mut Vec<Save>) -> Result<Vec<RowRef>, Fault> {
        let mut built: Vec<Option<RowRef>> = Vec::with_capacity(batch.len());
        let mut broken: BTreeSet<JointId> = BTreeSet::new();
        let mut unbuilt: Vec<(PlayerId, Fault)> = Vec::new();
        for sv in batch.iter() {
            let p = sv.player;
            let step =
                format!("{} {}", if sv.logout { "depart:snapshot" } else { "save:row" }, world.player(p).username);
            let row = (self.lifecycle_fault)(&step).and_then(|()| {
                if sv.logout { self.final_row(world, p) } else { self.to_row(world, p, !sv.linked).map(Arc::new) }
            });
            match row {
                Ok(row) => built.push(Some(row)),
                Err(e) if e.is_runtime() => {
                    built.push(None);
                    unbuilt.push((p, e));
                    broken.extend(world.player(p).joint);
                }
                Err(e) => return Err(e),
            }
        }
        if unbuilt.is_empty() {
            return Ok(built.into_iter().flatten().collect());
        }
        let mut rows = built.into_iter();
        let mut kept = Vec::with_capacity(batch.len());
        batch.retain(|sv| {
            let row = rows.next().expect("a row a save");
            let keeps = row.is_some() && !world.player(sv.player).joint.is_some_and(|j| broken.contains(&j));
            if keeps {
                kept.extend(row);
            }
            keeps
        });
        for (p, e) in unbuilt {
            self.unwritable_for(world, p, e)?;
        }
        Ok(kept)
    }

    /// `Logins.unwritable` (Logins.java:914-918): `p`'s save row cannot be built, a programming bug. It is logged,
    /// none of `p`'s rows is written again, and the world fails fast on it: kept for the server, which then runs
    /// no more requests here; under the test capability the pass throws it.
    pub(super) fn unwritable_for(&mut self, world: &mut GameWorld, p: PlayerId, e: Fault) -> Result<(), Fault> {
        let name = world.player(p).username.clone();
        world.log_line(&format!("ALERT the save row of {name} cannot be built: {e}"));
        if !self.unwritable.contains(&p) {
            self.unwritable.push(p);
        }
        if !self.fails_fast {
            return Err(Fault::illegal_state(format!("the save row of {name} cannot be built")));
        }
        self.stopped = true;
        self.unbuildable.push((p, e));
        Ok(())
    }

    /// A link's save of `p`, for this pass, after its shuffle.
    fn settle(&mut self, p: PlayerId) {
        self.settling.push(Save { player: p, logout: false, arrival: 0, periodic: true, linked: true });
    }

    /// A save queued for every member of a linked joint that has none: the periodic kind, which may commit lazily.
    fn settle_linked(&mut self, world: &mut GameWorld) {
        for j in std::mem::take(&mut world.joints.linked) {
            for m in world.joints.members(j) {
                let queued = world.saves.iter().any(|s| s.player == m);
                let player = world.player_mut(m);
                if player.mob.removed || player.joint.is_none() {
                    continue;
                }
                if !player.saving {
                    player.saving = true;
                    self.settle(m);
                } else if !queued {
                    player.save_again = true;
                }
            }
        }
    }

    /// Takes out of `batch`, for a later pass, the saves of a joint not all of whose members are in it: one whose
    /// earlier save is still being written is asked again when that one is (`Player.save_again`), and one whose
    /// save waits out an outage when it is asked again. A departing member is in it only with its final save, which
    /// is then written with the rest; otherwise they wait for that save to be answered, so nothing it handed over
    /// is stored on its taker's side before its own final row is. A member that has left the world, its final
    /// answered, is no longer one.
    fn hold_unready(&mut self, world: &mut GameWorld, batch: &mut Vec<Save>) {
        let mut unready: BTreeSet<JointId> = BTreeSet::new();
        // A player with an auction house operation not yet settled saves nothing until it is, nor does anyone its
        // saves go with: the operation's transaction writes the character, so the database holds it before or
        // after, a deliberate deviation (design §2, D-auction-operations).
        let (waiting, taken): (Vec<Save>, Vec<Save>) =
            batch.drain(..).partition(|sv| world.player(sv.player).auction.is_some());
        *batch = taken;
        for sv in waiting {
            unready.extend(world.player(sv.player).joint);
            world.saves.push(sv);
        }
        let within: BTreeSet<PlayerId> = batch.iter().map(|sv| sv.player).collect();
        for sv in batch.iter() {
            let Some(j) = world.player(sv.player).joint else { continue };
            if unready.contains(&j) {
                continue;
            }
            for m in world.joints.members(j) {
                let member = world.player(m);
                if member.mob.removed && !member.departing {
                    world.joint_drop(j, m);
                }
            }
            for m in world.joints.members(j) {
                if within.contains(&m) {
                    continue;
                }
                unready.insert(j);
                let member = world.player_mut(m);
                if member.departing {
                    continue;
                }
                if !member.saving {
                    member.saving = true;
                    member.durable_save = true;
                    queue(world, m, false, false);
                } else {
                    member.save_again = true;
                }
            }
        }
        if unready.is_empty() {
            return;
        }
        let (held, taken): (Vec<Save>, Vec<Save>) =
            batch.drain(..).partition(|sv| world.player(sv.player).joint.is_some_and(|j| unready.contains(&j)));
        *batch = taken;
        world.saves.extend(held);
    }

    /// The store asked for `rows`; a call that fails outright is every save's failure, asked again as a refused save
    /// is (D-failed-save-retried), a final save with the row it left with: the store has written nothing of them.
    fn ask(&mut self, world: &GameWorld, rows: Vec<ToSave>) -> Asked {
        let n = rows.len();
        match self.store.save_all(rows) {
            Ok(asked) => asked,
            Err(e) => {
                world.log_line(&format!("ALERT the store's save call threw: {e}"));
                Asked {
                    saves: (0..n).map(|_| Completion::failed(e.clone())).collect(),
                    durable: (0..n).map(|_| Completion::failed(e.clone())).collect(),
                }
            }
        }
    }

    /// `p`'s final row: the one taken as it left the world, or, for one whose row was not taken then, taken now.
    /// Every try of its final save writes it.
    fn final_row(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<RowRef, Fault> {
        if let Some(row) = self.fence.row(p) {
            return Ok(row.clone());
        }
        let row = Arc::new(self.last_row(world, p)?);
        self.fence.set_row(world, p, Some(row.clone()))?;
        Ok(row)
    }

    /// `p`'s row as its session ends, at its logout or at a stop: delayed ignores still waiting go into the row's
    /// own cache, not the player's, with these saves alone, a periodic or a link's writing none:
    /// a deliberate deviation (design §2, D-delayed-ignore-expires).
    fn last_row(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<CharacterRow, Fault> {
        let mut row = self.to_row(world, p, true)?;
        if let Some(kept) = crate::player::friends::kept_delayed_ignores(world.player(p)) {
            row.cache.insert(JavaKey(crate::player::friends::DELAYED_IGNORES_KEPT.to_string()), CacheValue::Str(kept));
        }
        Ok(row)
    }

    /// `p`, whose logout save is queued, leaves the world now: its final row taken (but while an auction house
    /// operation of its own is in flight, whose answer may still change its containers, when the save is next
    /// tried), its account's fence holding the final save, then out of every structure of the world.
    fn depart(&mut self, cx: &mut Cx<'_>, p: PlayerId) -> Result<(), Fault> {
        let mut unbuilt = None;
        if self.fence.row(p).is_none() && cx.world.player(p).auction.is_none() && !self.unwritable.contains(&p) {
            let step = format!("depart:snapshot {}", cx.world.player(p).username);
            match (self.lifecycle_fault)(&step).and_then(|()| self.final_row(cx.world, p)) {
                Ok(row) => history_closed(cx.world, p, Some(&row)),
                Err(e) if e.is_runtime() => unbuilt = Some(e),
                Err(e) => return Err(e),
            }
        }
        self.fence.departing(cx.world, p)?;
        departure(cx, p)?;
        // A final row that cannot be built holds the player unwritable once it has left (Logins.java:884-897).
        match unbuilt {
            Some(e) => self.unwritable_for(cx.world, p, e),
            None => Ok(()),
        }
    }

    /// `p`, whose join could not be made, leaves the world now, its final save queued for the next pass: its account
    /// stays fenced until that save is answered.
    pub fn depart_at_once(&mut self, cx: &mut Cx<'_>, p: PlayerId) -> Result<(), Fault> {
        cx.world.player_mut(p).saving = true;
        self.queue_save(cx.world, p, true);
        self.depart(cx, p)
    }

    /// `p`'s final save is answered: committed, or refused as its session lost. Its account is free here.
    fn departed(&mut self, world: &mut GameWorld, p: PlayerId) {
        self.drop_failing(world, p);
        self.release(world, p);
        world.player(p).source.gone();
    }

    fn drop_failing(&mut self, world: &GameWorld, p: PlayerId) {
        if self.failing.contains(&p) {
            self.failing.retain(|f| *f != p);
            world.metrics.saves_failing(self.failing.len() as i32);
        }
    }

    /// The account free here, and the logins' hold on the player object let go.
    fn release(&mut self, world: &mut GameWorld, p: PlayerId) {
        if self.fence.of(p).is_some() {
            self.fence.release(world, p);
            world.release_player(p);
        }
    }

    /// An admission not made (a connection closed before its join, a join that could not be made): the account free
    /// here, its claim let go without a save, as nothing of the row has changed since it was read. One that fails
    /// leaves the session this world's, released at the next beat or taken back by the next login here.
    pub fn not_admitted(&mut self, world: &mut GameWorld, p: PlayerId) {
        self.drop_failing(world, p);
        let id = world.player(p).database_id();
        self.release(world, p);
        drop(self.store.release(id));
    }

    /// A player leaves the world unsaved, its session lost: the account free here, the store holding nothing of it
    /// (`Logins.leftUnsaved`).
    pub fn left_unsaved(&mut self, world: &mut GameWorld, p: PlayerId) {
        self.drop_failing(world, p);
        self.release(world, p);
        world.player(p).source.gone();
    }

    /// A write of `p`'s other than a save (its login stamp, cache, maximum level or socials) refused as another world
    /// holds its session (Logins.java:3733-3812): saving set, so no other save is queued for it, and the player let
    /// go as a save refused so lets it go, unless it is already.
    fn let_go(&mut self, world: &mut GameWorld, p: PlayerId, lost: &str) {
        if world.player(p).session_lost {
            return;
        }
        world.log_line(&format!("let {} go unsaved: {lost}", world.player(p).username));
        world.player_mut(p).saving = true;
        self.lost.push(p);
    }

    /// `p`'s save of `pass` committed: it counts as `p`'s commit (`Player.committedPass`) once it is durable, at
    /// once for one that waited for the log, else once the store finds the log holds it. `edits`, the staff edits
    /// the save carried, are known stored then too (`staffEditsStored`): until then every save keeps carrying
    /// them, so a commit a crash of the database lost leaves them to the next.
    fn committed(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        pass: i64,
        mut durable: Completion<()>,
        edits: Vec<StaffEditDone>,
    ) {
        match durable.take() {
            Some(Ok(())) => durable_now(world, p, pass, &edits),
            Some(Err(_)) => {}
            None => self.made_durable.push((p, pass, durable, edits)),
        }
    }

    /// Every commit found durable since the last pass counts as its player's: at a pass's start and end.
    fn commits_durable(&mut self, world: &mut GameWorld) {
        let waiting = std::mem::take(&mut self.made_durable);
        for (p, pass, mut durable, edits) in waiting {
            match durable.take() {
                Some(Ok(())) => durable_now(world, p, pass, &edits),
                Some(Err(_)) => {}
                None => self.made_durable.push((p, pass, durable, edits)),
            }
        }
    }

    /// `PlayerSaveRequest.processInternal` once the store has the row (PlayerSaveRequest.java:40-58): the account
    /// index told and the save done; a logout save's player, out of the world since its row was taken, has its
    /// account free here. A save that failed is asked again, a logout's with the row it left with.
    fn saved(&mut self, cx: &mut Cx<'_>, sv: Save, e: Option<StoreError>) -> Result<(), Fault> {
        let p = sv.player;
        if sv.logout {
            self.fence.set_asked(p, false);
        }
        match e {
            Some(StoreError::SessionLost(lost)) => {
                // Another world holds the session (design §8): the player goes without another write. Saving stays
                // set, so nothing more is queued for it. A deliberate deviation (design §2, D-session-lost).
                cx.world.log_line(&format!("let {} go unsaved: {lost}", cx.world.player(p).username));
                if !sv.logout {
                    // GameServer.sessionLost's logout of a player still in the world (GameServer.java:2161-2174),
                    // which the server makes once this work returns.
                    self.lost.push(p);
                    return Ok(());
                }
                if cx.world.player(p).membership.in_world() {
                    self.depart(cx, p)?;
                }
                self.departed(cx.world, p);
                session_lost_closed(cx.world, p);
                return Ok(());
            }
            Some(e) if e.out_of_reach() => {
                // The database is out of reach (docs/backbone.md, Outages): the save is asked again once the retry
                // pause has passed, writing the player as that pass takes it, a logout's final row as it left with
                // its release. Saving stays set meanwhile, so no other save is queued for the player.
                // A deliberate deviation (design §2, D-postgres-wait).
                self.unreached(cx.world, sv, &e);
                return Ok(());
            }
            Some(e) => {
                // Asked again after a pause for as long as it fails,
                // a deliberate deviation (design §2, D-failed-save-retried). Saving stays set meanwhile, so no other
                // save is queued for the player.
                if !self.failing.contains(&p) {
                    self.failing.push(p);
                }
                cx.world.metrics.saves_failing(self.failing.len() as i32);
                cx.world.log_line(&format!(
                    "ALERT could not save {}, asking again in {} s; it stays at its last save meanwhile, and what it \
                     gave away since may be duplicated if this world dies: {e}",
                    cx.world.player(p).username,
                    RETRY_FAILED_MS / 1000
                ));
                self.failed.push(sv);
                self.retry_failed_at = cx.world.game_time() + RETRY_FAILED_MS;
                return Ok(());
            }
            None => {}
        }
        self.reached(cx.world);
        if self.failing.contains(&p) {
            self.failing.retain(|f| *f != p);
            cx.world.log_line(&format!("saved {} after its save had failed", cx.world.player(p).username));
            cx.world.metrics.saves_failing(self.failing.len() as i32);
        }
        if !sv.linked {
            // What upstream does after its save: a link's save is none of its, so they wait for the player's own.
            let (username, former) = {
                let player = cx.world.player(p);
                (player.username.clone(), player.former_name.clone())
            };
            self.account_written(&username, &former);
            let group_id = cx.world.player(p).group_id;
            cx.world.social.backbone.put(crate::persist::character_store::Account {
                username,
                former_name: former,
                group_id,
            });
            indexed(cx.world, p, &self.realm);
            if let Some(rename) = cx.world.player(p).username_change_pending.clone() {
                rename(cx.world)?;
            }
        }
        cx.world.player_mut(p).saving = false;
        if sv.logout {
            // The player leaves the world at its logout's pass, here when the answer comes within it, after the
            // save's work as upstream's (PlayerSaveRequest.java:43-46, :60-73); its account is free here now.
            if cx.world.player(p).membership.in_world() {
                self.depart(cx, p)?;
            }
            self.departed(cx.world, p);
        } else if cx.world.player(p).save_again && !cx.world.player(p).mob.removed {
            // A save asked for while this one was being written, which held the player as it was before the asking.
            let player = cx.world.player_mut(p);
            player.save_again = false;
            player.saving = true;
            self.queue_save(cx.world, p, false);
        }
        Ok(())
    }

    /// A save the store did not write, asked again as the kind of save it was: a departing player's final with the
    /// row it left with (the fence's); none for a player that has left otherwise, whose final carries all it was.
    fn again(&mut self, world: &mut GameWorld, sv: Save) {
        let player = world.player(sv.player);
        if player.mob.removed && !(sv.logout && player.departing) {
            return;
        }
        if !sv.linked {
            self.queue_save(world, sv.player, sv.logout);
            return;
        }
        if world.saves.iter().any(|s| s.player == sv.player && !s.logout) {
            return;
        }
        self.settle(sv.player);
    }

    fn retry_failed(&mut self, world: &mut GameWorld) {
        if self.failed.is_empty() || world.game_time() < self.retry_failed_at {
            return;
        }
        for sv in std::mem::take(&mut self.failed) {
            self.again(world, sv);
        }
    }

    fn unreached(&mut self, world: &GameWorld, sv: Save, e: &StoreError) {
        let now = world.game_time();
        match self.unreached.since {
            None => {
                self.unreached.since = Some(now);
                self.unreached.remind_at = now + REMIND_UNREACHED_MS;
                world.log_line(&format!(
                    "the database is out of reach: saves wait for it and are written again once it answers ({e})"
                ));
            }
            Some(since) if now >= self.unreached.remind_at => {
                self.unreached.remind_at = now + REMIND_UNREACHED_MS;
                world.log_line(&format!(
                    "the database is still out of reach after {} s: {} saves wait for it",
                    (now - since) / 1000,
                    self.unreached.saves.len() + 1
                ));
            }
            Some(_) => {}
        }
        self.unreached.saves.push(sv);
        self.unreached.retry_at = now + RETRY_UNREACHED_MS;
        world.metrics.saves_waiting(self.unreached.saves.len() as i32);
    }

    /// The saves that waited, asked again once their pause has passed; one already queued for the player is that
    /// save.
    fn retry_unreached(&mut self, world: &mut GameWorld) {
        if self.unreached.saves.is_empty() || world.game_time() < self.unreached.retry_at {
            return;
        }
        for sv in std::mem::take(&mut self.unreached.saves) {
            self.again(world, sv);
        }
        world.metrics.saves_waiting(0);
    }

    /// A save went through: an outage the saves waited out is logged as over.
    fn reached(&mut self, world: &GameWorld) {
        if let Some(since) = self.unreached.since
            && self.unreached.saves.is_empty()
        {
            world.log_line(&format!(
                "the database answers again: the saves that waited for it for {} s are written",
                (world.game_time() - since) / 1000
            ));
            self.unreached.since = None;
        }
    }

    /// The player as the store keeps it, `PlayerService.savePlayer` (PlayerService.java). The row is built here, on
    /// the game thread, a deliberate deviation (design §2, U20).
    ///
    /// Without `upstreams`, for a link's save or an auction house operation's row, the OpenPK points and the spell
    /// timer go into the row, and the player's cache and its quest points are left as they are.
    pub fn to_row(&self, world: &mut GameWorld, id: PlayerId, upstreams: bool) -> Result<CharacterRow, Fault> {
        if upstreams {
            return self.row_of(world, id);
        }
        let player = world.player(id);
        let (cache, quest_points) = (player.cache.clone(), player.quest_points);
        let row = self.row_of(world, id);
        let player = world.player_mut(id);
        player.cache = cache;
        player.quest_points = quest_points;
        row
    }

    /// `Logins.operationRow`: the row an auction house operation writes (docs/auction-house.md §2), `p`'s character
    /// with these containers, made as a link's save makes one, and the hand-overs it carries, taken from it.
    pub fn operation_row(
        &self,
        world: &mut GameWorld,
        p: PlayerId,
        inventory: &[crate::market::auction_rows::Slot],
        bank: &[crate::market::auction_rows::Slot],
    ) -> Result<ToSave, Fault> {
        let mut row = self.to_row(world, p, false)?;
        let slots = |items: &[crate::market::auction_rows::Slot], wielded: bool| -> Vec<Slot> {
            items
                .iter()
                .enumerate()
                .map(|(i, it)| Slot {
                    slot: i as i32,
                    id: it.id,
                    amount: it.amount,
                    noted: it.noted,
                    wielded: wielded && it.wielded,
                })
                .collect()
        };
        row.inventory = slots(inventory, true);
        row.bank = slots(bank, false);
        let handovers = std::mem::take(&mut world.player_mut(p).handovers);
        let staff_edits = world.player(p).staff_edits.clone();
        Ok(ToSave {
            row: Arc::new(row),
            release: false,
            periodic: false,
            group: 0,
            handovers,
            joint: 0,
            staff_edits,
            hosted: None,
        })
    }

    fn row_of(&self, world: &mut GameWorld, id: PlayerId) -> Result<CharacterRow, Fault> {
        let config = world.config.clone();
        // querySavePlayerData stores the points the completed quests give, and sets them on the player
        // (GameDatabase.java:817, Player.java:1401-1410), whatever the quests' rewards added.
        let quest_points = calculate_quest_points(world, id);
        let custom_privacy = world.player(id).profile.custom_privacy_options;
        let p = world.player_mut(id);
        // PlayerService.savePlayerCache (PlayerService.java:431-434): the OpenPK points, then the spell timer, into
        // the cache with every save.
        if config.custom.want_openpk_points {
            p.cache.put("openpk_points", CacheValue::Long(p.open_pk_points));
        }
        p.cache.put("last_spell_cast", CacheValue::Long(p.last_spell_cast));
        let p = &*p;
        let slot = |i: usize, it: &crate::model::player::item::ItemRef, wielded: bool| Slot {
            slot: i as i32,
            id: it.id(),
            amount: it.amount(),
            noted: it.noted(),
            wielded,
        };
        let inventory = p.inventory.iter().enumerate().map(|(i, it)| slot(i, it, it.wielded())).collect();
        let equipment =
            p.equipment.iter().enumerate().filter_map(|(i, it)| it.as_ref().map(|it| slot(i, it, true))).collect();
        let bank = p.bank.iter().enumerate().map(|(i, it)| slot(i, it, false)).collect();
        // registerPlayer wrote this session's login stamp as the player joined (World.java:678); a save writes it as
        // it stands.
        let last_login = if p.login_ip.is_some() { p.login_stamp } else { p.last_login };
        let settings = Settings {
            block_chat: p.privacy_setting(0, custom_privacy),
            block_private: p.privacy_setting(1, custom_privacy),
            block_trade: p.privacy_setting(2, custom_privacy),
            block_duel: p.privacy_setting(3, custom_privacy),
            camera_auto: p.game_settings[0],
            one_mouse: p.game_settings[1],
            sound_off: p.game_settings[2],
        };
        let iron_man = config.custom.spawn_iron_man_npcs.then_some(IronMan {
            mode: p.iron_man,
            restriction: p.iron_man_restriction,
            hc_death: p.iron_man_hc_death,
        });
        // savePlayerBankPresets writes every preset with each save on a world that has them, and nothing on another
        // (GameDatabase.java:895-948, PlayerService.java:89).
        let presets = config.custom.want_bank_presets.then(|| {
            (0..BANK_PRESETS)
                .map(|k| Preset {
                    inventory: preset_slots(&p.preset_inventory[k]),
                    equipment: preset_slots(&p.preset_equipment[k]),
                })
                .collect()
        });
        Ok(CharacterRow {
            id: p.database_id(),
            username: p.username.clone(),
            password: p.password.clone().ok_or_else(Fault::null_pointer)?,
            group_id: p.group_id,
            x: p.mob.x,
            y: p.mob.y,
            created_at: p.created_at,
            last_login,
            last_ip: p.recorded_ip().to_string(),
            fatigue: p.fatigue,
            combat_style: p.combat_style,
            quest_points,
            level: p.level.clone(),
            max_level: p.max_level.clone(),
            xp: p.xp.iter().map(|&v| xp::stored(v)).collect(),
            inventory,
            equipment,
            bank,
            cache: p.cache.iter().map(|(k, v)| (JavaKey(k.to_string()), v.clone())).collect(),
            // The quest stages as `querySavePlayerQuests` writes them, in the stage map's key order
            // (GameDatabase.java:998-1011); they load back in that order, which rebuilds the same map.
            quests: p.quest_iteration_order().into_iter().map(|id| (id, p.quests()[&id])).collect(),
            // The kill counts in the order upstream's `killCache` first had them put (Player.java:111, :3661-3662),
            // which the store keeps.
            kills: p.kills_put().iter().map(|id| (*id, p.kills()[id])).collect(),
            appearance: Appearance {
                hair_colour: p.hair_colour,
                top_colour: p.top_colour,
                trouser_colour: p.trouser_colour,
                skin_colour: p.skin_colour,
                head_sprite: p.head_sprite,
                body_sprite: p.body_sprite,
                male: p.male,
            },
            counts: Counts { pk_kills: p.pk_kills, pk_deaths: p.pk_deaths, npc_kills: p.npc_kills },
            settings,
            iron_man,
            friends: stored_friends(p),
            ignores: stored_ignores(p)?,
            presets,
            exp_caps: Some(p.exp_caps.clone()),
            account_version: p.account_version,
            account_banned: 0,
            user_flags: UserFlags::NONE,
            recovery_change_set: 0,
        })
    }

    /// `World.registerPlayer`'s `PlayerOnlineFlagQuery` (World.java:678): the login's wall seconds and the client's IP
    /// written as the player joins, ahead of any save queued after it. The store's thread takes it and the answer comes
    /// back as the store's others do (Logins.java:3750-3760): the game thread does not wait for it.
    pub fn stamp_login(&mut self, cx: &mut Cx<'_>, p: PlayerId) -> Result<(), Fault> {
        cx.world.hold_player(p);
        let player = cx.world.player(p);
        let asked = self.store.stamp_login(player.database_id(), player.login_stamp, player.recorded_ip());
        self.then(cx, asked, move |logins, cx, answer| {
            let done = match answer {
                Ok(()) => Ok(()),
                Err(StoreError::SessionLost(lost)) => {
                    logins.let_go(cx.world, p, &lost);
                    Ok(())
                }
                Err(e) => {
                    let line = format!("could not stamp {}'s login: {e}", cx.world.player(p).username);
                    cx.world.log_line(&line);
                    Ok(())
                }
            };
            cx.world.release_player(p);
            done
        })
    }

    /// `Logins.saveCache` (Logins.java:3630-3640): the player's cache, as it stands, written alone.
    fn save_caches(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        for p in std::mem::take(&mut cx.world.caches_asked) {
            cx.world.hold_player(p);
            let player = cx.world.player(p);
            let cache = player.cache.iter().map(|(k, v)| (JavaKey(k.to_string()), v.clone())).collect();
            let asked = self.store.save_cache(player.database_id(), cache);
            self.then(cx, asked, move |logins, cx, answer| {
                let done = match answer {
                    Ok(()) => Ok(()),
                    Err(StoreError::SessionLost(lost)) => {
                        logins.let_go(cx.world, p, &lost);
                        Ok(())
                    }
                    Err(e) => {
                        let line = format!("could not save {}'s cache: {e}", cx.world.player(p).username);
                        cx.world.log_line(&line);
                        Ok(())
                    }
                };
                cx.world.release_player(p);
                done
            })?;
        }
        Ok(())
    }

    /// `Logins.saveMaxSkill`: `savePlayerMaxSkill`'s write of one maximum level, which the store's thread takes ahead
    /// of any save queued after it.
    fn save_max_skills(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        for (p, skill, level) in std::mem::take(&mut cx.world.max_skills_asked) {
            cx.world.hold_player(p);
            let asked = self.store.save_max_skill(cx.world.player(p).database_id(), skill, level);
            self.then(cx, asked, move |logins, cx, answer| {
                let done = match answer {
                    Ok(()) => Ok(()),
                    Err(StoreError::SessionLost(lost)) => {
                        logins.let_go(cx.world, p, &lost);
                        Ok(())
                    }
                    Err(e) => {
                        let line = format!("could not save {}'s maximum {skill}: {e}", cx.world.player(p).username);
                        cx.world.log_line(&line);
                        Ok(())
                    }
                };
                cx.world.release_player(p);
                done
            })?;
        }
        Ok(())
    }

    /// `Logins.saveSocials`: the friends, ignores and four stored privacy settings `GameWorld.saveSocials` took,
    /// each written as it stood then, ahead of any save asked after it; nothing else of the player. They are the
    /// name's in every realm: a session of the name that logs in elsewhere reads them as this one has them. A
    /// deliberate deviation (design §2, D-socials-every-realm).
    pub fn save_socials(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        for s in std::mem::take(&mut cx.world.social.socials_to_save) {
            let p = s.player;
            cx.world.hold_player(p);
            let asked = self.store.save_socials(s.id, s.friends, s.ignores, s.privacy);
            self.then(cx, asked, move |logins, cx, answer| {
                let done = match answer {
                    Ok(()) => Ok(()),
                    Err(StoreError::SessionLost(lost)) => {
                        logins.let_go(cx.world, p, &lost);
                        Ok(())
                    }
                    Err(e) => {
                        let line = format!("could not save {}'s friends and ignores: {e}", cx.world.player(p).username);
                        cx.world.log_line(&line);
                        Ok(())
                    }
                };
                cx.world.release_player(p);
                done
            })?;
        }
        Ok(())
    }

    /// `PlayerSaveRequest` run now for each of `players`: what the final save of everyone online does. They are
    /// asked for at once and waited for in order; each failure is told to `failed`. Each joint goes as one group, a
    /// transaction of its own, as the pass writes it (docs/item-integrity.md §14.4): one member's save never
    /// commits without the rest. A player whose row cannot be built is held unwritable, and it and every player
    /// whose saves go with its are left unwritten, so nothing passed between them is written on one side alone. A
    /// player whose auction house operation is not settled is not saved (docs/auction-house.md §5).
    pub fn save_now_each(
        &mut self,
        world: &mut GameWorld,
        players: &[PlayerId],
        failed: &mut dyn FnMut(&mut GameWorld, PlayerId, Fault),
    ) {
        let mut built: BTreeMap<PlayerId, RowRef> = BTreeMap::new();
        for &p in players {
            if world.player(p).auction.is_some() || self.unwritable.contains(&p) {
                continue;
            }
            let step = format!("save:stop {}", world.player(p).username);
            let row = (self.lifecycle_fault)(&step).and_then(|()| {
                if world.player(p).departing { self.final_row(world, p) } else { self.last_row(world, p).map(Arc::new) }
            });
            match row {
                Ok(row) => {
                    built.insert(p, row);
                }
                Err(e) => {
                    world.log_line(&format!("ALERT the save row of {} cannot be built: {e}", world.player(p).username));
                    self.unwritable.push(p);
                }
            }
        }
        // The players with an auction house operation not settled, and every player whose saves go with one of
        // theirs: none is saved, as the operation's transaction writes them all, so the database keeps them as they
        // stood before it or after it, a deliberate deviation (design §2, D-auction-operations).
        let seeds: Vec<PlayerId> = players.iter().copied().filter(|p| world.player(*p).auction.is_some()).collect();
        let unsettled = self.joined(world, players, &seeds, false);
        let unwritten = self.joined(world, players, &self.unwritable, true);
        let mut groups: BTreeMap<JointId, i32> = BTreeMap::new();
        let mut clusters: BTreeMap<JointId, Arc<Mutex<Cluster>>> = BTreeMap::new();
        let mut of: Vec<Option<Arc<Mutex<Cluster>>>> = Vec::with_capacity(players.len());
        let mut rows = Vec::with_capacity(players.len());
        let mut asked = Vec::with_capacity(players.len());
        for &p in players {
            if unwritten.contains(&p) {
                let name = &world.player(p).username;
                let e = Fault::new(
                    Kind::Runtime,
                    UNWRITABLE,
                    Some(format!("{name} is not written: its row, or that of one its saves go with, cannot be built")),
                );
                failed(world, p, e);
                continue;
            }
            if unsettled.contains(&p) {
                let name = &world.player(p).username;
                let e = Fault::new(
                    Kind::Runtime,
                    UNSETTLED,
                    Some(format!(
                        "{name} is not saved: an auction house operation of theirs, or of a player their saves go \
                         with, is not settled, so the database keeps them as they stood before it or after it"
                    )),
                );
                failed(world, p, e);
                continue;
            }
            let player = world.player_mut(p);
            let j = player.joint;
            let group = match j {
                None => 0,
                Some(j) => match groups.get(&j) {
                    Some(group) => *group,
                    None => {
                        self.group_count += 1;
                        groups.insert(j, self.group_count);
                        self.group_count
                    }
                },
            };
            let handovers = std::mem::take(&mut player.handovers);
            let staff_edits = player.staff_edits.clone();
            let row = built.get(&p).expect("built above, or unwritten").clone();
            history_closed(world, p, Some(&row));
            rows.push(ToSave {
                row,
                release: false,
                periodic: false,
                group,
                handovers,
                joint: i64::from(group),
                staff_edits,
                hosted: None,
            });
            asked.push(p);
            let c = j.map(|j| clusters.entry(j).or_insert_with(|| Cluster::new(world, j)).clone());
            let pass = world.save_pass;
            taken(world, p, pass, "save", c.as_ref(), &rows[rows.len() - 1].handovers);
            of.push(c);
        }
        world.audit.flush();
        let carried: Vec<Vec<Handover>> = rows.iter().map(|r| r.handovers.clone()).collect();
        let done = match self.store.save_all(rows) {
            Ok(done) => done.saves.into_iter().map(Completion::join).collect::<Vec<_>>(),
            Err(e) => asked.iter().map(|_| Err(e.clone())).collect(),
        };
        for (((p, answer), rides), c) in asked.into_iter().zip(done).zip(carried).zip(of) {
            let pass = world.save_pass;
            answered(world, p, pass, c.as_deref(), rides, answer.as_ref().err());
            if let Err(e) = answer {
                failed(world, p, Fault::from(e));
            }
        }
        world.audit.flush();
    }

    /// `saveAtStop`: the stop's saves of everyone online: a save the store refuses is asked again a few times, since
    /// a stop that saves some and not others leaves what passed between them half saved, as a crash does. Whoever
    /// is still unsaved is named in one line for the operator.
    /// A deliberate deviation (design §2, D-stop-saves-retried).
    pub fn save_at_stop(&mut self, world: &mut GameWorld, players: &[PlayerId]) {
        let mut left: Vec<PlayerId> = players.to_vec();
        let mut unsettled: Vec<PlayerId> = Vec::new();
        let mut attempt = 1;
        while !left.is_empty() {
            let mut unsaved: Vec<PlayerId> = Vec::new();
            self.save_now_each(world, &left, &mut |world, p, e| {
                if world.player(p).departing && e.exception == "fastrsc.server.persist.SessionLost" {
                    // Its final save committed and released its session, the answer not yet run: written already.
                    return;
                }
                // The store's failure is its completion's (`CompletionException`), as the line names it.
                let line = if e.exception == UNSETTLED || e.exception == UNWRITABLE {
                    // Asking again changes nothing: the stop's auction house pass has settled what it could.
                    unsettled.push(p);
                    e.to_string()
                } else {
                    unsaved.push(p);
                    format!("java.util.concurrent.CompletionException: {e}")
                };
                world.log_line(&format!("could not save {} at shutdown: {line}", world.player(p).username));
            });
            left = unsaved;
            if left.is_empty() || attempt == STOP_TRIES {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(STOP_PAUSE_MS));
            attempt += 1;
        }
        left.extend(unsettled);
        if !left.is_empty() {
            let names: Vec<&str> = left.iter().map(|p| world.player(*p).username.as_str()).collect();
            world.log_line(&format!(
                "ALERT stopped with {} of {} characters unsaved, each at its last save; what passed between them and \
                 the saved since then is half saved: {}",
                left.len(),
                players.len(),
                names.join(", ")
            ));
        }
    }

    /// [`Logins::save_now_each`], the first failure returned.
    pub fn save_now(&mut self, world: &mut GameWorld, players: &[PlayerId]) -> Result<(), Fault> {
        let mut first = None;
        self.save_now_each(world, players, &mut |_, _, e| {
            first.get_or_insert(e);
        });
        first.map_or(Ok(()), Err)
    }

    /// `seeds` among `players`, and every player whose saves go with one of theirs; with `asked`, also through the
    /// joints whose saves the store has and has not yet answered, which may yet be refused.
    fn joined(&self, world: &GameWorld, players: &[PlayerId], seeds: &[PlayerId], asked: bool) -> BTreeSet<PlayerId> {
        let mut out: BTreeSet<PlayerId> = BTreeSet::new();
        let mut next: Vec<PlayerId> = Vec::new();
        for p in players {
            if seeds.contains(p) && out.insert(*p) {
                next.push(*p);
            }
        }
        while let Some(p) = next.pop() {
            let through = if asked { self.joint_asked.get(&p).copied() } else { None };
            for j in [world.player(p).joint, through].into_iter().flatten() {
                for m in world.joints.members(j) {
                    if out.insert(m) {
                        next.push(m);
                    }
                }
            }
        }
        out
    }

    /// `Logins.orphanedFinals` (Logins.java:988-1008): where the fence's tables disagree, and each departing player
    /// whose final save the store does not have now and no save list holds, for the membership check.
    pub fn orphaned_finals(&self, world: &GameWorld) -> Vec<String> {
        let mut out = self.fence.disagreements(world);
        for e in self.fence.entries() {
            if e.hold != super::fence::Hold::Departing || e.asked {
                continue;
            }
            let p = e.player;
            let queued = [&world.saves, &self.failed, &self.settling, &self.unreached.saves]
                .into_iter()
                .any(|l| l.iter().any(|sv| sv.player == p && sv.logout));
            if !queued {
                out.push(format!("{} departing, its final save nowhere", world.player(p).username));
            }
        }
        out
    }

    /// `Logins.holdsAsRow` (Logins.java:921-941): whether `p`'s inventory, equipment and bank are as `row` holds them,
    /// for the membership check.
    pub fn holds_as_row(world: &GameWorld, p: PlayerId, row: &CharacterRow) -> bool {
        fn same<'a>(items: impl Iterator<Item = &'a crate::model::player::item::ItemRef>, slots: &[Slot]) -> bool {
            let mut k = 0;
            for it in items {
                let Some(sl) = slots.get(k) else { return false };
                k += 1;
                if sl.id != it.id() || sl.amount != it.amount() || sl.noted != it.noted() {
                    return false;
                }
            }
            k == slots.len()
        }
        let player = world.player(p);
        same(player.inventory.iter(), &row.inventory)
            && same(player.equipment.iter().flatten(), &row.equipment)
            && same(player.bank.iter(), &row.bank)
    }

    /// `Logins.goesWith`: `p` and every player whose saves go with its, its joint's whether asked or not.
    pub fn goes_with(&self, world: &GameWorld, p: PlayerId) -> Vec<PlayerId> {
        let mut out = BTreeSet::from([p]);
        for j in [world.player(p).joint, self.joint_asked.get(&p).copied()].into_iter().flatten() {
            out.extend(world.joints.members(j));
        }
        out.into_iter().collect()
    }

    /// Every stored character, loaded as an offline player, in username order.
    pub fn offline_players(&self, world: &GameWorld) -> Result<Vec<Player>, Fault> {
        let mut out = Vec::new();
        for name in self.store.usernames().join().map_err(Fault::from)? {
            let row = self.store.load(&name).join().map_err(Fault::from)?;
            let row = row.ok_or_else(|| {
                Fault::new(
                    crate::fault::Kind::Runtime,
                    "java.util.NoSuchElementException",
                    Some("No value present".to_string()),
                )
            })?;
            out.push(self.from_row(world, &row, false)?);
        }
        Ok(out)
    }
}

/// The store's answer to a save: one not written, for any reason but a session lost, keeps the hand-over rows it
/// carried for the next, ahead of what the player took since. When one member of a cluster cannot be saved, for a
/// reason that is not an outage, each hand-over between it and the others is written again, flagged,
/// a deliberate deviation (design §2, D-audit-log).
fn answered(
    world: &mut GameWorld,
    p: PlayerId,
    pass: i64,
    c: Option<&Mutex<Cluster>>,
    rides: Vec<Handover>,
    e: Option<&StoreError>,
) {
    let lost = matches!(e, Some(StoreError::SessionLost(_)));
    let outage = e.is_some_and(StoreError::out_of_reach);
    if e.is_some() && !lost && !rides.is_empty() {
        world.player_mut(p).handovers.splice(0..0, rides);
    }
    if !world.audit.on() {
        return;
    }
    let mut c = c.map(|c| c.lock().unwrap_or_else(|e| e.into_inner()));
    let player = world.players.get(p.0);
    let id = player.database_id();
    let outcome = match e {
        None => "committed",
        Some(_) if lost => "session-lost",
        Some(_) if outage => "unreachable",
        Some(_) => "refused",
    };
    let why = e.map_or(String::new(), |e| e.to_string());
    let number = c.as_ref().map_or(0, |c| c.number);
    world.audit.text(b'A', pass, format!("{id}\t{}\t{outcome}\t{number}\t{why}", player.username));
    let Some(c) = c.as_mut() else { return };
    if e.is_some() && !outage {
        c.refused.push(id);
        for h in &c.handovers {
            if h.giver == id || h.taker == id {
                world.audit.flagged(world.players.get(p.0), h, c.number);
            }
        }
    } else if e.is_none() {
        c.committed.push(id);
    }
    c.waiting -= 1;
    if c.waiting == 0 && !c.refused.is_empty() && !c.committed.is_empty() {
        let line = format!("{}\tsplit\t{}\t{}", c.number, ids(&c.committed), ids(&c.refused));
        world.audit.text(b'C', pass, line);
    }
}

/// Character ids as the audit log lists them, comma-separated.
fn ids(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// A joint as a pass took it, for the audit log (Logins.java:1086-1118): its number, its members' character ids,
/// what passed between them, and how the store answered each of its saves.
struct Cluster {
    number: i64,
    members: String,
    ids: BTreeSet<i64>,
    handovers: Vec<Handover>,
    waiting: i32,
    committed: Vec<i64>,
    refused: Vec<i64>,
}

impl Cluster {
    /// The cluster of the joint `j`, its number taken now.
    fn new(world: &mut GameWorld, j: JointId) -> Arc<Mutex<Cluster>> {
        let number = world.audit_number();
        let ids: Vec<i64> = world.joints.members(j).into_iter().map(|m| world.player(m).database_id()).collect();
        Arc::new(Mutex::new(Cluster {
            number,
            members: self::ids(&ids),
            ids: ids.into_iter().collect(),
            handovers: Vec::new(),
            waiting: 0,
            committed: Vec::new(),
            refused: Vec::new(),
        }))
    }

    /// One of its saves, carrying `rides`: those given by one of its members are the cluster's.
    fn take(&mut self, rides: &[Handover]) {
        self.waiting += 1;
        self.handovers.extend(rides.iter().filter(|h| self.ids.contains(&h.giver)).cloned());
    }
}

/// `p`'s save taken by the pass `pass`, of `kind`, carrying `rides`, in the cluster `c` if any: its `T` line, with
/// the sum of what `p` holds where the audit log holds every change (Logins.java:580-585, :1120-1123).
fn taken(
    world: &mut GameWorld,
    p: PlayerId,
    pass: i64,
    kind: &str,
    c: Option<&Arc<Mutex<Cluster>>>,
    rides: &[Handover],
) {
    let c = c.map(|c| c.lock().unwrap_or_else(|e| e.into_inner()));
    let mut c = c;
    if let Some(c) = c.as_mut() {
        c.take(rides);
    }
    if !world.audit.on() {
        return;
    }
    let player = world.player(p);
    let cluster = c.as_ref().map_or("0\t".to_string(), |c| format!("{}\t{}", c.number, c.members));
    let held =
        if world.audit.movements() { format!("{:x}", crate::audit::audit_log::sum(player)) } else { String::new() };
    let line = format!("{}\t{}\t{kind}\t{cluster}\t{held}", player.database_id(), player.username);
    world.audit.text(b'T', pass, line);
}

/// A joint whose transaction failed: its members still here are together again for the saves asked again.
fn rejoin(world: &mut GameWorld, j: JointId) {
    if world.joints.get(j).rejoined {
        return;
    }
    world.joints.get_mut(j).rejoined = true;
    let mut first = None;
    for m in world.joints.members(j) {
        let member = world.player(m);
        if member.mob.removed && !member.departing {
            continue;
        }
        match first {
            None => first = Some(m),
            Some(first) => world.together(first, m),
        }
    }
}

/// `Player.calculateQuestPoints` (Player.java:1401-1410): the points of the world's quests the player has completed,
/// set as its quest points as they are returned.
pub fn calculate_quest_points(world: &mut GameWorld, id: PlayerId) -> i32 {
    let qps = {
        let quests = world.player(id).quests();
        quest_points(world, &|q| quests.get(&q).copied())
    };
    world.player_mut(id).quest_points = qps;
    qps
}

/// `GameWorld.questPoints`: the points of the world's quests that `stage`, by quest id, has completed, a stage below
/// 0; none is 0.
pub fn quest_points(world: &GameWorld, stage: &dyn Fn(i32) -> Option<i32>) -> i32 {
    let mut qps = 0i32;
    for q in world.image.quests.quests() {
        if stage(q.id).unwrap_or(0) < 0 {
            qps = qps.wrapping_add(q.quest_points);
        }
    }
    qps
}

/// One preset container's items as the store keeps them: each filled slot at its index.
fn preset_slots(items: &[Option<crate::model::player::item::ItemRef>]) -> Vec<Slot> {
    items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| {
            it.as_ref().map(|it| Slot {
                slot: i as i32,
                id: it.id(),
                amount: it.amount(),
                noted: it.noted(),
                wielded: false,
            })
        })
        .collect()
}

/// The friends a save stores: querySavePlayerFriends skips a hash with no name, the global friend's
/// (MySqlGameDatabase.java:1772-1774).
pub(crate) fn stored_friends(p: &Player) -> Vec<Friend> {
    p.friends
        .iter()
        .filter(|(hash, _)| **hash >= 0)
        .map(|(hash, name)| Friend {
            hash: *hash,
            name: name.clone(),
            former_name: p.friend_former_names.get(hash).cloned(),
        })
        .collect()
}

pub(crate) fn stored_ignores(p: &Player) -> Result<Vec<Ignore>, Fault> {
    p.ignores
        .iter()
        .map(|hash| {
            // The former hash unboxed, as the record's `long` takes it.
            let former_hash = *p.ignore_former_hashes.get(hash).ok_or_else(Fault::null_pointer)?;
            Ok(Ignore { hash: *hash, former_hash })
        })
        .collect()
}

/// The world's departure (`GameServer.depart`): the player out of every structure of the world, at its logout's pass
/// once its final row is taken, whatever then becomes of the save.
pub fn departure(cx: &mut Cx<'_>, id: PlayerId) -> Result<(), Fault> {
    let listed = cx.world.roster.has(&cx.world.players, id);
    let online = cx.world.roster.players().len();
    let p = cx.world.player_mut(id);
    let announced = p.announced;
    p.membership.ended();
    p.logged_in = false;
    p.announced = false;
    if listed && !p.mob.removed {
        let family = p.profile.family;
        let line =
            format!("logout name={}{} online={}", p.username, if p.session_lost { " unsaved" } else { "" }, online - 1);
        cx.world.metrics.left(family);
        cx.world.log_line(&line);
    }
    cx.world.stop_player_events(id);
    let hash = cx.world.player(id).username_hash;
    if let Some(b) = &cx.world.bot_transport {
        // Its map controls end with it: a deliberate deviation (design §2, D-map-control).
        b.left(hash);
    }
    if let Some(ip) = cx.world.player(id).login_ip.clone() {
        cx.pre.filter().remove_logged_in_player(&ip, hash);
    }
    let p = cx.world.player_mut(id);
    p.mob.removed = true;
    if !p.departing {
        p.source.gone();
    }
    cx.world.regions.remove_player(&mut cx.world.players, id);
    // The view's holds on the players and items it knew go with it.
    let mut view = std::mem::take(&mut cx.world.player_mut(id).view);
    cx.world.release_view(&mut view);
    super::presence::left(cx.world, id)?;
    cx.world.roster_take(id);
    if announced {
        super::presence::logged_out(cx.world, id)?;
    }
    Ok(())
}

/// `GameServer.indexed` (`Logins.characterSaved`, GameServer.java:1992-2011): the player as its row stands once a
/// save of it commits: the staff index then reads what upstream's players table and its two mute keys would hold
/// (World.java:678, GameDatabase.java:805). A character the index does not hold yet, made with its account after
/// this world's boot and its CharacterMade not applied here yet, is put in, and the other worlds are told of it.
fn indexed(world: &mut GameWorld, p: PlayerId, realm: &str) {
    let player = world.player(p);
    let entry = crate::persist::staff_index::Entry {
        id: player.database_id(),
        username: player.username.clone(),
        group_id: player.group_id,
        banned: 0,
        login_ip: Some(player.recorded_ip().to_string()),
        creation_ip: Some("0.0.0.0".to_string()),
        login_date: if player.login_ip.is_some() { player.login_stamp } else { player.last_login },
        total_level: player.total_level(),
        mute_expires: player.flags.mute_expires,
        global_mute: player.flags.global_mute,
    };
    match world.staff_index.by_id(entry.id) {
        None => {
            let made = crate::social::staff_order::CharacterMade {
                id: entry.id,
                username: entry.username.clone(),
                group_id: entry.group_id,
                login_ip: player.recorded_ip().to_string(),
                creation_ip: "0.0.0.0".to_string(),
                login_date: entry.login_date,
                total_level: entry.total_level,
                realm: realm.to_string(),
            };
            world.staff_index.put(entry);
            world.social.backbone.staff_elsewhere(crate::social::staff_order::StaffOrder::CharacterMade(made));
        }
        Some(had) => {
            if had.username != entry.username {
                world.staff_index.renamed(entry.id, &entry.username);
            }
            let e = world.staff_index.by_id_mut(entry.id).expect("the entry just read");
            e.group_id = entry.group_id;
            e.login_date = entry.login_date;
            e.login_ip = entry.login_ip;
            e.total_level = entry.total_level;
            e.mute_expires = entry.mute_expires;
            e.global_mute = entry.global_mute;
        }
    }
}

/// A commit of `p`'s found durable: its pass counts as the player's, and the staff edits it carried are stored.
fn durable_now(world: &mut GameWorld, p: PlayerId, pass: i64, edits: &[StaffEditDone]) {
    let player = world.player_mut(p);
    player.committed_pass = player.committed_pass.max(pass);
    if !edits.is_empty() {
        player.staff_edits.retain(|d| !edits.contains(d));
    }
}

/// `GameServer.sessionLost` at a logout (GameServer.java:2153-2160): the close went with the save just refused, so the
/// session ended as lost, its figures never stored.
fn session_lost_closed(world: &mut GameWorld, p: PlayerId) {
    let player = world.player(p);
    let Some(session) = player.closed_history else { return };
    let closed = Closed {
        session,
        logout_ms: player.logout_ms,
        end: End::SessionLost,
        detail: Some("the logout's save was refused: another world holds the session".to_string()),
        row: None,
        x: player.mob.x,
        y: player.mob.y,
        max_level: player.max_level.clone(),
    };
    world.login_history.add(Event::Closed(closed));
}

/// `Logins.historyClosed` (Logins.java:3350-3360): the login history's close of `p`'s session, once: at its final
/// save, with the row that save writes, or with none where the player leaves without one. Only once the player has
/// logged out (`logout_ms` stamped), so a save of a player still online closes nothing.
pub fn history_closed(world: &mut GameWorld, p: PlayerId, row: Option<&RowRef>) {
    let player = world.player_mut(p);
    let Some(session) = player.history else { return };
    if player.logout_ms == 0 {
        return;
    }
    player.history = None;
    player.closed_history = Some(session);
    let closed = Closed {
        session,
        logout_ms: player.logout_ms,
        end: player.logout_end().unwrap_or(End::Unknown),
        detail: player.logout_detail.as_deref().map(|d| login_history::cut(d).to_string()),
        row: row.cloned(),
        x: player.mob.x,
        y: player.mob.y,
        max_level: if row.is_none() { player.max_level.clone() } else { Vec::new() },
    };
    world.login_history.add(Event::Closed(closed));
}
