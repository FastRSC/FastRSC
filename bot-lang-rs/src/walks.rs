//! A walk over tiles as a host sends it, the same for every host: on from where the bot stands on the tiles, a
//! packet's worth, and not again while the walk in flight is that walk and the bot is walking it. And whether a bot
//! follows a route's stretch, so that `bot.route` answers the stretch again with no step of its navigator.
//!
//! Tiles are x and y, a pair an item: `[x0, y0, x1, y1, …]`.

use std::ops::Range;

/// Tiles one walk packet holds past the bot's own: the server takes a start and 25 steps (the walker's
/// `follow::PACKET`).
pub const PACKET: usize = 25;
/// Tiles left of the walk in flight when the next is sent: a tick of lag and the tick it takes to arrive (the
/// walker's `follow::RESEND`).
pub const RESEND: usize = 2;

/// The steps of a walk ahead of the bot a navigator opens a shut door on (the walker's `step::DOOR_EDGES`).
pub const DOOR_STEPS: usize = 4;

/// The walk last sent, with nothing sent since that ends it: its tiles, and where on the list it was cut from they
/// began.
#[derive(Clone, Copy, Debug)]
pub struct Flight<'a> {
    pub tiles: &'a [i32],
    pub from: usize,
}

/// What of a walk goes out this tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    /// The tiles of the walk's the packet holds.
    pub tiles: Range<usize>,
    /// Whether it is sent: not while the walk in flight covers it.
    pub send: bool,
}

/// How many tiles `tiles` holds.
#[inline]
fn count(tiles: &[i32]) -> usize {
    tiles.len() / 2
}

/// Where the tile `pos` is on `tiles`, from `from` on.
fn place(tiles: &[i32], pos: (i32, i32), from: usize) -> Option<usize> {
    (from..count(tiles)).find(|&i| (tiles[2 * i], tiles[2 * i + 1]) == pos)
}

/// The tile of `tiles` the walk in flight ends on, where it is `tiles` from where it was cut on.
fn ends(tiles: &[i32], flight: Flight) -> Option<usize> {
    let n = count(flight.tiles);
    let to = flight.from.checked_add(n)?;
    (n > 0 && to <= count(tiles) && tiles[2 * flight.from..2 * to] == flight.tiles[..2 * n]).then(|| to - 1)
}

/// What a walk over `tiles` sends of them, the bot on `pos`:
///
/// - On one of them, the tiles after it, `PACKET` at most: the walk goes on from where the bot stands. On the last,
///   that tile. On none, all of them.
/// - Nothing while the bot is `walking` (it took a step this tick) the walk in flight, and that walk ends where this
///   one would or more than `RESEND` tiles ahead of the bot.
pub fn cut(tiles: &[i32], pos: (i32, i32), flight: Option<Flight>, walking: bool) -> Cut {
    let n = count(tiles);
    let at = place(tiles, pos, 0);
    let out = match at {
        Some(i) if i + 1 < n => i + 1..(i + 1 + PACKET).min(n),
        Some(i) => i..i + 1,
        None => 0..n,
    };
    let covered = walking
        && flight.and_then(|f| ends(tiles, f)).is_some_and(|end| {
            // The bot on the walk's last tile has walked it: the walk onto its own tile is another.
            end >= out.start && at != Some(end) && (end + 1 == out.end || at.is_some_and(|i| end > i + RESEND))
        });
    Cut { tiles: out, send: !covered }
}

/// Whether the bot on `pos` follows the stretch `tiles`, which it was on at `from` when the stretch was last
/// answered: it is on it still, `walking` (it took a step this tick), and the walk in flight is the stretch's, to its
/// end or more than `RESEND` tiles ahead of the bot. Then a walk over the stretch sends nothing (`cut`), and nothing
/// is asked of the route.
pub fn follows(tiles: &[i32], from: usize, pos: (i32, i32), flight: Option<Flight>, walking: bool) -> bool {
    let Some(i) = place(tiles, pos, from) else { return false };
    let Some(end) = flight.and_then(|f| ends(tiles, f)) else { return false };
    walking && end > i && (end + 1 == count(tiles) || end > i + RESEND)
}

