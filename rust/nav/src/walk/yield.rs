//! `Yield`: a walker's yield. Each tick, whether the walk it is about to send would come within aggro range of an NPC,
//! and if so whether to advance anyway, hold or back off ([`walk_yield::decide`]). It keeps what that needs across
//! ticks: last tick's NPC tiles, to tell which are closing, and the wait budget, which commits the walk through a
//! graze after [`PATIENCE`] ticks without new ground.
//!
//! Only NPCs count, and only those the policy's berth berths and [`berth::aggressive_to`] says attack this account.
//! Call [`Yield::roll`] then [`Yield::decide`] once a tick.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::eligibility::account_facts;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;

use super::berth;
use super::walk_yield::{self, Action, ConnectCheck, Decision, EngageCheck, Hostiles, StepCheck, Threat};
use crate::nav_policy::NavPolicy;

/// An NPC as the yield reads it.
pub trait Sighting: berth::Sighting {
    /// The NPC's definition id.
    fn id(&self) -> i32;

    /// The NPC's server index, its identity from one tick to the next.
    fn server_index(&self) -> i32;

    fn in_combat(&self) -> bool;
}

/// The server's default aggro range, in tiles (Chebyshev): `aggro_range`, which both worlds leave at 1. A step grazes
/// an aggressor that comes this near, or as near as its own [`berth::aggro_radius`] when that is wider; clearances
/// count from that edge.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/ServerConfiguration.java#L467>
pub const AGGRO_RANGE: i32 = 1;
/// Clearance the yield tries to keep, in tiles; a refuge's clearance counts up to one past it.
pub const BERTH_RADIUS: i32 = 2;
/// Steps down the walk a graze is looked for; [`walk_yield::decide`] looks one further.
pub const LOOKAHEAD: i32 = BERTH_RADIUS;
/// Ticks penned beside an aggressor without reaching a new tile before the walk pushes through.
pub const PATIENCE: i32 = 8;
// The deepest tile scored is LOOKAHEAD + 1 out, an NPC bears on it from one further, and a closing one counts one
// nearer still.
const SCAN_RADIUS: i32 = LOOKAHEAD + 3;

/// Ticks after the player's own retreat in which no NPC aggroes it: the retreat resets its combat timer and leaves
/// it running, and a running player waits five ticks.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/WalkRequest.java#L59>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L396>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/event/rsc/impl/combat/CombatEvent.java#L102>
const RAN_AWAY_TICKS: i32 = 5;

/// Connects tiles that share a walking component ([`CollisionMap::component_id`]) of the map as built, which reads
/// the doors anyone may open as open and misses one a plugin holds open for a moment. An NPC on a tile with no
/// component is connected to everything.
pub fn by_component(map: &CollisionMap) -> impl Fn(i32, i32, i32, i32) -> bool + '_ {
    move |fx, fy, tx, ty| {
        let from = map.component_id(fx, fy);
        from == 0 || from == map.component_id(tx, ty)
    }
}

#[derive(Default)]
pub struct Yield {
    prev_tile: HashMap<i32, i64>,
    cur_tile: HashMap<i32, i64>,
    stall_ticks: i32,
    committed: bool,
    visited_while_penned: HashSet<i64>,
    branch: &'static str,
    hostiles: i32,
    nearest: i32,
    would_graze: bool,
    forward: Option<Vec<[i32; 2]>>,
    back_off_x: i32,
    back_off_z: i32,
}

struct Threats<'a> {
    tiles: Vec<i64>,
    closing: Vec<bool>,
    threat: Vec<Threat<'a>>,
    reach: Vec<i32>,
}

impl Threats<'_> {
    fn hostiles(&self) -> Hostiles<'_, '_> {
        Hostiles {
            tiles: &self.tiles,
            closing: Some(&self.closing),
            threat: Some(&self.threat),
            reach: Some(&self.reach),
            count: self.tiles.len(),
        }
    }
}

impl Yield {
    pub fn new() -> Yield {
        Yield { branch: "idle", nearest: -1, back_off_x: i32::MIN, back_off_z: i32::MIN, ..Yield::default() }
    }

    /// Rolls the NPC tiles on a tick; call once a tick, before [`Yield::decide`]. `ghosts` are NPCs last seen at the
    /// view's edge, which count too.
    pub fn roll<S: Sighting>(&mut self, live: &[S], ghosts: &[S]) {
        self.prev_tile.clear();
        self.prev_tile.extend(self.cur_tile.drain());
        for n in live {
            self.cur_tile.insert(n.server_index(), pack(n.x(), n.z()));
        }
        for n in ghosts {
            self.cur_tile.entry(n.server_index()).or_insert(pack(n.x(), n.z()));
        }
    }

