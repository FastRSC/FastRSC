//! A record's text, which the vectors the Java server's records are frozen in hold (`tests/vectors/protocol`,
//! ProtocolVectors.java): an int, a long or a boolean as Java prints it; a string in double quotes, a quote and a
//! backslash after a backslash, any UTF-16 unit outside 0x20 to 0x7e as `\uXXXX`; bytes as `x` and their hex; null
//! as `null`; an enum constant by its name; an array or a list in brackets, its values comma-separated; a record as
//! its simple name and its components' values in parentheses, in their order.

use super::inbound::{Op, Point};

/// A value of a record's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Null,
    Int(i64),
    Bool(bool),
    Str(String),
    Bytes(Vec<u8>),
    Name(String),
    List(Vec<Value>),
    Record(String, Vec<Value>),
}

impl Value {
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Int(v) => out.push_str(&v.to_string()),
            Value::Bool(v) => out.push_str(if *v { "true" } else { "false" }),
            Value::Str(s) => {
                out.push('"');
                for c in s.encode_utf16() {
                    if c == 0x22 || c == 0x5c {
                        out.push('\\');
                        out.push(c as u8 as char);
                    } else if !(0x20..=0x7e).contains(&c) {
                        out.push_str(&format!("\\u{c:04x}"));
                    } else {
                        out.push(c as u8 as char);
                    }
                }
                out.push('"');
            }
            Value::Bytes(b) => {
                out.push('x');
                for v in b {
                    out.push_str(&format!("{v:02x}"));
                }
            }
            Value::Name(n) => out.push_str(n),
            Value::List(l) => {
                out.push('[');
                write_all(l, out);
                out.push(']');
            }
            Value::Record(name, l) => {
                out.push_str(name);
                out.push('(');
                write_all(l, out);
                out.push(')');
            }
        }
    }

    /// The value `text` is of.
    pub fn parse(text: &str) -> Result<Value, String> {
        let mut p = Reader { s: text.as_bytes(), at: 0 };
        let v = p.value()?;
        if p.at != p.s.len() {
            return Err(format!("text after the value at {}", p.at));
        }
        Ok(v)
    }
}

fn write_all(l: &[Value], out: &mut String) {
    for (i, v) in l.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        v.write(out);
    }
}

struct Reader<'a> {
    s: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> u8 {
        self.s.get(self.at).copied().unwrap_or(0)
    }

    fn list(&mut self, close: u8) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        self.at += 1;
        if self.peek() == close {
            self.at += 1;
            return Ok(out);
        }
        loop {
            out.push(self.value()?);
            let c = self.peek();
            self.at += 1;
            if c == close {
                return Ok(out);
            }
            if c != b',' {
                return Err(format!("no comma at {}", self.at - 1));
            }
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        let start = self.at;
        match self.peek() {
            b'"' => {
                self.at += 1;
                let mut units = Vec::new();
                loop {
                    let c = self.peek();
                    self.at += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            let e = self.peek();
                            self.at += 1;
                            if e == b'u' {
                                let hex = self.s.get(self.at..self.at + 4).ok_or("a short escape")?;
                                let hex = std::str::from_utf8(hex).map_err(|e| e.to_string())?;
                                units.push(u16::from_str_radix(hex, 16).map_err(|e| e.to_string())?);
                                self.at += 4;
                            } else {
                                units.push(u16::from(e));
                            }
                        }
                        0 => return Err("an open string".to_string()),
                        c => units.push(u16::from(c)),
                    }
                }
                String::from_utf16(&units).map(Value::Str).map_err(|e| e.to_string())
            }
            b'[' => self.list(b']').map(Value::List),
            b'-' | b'0'..=b'9' => {
                self.at += 1;
                while self.peek().is_ascii_digit() {
                    self.at += 1;
                }
                let t = std::str::from_utf8(&self.s[start..self.at]).map_err(|e| e.to_string())?;
                t.parse().map(Value::Int).map_err(|e| e.to_string())
            }
            c if c.is_ascii_alphabetic() => {
                while self.peek().is_ascii_alphanumeric() || self.peek() == b'_' {
                    self.at += 1;
                }
                let name = std::str::from_utf8(&self.s[start..self.at]).map_err(|e| e.to_string())?;
                if self.peek() == b'(' {
                    return Ok(Value::Record(name.to_string(), self.list(b')')?));
                }
                let all_hex = name.len() % 2 == 1 && name[1..].bytes().all(|b| b.is_ascii_hexdigit());
                Ok(match name {
                    "null" => Value::Null,
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    _ if name.starts_with('x') && all_hex => Value::Bytes(
                        (0..name.len() / 2)
                            .map(|i| u8::from_str_radix(&name[1 + i * 2..3 + i * 2], 16).expect("hex"))
                            .collect(),
                    ),
                    _ => Value::Name(name.to_string()),
                })
            }
            _ => Err(format!("no value at {start}")),
        }
    }
}

