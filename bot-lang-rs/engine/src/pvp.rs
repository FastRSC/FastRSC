//! What `bot.players`' filters read of a realm's map, made once a realm: the Wilderness's levels, the lines of fire
//! across it, and the map's components.

use crate::walker::engage;
use crate::walker::{Map, Walk};

/// The widest radius a line of fire is asked of: a ranged attack's (`engage::LINE_REACH`).
pub const FIRE_REACH: u32 = engage::LINE_REACH;

/// The x the Wilderness ends before, the rows of each floor it spans, and a floor's rows (`wild_level`).
const WILD_X: u32 = 336;
const WILD_ROWS: u32 = 427;
const FLOOR: u32 = 944;

/// `Point.wildernessLevel` (Point.java:372-381): 2203 less the tile's y as the ground floor's, the floor
/// `Formulae.getHeight` gives (y / 944) taken off; none from x 336 east, else one more each 6 rows of it.
#[inline]
pub fn wild_level(x: u16, y: u16) -> u8 {
    let floor = y as i32 / FLOOR as i32;
    let wild = 2203 - (y as i32 + (1776 - FLOOR as i32 * floor));
    if x as u32 >= WILD_X || wild <= 0 { 0 } else { (1 + wild / 6) as u8 }
}

/// How far a shot reaches: within a radius by truncated pythagoras (`Point.withinRange`, Point.java:210-217), or
/// within it on each axis (`Entity.withinRange`, Entity.java:62-66).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Within(u32),
    Square(u32),
}

impl Reach {
    /// Whether a tile `(dx, dy)` away is within it.
    #[inline]
    fn holds(self, dx: i32, dy: i32) -> bool {
        match self {
            Reach::Within(r) => {
                let r = r.min(FIRE_REACH) as i32;
                dx * dx + dy * dy < (r + 1) * (r + 1)
            }
            Reach::Square(r) => {
                let r = r.min(FIRE_REACH - 1) as i32;
                dx.abs() <= r && dy.abs() <= r
            }
        }
    }
}

/// The bows (RangeUtils.java:33-41), of them the short bows (RangeUtils.java:43-44), and the crossbows
/// (RangeUtils.java:42), by item id.
const BOWS: [u16; 13] = [188, 189, 648, 649, 650, 651, 652, 653, 654, 655, 656, 657, 1454];
const SHORT_BOWS: [u16; 6] = [189, 649, 651, 653, 655, 657];
const CROSSBOWS: [u16; 3] = [59, 60, 1453];
/// The throwing weapons (`Formulae.throwingIDs`, Formulae.java:38-51), and of them the darts (RangeUtils.java:92-105).
const THROWING: [u16; 38] = [
    827, 1013, 1015, 1024, 1068, 1069, 1070, 1075, 1076, 1077, 1078, 1079, 1080, 1081, 1088, 1089, 1090, 1091, 1092,
    1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129, 1130, 1131, 1132, 1133, 1134, 1135, 1136, 1137, 1138, 1139, 1140,
];
const DARTS: [u16; 12] = [1013, 1015, 1024, 1068, 1069, 1070, 1122, 1123, 1124, 1125, 1126, 1127];

/// How far a ranged attack with the weapons worn, `worn` in the order the server looks them over, reaches: a bow's
/// or a crossbow's first (`Player.getRangeEquip`, Player.java:1426-1449), 4 tiles by truncated pythagoras for a short
/// bow or a crossbow and 5 for another (`getProjectileRadius`, Player.java:3916-3921; AttackHandler.java:138-140 walks
/// to it, RangeEvent.java:85-88 shoots within it); else a throwing weapon's (`getThrowingEquip`,
/// Player.java:1451-1471), 3 tiles each axis, 4 for a dart (ThrowingEvent.java:64-72). None for neither.
pub fn weapon_reach(worn: impl Iterator<Item = u16> + Clone) -> Option<Reach> {
    if let Some(id) = worn.clone().find(|i| BOWS.contains(i) || CROSSBOWS.contains(i)) {
        let short = SHORT_BOWS.contains(&id) || CROSSBOWS.contains(&id);
        return Some(Reach::Within(if short { 4 } else { 5 }));
    }
    let id = worn.into_iter().find(|i| THROWING.contains(i))?;
    Some(Reach::Square(if DARTS.contains(&id) { 4 } else { 3 }))
}

/// A spell's reach at a mob: 4 tiles by truncated pythagoras (SpellHandler.java:1378 walks to it, 1380 casts on its
/// line).
pub const SPELL_REACH: Reach = Reach::Within(4);

/// The most a ranged attack at the bot reaches, whatever the attacker wields: a long bow's.
pub const RANGE_REACH_MOST: Reach = Reach::Within(FIRE_REACH);

