// Written by tools/content-tools (RustPort); not edited by hand.

//! The translated plugins write Java's `int` arithmetic with the plain operators, so the profile this crate is built
//! in must leave overflow unchecked (the workspace's `profile.*.package` tables, which RustPort writes). This fails,
//! by a panic, where it does not.

use std::hint::black_box;

#[test]
fn int_arithmetic_wraps_as_javas_does() {
    assert_eq!(black_box(i32::MAX) + black_box(1), i32::MIN);
    assert_eq!(black_box(i32::MIN) - black_box(1), i32::MAX);
    assert_eq!(black_box(65_536) * black_box(65_536), 0);
    assert_eq!(black_box(i64::MAX) + black_box(1_i64), i64::MIN);
    assert_eq!(-black_box(i32::MIN), i32::MIN);
}