    /// What to do with `chunk`, the walk about to be sent (index 0 the walker's tile), toward `target`.
    /// `berth_exempt` is the server index of the one NPC the walk is aimed at, which is never yielded to; -1 for
    /// none. `since_retreat` is how many ticks ago the server confirmed the walker's own retreat, `i32::MAX` for
    /// never. `step` is one legal step, bodies included, `engage` whether an NPC on the first tile can attack the
    /// second, and `connect` whether it could walk there at all.
    #[allow(clippy::too_many_arguments)]
    pub fn decide<S: Sighting>(
        &mut self,
        pos: Point,
        target: Rect,
        chunk: &[Point],
        live: &[S],
        ghosts: &[S],
        combat_level: i32,
        in_combat: bool,
        since_retreat: i32,
        pol: &NavPolicy,
        berth_exempt: i32,
        step: &StepCheck<'_>,
        engage: &EngageCheck<'_>,
        connect: &ConnectCheck<'_>,
    ) -> Decision {
        // A walk sent now moves next tick, and the NPCs, which process before players, judge it the tick after.
        let ran_away = since_retreat <= RAN_AWAY_TICKS - 2;
        if in_combat || ran_away {
            self.branch = if in_combat { "FIGHTING" } else { "RAN_AWAY" };
            self.hostiles = 0;
            self.nearest = -1;
            self.would_graze = false;
            self.forward = None;
            self.back_off_x = i32::MIN;
            self.back_off_z = i32::MIN;
            self.track_budget(pos, live, combat_level, in_combat, pol, berth_exempt, false);
            return Decision { action: Action::Advance, tile_x: pos.x, tile_y: pos.y };
        }
        let th = self.threats(pos, live, ghosts, combat_level, pol, berth_exempt, step, engage, connect);
        let h = th.hostiles();
        let fwd: Vec<[i32; 2]> = chunk.iter().map(|p| [p.x, p.y]).collect();
        let graze = h.count > 0 && walk_yield::forward_would_graze(&fwd, LOOKAHEAD, AGGRO_RANGE, &h);
        self.track_budget(pos, live, combat_level, in_combat, pol, berth_exempt, graze);
        self.hostiles = h.count as i32;
        self.nearest = if h.count == 0 { -1 } else { walk_yield::eff_clearance(&h, pos.x, pos.y) };
        self.would_graze = graze;
        self.back_off_x = i32::MIN;
        self.back_off_z = i32::MIN;
        if h.count == 0 {
            self.forward = Some(fwd);
            self.branch = "NO_HOSTILE";
            return Decision { action: Action::Advance, tile_x: pos.x, tile_y: pos.y };
        }
        let d = walk_yield::decide(
            &fwd,
            LOOKAHEAD,
            AGGRO_RANGE,
            &h,
            pos.x,
            pos.y,
            [target.min_x, target.min_y],
            BERTH_RADIUS,
            step,
            self.committed,
        );
        self.forward = Some(fwd);
        self.branch = d.action.name();
        if d.action == Action::BackOff {
            self.back_off_x = d.tile_x;
            self.back_off_z = d.tile_y;
        }
        d
    }

