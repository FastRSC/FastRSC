//! The defs read from the server's XML: `ObjectDef(s)` (`GameObjectDef.xml`), `DoorDef(s)` (`DoorDef.xml`) and
//! `TileDef(s)` (`TileDef.xml`), each indexed by its position in the file.

use std::io;
use std::path::Path;

use super::XmlTree;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectDef {
    pub id: i32,
    pub name: Option<String>,
    pub typ: i32,
    pub width: i32,
    pub height: i32,
    pub command1: Option<String>,
    pub command2: Option<String>,
}

impl ObjectDef {
    pub fn is_climbable(&self) -> bool {
        let Some(c) = &self.command1 else { return false };
        matches!(c.to_lowercase().as_str(), "climb-up" | "climb-down" | "climb up" | "climb down" | "go up" | "go down")
    }
}

#[derive(Clone, Debug, Default)]
pub struct ObjectDefs {
    by_id: Vec<ObjectDef>,
}

impl ObjectDefs {
    pub fn load_xml(file: &Path) -> io::Result<ObjectDefs> {
        ObjectDefs::from_xml(&XmlTree::parse_file(file)?)
    }

    pub fn from_xml(root: &XmlTree) -> io::Result<ObjectDefs> {
        let mut by_id = Vec::new();
        for (id, d) in root.children_named("GameObjectDef").enumerate() {
            by_id.push(ObjectDef {
                id: id as i32,
                name: d.text_of("name").map(str::to_string),
                typ: d.int_of("type", 0)?,
                width: d.int_of("width", 1)?,
                height: d.int_of("height", 1)?,
                command1: d.text_of("command1").map(str::to_string),
                command2: d.text_of("command2").map(str::to_string),
            });
        }
        Ok(ObjectDefs { by_id })
    }

    pub fn get(&self, id: i32) -> Option<&ObjectDef> {
        usize::try_from(id).ok().and_then(|i| self.by_id.get(i))
    }

    pub fn size(&self) -> i32 {
        self.by_id.len() as i32
    }

    pub fn is_generic_free_door(&self, id: i32) -> bool {
        id == 57 || id == 60 || id == 64
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorDef {
    pub name: Option<String>,
    pub door_type: i32,
    pub non_blocking: i32,
    pub command1: Option<String>,
    pub command2: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DoorDefs {
    by_id: Vec<DoorDef>,
}

impl DoorDefs {
    pub fn load_xml(file: &Path) -> io::Result<DoorDefs> {
        DoorDefs::from_xml(&XmlTree::parse_file(file)?)
    }

    pub fn from_xml(root: &XmlTree) -> io::Result<DoorDefs> {
        let mut by_id = Vec::new();
        for d in root.children_named("DoorDef") {
            by_id.push(DoorDef {
                name: d.text_of("name").map(str::to_string),
                door_type: d.int_of("doorType", 0)?,
                non_blocking: d.int_of("unknown", 0)?,
                command1: d.text_of("command1").map(str::to_string),
                command2: d.text_of("command2").map(str::to_string),
            });
        }
        Ok(DoorDefs { by_id })
    }

    pub fn get(&self, id: i32) -> Option<&DoorDef> {
        usize::try_from(id).ok().and_then(|i| self.by_id.get(i))
    }

    pub fn size(&self) -> i32 {
        self.by_id.len() as i32
    }

    pub fn name(&self, id: i32) -> Option<&str> {
        self.get(id).and_then(|d| d.name.as_deref())
    }

    pub fn door_type(&self, id: i32) -> i32 {
        self.get(id).map_or(0, |d| d.door_type)
    }

    pub fn collides(&self, id: i32) -> bool {
        self.get(id).is_some_and(|d| d.non_blocking == 0 && d.door_type != 0)
    }

    pub fn is_openable(&self, id: i32) -> bool {
        let Some(e) = self.get(id) else { return false };
        if e.door_type != 1 {
            return false;
        }
        match e.command1.as_deref() {
            None | Some("") => false,
            Some(cmd) => !fastrsc_java::string::equals_ignore_case(cmd, "WalkTo"),
        }
    }

    pub fn is_generic_free_door(&self, id: i32) -> bool {
        id == 2 || id == 8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileDef {
    pub object_type: i32,
    pub colour: i32,
    pub tile_value: i32,
}

#[derive(Clone, Debug, Default)]
pub struct TileDefs {
    by_id: Vec<TileDef>,
}

impl TileDefs {
    pub fn load_xml(file: &Path) -> io::Result<TileDefs> {
        TileDefs::from_xml(&XmlTree::parse_file(file)?)
    }

    pub fn from_xml(root: &XmlTree) -> io::Result<TileDefs> {
        let mut by_id = Vec::new();
        for d in root.children_named("TileDef") {
            by_id.push(TileDef {
                object_type: d.int_of("objectType", 0)?,
                colour: d.int_of("colour", 0)?,
                tile_value: d.int_of("unknown", 0)?,
            });
        }
        Ok(TileDefs { by_id })
    }

    fn get(&self, id: i32) -> Option<&TileDef> {
        usize::try_from(id).ok().and_then(|i| self.by_id.get(i))
    }

    pub fn object_type(&self, id: i32) -> i32 {
        self.get(id).map_or(0, |d| d.object_type)
    }

    pub fn colour(&self, id: i32) -> i32 {
        self.get(id).map_or(0, |d| d.colour)
    }

    pub fn tile_value(&self, id: i32) -> i32 {
        self.get(id).map_or(0, |d| d.tile_value)
    }
}
