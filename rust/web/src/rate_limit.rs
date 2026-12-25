//! `RateLimit`: the sign-up routes' rate limit, by client address ([`ClientAddress`], the proxy's header where
//! trusted): at most [`READS`] requests a minute of an address, of which [`WRITES`] may change something (a write, or
//! a provider sign-in's start), each counted as it arrives. Past it, 429 `rate_limited` with `Retry-After`. Past
//! [`MAX_ADDRESSES`] addresses in one minute, every other address shares one count. The windows are fixed minutes.
//! Thread-safe.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::http::{Chain, Filter, Request, Response, Thrown};
use crate::map::client_address::ClientAddress;

pub const PATTERNS: [&str; 14] = [
    "/api/me",
    "/api/me/*",
    "/api/hiscores/*",
    "/api/activity",
    "/api/names/*",
    "/api/accounts",
    "/api/accounts/*",
    "/api/auth/oauth/*",
    "/api/play/token",
    // a device code's poll is held to its interval by the code itself (Launchers.poll), so launchers behind one
    // address sign in side by side
    "/api/launcher/device",
    "/api/launcher/link",
    "/api/launcher/deny",
    "/api/staff/users",
    "/api/staff/users/*",
];
pub const READS: i32 = 120;
pub const WRITES: i32 = 20;
pub const MAX_ADDRESSES: usize = 65_536;
const WINDOW_MS: i64 = 60_000;
const OVERFLOW: &str = "(every other address)";
const READ_METHODS: [&str; 3] = ["GET", "HEAD", "OPTIONS"];

pub struct RateLimit {
    addresses: ClientAddress,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    reads: i32,
    writes: i32,
    counts: Mutex<Counts>,
}

struct Counts {
    window: i64,
    by_address: HashMap<String, [i32; 2]>,
}

impl RateLimit {
    /// `clock`: epoch ms.
    pub fn new(
        addresses: ClientAddress,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
        reads: i32,
        writes: i32,
    ) -> RateLimit {
        RateLimit {
            addresses,
            clock: Box::new(clock),
            reads,
            writes,
            counts: Mutex::new(Counts { window: -1, by_address: HashMap::new() }),
        }
    }

    /// Counts a request of `address`; 0 when it is let through, else the ms until the window turns.
    pub fn admit(&self, address: &str, write: bool) -> i64 {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let now = (self.clock)();
        let w = now / WINDOW_MS;
        if w != counts.window {
            counts.window = w;
            counts.by_address.clear();
        }
        let key = if counts.by_address.contains_key(address) || counts.by_address.len() < MAX_ADDRESSES {
            address
        } else {
            OVERFLOW
        };
        let c = counts.by_address.entry(key.to_string()).or_insert([0, 0]);
        if c[0] >= self.reads || write && c[1] >= self.writes {
            return (w + 1) * WINDOW_MS - now;
        }
        c[0] += 1;
        if write {
            c[1] += 1;
        }
        0
    }
}

impl Filter for RateLimit {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        // A user's script files' writes are held to their own count (HostedEndpoints), the lab's sync many a minute.
        let write = !req.uri().starts_with("/api/me/scripts/")
            && (!READ_METHODS.contains(&req.method().to_uppercase().as_str()) || req.uri().ends_with("/start"));
        let wait = self.admit(&self.addresses.of_request(req), write);
        if wait > 0 {
            res.set_status(429);
            res.set_header("Retry-After", Some(&((wait + 999) / 1000).to_string()));
            res.set_header("Cache-Control", Some("no-store"));
            res.set_content_type(Some("application/json"));
            res.set_charset(Some("UTF-8"));
            res.print(r#"{"error":"rate_limited","message":"too many requests: try again shortly"}"#);
            return Ok(());
        }
        chain.next(req, res)
    }
}
