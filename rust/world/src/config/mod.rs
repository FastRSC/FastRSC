//! A world's configuration, read from its conf.

mod conf_settings;
mod config_exception;
mod config_parser;
mod database_type;
pub mod server_config;

pub use conf_settings::{ConfSettings, Loaded};
pub use config_exception::ConfigException;
pub use config_parser::ConfigParser;
pub use database_type::DatabaseType;
pub use server_config::ServerConfig;

#[cfg(test)]
mod tests;
