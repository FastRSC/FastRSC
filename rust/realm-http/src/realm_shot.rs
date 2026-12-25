//! `RealmShot`: the part of a realm's ground floor its 3D card's crowd is found in ([`crate::realm_card3d`]):
//! one of its busiest places, the next at each shot, the same for every viewer; while no one is about, a spot of its
//! land at random each shot ([`Land`]), or its [`fallback`] without a floor image to tell land from void. The places are
//! found again at each shot from where every player stands then, so a shot never opens on a place its players have
//! left, and a shot's place never moves within it. The places are taken in turn, passing over one within [`APART`]
//! tiles of the place just shown.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, WIDTH};
use fastrsc_java::{SplittableRandom, number};
use fastrsc_map::view_scope::hidden_tile;

use crate::card3d::card_camera::{HEADROOM_UNITS, MIN_PX_PER_TILE};
use crate::card3d::card_encoder;
use crate::realm_cards::HEIGHT;

/// Half the box's side, tiles: the ground the card's camera shows at its farthest ([`MIN_PX_PER_TILE`]), its height on
/// the ground at the lowest pitch, 45 degrees; the camera gathers its crowd from within it (`CardCamera.CROWD_REACH`).
pub static HALF: LazyLock<i32> =
    LazyLock::new(|| (f64::from(HEIGHT) / MIN_PX_PER_TILE / (std::f64::consts::PI / 4.0).sin() / 2.0).ceil() as i32);
/// Tiles round a place its players are counted in: the radius the camera shows at every angle at its farthest, half
/// its height less the room it keeps above.
pub const REACH: i32 = ((HEIGHT as f64 / MIN_PX_PER_TILE - HEADROOM_UNITS / 128.0) / 2.0) as i32;
pub const MAX_SPOTS: i32 = 4;
pub const APART: i32 = 64;
/// The floor below ground (dungeons, mines), the last.
pub const UNDERGROUND: i32 = 3;

/// Where a realm's card looks while no one is about: shares of the ground floor's width and height, west to east
/// mirrored.
#[derive(Clone, Copy)]
struct Share {
    x: f64,
    y: f64,
}

const OTHER: Share = Share { x: 0.8, y: 0.6 };

fn view(realm: &str) -> Share {
    match realm {
        "radium" => Share { x: 0.84, y: 0.62 },
        "kimchi" => Share { x: 0.72, y: 0.58 },
        _ => OTHER,
    }
}

/// A busy place: its centre tile (z absolute: on the ground floor, or the underground's) and its players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotspot {
    pub x: i64,
    pub z: i64,
    pub players: i32,
}

/// How much of a random spot's view must be land, and how many spots are tried for one.
pub const LAND_SHARE: f64 = 0.6;
pub const TRIES: i32 = 64;
/// Every how many tiles a view's land is sampled.
const SAMPLE: i64 = 4;
/// How many spots of land at random a shot offers after its busy places.
pub const WANDERS: i32 = 8;

/// A place a shot may show: the busy place it is on, none for a spot of land or the fallback, and its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub spot: Option<Hotspot>,
    pub bounds: [i64; 4],
}

struct State {
    random: SplittableRandom,
    shot: i64,
    shown: Option<Hotspot>,
    bounds: [i64; 4],
}

pub struct RealmShot {
    fallback: [i64; 4],
    land: Option<Land>,
    /// Java's monitor: every method that reads or moves the shot holds it.
    state: Mutex<State>,
}

impl RealmShot {
    /// `new RealmShot(realm)`: no land, a generator of its own.
    pub fn of(realm: &str) -> RealmShot {
        RealmShot::new(realm, None, SplittableRandom::new_default())
    }

