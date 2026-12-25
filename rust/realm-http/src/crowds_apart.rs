//! `CrowdsApart`: the places the realms' cards show in one frame, kept apart: no two near each other ([`near`]). The
//! realms pick in turn, each the first of its places, in its own order, not near one picked before it; a realm all of
//! whose places are near takes the one farthest from those picked. A pure function of the realms' places, so every
//! realm's frame of a crowd shows the same pair.

use fastrsc_game_data::world::collision_map::FLOOR_HEIGHT;

/// A sector's tiles: a card draws the 3 by 3 sectors round its camera's (`RealmScene.SPAN`).
pub const SECTOR: i64 = 48;

/// How many sectors apart two cameras' sectors must be, east-west or north-south: their 3 by 3 windows do not overlap
/// and at least a sector lies between them.
pub const SECTORS_APART: i64 = 4;

/// Whether cameras at tiles `a` and `b` (`x, z`, z absolute) are near: their sectors fewer than [`SECTORS_APART`]
/// apart both ways, whatever their floors, a place under or over another being near it too.
pub fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (sector(a[0]) - sector(b[0])).abs() < SECTORS_APART
        && (sector(local(a[1])) - sector(local(b[1]))).abs() < SECTORS_APART
}

/// `(long) Math.floor(tile)`, saturating as Java's cast does.
fn floor_long(v: f64) -> i64 {
    v.floor() as i64
}

fn sector(tile: f64) -> i64 {
    floor_long(tile).div_euclid(SECTOR)
}

fn local(z: f64) -> f64 {
    let floor = i64::from(FLOOR_HEIGHT);
    z - (floor_long(z).div_euclid(floor) as f64) * floor as f64
}

/// Each realm's pick among its `places` (per realm, in the order it picks, its places in its own order of preference,
/// each a camera's tile `x, z`), as an index into its places: the first not near a pick made before it, or else the
/// one farthest from those. A realm with no places picks -1.
pub fn pick(places: &[Vec<[f64; 2]>]) -> Vec<i32> {
    let mut out = Vec::with_capacity(places.len());
    let mut taken: Vec<[f64; 2]> = Vec::new();
    for mine in places {
        let mut best: i32 = -1;
        let mut farthest = -1.0;
        for (i, &p) in mine.iter().enumerate() {
            let i = i32::try_from(i).expect("a realm's places fit an int");
            if !taken.iter().any(|&t| near(p, t)) {
                best = i;
                break;
            }
            let mut d = f64::MAX;
            for t in &taken {
                d = java_min(d, java_max((p[0] - t[0]).abs(), (local(p[1]) - local(t[1])).abs()));
            }
            if d > farthest {
                farthest = d;
                best = i;
            }
        }
        out.push(best);
        if best >= 0 {
            taken.push(mine[best as usize]);
        }
    }
    out
}

/// `Math.min`: NaN when either is.
fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// `Math.max`: NaN when either is.
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
