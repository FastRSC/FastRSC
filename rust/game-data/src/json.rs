//! Jackson's binding of a JSON tree to the records the loaders read (`ObjectMapper.readValue`, `treeToValue`): a
//! property missing or null is the type's default (0, false, null), a whole number coerced to a boolean is true when
//! not 0, a string coerced to a number is read as Jackson reads one. A value of a shape Jackson refuses is refused
//! here with the property's name.

use std::io;

use crate::error;
pub use fastrsc_map::json::Node;

/// Reads `bytes` as a JSON tree.
pub fn read_tree(bytes: &[u8], what: &str) -> io::Result<Node> {
    Node::parse_bytes(bytes).map_err(|e| error(format!("{what}: {e:?}")))
}

/// An `int` property.
pub fn int(node: &Node, name: &str) -> io::Result<i32> {
    int_value(node.path(name), name)
}

/// The `int` the property `name`'s value binds to.
pub fn int_value(value: &Node, name: &str) -> io::Result<i32> {
    match value {
        Node::Missing | Node::Null => Ok(0),
        Node::Bool(_) | Node::Array(_) | Node::Object(_) => Err(refused(name, value.kind())),
        other => other.as_int().map_err(|_| refused(name, other.kind())),
    }
}

/// A `boolean` property.
pub fn boolean(node: &Node, name: &str) -> io::Result<bool> {
    match node.path(name) {
        Node::Missing | Node::Null => Ok(false),
        Node::Bool(b) => Ok(*b),
        Node::Int(v) => Ok(*v != 0),
        Node::Long(v) => Ok(*v != 0),
        Node::Str(s) if s == "true" => Ok(true),
        Node::Str(s) if s == "false" => Ok(false),
        other => Err(refused(name, other.kind())),
    }
}

/// A `String` property; None for missing or null.
pub fn string(node: &Node, name: &str) -> io::Result<Option<String>> {
    match node.path(name) {
        Node::Missing | Node::Null => Ok(None),
        Node::Str(s) => Ok(Some(s.clone())),
        Node::Int(v) => Ok(Some(v.to_string())),
        Node::Long(v) => Ok(Some(v.to_string())),
        Node::Bool(b) => Ok(Some(b.to_string())),
        Node::Double(d) => Ok(Some(fastrsc_java::decimal::double_to_string(*d))),
        other => Err(refused(name, other.kind())),
    }
}

/// The property any of `names` names, as `@JsonAlias` binds it: the last of them in the object; the missing node for
/// none.
pub fn alias<'a>(node: &'a Node, names: &[&str]) -> &'a Node {
    if !node.is_object() {
        return &Node::Missing;
    }
    node.properties().iter().rev().find(|(k, _)| names.contains(&k.as_str())).map_or(&Node::Missing, |(_, v)| v)
}

fn refused(name: &str, kind: &str) -> io::Error {
    error(format!("cannot read property \"{name}\" from {kind}"))
}
