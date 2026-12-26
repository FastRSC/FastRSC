//! `MapSettings`: the map service's settings, the website's `map.` keys: where it listens, and the realms it maps
//! (each one's bake, made ahead of time by the map's bake tool, and its worlds). Paths are relative to the settings
//! file's folder unless said otherwise.
//!
//! One realm is keyed by its bake's key. Several are `realms = <key>, <key>, …`, in the order the world picker lists
//! them, each with `realm.<key>.bake_dir` and `.worlds` of its own and `realm.<key>.name` defaulting to the key; then
//! `bake_dir`, `worlds` and `name` are not set outside a realm. A key is lowercase letters, digits and `-`.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};

use fastrsc_addresses::client_addresses;
use fastrsc_game_data::server_conf::normalize;
use fastrsc_java::number;
use fastrsc_java::properties::Properties;
use fastrsc_java::string;
use fastrsc_java::uri::Uri;
use fastrsc_map_bake::baked_tree;

use super::client_address::ClientAddress;
use crate::settings::Invalid;

/// `StaffAuth.COOKIE`: the session cookie's name unless `session_cookie` sets one.
pub const COOKIE: &str = "worldmap_session";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSettings {
    pub listen: SocketAddr,
    /// In the order the world picker lists them, at least one, no world in two.
    pub realms: Vec<Realm>,
    pub secure_cookie: CookieSecure,
    pub client_address: ClientAddress,
    /// The game client the service serves at `/play/web`; none for none.
    pub play: Option<Play>,
    /// The `ws://` or `wss://` origin the worlds' JVM endpoints are reached at.
    pub link_origin: Uri,
    /// The `http://` or `https://` origin the game process serves the worlds live at (fastrsc-realm-http), which
    /// pages read: `game_origin`, else `link_origin`'s host on HTTP.
    pub game_origin: String,
    /// The origin the website itself reads and asks the game process at, a loopback one where the pages' goes through
    /// a proxy in front of both: `game_origin_local`, else [`MapSettings::game_origin`].
    pub game_origin_local: String,
    pub session_cookie: SessionCookie,
}

/// The session cookie's name (`session_cookie`), and the names it had before (`session_cookie_former`), which a
/// request is still read by and an answer drops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionCookie {
    pub name: String,
    pub former: Vec<String>,
}

impl SessionCookie {
    pub fn new(name: String, former: Vec<String>) -> Result<SessionCookie, Invalid> {
        for n in former.iter().chain([&name]) {
            if !is_cookie_name(n) {
                return Err(Invalid(format!("a session cookie's name is letters, digits, _ and -, not {n}")));
            }
        }
        if former.contains(&name) {
            return Err(Invalid(format!("session_cookie_former names session_cookie, {name}")));
        }
        Ok(SessionCookie { name, former })
    }
}

/// `[A-Za-z0-9_-]{1,64}`.
fn is_cookie_name(n: &str) -> bool {
    (1..=64).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// When the session cookie is `Secure`: always, never, or for a request that came over https, the connection's own
/// or a trusted proxy's `X-Forwarded-Proto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieSecure {
    Always,
    Never,
    Auto,
}

/// A realm the map shows: its key in the map's URLs, the name the world picker heads its worlds with, its bake, what
/// the settings say the bake is made from, and its worlds in the order the picker lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Realm {
    pub key: String,
    pub name: String,
    pub bake_dir: PathBuf,
    pub bake: BakeInputs,
    pub worlds: Vec<i32>,
}

/// What a realm's bake is made from, as far as the settings say: each none where they do not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BakeInputs {
    pub data_root: Option<PathBuf>,
    pub realm_conf: Option<PathBuf>,
    pub client_cache: Option<PathBuf>,
}

impl BakeInputs {
    /// The bake tool's command that bakes `bake_dir` from these, a placeholder for each one unknown.
    pub fn command(&self, bake_dir: &Path) -> String {
        let or = |p: &Option<PathBuf>, unknown: &str| p.as_ref().map_or_else(|| unknown.to_string(), |p| shown(p));
        format!(
            "java -jar map-bake.jar --out {} --data-root {} --conf {} --client-cache {}",
            shown(bake_dir),
            or(&self.data_root, "<the realm's data root>"),
            or(&self.realm_conf, "<the realm's conf>"),
            or(&self.client_cache, "<the client's Cache folder>")
        )
    }
}

