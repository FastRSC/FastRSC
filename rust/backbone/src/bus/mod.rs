//! `fastrsc.backbone.bus`: the messages between a deployment's worlds (design §8): one world's place on the bus
//! ([`endpoint`]), in the deployment's Postgres ([`pg_bus`]), in memory for worlds in one process ([`memory_bus`]),
//! or none for a world on its own ([`no_bus`]).

pub mod endpoint;
pub mod memory_bus;
pub mod message;
pub mod no_bus;
pub mod pg_bus;

pub use endpoint::{Bus, Delivery, Endpoint, Log, Mode, Snapshot};
pub use message::{ALL_WORLDS, EVERY_WORLD, Key, Message};
