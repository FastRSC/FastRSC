//! What Spring binds a handler's parameters from, before the handler runs: `@RequestParam` as
//! `RequestParamMethodArgumentResolver` takes a query's value and `DefaultConversionService` converts it, and
//! `@RequestBody` as Spring Boot's Jackson 3 `JsonMapper` (its defaults) reads JSON into a record, a `Map` or a
//! `JsonNode`. A value that does not bind fails the request with 400 (`DefaultHandlerExceptionResolver`), so a
//! handler binds every parameter, in the method's order, before it does anything else.
//!
//! Jackson's coercions are those of jackson-databind 3.1's defaults, read off it: an unknown property is skipped; a
//! number into an `Integer` or `Long` field truncated toward zero when it is a float within range; a string into one
//! trimmed (`String.trim`), none for empty, blank or `"null"`, else read as `Integer.parseInt` reads it; any scalar
//! into a `String` field as its text; an integer into a `Boolean` field true unless zero, and a string `true`, `True`
//! or `TRUE` (`false` alike).

use fastrsc_java::{decimal, number, string};
use fastrsc_map::json::Node;

use super::request::Request;
use super::site::Failure;

fn bad() -> Failure {
    Failure::status(400)
}

/// A `@RequestParam String` of `name`: none when absent; several values joined by commas, as
/// `ArrayToStringConverter` joins them.
pub fn param(req: &mut Request, name: &str) -> Result<Option<String>, Failure> {
    Ok(req.params()?.iter().find(|(n, _)| n == name).map(|(_, v)| v.join(",")))
}

/// `getParameterValues(name)`: every value of `name`, in order; empty for none.
pub fn values(req: &mut Request, name: &str) -> Result<Vec<String>, Failure> {
    Ok(req.params()?.iter().find(|(n, _)| n == name).map_or_else(Vec::new, |(_, v)| v.clone()))
}

/// A `@RequestParam String` with no default: missing is a 400 (`MissingServletRequestParameterException`).
pub fn required(req: &mut Request, name: &str) -> Result<String, Failure> {
    param(req, name)?.ok_or_else(bad)
}

/// A `@RequestParam(defaultValue = ..) String`: the default for none or an empty value.
pub fn param_or(req: &mut Request, name: &str, default: &str) -> Result<String, Failure> {
    Ok(match param(req, name)? {
        Some(v) if !v.is_empty() => v,
        _ => default.to_string(),
    })
}

/// A `@RequestParam(defaultValue = ..)` of a primitive number type within `min..=max`: the default for none or a
/// single empty value; else the first value, converted by `NumberUtils.parseNumber` (a type mismatch is a 400), one
/// empty among several converting to null, which a primitive cannot take (`IllegalStateException`, 500).
pub fn number_or(req: &mut Request, name: &str, default: i64, min: i64, max: i64) -> Result<i64, Failure> {
    let values = match req.params()?.iter().find(|(n, _)| n == name) {
        None => return Ok(default),
        Some((_, v)) => v.clone(),
    };
    if values.len() == 1 && values[0].is_empty() {
        return Ok(default);
    }
    match values.first() {
        None => Ok(default),
        Some(first) if first.is_empty() => Err(Failure::Thrown(500)),
        Some(first) => number(first, min, max),
    }
}

/// Spring's conversion of a parameter to a number (`NumberUtils.parseNumber` of the text without white space, the
/// type's `decode` for a hexadecimal one, its `valueOf` otherwise): a type mismatch is a 400.
pub fn number(text: &str, min: i64, max: i64) -> Result<i64, Failure> {
    let t: String = text.chars().filter(|c| !fastrsc_java::character::is_whitespace(*c as u32)).collect();
    let unsigned = t.strip_prefix('-').unwrap_or(&t);
    let hex = unsigned.starts_with("0x") || unsigned.starts_with("0X") || unsigned.starts_with('#');
    let n = if hex { number::decode_long(&t) } else { number::parse_long(&t, 10) }.map_err(|_| bad())?;
    if n < min || n > max {
        return Err(bad());
    }
    Ok(n)
}

/// A `@RequestBody(required = false)` read as JSON: none for no body; a body that is no JSON a 400.
pub fn json_body(req: &mut Request) -> Result<Option<Node>, Failure> {
    let raw = req.body()?;
    if raw.is_empty() {
        return Ok(None);
    }
    Node::parse_bytes(raw).map(Some).map_err(|_| bad())
}

/// A `@RequestBody JsonNode` (required): no body is a 400 ("Required request body is missing"); JSON `null` is a
/// `NullNode`.
pub fn json_node(req: &mut Request) -> Result<Node, Failure> {
    json_body(req)?.ok_or_else(bad)
}

