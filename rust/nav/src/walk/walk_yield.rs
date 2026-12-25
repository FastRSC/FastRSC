//! `WalkYield`: the yield's decision as pure functions: no state and no world, so it can be driven tile by tile.
//!
//! Hostile tiles are packed `(x << 32) | z`, `count` of them. `closing[i]` marks one that stepped nearer the walker
//! last tick, which counts a tile nearer since it will have stepped again by the time the walker's step lands;
//! `threat[i]` is its [`threat`]. `reach[i]` is how many tiles past `aggro_range` its own aggro radius reaches, which
//! counts it that many tiles nearer. A none `closing`, `threat` or `reach` reads every hostile at its plain Chebyshev
//! distance.

use fastrsc_game_data::geometry::Point;

/// Whether one step between adjacent tiles is legal, bodies included (`StepCheck`).
pub type StepCheck<'a> = dyn Fn(i32, i32, i32, i32) -> bool + 'a;

/// Whether an NPC on the first tile can attack the second, walls honoured (`EngageCheck`).
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L222>
pub type EngageCheck<'a> = dyn Fn(i32, i32, i32, i32) -> bool + 'a;

/// Whether an NPC on the first tile could walk onto the second by some route, bodies ignored. It may answer true
/// for tiles it cannot walk between (`ConnectCheck`).
pub type ConnectCheck<'a> = dyn Fn(i32, i32, i32, i32) -> bool + 'a;

/// Whether one hostile can attack a tile; built by [`threat`].
pub type Threat<'a> = Box<dyn Fn(i32, i32) -> bool + 'a>;

/// Half-side of a hostile's threat-mask window, in tiles: one step, then one tile of reach.
pub const THREAT_RADIUS: i32 = 2;

/// A threat mask covering its whole window: the hostile threatens every tile, walls ignored.
pub const THREAT_ALL: i32 = (1 << ((2 * THREAT_RADIUS + 1) * (2 * THREAT_RADIUS + 1))) - 1;

/// The bit for offset `(dx, dz)` from a hostile in its threat mask, row-major; 0 outside the window.
pub fn threat_bit(dx: i32, dz: i32) -> i32 {
    if dx.abs() > THREAT_RADIUS || dz.abs() > THREAT_RADIUS {
        return 0;
    }
    1 << ((dz + THREAT_RADIUS) * (2 * THREAT_RADIUS + 1) + (dx + THREAT_RADIUS))
}

/// The tiles an NPC at `(nx, nz)` can attack: within [`THREAT_RADIUS`], its [`threat_mask`]; further out, a tile it
/// can walk next to and attack across that edge. An NPC sealed off by walls threatens nothing past its mask however
/// wide its aggro radius.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L222>
pub fn threat<'a>(
    nx: i32,
    nz: i32,
    step: &StepCheck<'_>,
    engage: &'a EngageCheck<'a>,
    connect: &'a ConnectCheck<'a>,
) -> Threat<'a> {
    let mask = threat_mask(nx, nz, step, engage);
    Box::new(move |x, z| {
        let dx = x - nx;
        let dz = z - nz;
        if dx.abs() <= THREAT_RADIUS && dz.abs() <= THREAT_RADIUS {
            return (mask & threat_bit(dx, dz)) != 0;
        }
        for sz in z - 1..=z + 1 {
            for sx in x - 1..=x + 1 {
                if connect(nx, nz, sx, sz) && engage(sx, sz, x, z) {
                    return true;
                }
            }
        }
        false
    })
}

/// The tiles round an NPC at `(nx, nz)` it can attack within a tick, as a [`threat_bit`] mask: those it can engage
/// from where it stands or from one legal step away. A fence between them ends its reach even one tile away.
pub fn threat_mask(nx: i32, nz: i32, step: &StepCheck<'_>, engage: &EngageCheck<'_>) -> i32 {
    let mut stand_x = [0; 9];
    let mut stand_z = [0; 9];
    let mut stands = 0;
    stand_x[stands] = nx;
    stand_z[stands] = nz;
    stands += 1;
    for dz in -1..=1 {
        for dx in -1..=1 {
            if (dx == 0 && dz == 0) || !step(nx, nz, nx + dx, nz + dz) {
                continue;
            }
            stand_x[stands] = nx + dx;
            stand_z[stands] = nz + dz;
            stands += 1;
        }
    }
    let mut mask = 0;
    for dz in -THREAT_RADIUS..=THREAT_RADIUS {
        for dx in -THREAT_RADIUS..=THREAT_RADIUS {
            let tx = nx + dx;
            let tz = nz + dz;
            for i in 0..stands {
                let sx = stand_x[i];
                let sz = stand_z[i];
                if (sx - tx).abs() > 1 || (sz - tz).abs() > 1 {
                    continue;
                }
                if engage(sx, sz, tx, tz) {
                    mask |= threat_bit(dx, dz);
                    break;
                }
            }
        }
    }
    mask
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Send the walk.
    Advance,
    /// Stand where the walker is.
    Hold,
    /// Step to the decision's tile.
    BackOff,
}

impl Action {
    /// The Java constant's name.
    pub fn name(self) -> &'static str {
        match self {
            Action::Advance => "ADVANCE",
            Action::Hold => "HOLD",
            Action::BackOff => "BACK_OFF",
        }
    }
}

/// An action, with the tile to step to for [`Action::BackOff`]; otherwise the walker's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub action: Action,
    pub tile_x: i32,
    pub tile_y: i32,
}

