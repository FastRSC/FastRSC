//! `Json`: the admin API's JSON (RFC 8259): a reader into maps, lists, strings, longs, doubles, booleans and null, and
//! a writer of the same, a map's keys in its own order.
//!
//! The reader walks the text as Java's `String` holds it, in UTF-16 units: a position in a refusal's message counts
//! them, and a `\u` escape is one unit. A string that keeps an unpaired surrogate is `?` there, as Java's UTF-8 encoder
//! writes one wherever the string goes (a body, a statement's parameter).

use std::fmt;

/// A value as `Json.read` gives it and `Json.write` takes it: Java's `null`, `Boolean`, `Long` (and `Integer`, written
/// alike), `Double`, `String`, `LinkedHashMap` and `List`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    Str(String),
    /// A map in its keys' order; a key once.
    Map(Vec<(String, Value)>),
    List(Vec<Value>),
}

impl Value {
    /// An empty map, to `put` into as a `LinkedHashMap` is.
    pub fn map() -> Value {
        Value::Map(Vec::new())
    }

    /// `Map.put`: a key already there keeps its place and takes the value.
    pub fn put(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        let Value::Map(entries) = self else {
            panic!("put on a value that is no map: {self:?}");
        };
        let key = key.into();
        let value = value.into();
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => entries.push((key, value)),
        }
    }

    /// `put`, chained.
    pub fn with(mut self, key: impl Into<String>, value: impl Into<Value>) -> Value {
        self.put(key, value);
        self
    }

    /// `Map.get` of a map, none for another value or a key it lacks.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `Map.containsKey`.
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_long(&self) -> Option<i64> {
        match self {
            Value::Long(l) => Some(*l),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Value {
        Value::Bool(v)
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Value {
        Value::Long(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Value {
        Value::Long(i64::from(v))
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Value {
        Value::Double(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Value {
        Value::Str(v.to_string())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Value {
        Value::Str(v)
    }
}

impl From<&String> for Value {
    fn from(v: &String) -> Value {
        Value::Str(v.clone())
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Value {
        v.map_or(Value::Null, Into::into)
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(v: Vec<T>) -> Value {
        Value::List(v.into_iter().map(Into::into).collect())
    }
}

/// `Json.Malformed`: text that is not one JSON value. Its message is Java's `getMessage()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub message: String,
}

impl Malformed {
    fn new(why: &str, at: usize) -> Malformed {
        Malformed { message: format!("{why} at character {at}") }
    }
}

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Malformed {}

struct Json {
    s: Vec<u16>,
    i: usize,
}

/// `Json.read`.
pub fn read(text: &str) -> Result<Value, Malformed> {
    let mut j = Json { s: text.encode_utf16().collect(), i: 0 };
    j.ws();
    let v = j.value(0)?;
    j.ws();
    if j.i != j.s.len() {
        return Err(Malformed::new("text after the value", j.i));
    }
    Ok(v)
}

/// A string of UTF-16 units as Java's UTF-8 encoder writes it: an unpaired surrogate `?`.
fn from_utf16(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('?')).collect()
}

impl Json {
    fn value(&mut self, depth: i32) -> Result<Value, Malformed> {
        if depth > 32 {
            return Err(Malformed::new("nested too deep", self.i));
        }
        if self.i >= self.s.len() {
            return Err(Malformed::new("a value is missing", self.i));
        }
        let c = self.s[self.i];
        match c {
            0x7b => self.object(depth),
            0x5b => self.array(depth),
            0x22 => self.string().map(Value::Str),
            0x74 => self.word("true", Value::Bool(true)),
            0x66 => self.word("false", Value::Bool(false)),
            0x6e => self.word("null", Value::Null),
            _ => self.number(),
        }
    }

    fn object(&mut self, depth: i32) -> Result<Value, Malformed> {
        let mut o = Value::map();
        self.i += 1;
        self.ws();
        if self.peek('}') {
            self.i += 1;
            return Ok(o);
        }
        loop {
            self.ws();
            if !self.peek('"') {
                return Err(Malformed::new("a key is a string", self.i));
            }
            let k = self.string()?;
            self.ws();
            self.expect(':')?;
            self.ws();
            let v = self.value(depth + 1)?;
            o.put(k, v);
            self.ws();
            if self.peek(',') {
                self.i += 1;
                continue;
            }
            self.expect('}')?;
            return Ok(o);
        }
    }

    fn array(&mut self, depth: i32) -> Result<Value, Malformed> {
        let mut a = Vec::new();
        self.i += 1;
        self.ws();
        if self.peek(']') {
            self.i += 1;
            return Ok(Value::List(a));
        }
        loop {
            self.ws();
            a.push(self.value(depth + 1)?);
            self.ws();
            if self.peek(',') {
                self.i += 1;
                continue;
            }
            self.expect(']')?;
            return Ok(Value::List(a));
        }
    }

    fn string(&mut self) -> Result<String, Malformed> {
        let mut b: Vec<u16> = Vec::new();
        self.i += 1;
        loop {
            if self.i >= self.s.len() {
                return Err(Malformed::new("a string is not closed", self.i));
            }
            let c = self.s[self.i];
            self.i += 1;
            if c == 0x22 {
                return Ok(from_utf16(&b));
            }
            if c < 0x20 {
                return Err(Malformed::new("a control character in a string", self.i - 1));
            }
            if c != 0x5c {
                b.push(c);
                continue;
            }
            if self.i >= self.s.len() {
                return Err(Malformed::new("an escape is not finished", self.i));
            }
            let e = self.s[self.i];
            self.i += 1;
            match e {
                0x22 | 0x5c | 0x2f => b.push(e),
                0x62 => b.push(0x08),
                0x66 => b.push(0x0c),
                0x6e => b.push(0x0a),
                0x72 => b.push(0x0d),
                0x74 => b.push(0x09),
                0x75 => {
                    if self.i + 4 > self.s.len() {
                        return Err(Malformed::new("a \\u escape is short", self.i));
                    }
                    let hex = from_utf16(&self.s[self.i..self.i + 4]);
                    match fastrsc_java::number::parse_int(&hex, 16) {
                        Ok(v) => b.push(v as u16),
                        Err(_) => return Err(Malformed::new("a \\u escape is not hex", self.i)),
                    }
                    self.i += 4;
                }
                _ => return Err(Malformed::new("an unknown escape", self.i - 1)),
            }
        }
    }

    fn number(&mut self) -> Result<Value, Malformed> {
        let start = self.i;
        if self.peek('-') {
            self.i += 1;
        }
        while self.i < self.s.len() && b"0123456789.eE+-".iter().any(|&d| u16::from(d) == self.s[self.i]) {
            self.i += 1;
        }
        // Only ASCII was taken: the units are the text's bytes.
        let n: String = self.s[start..self.i].iter().map(|&u| u as u8 as char).collect();
        if n.is_empty() || n == "-" {
            return Err(Malformed::new("not a value", start));
        }
        if !n.contains('.') && !n.contains('e') && !n.contains('E') {
            return fastrsc_java::number::parse_long(&n, 10)
                .map(Value::Long)
                .map_err(|_| Malformed::new("not a number", start));
        }
        fastrsc_java::decimal::parse_double(&n).map(Value::Double).map_err(|_| Malformed::new("not a number", start))
    }

    fn word(&mut self, w: &str, v: Value) -> Result<Value, Malformed> {
        let units: Vec<u16> = w.encode_utf16().collect();
        if !self.s[self.i..].starts_with(&units) {
            return Err(Malformed::new("not a value", self.i));
        }
        self.i += units.len();
        Ok(v)
    }

    fn peek(&self, c: char) -> bool {
        self.i < self.s.len() && self.s[self.i] == c as u16
    }

    fn expect(&mut self, c: char) -> Result<(), Malformed> {
        if !self.peek(c) {
            return Err(Malformed::new(&format!("expected '{c}'"), self.i));
        }
        self.i += 1;
        Ok(())
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], 0x20 | 0x09 | 0x0d | 0x0a) {
            self.i += 1;
        }
    }
}

/// `Json.write`.
pub fn write(v: &Value) -> String {
    let mut b = String::new();
    write_into(&mut b, v);
    b
}

fn write_into(b: &mut String, v: &Value) {
    match v {
        Value::Null => b.push_str("null"),
        Value::Str(s) => quote(b, s),
        Value::Bool(x) => b.push_str(if *x { "true" } else { "false" }),
        Value::Double(d) if d.is_nan() || d.is_infinite() => b.push_str("null"),
        Value::Double(d) => b.push_str(&fastrsc_java::decimal::double_to_string(*d)),
        Value::Long(l) => b.push_str(&l.to_string()),
        Value::Map(m) => {
            b.push('{');
            let mut first = true;
            for (k, e) in m {
                if !first {
                    b.push(',');
                }
                first = false;
                quote(b, k);
                b.push(':');
                write_into(b, e);
            }
            b.push('}');
        }
        Value::List(l) => {
            b.push('[');
            let mut first = true;
            for o in l {
                if !first {
                    b.push(',');
                }
                first = false;
                write_into(b, o);
            }
            b.push(']');
        }
    }
}

fn quote(b: &mut String, s: &str) {
    b.push('"');
    for c in s.chars() {
        match c {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            c if (c as u32) < 0x20 => b.push_str(&format!("\\u{:04x}", c as u32)),
            c => b.push(c),
        }
    }
    b.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_in_the_maps_order() {
        let v = read(" {\"b\": [1, -2.5e3, true, null], \"a\": \"x\\u0041\\n\", \"b\": 3} ").unwrap();
        assert_eq!(write(&v), "{\"b\":3,\"a\":\"xA\\n\"}");
        assert_eq!(write(&read("[1.0, 1e10, 0.001, -0.0, 1E-5]").unwrap()), "[1.0,1.0E10,0.001,-0.0,1.0E-5]");
        assert_eq!(write(&Value::from("\u{1}\t\"\\é")), "\"\\u0001\\t\\\"\\\\é\"");
        assert_eq!(write(&Value::Double(f64::NAN)), "null");
        assert_eq!(read("+5").unwrap(), Value::Long(5));
        assert_eq!(read("\"\\ud800x\"").unwrap(), Value::from("?x"));
    }

    #[test]
    fn refusals_name_the_place() {
        let cases = [
            ("", "a value is missing at character 0"),
            ("{not json", "a key is a string at character 1"),
            ("[1 2]", "expected ']' at character 3"),
            ("\"ab", "a string is not closed at character 3"),
            ("\"a\u{1}\"", "a control character in a string at character 2"),
            ("\"\\x\"", "an unknown escape at character 2"),
            ("\"\\u12xy\"", "a \\u escape is not hex at character 3"),
            ("\"\\u1", "a \\u escape is short at character 3"),
            ("1 2", "text after the value at character 2"),
            ("-", "not a value at character 0"),
            ("1-2", "not a number at character 0"),
            ("99999999999999999999", "not a number at character 0"),
            ("tru", "not a value at character 0"),
            ("é", "not a value at character 0"),
        ];
        for (text, why) in cases {
            assert_eq!(read(text).unwrap_err().message, why, "{text}");
        }
        let deep = "[".repeat(34);
        assert_eq!(read(&deep).unwrap_err().message, "nested too deep at character 33");
    }
}
