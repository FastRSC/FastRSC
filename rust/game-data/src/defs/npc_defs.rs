//! `NpcDef` and `NpcDefs`.

use std::io;
use std::path::Path;

use crate::data::npc_id;
use crate::error;
use crate::json::{self, Node};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcDef {
    pub id: i32,
    pub name: Option<String>,
    pub combat_level: i32,
    pub hits: i32,
    pub attackable: bool,
    pub aggressive: bool,
    pub respawn_time: i32,
    pub description: Option<String>,
    pub attack: i32,
    pub strength: i32,
    pub defense: i32,
    pub ranged: bool,
    pub members: bool,
}

impl NpcDef {
    pub fn max_hit(&self) -> i32 {
        let max_roll = self.strength.wrapping_mul(64);
        if max_roll <= 0 { 0 } else { (max_roll - 1 + 320) / 640 }
    }

    pub fn poisons(&self) -> bool {
        self.name.as_deref().is_some_and(|n| n.to_lowercase().contains("poison"))
            || self.id == npc_id::DUNGEON_SPIDER
            || self.id == npc_id::TRIBESMAN
            || self.id == npc_id::JUNGLE_SAVAGE
    }
}

#[derive(Clone, Debug, Default)]
pub struct NpcDefs {
    aggressive: Vec<bool>,
    by_id: Vec<Option<NpcDef>>,
}

impl NpcDefs {
    pub fn of(by_id: Vec<Option<NpcDef>>) -> NpcDefs {
        let aggressive = by_id.iter().map(|d| d.as_ref().is_some_and(|d| d.attackable && d.aggressive)).collect();
        NpcDefs { aggressive, by_id }
    }

    /// `NpcDefs.json`'s `npcs` array, then the custom file's when it exists. No base file is no defs, which reads every
    /// NPC as aggressive.
    pub fn load(base_file: Option<&Path>, custom_file: Option<&Path>) -> io::Result<NpcDefs> {
        let Some(base_file) = base_file.filter(|f| f.exists()) else {
            return Ok(NpcDefs::default());
        };
        let mut entries = Vec::new();
        read_into(base_file, &mut entries)?;
        if let Some(custom) = custom_file.filter(|f| f.exists()) {
            read_into(custom, &mut entries)?;
        }
        let max_id = entries.iter().map(|d| d.id).fold(0, i32::max);
        let mut by_id: Vec<Option<NpcDef>> = vec![None; max_id as usize + 1];
        for d in entries {
            let id = usize::try_from(d.id).map_err(|_| error(format!("Index {} out of bounds", d.id)))?;
            by_id[id] = Some(d);
        }
        Ok(NpcDefs::of(by_id))
    }

    pub fn size(&self) -> i32 {
        self.aggressive.len() as i32
    }

    pub fn get(&self, id: i32) -> Option<&NpcDef> {
        usize::try_from(id).ok().and_then(|i| self.by_id.get(i)).and_then(Option::as_ref)
    }

    pub fn name_of(&self, id: i32) -> Option<&str> {
        self.get(id).and_then(|d| d.name.as_deref())
    }

    /// Whether an NPC of the id is attackable and aggressive; an id past the defs is.
    pub fn is_aggressive(&self, id: i32) -> bool {
        match usize::try_from(id).ok().and_then(|i| self.aggressive.get(i)) {
            None => true,
            Some(&a) => a,
        }
    }
}

fn read_into(file: &Path, entries: &mut Vec<NpcDef>) -> io::Result<()> {
    let root = json::read_tree(&std::fs::read(file)?, &file.display().to_string())?;
    let npcs = root.path("npcs");
    if !npcs.is_array() {
        return Err(error(format!("no \"npcs\" array in {}", file.display())));
    }
    for n in npcs.elements() {
        entries.push(NpcDef {
            id: n.path("id").as_int_or(-1),
            name: string_or_null(n.path("name")),
            combat_level: n.path("combatlvl").as_int_or(0),
            hits: n.path("hits").as_int_or(0),
            attackable: n.path("attackable").as_int_or(0) != 0,
            aggressive: n.path("aggressive").as_int_or(0) != 0,
            respawn_time: n.path("respawnTime").as_int_or(0),
            description: string_or_null(n.path("description")),
            attack: n.path("attack").as_int_or(0),
            strength: n.path("strength").as_int_or(0),
            defense: n.path("defense").as_int_or(0),
            ranged: n.path("ranged").as_boolean_or(false),
            members: n.path("isMembers").as_int_or(0) != 0,
        });
    }
    Ok(())
}

/// `asString(null)`.
fn string_or_null(n: &Node) -> Option<String> {
    match n {
        Node::Missing | Node::Null | Node::Array(_) | Node::Object(_) => None,
        _ => Some(n.as_string_or("")),
    }
}
