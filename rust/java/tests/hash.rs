//! `hashCode` of the JDK's value classes.

mod common;
use common::*;
use fastrsc_java::JavaHash;
use fastrsc_java::hash::*;

#[test]
fn hash_codes_are_javas() {
    let mut cases = 0;
    for l in lines("hash.txt") {
        let want: i32 = int(&l[l.len() - if l[0] == "str" || l[0] == "uuid" || l[0] == "entry" { 2 } else { 1 }]);
        let got = match l[0].as_str() {
            "str" => {
                let u = units(&l[1]);
                assert_eq!(u.len(), int::<usize>(&l[3]), "length of {}", l[1]);
                if let Some(s) = try_text(&l[1]) {
                    assert_eq!(string_hash(&s), want, "string_hash of {}", l[1]);
                    assert_eq!(s.as_str().java_hash(), want, "java_hash of {}", l[1]);
                    assert_eq!(fastrsc_java::string::length(&s), u.len(), "length of {}", l[1]);
                }
                utf16_hash(u)
            }
            "long" => {
                let v: i64 = int(&l[1]);
                assert_eq!(v.java_hash(), want);
                long_hash(v)
            }
            "bool" => boolean_hash(l[1] == "1"),
            "double" => double_hash(double(&l[1])),
            "float" => float_hash(float(&l[1])),
            "char" => int::<u16>(&l[1]).java_hash(),
            "short" => int::<i16>(&l[1]).java_hash(),
            "byte" => int::<i8>(&l[1]).java_hash(),
            "entry" => {
                assert_eq!(l[3], l[4], "SimpleEntry and Map.entry");
                entry_hash(int::<i32>(&l[1]).java_hash(), int::<i32>(&l[2]).java_hash())
            }
            "list" => list_hash(ints::<i32>(&l[1])),
            "set" => {
                let mut distinct = ints::<i32>(&l[1]);
                distinct.sort();
                distinct.dedup();
                set_hash(distinct)
            }
            "uuid" => uuid_hash(int(&l[1]), int(&l[2])),
            "record" => record_hash(ints::<i32>(&l[1])),
            other => panic!("kind {other}"),
        };
        assert_eq!(got, want, "{:?}", l);
        cases += 1;
    }
    assert!(cases > 3900, "{cases} cases");
}
