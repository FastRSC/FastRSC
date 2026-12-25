//! The fastrsc game server's engine: one world, owned by its game thread.
//!
//! The engine reads no clock, opens no socket or file and starts no thread: its host hands it the world's data, the
//! clock and the network's events ([`game_server::Host`], [`net`]). [`boot`], which reads a data root from disk, and
//! the daemon are the host's side, behind the `host` feature.

#![forbid(unsafe_code)]

pub mod account_play;
pub mod action;
pub mod audit;
#[cfg(feature = "host")]
pub mod boot;
pub mod calendar;
pub mod combat;
pub mod content;
pub mod countdown;
pub mod digest;
pub mod event;
pub mod fault;
pub mod feed;
pub mod game_server;
pub mod handoff;
#[cfg(feature = "host")]
pub mod host;
pub mod login;
pub mod market;
pub mod model;
pub mod net;
pub mod not_built;
pub mod npc;
pub mod ops;
pub mod persist;
pub mod player;
pub mod plugin_census;
pub mod protocol;
pub mod recorded;
pub mod restore;
pub mod rng;
pub mod roster;
pub mod settings;
pub mod social;
pub mod sql_lane;
pub mod stack;
pub mod staff;
pub mod tick;
pub mod tzdb;
pub mod view;

pub use fault::Fault;
pub use game_server::GameServer;
