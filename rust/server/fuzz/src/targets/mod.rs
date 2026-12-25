//! The fuzz targets' bodies: each takes bytes nobody vouches for, as the game server meets them, and returns; a panic
//! is a crash. `fuzz_targets/` runs them under cargo-fuzz, and `rust/daemon/tests/fuzz_seeds.rs` runs each over its
//! seeds on the pinned Rust.

pub mod admin;
pub mod client;
pub mod engine;
pub mod files;
pub mod map;
pub mod store;
pub mod wire;

use std::path::PathBuf;
use std::sync::OnceLock;

/// The checkout's `rust/` directory, where the vectors the differential checks read are: the nearest above the crate
/// that builds this (the fuzz crate, or the daemon's seeds test) holding the server's crate.
pub fn rust_dir() -> PathBuf {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    crate_dir
        .ancestors()
        .find(|d| d.join("server/tests/vectors").is_dir())
        .expect("rust/ above the crate")
        .to_path_buf()
}

/// A gzipped vector file of the checkout, as text; empty where it is missing (a crate built away from its checkout:
/// the differential checks then have no oracle, and the targets still run).
pub fn gz_text(path: &std::path::Path) -> String {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else { return String::new() };
    let mut text = String::new();
    match flate2::read::GzDecoder::new(file).read_to_string(&mut text) {
        Ok(_) => text,
        Err(_) => String::new(),
    }
}

pub fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect()
}

/// `b` cut in pieces of 1 to 300 bytes drawn from `seed`; whole for seed 0.
pub fn pieces(b: &[u8], seed: u8) -> Vec<&[u8]> {
    if seed == 0 {
        return vec![b];
    }
    let mut out = Vec::new();
    let mut x = u32::from(seed);
    let mut at = 0;
    while at < b.len() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let n = std::cmp::min(1 + (x >> 16) as usize % 300, b.len() - at);
        out.push(&b[at..at + n]);
        at += n;
    }
    out
}

/// `b` as text, each byte a Latin-1 char: what a reader that takes any byte as a char gives.
pub fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// `b` split at each `0xFF`, at most `n` parts: one input carrying several fields.
pub fn fields(b: &[u8], n: usize) -> Vec<&[u8]> {
    b.splitn(n, |&c| c == 0xFF).collect()
}

/// A target of an umbrella: its name and its body.
pub type Target = (&'static str, fn(&[u8]));

/// What anyone on the internet reaches before or without signing in: the game port's frames, logins and
/// registrations, the WebSocket port, the PROXY header, a bot transport link, a map control's packets and a page's
/// map token.
pub const PUBLIC: [Target; 7] = [
    ("client_decoders", client::client_decoders),
    ("login_requests", client::login_requests),
    ("websocket", wire::websocket),
    ("proxy_header", wire::proxy_header),
    ("bot_link", wire::bot_link),
    ("map_frames", wire::map_frames),
    ("map_token", map::map_token),
];

/// What the deployment's own parts send a world, and the files it reads: a hosted engine's link and memory, a world's
/// feed, the map's JSON, the bus's messages, an import's export, the admin API's requests and JSON, the data root's
/// files and the regex engine.
pub const INTERNAL: [Target; 10] = [
    ("engine_link", engine::engine_link),
    ("hosted_memory", engine::hosted_memory),
    ("world_wire", map::world_wire),
    ("map_json", map::map_json),
    ("social_wire", store::social_wire),
    ("importer", store::importer),
    ("admin_json", admin::admin_json),
    ("admin_http", admin::admin_http),
    ("data_files", files::data_files),
    ("java_regex", files::java_regex),
];

/// The environment variable that holds an umbrella to one of its targets, by name, for a local run.
pub const ONLY: &str = "FASTRSC_FUZZ_ONLY";

/// One input of an umbrella: its first byte picks the target (or [`ONLY`] does, the byte then ignored), the rest is
/// the target's.
pub fn umbrella(targets: &[Target], data: &[u8]) {
    static ONLY_AT: OnceLock<Option<String>> = OnceLock::new();
    let Some((&pick, rest)) = data.split_first() else { return };
    let only = ONLY_AT.get_or_init(|| std::env::var(ONLY).ok());
    let at = match only {
        Some(name) => {
            targets.iter().position(|(n, _)| n == name).unwrap_or_else(|| panic!("{ONLY}={name}: no such target"))
        }
        None => usize::from(pick) % targets.len(),
    };
    (targets[at].1)(rest);
}

/// An input of `targets[at]` for its umbrella: the byte that picks it, then `body`.
pub fn picked(targets: &[Target], name: &str, body: &[u8]) -> Vec<u8> {
    let at = targets.iter().position(|(n, _)| *n == name).expect("a target of the umbrella");
    let mut out = Vec::with_capacity(body.len() + 1);
    out.push(at as u8);
    out.extend_from_slice(body);
    out
}

pub fn server_public(data: &[u8]) {
    umbrella(&PUBLIC, data);
}

pub fn server_internal(data: &[u8]) {
    umbrella(&INTERNAL, data);
}
