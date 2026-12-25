//! The Java values live-map's stream carries (a topic's records, an event's data): what Jackson's default `JsonMapper`
//! writes of them, and what `Objects.equals` says of two of them.
//!
//! A record keeps every component, each marked whether Jackson writes it (its `@JsonInclude` rule, `@JsonIgnore`), so
//! that it equals another as Java's record `equals` does (every component) while it is written as Jackson writes it.
//! A tree is a `JsonNode`, compared as Jackson compares nodes.

use std::fmt::Write as _;

use fastrsc_java::decimal::double_to_string;
use fastrsc_map::json::{Node, write_string};

/// A Java value.
#[derive(Clone, Debug)]
pub enum Obj {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Str(String),
    /// A `List`.
    List(Vec<Obj>),
    /// A `Map` of string keys, in its iteration order.
    Map(Vec<(String, Obj)>),
    /// A record.
    Record(Record),
    /// A `JsonNode`.
    Tree(Node),
}

/// A record: its class's simple name, and its components in declaration order.
#[derive(Clone, Debug)]
pub struct Record {
    pub class: &'static str,
    pub fields: Vec<Field>,
}

/// A record's component: its JSON name, its value, and whether Jackson writes it.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub value: Obj,
    pub written: bool,
}

/// `@JsonInclude`'s rules live-map's records use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Include {
    Always,
    NonNull,
    NonEmpty,
}

impl Include {
    /// Whether Jackson leaves `value` out under this rule (Parts.java:147).
    pub fn omits(self, value: &Obj) -> bool {
        match self {
            Include::Always => false,
            _ if matches!(value, Obj::Null) => true,
            Include::NonNull => false,
            Include::NonEmpty => match value {
                Obj::List(l) => l.is_empty(),
                Obj::Map(m) => m.is_empty(),
                Obj::Str(s) => s.is_empty(),
                _ => false,
            },
        }
    }
}

/// A record built component by component under its class's `@JsonInclude` rule.
pub struct RecordBuilder {
    record: Record,
    rule: Include,
}

impl RecordBuilder {
    pub fn new(class: &'static str, rule: Include) -> RecordBuilder {
        RecordBuilder { record: Record { class, fields: Vec::new() }, rule }
    }

    /// A component under the class's rule.
    pub fn field(self, name: &str, value: impl Into<Obj>) -> RecordBuilder {
        let rule = self.rule;
        self.field_under(name, value, rule)
    }

    /// A component under a rule of its own.
    pub fn field_under(mut self, name: &str, value: impl Into<Obj>, rule: Include) -> RecordBuilder {
        let value = value.into();
        let written = !rule.omits(&value);
        self.record.fields.push(Field { name: name.to_string(), value, written });
        self
    }

    /// A component Jackson never writes (`@JsonIgnore`).
    pub fn ignored(mut self, name: &str, value: impl Into<Obj>) -> RecordBuilder {
        self.record.fields.push(Field { name: name.to_string(), value: value.into(), written: false });
        self
    }

    pub fn build(self) -> Obj {
        Obj::Record(self.record)
    }
}

/// A Java object as a [`Obj`]: a record's components, a list's elements.
pub trait ToObj {
    fn to_obj(&self) -> Obj;
}

impl Obj {
    pub fn str(s: impl Into<String>) -> Obj {
        Obj::Str(s.into())
    }

    /// A record of `class` whose every component Jackson writes.
    pub fn record(class: &'static str, fields: Vec<(&str, Obj)>) -> Obj {
        fields.into_iter().fold(RecordBuilder::new(class, Include::Always), |b, (n, v)| b.field(n, v)).build()
    }

