//! The NPC phase of a tick, one NPC at a time in index order (`GameStateUpdater.processNpcs`,
//! GameStateUpdater.java:1303-1319): `Npc.updatePosition` (Npc.java:945-978), the interaction a player holds it in
//! or else its `NpcBehavior` (model/entity/npc/NpcBehavior.java), then one step.
//!
//! What a player takes part in (the aggro scan's body, the chase, the fight, the retreat's telling, the tackle) is
//! the player model's and combat's: each such branch refuses as not built, and none is reached in a world without
//! players.

use super::pathing;
use crate::action::{actions, movement, reach};
use crate::fault::{Fault, Kind};
use crate::model::npc::{Interaction, MAX_PATH};
use crate::model::{CombatState, GameWorld, MobRef, NpcId, PlayerId, mob};
use crate::rng::{StreamId, purpose};
use crate::view;
use fastrsc_world::config::ServerConfig;

/// `NpcBehavior.State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Roam,
    Aggro,
    Combat,
    Retreat,
    Tackle,
    TackleRetreat,
}

/// The plague sheep never roam (NpcBehavior.java:87-93).
const FIRST_PLAGUE_SHEEP: i32 = 430;
const FOURTH_PLAGUE_SHEEP: i32 = 433;
const ROAM_RADIUS: i32 = 8;
/// One roll in `WANDER_ODDS`, on each due tick of an idle NPC or of its idle walk under way, starts a walk (U193).
const WANDER_ODDS: i32 = 8;
const GNOME_BALLER_TEAMNORTH: i32 = 609;
const GNOME_BALLER_TEAMSOUTH: i32 = 610;
/// `ItemId.GNOME_BALL`.
const GNOME_BALL: i32 = 981;
/// `NpcId.UNDEADONE` and `NpcId.ROWDY_GUARD`: the two types that hunt from [`HUNT_RANGE`] (U231).
const UNDEAD_ONE: i32 = 542;
const ROWDY_GUARD: i32 = 716;
const HUNT_RANGE: i32 = 4;

/// The tiles beyond the view range (`VIEW_DISTANCE * 8 - 1`) that a sleeping NPC wakes within: a woken NPC's
/// catch-up walk stays within its box and the 12 tiles past it, never into a player's view unseen.
pub const WAKE_MARGIN: i32 = 16;
/// The most ticks of idle walking a woken NPC catches up on: enough walks that where it stands is spread over its
/// box.
pub const CATCH_UP_TICKS: i64 = 256;

/// `moveToAdjacentTile`'s tiles, in its order: east, west, north and south, then the diagonals (Npc.java:920-933).
const ADJACENT: [[i32; 2]; 8] = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];

/// With `npc_sleep`: by index, the NPC asleep in that slot, else none; and the tick it fell asleep.
struct Sleep {
    asleep: Vec<Option<NpcId>>,
    since: Vec<i64>,
    wake_distance: i32,
}

/// The NPC phase's own state.
pub struct NpcAi {
    /// `ceil(640 / GAME_TICK)`: timers stated in authentic ticks stretch on a faster tick (NpcBehavior.java:44).
    tick_factor: i32,
    sleep: Option<Sleep>,
}

impl NpcAi {
    pub fn new(config: &ServerConfig) -> NpcAi {
        NpcAi { tick_factor: (640.0 / f64::from(config.game.game_tick)).ceil() as i32, sleep: None }
    }

    /// Whether the NPC sleeps this tick: [`process`] skips it, and so does the stat restoration.
    pub fn asleep(&self, index: usize, n: NpcId) -> bool {
        self.sleep.as_ref().is_some_and(|s| s.asleep[index] == Some(n))
    }

    pub fn sleeps(&self) -> bool {
        self.sleep.is_some()
    }
}

/// Whether its name lower-cased is "gnome baller": its definition never changes, so it is worked out once an NPC.
fn gnome_baller(world: &mut GameWorld, id: NpcId) -> Result<bool, Fault> {
    if world.npc(id).gnome_baller == 0 {
        let Some(name) = world.npc_def(id).name.as_deref() else {
            return Err(Fault::new(Kind::Runtime, "java.lang.NullPointerException", None));
        };
        let is = fastrsc_java::string::to_lower_case(name) == "gnome baller";
        world.npc_mut(id).gnome_baller = if is { 2 } else { 1 };
    }
    Ok(world.npc(id).gnome_baller == 2)
}

/// `npc_sleep`: from now on an idle NPC far from every player sleeps, its behaviour and its step skipped, and
/// catches up on its idle walking when it wakes ([`sleep_pass`]).
pub fn sleep_far_from_players(world: &mut GameWorld) -> Result<(), Fault> {
    if world.config.game.want_custom_walk_speed {
        return Err(Fault::illegal_state("npc_sleep needs want_custom_walking_speed off".to_string()));
    }
    let slots = world.npcs.len();
    world.npc_ai.sleep = Some(Sleep {
        asleep: vec![None; slots],
        since: vec![0; slots],
        wake_distance: world.config.client.view_distance * 8 - 1 + WAKE_MARGIN,
    });
    Ok(())
}

fn woken(world: &mut GameWorld, id: NpcId, ticks: i64) -> Result<(), Fault> {
    match catch_up(world, id, ticks as i32) {
        Err(e) if e.is_runtime() => {
            world.log(&format!("Error while waking {}: {e}", world.npc(id)));
            Ok(())
        }
        other => other,
    }
}

