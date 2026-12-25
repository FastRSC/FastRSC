//! `OverlayStepsTest`: a frozen box overlay answers every step as the rules do, its precomputed shortcut aside.

use fastrsc_game_data::world::{ChunkBox, LocalOverlay, WallOverlay};
use fastrsc_java::random::SplittableRandom;

use crate::real_defs;

/// The overlay read through its two rule methods alone, so the map never takes the box's shortcut.
struct Plain<'o>(&'o dyn LocalOverlay);

impl LocalOverlay for Plain<'_> {
    fn flags(&self, x: i32, y: i32) -> i32 {
        self.0.flags(x, y)
    }

    fn is_live(&self, x: i32, y: i32) -> bool {
        self.0.is_live(x, y)
    }
}

#[test]
fn a_frozen_view_answers_every_step_as_the_rules_do() {
    let map = real_defs::collision_map();
    let mut rnd = SplittableRandom::new(17);
    // Lumbridge, the y = 512 cluster seam, Falador, the far south-west, and the map's corner.
    let spots = [[122, 648], [215, 512], [310, 545], [651, 848], [2, 2]];
    let mut wrong = Vec::new();
    for at in spots {
        for variant in 0..4 {
            let mut live = WallOverlay::new();
            live.move_to(ChunkBox::around(at[0], at[1], 3));
            for _ in 0..variant * 25 {
                let x = at[0] - 28 + rnd.next_int_bound(56);
                let y = at[1] - 28 + rnd.next_int_bound(56);
                match rnd.next_int_bound(3) {
                    0 => {
                        let dir = rnd.next_int_bound(4);
                        live.add_boundary(x, y, dir);
                    }
                    1 => {
                        let w = 1 + rnd.next_int_bound(2);
                        let h = 1 + rnd.next_int_bound(2);
                        live.add_scenery_full_block(x, y, 0, w, h);
                    }
                    _ => live.clear_chunk(x >> 3, y >> 3),
                }
            }
            let frozen = live.snapshot();
            let rules = Plain(frozen.as_ref());
            for y in at[1] - 40..=at[1] + 40 {
                for x in at[0] - 40..=at[0] + 40 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let via_box = map.can_step_through(x, y, x + dx, y + dy, Some(frozen.as_ref()), None);
                            if via_box != map.can_step_through(x, y, x + dx, y + dy, Some(&rules), None)
                                && wrong.len() < 20
                            {
                                wrong.push(format!(
                                    "near {},{} variant {variant}: ({x},{y}) -> ({},{}): box says {via_box}",
                                    at[0],
                                    at[1],
                                    x + dx,
                                    y + dy
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(Vec::<String>::new(), wrong);
}
