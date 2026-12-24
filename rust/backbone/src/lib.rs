//! The deployment's Postgres behind the game server (`fastrsc.backbone`): the database layer with its migrations
//! and scratch databases, and one world's characters in it ([`store::PgCharacterStore`]).
//!
//! The bus between worlds ([`bus`]), the deployment's worlds and their heartbeats ([`deployment`], [`world_node`]),
//! and the deployment's shared socials ([`social`]). The admin reads and writes and the importer are crates of their
//! own (`fastrsc-admin`, `fastrsc-importer`).

#![forbid(unsafe_code)]

pub mod bus;
pub mod database;
pub mod deployment;
pub mod deployment_config;
pub mod deployment_host;
pub mod hosted_bots;
pub mod hosted_desired;
#[cfg(feature = "host")]
pub mod hosted_owners;
pub mod migrations;
pub mod one_world;
pub mod outage;
pub mod partitions;
pub mod posted_tap;
pub mod realm_players_per_ip;
pub mod rows;
pub mod social;
pub mod sql;
pub mod store;
pub mod world_node;

pub use database::{Config, Database, Own};
pub use deployment::{Deployment, Node};