/// With `npc_sleep`, before the tick's NPC phases: in index order, an NPC that may sleep ([`may_sleep`]) and is more
/// than the wake distance on either axis from every player at (`xs[k]`, `ys[k]`) falls asleep, and a sleeper that is
/// within it of one, or may sleep no longer, wakes and catches up on the ticks it slept ([`catch_up`]).
pub fn sleep_pass(world: &mut GameWorld, xs: &[i32], ys: &[i32]) -> Result<(), Fault> {
    if world.npc_ai.sleep.is_none() {
        return Ok(());
    }
    let tick = world.tick();
    for i in 0..world.npc_count {
        let Some(n) = world.npcs[i] else {
            world.npc_ai.sleep.as_mut().expect("checked above").asleep[i] = None;
            continue;
        };
        let sleeps = may_sleep(world, n) && far_from(world, n, xs, ys);
        let s = world.npc_ai.sleep.as_mut().expect("checked above");
        if s.asleep[i] == Some(n) {
            if !sleeps {
                s.asleep[i] = None;
                let since = s.since[i];
                woken(world, n, CATCH_UP_TICKS.min(tick - since))?;
            }
        } else if sleeps {
            s.asleep[i] = Some(n);
            s.since[i] = tick;
        } else {
            s.asleep[i] = None;
        }
    }
    Ok(())
}

/// With `npc_sleep`, after the players' phases and before the views are written: each sleeper within the wake
/// distance of a player at (`xs[k]`, `ys[k]`), one that logged in, walked or teleported this tick, wakes and catches
/// up now, so the views written next show none asleep. A join's first view, written in the join, may show a sleeper
/// where it slept: [`catch_up`]'s teleport sends it anew.
pub fn wake_near(world: &mut GameWorld, xs: &[i32], ys: &[i32]) -> Result<(), Fault> {
    if world.npc_ai.sleep.is_none() {
        return Ok(());
    }
    let tick = world.tick();
    for i in 0..world.npc_count {
        let s = world.npc_ai.sleep.as_ref().expect("checked above");
        if let Some(n) = s.asleep[i]
            && world.npcs[i] == Some(n)
            && !far_from(world, n, xs, ys)
        {
            let s = world.npc_ai.sleep.as_mut().expect("checked above");
            s.asleep[i] = None;
            let since = s.since[i];
            woken(world, n, CATCH_UP_TICKS.min(tick - since))?;
        }
    }
    Ok(())
}

fn far_from(world: &GameWorld, id: NpcId, xs: &[i32], ys: &[i32]) -> bool {
    let wake = world.npc_ai.sleep.as_ref().expect("npc_sleep is on").wake_distance;
    let n = world.npc(id);
    !(0..xs.len()).any(|k| (xs[k] - n.mob.x).abs() <= wake && (ys[k] - n.mob.y).abs() <= wake)
}

/// An NPC of the world's spawns, roaming and idle, held by nothing and no player, its stats whole and none
/// restoring: one whose tick would be its idle walk and nothing else.
fn may_sleep(world: &GameWorld, id: NpcId) -> bool {
    let n = world.npc(id);
    n.state == State::Roam
        && pathing::authentic(world, id)
        && !n.mob.in_combat()
        && !n.mob.busy
        && !n.respawning
        && !n.mob.removed
        && !n.unregistering
        && n.interacting_player.is_none()
        && !hunts_on_entry(n.id)
        && world.stat_restore.as_ref().expect("npc_sleep comes with the stat restoration").idle(n)
}

/// A woken NPC's `ticks` of idle walking, as its ticks would have run them with no player near: each the roll and
/// the walk it starts ([`idle_walk`]), then the step, on its own streams, the NPCs still asleep standing where they
/// sleep. One that ends on another tile is shown as a teleport: a viewer may still know it where it slept, from a
/// join's first view, and its last step is not the way there.
fn catch_up(world: &mut GameWorld, id: NpcId, ticks: i32) -> Result<(), Fault> {
    let n = world.npc(id);
    if n.id >= FIRST_PLAGUE_SHEEP && n.id <= FOURTH_PLAGUE_SHEEP {
        return Ok(());
    }
    let (x, y) = (n.mob.x, n.mob.y);
    let mut t = 0;
    while t < ticks {
        let n = world.npc(id);
        if !(n.state == State::Roam && !n.mob.in_combat() && !n.mob.busy && !n.respawning && !n.mob.removed) {
            break;
        }
        idle_walk(world, id)?;
        pathing::step(world, id)?;
        t += 1;
    }
    let n = world.npc_mut(id);
    if n.mob.x != x || n.mob.y != y {
        n.mob.teleporting = true;
    }
    Ok(())
}

/// One NPC's turn of the phase.
fn turn(world: &mut GameWorld, i: usize, id: NpcId, update_position_too: bool) -> Result<(), Fault> {
    if world.npc(id).unregistering {
        return world.unregister_npc(id);
    }
    if world.npc_ai.asleep(i, id) {
        return Ok(());
    }
    if update_position_too {
        update_position(world, id)?;
        pathing::step(world, id)?;
    }
    Ok(())
}