/// The side of a tile's square of lines (`Lines`).
const SIDE: i32 = 2 * FIRE_REACH as i32 + 1;

/// Per tile of the Wilderness, each floor's (x below 336, a floor's rows below 427), the lines of fire from it: a bit
/// for each tile of the square of `FIRE_REACH` round it within that by truncated pythagoras whose projectile's line
/// from it passes (`engage::line`, PathValidation.checkPath, PathValidation.java:35-70). From elsewhere the line is
/// walked. Of `Reach::Square`, a radius below `FIRE_REACH` alone: its square lies within the table's.
pub struct Lines {
    floors: u32,
    bits: Vec<u128>,
}

impl Lines {
    pub fn new(walk: &dyn Walk, w: &Map) -> Lines {
        let floors = w.height.div_ceil(FLOOR);
        let mut bits = vec![0u128; (floors * WILD_ROWS * WILD_X) as usize];
        for floor in 0..floors {
            for row in 0..WILD_ROWS {
                let y = floor * FLOOR + row;
                if y >= w.height {
                    continue;
                }
                for x in 0..WILD_X.min(w.width) {
                    bits[((floor * WILD_ROWS + row) * WILD_X + x) as usize] = walk.fire_lines(x, y, FIRE_REACH);
                }
            }
        }
        Lines { floors, bits }
    }

    #[inline]
    fn slot(&self, x: u16, y: u16) -> Option<usize> {
        let (floor, row) = (y as u32 / FLOOR, y as u32 % FLOOR);
        ((x as u32) < WILD_X && row < WILD_ROWS && floor < self.floors)
            .then_some(((floor * WILD_ROWS + row) * WILD_X + x as u32) as usize)
    }

    /// Whether a shot that reaches `reach` from `(fx, fy)` hits `(tx, ty)`: within its reach and on a line of fire;
    /// and whether the line was walked, from a tile the table does not hold.
    #[inline]
    pub fn fire(&self, w: &dyn Walk, reach: Reach, fx: u16, fy: u16, tx: u16, ty: u16) -> (bool, bool) {
        let (dx, dy) = (tx as i32 - fx as i32, ty as i32 - fy as i32);
        if !reach.holds(dx, dy) {
            return (false, false);
        }
        match self.slot(fx, fy) {
            Some(s) => {
                let r = FIRE_REACH as i32;
                (self.bits[s] >> ((dy + r) * SIDE + dx + r) & 1 != 0, false)
            }
            None => (w.line(fx as u32, fy as u32, tx as u32, ty as u32), true),
        }
    }

    /// The bytes it takes.
    pub fn bytes(&self) -> usize {
        self.bits.len() * size_of::<u128>()
    }
}

/// The map's components as its collision map labels them (`Walk::map_components`): through the doors
/// and gates that open with a click, no other door, ladder or crossing. Per walking component, its map component.
pub struct Components {
    of: Vec<u16>,
}

impl Components {
    pub fn new(w: &dyn Walk) -> Components {
        Components { of: w.map_components() }
    }

    /// Whether tiles `a` and `b` lie in one map component; neither does where it has no walking component, or is fully
    /// blocked.
    #[inline]
    pub fn same(&self, w: &dyn Walk, map: &Map, a: (u16, u16), b: (u16, u16)) -> bool {
        let (Some(ca), Some(cb)) =
            (w.component(map.tile(a.0 as u32, a.1 as u32)), w.component(map.tile(b.0 as u32, b.1 as u32)))
        else {
            return false;
        };
        self.of[ca as usize] != u16::MAX && self.of[ca as usize] == self.of[cb as usize]
    }

