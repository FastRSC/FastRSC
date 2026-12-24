//! JSON as the map's Java reads and writes it with Jackson 3's default `JsonMapper`: a tree read from text ([`Node`],
//! `readTree`) with Jackson's node kinds and its accessors' coercions (`path`, `get`, `asString`, `asInt`, `asLong`,
//! `asBoolean`, `isIntegralNumber`, …), and values written as `writeValueAsString` writes them ([`Value`]): compact, an
//! object's keys in the order given, strings escaped as Jackson escapes them, doubles as `Double.toString`.
//! `tests/vectors/json-vectors.txt`, Jackson's own answers, holds both to it.

use fastrsc_java::decimal::double_to_string;
use std::fmt::Write as _;

/// A node of a tree read: Jackson's `MissingNode`, `NullNode`, `BooleanNode`, `IntNode`, `LongNode`,
/// `BigIntegerNode` (its decimal text), `DoubleNode`, `StringNode`, `ArrayNode` and `ObjectNode` (its properties in the
/// order first read, a key read again keeping its place and taking the later value).
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Missing,
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Big(String),
    Double(f64),
    Str(String),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

/// Jackson's `JsonNodeException`: an accessor that cannot coerce its node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeError(pub String);

/// Why text did not read as JSON, by Jackson's exception: `MismatchedInputException` (content after the value),
/// `UnexpectedEndOfInputException` (the text ended within a value), `StreamReadException` (anything else).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    Mismatched,
    UnexpectedEnd,
    StreamRead(String),
}

impl ReadError {
    /// The Java exception's simple name.
    pub fn class(&self) -> &'static str {
        match self {
            ReadError::Mismatched => "MismatchedInputException",
            ReadError::UnexpectedEnd => "UnexpectedEndOfInputException",
            ReadError::StreamRead(_) => "StreamReadException",
        }
    }
}

static MISSING: Node = Node::Missing;

/// The deepest nesting read: Jackson's `StreamReadConstraints` default.
const MAX_DEPTH: usize = 1000;

impl Node {
    /// `ObjectMapper.readTree(text)`: none but white space reads as the missing node.
    pub fn parse(text: &str) -> Result<Node, ReadError> {
        let mut p = Parser { b: text.as_bytes(), at: 0, depth: 0 };
        p.space();
        if p.at == p.b.len() {
            return Ok(Node::Missing);
        }
        let n = p.value()?;
        p.space();
        if p.at != p.b.len() {
            return Err(ReadError::Mismatched);
        }
        Ok(n)
    }