/// What has a text.
pub trait ToValue {
    fn to_value(&self) -> Value;
}

/// What is read back from its text.
pub trait FromValue: Sized {
    fn from_value(v: &Value) -> Result<Self, String>;
}

impl ToValue for i32 {
    fn to_value(&self) -> Value {
        Value::Int(i64::from(*self))
    }
}

impl FromValue for i32 {
    fn from_value(v: &Value) -> Result<i32, String> {
        match v {
            Value::Int(i) => i32::try_from(*i).map_err(|e| e.to_string()),
            _ => Err(format!("{v:?} is no int")),
        }
    }
}

impl ToValue for i64 {
    fn to_value(&self) -> Value {
        Value::Int(*self)
    }
}

impl FromValue for i64 {
    fn from_value(v: &Value) -> Result<i64, String> {
        match v {
            Value::Int(i) => Ok(*i),
            _ => Err(format!("{v:?} is no long")),
        }
    }
}

impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FromValue for bool {
    fn from_value(v: &Value) -> Result<bool, String> {
        match v {
            Value::Bool(b) => Ok(*b),
            _ => Err(format!("{v:?} is no boolean")),
        }
    }
}

impl ToValue for String {
    fn to_value(&self) -> Value {
        Value::Str(self.clone())
    }
}

impl FromValue for String {
    fn from_value(v: &Value) -> Result<String, String> {
        match v {
            Value::Str(s) => Ok(s.clone()),
            _ => Err(format!("{v:?} is no string")),
        }
    }
}

impl ToValue for Vec<u8> {
    fn to_value(&self) -> Value {
        Value::Bytes(self.clone())
    }
}

impl FromValue for Vec<u8> {
    fn from_value(v: &Value) -> Result<Vec<u8>, String> {
        match v {
            Value::Bytes(b) => Ok(b.clone()),
            _ => Err(format!("{v:?} is no bytes")),
        }
    }
}

macro_rules! lists {
    ($($t:ty),*) => {
        $(
            impl ToValue for Vec<$t> {
                fn to_value(&self) -> Value {
                    Value::List(self.iter().map(ToValue::to_value).collect())
                }
            }

            impl FromValue for Vec<$t> {
                fn from_value(v: &Value) -> Result<Vec<$t>, String> {
                    match v {
                        Value::List(l) => l.iter().map(FromValue::from_value).collect(),
                        _ => Err(format!("{v:?} is no list")),
                    }
                }
            }
        )*
    };
}

pub(super) use lists;

lists!(i32, i64, bool, String, Vec<i32>, Point);

impl<T: ToValue> ToValue for Option<T> {
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToValue::to_value)
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(v: &Value) -> Result<Option<T>, String> {
        match v {
            Value::Null => Ok(None),
            _ => T::from_value(v).map(Some),
        }
    }
}

impl ToValue for Op {
    fn to_value(&self) -> Value {
        Value::Name(self.name().to_string())
    }
}

/// A record's text: its name and its fields' values, in their order.
macro_rules! record_text {
    ($name:ident { $($field:ident),* }) => {
        impl $crate::protocol::text::ToValue for $name {
            fn to_value(&self) -> $crate::protocol::text::Value {
                $crate::protocol::text::Value::Record(
                    stringify!($name).to_string(),
                    vec![$($crate::protocol::text::ToValue::to_value(&self.$field)),*],
                )
            }
        }

        impl $crate::protocol::text::FromValue for $name {
            fn from_value(v: &$crate::protocol::text::Value) -> Result<$name, String> {
                let $crate::protocol::text::Value::Record(name, values) = v else {
                    return Err(format!("{v:?} is no record"));
                };
                if name != stringify!($name) {
                    return Err(format!("a {name}, not a {}", stringify!($name)));
                }
                let mut values = values.iter();
                let read = $name {
                    $($field: $crate::protocol::text::FromValue::from_value(
                        values.next().ok_or_else(|| format!("a {name} without its {}", stringify!($field)))?,
                    )?,)*
                };
                match values.next() {
                    None => Ok(read),
                    Some(_) => Err(format!("a {name} of too many values")),
                }
            }
        }
    };
}

pub(super) use record_text;
