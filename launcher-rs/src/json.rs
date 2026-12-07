//! The JSON the website and the release manifest speak (the launcher's `Json`): read into ordered maps, lists, strings,
//! longs, doubles, booleans and nulls, and written back as the launcher writes them.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    Str(String),
    List(Vec<Value>),
    Map(Map),
}

/// A `LinkedHashMap`: insertion order, a key put again keeping its place.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Map(pub Vec<(String, Value)>);

impl Map {
    pub fn new() -> Map {
        Map(Vec::new())
    }
    pub fn put(&mut self, k: &str, v: Value) {
        for e in self.0.iter_mut() {
            if e.0 == k {
                e.1 = v;
                return;
            }
        }
        self.0.push((k.to_string(), v));
    }
    pub fn with(mut self, k: &str, v: impl Into<Value>) -> Map {
        self.put(k, v.into());
        self
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.0.iter().find(|e| e.0 == k).map(|e| &e.1)
    }
    pub fn contains(&self, k: &str) -> bool {
        self.get(k).is_some()
    }

    /// `Json.string`.
    pub fn string(&self, k: &str) -> Result<String, String> {
        match self.get(k) {
            Some(Value::Str(s)) => Ok(s.clone()),
            _ => Err(format!("{} is not a string", k)),
        }
    }
    /// `Json.stringOr`.
    pub fn string_or(&self, k: &str, otherwise: Option<&str>) -> Option<String> {
        match self.get(k) {
            Some(Value::Str(s)) => Some(s.clone()),
            _ => otherwise.map(|s| s.to_string()),
        }
    }
    /// `Json.number`.
    pub fn number(&self, k: &str) -> Result<i64, String> {
        match self.get(k) {
            Some(Value::Long(n)) => Ok(*n),
            _ => Err(format!("{} is not a whole number", k)),
        }
    }
    /// `Json.map`.
    pub fn map(&self, k: &str) -> Result<&Map, String> {
        match self.get(k) {
            Some(Value::Map(m)) => Ok(m),
            _ => Err(format!("{} is not an object", k)),
        }
    }
    /// `Json.maps`.
    pub fn maps(&self, k: &str) -> Result<Vec<&Map>, String> {
        match self.get(k) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::List(l)) => l
                .iter()
                .map(|v| match v {
                    Value::Map(m) => Ok(m),
                    _ => Err(format!("{} holds a value that is not an object", k)),
                })
                .collect(),
            _ => Err(format!("{} is not a list", k)),
        }
    }
    /// `Json.strings`.
    pub fn strings(&self, k: &str) -> Result<Vec<String>, String> {
        match self.get(k) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::List(l)) => l
                .iter()
                .map(|v| match v {
                    Value::Str(s) => Ok(s.clone()),
                    _ => Err(format!("{} holds a value that is not a string", k)),
                })
                .collect(),
            _ => Err(format!("{} is not a list", k)),
        }
    }
    /// `Boolean.TRUE.equals(m.get(k))`.
    pub fn is_true(&self, k: &str) -> bool {
        matches!(self.get(k), Some(Value::Bool(true)))
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Str(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Str(s)
    }
}
impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::Long(n)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}
impl From<Map> for Value {
    fn from(m: Map) -> Value {
        Value::Map(m)
    }
}
impl From<Vec<Value>> for Value {
    fn from(l: Vec<Value>) -> Value {
        Value::List(l)
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(o: Option<T>) -> Value {
        match o {
            Some(v) => v.into(),
            None => Value::Null,
        }
    }
}

/// `text` read; Err for anything that is not one JSON value.
pub fn parse(text: &str) -> Result<Value, String> {
    let chars: Vec<u16> = text.encode_utf16().collect();
    let mut j = Parser { s: &chars, at: 0, depth: 0 };
    j.space();
    let v = j.value()?;
    j.space();
    if j.at != j.s.len() {
        return Err(j.error("text after the value"));
    }
    Ok(v)
}

/// `text`'s object.
pub fn object(text: &str) -> Result<Map, String> {
    match parse(text)? {
        Value::Map(m) => Ok(m),
        _ => Err("not a JSON object".into()),
    }
}

/// The most objects and lists one value nests: past it the text is refused, before reading it deeper would run out of
/// stack. The website's and the release's JSON nest a few deep.
pub const MAX_DEPTH: usize = 256;

struct Parser<'a> {
    s: &'a [u16],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn value(&mut self) -> Result<Value, String> {
        if self.at >= self.s.len() {
            return Err(self.error("a value"));
        }
        let c = self.s[self.at];
        match c {
            0x7B | 0x5B => {
                if self.depth == MAX_DEPTH {
                    return Err(self.error(&format!("no more than {} objects and lists nested", MAX_DEPTH)));
                }
                self.depth += 1;
                let v = if c == 0x7B { self.obj() } else { self.arr() };
                self.depth -= 1;
                v
            }
            0x22 => Ok(Value::Str(self.str()?)),
            0x74 => self.word("true", Value::Bool(true)),
            0x66 => self.word("false", Value::Bool(false)),
            0x6E => self.word("null", Value::Null),
            _ => {
                if c == b'-' as u16 || (b'0' as u16..=b'9' as u16).contains(&c) {
                    self.num()
                } else {
                    Err(self.error("a value"))
                }
            }
        }
    }

    fn obj(&mut self) -> Result<Value, String> {
        let mut m = Map::new();
        self.at += 1;
        self.space();
        if self.peek() == b'}' as u16 {
            self.at += 1;
            return Ok(Value::Map(m));
        }
        loop {
            self.space();
            if self.peek() != b'"' as u16 {
                return Err(self.error("a key"));
            }
            let k = self.str()?;
            self.space();
            self.expect(':')?;
            self.space();
            let v = self.value()?;
            m.put(&k, v);
            self.space();
            let c = self.next()?;
            if c == b'}' as u16 {
                return Ok(Value::Map(m));
            }
            if c != b',' as u16 {
                return Err(self.error("',' or '}'"));
            }
        }
    }

    fn arr(&mut self) -> Result<Value, String> {
        let mut l = Vec::new();
        self.at += 1;
        self.space();
        if self.peek() == b']' as u16 {
            self.at += 1;
            return Ok(Value::List(l));
        }
        loop {
            self.space();
            l.push(self.value()?);
            self.space();
            let c = self.next()?;
            if c == b']' as u16 {
                return Ok(Value::List(l));
            }
            if c != b',' as u16 {
                return Err(self.error("',' or ']'"));
            }
        }
    }

    fn str(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut b: Vec<u16> = Vec::new();
        loop {
            let c = self.next()?;
            if c == b'"' as u16 {
                return Ok(String::from_utf16_lossy(&b));
            }
            if c < 0x20 {
                return Err(self.error("no control character in a string"));
            }
            if c != b'\\' as u16 {
                b.push(c);
                continue;
            }
            let e = self.next()?;
            match e {
                0x22 | 0x5C | 0x2F => b.push(e),
                0x62 => b.push(8),
                0x66 => b.push(12),
                0x6E => b.push(10),
                0x72 => b.push(13),
                0x74 => b.push(9),
                0x75 => {
                    if self.at + 4 > self.s.len() {
                        return Err(self.error("four hex digits"));
                    }
                    let hex = String::from_utf16_lossy(&self.s[self.at..self.at + 4]);
                    match parse_hex4(&hex) {
                        Some(v) => b.push(v),
                        None => return Err(self.error("four hex digits")),
                    }
                    self.at += 4;
                }
                _ => return Err(self.error("an escape")),
            }
        }
    }

    fn num(&mut self) -> Result<Value, String> {
        let start = self.at;
        if self.peek() == b'-' as u16 {
            self.at += 1;
        }
        let mut fraction = false;
        while self.at < self.s.len() {
            let c = self.s[self.at];
            if (b'0' as u16..=b'9' as u16).contains(&c) {
                self.at += 1;
            } else if c == b'.' as u16 || c == b'e' as u16 || c == b'E' as u16 || c == b'+' as u16 || c == b'-' as u16 {
                fraction = true;
                self.at += 1;
            } else {
                break;
            }
        }
        let n = String::from_utf16_lossy(&self.s[start..self.at]);
        if fraction {
            java_parse_double(&n).map(Value::Double).ok_or_else(|| self.error("a number"))
        } else {
            n.parse::<i64>().map(Value::Long).map_err(|_| self.error("a number"))
        }
    }

    fn word(&mut self, w: &str, v: Value) -> Result<Value, String> {
        let wu: Vec<u16> = w.encode_utf16().collect();
        if self.s.len() < self.at + wu.len() || self.s[self.at..self.at + wu.len()] != wu[..] {
            return Err(self.error(w));
        }
        self.at += wu.len();
        Ok(v)
    }

    fn space(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], 0x20 | 0x09 | 0x0D | 0x0A) {
            self.at += 1;
        }
    }

    fn peek(&self) -> u16 {
        if self.at < self.s.len() { self.s[self.at] } else { 0 }
    }

    fn next(&mut self) -> Result<u16, String> {
        if self.at >= self.s.len() {
            return Err(self.error("more"));
        }
        self.at += 1;
        Ok(self.s[self.at - 1])
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.next()? != c as u16 {
            return Err(self.error(&format!("'{}'", c)));
        }
        Ok(())
    }

    fn error(&self, wanted: &str) -> String {
        format!("JSON: expected {} at {}", wanted, self.at)
    }
}

