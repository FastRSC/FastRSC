//! `Berth`: the berth a walk keeps from the NPCs in view, stamped in a square of [`RADIUS`] round the walker's tile.
//! Two separate rules:
//!
//! - A hard block on the tile of an NPC the world's NPC-blocking rule makes a body ([`NpcBlocking::blocks`]): the
//!   server refuses a step onto it.
//! - Rings of cost round every NPC that attacks this account ([`aggressive_to`]), whatever the blocking rule:
//!   [`BERTH_COST`] inside its aggro range ([`aggro_radius`]), [`NEAR_COST`] a tile further out, in range once the NPC
//!   steps, and [`FAR_COST`] a tile further still. Rings are a price, never a wall.
//!
//! <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/PathValidation.java#L672>
//! <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L111>

use fastrsc_account_data::eligibility::account_facts;
use fastrsc_game_data::data::npc_id;
use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_rules::NpcBlocking;

use super::r#yield::AGGRO_RANGE;

/// An NPC as the berth reads it.
pub trait Sighting {
    fn x(&self) -> i32;

    fn z(&self) -> i32;

    /// The NPC's definition; none when unknown, which casts no rings.
    fn def(&self) -> Option<&NpcDef>;
}

/// How far the rings reach round an NPC of the default aggro range, in tiles (Chebyshev).
pub const RING_RADIUS: i32 = 3;

/// How far from a player the server shows it NPCs, in tiles (Chebyshev).
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L369>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/ServerConfiguration.java#L506>
pub const NPC_VIEW: i32 = 15;

/// Half-side of the stamped square, in tiles: the NPCs in view, plus their rings.
pub const RADIUS: i32 = NPC_VIEW + RING_RADIUS;

/// Deci-tick cost of a tile inside an aggressor's aggro range ([`aggro_radius`]).
pub const BERTH_COST: i32 = 60;

/// Deci-tick cost of a tile one past an aggressor's aggro range.
pub const NEAR_COST: i32 = 30;

/// Deci-tick cost of a tile two past an aggressor's aggro range.
pub const FAR_COST: i32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Berth {
    origin_x: i32,
    origin_y: i32,
    width: i32,
    height: i32,
    blocked: Option<Vec<i64>>,
    cost: Option<Vec<i32>>,
    near: Option<Vec<i64>>,
}

impl Berth {
    /// No blocks and no rings.
    pub const EMPTY: Berth =
        Berth { origin_x: 0, origin_y: 0, width: 0, height: 0, blocked: None, cost: None, near: None };

    /// Whether this is [`Berth::EMPTY`] (Java's `== Berth.EMPTY`): [`build`] returns it, and only it, for a berth of
    /// no blocks and no rings.
    pub fn is_empty(&self) -> bool {
        self.blocked.is_none() && self.cost.is_none()
    }

    /// Whether a body-blocking NPC stands on `(x, y)`; false outside the stamped square.
    pub fn blocks(&self, x: i32, y: i32) -> bool {
        self.bit(self.blocked.as_deref(), x, y)
    }

    fn bit(&self, bits: Option<&[i64]>, x: i32, y: i32) -> bool {
        let Some(bits) = bits else {
            return false;
        };
        let bx = x - self.origin_x;
        let by = y - self.origin_y;
        if bx < 0 || by < 0 || bx >= self.width || by >= self.height {
            return false;
        }
        let idx = by * self.width + bx;
        (bits[(idx >> 6) as usize] & (1i64 << (idx & 63))) != 0
    }

    /// The summed ring cost of `(x, y)`, in deci-ticks; 0 outside the stamped square.
    pub fn cost(&self, x: i32, y: i32) -> i32 {
        let Some(cost) = &self.cost else {
            return 0;
        };
        let bx = x - self.origin_x;
        let by = y - self.origin_y;
        if bx < 0 || by < 0 || bx >= self.width || by >= self.height {
            return 0;
        }
        cost[(by * self.width + bx) as usize]
    }

    /// Whether `(x, y)` is within a tile past an aggressor's aggro range: in it once the NPC steps.
    pub fn in_reach(&self, x: i32, y: i32) -> bool {
        self.bit(self.near.as_deref(), x, y)
    }
}

/// The ring cost `players` put on `(x, y)`, in deci-ticks: the rings an aggressor casts. A player is never a hard
/// block.
pub fn player_cost(players: &[Point], x: i32, y: i32) -> i32 {
    let mut sum = 0;
    for p in players {
        let ring = (x - p.x).abs().max((y - p.y).abs());
        if ring <= RING_RADIUS {
            sum += if ring <= 1 {
                BERTH_COST
            } else if ring == 2 {
                NEAR_COST
            } else {
                FAR_COST
            };
        }
    }
    sum
}

