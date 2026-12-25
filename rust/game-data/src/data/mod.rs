//! `openrsc.gamedata.data`: the server's id registries, and the named places and bank areas built on them.

pub mod bank_area;
mod item_id_table;
pub mod location;
mod npc_id_table;
mod scenery_id_table;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use bank_area::BankArea;
pub use item_id_table::ITEM_IDS;
pub use location::Location;
pub use npc_id_table::NPC_IDS;
pub use scenery_id_table::SCENERY_IDS;

/// `Ref`: a typed name for a server definition id.
pub trait Ref {
    fn id(&self) -> i32;
}

/// `ItemRef`: an item named by its definition id.
pub trait ItemRef: Ref {}

/// `NpcRef`: an NPC named by its definition id.
pub trait NpcRef: Ref {}

/// `SceneryRef`: a scenery named by its definition id.
pub trait SceneryRef: Ref {}

/// A registry's names by id; a duplicate id fails, as the enum's static initialiser does.
fn names_by_id(table: &'static [(&'static str, i32)]) -> HashMap<i32, &'static str> {
    let mut m = HashMap::new();
    for &(name, id) in table {
        assert!(m.insert(id, name).is_none(), "duplicate id: {id}");
    }
    m
}

/// `ItemId`: each constant's id as a `pub const`, and the lookups by id.
pub mod item_id {
    use super::*;

    pub use super::item_id_table::*;

    /// `ItemId.maxAuthentic`.
    pub const MAX_AUTHENTIC: i32 = 1289;
    /// `ItemId.maxCustom`.
    pub const MAX_CUSTOM: i32 = 1592;

    fn by_id() -> &'static HashMap<i32, &'static str> {
        static BY_ID: OnceLock<HashMap<i32, &'static str>> = OnceLock::new();
        BY_ID.get_or_init(|| names_by_id(ITEM_IDS))
    }

    /// `ItemId.getById(id)`: the constant with this id, or none when no constant has it.
    pub fn get_by_id(id: i32) -> Option<i32> {
        by_id().contains_key(&id).then_some(id)
    }

    /// `ItemId.getById(id).name()`.
    pub fn name_by_id(id: i32) -> Option<&'static str> {
        by_id().get(&id).copied()
    }

    fn by_name() -> &'static HashMap<String, i32> {
        static BY_NAME: OnceLock<HashMap<String, i32>> = OnceLock::new();
        BY_NAME.get_or_init(|| {
            let mut m = HashMap::new();
            for &(name, id) in ITEM_IDS {
                assert!(m.insert(sanitize_name(name), id).is_none(), "duplicate sanitized name: {id}");
            }
            m
        })
    }

    /// `ItemId.getByName(name)`: the constant whose name reads as `name` but for case, underscores and anything not a
    /// letter or digit, or none.
    pub fn get_by_name(name: &str) -> Option<i32> {
        by_name().get(&sanitize_name(name)).copied()
    }

    /// `sanitizeName`: `[\W]` (all but ASCII letters, digits and `_`) and `_` removed, the rest lower case.
    fn sanitize_name(name: &str) -> String {
        name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
    }

    /// `displayName()`: `UNIDENTIFIED_GUAM_LEAF` reads `Unidentified guam leaf`.
    pub fn display_name(name: &str) -> String {
        let lower = name.replace('_', " ").to_lowercase();
        let mut chars = lower.chars();
        match chars.next() {
            None => lower,
            Some(first) => first.to_uppercase().chain(chars).collect(),
        }
    }

    /// `ItemId.nameOf(id)`: the constant's readable name, or `item <id>`.
    pub fn name_of(id: i32) -> String {
        match name_by_id(id) {
            Some(name) => display_name(name),
            None => format!("item {id}"),
        }
    }
}

/// `NpcId`: each constant's id as a `pub const`, and the lookups by id.
pub mod npc_id {
    use super::*;

    pub use super::npc_id_table::*;

    fn by_id() -> &'static HashMap<i32, &'static str> {
        static BY_ID: OnceLock<HashMap<i32, &'static str>> = OnceLock::new();
        BY_ID.get_or_init(|| names_by_id(NPC_IDS))
    }

    /// `NpcId.getById(id)`: the constant with this id, or [`NOBODY`] when no constant has it.
    pub fn get_by_id(id: i32) -> i32 {
        if by_id().contains_key(&id) { id } else { NOBODY }
    }

    /// The name of the constant with this id, or none when no constant has it.
    pub fn name_by_id(id: i32) -> Option<&'static str> {
        by_id().get(&id).copied()
    }
}

/// `SceneryId`: each constant's id as a `pub const`, and the lookup by id.
pub mod scenery_id {
    use super::*;

    pub use super::scenery_id_table::*;

    fn by_id() -> &'static HashMap<i32, &'static str> {
        static BY_ID: OnceLock<HashMap<i32, &'static str>> = OnceLock::new();
        BY_ID.get_or_init(|| names_by_id(SCENERY_IDS))
    }