/// A record's properties as Jackson reads a body into it: none for no body or JSON `null`; anything but an object
/// is a 400.
pub fn record(body: Option<&Node>) -> Result<Option<Props<'_>>, Failure> {
    match body {
        None | Some(Node::Null) => Ok(None),
        Some(Node::Object(props)) => Ok(Some(Props(props))),
        Some(_) => Err(bad()),
    }
}

/// A `@RequestBody` record that is required: no body, or JSON `null`, is a 400.
pub fn required_record(body: Option<&Node>) -> Result<Props<'_>, Failure> {
    record(body)?.ok_or_else(bad)
}

/// An object's properties, each read as a record's component of a type; a name given twice, its last value.
pub struct Props<'a>(&'a [(String, Node)]);

impl Props<'_> {
    fn get(&self, name: &str) -> Option<&Node> {
        self.0.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Each value of `name`, in order: Jackson reads every one, so one that does not bind fails the record.
    fn each(&self, name: &str) -> impl Iterator<Item = &Node> {
        self.0.iter().filter(move |(k, _)| k == name).map(|(_, v)| v)
    }

    fn last<T>(&self, name: &str, read: impl Fn(&Node) -> Result<Option<T>, Failure>) -> Result<Option<T>, Failure> {
        let mut out = None;
        for v in self.each(name) {
            out = read(v)?;
        }
        Ok(out)
    }

    /// A `String` component.
    pub fn string(&self, name: &str) -> Result<Option<String>, Failure> {
        self.last(name, text)
    }

    /// An `Integer` component.
    pub fn int(&self, name: &str) -> Result<Option<i32>, Failure> {
        Ok(self.last(name, |v| whole(v, i32::MIN.into(), i32::MAX.into()))?.map(|n| n as i32))
    }

    /// A `Long` component.
    pub fn long(&self, name: &str) -> Result<Option<i64>, Failure> {
        self.last(name, |v| whole(v, i64::MIN, i64::MAX))
    }

    /// A `Boolean` component.
    pub fn boolean(&self, name: &str) -> Result<Option<bool>, Failure> {
        self.last(name, boolean)
    }

    /// A `List<String>` component, its nulls kept.
    pub fn strings(&self, name: &str) -> Result<Option<Vec<Option<String>>>, Failure> {
        self.last(name, |v| match v {
            Node::Null => Ok(None),
            Node::Array(items) => items.iter().map(text).collect::<Result<Vec<_>, _>>().map(Some),
            _ => Err(bad()),
        })
    }

    /// A `Map<String, Object>` component: the object as it is.
    pub fn object(&self, name: &str) -> Result<Option<&Node>, Failure> {
        let mut out = None;
        for v in self.each(name) {
            out = match v {
                Node::Null => None,
                Node::Object(_) => Some(v),
                _ => return Err(bad()),
            };
        }
        Ok(out)
    }

    /// Whether the object names `name`.
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
}

/// A scalar as a `String` component takes it: a number as its text, a boolean as `true` or `false`.
fn text(v: &Node) -> Result<Option<String>, Failure> {
    Ok(match v {
        Node::Null | Node::Missing => None,
        Node::Str(s) => Some(s.clone()),
        Node::Bool(b) => Some(b.to_string()),
        Node::Int(n) => Some(n.to_string()),
        Node::Long(n) => Some(n.to_string()),
        Node::Big(s) => Some(s.clone()),
        Node::Double(d) => Some(decimal::double_to_string(*d)),
        Node::Array(_) | Node::Object(_) => return Err(bad()),
    })
}

/// An `Integer` or `Long` component within `min..=max`.
fn whole(v: &Node, min: i64, max: i64) -> Result<Option<i64>, Failure> {
    let n = match v {
        Node::Null | Node::Missing => return Ok(None),
        Node::Int(n) => i64::from(*n),
        Node::Long(n) => *n,
        // The double itself is held to the range, then cut: 2147483647.9 is no `Integer`.
        Node::Double(d) => {
            if !(*d >= min as f64 && *d <= max as f64) {
                return Err(bad());
            }
            d.trunc() as i64
        }
        Node::Str(s) => {
            let t = string::trim(s);
            if t.is_empty() || t == "null" {
                return Ok(None);
            }
            number::parse_long(t, 10).map_err(|_| bad())?
        }
        _ => return Err(bad()),
    };
    if n < min || n > max {
        return Err(bad());
    }
    Ok(Some(n))
}

fn boolean(v: &Node) -> Result<Option<bool>, Failure> {
    Ok(match v {
        Node::Null | Node::Missing => None,
        Node::Bool(b) => Some(*b),
        Node::Int(n) => Some(*n != 0),
        Node::Long(n) => Some(*n != 0),
        Node::Big(s) => Some(s != "0"),
        Node::Str(s) => match string::trim(s) {
            "" | "null" => None,
            "true" | "True" | "TRUE" => Some(true),
            "false" | "False" | "FALSE" => Some(false),
            _ => return Err(bad()),
        },
        _ => return Err(bad()),
    })
}