/// Whether an NPC of `d` standing on `(x, z)` attacks an account of `combat_level`: it is aggressive and attackable,
/// and the account is under twice its level plus one or both of them are in the wilderness (`me_wild` for the
/// account). A level of 0 or less counts every aggressive NPC.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L381>
pub fn aggressive_to(d: Option<&NpcDef>, x: i32, z: i32, combat_level: i32, me_wild: bool) -> bool {
    d.is_some_and(|d| {
        d.aggressive
            && d.attackable
            && (combat_level <= 0
                || combat_level < d.combat_level * 2 + 1
                || (me_wild && account_facts::wilderness_level(x, z) > 0))
    })
}

/// How near a player must stand for an NPC of `d` to aggro it, in tiles (Chebyshev): the world's `aggro_range`,
/// [`AGGRO_RANGE`] on both worlds, except for the three NPCs the server gives a radius of their own. No def reads the
/// default.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L50>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L111>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Entity.java#L62>
pub fn aggro_radius(d: Option<&NpcDef>) -> i32 {
    aggro_radius_on(d, AGGRO_RANGE)
}

/// [`aggro_radius`] on a world whose `aggro_range` is `aggro_range`.
pub fn aggro_radius_on(d: Option<&NpcDef>, aggro_range: i32) -> i32 {
    let Some(d) = d else {
        return aggro_range;
    };
    match npc_id::get_by_id(d.id) {
        npc_id::BANDIT_AGGRESSIVE => 2,
        npc_id::BLACK_KNIGHT => 10,
        npc_id::UNDEADONE => 3,
        _ => aggro_range,
    }
}

/// How far the rings of an aggressor of `d` reach from its tile, in tiles (Chebyshev).
pub fn ring_span(d: Option<&NpcDef>) -> i32 {
    RING_RADIUS + aggro_radius(d) - AGGRO_RANGE
}

/// Whether the rings of an NPC among `sightings` that attacks an account of `combat_level` standing on `(x, y)` reach
/// that tile, however far it lies from the walker. The rings are [`build`]'s, but the account's wilderness is read at
/// `(x, y)`, where [`build`] reads it at the walker's tile.
pub fn rings_reach<S: Sighting>(sightings: &[S], x: i32, y: i32, combat_level: i32) -> bool {
    let me_wild = account_facts::wilderness_level(x, y) > 0;
    for n in sightings {
        let d = n.def();
        if aggressive_to(d, n.x(), n.z(), combat_level, me_wild)
            && (x - n.x()).abs().max((y - n.z()).abs()) <= ring_span(d)
        {
            return true;
        }
    }
    false
}

/// The berth round `pos` for an account of `combat_level` (0 or less: every aggressive NPC casts rings) from
/// `sightings`, under the world's `blocking` rule. The rings are stamped whatever the walker's policy; whether to
/// charge them is the reader's choice.
pub fn build<S: Sighting>(pos: Point, sightings: &[S], combat_level: i32, blocking: NpcBlocking) -> Berth {
    if sightings.is_empty() {
        return Berth::EMPTY;
    }
    let w = 2 * RADIUS + 1;
    let h = w;
    let ox = pos.x - RADIUS;
    let oy = pos.y - RADIUS;
    let words = ((w * h + 63) / 64) as usize;
    let mut blocked: Option<Vec<i64>> = None;
    let mut cost: Option<Vec<i32>> = None;
    let mut near: Option<Vec<i64>> = None;
    let me_wild = account_facts::wilderness_level(pos.x, pos.y) > 0;
    for n in sightings {
        let d = n.def();
        let bx = n.x() - ox;
        let by = n.z() - oy;
        if blocking.blocks(d, combat_level) && bx >= 0 && by >= 0 && bx < w && by < h {
            let bits = blocked.get_or_insert_with(|| vec![0; words]);
            let idx = by * w + bx;
            bits[(idx >> 6) as usize] |= 1i64 << (idx & 63);
        }
        if !aggressive_to(d, n.x(), n.z(), combat_level, me_wild) {
            continue;
        }
        let cost = cost.get_or_insert_with(|| vec![0; (w * h) as usize]);
        let near = near.get_or_insert_with(|| vec![0; words]);
        let reach = aggro_radius(d) - AGGRO_RANGE;
        let span = ring_span(d);
        for dy in -span..=span {
            for dx in -span..=span {
                let tx = n.x() + dx - ox;
                let ty = n.z() + dy - oy;
                if tx >= 0 && ty >= 0 && tx < w && ty < h {
                    let ring = dx.abs().max(dy.abs()) - reach;
                    let idx = ty * w + tx;
                    cost[idx as usize] += if ring <= 1 {
                        BERTH_COST
                    } else if ring == 2 {
                        NEAR_COST
                    } else {
                        FAR_COST
                    };
                    if ring <= 2 {
                        near[(idx >> 6) as usize] |= 1i64 << (idx & 63);
                    }
                }
            }
        }
    }
    if blocked.is_none() && cost.is_none() {
        return Berth::EMPTY;
    }
    Berth { origin_x: ox, origin_y: oy, width: w, height: h, blocked, cost, near }
}
