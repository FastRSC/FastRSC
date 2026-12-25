//! `fastrsc.web.map`: the world map's service.

pub mod auth_endpoints;
pub mod build_header;
pub mod cache_policy;
pub mod client_address;
pub mod client_flags;
pub mod game_site;
pub mod host_pages;
pub mod map_service;
pub mod map_settings;
pub mod map_tokens;
pub mod map_web;
pub mod page_build;
pub mod play_endpoints;
pub mod realm_address;
pub mod realm_addresses;
pub mod realm_files;
pub mod realms_endpoint;
pub use fastrsc_http::shared_cache;
pub mod staff_auth;
pub mod staff_logins;
pub use fastrsc_live_map::write_guard;
