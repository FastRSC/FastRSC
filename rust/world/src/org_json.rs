//! `org.json` 20190722, the version in upstream's `server/lib`, as far as the loaders use it: `JSONTokener`'s lenient
//! reading, `JSONObject`'s hash-ordered keys, and the getters' coercions with their messages.
//!
//! Text is read as Java reads it, a UTF-16 unit at a time, so an error's position counts units. A string that ends up
//! holding a lone surrogate (from a `\u` escape) has it replaced by U+FFFD, since `String` cannot hold one.

use std::fmt;

use fastrsc_java::{HashMap, decimal, number, string};

/// `org.json.JSONException`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JSONException {
    pub message: String,
}

impl JSONException {
    fn new(message: impl Into<String>) -> JSONException {
        JSONException { message: message.into() }
    }
}

/// `Throwable.toString`.
impl fmt::Display for JSONException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "org.json.JSONException: {}", self.message)
    }
}

impl std::error::Error for JSONException {}

/// A value a `JSONObject` or `JSONArray` holds: `Null` is `JSONObject.NULL`.
pub enum Value {
    Null,
    Boolean(bool),
    Integer(i32),
    Long(i64),
    Double(f64),
    String(String),
    Object(JSONObject),
    Array(JSONArray),
}

/// What `JSONObject.stringToNumber` makes of text: the `Number` whose `intValue` and `longValue` the getters take.
enum Number {
    Double(f64),
    /// An `Integer`, a `Long`, a `BigInteger` or a `BigDecimal` cut to an integer: its low 64 bits.
    Integral(i64),
}

impl Number {
    fn int_value(&self) -> i32 {
        match *self {
            Number::Double(d) => d as i32,
            Number::Integral(v) => v as i32,
        }
    }

    fn long_value(&self) -> i64 {
        match *self {
            Number::Double(d) => d as i64,
            Number::Integral(v) => v,
        }
    }
}

/// The low 64 bits of the integer `digits` spell, each a `Character.digit`; `None` for anything else.
fn low_bits(digits: &str) -> Option<i64> {
    let mut v = 0i64;
    for c in digits.chars() {
        let d = fastrsc_java::character::digit(c as u32, 10);
        if d < 0 {
            return None;
        }
        v = v.wrapping_mul(10).wrapping_add(d as i64);
    }
    Some(v)
}

/// `new BigInteger(val).longValue()`, for text that starts with a digit or a minus sign.
fn big_integer(val: &str) -> Option<i64> {
    let (negative, digits) = match val.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, val),
    };
    if digits.is_empty() {
        return None;
    }
    let v = low_bits(digits)?;
    Some(if negative { v.wrapping_neg() } else { v })
}

/// `new BigDecimal(val).longValue()`: the value cut toward zero, its low 64 bits.
fn big_decimal(val: &str) -> Option<i64> {
    let (negative, rest) = match val.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, val.strip_prefix('+').unwrap_or(val)),
    };
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(i) => {
            let text = &rest[i + 1..];
            let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
            if digits.is_empty() || digits.chars().count() > 10 {
                return None;
            }
            let magnitude = low_bits(digits)?;
            if magnitude > i32::MAX as i64 {
                return None;
            }
            (&rest[..i], if text.starts_with('-') { -magnitude } else { magnitude })
        }
        None => (rest, 0),
    };
    let (whole, fraction) = match mantissa.find('.') {
        Some(i) => (&mantissa[..i], &mantissa[i + 1..]),
        None => (mantissa, ""),
    };
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    low_bits(whole)?;
    low_bits(fraction)?;
    // The digits of the integer part: the mantissa's, the point moved by the exponent.
    let digits: Vec<char> = whole.chars().chain(fraction.chars()).collect();
    let point = whole.chars().count() as i64 + exponent;
    let mut v = 0i64;
    if point > 0 {
        let kept = (point as usize).min(digits.len());
        v = low_bits(&digits[..kept].iter().collect::<String>())?;
        // A power of ten past the sixty-fourth has no low bits left.
        for _ in 0..(point as usize - kept).min(64) {
            v = v.wrapping_mul(10);
        }
    }
    Some(if negative { v.wrapping_neg() } else { v })
}

