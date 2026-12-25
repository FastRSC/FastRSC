//! `openrsc.livemap.auth`: one password for the map's viewers ([`PasswordAuth`]), the filter that keeps writes and
//! privileged reads to logged-in viewers ([`auth_filter`]), and logging in ([`auth_controller`]).

pub mod auth_controller;
pub mod auth_filter;
pub mod password_auth;

pub use auth_filter::AuthPolicy;
pub use password_auth::PasswordAuth;