fn shown(p: &Path) -> String {
    p.display().to_string()
}

/// The browser game client: its built folder, holding its `teavm/classes.js` and baked `cache/` and `pack/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    pub client: PathBuf,
}

/// The keys a realm of several sets for itself alone.
const REALM_OWN: [&str; 4] = ["realm_conf", "bake_dir", "worlds", "name"];

impl MapSettings {
    /// Every realm's worlds, realm by realm.
    pub fn worlds(&self) -> Vec<i32> {
        self.realms.iter().flat_map(|r| r.worlds.iter().copied()).collect()
    }

    /// The settings in `p`, its paths relative to `base`; other keys are left to the host. Refused naming the key,
    /// for a setting missing or unreadable.
    pub fn of(p: &Properties, base: &Path) -> Result<MapSettings, Invalid> {
        let realms = realms(p, base)?;
        if !string::is_blank(p.get_or("play_addresses", "")) {
            return Err(Invalid(
                "play_addresses is gone: each world's link is its JVM's endpoint, which the world publishes; set \
                 link_origin, the origin those endpoints are reached at"
                    .to_string(),
            ));
        }
        let names = p.string_property_names();
        for gone in ["feed_token_file", "public_ids_file"] {
            let suffix = format!(".{gone}");
            if names.iter().any(|k| k == gone || k.ends_with(&suffix)) {
                return Err(Invalid(format!(
                    "{gone} is gone: the map reads each world over its JVM's link (link_origin); remove it"
                )));
            }
        }
        let listen = address(string::trim(p.get_or("listen", "127.0.0.1:43620")), "listen")?;
        let secure_cookie = cookie_secure(string::trim(p.get_or("cookie_secure", "auto")))?;
        let public_only = flag(string::trim(p.get_or("public_clients_only", "false")), "public_clients_only")?;
        let client_address = ClientAddress::parse(
            string::trim(p.get_or("client_address_header", "")),
            p.get_or("trusted_proxies", "127.0.0.1, ::1"),
            public_only,
        )?;
        let play = play(p, base)?;
        let link_origin = link_origin(p)?;
        let game_origin = game_origin(p, &link_origin)?;
        let game_origin_local = match string::trim(p.get_or("game_origin_local", "")) {
            "" => game_origin.clone(),
            v => http_origin(v, "game_origin_local")?,
        };
        let former = string::split(p.get_or("session_cookie_former", ""), ',')
            .into_iter()
            .map(string::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .collect();
        let session_cookie = SessionCookie::new(string::trim(p.get_or("session_cookie", COOKIE)).to_string(), former)?;
        Ok(MapSettings {
            listen,
            realms,
            secure_cookie,
            client_address,
            play,
            link_origin,
            game_origin,
            game_origin_local,
            session_cookie,
        })
    }
}

fn flag(v: &str, key: &str) -> Result<bool, Invalid> {
    match string::to_lower_case(v).as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(Invalid(format!("{key} is true or false, not {v}"))),
    }
}

fn cookie_secure(v: &str) -> Result<CookieSecure, Invalid> {
    match string::to_lower_case(v).as_str() {
        "true" => Ok(CookieSecure::Always),
        "false" => Ok(CookieSecure::Never),
        "auto" => Ok(CookieSecure::Auto),
        _ => Err(Invalid(format!("cookie_secure is true, false or auto, not {v}"))),
    }
}

