//! The world map's audiences (docs/2026-11-24-world-map.md §7), `:map`'s port: a world's rows as each audience is sent
//! them, encoded once for all its viewers ([`map_hub::MapHub`]), and the map renderer's `WorldWire`, the frames' codec.
//! The JVM's bot transport holds the hub for its map links; each world's feed publishes to it.
//! A deliberate deviation (design §2, D-map-link).

#![forbid(unsafe_code)]

pub mod chat_line;
pub mod feed_world;
pub mod game_paths;
pub mod json;
pub mod long_long_map;
pub mod map_hub;
pub mod map_token;
pub mod own;
pub mod public_ids;
pub mod realm_card;
pub mod row;
pub mod scoped_pool;
pub mod view_scope;
pub mod world_wire;
