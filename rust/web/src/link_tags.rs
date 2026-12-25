//! `LinkTags`: the link-preview tags a page is sent with (Open Graph and Twitter's, read by Discord and the like, which
//! run no script): `og:site_name`, `og:type`, `og:title`, `og:description` while a count is known, `og:url`,
//! `og:image` with its size, `twitter:card` and `theme-color`. Every page's card is the home page's: [`HEADLINE`], each
//! realm's online count, the image of the realm of the world with the most players now ([`busiest`]); only `og:url` is
//! the page's own.
//!
//! Every URL is absolute, on `site.public_url`, else on the request's own scheme and host; the image's on the game
//! process's origin, which serves it. The image is the realm's 3D card's (`RealmCard3d`), its `?v=` the frame of now
//! ([`realm_card::frame`]), which that image is; a realm without a 3D card has none. A preview cached by its image's
//! address moves on with it.

use fastrsc_java::uri::Uri;
use fastrsc_map::json::Value;
use fastrsc_map::realm_card;

use crate::http::Request;
use crate::http::errors::escape_html;
use crate::map::map_settings::{MapSettings, Realm};

pub const SITE: &str = "FastRSC";
/// The home page's headline (web/frontend content.ts, HEADLINE).
pub const HEADLINE: &str = "FastRSC · RSC botting server";
/// The site's accent (rsc-map-renderer viewer tokens.css, --ov-accent).
pub const THEME: &str = "#e9b949";

/// What a page's card says and shows: its image the card of realm `realm`, none for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub description: Option<String>,
    pub realm: Option<String>,
}

/// The tags of the page at `request`, its worlds as `/api/worlds` lists them (`listing`), `has_card` whether a realm
/// has a 3D card, served at `game`, the game process's origin.
#[allow(clippy::too_many_arguments)]
pub fn of(
    request: &Request,
    settings: &MapSettings,
    public_url: Option<&Uri>,
    game: &str,
    forwarded_https: bool,
    listing: &[Value],
    has_card: &dyn Fn(&str) -> bool,
    now_ms: i64,
) -> String {
    let path = request.original_uri();
    let card = card(&settings.realms, listing);
    let base = base(public_url, request, forwarded_https);
    let mut tags: Vec<(&str, String)> =
        vec![("og:site_name", SITE.into()), ("og:type", "website".into()), ("og:title", card.title.clone())];
    if let Some(d) = &card.description {
        tags.push(("og:description", d.clone()));
    }
    let query = request.query().map_or(String::new(), |q| format!("?{q}"));
    tags.push(("og:url", format!("{base}{path}{query}")));
    if let Some(realm) = card.realm.as_deref().filter(|r| has_card(r)) {
        tags.push((
            "og:image",
            format!("{game}/api/realms/{}/card.jpg?v={}", encode_path_segment(realm), realm_card::frame(now_ms)),
        ));
        tags.push(("og:image:type", "image/jpeg".into()));
        tags.push(("og:image:width", realm_card::WIDTH.to_string()));
        tags.push(("og:image:height", realm_card::HEIGHT.to_string()));
        tags.push(("twitter:card", "summary_large_image".into()));
    }
    let mut out = String::new();
    for (k, v) in tags {
        let attr = if k.starts_with("og:") { "property" } else { "name" };
        out.push_str(&format!("<meta {attr}=\"{k}\" content=\"{}\" />", escape_html(&v)));
    }
    out.push_str(&format!("<meta name=\"theme-color\" content=\"{THEME}\" />"));
    out
}

/// The site's root as browsers reach it, without a trailing slash. The connector serves plain HTTP alone: a request
/// is never `isSecure`.
fn base(public_url: Option<&Uri>, request: &Request, forwarded_https: bool) -> String {
    if let Some(u) = public_url {
        let s = u.to_string();
        return s.strip_suffix('/').map_or_else(|| s.clone(), str::to_string);
    }
    let scheme = if forwarded_https { "https" } else { "http" };
    let host = match request.header("Host") {
        Some(h) if !h.trim().is_empty() => h.to_string(),
        _ => format!("{}:{}", request.server_name(), request.server_port()),
    };
    format!("{scheme}://{host}")
}

/// Every page's card: the headline, each realm's count, the busiest world's realm's image.
pub fn card(realms: &[Realm], listing: &[Value]) -> Card {
    Card { title: HEADLINE.into(), description: counts(realms, listing), realm: busiest(realms, listing) }
}

fn field<'a>(w: &'a Value, key: &str) -> Option<&'a Value> {
    match w {
        Value::Object(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

fn players(w: &Value) -> Option<i64> {
    match field(w, "players") {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn realm_of(w: &Value) -> Option<&str> {
    match field(w, "realm") {
        Some(Value::Str(r)) => Some(r),
        _ => None,
    }
}

/// The realm of the world with the most players now, the first in the listing's order (the realms', then each
/// realm's worlds') among equals; the first realm while no world's count is known, none for none.
pub fn busiest(realms: &[Realm], listing: &[Value]) -> Option<String> {
    let mut best: Option<&str> = None;
    let mut most = -1;
    for w in listing {
        if let (Some(n), Some(r)) = (players(w), realm_of(w))
            && n > most
        {
            most = n;
            best = Some(r);
        }
    }
    best.map(str::to_string).or_else(|| realms.first().map(|r| r.key.clone()))
}

/// Each realm's online count, "Kimchi: 12 online · Radium: 3 online", the realms with none known left out; none for
/// none.
fn counts(realms: &[Realm], listing: &[Value]) -> Option<String> {
    let out: Vec<String> =
        realms.iter().filter_map(|r| realm_count(&r.key, listing).map(|c| format!("{}: {c}", r.name))).collect();
    (!out.is_empty()).then(|| out.join(" · "))
}

/// "12 online" over the realm's worlds whose counts are known; none for none.
fn realm_count(realm: &str, listing: &[Value]) -> Option<String> {
    let mut sum: Option<i64> = None;
    for w in listing {
        if realm_of(w) == Some(realm)
            && let Some(n) = players(w)
        {
            sum = Some(sum.unwrap_or(0) + n);
        }
    }
    sum.map(|s| format!("{s} online"))
}

/// `UriUtils.encodePathSegment(s, "UTF-8")`: every byte but a path segment's own characters (unreserved, sub-delims,
/// `:` and `@`) as `%XX`.
fn encode_path_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