fn is_decimal_notation(val: &str) -> bool {
    val.contains('.') || val.contains('e') || val.contains('E') || val == "-0"
}

/// `JSONObject.stringToNumber`: `None` where it throws.
fn string_to_number(val: &str) -> Option<Number> {
    let initial = val.encode_utf16().next()?;
    if !((b'0' as u16..=b'9' as u16).contains(&initial) || initial == b'-' as u16) {
        return None;
    }
    if is_decimal_notation(val) {
        if string::length(val) > 14 {
            return big_decimal(val).map(Number::Integral);
        }
        let d = decimal::parse_double(val).ok()?;
        if d.is_infinite() || d.is_nan() {
            return big_decimal(val).map(Number::Integral);
        }
        return Some(Number::Double(d));
    }
    big_integer(val).map(Number::Integral)
}

/// `JSONObject.stringToValue`.
pub fn string_to_value(s: &str) -> Value {
    if s.is_empty() {
        return Value::String(String::new());
    }
    if string::equals_ignore_case("true", s) {
        return Value::Boolean(true);
    }
    if string::equals_ignore_case("false", s) {
        return Value::Boolean(false);
    }
    if string::equals_ignore_case("null", s) {
        return Value::Null;
    }
    // If it might be a number, try converting it. If a number cannot be produced, then the value will just be a string.
    let initial = s.as_bytes()[0];
    if initial.is_ascii_digit() || initial == b'-' {
        if is_decimal_notation(s) {
            if let Ok(d) = decimal::parse_double(s)
                && !d.is_infinite()
                && !d.is_nan()
            {
                return Value::Double(d);
            }
        } else if let Ok(l) = number::parse_long(s, 10)
            && s == l.to_string()
        {
            return if l == l as i32 as i64 { Value::Integer(l as i32) } else { Value::Long(l) };
        }
    }
    Value::String(s.to_string())
}

/// `JSONObject.quote`.
pub fn quote(s: &str) -> String {
    let mut w = String::from("\"");
    let mut c = 0u16;
    for unit in s.encode_utf16() {
        let b = c;
        c = unit;
        match c {
            0x5c | 0x22 => {
                w.push('\\');
                w.push(c as u8 as char);
            }
            0x2f => {
                if b == b'<' as u16 {
                    w.push('\\');
                }
                w.push('/');
            }
            0x08 => w.push_str("\\b"),
            0x09 => w.push_str("\\t"),
            0x0a => w.push_str("\\n"),
            0x0c => w.push_str("\\f"),
            0x0d => w.push_str("\\r"),
            _ => {
                if c < 0x20 || (0x80..0xa0).contains(&c) || (0x2000..0x2100).contains(&c) {
                    w.push_str(&format!("\\u{c:04x}"));
                } else {
                    push_unit(&mut w, c);
                }
            }
        }
    }
    // Units are pushed one at a time, so a pair's halves are joined again here.
    let w = rejoin(w);
    w + "\""
}

/// A UTF-16 unit as the private-use character that stands for it until [`rejoin`]; a unit that is no surrogate as
/// itself.
fn push_unit(out: &mut String, unit: u16) {
    match char::from_u32(unit as u32) {
        Some(c) => out.push(c),
        None => out.push(char::from_u32(0xF0000 + unit as u32).expect("a private-use character")),
    }
}

