//! A world's host on a machine: its game thread and inbox, its live ticks, its log file, and what a live boot
//! checks first.

pub mod allocations;
pub mod args;
pub mod audit_tool;
pub mod audit_writer;
mod bot_links;
pub use bot_links::{BotHost, BotTransports};
pub mod c_time;
pub mod carrier_watch;
pub mod crash_reports;
pub mod crash_tool;
pub mod data_root_manifest;
pub mod discord_webhooks;
pub mod feed_memory;
pub mod host_settings;
pub mod inbound_log_writer;
pub mod inbound_tool;
pub mod inbox;
pub mod live_check;
pub mod local_time;
pub mod metrics_endpoint;
pub mod server_log;
pub mod sha256;
pub mod unsupported_settings;
pub mod world_thread;
