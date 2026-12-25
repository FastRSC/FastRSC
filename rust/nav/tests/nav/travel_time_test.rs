//! `TravelTimeTest`: no route is a value of its own, never a duration.

use fastrsc_nav::travel_time::{TravelTime, TravelTimes};

#[test]
fn no_route_throws_when_read_as_a_duration() {
    assert!(!TravelTime::NO_ROUTE.is_reachable());
    assert_eq!(None, TravelTime::NO_ROUTE.deci());
    assert_eq!(None, TravelTime::NO_ROUTE.ticks());
    assert_eq!(7, TravelTime::NO_ROUTE.ticks_or_else(7), "the caller names what no route means");
    assert!(!TravelTime::NO_ROUTE.within(i32::MAX));
}

#[test]
fn a_negative_engine_answer_is_no_route() {
    assert_eq!(TravelTime::NO_ROUTE, TravelTime::of_deci(-1));
    assert_eq!(Some(12), TravelTime::of_deci(125).ticks(), "ticks round down");
    assert_eq!(Some(125), TravelTime::of_deci(125).deci());
    assert!(std::panic::catch_unwind(|| TravelTime::of_ticks(-1)).is_err());
}

#[test]
fn no_route_sorts_after_every_duration() {
    let mut times =
        vec![TravelTime::NO_ROUTE, TravelTime::of_deci(i32::MAX), TravelTime::ZERO, TravelTime::of_deci(40)];
    times.sort();
    assert_eq!(
        vec![TravelTime::ZERO, TravelTime::of_deci(40), TravelTime::of_deci(i32::MAX), TravelTime::NO_ROUTE],
        times
    );
}

#[test]
fn nearest_skips_no_route_and_is_empty_when_nothing_is_reachable() {
    assert_eq!(Some(2), TravelTimes::of_deci(vec![-1, 90, 30, 30]).nearest());
    assert_eq!(None, TravelTimes::of_deci(vec![-1, -1, -1]).nearest());
}

#[test]
fn a_built_batch_is_no_route_wherever_nothing_was_set() {
    let built = TravelTimes::builder(3).set(1, TravelTime::of_deci(50));
    assert_eq!(TravelTimes::of_deci(vec![-1, 50, -1]), built);
    assert!(built.get(1).is_reachable());
    assert_eq!(TravelTimes::of_deci(vec![-1, 50, -1, 10]), built.concat(&TravelTimes::of_deci(vec![10])));
}