fn rejoin(s: String) -> String {
    if !s.chars().any(|c| (0xFD800..=0xFDFFF).contains(&(c as u32))) {
        return s;
    }
    let units: Vec<u16> = s
        .chars()
        .flat_map(|c| {
            let cp = c as u32;
            if (0xFD800..=0xFDFFF).contains(&cp) {
                vec![(cp - 0xF0000) as u16]
            } else {
                let mut buffer = [0u16; 2];
                c.encode_utf16(&mut buffer).to_vec()
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

impl Value {
    /// `Object.toString` of the value: `None` where a `JSONObject`'s or `JSONArray`'s answers null.
    fn to_java_string(&self) -> Option<String> {
        Some(match self {
            Value::Null => "null".to_string(),
            Value::Boolean(b) => b.to_string(),
            Value::Integer(i) => i.to_string(),
            Value::Long(l) => l.to_string(),
            Value::Double(d) => decimal::double_to_string(*d),
            Value::String(s) => s.clone(),
            Value::Object(_) | Value::Array(_) => {
                let mut out = String::new();
                self.write(&mut out).ok()?;
                out
            }
        })
    }

    /// `JSONObject.writeValue` with no indentation.
    fn write(&self, out: &mut String) -> Result<(), JSONException> {
        match self {
            Value::Null => out.push_str("null"),
            Value::Boolean(b) => out.push_str(&b.to_string()),
            Value::Integer(i) => out.push_str(&i.to_string()),
            Value::Long(l) => out.push_str(&l.to_string()),
            Value::Double(d) => {
                if d.is_infinite() || d.is_nan() {
                    return Err(JSONException::new("JSON does not allow non-finite numbers."));
                }
                // JSONObject.numberToString: a decimal without an exponent loses its trailing zeros and point.
                let mut s = decimal::double_to_string(*d);
                if s.contains('.') && !s.contains('e') && !s.contains('E') {
                    while s.ends_with('0') {
                        s.pop();
                    }
                    if s.ends_with('.') {
                        s.pop();
                    }
                }
                out.push_str(&s);
            }
            Value::String(s) => out.push_str(&quote(s)),
            Value::Object(o) => {
                out.push('{');
                for (i, (k, v)) in o.map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&quote(k));
                    out.push(':');
                    v.write(out)?;
                }
                out.push('}');
            }
            Value::Array(a) => {
                out.push('[');
                for (i, v) in a.list.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out)?;
                }
                out.push(']');
            }
        }
        Ok(())
    }

    /// `JSONObject.testValidity`.
    fn test_validity(&self) -> Result<(), JSONException> {
        match self {
            Value::Double(d) if d.is_infinite() || d.is_nan() => {
                Err(JSONException::new("JSON does not allow non-finite numbers."))
            }
            _ => Ok(()),
        }
    }
}

/// `org.json.JSONObject`: its keys in a `HashMap`, so in hash order.
#[derive(Default)]
pub struct JSONObject {
    map: HashMap<String, Value>,
}

impl JSONObject {
    pub fn new() -> JSONObject {
        JSONObject { map: HashMap::new() }
    }

    /// `new JSONObject(String)`.
    pub fn parse(source: &str) -> Result<JSONObject, JSONException> {
        let units: Vec<u16> = source.encode_utf16().collect();
        JSONObject::from_tokener(&mut JSONTokener::new(&units))
    }

    /// `new JSONObject(JSONTokener)`.
    fn from_tokener(x: &mut JSONTokener<'_>) -> Result<JSONObject, JSONException> {
        let mut o = JSONObject::new();
        if x.next_clean() != b'{' as u16 {
            return Err(x.syntax_error("A JSONObject text must begin with '{'"));
        }
        loop {
            let c = x.next_clean();
            let key = match c {
                0 => return Err(x.syntax_error("A JSONObject text must end with '}'")),
                0x7d => return Ok(o),
                _ => {
                    x.back()?;
                    x.next_value()?.to_java_string()
                }
            };
            // The key is followed by ':'.
            let c = x.next_clean();
            if c != b':' as u16 {
                return Err(x.syntax_error("Expected a ':' after a key"));
            }
            if let Some(key) = key {
                if o.opt(&key).is_some() {
                    return Err(x.syntax_error(&format!("Duplicate key \"{key}\"")));
                }
                let value = x.next_value()?;
                o.put(key, value)?;
            }
            // Pairs are separated by ','.
            match x.next_clean() {
                0x3b | 0x2c => {
                    if x.next_clean() == b'}' as u16 {
                        return Ok(o);
                    }
                    x.back()?;
                }
                0x7d => return Ok(o),
                _ => return Err(x.syntax_error("Expected a ',' or '}'")),
            }
        }
    }

