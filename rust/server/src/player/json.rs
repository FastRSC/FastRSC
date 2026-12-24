//! The part of `org.json` (server/lib/json-20190722.jar) the test fixtures read; `fastrsc.server.player.Json`. An
//! object is a `HashMap` filled in document order, as `JSONObject` keeps one, so iterating its keys follows the same
//! hash order the reference's fixture loops do. Numbers become Integer, Long or Double as
//! `JSONObject.stringToValue` picks.

use crate::fault::{Fault, Kind};
use fastrsc_java::map::HashMap;
use fastrsc_java::{decimal, number, string as jstr};

/// `Json.JsonException`'s class, which only [`object`]'s caller catches.
pub const JSON_EXCEPTION: &str = "fastrsc.server.player.Json$JsonException";

/// A JSON object: `HashMap<String, Object>`.
pub type Object = HashMap<String, Value>;

/// A value as `Json` holds it: null, a Boolean, an Integer, Long or Double, a String, an `ArrayList` or a `HashMap`.
pub enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Str(String),
    Array(Vec<Value>),
    Object(Object),
}

impl Value {
    /// `String.valueOf(value)`: a list as `AbstractCollection.toString` writes it, a map as `AbstractMap.toString`
    /// does, in its hash order.
    pub fn java_string(&self) -> String {
        match self {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Long(l) => l.to_string(),
            Value::Double(d) => decimal::double_to_string(*d),
            Value::Str(s) => s.clone(),
            Value::Array(a) => {
                let items: Vec<String> = a.iter().map(Value::java_string).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Object(o) => {
                let entries: Vec<String> = o.iter().map(|(k, v)| format!("{k}={}", v.java_string())).collect();
                format!("{{{}}}", entries.join(", "))
            }
        }
    }

    /// The value's class as a `ClassCastException` names it; none for null.
    pub fn class_name(&self) -> Option<&'static str> {
        match self {
            Value::Null => None,
            Value::Bool(_) => Some("java.lang.Boolean"),
            Value::Int(_) => Some("java.lang.Integer"),
            Value::Long(_) => Some("java.lang.Long"),
            Value::Double(_) => Some("java.lang.Double"),
            Value::Str(_) => Some("java.lang.String"),
            Value::Array(_) => Some("java.util.ArrayList"),
            Value::Object(_) => Some("java.util.HashMap"),
        }
    }

    /// `Number.longValue` of a number; none for anything else.
    pub fn long_value(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(i64::from(*i)),
            Value::Long(l) => Some(*l),
            Value::Double(d) => Some(*d as i64),
            _ => None,
        }
    }
}

fn json_exception(message: String) -> Fault {
    Fault::new(Kind::Runtime, JSON_EXCEPTION, Some(message))
}

fn number_format(message: String) -> Fault {
    Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(message))
}

fn string_index(message: String) -> Fault {
    Fault::new(Kind::Runtime, "java.lang.StringIndexOutOfBoundsException", Some(message))
}

/// The text as Java holds it, in UTF-16 units, and the place read up to.
struct Json {
    s: Vec<u16>,
    i: usize,
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// One object; anything else is a `JsonException`.
pub fn object(source: &str) -> Result<Object, Fault> {
    let mut j = Json { s: source.encode_utf16().collect(), i: 0 };
    j.ws();
    let o = j.object()?;
    j.ws();
    if j.i != j.s.len() {
        return Err(j.error("text after the object"));
    }
    Ok(o)
}

impl Json {
    fn error(&self, what: &str) -> Fault {
        json_exception(format!("{what} at {}", self.i))
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i] <= u16::from(b' ') {
            self.i += 1;
        }
    }

    fn next(&mut self) -> Result<u16, Fault> {
        if self.i >= self.s.len() {
            return Err(self.error("unexpected end"));
        }
        self.i += 1;
        Ok(self.s[self.i - 1])
    }

    fn starts_with(&self, c: u8) -> bool {
        self.s.get(self.i) == Some(&u16::from(c))
    }

    fn object(&mut self) -> Result<Object, Fault> {
        if self.next()? != u16::from(b'{') {
            return Err(self.error("A JSONObject text must begin with '{'"));
        }
        let mut o = Object::new();
        self.ws();
        if self.starts_with(b'}') {
            self.i += 1;
            return Ok(o);
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.next()? != u16::from(b':') {
                return Err(self.error("Expected a ':' after a key"));
            }
            self.ws();
            let v = self.value()?;
            if o.contains_key(&key) {
                return Err(self.error(&format!("Duplicate key \"{key}\"")));
            }
            o.put(key, v);
            self.ws();
            let c = self.next()?;
            if c == u16::from(b'}') {
                return Ok(o);
            }
            if c != u16::from(b',') {
                return Err(self.error("Expected a ',' or '}'"));
            }
        }
    }

