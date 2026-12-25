//! The paths the game process serves over HTTP on its WebSocket ports (fastrsc-realm-http), which the website hands on
//! to it.

/// The path prefixes, matched against a request target's raw path: `/api/realms` itself stays the website's.
pub const PREFIXES: [&str; 2] = ["/api/worlds", "/api/realms/"];

/// Whether `raw_path`, a request target's path as sent, is the game process's.
pub fn served(raw_path: &str) -> bool {
    PREFIXES.iter().any(|p| raw_path.starts_with(p))
}
