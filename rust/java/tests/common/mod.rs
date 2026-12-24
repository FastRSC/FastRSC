//! The vectors `tests/java/Vectors.java` wrote: tab-separated fields, a line a case.

#![allow(dead_code)]

use std::path::PathBuf;

pub fn lines(name: &str) -> Vec<Vec<String>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    text.lines().map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

/// The lines whose first field is `kind`, without it.
pub fn of_kind(name: &str, kind: &str) -> Vec<Vec<String>> {
    let found: Vec<Vec<String>> = lines(name).into_iter().filter(|l| l[0] == kind).map(|l| l[1..].to_vec()).collect();
    assert!(!found.is_empty(), "no {kind} lines in {name}");
    found
}

/// A field's UTF-16 units: ASCII, and `\uXXXX` for every other unit.
pub fn units(field: &str) -> Vec<u16> {
    let b = field.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            assert_eq!(b[i + 1], b'u', "an escape in {field}");
            out.push(u16::from_str_radix(&field[i + 2..i + 6], 16).expect("four hex digits"));
            i += 6;
        } else {
            out.push(b[i] as u16);
            i += 1;
        }
    }
    out
}

/// A field as text; `None` when it holds a lone surrogate.
pub fn try_text(field: &str) -> Option<String> {
    String::from_utf16(&units(field)).ok()
}

pub fn text(field: &str) -> String {
    try_text(field).unwrap_or_else(|| panic!("a lone surrogate in {field}"))
}

pub fn int<T: std::str::FromStr>(field: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    field.parse().unwrap_or_else(|e| panic!("{field}: {e:?}"))
}

pub fn ints<T: std::str::FromStr>(field: &str) -> Vec<T>
where
    T::Err: std::fmt::Debug,
{
    if field.is_empty() { Vec::new() } else { field.split(',').map(int).collect() }
}

pub fn double(field: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(field, 16).expect("double bits"))
}

pub fn float(field: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(field, 16).expect("float bits"))
}