    fn array(&mut self) -> Result<Vec<Value>, Fault> {
        self.next()?;
        let mut a = Vec::new();
        self.ws();
        if self.starts_with(b']') {
            self.i += 1;
            return Ok(a);
        }
        loop {
            self.ws();
            a.push(self.value()?);
            self.ws();
            let c = self.next()?;
            if c == u16::from(b']') {
                return Ok(a);
            }
            if c != u16::from(b',') {
                return Err(self.error("Expected a ',' or ']'"));
            }
        }
    }

    fn value(&mut self) -> Result<Value, Fault> {
        // `s.charAt(i)`, which throws at the text's end.
        let Some(&c) = self.s.get(self.i) else {
            return Err(string_index(format!("Index {} out of bounds for length {}", self.i, self.s.len())));
        };
        if c == u16::from(b'{') {
            return Ok(Value::Object(self.object()?));
        }
        if c == u16::from(b'[') {
            return Ok(Value::Array(self.array()?));
        }
        if c == u16::from(b'"') {
            return Ok(Value::Str(self.string()?));
        }
        let start = self.i;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            let ends = u8::try_from(c).is_ok_and(|b| b",:]}/\\\"[{;=#".contains(&b));
            if ends || c <= u16::from(b' ') {
                break;
            }
            self.i += 1;
        }
        let t = text(&self.s[start..self.i]);
        if t.is_empty() {
            return Err(self.error("Missing value"));
        }
        Ok(literal(t))
    }

    fn string(&mut self) -> Result<String, Fault> {
        if self.next()? != u16::from(b'"') {
            return Err(self.error("A key must be a string"));
        }
        let mut b: Vec<u16> = Vec::new();
        loop {
            let c = self.next()?;
            if c == u16::from(b'"') {
                return Ok(text(&b));
            }
            if c != u16::from(b'\\') {
                b.push(c);
                continue;
            }
            let e = self.next()?;
            match u8::try_from(e).unwrap_or(0) {
                b'b' => b.push(8),
                b't' => b.push(9),
                b'n' => b.push(10),
                b'f' => b.push(12),
                b'r' => b.push(13),
                b'u' => {
                    // `Integer.parseInt(s.substring(i, i + 4), 16)`, cast to a char: a sign is read, and what is
                    // no number throws as it is, no `JsonException`.
                    let (begin, end, length) = (self.i, self.i + 4, self.s.len());
                    if end > length {
                        return Err(string_index(format!("begin {begin}, end {end}, length {length}")));
                    }
                    let digits = text(&self.s[begin..end]);
                    let unit = number::parse_int(&digits, 16)
                        .map_err(|_| number_format(number::parse_message(&digits, 16)))?;
                    b.push(unit as u16);
                    self.i += 4;
                }
                _ => b.push(e),
            }
        }
    }
}

/// `JSONObject.stringToValue`: true, false, null, a number, else the bare string.
fn literal(t: String) -> Value {
    if jstr::equals_ignore_case(&t, "true") {
        return Value::Bool(true);
    }
    if jstr::equals_ignore_case(&t, "false") {
        return Value::Bool(false);
    }
    if jstr::equals_ignore_case(&t, "null") {
        return Value::Null;
    }
    let c = t.as_bytes()[0];
    if c.is_ascii_digit() || c == b'-' {
        if t.contains('.') || t.contains('e') || t.contains('E') || t == "-0" {
            return match decimal::parse_double(&t) {
                Ok(d) => Value::Double(d),
                Err(_) => Value::Str(t),
            };
        }
        return match number::parse_long(&t, 10) {
            Ok(l) => match i32::try_from(l) {
                Ok(i) => Value::Int(i),
                Err(_) => Value::Long(l),
            },
            Err(_) => Value::Str(t),
        };
    }
    Value::Str(t)
}

/// `JSONObject.getInt`: a number's int value, or a string parsed as one.
pub fn get_int(v: &Value) -> Result<i32, Fault> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Long(l) => Ok(*l as i32),
        Value::Double(d) => Ok(*d as i32),
        Value::Str(t) => number::parse_int(t, 10).map_err(|_| number_format(number::parse_message(t, 10))),
        other => Err(json_exception(format!("not a number: {}", other.java_string()))),
    }
}

pub fn get_array(v: &Value) -> Result<&[Value], Fault> {
    match v {
        Value::Array(a) => Ok(a),
        other => Err(json_exception(format!("not a JSONArray: {}", other.java_string()))),
    }
}

pub fn get_object(v: &Value) -> Result<&Object, Fault> {
    match v {
        Value::Object(o) => Ok(o),
        other => Err(json_exception(format!("not a JSONObject: {}", other.java_string()))),
    }
}

/// `List.get(index)`: an `IndexOutOfBoundsException` past the list's end.
pub fn at(list: &[Value], index: usize) -> Result<&Value, Fault> {
    list.get(index).ok_or_else(|| {
        Fault::new(
            Kind::Runtime,
            "java.lang.IndexOutOfBoundsException",
            Some(format!("Index {index} out of bounds for length {}", list.len())),
        )
    })
}