    pub fn opt(&self, key: &str) -> Option<&Value> {
        self.map.get(&key.to_string())
    }

    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(&key.to_string())
    }

    pub fn put(&mut self, key: String, value: Value) -> Result<(), JSONException> {
        value.test_validity()?;
        self.map.put(key, value);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// `JSONObject.getNames`: the keys in the map's order; `None` for an empty object, where it answers null.
    pub fn get_names(&self) -> Option<Vec<&str>> {
        if self.map.is_empty() { None } else { Some(self.map.keys().map(String::as_str).collect()) }
    }

    pub fn get(&self, key: &str) -> Result<&Value, JSONException> {
        self.opt(key).ok_or_else(|| JSONException::new(format!("JSONObject[{}] not found.", quote(key))))
    }

    pub fn get_boolean(&self, key: &str) -> Result<bool, JSONException> {
        match self.get(key)? {
            Value::Boolean(b) => Ok(*b),
            Value::String(s) if string::equals_ignore_case(s, "false") => Ok(false),
            Value::String(s) if string::equals_ignore_case(s, "true") => Ok(true),
            _ => Err(JSONException::new(format!("JSONObject[{}] is not a Boolean.", quote(key)))),
        }
    }

    fn get_number(&self, key: &str) -> Result<Number, JSONException> {
        let number = match self.get(key)? {
            Value::Integer(i) => Some(Number::Integral(*i as i64)),
            Value::Long(l) => Some(Number::Integral(*l)),
            Value::Double(d) => Some(Number::Double(*d)),
            Value::String(s) => string_to_number(s),
            // The text of any other value starts with no digit.
            Value::Null | Value::Boolean(_) | Value::Object(_) | Value::Array(_) => None,
        };
        number.ok_or_else(|| JSONException::new(format!("JSONObject[{}] is not a number.", quote(key))))
    }

    pub fn get_int(&self, key: &str) -> Result<i32, JSONException> {
        Ok(self.get_number(key)?.int_value())
    }

    pub fn get_long(&self, key: &str) -> Result<i64, JSONException> {
        Ok(self.get_number(key)?.long_value())
    }

    pub fn get_string(&self, key: &str) -> Result<&str, JSONException> {
        match self.get(key)? {
            Value::String(s) => Ok(s),
            _ => Err(JSONException::new(format!("JSONObject[{}] not a string.", quote(key)))),
        }
    }

    pub fn get_json_array(&self, key: &str) -> Result<&JSONArray, JSONException> {
        match self.get(key)? {
            Value::Array(a) => Ok(a),
            _ => Err(JSONException::new(format!("JSONObject[{}] is not a JSONArray.", quote(key)))),
        }
    }

    pub fn get_json_object(&self, key: &str) -> Result<&JSONObject, JSONException> {
        match self.get(key)? {
            Value::Object(o) => Ok(o),
            _ => Err(JSONException::new(format!("JSONObject[{}] is not a JSONObject.", quote(key)))),
        }
    }
}

/// `org.json.JSONArray`.
#[derive(Default)]
pub struct JSONArray {
    list: Vec<Value>,
}

impl JSONArray {
    pub fn new() -> JSONArray {
        JSONArray { list: Vec::new() }
    }