    /// `readTree(byte[])`: the bytes as UTF-8, malformed sequences refused.
    pub fn parse_bytes(bytes: &[u8]) -> Result<Node, ReadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ReadError::StreamRead("invalid UTF-8".into()))?;
        Node::parse(text)
    }

    /// `path(name)`: the property, else the missing node.
    pub fn path(&self, name: &str) -> &Node {
        self.get(name).unwrap_or(&MISSING)
    }

    /// `path(index)`: the element, else the missing node.
    pub fn at(&self, index: usize) -> &Node {
        self.get_index(index).unwrap_or(&MISSING)
    }

    /// `get(name)`: an object's property; none for none and for any other node.
    pub fn get(&self, name: &str) -> Option<&Node> {
        match self {
            Node::Object(p) => p.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `get(index)`: an array's element; none past its end and for any other node.
    pub fn get_index(&self, index: usize) -> Option<&Node> {
        match self {
            Node::Array(a) => a.get(index),
            _ => None,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn has_non_null(&self, name: &str) -> bool {
        self.get(name).is_some_and(|n| !n.is_null())
    }

    /// The elements of an array, the values of an object, else none: Jackson's iteration.
    pub fn elements(&self) -> Box<dyn Iterator<Item = &Node> + '_> {
        match self {
            Node::Array(a) => Box::new(a.iter()),
            Node::Object(p) => Box::new(p.iter().map(|(_, v)| v)),
            _ => Box::new(std::iter::empty()),
        }
    }

    /// An object's properties in order; none for any other node.
    pub fn properties(&self) -> &[(String, Node)] {
        match self {
            Node::Object(p) => p,
            _ => &[],
        }
    }

    pub fn size(&self) -> usize {
        match self {
            Node::Array(a) => a.len(),
            Node::Object(p) => p.len(),
            _ => 0,
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Node::Missing)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Node::Null)
    }

    pub fn is_array(&self) -> bool {
        matches!(self, Node::Array(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Node::Object(_))
    }

    pub fn is_integral_number(&self) -> bool {
        matches!(self, Node::Int(_) | Node::Long(_) | Node::Big(_))
    }

    pub fn is_int(&self) -> bool {
        matches!(self, Node::Int(_))
    }

    pub fn is_long(&self) -> bool {
        matches!(self, Node::Long(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Node::Str(_))
    }

    pub fn is_boolean(&self) -> bool {
        matches!(self, Node::Bool(_))
    }

    /// The value as Jackson writes a scalar's text; none for a container.
    fn scalar_text(&self) -> Option<String> {
        match self {
            Node::Missing | Node::Null => Some(String::new()),
            Node::Bool(b) => Some(b.to_string()),
            Node::Int(n) => Some(n.to_string()),
            Node::Long(n) => Some(n.to_string()),
            Node::Big(s) => Some(s.clone()),
            Node::Double(d) => Some(double_to_string(*d)),
            Node::Str(s) => Some(s.clone()),
            Node::Array(_) | Node::Object(_) => None,
        }
    }

    /// `asString()`: a scalar's text, "" for null and missing; a container fails.
    pub fn as_string(&self) -> Result<String, NodeError> {
        self.scalar_text().ok_or_else(|| NodeError(format!("{} cannot be read as a String", self.kind())))
    }

    /// `asString(default)`: `default` for null, missing and a container.
    pub fn as_string_or(&self, default: &str) -> String {
        match self {
            Node::Missing | Node::Null => default.to_string(),
            _ => self.scalar_text().unwrap_or_else(|| default.to_string()),
        }
    }

    /// The long a node coerces to, if it can: a number that fits (a double cut to its whole part), a string that
    /// reads as one.
    fn long_value(&self) -> Option<i64> {
        match self {
            Node::Int(n) => Some(i64::from(*n)),
            Node::Long(n) => Some(*n),
            Node::Big(_) => None,
            Node::Double(d) => {
                if d.is_finite() && *d >= -9.223_372_036_854_776E18 && *d < 9.223_372_036_854_776E18 {
                    Some(*d as i64)
                } else {
                    None
                }
            }
            Node::Str(s) => parse_whole(s),
            _ => None,
        }
    }

    fn int_value(&self) -> Option<i32> {
        match self {
            Node::Double(d) => {
                if d.is_finite() && *d > -2_147_483_649.0 && *d < 2_147_483_648.0 {
                    Some(*d as i32)
                } else {
                    None
                }
            }
            _ => self.long_value().and_then(|n| i32::try_from(n).ok()),
        }
    }

    /// `asLong()`: 0 for null and missing; a node that does not coerce fails.
    pub fn as_long(&self) -> Result<i64, NodeError> {
        match self {
            Node::Missing | Node::Null => Ok(0),
            _ => self.long_value().ok_or_else(|| NodeError(format!("{} cannot be read as a long", self.kind()))),
        }
    }

    /// `asLong(default)`.
    pub fn as_long_or(&self, default: i64) -> i64 {
        self.long_value().unwrap_or(default)
    }

    /// `asInt()`: 0 for null and missing; a node that does not coerce fails.
    pub fn as_int(&self) -> Result<i32, NodeError> {
        match self {
            Node::Missing | Node::Null => Ok(0),
            _ => self.int_value().ok_or_else(|| NodeError(format!("{} cannot be read as an int", self.kind()))),
        }
    }

    /// `asInt(default)`.
    pub fn as_int_or(&self, default: i32) -> i32 {
        self.int_value().unwrap_or(default)
    }

    /// `asBoolean(default)`: a boolean, a whole number not 0, the strings "true" and "false"; else `default`.
    pub fn as_boolean_or(&self, default: bool) -> bool {
        match self {
            Node::Bool(b) => *b,
            Node::Int(n) => *n != 0,
            Node::Long(n) => *n != 0,
            Node::Big(s) => s.trim_start_matches('-') != "0",
            Node::Str(s) if s == "true" => true,
            Node::Str(s) if s == "false" => false,
            _ => default,
        }
    }

    /// `getNodeType()`'s name.
    pub fn kind(&self) -> &'static str {
        match self {
            Node::Missing => "MISSING",
            Node::Null => "NULL",
            Node::Bool(_) => "BOOLEAN",
            Node::Int(_) | Node::Long(_) | Node::Big(_) | Node::Double(_) => "NUMBER",
            Node::Str(_) => "STRING",
            Node::Array(_) => "ARRAY",
            Node::Object(_) => "OBJECT",
        }
    }

    /// `toString()`: the node written compact; the missing node as nothing.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        match self {
            Node::Missing => {}
            Node::Null => out.push_str("null"),
            Node::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Node::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Node::Long(n) => {
                let _ = write!(out, "{n}");
            }
            Node::Big(s) => out.push_str(s),
            Node::Double(d) => write_double(*d, out),
            Node::Str(s) => write_string(s, out),
            Node::Array(a) => {
                out.push('[');
                for (i, n) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    n.write(out);
                }
                out.push(']');
            }
            Node::Object(p) => {
                out.push('{');
                for (i, (k, v)) in p.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// A string read as a whole number as Jackson's coercion reads it: an optional sign and decimal digits, within a long.
fn parse_whole(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok()
}

/// A value as `writeValueAsString` writes it: `Raw` is JSON written already, put in as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Double(f64),
    Str(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
    Raw(String),
}

impl Value {
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(s.into())
    }

    /// An object of `fields`, in order.
    pub fn object(fields: Vec<(&str, Value)>) -> Value {
        Value::Object(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    pub fn write(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Value::Double(d) => write_double(*d, out),
            Value::Str(s) => write_string(s, out),
            Value::Raw(s) => out.push_str(s),
            Value::Array(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Value::Object(p) => {
                out.push('{');
                for (i, (k, v)) in p.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }

    /// The property `key` of an object; none for none.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(p) => p.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// A double as Jackson writes it: `Double.toString`, a value that is not finite quoted.
fn write_double(d: f64, out: &mut String) {
    if d.is_finite() {
        out.push_str(&double_to_string(d));
    } else {
        out.push('"');
        out.push_str(&double_to_string(d));
        out.push('"');
    }
}

/// `s` quoted as Jackson quotes it: `"` and `\` escaped, the characters below 0x20 as `\b \t \n \f \r` or `\u00XX`
/// in upper-case hex, every other character as it is.
pub fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `writeValueAsString` of a string.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    write_string(s, &mut out);
    out
}

struct Parser<'a> {
    b: &'a [u8],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.at < self.b.len() && matches!(self.b[self.at], b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn bad(&self, why: &str) -> ReadError {
        ReadError::StreamRead(format!("{why} at {}", self.at))
    }

    fn value(&mut self) -> Result<Node, ReadError> {
        match self.peek() {
            None => Err(ReadError::UnexpectedEnd),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Node::Str(self.string()?)),
            Some(b't') => self.word("true", Node::Bool(true)),
            Some(b'f') => self.word("false", Node::Bool(false)),
            Some(b'n') => self.word("null", Node::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.bad("an unexpected character")),
        }
    }

    fn word(&mut self, w: &str, n: Node) -> Result<Node, ReadError> {
        let end = self.at + w.len();
        if self.b.len() >= end && &self.b[self.at..end] == w.as_bytes() {
            let follows = self.b.get(end).copied();
            if follows.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(self.bad("an unrecognized token"));
            }
            self.at = end;
            return Ok(n);
        }
        Err(self.bad("an unrecognized token"))
    }

    fn deeper(&mut self) -> Result<(), ReadError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { Err(self.bad("nesting too deep")) } else { Ok(()) }
    }

    fn object(&mut self) -> Result<Node, ReadError> {
        self.deeper()?;
        self.at += 1;
        let mut props: Vec<(String, Node)> = Vec::new();
        // Each key's place in `props`, so that a key read again is found at once.
        let mut places: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        self.space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Node::Object(props));
        }
        loop {
            self.space();
            match self.peek() {
                None => return Err(ReadError::UnexpectedEnd),
                Some(b'"') => {}
                Some(_) => return Err(self.bad("a property name expected")),
            }
            let k = self.string()?;
            self.space();
            match self.peek() {
                None => return Err(ReadError::UnexpectedEnd),
                Some(b':') => self.at += 1,
                Some(_) => return Err(self.bad("a colon expected")),
            }
            self.space();
            let v = self.value()?;
            match places.get(&k) {
                Some(&at) => props[at].1 = v,
                None => {
                    places.insert(k.clone(), props.len());
                    props.push((k, v));
                }
            }
            self.space();
            match self.peek() {
                None => return Err(ReadError::UnexpectedEnd),
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Node::Object(props));
                }
                Some(_) => return Err(self.bad("a comma or the object's end expected")),
            }
        }
    }

    fn array(&mut self) -> Result<Node, ReadError> {
        self.deeper()?;
        self.at += 1;
        let mut out = Vec::new();
        self.space();
        if self.peek() == Some(b']') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Node::Array(out));
        }
        loop {
            self.space();
            if self.peek() == Some(b']') {
                return Err(self.bad("a value expected"));
            }
            out.push(self.value()?);
            self.space();
            match self.peek() {
                None => return Err(ReadError::UnexpectedEnd),
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Node::Array(out));
                }
                Some(_) => return Err(self.bad("a comma or the array's end expected")),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, ReadError> {
        if self.at + 4 > self.b.len() {
            return Err(ReadError::UnexpectedEnd);
        }
        let mut v = 0u32;
        for i in 0..4 {
            let d = (self.b[self.at + i] as char).to_digit(16).ok_or_else(|| self.bad("a hex digit expected"))?;
            v = v << 4 | d;
        }
        self.at += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, ReadError> {
        self.at += 1;
        let mut out = String::new();
        let mut run = self.at;
        loop {
            let Some(c) = self.peek() else { return Err(ReadError::UnexpectedEnd) };
            match c {
                b'"' => {
                    out.push_str(std::str::from_utf8(&self.b[run..self.at]).map_err(|_| self.bad("bad UTF-8"))?);
                    self.at += 1;
                    return Ok(out);
                }
                b'\\' => {
                    out.push_str(std::str::from_utf8(&self.b[run..self.at]).map_err(|_| self.bad("bad UTF-8"))?);
                    self.at += 1;
                    let Some(e) = self.peek() else { return Err(ReadError::UnexpectedEnd) };
                    self.at += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u)
                                && self.b.get(self.at) == Some(&b'\\')
                                && self.b.get(self.at + 1) == Some(&b'u')
                            {
                                let save = self.at;
                                self.at += 2;
                                let low = self.hex4()?;
                                if (0xDC00..0xE000).contains(&low) {
                                    let cp = 0x10000 + ((u - 0xD800) << 10) + (low - 0xDC00);
                                    out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                } else {
                                    out.push('\u{FFFD}');
                                    self.at = save;
                                }
                            } else {
                                out.push(char::from_u32(u).unwrap_or('\u{FFFD}'));
                            }
                        }
                        _ => return Err(self.bad("an unrecognized escape")),
                    }
                    run = self.at;
                }
                c if c < 0x20 => return Err(self.bad("an unescaped control character")),
                _ => self.at += 1,
            }
        }
    }

    fn number(&mut self) -> Result<Node, ReadError> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        let int_start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        let int_len = self.at - int_start;
        if int_len == 0 {
            return Err(self.bad("a digit expected"));
        }
        if int_len > 1 && self.b[int_start] == b'0' {
            return Err(self.bad("a leading zero"));
        }
        let mut fraction = false;
        if self.peek() == Some(b'.') {
            fraction = true;
            self.at += 1;
            let f = self.at;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.at += 1;
            }
            if self.at == f {
                return Err(self.bad("a digit expected"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            fraction = true;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            let e = self.at;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.at += 1;
            }
            if self.at == e {
                return Err(self.bad("a digit expected"));
            }
        }
        if self.peek().is_some_and(|c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
            return Err(self.bad("an unexpected character in a number"));
        }
        let text = std::str::from_utf8(&self.b[start..self.at]).expect("ASCII");
        if fraction {
            return text.parse::<f64>().map(Node::Double).map_err(|_| self.bad("a number"));
        }
        if let Ok(n) = text.parse::<i32>() {
            return Ok(Node::Int(n));
        }
        if let Ok(n) = text.parse::<i64>() {
            return Ok(Node::Long(n));
        }
        // BigInteger's text: no "-0" can reach here, nor a leading zero.
        Ok(Node::Big(text.to_string()))
    }
}
