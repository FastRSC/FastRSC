//! The NPC drop tables.

mod drop_table;
mod npc_drops;
mod npc_drops_format;

pub use drop_table::{Accessor, Drop, DropTable, Kind, TableId};
pub use npc_drops::{BadLuck, NpcDrops};
pub use npc_drops_format::NpcDropsFormat;

#[cfg(test)]
mod tests;
