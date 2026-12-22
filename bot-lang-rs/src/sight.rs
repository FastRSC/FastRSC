//! What an NPC sees, as the game decides it for a thief: `npc.sees` and `bot.seenBy`, for a host to answer them with.

use crate::api::{SIGHT_TEST, SIGHT_WALK};

/// The collision flag that stops sight: a tile a type-1 scenery fills (World.java:523-524) or whose ground overlay is
/// solid (WorldLoader.java:384-388); a wall, a diagonal one too, does not.
pub const SIGHT_BLOCK: u8 = 64;

/// The largest coordinate a tile has: a walk packet's u16.
pub const MAX_COORD: f64 = 65_535.0;

/// Whether an NPC on `from` sees a thief on `to`, as the game decides it (Thieving.java:520-549): a step at a time
/// toward the tile, 11 at most, stopped by a tile `blocked` says stops sight. Its steps are the game's, quirk and all:
/// from the east it never gets onto the tile's column, so it sees once its 11 steps are taken.
pub fn can_be_seen(blocked: impl Fn(i32, i32) -> bool, from: (i32, i32), to: (i32, i32)) -> bool {
    let (mut x, mut y) = from;
    let (tx, ty) = to;
    for _ in 0..=10 {
        if y < ty {
            y += 1;
        }
        if y > ty {
            y -= 1;
        }
        if x >= tx {
            x -= 1;
        }
        if x <= tx {
            x += 1;
        }
        if blocked(x, y) {
            return false;
        }
        if x == tx && y == ty {
            return true;
        }
    }
    true
}

/// A tile as `bot.seenBy` takes it: whole numbers from 0 to `MAX_COORD`; None for anything else, which no NPC sees.
pub fn tile(x: f64, y: f64) -> Option<(i32, i32)> {
    let ok = |c: f64| c.fract() == 0.0 && (0.0..=MAX_COORD).contains(&c);
    (ok(x) && ok(y)).then_some((x as i32, y as i32))
}

/// `bot.seenBy`'s answers, one a tile into `out`, in order: whether one of `watchers` (the NPCs in view a group of its
/// options keeps, in the view's order, each with the most tiles off it sees from: the largest range of the groups that
/// keep it, NaN for none, infinity for any distance) within that many tiles of it, the larger axis, sees it; a tile
/// that is None, no NPC. A tile stops at the first watcher that sees it. Returns its work in units, from `spent`, the
/// work before it: `SIGHT_TEST` for each tile and watcher tested for range, and `SIGHT_WALK` more for each sight walk
/// from one within it. Past `left` it stops before the next tile, the rest unanswered: the tick faults on what it
/// charges.
pub fn seen_by(
    watchers: &[(i32, i32, f64)],
    tiles: impl IntoIterator<Item = Option<(i32, i32)>>,
    blocked: impl Fn(i32, i32) -> bool + Copy,
    spent: u32,
    left: u32,
    mut out: impl FnMut(bool),
) -> u32 {
    let mut units = spent;
    for t in tiles {
        if units > left {
            break;
        }
        let mut seen = false;
        if let Some(to) = t {
            for &(wx, wy, range) in watchers {
                units += SIGHT_TEST;
                let far = (wx - to.0).abs().max((wy - to.1).abs());
                if range.is_nan() || far as f64 > range {
                    continue;
                }
                units += SIGHT_WALK;
                if can_be_seen(blocked, (wx, wy), to) {
                    seen = true;
                    break;
                }
            }
        }
        out(seen);
    }
    units
}

