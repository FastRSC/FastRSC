//! `LiveMapWebConfig`: serves the map's stream at `/api/ws`, to pages of the map's own origin, recording whether each
//! viewer is logged in and where it connects from; and reads every polled topic again after a logged-in viewer's write
//! to `/api`.

use std::net::IpAddr;
use std::sync::{Arc, LazyLock};

use fastrsc_http::websocket::{Attributes, Endpoint, HandshakeInterceptor};
use fastrsc_http::{Request, Response, Site};

use crate::auth::PasswordAuth;
use crate::auth::password_auth::AUTHED_ATTR;
use crate::live::StreamHandler;
use crate::live::stream_handler::{AUTHED_ATTR as WS_AUTHED_ATTR, PEER_ATTR};
use crate::log::{self, Level, Logger};
use crate::same_origin;
use crate::stream::TopicHub;

static SAME_ORIGIN_LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.SameOrigin"));

const READ_METHODS: [&str; 3] = ["GET", "HEAD", "OPTIONS"];

pub fn register(
    site: &mut Site,
    auth: Arc<PasswordAuth>,
    stream: Arc<StreamHandler>,
    topics: Arc<TopicHub>,
) -> Result<(), String> {
    site.interceptor(&["/api/**"], move |req: &Request, res: &Response| {
        if !READ_METHODS.contains(&req.method())
            && res.status() < 400
            && req.attribute::<bool>(AUTHED_ATTR) == Some(&true)
            && !req.uri().starts_with("/api/auth/")
        {
            topics.touch_all();
        }
    })?;
    let same_origin = |req: &Request, res: &mut Response, _: &mut Attributes| {
        same_origin::before_handshake(req, res, &|msg: &str| SAME_ORIGIN_LOG(Level::Info, msg, None))
    };
    let attributes = move |req: &Request, _: &mut Response, attrs: &mut Attributes| {
        attrs.insert(WS_AUTHED_ATTR.into(), Box::new(auth.authed(req)));
        attrs.insert(PEER_ATTR.into(), Box::new(peer(req)));
        true
    };
    // `setAllowedOriginPatterns("*")`'s `OriginHandshakeInterceptor`, last, allows every origin: it is left out.
    let interceptors: Vec<Box<dyn HandshakeInterceptor>> = vec![Box::new(same_origin), Box::new(attributes)];
    site.websocket("/api/ws", Endpoint::new(interceptors, stream))
}

/// The viewer's address, an IPv6 one as its /64: Cloudflare's report of it when the connection came from a local
/// tunnel, else the connection's own.
pub fn peer(req: &Request) -> String {
    let Some(hop) = req.remote().map(|a| canonical(a.ip())) else { return "?".into() };
    let edge = req.header("CF-Connecting-IP");
    if let Some(edge) = edge
        && hop.is_loopback()
    {
        return match of_literal(edge.trim()) {
            Some(a) => key(a),
            None => "?".into(),
        };
    }
    key(hop)
}

/// `InetAddress.ofLiteral`: an IPv4 or IPv6 literal, an IPv6 one possibly in brackets, an IPv4-mapped IPv6 one an
/// IPv4 address.
fn of_literal(s: &str) -> Option<IpAddr> {
    let s = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')).unwrap_or(s);
    s.parse::<IpAddr>().ok().map(canonical)
}

/// An IPv4-mapped IPv6 address as the IPv4 one, as Java's `InetAddress` holds it.
fn canonical(a: IpAddr) -> IpAddr {
    match a {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    }
}

/// An IPv6 address as its /64, an IPv4 one as its dotted quad.
pub fn key(address: IpAddr) -> String {
    match address {
        IpAddr::V6(v6) => {
            let b = v6.octets();
            format!(
                "{:02x}{:02x}:{:02x}{:02x}:{:02x}{:02x}:{:02x}{:02x}::/64",
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
            )
        }
        IpAddr::V4(v4) => v4.to_string(),
    }
}
