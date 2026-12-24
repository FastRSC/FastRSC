//! The definitions of a data root: items, NPCs, scenery, boundaries, spells, prayers, tiles and the skills' tables.

mod definition_loader;
mod definitions;
pub mod defs_xml;
pub mod json_text;
mod rate_table;
mod records;

pub use definition_loader::{DefinitionLoader, Loaded, cascade_interp, interp};
pub use definitions::Definitions;
pub use rate_table::RateTable;
pub use records::*;

#[cfg(test)]
mod tests;