    /// The branch the last [`Yield::decide`] took, for diagnostics: `idle`, `FIGHTING`, `RAN_AWAY`, `NO_HOSTILE` or
    /// an [`Action`] name.
    pub fn branch(&self) -> &'static str {
        self.branch
    }

    pub fn hostiles(&self) -> i32 {
        self.hostiles
    }

    /// The last decision's clearance to the nearest hostile ([`walk_yield::eff_clearance`]); -1 for none.
    pub fn nearest(&self) -> i32 {
        self.nearest
    }

    pub fn would_graze(&self) -> bool {
        self.would_graze
    }

    pub fn committed(&self) -> bool {
        self.committed
    }

    pub fn stall_ticks(&self) -> i32 {
        self.stall_ticks
    }

    /// The walk the last decision judged, index 0 the walker's tile; none when none was judged.
    pub fn forward(&self) -> Option<&[[i32; 2]]> {
        self.forward.as_deref()
    }

    /// The tile the last decision backed off to; `i32::MIN` when it did not.
    pub fn back_off_x(&self) -> i32 {
        self.back_off_x
    }

    pub fn back_off_z(&self) -> i32 {
        self.back_off_z
    }

    #[allow(clippy::too_many_arguments)]
    fn threats<'a, S: Sighting>(
        &self,
        pos: Point,
        live: &[S],
        ghosts: &[S],
        combat_level: i32,
        pol: &NavPolicy,
        berth_exempt: i32,
        step: &StepCheck<'_>,
        engage: &'a EngageCheck<'a>,
        connect: &'a ConnectCheck<'a>,
    ) -> Threats<'a> {
        let mut t = Threats { tiles: Vec::new(), closing: Vec::new(), threat: Vec::new(), reach: Vec::new() };
        if !pol.berth.berths_anything() {
            return t;
        }
        let me_wild = account_facts::wilderness_level(pos.x, pos.y) > 0;
        let mut seen = HashSet::new();
        for n in live.iter().chain(ghosts) {
            // An NPC already fighting does not aggro.
            // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L96
            if n.in_combat()
                || !berth::aggressive_to(n.def(), n.x(), n.z(), combat_level, me_wild)
                || n.server_index() == berth_exempt
                || !pol.berth.berths(n.id(), n.server_index())
                || !seen.insert(n.server_index())
            {
                continue;
            }
            let reach = berth::aggro_radius(n.def()) - AGGRO_RANGE;
            if Point::chebyshev(pos.x, pos.y, n.x(), n.z()) - reach > SCAN_RADIUS {
                continue;
            }
            t.tiles.push(pack(n.x(), n.z()));
            t.closing.push(self.closing_on(pos, n.server_index(), n.x(), n.z()));
            t.threat.push(walk_yield::threat(n.x(), n.z(), step, engage, connect));
            t.reach.push(reach);
        }
        t
    }

    fn closing_on(&self, pos: Point, server_index: i32, nx: i32, nz: i32) -> bool {
        let Some(&prev) = self.prev_tile.get(&server_index) else {
            return false;
        };
        let px = (prev >> 32) as i32;
        let pz = prev as i32;
        Point::chebyshev(pos.x, pos.y, px, pz) > Point::chebyshev(pos.x, pos.y, nx, nz)
    }

    /// Spends the wait budget on a tick penned without reaching a new tile, and latches the commit once it passes
    /// [`PATIENCE`]. Only new ground refunds it, never a clear read: a fight makes the way read clear, and a refund
    /// would hand the walker a fresh wait to back away again. The ground covered is forgotten once nothing pens the
    /// walker.
    #[allow(clippy::too_many_arguments)]
    fn track_budget<S: Sighting>(
        &mut self,
        pos: Point,
        live: &[S],
        combat_level: i32,
        in_combat: bool,
        pol: &NavPolicy,
        berth_exempt: i32,
        graze: bool,
    ) {
        if !penned_near(pos, live, combat_level, in_combat, pol, berth_exempt) {
            self.visited_while_penned.clear();
            self.stall_ticks = 0;
            self.committed = false;
            return;
        }
        if self.visited_while_penned.insert(pack(pos.x, pos.y)) {
            self.stall_ticks = 0;
        } else {
            self.stall_ticks += 1;
        }
        if self.stall_ticks > PATIENCE {
            self.committed = true;
        } else if !graze {
            self.committed = false;
        }
    }
}

/// Whether an aggressor is within `BERTH_RADIUS + LOOKAHEAD`, nearer by however far its aggro radius reaches past
/// [`AGGRO_RANGE`], or the walker is fighting: a fight is not dodged, but it makes no progress, so it runs the budget
/// down.
fn penned_near<S: Sighting>(
    pos: Point,
    live: &[S],
    combat_level: i32,
    in_combat: bool,
    pol: &NavPolicy,
    berth_exempt: i32,
) -> bool {
    if in_combat {
        return true;
    }
    let me_wild = account_facts::wilderness_level(pos.x, pos.y) > 0;
    for n in live {
        if !berth::aggressive_to(n.def(), n.x(), n.z(), combat_level, me_wild)
            || n.server_index() == berth_exempt
            || !pol.berth.berths(n.id(), n.server_index())
        {
            continue;
        }
        let reach = berth::aggro_radius(n.def()) - AGGRO_RANGE;
        if Point::chebyshev(pos.x, pos.y, n.x(), n.z()) - reach <= BERTH_RADIUS + LOOKAHEAD {
            return true;
        }
    }
    false
}

fn pack(x: i32, z: i32) -> i64 {
    ((x as i64) << 32) | (z as i64 & 0xFFFF_FFFF)
}