/// `Integer.parseInt(s, 16)` of four characters.
fn parse_hex4(s: &str) -> Option<u16> {
    let t = s.strip_prefix('+').unwrap_or(s);
    let neg = t.starts_with('-');
    let digits = if neg { &t[1..] } else { t };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = i32::from_str_radix(digits, 16).ok()?;
    Some((if neg { -v } else { v }) as u16)
}

/// `Double.parseDouble` of what the reader takes as a number: digits, `.`, `e`, `E`, `+` and `-`.
fn java_parse_double(s: &str) -> Option<f64> {
    if s.is_empty() || s.ends_with(['e', 'E', '+', '-']) {
        return None;
    }
    let ok = {
        let b = s.as_bytes();
        let mut i = 0;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let ds = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let int_digits = i - ds;
        let mut frac_digits = 0;
        if i < b.len() && b[i] == b'.' {
            i += 1;
            let fs = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            frac_digits = i - fs;
        }
        if int_digits + frac_digits == 0 {
            false
        } else {
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
                    i += 1;
                }
                let es = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == es {
                    return None;
                }
            }
            i == b.len()
        }
    };
    if !ok {
        return None;
    }
    s.parse::<f64>().ok()
}

/// `v` written as JSON on one line.
pub fn write(v: &Value) -> String {
    let mut b = String::new();
    write_to(&mut b, v, None);
    b
}