    pub fn new(realm: &str, land: Option<Land>, random: SplittableRandom) -> RealmShot {
        RealmShot {
            fallback: fallback(realm),
            land,
            state: Mutex::new(State { random, shot: i64::MIN, shown: None, bounds: [0; 4] }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The box of shot `shot` (the card's crowd's number) as `x0, z0, x1, z1`, both corners in: the place it falls on
    /// among those found in `at` (`x, z` pairs, z absolute), or the fallback.
    pub fn bounds(&self, shot: i64, at: &[i64]) -> [i64; 4] {
        let mut s = self.lock();
        if shot == s.shot {
            return s.bounds;
        }
        let first = self.choices_in(&mut s, shot, at)[0];
        take_in(&mut s, shot, first)
    }

    /// The places shot `shot` may show, in the order it would take them, its players at `at` as [`RealmShot::bounds`]
    /// takes them: its busy places from the one its turn falls on, those within [`APART`] tiles of the place last
    /// shown after the rest; then up to [`WANDERS`] spots of land at random; then the fallback. [`RealmShot::take`]
    /// makes one of them the shot's.
    pub fn choices(&self, shot: i64, at: &[i64]) -> Vec<Choice> {
        let mut s = self.lock();
        self.choices_in(&mut s, shot, at)
    }

    fn choices_in(&self, s: &mut State, shot: i64, at: &[i64]) -> Vec<Choice> {
        let spots = hotspots(at, FLOOR_HEIGHT, REACH, MAX_SPOTS, APART);
        let mut apart = Vec::new();
        let mut close = Vec::new();
        let first = if spots.is_empty() { 0 } else { shot.rem_euclid(spots.len() as i64) as usize };
        for i in 0..spots.len() {
            let h = spots[(first + i) % spots.len()];
            let far = s.shown.is_none_or(|w| (h.x - w.x).abs().max((h.z - w.z).abs()) >= i64::from(APART));
            (if far { &mut apart } else { &mut close }).push(Choice { spot: Some(h), bounds: around(h.x, h.z) });
        }
        let mut out = apart;
        out.extend(close);
        if let Some(land) = &self.land {
            for _ in 0..WANDERS {
                if let Some(w) = wander(&mut s.random, land) {
                    out.push(Choice { spot: None, bounds: w });
                }
            }
        }
        out.push(Choice { spot: None, bounds: self.fallback });
        out
    }

    /// Makes `c` shot `shot`'s place, held through the shot; the next passes over places near it.
    pub fn take(&self, shot: i64, c: Choice) -> [i64; 4] {
        take_in(&mut self.lock(), shot, c)
    }
}

fn take_in(s: &mut State, shot: i64, c: Choice) -> [i64; 4] {
    s.shot = shot;
    s.shown = c.spot;
    s.bounds = c.bounds;
    s.bounds
}

/// The box around a land tile at random at least [`LAND_SHARE`] land, the whole box on the floor, its middle not a tile
/// the public is sent nothing on (`PublicScope.hiddenTile`); none when [`TRIES`] tiles find none.
fn wander(random: &mut SplittableRandom, land: &Land) -> Option<[i64; 4]> {
    for _ in 0..TRIES {
        let x = i64::from(random.next_int_bound(WIDTH));
        let z = i64::from(random.next_int_bound(FLOOR_HEIGHT));
        let b = around(x, z);
        let cx = (b[0] + b[2]) / 2;
        let cz = (b[1] + b[3]) / 2;
        if land.at(x, z) && !hidden_tile(cx, cz) && land.share(b) >= LAND_SHARE {
            return Some(b);
        }
    }
    None
}

/// Which ground-floor tiles are land: those whose centre pixel in the realm's public terrain image differs from the
/// image's commonest colour, the sea and the void around the world.
pub struct Land {
    land: Vec<bool>,
}

impl Land {
    /// `IllegalArgumentException`'s message for a map not of the floor.
    pub fn new(land: Vec<bool>) -> Result<Land, String> {
        if land.len() != (WIDTH * FLOOR_HEIGHT) as usize {
            return Err(format!("a land map is {WIDTH} by {FLOOR_HEIGHT}"));
        }
        Ok(Land { land })
    }

    /// The land of the terrain image at `png`, drawn as the 2D map draws it (tile x from the image's right, z from its
    /// top, the image's own pixels a tile); none for an image that cannot be read or is not of the floor.
    pub fn of(png: &Path) -> Option<Land> {
        let (w, h, pixels) = card_encoder::read_png_argb(png)?;
        let (width, floor) = (WIDTH as usize, FLOOR_HEIGHT as usize);
        if w % width != 0 || w / width * floor != h {
            return None;
        }
        let px = w / width;
        let mut centres = vec![0u32; width * floor];
        // `HashMap.merge` counts, then the entry with the most: the first in the map's order on a tie.
        let mut counts: fastrsc_java::HashMap<i32, i32> = fastrsc_java::HashMap::new();
        for z in 0..floor {
            for x in 0..width {
                let ix = (width - 1 - x) * px + px / 2;
                let iy = z * px + px / 2;
                let c = pixels[iy * w + ix];
                centres[z * width + x] = c;
                counts.merge(c as i32, 1, |a, b| Some(*a + b));
            }
        }
        let mut sea: Option<(i32, i32)> = None;
        for (&k, &n) in counts.iter() {
            if sea.is_none_or(|(_, most)| n > most) {
                sea = Some((k, n));
            }
        }
        let sea = sea?.0 as u32;
        Some(Land { land: centres.iter().map(|&c| c != sea).collect() })
    }

    pub fn at(&self, x: i64, z: i64) -> bool {
        x >= 0
            && z >= 0
            && x < i64::from(WIDTH)
            && z < i64::from(FLOOR_HEIGHT)
            && self.land[(z * i64::from(WIDTH) + x) as usize]
    }

    /// The share of `bounds`' tiles that are land, sampled every [`SAMPLE`] tiles.
    pub fn share(&self, bounds: [i64; 4]) -> f64 {
        let mut n = 0;
        let mut inside = 0;
        let mut z = bounds[1];
        while z <= bounds[3] {
            let mut x = bounds[0];
            while x <= bounds[2] {
                n += 1;
                if self.at(x, z) {
                    inside += 1;
                }
                x += SAMPLE;
            }
            z += SAMPLE;
        }
        if n == 0 { 0.0 } else { f64::from(inside) / f64::from(n) }
    }
}

/// The box around tile `x, z` (z absolute), [`HALF`] tiles each way: centred on it, or moved in just enough to keep
/// inside its floor where it lies near an edge.
pub fn around(x: i64, z: i64) -> [i64; 4] {
    let half = i64::from(*HALF);
    let fh = i64::from(FLOOR_HEIGHT);
    let base = z.div_euclid(fh) * fh;
    let cx = x.clamp(half, i64::from(WIDTH) - 1 - half);
    let cz = base + (z - base).clamp(half, fh - 1 - half);
    [cx - half, cz - half, cx + half, cz + half]
}

/// The box of the realm's fallback view, its shares turned into a tile as the 2D map places one (live-map-web
/// coords.ts, a tile's centre at `lat = z + 0.5`, `lng = width - x - 0.5`).
pub fn fallback(realm: &str) -> [i64; 4] {
    let s = view(realm);
    around(number::round(f64::from(WIDTH) * (1.0 - s.x) - 0.5), number::round(f64::from(FLOOR_HEIGHT) * s.y - 0.5))
}

/// The busiest places of the players at `at` (`x, z` pairs, z absolute), on the ground floor (the upper floors folded
/// onto it) or the underground, each place on its own floor: each player scored by the players within `reach` tiles of
/// it, the best taken first and any whose place is within `apart` tiles of one taken passed over; at most `max`. A
/// place is the middle of the players within `reach` of its player, or where that is a tile the public is sent nothing
/// on, its player's own tile: always among its players, never in the hidden area or the wilderness.
pub fn hotspots(at: &[i64], floor_height: i32, reach: i32, max: i32, apart: i32) -> Vec<Hotspot> {
    let n = at.len() / 2;
    let fh = i64::from(floor_height);
    let r = i64::from(reach);
    let mut xs = vec![0i64; n];
    let mut zs = vec![0i64; n];
    let mut cells: HashMap<i64, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let base = if at[2 * i + 1] >= i64::from(UNDERGROUND) * fh { i64::from(UNDERGROUND) * fh } else { 0 };
        xs[i] = at[2 * i];
        zs[i] = base + at[2 * i + 1] % fh;
        cells.entry(cell(xs[i].div_euclid(r), zs[i].div_euclid(r))).or_default().push(i);
    }
    let r2 = r * r;
    let mut near: Vec<Vec<usize>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut mine = Vec::new();
        let cx = xs[i].div_euclid(r);
        let cz = zs[i].div_euclid(r);
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &j in cells.get(&cell(cx + dx, cz + dz)).map_or(&[][..], Vec::as_slice) {
                    let ex = xs[j] - xs[i];
                    let ez = zs[j] - zs[i];
                    if ex * ex + ez * ez <= r2 {
                        mine.push(j);
                    }
                }
            }
        }
        near.push(mine);
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| (near[b].len().cmp(&near[a].len())).then(xs[a].cmp(&xs[b])).then(zs[a].cmp(&zs[b])));
    let mut out: Vec<Hotspot> = Vec::new();
    for i in order {
        if out.len() as i32 >= max {
            break;
        }
        let (mut sx, mut sz) = (0i64, 0i64);
        for &j in &near[i] {
            sx += xs[j];
            sz += zs[j];
        }
        let k = near[i].len() as i32;
        let mut x = number::round(sx as f64 / f64::from(k));
        let mut z = number::round(sz as f64 / f64::from(k));
        if hidden_tile(x, z) {
            x = xs[i];
            z = zs[i];
        }
        if out.iter().any(|o| (o.x - x).abs().max((o.z - z).abs()) < i64::from(apart)) {
            continue;
        }
        out.push(Hotspot { x, z, players: k });
    }
    out
}

fn cell(cx: i64, cz: i64) -> i64 {
    (cx << 32) ^ (cz & 0xffff_ffff)
}