/// `[a-z0-9][a-z0-9-]*`.
fn is_key(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn realms(p: &Properties, base: &Path) -> Result<Vec<Realm>, Invalid> {
    let listed = string::trim(p.get_or("realms", ""));
    let mut out: Vec<Realm> = Vec::new();
    if listed.is_empty() {
        let conf = string::trim(p.get_or("realm_conf", ""));
        let key = if conf.is_empty() { baked_key(&base.join(required(p, "bake_dir")?)) } else { key_of(conf) };
        out.push(realm(p, base, if is_key(&key) { &key } else { "realm" }, "")?);
    } else {
        for own in REALM_OWN {
            if !string::is_blank(p.get_or(own, "")) {
                return Err(Invalid(format!("{own} is set per realm (realm.<key>.{own}) with realms")));
            }
        }
        for part in listed.split(',') {
            let key = string::trim(part);
            if !is_key(key) {
                return Err(Invalid(format!("realms lists keys of lowercase letters, digits and -, not {key}")));
            }
            if out.iter().any(|r| r.key == key) {
                return Err(Invalid(format!("realms lists {key} twice")));
            }
            out.push(realm(p, base, key, &format!("realm.{key}."))?);
        }
    }
    let mut world_realm: HashMap<i32, &str> = HashMap::new();
    let mut bakes: HashMap<PathBuf, &str> = HashMap::new();
    for r in &out {
        for &a in &r.worlds {
            if let Some(was) = world_realm.insert(a, &r.key) {
                return Err(Invalid(format!("world {a} is {was}'s and {}'s", r.key)));
            }
        }
        if let Some(was) = bakes.insert(normalize(&r.bake_dir), &r.key) {
            return Err(Invalid(format!("{was} and {} are baked into the same bake_dir", r.key)));
        }
    }
    Ok(out)
}

/// The realm `key`, its own settings under `prefix` and the shared ones without it.
fn realm(p: &Properties, base: &Path, key: &str, prefix: &str) -> Result<Realm, Invalid> {
    let name = string::trim(p.get_or(&format!("{prefix}name"), ""));
    let bake_dir = base.join(required(p, &format!("{prefix}bake_dir"))?);
    let bake = bake_inputs(p, base, prefix);
    let worlds_key = format!("{prefix}worlds");
    let worlds = worlds_of(required(p, &worlds_key)?, &worlds_key)?;
    Ok(Realm {
        key: key.to_string(),
        name: if name.is_empty() { key } else { name }.to_string(),
        bake_dir,
        bake,
        worlds,
    })
}

fn bake_inputs(p: &Properties, base: &Path, prefix: &str) -> BakeInputs {
    let root = string::trim(p.get_or(&or_shared(p, prefix, "data_root"), ""));
    let conf_key = if prefix.is_empty() { "realm_conf".to_string() } else { format!("{prefix}conf") };
    let conf = string::trim(p.get_or(&conf_key, ""));
    let cache = string::trim(p.get_or(&or_shared(p, prefix, "client_cache"), ""));
    let data_root = (!root.is_empty()).then(|| base.join(root));
    let realm_conf = (!conf.is_empty()).then(|| data_root.as_deref().unwrap_or(base).join(conf));
    BakeInputs { realm_conf, data_root, client_cache: (!cache.is_empty()).then(|| base.join(cache)) }
}

/// The key a realm conf's file name makes: `Path.getFileName`, less a `.conf` ending, in lower case, each character
/// but a letter, a digit and `-` made `-`.
fn key_of(conf: &str) -> String {
    let name = conf.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    assert!(!name.is_empty(), "the conf {conf} names no file");
    let name = name.strip_suffix(".conf").unwrap_or(name);
    string::to_lower_case(name)
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { c } else { '-' })
        .collect()
}

/// The key the bake in `bake_dir` was baked under; `realm` for none.
fn baked_key(bake_dir: &Path) -> String {
    baked_tree::info(bake_dir).map_or_else(|| "realm".to_string(), |i| i.key)
}

/// The property that holds `key` for the realm under `prefix`: its own when set, else the shared one.
fn or_shared(p: &Properties, prefix: &str, key: &str) -> String {
    let own = format!("{prefix}{key}");
    if !prefix.is_empty() && !string::is_blank(p.get_or(&own, "")) { own } else { key.to_string() }
}

fn play(p: &Properties, base: &Path) -> Result<Option<Play>, Invalid> {
    let client = string::trim(p.get_or("play_client", ""));
    if client.is_empty() {
        return Ok(None);
    }
    let dir = base.join(client);
    if !dir.join("teavm/classes.js").is_file() {
        return Err(Invalid(format!("play_client {} holds no teavm/classes.js", dir.display())));
    }
    Ok(Some(Play { client: dir }))
}

