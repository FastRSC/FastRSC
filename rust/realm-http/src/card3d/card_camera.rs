//! `CardCamera`: where a card looks: at the point `x, z` (tiles as the 3D map's URL names them, z on floor `floor`)
//! `y` engine units up, `zoom` tiles high at the card's height, from any [`CardAngle`]. The map's own camera looks at
//! the ground's level 0 (World3DView, adoptShared): this one at the crowd's own ground, so a crowd on a hill stays in
//! the middle at every angle.

use std::collections::HashMap;

use fastrsc_java::number;

use super::card_angle::CardAngle;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardCamera {
    pub x: f64,
    pub z: f64,
    pub floor: i32,
    pub y: f64,
    pub zoom: f64,
}

pub const FLOOR_HEIGHT: i32 = 944;
/// How fine a card draws the ground, pixels a tile across: sprites readable at the least, a crowd's few in view at the
/// most.
pub const MIN_PX_PER_TILE: f64 = 14.0;
pub const MAX_PX_PER_TILE: f64 = 40.0;
/// Tiles round a crowd's busiest part it is judged by, and the share of it at each edge left out as strays.
pub const CROWD_REACH: i32 = 24;
pub const STRAYS: f64 = 0.1;
/// Tiles of ground kept round the crowd; and above it, the height of a sprite standing on its far edge (sprites face
/// the camera).
pub const MARGIN: f64 = 3.0;
pub const HEADROOM_UNITS: f64 = 2.0 * 128.0;

/// `StandHeight`: the height things stand at on a tile of the camera's floor.
pub type StandHeight<'a> = &'a mut dyn FnMut(i32, i32) -> f64;

impl CardCamera {
    pub fn new(x: f64, z: f64, floor: i32, y: f64, zoom: f64) -> CardCamera {
        CardCamera { x, z, floor, y, zoom }
    }

    /// The 3D map's own camera for this view at `angle`: the point on the ground's level 0 it looks at, `x, z` tiles
    /// as its URL names them, and its zoom, for a view `h` px high of the same pixels as a card `card_h` px high.
    pub fn map_view(&self, angle: &CardAngle, card_h: i32, h: i32) -> [f64; 3] {
        // Back along the view to Y 0: x3, z3 move by y / sin(pitch) * cos(pitch) toward the camera's foot.
        let t = self.y / angle.sin_pitch() * angle.cos_pitch() / 128.0;
        [self.x + t * angle.sin_yaw(), self.z - t * angle.cos_yaw(), self.zoom * f64::from(h) / f64::from(card_h)]
    }

    /// The camera on a crowd (`players`, `x, z` pairs floor-local, of floor `floor`), its busiest part the tiles within
    /// [`CROWD_REACH`] of `cx, cz` or, with none there, of its busiest 8-tile square: centred on it (on `cx, cz` or
    /// that square where it is too wide to show whole), standing at `stand_y` there, as close as shows all but its
    /// strays at every one of `angles`, for a card `w` by `h` px, between [`MIN_PX_PER_TILE`] and
    /// [`MAX_PX_PER_TILE`]. With no one, at `cx, cz` at the farthest.
    #[allow(clippy::too_many_arguments)]
    pub fn of_crowd(
        players: &[i64],
        floor: i32,
        cx: f64,
        cz: f64,
        angles: &[CardAngle],
        w: i32,
        h: i32,
        stand_y: StandHeight<'_>,
    ) -> CardCamera {
        let mut input: Vec<[i64; 2]> = Vec::new();
        let mut i = 0;
        while i + 1 < players.len() {
            input.push([players[i], players[i + 1]]);
            i += 2;
        }
        let h = f64::from(h);
        if input.is_empty() {
            return CardCamera::new(cx, cz, floor, stand_y(cx.floor() as i32, cz.floor() as i32), h / MIN_PX_PER_TILE);
        }
        let mut fx = cx;
        let mut fz = cz;
        let mut crowd = around(&input, cx, cz);
        if crowd.is_empty() {
            let mut cells: HashMap<i64, i32> = HashMap::new();
            for p in &input {
                *cells.entry(((p[0] >> 3) << 32) | (p[1] >> 3)).or_insert(0) += 1;
            }
            let mut best: i64 = 0;
            let mut most = -1;
            // The busiest, the least key on a tie: the same whatever the map's order.
            for &k in cells.keys() {
                let mut n = 0;
                for dx in -1i64..=1 {
                    for dz in -1i64..=1 {
                        let c =
                            cells.get(&((((k >> 32).wrapping_add(dx)) << 32) | ((k & 0xffff_ffff).wrapping_add(dz))));
                        n += c.copied().unwrap_or(0);
                    }
                }
                if n > most || (n == most && k < best) {
                    most = n;
                    best = k;
                }
            }
            fx = ((best >> 32) * 8 + 4) as f64;
            fz = ((best & 0xffff_ffff) * 8 + 4) as f64;
            crowd = around(&input, fx, fz);
        }
        let mut xs: Vec<f64> = crowd.iter().map(|p| p[0] as f64).collect();
        let mut zs: Vec<f64> = crowd.iter().map(|p| p[1] as f64).collect();
        xs.sort_by(f64::total_cmp);
        zs.sort_by(f64::total_cmp);
        let x0 = quantile(&xs, STRAYS) - MARGIN;
        let x1 = quantile(&xs, 1.0 - STRAYS) + 1.0 + MARGIN;
        let z0 = quantile(&zs, STRAYS) - MARGIN;
        let z1 = quantile(&zs, 1.0 - STRAYS) + 1.0 + MARGIN;
        let mut mx = (x0 + x1) / 2.0;
        let mut mz = (z0 + z1) / 2.0;
        // The view's height in tiles: the box's corners round its middle at each angle, the tallest or the widest at
        // the card's shape, with room above for the sprites.
        let mut zoom: f64 = 0.0;
        for a in angles {
            let mut half_u: f64 = 0.0;
            let mut half_v: f64 = 0.0;
            for c in [[x0, z0], [x1, z0], [x0, z1], [x1, z1]] {
                let dx = -(c[0] - mx);
                let dz = c[1] - mz;
                half_u = half_u.max((dx * a.cos_yaw() - dz * a.sin_yaw()).abs());
                half_v = half_v.max((-dx * a.sin_pitch() * a.sin_yaw() - dz * a.sin_pitch() * a.cos_yaw()).abs());
            }
            zoom = zoom.max((2.0 * half_v + HEADROOM_UNITS / 128.0).max(2.0 * half_u * h / f64::from(w)));
        }
        if zoom > h / MIN_PX_PER_TILE {
            // Too wide to show whole: centred on the crowd's busiest part rather than between its ends.
            mx = fx;
            mz = fz;
        }
        let zoom = zoom.clamp(h / MAX_PX_PER_TILE, h / MIN_PX_PER_TILE);
        CardCamera::new(mx, mz, floor, stand_y(mx.floor() as i32, mz.floor() as i32), zoom)
    }
}

fn around(input: &[[i64; 2]], cx: f64, cz: f64) -> Vec<[i64; 2]> {
    input
        .iter()
        .filter(|p| {
            (p[0] as f64 - cx).abs() <= f64::from(CROWD_REACH) && (p[1] as f64 - cz).abs() <= f64::from(CROWD_REACH)
        })
        .copied()
        .collect()
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let last = sorted.len() as i64 - 1;
    sorted[number::round(q * last as f64).clamp(0, last) as usize]
}