    /// A map of these entries, in this order.
    pub fn map(entries: Vec<(&str, Obj)>) -> Obj {
        Obj::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// A record's component `name` as written or not; none for another value or name.
    pub fn component(&self, name: &str) -> Option<&Obj> {
        match self {
            Obj::Record(r) => r.fields.iter().find(|f| f.name == name).map(|f| &f.value),
            _ => None,
        }
    }

    /// `writeValueAsString`.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    pub fn write(&self, out: &mut String) {
        match self {
            Obj::Null => out.push_str("null"),
            Obj::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Obj::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Obj::Long(n) => {
                let _ = write!(out, "{n}");
            }
            Obj::Double(d) => out.push_str(&Node::Double(*d).to_json()),
            Obj::Str(s) => write_string(s, out),
            Obj::List(l) => {
                out.push('[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Obj::Map(m) => write_object(m.iter().map(|(k, v)| (k.as_str(), v)), out),
            Obj::Record(r) => {
                write_object(r.fields.iter().filter(|f| f.written).map(|f| (f.name.as_str(), &f.value)), out)
            }
            Obj::Tree(n) => out.push_str(&n.to_json()),
        }
    }

    /// `valueToTree`: the tree Jackson builds of the value, numbers of the kind their Java type is.
    pub fn to_node(&self) -> Node {
        match self {
            Obj::Null => Node::Null,
            Obj::Bool(b) => Node::Bool(*b),
            Obj::Int(n) => Node::Int(*n),
            Obj::Long(n) => Node::Long(*n),
            Obj::Double(d) => Node::Double(*d),
            Obj::Str(s) => Node::Str(s.clone()),
            Obj::List(l) => Node::Array(l.iter().map(Obj::to_node).collect()),
            Obj::Map(m) => Node::Object(m.iter().map(|(k, v)| (k.clone(), v.to_node())).collect()),
            Obj::Record(r) => Node::Object(
                r.fields.iter().filter(|f| f.written).map(|f| (f.name.clone(), f.value.to_node())).collect(),
            ),
            Obj::Tree(n) => n.clone(),
        }
    }

    /// `String.valueOf`.
    pub fn string_value(&self) -> String {
        match self {
            Obj::Null => "null".into(),
            Obj::Bool(b) => b.to_string(),
            Obj::Int(n) => n.to_string(),
            Obj::Long(n) => n.to_string(),
            Obj::Double(d) => double_to_string(*d),
            Obj::Str(s) => s.clone(),
            Obj::List(l) => format!("[{}]", l.iter().map(Obj::string_value).collect::<Vec<_>>().join(", ")),
            Obj::Map(m) => {
                format!(
                    "{{{}}}",
                    m.iter().map(|(k, v)| format!("{k}={}", v.string_value())).collect::<Vec<_>>().join(", ")
                )
            }
            Obj::Record(r) => format!(
                "{}[{}]",
                r.class,
                r.fields
                    .iter()
                    .map(|f| format!("{}={}", f.name, f.value.string_value()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Obj::Tree(n) => n.to_json(),
        }
    }
}

fn write_object<'a>(entries: impl Iterator<Item = (&'a str, &'a Obj)>, out: &mut String) {
    out.push('{');
    for (i, (k, v)) in entries.enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(k, out);
        out.push(':');
        v.write(out);
    }
    out.push('}');
}

/// `Objects.equals`.
impl PartialEq for Obj {
    fn eq(&self, other: &Obj) -> bool {
        match (self, other) {
            (Obj::Null, Obj::Null) => true,
            (Obj::Bool(a), Obj::Bool(b)) => a == b,
            (Obj::Int(a), Obj::Int(b)) => a == b,
            (Obj::Long(a), Obj::Long(b)) => a == b,
            (Obj::Double(a), Obj::Double(b)) => double_equals(*a, *b),
            (Obj::Str(a), Obj::Str(b)) => a == b,
            (Obj::List(a), Obj::List(b)) => a == b,
            (Obj::Map(a), Obj::Map(b)) => {
                a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2))
            }
            (Obj::Record(a), Obj::Record(b)) => {
                a.class == b.class
                    && a.fields.len() == b.fields.len()
                    && a.fields.iter().zip(&b.fields).all(|(x, y)| x.value == y.value)
            }
            (Obj::Tree(a), Obj::Tree(b)) => node_equals(a, b),
            _ => false,
        }
    }
}

/// `Double.equals`: of `doubleToLongBits`, every NaN one value and `0.0` not `-0.0`.
fn double_equals(a: f64, b: f64) -> bool {
    let bits = |d: f64| if d.is_nan() { 0x7ff8000000000000u64 } else { d.to_bits() };
    bits(a) == bits(b)
}

/// `JsonNode.equals`: of one node class each; an object's properties as a map, in any order; a double's by
/// `Double.compare`.
pub fn node_equals(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Double(x), Node::Double(y)) => double_equals(*x, *y),
        (Node::Array(x), Node::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| node_equals(p, q)),
        (Node::Object(x), Node::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && node_equals(v, v2)))
        }
        _ => a == b,
    }
}

/// `ObjectNode.set`/`put`: the property's value replaced where it is, or the property added last.
pub fn node_put(props: &mut Vec<(String, Node)>, name: &str, value: Node) {
    match props.iter_mut().find(|(k, _)| k == name) {
        Some((_, v)) => *v = value,
        None => props.push((name.to_string(), value)),
    }
}

impl From<bool> for Obj {
    fn from(v: bool) -> Obj {
        Obj::Bool(v)
    }
}

impl From<i32> for Obj {
    fn from(v: i32) -> Obj {
        Obj::Int(v)
    }
}

impl From<i64> for Obj {
    fn from(v: i64) -> Obj {
        Obj::Long(v)
    }
}

impl From<f64> for Obj {
    fn from(v: f64) -> Obj {
        Obj::Double(v)
    }
}

impl From<&str> for Obj {
    fn from(v: &str) -> Obj {
        Obj::Str(v.to_string())
    }
}

impl From<String> for Obj {
    fn from(v: String) -> Obj {
        Obj::Str(v)
    }
}

impl From<Node> for Obj {
    fn from(v: Node) -> Obj {
        Obj::Tree(v)
    }
}

impl<T: Into<Obj>> From<Option<T>> for Obj {
    fn from(v: Option<T>) -> Obj {
        v.map_or(Obj::Null, Into::into)
    }
}

impl<T: ToObj> From<&[T]> for Obj {
    fn from(v: &[T]) -> Obj {
        Obj::List(v.iter().map(ToObj::to_obj).collect())
    }
}

impl ToObj for String {
    fn to_obj(&self) -> Obj {
        Obj::Str(self.clone())
    }
}
