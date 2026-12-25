//! The game server's processes as a library: a world on its own (`fastrsc-server`), the server contract a test host
//! drives ([`embedded`]) over the world's content ([`content`]) and its rows ([`store`]), the worlds of a deployment
//! (`fastrsc-deployment`, [`deployment`]) with its own HTTP ([`realm_site`]) and the deployment a lockstep host drives
//! ([`embedded_deployment`]).

#![forbid(unsafe_code)]

pub mod allocator;
pub mod client_pointer_tool;
pub mod content;
pub mod cpu;
pub mod data_root_tool;
pub mod deployment;
pub mod embedded;
pub mod embedded_deployment;
pub mod fake_bots;
pub mod map_endpoints;
pub mod npc_spawns_tool;
pub mod ops;
pub mod realm_site;
pub mod rsa_key_tool;
pub mod shutdown;
pub mod sleepword_bake;
pub mod store;
