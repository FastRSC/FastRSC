//! The custom client's family.

mod generator;
mod parser;
mod view_generator;

pub use generator::Generator;
pub use parser::Parser;
pub use view_generator::{ViewGenerator, appearance_bytes};
