//! `Random`'s derived methods and `Collections.shuffle`, over the LCG and over a source that is not it.

mod common;
use common::*;
use fastrsc_java::{Lcg, Random, SplittableRandom, shuffle};

/// `Vectors.Mix`: a source that overrides `next(bits)` alone.
struct Mix(u64);

impl Random for Mix {
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^= z >> 31;
        (z >> (64 - bits)) as i32
    }
}

struct Counting {
    source: Box<dyn Random>,
    calls: u64,
}

impl Random for Counting {
    fn next(&mut self, bits: u32) -> i32 {
        self.calls += 1;
        self.source.next(bits)
    }
}

fn source(kind: &str, seed: i64) -> Counting {
    let source: Box<dyn Random> = match kind {
        "lcg" => Box::new(Lcg::new(seed)),
        "mix" => Box::new(Mix(seed as u64)),
        other => panic!("source {other}"),
    };
    Counting { source, calls: 0 }
}

#[test]
fn every_derived_method_draws_as_java_does() {
    let mut cases = 0;
    for l in lines("random.txt") {
        let (kind, seed, arg, calls, want) =
            (l[0].as_str(), int::<i64>(&l[2]), l[3].as_str(), int::<u64>(&l[4]), l[5].as_str());
        let mut r = source(&l[1], seed);
        let name = format!("{kind} {} seed {seed} arg {arg}", l[1]);
        let hex = |v: &[String]| v.join(",");
        let got = match kind {
            "next" => (0..6).map(|_| r.next(int(arg)).to_string()).collect::<Vec<_>>().join(","),
            "int" => (0..20).map(|_| r.next_int().to_string()).collect::<Vec<_>>().join(","),
            "bound" => (0..24).map(|_| r.next_int_bound(int(arg)).to_string()).collect::<Vec<_>>().join(","),
            "range" => {
                let b = ints::<i32>(arg);
                (0..16).map(|_| r.next_int_range(b[0], b[1]).to_string()).collect::<Vec<_>>().join(",")
            }
            "long" => (0..12).map(|_| r.next_long().to_string()).collect::<Vec<_>>().join(","),
            "bool" => (0..64).map(|_| if r.next_boolean() { '1' } else { '0' }).collect(),
            "double" => hex(&(0..12).map(|_| format!("{:x}", r.next_double().to_bits())).collect::<Vec<_>>()),
            "float" => hex(&(0..12).map(|_| format!("{:x}", r.next_float().to_bits())).collect::<Vec<_>>()),
            "bytes" => {
                let mut b = vec![0u8; int(arg)];
                r.next_bytes(&mut b);
                r.next_bytes(&mut b);
                b.iter().map(|x| format!("{x:02x}")).collect()
            }
            "shuffle" => {
                let mut list: Vec<i32> = (0..int(arg)).collect();
                shuffle(&mut list, &mut r);
                list.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
            }
            other => panic!("kind {other}"),
        };
        assert_eq!(got, want, "{name}");
        assert_eq!(r.calls, calls, "{name}: calls of next");
        cases += 1;
    }
    assert!(cases > 2000, "{cases} cases");
}

/// `new SplittableRandom(7)`'s draws as JDK 27's jshell printed them.
#[test]
fn splittable_random_draws_as_the_jdk_does() {
    let mut r = SplittableRandom::new(7);
    let bounded: Vec<i32> = (0..4).map(|_| r.next_int_bound(1008)).collect();
    assert_eq!(vec![760, 897, 781, 969], bounded);
    let ranged: Vec<i32> = (0..4).map(|_| r.next_int_range(-2, 3)).collect();
    assert_eq!(vec![-2, 0, -1, 2], ranged);
    assert_eq!(40, r.next_int_bound(64));
    assert_eq!(713471689, r.next_int());
    assert_eq!(1910343844960271083, r.next_long());
}
