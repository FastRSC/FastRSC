//! `openrsc.gamedata.defs`: the server's definitions and locs files, read as the Java reads them.

mod extra_defs;
mod item_defs;
mod locs;
mod npc_defs;
mod xml_defs;
pub mod xml_tree;

pub use extra_defs::*;
pub use item_defs::{EquipmentTabItems, ItemDef, ItemDefs};
pub use locs::{boundary_locs, ground_item_locs, npc_locs, scenery_locs};
pub use npc_defs::{NpcDef, NpcDefs};
pub use xml_defs::{DoorDef, DoorDefs, ObjectDef, ObjectDefs, TileDef, TileDefs};
pub use xml_tree::XmlTree;