/// `link_origin`: a `ws://` or `wss://` origin, a host and maybe a port, no path.
pub fn link_origin(p: &Properties) -> Result<Uri, Invalid> {
    let v = required(p, "link_origin")?;
    let refused = || Invalid(format!("link_origin is ws://host[:port] or wss://host[:port], not {v}"));
    let u = Uri::parse(v).map_err(|_| refused())?;
    let path = u.raw_path();
    if !matches!(u.scheme(), Some("ws" | "wss"))
        || u.host().is_none()
        || u.raw_user_info().is_some()
        || path.is_some_and(|path| !path.is_empty() && path != "/")
        || u.raw_query().is_some()
        || u.raw_fragment().is_some()
    {
        return Err(refused());
    }
    let origin = format!("{}://{}", u.scheme().unwrap_or(""), u.raw_authority().unwrap_or(""));
    Ok(Uri::parse(&origin).expect("an origin a URI was read from parses"))
}

/// `game_origin`: an `http://` or `https://` origin, a host and maybe a port, no path; unset, `link`'s on HTTP
/// (`ws` to `http`, `wss` to `https`), the endpoints' own port serving both.
pub fn game_origin(p: &Properties, link: &Uri) -> Result<String, Invalid> {
    let v = string::trim(p.get_or("game_origin", ""));
    if v.is_empty() {
        let scheme = if link.scheme() == Some("wss") { "https" } else { "http" };
        return Ok(format!("{scheme}://{}", link.raw_authority().unwrap_or("")));
    }
    http_origin(v, "game_origin")
}

/// Setting `key`'s value `v`: an `http://` or `https://` origin, a host and maybe a port, no path.
fn http_origin(v: &str, key: &str) -> Result<String, Invalid> {
    let refused = || Invalid(format!("{key} is http://host[:port] or https://host[:port], not {v}"));
    let u = Uri::parse(v).map_err(|_| refused())?;
    let path = u.raw_path();
    if !matches!(u.scheme(), Some("http" | "https"))
        || u.host().is_none()
        || u.raw_user_info().is_some()
        || path.is_some_and(|path| !path.is_empty() && path != "/")
        || u.raw_query().is_some()
        || u.raw_fragment().is_some()
    {
        return Err(refused());
    }
    Ok(format!("{}://{}", u.scheme().unwrap_or(""), u.raw_authority().unwrap_or("")))
}

fn required<'a>(p: &'a Properties, key: &str) -> Result<&'a str, Invalid> {
    let v = string::trim(p.get_or(key, ""));
    if v.is_empty() {
        return Err(Invalid(format!("{key} is required")));
    }
    Ok(v)
}

/// `worlds`: world numbers by commas, none twice.
pub fn worlds(spec: &str) -> Result<Vec<i32>, Invalid> {
    worlds_of(spec, "worlds")
}

fn worlds_of(spec: &str, key: &str) -> Result<Vec<i32>, Invalid> {
    let mut out = Vec::new();
    for part in string::split(spec, ',') {
        let s = string::trim(part);
        let world = number::parse_int(s, 10).map_err(|_| Invalid(format!("{key} lists world numbers, not {s}")))?;
        if out.contains(&world) {
            return Err(Invalid(format!("{key} lists world {world} twice")));
        }
        out.push(world);
    }
    Ok(out)
}

/// `<host>:<port>` as `InetSocketAddress(InetAddress.getByName(host), port)` reads it: a literal, or a name resolved,
/// its IPv4 addresses before its IPv6 ones (`java.net.preferIPv6Addresses` unset); an empty name is the loopback
/// address.
fn address(host_port: &str, key: &str) -> Result<SocketAddr, Invalid> {
    let refused = || Invalid(format!("{key} takes <host>:<port>, not {host_port}"));
    let colon = host_port.rfind(':').filter(|&c| c > 0).ok_or_else(refused)?;
    let mut host = &host_port[..colon];
    if host.len() >= 2 && host.starts_with('[') && host.ends_with(']') {
        host = &host[1..host.len() - 1];
    }
    let ip = if host.is_empty() {
        IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    } else {
        match client_addresses::literal(host) {
            Some(ip) => ip,
            None => resolve(host).ok_or_else(refused)?,
        }
    };
    let port = number::parse_int(&host_port[colon + 1..], 10).map_err(|_| refused())?;
    let port = u16::try_from(port).map_err(|_| Invalid(format!("port out of range:{port}")))?;
    Ok(SocketAddr::new(ip, port))
}

fn resolve(host: &str) -> Option<IpAddr> {
    let all: Vec<IpAddr> = (host, 0).to_socket_addrs().ok()?.map(|a| a.ip()).collect();
    all.iter().find(|a| a.is_ipv4()).or_else(|| all.first()).copied()
}