impl Decision {
    fn new(action: Action, tile_x: i32, tile_y: i32) -> Decision {
        Decision { action, tile_x, tile_y }
    }
}

/// The hostiles a decision reads, as the arrays Java passes alongside each other.
#[derive(Clone, Copy)]
pub struct Hostiles<'h, 'a> {
    pub tiles: &'h [i64],
    pub closing: Option<&'h [bool]>,
    pub threat: Option<&'h [Threat<'a>]>,
    pub reach: Option<&'h [i32]>,
    pub count: usize,
}

/// Clearance from `(x, z)` to the nearest hostile that can reach it: Chebyshev distance, one less for a closing
/// hostile and its `reach` less again, skipping a hostile whose [`threat`] leaves the tile out. `i32::MAX` when none
/// counts.
pub fn eff_clearance(h: &Hostiles<'_, '_>, x: i32, z: i32) -> i32 {
    let mut best = i32::MAX;
    for i in 0..h.count {
        let p = h.tiles[i];
        let hx = (p >> 32) as i32;
        let hz = p as i32;
        let dx = x - hx;
        let dz = z - hz;
        let mut d = dx.abs().max(dz.abs());
        if let Some(threat) = h.threat
            && !threat[i](x, z)
        {
            continue;
        }
        if h.closing.is_some_and(|c| c[i]) {
            d -= 1;
        }
        if let Some(reach) = h.reach {
            d -= reach[i];
        }
        if d < best {
            best = d;
        }
    }
    best
}

/// Whether any of steps 1 to `lookahead` of `forward` (index 0 the walker's tile) has an [`eff_clearance`] of
/// `aggro_range` or less.
pub fn forward_would_graze(forward: &[[i32; 2]], lookahead: i32, aggro_range: i32, h: &Hostiles<'_, '_>) -> bool {
    let last = (lookahead as i64).min(forward.len() as i64 - 1);
    let mut i = 1;
    while i <= last {
        let s = forward[i as usize];
        if eff_clearance(h, s[0], s[1]) <= aggro_range {
            return true;
        }
        i += 1;
    }
    false
}

/// The best of the walker's tile and its legal neighbours to wait on, as `[x, y]`: the most clearance past
/// `aggro_range`, counted up to `berth_radius + 1`, ties going to the tile nearest `target`. None when none clears
/// `aggro_range`.
#[allow(clippy::too_many_arguments)]
pub fn best_yield_tile(
    cur_x: i32,
    cur_y: i32,
    target: [i32; 2],
    berth_radius: i32,
    aggro_range: i32,
    h: &Hostiles<'_, '_>,
    step: &StepCheck<'_>,
) -> Option<[i32; 2]> {
    let mut best = None;
    let mut best_score = aggro_range;
    let mut best_regress = i32::MAX;
    let cap = berth_radius + 1;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let cx = cur_x + dx;
            let cz = cur_y + dz;
            let current = dx == 0 && dz == 0;
            if !current && !step(cur_x, cur_y, cx, cz) {
                continue;
            }
            let clearance = eff_clearance(h, cx, cz);
            if clearance <= aggro_range {
                continue;
            }
            let score = clearance.min(cap);
            let regress = Point::chebyshev(cx, cz, target[0], target[1]);
            if score > best_score || (score == best_score && regress < best_regress) {
                best = Some([cx, cz]);
                best_score = score;
                best_regress = regress;
            }
        }
    }
    best
}

/// This tick's yield. `committed` (the wait ran out) advances, as does a walk with no graze within `lookahead + 1`
/// steps. Inside that zone it advances while the current and next tile both keep `berth_radius + 1`, or while the
/// next step clears `aggro_range` and widens clearance; else it backs off to a strictly clearer neighbour, holds on a
/// tile clear of `aggro_range`, and boxed in, advances.
#[allow(clippy::too_many_arguments)]
pub fn decide(
    forward: &[[i32; 2]],
    lookahead: i32,
    aggro_range: i32,
    h: &Hostiles<'_, '_>,
    cur_x: i32,
    cur_y: i32,
    target: [i32; 2],
    berth_radius: i32,
    step: &StepCheck<'_>,
    committed: bool,
) -> Decision {
    if committed {
        return Decision::new(Action::Advance, cur_x, cur_y);
    }
    if !forward_would_graze(forward, lookahead + 1, aggro_range, h) {
        return Decision::new(Action::Advance, cur_x, cur_y);
    }
    let cap = berth_radius + 1;
    let cur_clear = eff_clearance(h, cur_x, cur_y);
    if cur_clear >= cap && forward.len() > 1 && eff_clearance(h, forward[1][0], forward[1][1]) >= cap {
        return Decision::new(Action::Advance, cur_x, cur_y);
    }
    if forward.len() > 1 {
        let next_clear = eff_clearance(h, forward[1][0], forward[1][1]);
        if next_clear > aggro_range && next_clear > cur_clear {
            return Decision::new(Action::Advance, cur_x, cur_y);
        }
    }
    let refuge = best_yield_tile(cur_x, cur_y, target, berth_radius, aggro_range, h, step);
    if let Some(r) = refuge
        && (r[0] != cur_x || r[1] != cur_y)
        && eff_clearance(h, r[0], r[1]).min(cap) > cur_clear.min(cap)
    {
        return Decision::new(Action::BackOff, r[0], r[1]);
    }
    if cur_clear > aggro_range {
        return Decision::new(Action::Hold, cur_x, cur_y);
    }
    Decision::new(Action::Advance, cur_x, cur_y)
}