    /// `new JSONArray(JSONTokener)`.
    fn from_tokener(x: &mut JSONTokener<'_>) -> Result<JSONArray, JSONException> {
        let mut a = JSONArray::new();
        if x.next_clean() != b'[' as u16 {
            return Err(x.syntax_error("A JSONArray text must start with '['"));
        }
        let mut next_char = x.next_clean();
        if next_char == 0 {
            // array is unclosed. No ']' found, instead EOF
            return Err(x.syntax_error("Expected a ',' or ']'"));
        }
        if next_char != b']' as u16 {
            x.back()?;
            loop {
                if x.next_clean() == b',' as u16 {
                    x.back()?;
                    a.list.push(Value::Null);
                } else {
                    x.back()?;
                    a.list.push(x.next_value()?);
                }
                match x.next_clean() {
                    0 => return Err(x.syntax_error("Expected a ',' or ']'")),
                    0x2c => {
                        next_char = x.next_clean();
                        if next_char == 0 {
                            return Err(x.syntax_error("Expected a ',' or ']'"));
                        }
                        if next_char == b']' as u16 {
                            return Ok(a);
                        }
                        x.back()?;
                    }
                    0x5d => return Ok(a),
                    _ => return Err(x.syntax_error("Expected a ',' or ']'")),
                }
            }
        }
        Ok(a)
    }

    pub fn length(&self) -> usize {
        self.list.len()
    }

    pub fn put(&mut self, value: Value) -> Result<(), JSONException> {
        value.test_validity()?;
        self.list.push(value);
        Ok(())
    }

    pub fn get(&self, index: usize) -> Result<&Value, JSONException> {
        self.list.get(index).ok_or_else(|| JSONException::new(format!("JSONArray[{index}] not found.")))
    }

    pub fn get_json_object(&self, index: usize) -> Result<&JSONObject, JSONException> {
        match self.get(index)? {
            Value::Object(o) => Ok(o),
            _ => Err(JSONException::new(format!("JSONArray[{index}] is not a JSONObject."))),
        }
    }

    /// `getInt(index)`: a number's `intValue`, else the text as `Integer.parseInt` reads it.
    pub fn get_int(&self, index: usize) -> Result<i32, JSONException> {
        let not = || JSONException::new(format!("JSONArray[{index}] is not a number."));
        match self.get(index)? {
            Value::Integer(i) => Ok(*i),
            Value::Long(l) => Ok(*l as i32),
            Value::Double(d) => Ok(*d as i32),
            Value::String(s) => number::parse_int(s, 10).map_err(|_| not()),
            Value::Null | Value::Boolean(_) | Value::Object(_) | Value::Array(_) => Err(not()),
        }
    }

    /// `getString(index)`: a string only.
    pub fn get_string(&self, index: usize) -> Result<&str, JSONException> {
        match self.get(index)? {
            Value::String(s) => Ok(s),
            _ => Err(JSONException::new(format!("JSONArray[{index}] not a string."))),
        }
    }
}

/// `org.json.JSONTokener` over a string's UTF-16 units.
struct JSONTokener<'a> {
    units: &'a [u16],
    at: usize,
    character: i64,
    eof: bool,
    index: i64,
    line: i64,
    previous: u16,
    use_previous: bool,
    character_previous_line: i64,
}

