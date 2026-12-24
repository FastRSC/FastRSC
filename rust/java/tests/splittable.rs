//! `SplittableRandom`'s draws against the JDK's (`Vectors.splittable`).

mod common;
use common::*;
use fastrsc_java::SplittableRandom;

#[test]
fn every_draw_is_the_jdks() {
    let mut cases = 0;
    for l in lines("splittable.txt") {
        let (kind, seed, arg, want) = (l[0].as_str(), int::<i64>(&l[1]), l[2].as_str(), l[3].as_str());
        let mut r = SplittableRandom::new(seed);
        let pair = |arg: &str| -> (i64, i64) {
            let (a, b) = arg.split_once(',').expect("a range");
            (a.parse().expect("origin"), b.parse().expect("bound"))
        };
        let got: String = match kind {
            "int" => (0..16).map(|_| r.next_int().to_string()).collect::<Vec<_>>().join(","),
            "long" => (0..16).map(|_| r.next_long().to_string()).collect::<Vec<_>>().join(","),
            "bound" => {
                let bound: i32 = arg.parse().expect("a bound");
                (0..16).map(|_| r.next_int_bound(bound).to_string()).collect::<Vec<_>>().join(",")
            }
            "range" => {
                let (o, b) = pair(arg);
                (0..16).map(|_| r.next_int_range(o as i32, b as i32).to_string()).collect::<Vec<_>>().join(",")
            }
            "longrange" => {
                let (o, b) = pair(arg);
                (0..16).map(|_| r.next_long_range(o, b).to_string()).collect::<Vec<_>>().join(",")
            }
            "double" => (0..16).map(|_| format!("{:x}", r.next_double().to_bits())).collect::<Vec<_>>().join(","),
            "boolean" => (0..16).map(|_| if r.next_boolean() { "1" } else { "0" }).collect::<Vec<_>>().join(","),
            other => panic!("kind {other}"),
        };
        assert_eq!(got, want, "{kind} seed {seed} arg {arg}");
        cases += 1;
    }
    assert_eq!(cases, 380, "every line read");
}