    /// The name of the constant with this id, or none when no constant has it.
    pub fn name_by_id(id: i32) -> Option<&'static str> {
        by_id().get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{ITEM_IDS, NPC_IDS, SCENERY_IDS};

    /// The constants of `class`'s enum, in declaration order, its comments taken out first.
    fn java_constants(class: &str) -> Vec<(String, i32)> {
        let path = format!(
            "{}/../../rsc-map-renderer/game-data/src/main/java/openrsc/gamedata/data/{class}.java",
            env!("CARGO_MANIFEST_DIR")
        );
        let java = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let src = strip_comments(&java);
        let body = &src[src.find(&format!("public enum {class}")).unwrap()..src.find("private final int").unwrap()];
        let body = &body[body.find('{').unwrap() + 1..];
        let b = body.as_bytes();
        let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
        let mut rows = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if !b[i].is_ascii_uppercase() || (i > 0 && word(b[i - 1])) {
                i += 1;
                continue;
            }
            let start = i;
            while i < b.len() && (b[i].is_ascii_uppercase() || b[i].is_ascii_digit() || b[i] == b'_') {
                i += 1;
            }
            if i < b.len() && b[i] == b'(' {
                let close = i + body[i..].find(')').unwrap();
                if let Ok(id) = body[i + 1..close].trim().parse::<i32>() {
                    rows.push((body[start..i].to_string(), id));
                }
                i = close;
            }
        }
        rows
    }

    fn strip_comments(java: &str) -> String {
        let mut out = String::with_capacity(java.len());
        let mut rest = java;
        loop {
            let block = rest.find("/*");
            let line = rest.find("//");
            match (block, line) {
                (Some(b), l) if l.is_none_or(|l| b < l) => {
                    out.push_str(&rest[..b]);
                    rest = &rest[b + rest[b..].find("*/").unwrap() + 2..];
                }
                (_, Some(l)) => {
                    out.push_str(&rest[..l]);
                    rest = &rest[l + rest[l..].find('\n').unwrap_or(rest.len() - l)..];
                }
                _ => {
                    out.push_str(rest);
                    return out;
                }
            }
        }
    }

    /// The `pub const NAME: i32 = id;` lines of a generated table's source.
    fn rust_constants(src: &str) -> Vec<(String, i32)> {
        src.lines()
            .filter_map(|l| l.strip_prefix("pub const "))
            .filter_map(|l| l.split_once(": i32 = "))
            .map(|(name, id)| (name.to_string(), id.trim_end_matches(';').parse().unwrap()))
            .collect()
    }

    fn rows(table: &[(&str, i32)]) -> Vec<(String, i32)> {
        table.iter().map(|&(n, i)| (n.to_string(), i)).collect()
    }

    #[test]
    fn table_is_item_id_java() {
        assert_eq!(rows(ITEM_IDS), java_constants("ItemId"));
    }

    #[test]
    fn constants_are_item_id_java() {
        assert_eq!(rust_constants(include_str!("item_id_table.rs")), java_constants("ItemId"));
    }

    #[test]
    fn table_is_npc_id_java() {
        assert_eq!(rows(NPC_IDS), java_constants("NpcId"));
    }

    #[test]
    fn constants_are_npc_id_java() {
        assert_eq!(rust_constants(include_str!("npc_id_table.rs")), java_constants("NpcId"));
    }

    #[test]
    fn table_is_scenery_id_java() {
        assert_eq!(rows(SCENERY_IDS), java_constants("SceneryId"));
    }

    #[test]
    fn constants_are_scenery_id_java() {
        assert_eq!(rust_constants(include_str!("scenery_id_table.rs")), java_constants("SceneryId"));
    }

    #[test]
    fn commented_out_constants_are_not_constants() {
        let names: Vec<String> = java_constants("SceneryId").into_iter().map(|(n, _)| n).collect();
        assert!(!names.contains(&"VINE".to_string()));
        assert!(names.contains(&"MYSTERIOUS_RUINS_AIR".to_string()));
    }

    #[test]
    fn display_names() {
        assert_eq!(super::item_id::name_of(10), "Coins");
        assert_eq!(super::item_id::name_of(99999), "item 99999");
    }

    #[test]
    fn lookups_by_id() {
        assert_eq!(super::item_id::get_by_id(super::item_id::KNIFE), Some(super::item_id::KNIFE));
        assert_eq!(super::item_id::get_by_id(99999), None);
        assert_eq!(super::npc_id::get_by_id(99999), super::npc_id::NOBODY);
        assert_eq!(super::npc_id::name_by_id(super::npc_id::BANKER), Some("BANKER"));
        assert_eq!(super::scenery_id::name_by_id(super::scenery_id::BANK_CHEST), Some("BANK_CHEST"));
    }
}