impl JSONTokener<'_> {
    fn new(units: &[u16]) -> JSONTokener<'_> {
        JSONTokener {
            units,
            at: 0,
            character: 1,
            eof: false,
            index: 0,
            line: 1,
            previous: 0,
            use_previous: false,
            character_previous_line: 0,
        }
    }

    fn back(&mut self) -> Result<(), JSONException> {
        if self.use_previous || self.index <= 0 {
            return Err(JSONException::new("Stepping back two steps is not supported"));
        }
        self.decrement_indexes();
        self.use_previous = true;
        self.eof = false;
        Ok(())
    }

    fn decrement_indexes(&mut self) {
        self.index -= 1;
        if self.previous == b'\r' as u16 || self.previous == b'\n' as u16 {
            self.line -= 1;
            self.character = self.character_previous_line;
        } else if self.character > 0 {
            self.character -= 1;
        }
    }

    fn end(&self) -> bool {
        self.eof && !self.use_previous
    }

    /// The next unit; 0 at the end of the text, and at a NUL in it, which the reader's `read() <= 0` takes for the
    /// end without stepping back over it.
    fn next(&mut self) -> u16 {
        let c = if self.use_previous {
            self.use_previous = false;
            self.previous
        } else if self.at < self.units.len() {
            self.at += 1;
            self.units[self.at - 1]
        } else {
            0
        };
        if c == 0 {
            self.eof = true;
            return 0;
        }
        self.increment_indexes(c);
        self.previous = c;
        self.previous
    }

    fn increment_indexes(&mut self, c: u16) {
        self.index += 1;
        if c == b'\r' as u16 {
            self.line += 1;
            self.character_previous_line = self.character;
            self.character = 0;
        } else if c == b'\n' as u16 {
            if self.previous != b'\r' as u16 {
                self.line += 1;
                self.character_previous_line = self.character;
            }
            self.character = 0;
        } else {
            self.character += 1;
        }
    }

    fn next_n(&mut self, n: usize) -> Result<Vec<u16>, JSONException> {
        let mut chars = Vec::with_capacity(n);
        while chars.len() < n {
            chars.push(self.next());
            if self.end() {
                return Err(self.syntax_error("Substring bounds error"));
            }
        }
        Ok(chars)
    }

    fn next_clean(&mut self) -> u16 {
        loop {
            let c = self.next();
            if c == 0 || c > b' ' as u16 {
                return c;
            }
        }
    }

    fn next_string(&mut self, quote: u16) -> Result<String, JSONException> {
        let mut sb: Vec<u16> = Vec::new();
        loop {
            let mut c = self.next();
            match c {
                0 | 0x0a | 0x0d => return Err(self.syntax_error("Unterminated string")),
                0x5c => {
                    c = self.next();
                    match c {
                        0x62 => sb.push(0x08),
                        0x74 => sb.push(0x09),
                        0x6e => sb.push(0x0a),
                        0x66 => sb.push(0x0c),
                        0x72 => sb.push(0x0d),
                        0x75 => {
                            let hex = self.next_n(4)?;
                            match number::parse_int(&text(&hex), 16) {
                                Ok(v) if hex.iter().all(|&u| !(0xD800..0xE000).contains(&u)) => sb.push(v as u16),
                                _ => return Err(self.syntax_error("Illegal escape.")),
                            }
                        }
                        0x22 | 0x27 | 0x5c | 0x2f => sb.push(c),
                        _ => return Err(self.syntax_error("Illegal escape.")),
                    }
                }
                _ => {
                    if c == quote {
                        return Ok(text(&sb));
                    }
                    sb.push(c);
                }
            }
        }
    }

    fn next_value(&mut self) -> Result<Value, JSONException> {
        let mut c = self.next_clean();
        match c {
            0x22 | 0x27 => return Ok(Value::String(self.next_string(c)?)),
            0x7b => {
                self.back()?;
                return Ok(Value::Object(JSONObject::from_tokener(self)?));
            }
            0x5b => {
                self.back()?;
                return Ok(Value::Array(JSONArray::from_tokener(self)?));
            }
            _ => {}
        }
        // Handle unquoted text. This could be the values true, false, or null, or it can be a number. An
        // implementation (such as this one) is allowed to also accept non-standard forms. Accumulate characters
        // until we reach the end of the text or a formatting character.
        let mut sb: Vec<u16> = Vec::new();
        while c >= b' ' as u16 && !is_formatting(c) {
            sb.push(c);
            c = self.next();
        }
        if !self.eof {
            self.back()?;
        }
        let s = text(&sb);
        let s = string::trim(&s);
        if s.is_empty() {
            return Err(self.syntax_error("Missing value"));
        }
        Ok(string_to_value(s))
    }

    fn syntax_error(&self, message: &str) -> JSONException {
        JSONException::new(format!("{message} at {} [character {} line {}]", self.index, self.character, self.line))
    }
}

/// The characters that end unquoted text: `,:]}/\"[{;=#`.
pub(crate) fn is_formatting(c: u16) -> bool {
    c < 0x80 && b",:]}/\\\"[{;=#".contains(&(c as u8))
}