/// Whether nothing a navigator's step acts on lies on the walk ahead of the bot on `pos`: no shut door within a tile
/// of its tile or the next `DOOR_STEPS`, and no body on the tiles a packet holds from the next on. `doors` are the
/// shut doors and gates in view, each its tile and its width and height (`[x, y, w, h, …]`); `bodies` the tiles of
/// the NPCs in view (a player blocks no walk). More than a step reads (it clicks a door on the walk's next steps,
/// near the bot; it walks round a body that blocks the walk it sends, and waits for or attacks one on its next tile),
/// so that a stretch is followed only where its step would walk on along it.
pub fn clear(tiles: &[i32], pos: (i32, i32), doors: &[i32], bodies: &[i32]) -> bool {
    let Some(at) = place(tiles, pos, 0) else { return false };
    let ahead = &tiles[2 * at..2 * (at + 1 + DOOR_STEPS).min(count(tiles))];
    let near =
        |d: &[i32; 4], t: &[i32; 2]| t[0] >= d[0] - 1 && t[0] <= d[0] + d[2] && t[1] >= d[1] - 1 && t[1] <= d[1] + d[3];
    if doors.as_chunks::<4>().0.iter().any(|d| ahead.as_chunks::<2>().0.iter().any(|t| near(d, t))) {
        return false;
    }
    let packet = &tiles[2 * (at + 1).min(count(tiles))..2 * (at + 1 + PACKET).min(count(tiles))];
    !bodies.as_chunks::<2>().0.iter().any(|b| packet.as_chunks::<2>().0.contains(b))
}