/// `v` written with each member and element on a line of its own, indented by two.
pub fn pretty(v: &Value) -> String {
    let mut b = String::new();
    write_to(&mut b, v, Some("\n"));
    b
}

fn write_to(b: &mut String, v: &Value, line: Option<&str>) {
    match v {
        Value::Null => b.push_str("null"),
        Value::Str(s) => quote(b, s),
        Value::Long(n) => b.push_str(&n.to_string()),
        Value::Double(d) => b.push_str(&java_double(*d)),
        Value::Bool(x) => b.push_str(if *x { "true" } else { "false" }),
        Value::Map(m) => {
            b.push('{');
            let inner = line.map(|l| format!("{}  ", l));
            let mut first = true;
            for (k, v) in &m.0 {
                if !first {
                    b.push(',');
                }
                first = false;
                if let Some(i) = &inner {
                    b.push_str(i);
                }
                quote(b, k);
                b.push_str(if inner.is_none() { ":" } else { ": " });
                write_to(b, v, inner.as_deref());
            }
            if let Some(l) = line {
                if !first {
                    b.push_str(l);
                }
            }
            b.push('}');
        }
        Value::List(l) => {
            b.push('[');
            let inner = line.map(|l| format!("{}  ", l));
            let mut first = true;
            for o in l {
                if !first {
                    b.push(',');
                }
                first = false;
                if let Some(i) = &inner {
                    b.push_str(i);
                }
                write_to(b, o, inner.as_deref());
            }
            if let Some(ln) = line {
                if !first {
                    b.push_str(ln);
                }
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

/// `Double.toString`.
pub fn java_double(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let sci = format!("{:e}", d.abs());
    let (mant, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent");
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let sign = if d < 0.0 { "-" } else { "" };
    let a = d.abs();
    if (1e-3..1e7).contains(&a) {
        let point = exp + 1;
        let s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point as usize >= digits.len() {
            format!("{}{}.0", digits, "0".repeat(point as usize - digits.len()))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        format!("{}{}", sign, s)
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{}{}.{}E{}", sign, &digits[..1], frac, exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_nested_too_deep_is_refused_before_the_stack_runs_out() {
        // Run through the json fuzz target, this overflowed the stack: each nested list a call deeper.
        assert!(parse(&"[".repeat(60_000)).is_err());
        assert!(parse(&"{\"a\":".repeat(60_000)).is_err());
        let deepest = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert_eq!(write(&parse(&deepest).unwrap()), deepest);
        let past = format!("[{}]", deepest);
        assert_eq!(
            parse(&past),
            Err(format!("JSON: expected no more than {} objects and lists nested at {}", MAX_DEPTH, MAX_DEPTH))
        );
    }
}