    /// The bytes it takes.
    pub fn bytes(&self) -> usize {
        self.of.len() * size_of::<u16>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Point.wildernessLevel (Point.java:372-381) at the Wilderness's edges: level 1 from the ground floor's row 426
    /// north, none east of x 335; each floor alike.
    #[test]
    fn the_wilderness_levels_are_the_servers() {
        assert_eq!(wild_level(200, 427), 0);
        assert_eq!(wild_level(200, 426), 1);
        assert_eq!(wild_level(200, 421), 2);
        assert_eq!(wild_level(200, 422), 1);
        assert_eq!(wild_level(335, 100), 55, "1 + (2203 - 1876) / 6");
        assert_eq!(wild_level(336, 100), 0);
        assert_eq!(wild_level(200, 0), 72);
        assert_eq!(wild_level(200, 944 + 426), 1);
        assert_eq!(wild_level(200, 944 + 427), 0);
        assert_eq!(wild_level(200, 3 * 944 + 100), wild_level(200, 100));
    }

    /// The table's lines are the walked lines (`engage::line`, PathValidation.java:35-70), and a reach's radius its
    /// rule's: on a map of projectile planes blocked at random, from every tile of the Wilderness's x and past it.
    #[test]
    #[cfg(feature = "native-walker")]
    fn the_tables_lines_of_fire_are_the_walked_lines() {
        let (w, h) = (400u32, 40u32);
        let n = (w * h) as usize;
        let mut steps = vec![0u8; n];
        let mut seed = 11u64;
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut fire = vec![0u8; n];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                for d in 0..8 {
                    let (nx, ny) = (x + crate::walker::world::DX[d], y + crate::walker::world::DY[d]);
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                        let t = (y as u32 * w + x as u32) as usize;
                        steps[t] |= 1 << d;
                        if rand() % 6 != 0 {
                            fire[t] |= 1 << d;
                        }
                    }
                }
            }
        }
        let input = bot_inputs::Input {
            width: w,
            height: h,
            floor_height: h,
            steps: steps.clone(),
            reach: [steps.clone(), fire, steps].concat(),
            mask: vec![0; n],
            loc_mask: vec![0; n],
            ..Default::default()
        };
        let world = walk::World::load(input, 16);
        let native = crate::walker::native::Native::new(&world);
        let lines = Lines::new(&native, &native.map());
        let mut tested = 0;
        for fy in 0..h as i32 {
            for fx in (300..380).step_by(3) {
                for dy in -6..=6 {
                    for dx in -6..=6 {
                        let (tx, ty) = (fx + dx, fy + dy);
                        if tx < 0 || ty < 0 || tx >= w as i32 || ty >= h as i32 {
                            continue;
                        }
                        let (f, t) = ((fx as u16, fy as u16), (tx as u16, ty as u16));
                        let line = walk::engage::line(&world, f.0 as u32, f.1 as u32, t.0 as u32, t.1 as u32);
                        for r in 0..=FIRE_REACH {
                            let (hit, walked) = lines.fire(&native, Reach::Within(r), f.0, f.1, t.0, t.1);
                            let within = walk::engage::pythagoras(f.0 as u32, f.1 as u32, t.0 as u32, t.1 as u32) <= r;
                            assert_eq!(hit, within && line, "{f:?} to {t:?} within {r}");
                            assert_eq!(walked, within && fx >= 336, "{f:?}: walked past the Wilderness alone");
                            if r < FIRE_REACH {
                                let (hit, _) = lines.fire(&native, Reach::Square(r), f.0, f.1, t.0, t.1);
                                assert_eq!(
                                    hit,
                                    dx.abs().max(dy.abs()) <= r as i32 && line,
                                    "{f:?} to {t:?} square {r}"
                                );
                            }
                            tested += 1;
                        }
                    }
                }
            }
        }
        assert!(tested > 100_000, "{tested}");
    }

    /// getProjectileRadius (Player.java:3916-3921), ThrowingEvent's canReach (ThrowingEvent.java:64-72).
    #[test]
    fn a_weapons_reach_is_the_servers() {
        assert_eq!(weapon_reach([188].into_iter()), Some(Reach::Within(5)), "a longbow");
        assert_eq!(weapon_reach([189].into_iter()), Some(Reach::Within(4)), "a shortbow");
        assert_eq!(weapon_reach([60].into_iter()), Some(Reach::Within(4)), "a crossbow");
        assert_eq!(weapon_reach([1454].into_iter()), Some(Reach::Within(5)), "a dragon longbow");
        assert_eq!(weapon_reach([1013].into_iter()), Some(Reach::Square(4)), "a bronze dart");
        assert_eq!(weapon_reach([1076].into_iter()), Some(Reach::Square(3)), "a bronze throwing knife");
        assert_eq!(weapon_reach([1092].into_iter()), Some(Reach::Square(3)), "a rune spear");
        assert_eq!(weapon_reach([1013, 654].into_iter()), Some(Reach::Within(5)), "a bow before a throwing weapon");
        assert_eq!(weapon_reach([81, 1].into_iter()), None, "no ranged weapon");
    }

    #[test]
    fn a_reach_within_is_truncated_pythagoras_and_a_square_each_axis() {
        assert!(Reach::Within(5).holds(3, 4));
        assert!(Reach::Within(5).holds(5, 0));
        assert!(Reach::Within(5).holds(4, 4), "5.66 truncated is 5");
        assert!(Reach::Within(5).holds(5, 3) && !Reach::Within(5).holds(5, 4));
        assert!(Reach::Within(4).holds(3, 3));
        assert!(!Reach::Within(4).holds(4, 3));
        assert!(Reach::Square(3).holds(3, 3));
        assert!(!Reach::Square(3).holds(4, 0));
        assert!(Reach::Within(9).holds(5, 0) && !Reach::Within(9).holds(6, 0), "past the reach, a ranged attack's");
    }
}
