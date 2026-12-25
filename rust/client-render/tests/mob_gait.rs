//! A mob's walk as the client steps it ([`MobGait`]): 4 units a 20 ms frame toward the next tile sent, a step frame
//! for each axis moved, faster while more than two tiles are still to walk, placed outright on a tile far off, and
//! standing in the stride it stopped in, facing the way it was last sent.

use fastrsc_client_render::render::mob_gait::{self, MobGait};

const T: i32 = 128;

/// When the tiles are sent: a while after the mob was placed, as the client is sent a mob's walk.
const S: i64 = 100 * mob_gait::FRAME_MS;

fn frames(n: i32) -> i64 {
    S + i64::from(n) * mob_gait::FRAME_MS
}

fn at(tile: i32) -> i32 {
    tile * T + T / 2
}

#[test]
fn a_step_west_takes_thirty_two_frames_and_ends_facing_the_way_sent() {
    let mut g = MobGait::placed(at(100), at(500), 4, -1, 0);
    g.sent(at(101), at(500), 2, -1, S);
    g.step_to(frames(16));
    assert_eq!(at(100) + 64, g.x(), "half way at 16 frames");
    assert_eq!(at(500), g.z());
    assert_eq!(16, g.step_frame());
    assert_eq!(2, g.direction(), "west, the way it walks");
    g.step_to(frames(32));
    assert_eq!(at(101), g.x());
    assert_eq!(32, g.step_frame());
    g.sent(at(101), at(500), 6, -1, frames(40));
    g.step_to(frames(41));
    assert_eq!(6, g.direction(), "standing, it faces the way it was last sent");
    assert_eq!(32, g.step_frame(), "in the stride it stopped in");
}

#[test]
fn a_diagonal_step_counts_both_axes() {
    let mut g = MobGait::placed(at(100), at(500), 0, -1, 0);
    g.sent(at(99), at(499), 7, -1, S);
    g.step_to(frames(10));
    assert_eq!(at(100) - 40, g.x());
    assert_eq!(at(500) - 40, g.z());
    assert_eq!(20, g.step_frame());
    assert_eq!(7, g.direction(), "north-east: x down is east, z down north");
}

#[test]
fn more_than_two_tiles_to_walk_are_walked_faster() {
    let mut g = MobGait::placed(at(100), at(500), 0, -1, 0);
    g.sent(at(101), at(500), 2, -1, S);
    g.sent(at(102), at(500), 2, -1, S);
    g.sent(at(103), at(500), 2, -1, S);
    g.step_to(frames(1));
    assert_eq!(at(100) + 8, g.x(), "three to walk: two frames' worth a frame");
}

#[test]
fn a_tile_far_off_is_jumped_to() {
    let mut g = MobGait::placed(at(100), at(500), 0, -1, 0);
    g.sent(at(110), at(500), 0, -1, S);
    g.step_to(frames(1));
    assert_eq!(at(110), g.x());
    assert_eq!(0, g.step_frame());
}

#[test]
fn one_npc_steps_in_place() {
    let mut g = MobGait::placed(at(100), at(500), 0, 43, 0);
    g.step_to(S);
    let placed = g.step_frame();
    g.step_to(frames(30));
    assert_eq!(placed + 30, g.step_frame());
    let mut other = MobGait::placed(at(100), at(500), 0, 44, 0);
    other.step_to(frames(30));
    assert_eq!(0, other.step_frame());
}

#[test]
fn a_copy_steps_alone() {
    let mut g = MobGait::placed(at(100), at(500), 0, -1, 0);
    g.sent(at(101), at(500), 2, -1, S);
    let mut later = g.copy();
    later.step_to(frames(32));
    assert_eq!(at(101), later.x());
    assert_eq!(at(100), g.x());
}
