//! `XpGainedTest`.

use fastrsc_account_data::stats::Stats;

#[test]
fn a_gain_is_the_difference() {
    assert_eq!(400, Stats::xp_gained(1_000, 1_400));
    assert_eq!(400, Stats::xp_gained(3_000_000_000, 3_000_000_400));
}

#[test]
fn a_gain_across_the_sign_bit_is_the_difference() {
    assert_eq!(400, Stats::xp_gained(0x7FFF_FF00, 0x8000_0090));
}

#[test]
fn a_skill_that_passed_the_limit_gained_what_it_took_to_get_there() {
    assert_eq!(400, Stats::xp_gained(Stats::XP_LIMIT - 99, 300));
}

#[test]
fn a_fall_is_negative() {
    assert_eq!(-400, Stats::xp_gained(3_000_000_400, 3_000_000_000));
}