/// Whether an NPC on `at`, watching from `range`, could see a tile within `bounds` (the least x and y, then the most, of
/// the tiles asked): within its range of them, the larger axis. One that cannot changes no answer (`seen_by` walks from
/// it to none of the tiles), wherever it stands.
pub fn may_see(at: (i32, i32), range: f64, bounds: (i32, i32, i32, i32)) -> bool {
    let dx = (bounds.0 - at.0).max(at.0 - bounds.2).max(0);
    let dy = (bounds.1 - at.1).max(at.1 - bounds.3).max(0);
    !range.is_nan() && dx.max(dy) as f64 <= range
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sight check over these sight-blocked tiles, every other tile open.
    fn over(blocks: &[(i32, i32)]) -> impl Fn(i32, i32) -> bool + Copy + '_ {
        move |x, y| blocks.contains(&(x, y))
    }

    // A thief's sight, case by case.
    #[test]
    fn the_games_sight() {
        assert!(can_be_seen(over(&[]), (10, 10), (14, 12)));
        assert!(!can_be_seen(over(&[(12, 12)]), (10, 10), (14, 12)), "its third step lands on the stall");
        assert!(can_be_seen(over(&[(10, 10)]), (13, 10), (10, 10)), "from the east it never reaches the column");
        assert!(!can_be_seen(over(&[(11, 10)]), (13, 10), (10, 10)), "the tile it stays on stops it");
        assert!(can_be_seen(over(&[(12, 10)]), (25, 10), (10, 10)), "11 steps end short of the stall");
        assert!(!can_be_seen(over(&[(10, 10)]), (7, 10), (10, 10)), "from the west a block on the tile hides it");
    }

    #[test]
    fn seen_by_tests_range_then_sight_and_counts_both() {
        let mut got = Vec::new();
        // The first watcher is out of range; the second sees the first tile; neither the second, which no NPC is
        // within 2 of; the third tile is no tile.
        let units =
            seen_by(&[(0, 0, 2.0), (20, 20, 2.0)], [Some((21, 21)), Some((30, 30)), None], over(&[]), 5, 1000, |s| {
                got.push(s)
            });
        assert_eq!(got, [true, false, false]);
        assert_eq!(units, 5 + (SIGHT_TEST + SIGHT_TEST + SIGHT_WALK) + 2 * SIGHT_TEST);
    }

    #[test]
    fn groups_merged_at_their_largest_range_answer_as_each_groups_call_ored() {
        // Three groups over five NPCs, two kept by more than one, round a stall that hides some tiles.
        let npcs = [(10, 10), (14, 9), (8, 15), (16, 16), (12, 4)];
        let groups: [(&[usize], f64); 3] = [(&[0, 1], 3.0), (&[1, 2, 3], 6.0), (&[4, 0], f64::INFINITY)];
        let blocks = [(12, 12), (11, 12), (13, 8), (9, 13)];
        let tiles: Vec<Option<(i32, i32)>> =
            (0..21).flat_map(|y| (0..21).map(move |x| Some((x, y)))).chain([None]).collect();
        let call = |watchers: &[(i32, i32, f64)]| {
            let mut got = Vec::new();
            seen_by(watchers, tiles.iter().copied(), over(&blocks), 0, u32::MAX, |s| got.push(s));
            got
        };
        let each: Vec<Vec<bool>> = groups
            .iter()
            .map(|(of, r)| call(&of.iter().map(|&i| (npcs[i].0, npcs[i].1, *r)).collect::<Vec<_>>()))
            .collect();
        let merged: Vec<(i32, i32, f64)> = npcs
            .iter()
            .enumerate()
            .filter_map(|(i, &(x, y))| {
                let r = groups.iter().filter(|g| g.0.contains(&i)).map(|g| g.1).fold(f64::NAN, f64::max);
                (!r.is_nan()).then_some((x, y, r))
            })
            .collect();
        let all = call(&merged);
        let ored: Vec<bool> = (0..tiles.len()).map(|t| each.iter().any(|e| e[t])).collect();
        assert_eq!(all, ored);
        assert!(all.iter().any(|&s| s) && all.iter().any(|&s| !s));
    }

    #[test]
    fn seen_by_stops_past_what_is_left() {
        let mut got = Vec::new();
        let units =
            seen_by(&[(0, 0, f64::INFINITY); 4], [Some((50, 50)); 10], over(&[]), 0, 9 * SIGHT_TEST, |s| got.push(s));
        assert_eq!(got.len(), 3, "it stops before the tile after the one that took it past");
        assert_eq!(units, 12 * SIGHT_TEST);
    }

    #[test]
    fn a_tile_is_whole_numbers_on_the_map() {
        assert_eq!(tile(3.0, 4.0), Some((3, 4)));
        assert_eq!(tile(3.5, 4.0), None);
        assert_eq!(tile(-1.0, 4.0), None);
        assert_eq!(tile(f64::NAN, 4.0), None);
        assert_eq!(tile(65_536.0, 0.0), None);
    }

    /// A small generator, for the tests' cases.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self, n: i32) -> i32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) % n as u64) as i32
        }
    }

    /// An NPC `may_see` says nothing of changes no answer: moved from anywhere it may not see the tiles to anywhere
    /// else it may not, every answer stays.
    #[test]
    fn an_npc_that_may_not_see_changes_no_answer() {
        let mut rng = Rng(5);
        let mut checked = 0;
        for _ in 0..400 {
            let blocks: Vec<(i32, i32)> = (0..40).map(|_| (rng.next(40), rng.next(40))).collect();
            let range = if rng.next(8) == 0 { f64::INFINITY } else { rng.next(10) as f64 };
            let (x0, y0) = (10 + rng.next(10), 10 + rng.next(10));
            let tiles: Vec<Option<(i32, i32)>> =
                (0..1 + rng.next(6)).map(|_| Some((x0 + rng.next(5), y0 + rng.next(5)))).collect();
            let b = tiles.iter().flatten().fold((i32::MAX, i32::MAX, i32::MIN, i32::MIN), |b, &(x, y)| {
                (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
            });
            let npcs: Vec<(i32, i32)> = (0..4).map(|_| (rng.next(40), rng.next(40))).collect();
            let answers = |npcs: &[(i32, i32)]| {
                let watchers: Vec<(i32, i32, f64)> = npcs.iter().map(|&(x, y)| (x, y, range)).collect();
                let mut got = Vec::new();
                seen_by(&watchers, tiles.iter().copied(), over(&blocks), 0, u32::MAX, |s| got.push(s));
                got
            };
            let before = answers(&npcs);
            for i in 0..npcs.len() {
                if may_see(npcs[i], range, b) {
                    continue;
                }
                let to = (rng.next(40), rng.next(40));
                if may_see(to, range, b) {
                    continue;
                }
                let mut moved = npcs.clone();
                moved[i] = to;
                assert_eq!(answers(&moved), before, "{:?} to {to:?}", npcs[i]);
                checked += 1;
            }
        }
        assert!(checked > 50, "{checked} checked");
    }

    /// The batch form's answers are each tile's asked alone.
    #[test]
    fn the_batch_agrees_with_single_calls() {
        let mut rng = Rng(11);
        for _ in 0..40 {
            let blocks: Vec<(i32, i32)> = (0..30).map(|_| (rng.next(24), rng.next(24))).collect();
            let watchers: Vec<(i32, i32, f64)> =
                (0..1 + rng.next(6)).map(|_| (rng.next(24), rng.next(24), rng.next(9) as f64)).collect();
            let tiles: Vec<Option<(i32, i32)>> = (0..24).map(|_| Some((rng.next(24), rng.next(24)))).collect();
            let call = |tiles: &[Option<(i32, i32)>]| {
                let mut got = Vec::new();
                seen_by(&watchers, tiles.iter().copied(), over(&blocks), 0, u32::MAX, |s| got.push(s));
                got
            };
            let all = call(&tiles);
            for (i, t) in tiles.iter().enumerate() {
                assert_eq!(call(&[*t]), [all[i]], "{t:?}");
            }
        }
    }
}
