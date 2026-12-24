//! Reading the parity vectors, `tests/vectors/<name>.json`: the sets the Java launcher's `NativeCliVectorsTest` wrote
//! from `:prelogin`, frozen as it last made them, their logins encrypted to the launcher's loopback login key.

#![allow(dead_code)]

use fastrsc_prelogin::rsa::RsaKeys;
use serde_json::Value;

pub type Map = serde_json::Map<String, Value>;

pub fn vectors(name: &str) -> Map {
    let path = format!("{}/tests/vectors/{}.json", env!("CARGO_MANIFEST_DIR"), name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path, e));
    match serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {}", path, e)) {
        Value::Object(m) => m,
        other => panic!("{}: not an object: {:?}", path, other),
    }
}

pub fn list<'a>(m: &'a Map, k: &str) -> &'a Vec<Value> {
    match m.get(k) {
        Some(Value::Array(l)) => l,
        other => panic!("{} is not a list: {:?}", k, other),
    }
}

pub fn maps<'a>(m: &'a Map, k: &str) -> Vec<&'a Map> {
    list(m, k).iter().map(|v| v.as_object().unwrap_or_else(|| panic!("{} holds {:?}", k, v))).collect()
}

pub fn s(m: &Map, k: &str) -> String {
    match m.get(k) {
        Some(Value::String(s)) => s.clone(),
        other => panic!("{} is not a string: {:?}", k, other),
    }
}

pub fn opt_s(m: &Map, k: &str) -> Option<String> {
    match m.get(k) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Null) | None => None,
        other => panic!("{} is not a string or null: {:?}", k, other),
    }
}

pub fn n(m: &Map, k: &str) -> i64 {
    m.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("{} is not a number: {:?}", k, m.get(k)))
}

pub fn b(m: &Map, k: &str) -> bool {
    m.get(k).and_then(Value::as_bool).unwrap_or_else(|| panic!("{} is not a boolean: {:?}", k, m.get(k)))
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
        Value::Array(l) => l.iter().map(|x| x.as_i64().expect("a number")).collect(),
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

/// The launcher's loopback login pair, which the vectors' logins were encrypted to.
pub fn launcher_keys() -> RsaKeys {
    RsaKeys::from_pem(
        include_str!("../../../../launcher-rs/resources/login-rsa.pem"),
        include_str!("../../../../launcher-rs/resources/login-rsa.pub.pem"),
    )
    .expect("the launcher's login key")
}
