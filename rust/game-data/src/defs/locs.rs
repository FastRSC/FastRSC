//! The locs files: `SceneryLocs`, `BoundaryLocs`, `NpcLocs` and `GroundItemLocs`, each a JSON object holding one
//! array.

use std::io;
use std::path::Path;

use crate::error;
use crate::json::{self, Node};

fn read_root(file: &Path) -> io::Result<Node> {
    json::read_tree(&std::fs::read(file)?, &file.display().to_string())
}

/// The array of `key` (any of its aliases); none for a missing or null one.
fn array<'a>(root: &'a Node, keys: &[&str]) -> io::Result<Vec<&'a Node>> {
    if !root.is_object() {
        return Err(error(format!("cannot read locs from {}", root.kind())));
    }
    match json::alias(root, keys) {
        Node::Missing | Node::Null => Ok(Vec::new()),
        a if a.is_array() => Ok(a.elements().collect()),
        other => Err(error(format!("cannot read property \"{}\" from {}", keys[0], other.kind()))),
    }
}

/// A `{"X": x, "Y": y}` position; a missing or null one is refused, as the Java fails on it.
fn pos(n: &Node, keys: &[&str]) -> io::Result<(i32, i32)> {
    let p = json::alias(n, keys);
    if !p.is_object() {
        return Err(error(format!("property \"{}\" is {}", keys[0], p.kind())));
    }
    Ok((json::int(p, "X")?, json::int(p, "Y")?))
}

pub mod scenery_locs {
    use super::*;
    use crate::geometry::Point;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Loc {
        pub id: i32,
        pub pos: Point,
        pub direction: i32,
    }

    pub fn load(file: &Path) -> io::Result<Vec<Loc>> {
        let root = read_root(file)?;
        array(&root, &["Sceneries", "sceneries"])?
            .into_iter()
            .map(|n| {
                let (x, y) = pos(n, &["Pos", "pos"])?;
                Ok(Loc {
                    id: alias_int(n, &["ID", "id"])?,
                    pos: Point::of(x, y),
                    direction: alias_int(n, &["Direction", "direction"])?,
                })
            })
            .collect()
    }

    fn alias_int(n: &Node, keys: &[&str]) -> io::Result<i32> {
        json::int_value(json::alias(n, keys), keys[0])
    }
}

pub mod boundary_locs {
    use super::*;
    use crate::geometry::Point;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Loc {
        pub id: i32,
        pub pos: Point,
        pub direction: i32,
    }

    pub fn load(file: &Path) -> io::Result<Vec<Loc>> {
        let root = read_root(file)?;
        array(&root, &["boundaries"])?
            .into_iter()
            .map(|n| {
                let (x, y) = pos(n, &["pos"])?;
                Ok(Loc { id: json::int(n, "id")?, pos: Point::of(x, y), direction: json::int(n, "direction")? })
            })
            .collect()
    }
}

pub mod npc_locs {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Pos {
        pub x: i32,
        pub z: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Spawn {
        pub id: i32,
        pub start: Pos,
        pub min: Pos,
        pub max: Pos,
    }

    pub fn load(file: &Path) -> io::Result<Vec<Spawn>> {
        let root = read_root(file)?;
        array(&root, &["npclocs"])?
            .into_iter()
            .map(|n| {
                let p = |k: &str| pos(n, &[k]).map(|(x, z)| Pos { x, z });
                Ok(Spawn { id: json::int(n, "id")?, start: p("start")?, min: p("min")?, max: p("max")? })
            })
            .collect()
    }

    /// `spawns` into `file` in the format [`load`] reads.
    pub fn write(file: &Path, spawns: &[Spawn]) -> io::Result<()> {
        use fastrsc_map::json::Value;
        let pos = |p: Pos| Value::object(vec![("X", Value::Int(i64::from(p.x))), ("Y", Value::Int(i64::from(p.z)))]);
        let rows = spawns
            .iter()
            .map(|s| {
                Value::object(vec![
                    ("id", Value::Int(i64::from(s.id))),
                    ("start", pos(s.start)),
                    ("min", pos(s.min)),
                    ("max", pos(s.max)),
                ])
            })
            .collect();
        std::fs::write(file, Value::object(vec![("npclocs", Value::Array(rows))]).to_json())
    }
}

pub mod ground_item_locs {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Spawn {
        pub id: i32,
        pub x: i32,
        pub z: i32,
        pub amount: i32,
        pub respawn: i32,
    }

    pub fn load(file: &Path) -> io::Result<Vec<Spawn>> {
        let root = read_root(file)?;
        array(&root, &["grounditems"])?
            .into_iter()
            .map(|n| {
                let (x, z) = pos(n, &["pos"])?;
                Ok(Spawn {
                    id: json::int(n, "id")?,
                    x,
                    z,
                    amount: json::int(n, "amount")?,
                    respawn: json::int(n, "respawn")?,
                })
            })
            .collect()
    }
}