/// The tiles `clear` reads for the bot on `pos`, as boxes of `[x0, y0, x1, y1]`: those it reads doors by, and those
/// it reads bodies on. None where the bot is on none of `tiles`, which `clear` does not find clear. A door or body
/// outside its box does not change what `clear` gives, so that a host may leave it out.
pub fn window(tiles: &[i32], pos: (i32, i32)) -> Option<([i32; 4], [i32; 4])> {
    let at = place(tiles, pos, 0)?;
    let n = count(tiles);
    let span = |r: Range<usize>| {
        let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for t in tiles[2 * r.start..2 * r.end].as_chunks::<2>().0 {
            b = [b[0].min(t[0]), b[1].min(t[1]), b[2].max(t[0]), b[3].max(t[1])];
        }
        b
    };
    Some((span(at..(at + 1 + DOOR_STEPS).min(n)), span((at + 1).min(n)..(at + 1 + PACKET).min(n))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `clear` gives the same with the doors and bodies outside `window`'s boxes left out, over random stretches,
    /// doors of every size and bodies about them.
    #[test]
    fn what_clear_reads_lies_in_its_window() {
        let mut seed = 11u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i32 % n
        };
        for _ in 0..20_000 {
            let len = 1 + next(40) as usize;
            let (mut x, mut y) = (100, 100);
            let mut tiles = Vec::new();
            for _ in 0..len {
                tiles.extend([x, y]);
                x += next(3) - 1;
                y += next(3) - 1;
            }
            let pos = if next(8) == 0 {
                (100 + next(30) - 15, 100 + next(30) - 15)
            } else {
                let i = next(len as i32) as usize;
                (tiles[2 * i], tiles[2 * i + 1])
            };
            let mut doors = Vec::new();
            for _ in 0..next(6) {
                doors.extend([100 + next(60) - 30, 100 + next(60) - 30, 1 + next(3), 1 + next(3)]);
            }
            let mut bodies = Vec::new();
            for _ in 0..next(8) {
                bodies.extend([100 + next(60) - 30, 100 + next(60) - 30]);
            }
            let all = clear(&tiles, pos, &doors, &bodies);
            let Some((near, packet)) = window(&tiles, pos) else {
                assert!(!all, "off the stretch");
                continue;
            };
            let by = |d: &&[i32; 4]| {
                d[0] <= near[2] + 1 && d[0] + d[2] >= near[0] && d[1] <= near[3] + 1 && d[1] + d[3] >= near[1]
            };
            let on = |b: &&[i32; 2]| b[0] >= packet[0] && b[0] <= packet[2] && b[1] >= packet[1] && b[1] <= packet[3];
            let some_doors: Vec<i32> = doors.as_chunks::<4>().0.iter().filter(by).flatten().copied().collect();
            let some_bodies: Vec<i32> = bodies.as_chunks::<2>().0.iter().filter(on).flatten().copied().collect();
            assert_eq!(clear(&tiles, pos, &some_doors, &some_bodies), all, "{tiles:?} {pos:?} {doors:?} {bodies:?}");
        }
    }

    /// A straight stretch of `n` tiles east from (100, 50).
    fn east(n: usize) -> Vec<i32> {
        (0..n as i32).flat_map(|i| [100 + i, 50]).collect()
    }

    fn sent<'a>(tiles: &'a [i32], c: &Cut) -> Flight<'a> {
        Flight { tiles: &tiles[2 * c.tiles.start..2 * c.tiles.end], from: c.tiles.start }
    }

    #[test]
    fn a_walk_goes_on_from_the_bots_tile_a_packet_at_a_time() {
        let t = east(60);
        assert_eq!(cut(&t, (100, 50), None, false), Cut { tiles: 1..26, send: true });
        assert_eq!(cut(&t, (140, 50), None, true), Cut { tiles: 41..60, send: true });
        assert_eq!(cut(&t, (159, 50), None, false), Cut { tiles: 59..60, send: true });
        assert_eq!(cut(&t, (7, 7), None, false), Cut { tiles: 0..60, send: true });
    }

    #[test]
    fn a_walk_in_flight_is_sent_again_only_near_its_end_or_once_the_bot_stops() {
        let t = east(60);
        let first = cut(&t, (100, 50), None, false);
        let f = sent(&t, &first);
        // In flight to tile 25: walked without a packet until two tiles from its end.
        for i in 1..=22 {
            assert!(!cut(&t, (100 + i, 50), Some(f), true).send, "at {i}");
            assert!(follows(&t, 0, (100 + i, 50), Some(f), true), "at {i}");
        }
        let near = cut(&t, (123, 50), Some(f), true);
        assert_eq!(near, Cut { tiles: 24..49, send: true });
        assert!(!follows(&t, 0, (123, 50), Some(f), true));
        // Stopped on the way, or off it: sent again.
        assert!(cut(&t, (110, 50), Some(f), false).send);
        assert!(!follows(&t, 0, (110, 50), Some(f), false));
        assert!(cut(&t, (110, 51), Some(f), true).send);
        assert!(!follows(&t, 0, (110, 51), Some(f), true));
    }

    #[test]
    fn a_walk_to_the_stretchs_end_is_followed_onto_its_last_tiles() {
        let t = east(10);
        let f = sent(&t, &cut(&t, (100, 50), None, false));
        for i in 1..9 {
            assert!(!cut(&t, (100 + i, 50), Some(f), true).send, "at {i}");
            assert!(follows(&t, 0, (100 + i, 50), Some(f), true), "at {i}");
        }
        // On its end the stretch is walked: the route is asked again.
        assert!(!follows(&t, 0, (109, 50), Some(f), true));
        assert_eq!(cut(&t, (109, 50), Some(f), true), Cut { tiles: 9..10, send: true });
    }

    #[test]
    fn a_door_by_the_walk_ahead_or_a_body_on_its_next_tile_is_not_clear() {
        let t = east(60);
        assert!(clear(&t, (117, 50), &[], &[]));
        // A door a tile off the next steps; not one behind the bot, nor past them.
        assert!(!clear(&t, (117, 50), &[120, 51, 1, 1], &[]));
        assert!(!clear(&t, (117, 50), &[122, 49, 1, 1], &[]));
        assert!(clear(&t, (117, 50), &[114, 50, 1, 1], &[]));
        assert!(clear(&t, (117, 50), &[124, 50, 1, 1], &[]));
        assert!(clear(&t, (117, 50), &[120, 53, 1, 1], &[]));
        // A gate two tiles wide reaches the walk from farther.
        assert!(!clear(&t, (117, 50), &[120, 48, 1, 2], &[]));
        // A body on a tile of the packet ahead; not one behind the bot, on its own tile, off the walk or past it.
        assert!(!clear(&t, (105, 50), &[], &[106, 50]));
        assert!(!clear(&t, (105, 50), &[], &[90, 50, 130, 50]));
        assert!(clear(&t, (105, 50), &[], &[104, 50, 105, 50, 110, 51, 131, 50]));
        // Off the walk nothing is known clear.
        assert!(!clear(&t, (105, 51), &[], &[]));
    }

    #[test]
    fn another_walk_than_the_one_in_flight_is_sent() {
        let t = east(30);
        let f = sent(&t, &cut(&t, (100, 50), None, false));
        let mut other = t.clone();
        other[2 * 5 + 1] = 51;
        assert!(cut(&other, (101, 50), Some(f), true).send);
        assert!(!follows(&other, 0, (101, 50), Some(f), true));
        // A stretch the bot was farther along when it was answered: a tile behind that is not its place on it.
        assert!(!follows(&t, 4, (102, 50), Some(f), true));
        // One tile far off, walked to by the game: the same walk again is not sent while the bot walks.
        let far = [140, 60];
        let f = sent(&far, &cut(&far, (100, 50), None, false));
        assert!(!cut(&far, (101, 51), Some(f), true).send);
        assert!(cut(&far, (101, 51), Some(f), false).send);
        assert!(cut(&[141, 60], (101, 51), Some(f), true).send);
    }
}
