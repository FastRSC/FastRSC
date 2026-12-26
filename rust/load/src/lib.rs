//! The load generator (`load/`, package `fastrsc.load`): players on the custom client's protocol, the benches that run
//! them against a deployment or the reference, and their reports.

pub mod act;
pub mod atlas;
pub mod bench;
pub mod client;
pub mod crowd;
pub mod dirs;
pub mod embedded_pg;
pub mod error;
pub mod grid;
pub mod jformat;
pub mod jfr;
pub mod kit;
pub mod main_cli;
pub mod mariadb_server;
pub mod mix;
pub mod persist_accounts;
pub mod persist_bench;
pub mod persist_load;
pub mod persist_micro;
pub mod persist_report;
pub mod persist_servers;
pub mod population;
pub mod props;
pub mod report;
pub mod seed;
pub mod servers;
pub mod stress;
pub mod upstream_seed;
pub mod view;
pub mod wire;
