//! Reading the vectors the Java launcher's `NativeCliVectorsTest` wrote, `tests/vectors/<name>.json`; the protocol
//! core's are with its crate (`rust/prelogin/tests/vectors`).

#![allow(dead_code)]

pub mod stand_in;

use fastrsc_cli::json::{self, Map, Value};

pub fn vectors(name: &str) -> Map {
    let path = format!("{}/tests/vectors/{}.json", env!("CARGO_MANIFEST_DIR"), name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path, e));
    json::object(&text).unwrap_or_else(|e| panic!("{}: {}", path, e))
}

pub fn list<'a>(m: &'a Map, k: &str) -> &'a Vec<Value> {
    match m.get(k) {
        Some(Value::List(l)) => l,
        other => panic!("{} is not a list: {:?}", k, other),
    }
}

pub fn maps<'a>(m: &'a Map, k: &str) -> Vec<&'a Map> {
    m.maps(k).unwrap_or_else(|e| panic!("{}", e))
}

pub fn s(m: &Map, k: &str) -> String {
    m.string(k).unwrap_or_else(|e| panic!("{}", e))
}

pub fn opt_s(m: &Map, k: &str) -> Option<String> {
    match m.get(k) {
        Some(Value::Str(s)) => Some(s.clone()),
        Some(Value::Null) | None => None,
        other => panic!("{} is not a string or null: {:?}", k, other),
    }
}

pub fn n(m: &Map, k: &str) -> i64 {
    m.number(k).unwrap_or_else(|e| panic!("{}", e))
}

pub fn b(m: &Map, k: &str) -> bool {
    match m.get(k) {
        Some(Value::Bool(b)) => *b,
        other => panic!("{} is not a boolean: {:?}", k, other),
    }
}

pub fn hex(m: &Map, k: &str) -> Vec<u8> {
    unhex(&s(m, k))
}

pub fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

pub fn tohex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

pub fn ints(v: &Value) -> Vec<i64> {
    match v {
        Value::List(l) => l.iter().map(|x| if let Value::Long(n) = x { *n } else { panic!("not a number") }).collect(),
        _ => panic!("not a list"),
    }
}

pub fn keys(m: &Map, k: &str) -> Option<[i32; 4]> {
    match m.get(k) {
        Some(Value::Null) | None => None,
        Some(v) => {
            let i = ints(v);
            Some([i[0] as i32, i[1] as i32, i[2] as i32, i[3] as i32])
        }
    }
}

pub fn launcher_keys() -> fastrsc_cli::prelogin::rsa::RsaKeys {
    fastrsc_cli::tunnel::launcher_keys()
}