/// The phase: every NPC, behaviour then step. An exception skips the rest of that NPC's turn.
pub fn process(world: &mut GameWorld) -> Result<(), Fault> {
    let update_position_too = !world.config.game.want_custom_walk_speed;
    for i in 0..world.npc_count {
        let Some(id) = world.npcs[i] else { continue };
        match turn(world, i, id, update_position_too) {
            Ok(()) => {}
            Err(e) if e.is_runtime() => {
                let who = world.npc(id).to_string();
                let line = format!("Error while updating {who}: {e}");
                if e.kind == Kind::Unsupported {
                    world.contain(e, &who, "its movement")?;
                }
                // GameStateUpdater.java:1316-1319 logs and goes on with the next NPC.
                world.log(&line);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// `Server.run`'s pass between ticks with `want_custom_walking_speed`, for the NPCs: each in index order its
/// `Npc.updatePosition`, the interaction or the behaviour every pass, the step once `walking_tick` ms have passed
/// (Server.java:782-791, Npc.java:945-977).
pub fn custom_walk(world: &mut GameWorld) -> Result<(), Fault> {
    let walking_tick = world.config.game.walking_tick;
    for i in 0..world.npc_count {
        let Some(id) = world.npcs[i] else { continue };
        update_position(world, id)?;
        let now = world.game_time();
        if world.npc_mut(id).mob.step_due(now, true, walking_tick) {
            pathing::step(world, id)?;
        }
    }
    Ok(())
}

/// `Npc.moveToAdjacentTile` (Npc.java:920-942): a walk to the first neighbouring tile in its box that `canWalk`
/// allows, when there is one.
pub fn move_to_adjacent_tile(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    for d in ADJACENT {
        let n = world.npc(id);
        let x = n.mob.x + d[0];
        let y = n.mob.y + d[1];
        if pathing::in_bounds(x, y, n.loc.min_x, n.loc.min_y, n.loc.max_x, n.loc.max_y) && can_walk(world, id, x, y)? {
            return pathing::walk(world, id, x, y, false);
        }
    }
    Ok(())
}

/// `Npc.canWalk` (Npc.java:980-1026), its own collision test and not `PathValidation`'s: the tile one step along
/// each axis tested with the wall bit facing back, then the tile reached.
fn can_walk(world: &GameWorld, id: NpcId, x: i32, y: i32) -> Result<bool, Fault> {
    let n = world.npc(id);
    let my_x = n.mob.x;
    let my_y = n.mob.y;
    let mut new_x = x;
    let mut new_y = y;
    let mut my_x_blocked = false;
    let mut my_y_blocked = false;
    let mut new_x_blocked = false;
    let mut new_y_blocked = false;
    if my_x > x {
        my_x_blocked = blocking_at(world, my_x - 1, my_y, 8)?;
        new_x = my_x - 1;
    } else if my_x < x {
        my_x_blocked = blocking_at(world, my_x + 1, my_y, 2)?;
        new_x = my_x + 1;
    }
    if my_y > y {
        my_y_blocked = blocking_at(world, my_x, my_y - 1, 4)?;
        new_y = my_y - 1;
    } else if my_y < y {
        my_y_blocked = blocking_at(world, my_x, my_y + 1, 1)?;
        new_y = my_y + 1;
    }
    if (my_x_blocked && my_y_blocked) || (my_x_blocked && my_y == new_y) || (my_y_blocked && my_x == new_x) {
        return Ok(false);
    }
    if new_x > my_x {
        new_x_blocked = blocking_at(world, new_x, new_y, 2)?;
    } else if new_x < my_x {
        new_x_blocked = blocking_at(world, new_x, new_y, 8)?;
    }
    if new_y > my_y {
        new_y_blocked = blocking_at(world, new_x, new_y, 1)?;
    } else if new_y < my_y {
        new_y_blocked = blocking_at(world, new_x, new_y, 4)?;
    }
    // The second test repeats myYBlocked where newYBlocked would be expected (Npc.java:1019).
    if (new_x_blocked && new_y_blocked) || (new_x_blocked && my_y == new_y) || (my_y_blocked && my_x == new_x) {
        return Ok(false);
    }
    Ok(!((my_x_blocked && new_x_blocked) || (my_y_blocked && new_y_blocked)))
}

/// `Npc.checkBlocking` (Npc.java:1028-1042): an NPC or a player on the tile, every one in the view of an NPC next to
/// it; else `Npc.isBlocking` (Npc.java:1044-1058): the wall bit, a diagonal wall, or an unwalkable tile.
fn blocking_at(world: &GameWorld, x: i32, y: i32, bit: i32) -> Result<bool, Fault> {
    if world.regions.npc_at(&world.npc_arena, x, y).is_some() || world.player_at(x, y) {
        return Ok(true);
    }
    let mask = world.traversal_mask(x, y)?;
    Ok((mask & bit) != 0 || (mask & 16) != 0 || (mask & 32) != 0 || (mask & 64) != 0)
}

/// `Npc.updatePosition` before its step (Npc.java:945-978).
fn update_position(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    if hunts_on_entry(world.npc(id).id) {
        note_hunt_range(world, id)?;
    }
    let n = world.npc(id);
    let interaction = n.npc_interaction;
    let Some(player) = n.interacting_player.filter(|p| world.player(*p).interacting_npc == Some(id)) else {
        return tick(world, id);
    };
    let talk = interaction == Some(Interaction::NpcTalkTo);
    let item = interaction == Some(Interaction::NpcUseItem);
    if talk || item {
        world.npc_mut(id).reset_path();
        world.reset_range_npc(id);
    }
    let (px, py) = (world.player(player).mob.x, world.player(player).mob.y);
    if talk && world.npc(id).mob.at(px, py) {
        move_to_adjacent_tile(world, id)?;
    }
    if talk || item || interaction == Some(Interaction::NpcGnomeballOp) {
        let n = world.npc_mut(id);
        if n.finished_path() && !n.mob.in_combat() {
            n.mob.face(px, py);
        }
    }
    Ok(())
}

/// `NpcBehavior.tick` (NpcBehavior.java:66-83).
fn tick(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    match world.npc(id).state {
        State::Roam => handle_roam(world, id),
        State::Aggro => handle_aggro(world, id),
        State::Combat => handle_combat(world, id),
        State::Tackle => handle_tackle(world, id),
        State::Retreat | State::TackleRetreat => {
            // A retreat waiting on a mob ends as a finished one would: the recordings' retreaters held behind an NPC
            // walk again from about the time a finished retreat ends, a deliberate deviation (design §2, U230).
            let tf = world.npc_ai.tick_factor;
            let n = world.npc(id);
            if (n.finished_path() || n.held) && timer_done(world, n.mob.combat_timer, 15 * tf) {
                let n = world.npc_mut(id);
                n.mob.combat_state = CombatState::Waiting;
                set_roaming(world, id);
            }
            Ok(())
        }
    }
}

/// `NpcBehavior.handleRoam` (NpcBehavior.java:85-179).
fn handle_roam(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let tf = world.npc_ai.tick_factor;
    let n = world.npc(id);
    if n.id >= FIRST_PLAGUE_SHEEP && n.id <= FOURTH_PLAGUE_SHEEP {
        return Ok(());
    }
    if n.mob.in_combat() {
        let opponent = n.mob.opponent;
        world.npc_mut(id).state = State::Combat;
        world.set_npc_target(id, opponent);
        return Ok(());
    } else if n.mob.busy || n.respawning {
        return Ok(());
    }
    let now = world.game_time();
    if timer_done(world, n.mob.combat_timer, 5 * tf)
        && ((world.npc_def(id).aggressive && !draynor_manor_skeleton())
            || in_wilderness(n.mob.x, n.mob.y)
            || black_knights_fortress(world, id))
    {
        let radius = aggro_radius(n.id, world.config.game.aggro_range);
        let hunts = hunts_on_entry(n.id);
        for p in players_in_view(world, id) {
            if !world.player(p).mob.within_range_of(&world.npc(id).mob, radius) {
                continue;
            }
            // Jagex's UndeadOnes and Rowdy Guards hunt a player only on the turn it becomes one they may hunt within
            // their range, by coming near or by its fight's end, as the recordings show,
            // a deliberate deviation (design §2, U231).
            if hunts && in_hunt_range_before(world, id, p) {
                continue;
            }
            if !can_aggro(world, id, MobRef::Player(p))? {
                continue;
            }
            // Player.equals is the username hash (Player.java:1032-1038): the session the NPC was left by, before a
            // relogin, is this player too.
            let left_by = match world.npc(id).mob.last_opponent {
                Some(MobRef::Player(last)) => {
                    let last = world.player(last);
                    last.username_hash == world.player(p).username_hash
                        && timer_done(world, last.mob.combat_timer, 15 * tf)
                }
                _ => false,
            };
            if left_by {
                world.set_last_opponent(MobRef::Npc(id), None);
                set_roaming(world, id);
            } else {
                set_chasing(world, id, MobRef::Player(p));
                world.set_npc_hunt_target(id, hunts.then_some(MobRef::Player(p)));
                handle_aggro(world, id)?;
                // Jagex's Rowdy Guard sent its line at the catch, 1 to 2 tiles out, as the recordings show,
                // a deliberate deviation (design §2, U231).
                if world.npc(id).id != ROWDY_GUARD {
                    // new AggroEvent(...): its constructor runs the aggro scripts; it is never added
                    // (AggroEvent.java:13-19).
                    aggro_scripts(world, id, p)?;
                    world.npc_mut(id).executed_aggro_script = true;
                }
            }
            return Ok(());
        }
    }
    // The tackle check (NpcBehavior.java:138-154): its combat timer test is unscaled. Upstream times the last tackle
    // on the wall clock, the reference on the world's (reference NpcBehavior.java:142).
    let n = world.npc(id);
    if now - n.last_tackle_attempt > i64::from(world.game_tick) * 5
        && timer_done(world, n.mob.combat_timer, 5)
        && gnome_baller(world, id)?
        && world.npc(id).id != GNOME_BALLER_TEAMNORTH
        && world.npc(id).id != GNOME_BALLER_TEAMSOUTH
    {
        for p in players_in_view(world, id) {
            let player = world.player(p);
            if !player.mob.within_range_of(&world.npc(id).mob, 1)
                || !carries_unnoted(world, p, GNOME_BALL)
                || !gnome_ball_free(world, p)
            {
                continue;
            }
            world.npc_mut(id).state = State::Tackle;
            world.set_npc_target(id, Some(MobRef::Player(p)));
            return Ok(());
        }
    }
    idle_walk(world, id)
}

/// The idle walk (U193): the roll, and the walk it starts.
fn idle_walk(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    // Jagex's NPCs start a walk on any idle tick, at a chance of 1 in 8 per 640 ms, as the recordings show,
    // a deliberate deviation (design §2, U193).
    // The roll does not re-arm the last movement, so only a chase holds the next walk off for five ticks, and not an
    // UndeadOne's or a Rowdy Guard's own hunt (U231).
    // Jagex's NPCs roll on through an idle walk, a walk the roll starts replacing the one under way, as the
    // recordings show, a deliberate deviation (design §2, U193).
    // A walk that does not hold (a chase's, a plugin's, or any walk of an NPC a plugin spawned) still ends first.
    // Jagex's NPCs waiting on a mob roll too, a walk they start replacing the one held unless it would wait on a mob
    // too, a deliberate deviation (design §2, U230).
    let tf = world.npc_ai.tick_factor;
    let n = world.npc(id);
    if timer_done(world, n.last_movement, 5 * tf)
        && timer_done(world, n.mob.combat_timer, 5 * tf)
        && (n.finished_path() || n.walk_holds)
    {
        let start_stream = start_stream(world, id);
        let start = world.streams.next_int_below(start_stream, WANDER_ODDS * tf)? == 0;
        let n = world.npc(id);
        if !n.mob.busy && start && !n.mob.removed && !n.respawning {
            let roam = roam_stream(world, id);
            let n = world.npc(id);
            let (x, y, loc) = (n.mob.x, n.mob.y, n.loc);
            // Jagex's NPCs on their 2001 square, or their type's fitted one, drew over the whole of it, a walk from
            // rest running past 8 as often as to 8, as the recordings show, the others within 8 of where they stand,
            // a deliberate deviation (design §2, U241, U247, U250).
            let radius = if n.wander2001 { i32::MAX / 2 } else { ROAM_RADIUS };
            let mut new_x = random(world, roam, loc.min_x.max(x - radius), loc.max_x.min(x + radius))?;
            let mut new_y = random(world, roam, loc.min_y.max(y - radius), loc.max_y.min(y + radius))?;
            if pathing::in_bounds(new_x, new_y, 680, 491, 696, 511) {
                // The gnome agility course: stay.
                new_x = x;
                new_y = y;
            }
            // A deliberate deviation (design §2, U230): an idle walk waits at a step a mob blocks. A waiting NPC
            // keeps the walk it holds when the new one would only wait at its first step: the recordings' waiting
            // NPCs step into the freed tile at the same rate however long they waited.
            let n = world.npc(id);
            let held = n.held;
            let held_len = n.path_len;
            let mut held_path = [0; MAX_PATH];
            if held {
                held_path[..held_len].copy_from_slice(&n.path[n.path_head..n.path_head + held_len]);
            }
            let holds = pathing::authentic(world, id);
            pathing::walk(world, id, new_x, new_y, holds)?;
            if held && pathing::waits_at_next_step(world, id)? {
                let n = world.npc_mut(id);
                n.path[..held_len].copy_from_slice(&held_path[..held_len]);
                n.path_head = 0;
                n.path_len = held_len;
                n.walk_holds = true;
                n.held = true;
            }
        }
        world.set_last_opponent(MobRef::Npc(id), None);
        world.set_npc_interacting_player(id, None);
    }
    Ok(())
}

/// `NpcBehavior.handleAggro` (NpcBehavior.java:181-237).
fn handle_aggro(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let n = world.npc(id);
    let Some(target) = n.target.filter(|t| !world.mob(*t).removed && !world.mob(*t).in_combat()) else {
        set_roaming(world, id);
        return Ok(());
    };
    if n.respawning || n.mob.removed {
        set_roaming(world, id);
        return Ok(());
    }
    let t = world.mob(target);
    let (tx, ty) = (t.x, t.y);
    let loc = n.loc;
    if tx < loc.min_x - 4 || tx > loc.max_x + 4 || ty < loc.min_y - 4 || ty > loc.max_y + 4 {
        if world.config.custom.want_improved_pathfinding {
            return Err(improved_pathfinding());
        }
        set_roaming(world, id);
        return Ok(());
    }
    if n.mob.in_combat() && n.mob.opponent != Some(target) {
        let opponent = n.mob.opponent.expect("in combat");
        world.set_last_opponent(MobRef::Npc(id), None);
        return set_fighting(world, id, opponent);
    }
    // Each tick of a chase holds the next walk off for five ticks; Jagex's UndeadOnes and Rowdy Guards wander again
    // at once, as the recordings show, a deliberate deviation (design §2, U231).
    if !hunting(world, id) {
        let now = world.game_time();
        world.npc_mut(id).last_movement = now;
    }
    let tf = world.npc_ai.tick_factor;
    let t = world.mob(target);
    let num_ticks = if t.combat_state == CombatState::Running {
        5 * tf
    } else {
        (640.0 / f64::from(world.game_tick)).ceil() as i32
    };
    if timer_done(world, t.combat_timer, num_ticks) {
        if world.config.custom.want_improved_pathfinding {
            return Err(improved_pathfinding());
        }
        pathing::walk(world, id, tx, ty, false)?;
        let checked = movement::next_movement(world, MobRef::Npc(id))?;
        if mob::within_range(checked.0, checked.1, tx, ty, 1)
            && reach::adjacent_distance(world, checked.0, checked.1, tx, ty, true, false)?
            && !world.mob(target).in_combat()
        {
            if let MobRef::Player(tp) = target
                && mimicry(world, tp)
                && world.player(tp).batch.as_ref().is_some_and(|b| !b.borrow().is_complete())
            {
                // The dodge (NpcBehavior.java:225-231): the target's combat timer five ticks ahead, the NPC three
                // tiles off on each axis by walk_retreat(-3), the crown's charge used.
                let line = "Your crown shines and you dodge an attack!".to_string();
                actions::send(
                    world,
                    tp,
                    crate::protocol::outbound::ServerMessage { icon: 0, r#type: 3, message: line },
                )?;
                world.npc_mut(id).mob.combat_state = CombatState::Running;
                let ahead = world.game_time().wrapping_add(i64::from(world.game_tick).wrapping_mul(5));
                world.player_mut(tp).mob.combat_timer = ahead;
                let s = world.streams.stream(purpose::NPC_RETREAT, i64::from(world.npc(id).index));
                let x = world.npc(id).mob.x.wrapping_add(random(world, s, -1, 1)?.wrapping_mul(-3));
                let y = world.npc(id).mob.y.wrapping_add(random(world, s, -1, 1)?.wrapping_mul(-3));
                pathing::walk(world, id, x, y, false)?;
                return crate::player::crowns::use_mimicry_charge(world, tp);
            }
            let n = world.npc(id);
            if let MobRef::Player(rp) = target
                && n.id == ROWDY_GUARD
                && hunting(world, id)
                && !n.hunt_caught
            {
                // Jagex's Rowdy Guard, on a hunt of its own, takes the chase's step that comes within a tile with the
                // line alone, and starts the fight on the next turn the test passes, where the fight's start sends
                // the line and the yell, as the recordings show, a deliberate deviation (design §2, U231).
                world.npc_mut(id).hunt_caught = true;
                return crate::combat::rowdy_spotted(world, rp);
            }
            return set_fighting(world, id, target);
        }
    }
    Ok(())
}

fn improved_pathfinding() -> Fault {
    crate::not_built::unreachable("want_improved_pathfinding is refused at a live boot (UnsupportedSettings)")
}

/// `NpcBehavior.handleCombat` (NpcBehavior.java:239-281).
fn handle_combat(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let n = world.npc(id);
    let Some(target) = n.target.filter(|t| !world.mob(*t).removed) else {
        set_roaming(world, id);
        return Ok(());
    };
    if n.respawning || n.mob.removed {
        set_roaming(world, id);
    } else if !n.mob.in_combat() && timer_done(world, n.mob.combat_timer, 5 * world.npc_ai.tick_factor) {
        world.npc_mut(id).executed_aggro_script = false;
        if can_aggro(world, id, target)? && Some(target) == world.npc(id).mob.last_opponent {
            set_chasing(world, id, target);
        } else if !world.npc(id).mob.is_following() {
            set_roaming(world, id);
        }
    }
    Ok(())
}

/// `NpcBehavior.retreat(-1)` (NpcBehavior.java:328-366): the opponent told, the fight ended, a walk anywhere in the
/// box.
pub fn retreat(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    world.npc_mut(id).state = State::Retreat;
    let Some(opponent) = world.npc(id).mob.opponent else {
        return Ok(());
    };
    world.set_last_opponent(opponent, Some(MobRef::Npc(id)));
    world.set_last_opponent(MobRef::Npc(id), Some(opponent));
    let now = world.game_time();
    world.npc_mut(id).mob.combat_timer = now;
    if let MobRef::Player(vp) = opponent {
        actions::reset_all(world, vp)?;
        actions::message(world, vp, "Your opponent is retreating")?;
        actions::sound(world, vp, "retreat")?;
    }
    world.npc_mut(id).mob.combat_state = CombatState::Running;
    world.mob_mut(opponent).combat_state = CombatState::Waiting;
    world.npc_mut(id).mob.ran_away_timer = world.tick();
    world.reset_combat(MobRef::Npc(id))?;
    let s = world.streams.stream(purpose::NPC_RETREAT, i64::from(world.npc(id).index));
    let loc = world.npc(id).loc;
    let x = random(world, s, loc.min_x, loc.max_x)?;
    let y = random(world, s, loc.min_y, loc.max_y)?;
    // The recordings' retreaters held behind an NPC step on once it moves, as idle walks do,
    // a deliberate deviation (design §2, U230).
    let holds = pathing::authentic(world, id);
    pathing::walk(world, id, x, y, holds)
}

/// `NpcBehavior.canAggro` (NpcBehavior.java:386-411). The login test compares a time in seconds with game ms, so it
/// always passes for a player; an NPC never qualifies.
fn can_aggro(world: &GameWorld, id: NpcId, target: MobRef) -> Result<bool, Fault> {
    let n = world.npc(id);
    let t = world.mob(target);
    let loc = n.loc;
    let out_of_bounds = !(t.x >= loc.min_x - 4 && t.x <= loc.max_x + 4 && t.y >= loc.min_y - 4 && t.y <= loc.max_y + 4);
    let target_in_combat = t.in_combat();
    let last_login = match target {
        MobRef::Player(p) => timer_done(world, world.player(p).last_login, 5),
        MobRef::Npc(_) => false,
    };
    let num_ticks = if t.combat_state == CombatState::Running {
        5
    } else {
        ((640.0 / f64::from(world.game_tick)).ceil() - 1.0) as i32
    };
    let timeout_exceeded = timer_done(world, t.combat_timer, num_ticks);
    let aggressive = aggressive_check(world, id, target)?;
    let impervious = match target {
        MobRef::Player(p) => {
            view::invulnerable_to(world, p, MobRef::Npc(id)) || view::invisible_to(world, p, MobRef::Npc(id))
        }
        MobRef::Npc(_) => false,
    };
    Ok(aggressive && !impervious && !out_of_bounds && !target_in_combat && last_login && timeout_exceeded)
}

/// `NpcBehavior.aggressiveCheck` (NpcBehavior.java:379-384).
fn aggressive_check(world: &GameWorld, id: NpcId, target: MobRef) -> Result<bool, Fault> {
    let n = world.npc(id);
    let t = world.mob(target);
    let both_in_wilderness = in_wilderness(t.x, t.y) && in_wilderness(n.mob.x, n.mob.y);
    let MobRef::Player(tp) = target else {
        return Err(crate::not_built::unreachable(
            "an NPC is set only on players: the aggro scan walks players and every startCombat of content has one \
             (NpcBehavior.java:379-384)",
        ));
    };
    let def = world.npc_def(id);
    let level_meets_standard = view::player_combat_level(world, tp)? < def.combat_level * 2 + 1;
    Ok(def.aggressive && (level_meets_standard || both_in_wilderness || world.config.retro.npc_aggro_dont_check_level))
}

fn set_chasing(world: &mut GameWorld, id: NpcId, target: MobRef) {
    world.npc_mut(id).state = State::Aggro;
    world.set_npc_target(id, Some(target));
}

/// `NpcBehavior.setFighting` (NpcBehavior.java:463-466).
fn set_fighting(world: &mut GameWorld, id: NpcId, target: MobRef) -> Result<(), Fault> {
    world.set_npc_hunt_target(id, None);
    world.npc_mut(id).hunt_caught = false;
    crate::combat::start_combat(world, MobRef::Npc(id), target)?;
    world.npc_mut(id).state = State::Combat;
    Ok(())
}

/// `shouldActivate(player, CROWN_OF_MIMICRY)` (EnchantedCrowns.java:13-34, :152-158): on a world with custom sprites
/// and the crown worn, one U[1, 99] roll on (crown-mimicry, wearer) of 30 or under.
fn mimicry(world: &mut GameWorld, p: PlayerId) -> bool {
    if !world.config.custom.want_custom_sprites || !crate::combat::gear::equipped(world, p, CROWN_OF_MIMICRY) {
        return false;
    }
    let hash = world.player(p).username_hash;
    let s = world.streams.stream(purpose::CROWN_MIMICRY, hash);
    ((world.streams.next_double(s) * 99.0) as i32) < 30
}

/// `ItemId.CROWN_OF_MIMICRY`.
const CROWN_OF_MIMICRY: i32 = 1510;

/// The aggro scripts `new AggroEvent` runs in its constructor (AggroEvent.java:13-19), each for its own NPC until
/// it has run.
fn aggro_scripts(world: &mut GameWorld, id: NpcId, victim: PlayerId) -> Result<(), Fault> {
    crate::combat::aggro_scripts(world, id, MobRef::Player(victim))
}

/// `NpcBehavior.setRoaming` (NpcBehavior.java:457-461).
fn set_roaming(world: &mut GameWorld, id: NpcId) {
    world.set_npc_hunt_target(id, None);
    world.set_npc_target(id, None);
    let n = world.npc_mut(id);
    n.hunt_caught = false;
    n.executed_aggro_script = false;
    n.state = State::Roam;
}

/// `NpcBehavior.aggroRadius` of an NPC of id `id` on a world of `aggro_range` `aggro_range`: `aggro_range` for every
/// NPC (U35). Jagex's UndeadOnes and Rowdy Guards hunt from 4 tiles, as the recordings show,
/// a deliberate deviation (design §2, U231).
pub fn aggro_radius(id: i32, aggro_range: i32) -> i32 {
    if hunts_on_entry(id) { HUNT_RANGE } else { aggro_range }
}

/// An UndeadOne or a Rowdy Guard: it hunts from [`HUNT_RANGE`], on entry only (U231).
fn hunts_on_entry(id: i32) -> bool {
    id == UNDEAD_ONE || id == ROWDY_GUARD
}

/// An UndeadOne or a Rowdy Guard on a chase its own scan started, which holds no walk off and whose Rowdy Guard
/// catches over two turns (U231); a chase a fight, a spell, a shot or a plugin set is upstream's.
pub fn hunting(world: &GameWorld, id: NpcId) -> bool {
    let n = world.npc(id);
    n.hunt_target.is_some() && n.hunt_target == n.target && n.state == State::Aggro
}

/// The players within [`HUNT_RANGE`] the NPC may hunt at this turn, before anything moves in it, the last turn's
/// kept: a player the scan takes was not one at the NPC's turn before, whoever moved, a login, a teleport or the end
/// of the player's fight included (U231). A respawning NPC has none.
fn note_hunt_range(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let n = world.npc_mut(id);
    let before = n.hunt_near.take().unwrap_or_else(|| Vec::with_capacity(2));
    let mut now = n.hunt_near_before.take().unwrap_or_else(|| Vec::with_capacity(2));
    now.clear();
    let scan = !n.respawning && !n.mob.removed;
    // The lists keep their players past the tick.
    for p in now.drain(..) {
        world.release_player(p);
    }
    let mut result = Ok(());
    if scan {
        for p in players_in_view(world, id) {
            if !world.player(p).mob.within_range_of(&world.npc(id).mob, HUNT_RANGE) {
                continue;
            }
            match can_aggro(world, id, MobRef::Player(p)) {
                Ok(true) => {
                    world.hold_player(p);
                    now.push(p);
                }
                Ok(false) => {}
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
    }
    let n = world.npc_mut(id);
    n.hunt_near_before = Some(before);
    n.hunt_near = Some(now);
    result
}

/// The player in range at the NPC's turn before, by `Player.equals`, the username hash (Player.java:1032-1038).
fn in_hunt_range_before(world: &GameWorld, id: NpcId, p: PlayerId) -> bool {
    let hash = world.player(p).username_hash;
    world.npc(id).hunt_near_before.iter().flatten().any(|q| world.player(*q).username_hash == hash)
}

/// `CarriedItems.hasCatalogID(id, Optional.of(false))` (CarriedItems.java:50-65) for an item that cannot be worn: an
/// unnoted one in the inventory.
fn carries_unnoted(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    world.player(p).inventory.iter().any(|i| i.id() == id && !i.noted())
}

/// `inArray(player.getAttribute("gnomeball_npc", -1), -1, 0)`: no gnome baller holds the player's ball.
fn gnome_ball_free(world: &GameWorld, p: PlayerId) -> bool {
    match world.player(p).mob.attributes.get(&"gnomeball_npc".to_string()) {
        None => true,
        Some(holder) => matches!(holder.downcast_ref::<i32>(), Some(-1 | 0)),
    }
}

fn black_knights_fortress(world: &GameWorld, id: NpcId) -> bool {
    let loc = world.npc(id).loc;
    loc.start_x > 274 && loc.start_x < 283 && loc.start_y > 432 && loc.start_y < 441
}

/// `NpcBehavior.draynorManorSkeleton`: never. It tests the NPC's id for the skeleton's 40 as the behaviour is built,
/// when the id is still 0 (NpcBehavior.java:47-49, Npc.java:127-128).
fn draynor_manor_skeleton() -> bool {
    false
}

/// `Point.wildernessLevel` (Point.java:372-381).
pub fn wilderness_level(x: i32, y: i32) -> i32 {
    let mut wild = 2203 - (y + (1776 - (944 * (y / 944))));
    if x + 2304 >= 2640 {
        wild = -50;
    }
    if wild > 0 {
        return 1 + wild / 6;
    }
    0
}

/// `Point.wildernessLevel() > 0` (Point.java:372-381).
pub fn in_wilderness(x: i32, y: i32) -> bool {
    let mut wild = 2203 - (y + (1776 - (944 * (y / 944))));
    if x + 2304 >= 2640 {
        wild = -50;
    }
    wild > 0
}

/// `RegionManager.getLocalPlayers(npc)`: the players in the NPC's visible regions within view range.
fn players_in_view(world: &GameWorld, id: NpcId) -> Vec<PlayerId> {
    let n = world.npc(id);
    let mut seen = Vec::new();
    view::add_players_in_view(world, n.mob.x, n.mob.y, &mut seen);
    seen
}

fn start_stream(world: &mut GameWorld, id: NpcId) -> StreamId {
    let n = world.npc(id);
    match n.roam_start_stream {
        Some(s) if world.streams.current(s) => s,
        _ => {
            let s = world.streams.stream(purpose::NPC_ROAM_START, i64::from(n.index));
            world.npc_mut(id).roam_start_stream = Some(s);
            s
        }
    }
}

fn roam_stream(world: &mut GameWorld, id: NpcId) -> StreamId {
    let n = world.npc(id);
    match n.roam_stream {
        Some(s) if world.streams.current(s) => s,
        _ => {
            let s = world.streams.stream(purpose::NPC_ROAM, i64::from(n.index));
            world.npc_mut(id).roam_stream = Some(s);
            s
        }
    }
}

/// `NpcBehavior.handleTackle` (NpcBehavior.java:283-297): a target gone, busy, fighting or out of the box and four
/// sends the gnome back to roaming; else the tackle and the retreat.
fn handle_tackle(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let n = world.npc(id);
    // A tackle called off returns, so the gnome takes its step this tick, a deliberate deviation (design §2, U150).
    let Some(target) = n.target.filter(|_| !n.respawning && !n.mob.removed) else {
        set_roaming(world, id);
        return Ok(());
    };
    let t = world.mob(target);
    let loc = n.loc;
    if t.removed
        || t.in_combat()
        || t.busy
        || t.x < loc.min_x - 4
        || t.x > loc.max_x + 4
        || t.y < loc.min_y - 4
        || t.y > loc.max_y + 4
    {
        set_roaming(world, id);
        return Ok(());
    }
    if let MobRef::Player(p) = target {
        attempt_tackle(world, id, p)?;
        tackle_retreat(world, id)?;
    }
    Ok(())
}

/// `NpcBehavior.TACKLING_XP`: the agility experience of a push-away (NpcBehavior.java:30).
const TACKLING_XP: [i32; 4] = [7, 10, 15, 20];

fn gnome_ball_holder(world: &GameWorld, p: PlayerId) -> Option<i32> {
    match world.player(p).mob.attributes.get(&"gnomeball_npc".to_string()) {
        None => Some(-1),
        Some(holder) => holder.downcast_ref::<i32>().copied(),
    }
}

fn throwing_at_goal(world: &GameWorld, p: PlayerId) -> bool {
    world
        .player(p)
        .mob
        .attributes
        .get(&"throwing_ball_game".to_string())
        .is_some_and(|v| v.downcast_ref::<bool>() == Some(&true))
}

/// `Functions.npcYell` (Functions.java:1858-1864): each line an "NPC Yell" event that sets the NPC's line to the
/// player.
fn npc_yell(world: &mut GameWorld, p: PlayerId, n: NpcId, line: &'static str) {
    world.hold_player(p);
    world.hold_mob(Some(MobRef::Npc(n)));
    world.add_event(crate::event::WorldEvent::of("NPC Yell", 0, move |w: &mut GameWorld| {
        w.npc_mut(n).mob.chat = Some(crate::model::mob::ChatLine::said(line.to_string(), Some(MobRef::Player(p))));
        w.release_player(p);
        w.release_mob(Some(MobRef::Npc(n)));
        Ok(())
    }));
}

/// `NpcBehavior.attemptTackle` (NpcBehavior.java:299-326): nothing while another gnome holds the player's ball or it
/// shoots at goal; else on (gnome-tackle, the gnome) a push-away, with agility experience, or the ball taken, the
/// player knocked down for a twentieth of its hits rounded up. The gnome's lines are "NPC Yell" events.
fn attempt_tackle(world: &mut GameWorld, id: NpcId, p: PlayerId) -> Result<(), Fault> {
    let npc_id = world.npc(id).id;
    if (!gnome_ball_free(world, p) && gnome_ball_holder(world, p) != Some(npc_id)) || throwing_at_goal(world, p) {
        return Ok(());
    }
    actions::message(world, p, "the gnome trys to tackle you")?;
    let s = world.streams.stream(purpose::GNOME_TACKLE, i64::from(world.npc(id).index));
    if random(world, s, 0, 1)? == 0 {
        actions::quest_message(world, p, "You manage to push him away")?;
        npc_yell(world, p, id, "grrrrr");
        let agility = world.skills.index("Agility");
        let agility = usize::try_from(agility)
            .map_err(|_| Fault::index_out_of_bounds(format!("Index {agility} out of bounds")))?;
        let xp = TACKLING_XP[random(world, s, 0, 3)? as usize];
        crate::player::experience::award(world, p, agility, xp, true, false)?;
    } else {
        if !gnome_ball_free(world, p) || throwing_at_goal(world, p) {
            return Ok(());
        }
        world.player_mut(p).mob.attributes.put("gnomeball_npc".to_string(), std::rc::Rc::new(npc_id));
        // The tackle goes on whether or not the ball is still carried, as upstream (NpcBehavior.java:318).
        let _ = crate::player::items::carried_remove(world, p, GNOME_BALL, 1, false, true)?;
        actions::quest_message(world, p, "he takes the ball...")?;
        actions::quest_message(world, p, "and pushes you to the floor")?;
        let hits = world.player(p).level[3];
        crate::combat::damage_player(world, p, (f64::from(hits) * 0.05).ceil() as i32)?;
        // Functions.say outside a plugin: the line, with no pause (Functions.java:314-317, :160-166).
        world.player_mut(p).mob.chat =
            Some(crate::model::mob::ChatLine::said("ouch".to_string(), Some(MobRef::Player(p))));
        npc_yell(world, p, id, "yeah");
    }
    world.npc_mut(id).last_tackle_attempt = world.game_time();
    Ok(())
}

/// `NpcBehavior.tackle_retreat` (NpcBehavior.java:368-377): the fight reset, a walk to a random tile of its box.
fn tackle_retreat(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    world.npc_mut(id).state = State::TackleRetreat;
    world.npc_mut(id).mob.combat_state = CombatState::Running;
    let target = world.npc(id).target.ok_or_else(Fault::null_pointer)?;
    world.mob_mut(target).combat_state = CombatState::Waiting;
    world.reset_combat(MobRef::Npc(id))?;
    let s = world.streams.stream(purpose::NPC_RETREAT, i64::from(world.npc(id).index));
    let loc = world.npc(id).loc;
    let x = random(world, s, loc.min_x, loc.max_x)?;
    let y = random(world, s, loc.min_y, loc.max_y)?;
    pathing::walk(world, id, x, y, false)
}

/// `NpcBehavior.checkCombatTimer` (NpcBehavior.java:449-451).
fn timer_done(world: &GameWorld, timer: i64, ticks: i32) -> bool {
    world.game_time() - timer >= i64::from(world.game_tick) * i64::from(ticks)
}

/// `DataConversions.random(low, high)`: `low + nextInt(high - low + 1)` (DataConversions.java:505-507).
fn random(world: &mut GameWorld, s: StreamId, low: i32, high: i32) -> Result<i32, Fault> {
    Ok(low + world.streams.next_int_below(s, high.wrapping_sub(low).wrapping_add(1))?)
}
