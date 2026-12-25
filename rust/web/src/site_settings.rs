//! `SiteSettings`: the website's sign-up and sign-in settings, each under `site.` in `web.properties`: the public URL
//! each OAuth provider's redirect URI is made from, the providers, the sign-up routes' rate limits, the realms' labels
//! on the home page, the browser client's login tokens, the map tokens, the launcher, the hosted bots' compiles and
//! the invite codes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fastrsc_java::number;
use fastrsc_java::properties::Properties;
use fastrsc_java::string;
use fastrsc_java::uri::Uri;

use crate::rate_limit;
use crate::settings::Invalid;

pub const PREFIX: &str = "site.";

/// The longest invite code.
pub const MAX_INVITE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSettings {
    pub public_url: Option<Uri>,
    pub providers: Vec<Provider>,
    pub rate_reads: i32,
    pub rate_writes: i32,
    pub realm_labels: BTreeMap<String, RealmLabel>,
    pub play_tokens: PlayTokens,
    pub map_tokens: MapTokenLimits,
    pub launcher: Launcher,
    pub invites: Invites,
    pub hosted: Hosted,
}

/// A realm's label on its home page card, and where a click on it leads; none, the label is plain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealmLabel {
    pub text: String,
    pub href: Option<String>,
}

/// The hosted bots' compiles: the bot-lang compiler the website runs on an assign, none for no assigns; at most
/// `at_once` at once, one a user, each given `seconds` and a heap of `mib` MiB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hosted {
    pub compiler: Option<PathBuf>,
    pub at_once: i32,
    pub seconds: i32,
    pub mib: i32,
}

impl Hosted {
    pub const AT_ONCE: i32 = 2;
    pub const SECONDS: i32 = 20;
    pub const MIB: i32 = 512;
    pub const NONE: Hosted = Hosted { compiler: None, at_once: Self::AT_ONCE, seconds: Self::SECONDS, mib: Self::MIB };
}

/// The login tokens the website mints for its signed-in user's browser client: one opens a login for
/// `unused_seconds` after it is minted, and for `idle_seconds` after each login it opened and that login's logout; a
/// user is minted at most `per_minute` a minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayTokens {
    pub unused_seconds: i32,
    pub idle_seconds: i32,
    pub per_minute: i32,
}

impl PlayTokens {
    pub const UNUSED_SECONDS: i32 = 120;
    pub const IDLE_SECONDS: i32 = 900;
    pub const PER_MINUTE: i32 = 10;
    pub const DEFAULT: PlayTokens = PlayTokens {
        unused_seconds: Self::UNUSED_SECONDS,
        idle_seconds: Self::IDLE_SECONDS,
        per_minute: Self::PER_MINUTE,
    };
}

/// The map tokens minted a minute: at most `per_login` for one signed-in login, and `per_address` for one client
/// address, signed in or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapTokenLimits {
    pub per_login: i32,
    pub per_address: i32,
}

impl MapTokenLimits {
    pub const PER_LOGIN: i32 = 30;
    pub const PER_ADDRESS: i32 = 120;
    pub const DEFAULT: MapTokenLimits = MapTokenLimits { per_login: Self::PER_LOGIN, per_address: Self::PER_ADDRESS };
}

/// The launcher: whether it is served, and how long a session lasts unused. A device code lasts
/// [`DEVICE_SECONDS`](Self::DEVICE_SECONDS) and is polled at most each [`POLL_SECONDS`](Self::POLL_SECONDS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launcher {
    pub enabled: bool,
    pub idle_days: i32,
}

impl Launcher {
    pub const IDLE_DAYS: i32 = 90;
    pub const DEVICE_SECONDS: i32 = 600;
    pub const POLL_SECONDS: i32 = 5;
    pub const OFF: Launcher = Launcher { enabled: false, idle_days: Self::IDLE_DAYS };

    pub fn idle_ms(&self) -> i64 {
        i64::from(self.idle_days) * 86_400_000
    }
}

/// An OAuth 2 authorization-code provider: its id (the path's), the name the page shows, its endpoints, the scope
/// asked, whether PKCE is sent, and the user object's fields. Its secret is never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub client_id: String,
    pub client_secret: String,
    pub authorize_url: Uri,
    pub token_url: Uri,
    pub user_url: Uri,
    pub scope: String,
    pub pkce: bool,
    pub subject_field: String,
    pub username_field: String,
    pub display_field: String,
    pub avatar_field: String,
}

impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Provider[{}, client {}, secret hidden]", self.id, self.client_id)
    }
}

/// The invite codes a first sign-in gives to make its user; none, sign-up is open. The codes are never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Invites {
    pub codes: Vec<String>,
}

impl std::fmt::Debug for Invites {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invites[{} codes hidden]", self.codes.len())
    }
}

impl Invites {
    pub const OPEN: Invites = Invites { codes: Vec::new() };

    /// Whether a first sign-in makes its user only with a code.
    pub fn required(&self) -> bool {
        !self.codes.is_empty()
    }

    /// Whether `code` is one of the codes, each compared in constant time (`MessageDigest.isEqual`).
    pub fn admit(&self, code: Option<&str>) -> bool {
        let Some(code) = code else { return false };
        let given = string::strip(code).as_bytes();
        let mut found = false;
        for c in &self.codes {
            found |= constant_time_equal(c.as_bytes(), given);
        }
        found
    }
}

/// `MessageDigest.isEqual`: whether the two are the same bytes, in a time that depends on `b`'s length only.
fn constant_time_equal(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (i, &y) in b.iter().enumerate() {
        let x = if a.is_empty() { 0 } else { a[i % a.len()] };
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Discord's endpoints and user object.
const DISCORD: [(&str, &str); 9] = [
    ("name", "Discord"),
    ("authorize_url", "https://discord.com/oauth2/authorize"),
    ("token_url", "https://discord.com/api/oauth2/token"),
    ("user_url", "https://discord.com/api/users/@me"),
    ("scope", "identify"),
    ("subject_field", "id"),
    ("username_field", "username"),
    ("display_field", "global_name"),
    ("avatar_field", "avatar"),
];

impl SiteSettings {
    /// No provider: what a `web.properties` without `site.` keys means.
    pub fn none() -> SiteSettings {
        SiteSettings {
            public_url: None,
            providers: Vec::new(),
            rate_reads: rate_limit::READS,
            rate_writes: rate_limit::WRITES,
            realm_labels: BTreeMap::new(),
            play_tokens: PlayTokens::DEFAULT,
            map_tokens: MapTokenLimits::DEFAULT,
            launcher: Launcher::OFF,
            invites: Invites::OPEN,
            hosted: Hosted::NONE,
        }
    }

    /// The redirect URI the provider sends the browser back to, which its app must list exactly.
    ///
    /// # Panics
    /// With no public URL, which [`of`](Self::of) refuses for settings naming a provider.
    pub fn redirect_uri(&self, p: &Provider) -> Uri {
        let base = self.public_url.as_ref().expect("no site.public_url").to_string();
        let base = base.strip_suffix('/').unwrap_or(&base);
        Uri::parse(&format!("{base}/api/auth/oauth/{}/callback", p.id))
            .expect("a public URL and a provider's id make a URI")
    }

    pub fn provider(&self, id: &str) -> Option<&Provider> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// The `site.` keys of `all`; `env` reads an environment variable. Paths are relative to `base`. Refused with the
    /// key named, for a setting missing, unreadable or refused.
    pub fn of(all: &Properties, base: &Path, env: &dyn Fn(&str) -> Option<String>) -> Result<SiteSettings, Invalid> {
        let mut public_url = None;
        if let Some(url) = value(all, "public_url") {
            let u = create(&url)?;
            if !matches!(u.scheme(), Some("https" | "http"))
                || u.host().is_none()
                || u.raw_query().is_some()
                || u.raw_fragment().is_some()
            {
                return Err(Invalid(format!("{PREFIX}public_url is an http(s) URL with no query, not {url}")));
            }
            public_url = Some(u);
        }
        let mut providers = Vec::new();
        if let Some(list) = value(all, "oauth.providers") {
            for id in string::split(&list, ',') {
                let p = string::strip(id);
                if p.is_empty() {
                    continue;
                }
                if !is_provider_id(p) {
                    return Err(Invalid(format!("{PREFIX}oauth.providers names {p}: a provider is a lower-case word")));
                }
                providers.push(provider(all, base, env, p)?);
            }
            if !providers.is_empty() && public_url.is_none() {
                return Err(Invalid(format!("{PREFIX}public_url is needed for a provider's redirect URI")));
            }
        }
        let realm_labels = realm_labels(all)?;
        Ok(SiteSettings {
            public_url,
            providers,
            rate_reads: count(all, "rate_limit_reads", rate_limit::READS)?,
            rate_writes: count(all, "rate_limit_writes", rate_limit::WRITES)?,
            realm_labels,
            play_tokens: PlayTokens {
                unused_seconds: count(all, "play_token_unused_seconds", PlayTokens::UNUSED_SECONDS)?,
                idle_seconds: count(all, "play_token_idle_seconds", PlayTokens::IDLE_SECONDS)?,
                per_minute: count(all, "play_tokens_per_minute", PlayTokens::PER_MINUTE)?,
            },
            map_tokens: MapTokenLimits {
                per_login: count(all, "map_tokens_per_minute", MapTokenLimits::PER_LOGIN)?,
                per_address: count(all, "map_tokens_per_address_minute", MapTokenLimits::PER_ADDRESS)?,
            },
            launcher: launcher(all)?,
            invites: invites(all)?,
            hosted: hosted(all, base)?,
        })
    }
}

/// `[a-z][a-z0-9_-]{0,31}`.
fn is_provider_id(p: &str) -> bool {
    let b = p.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && b[0].is_ascii_lowercase()
        && b[1..].iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// `URI.create`: its `IllegalArgumentException` carries the parse's message.
fn create(s: &str) -> Result<Uri, Invalid> {
    Uri::parse(s).map_err(|e| Invalid(e.message()))
}

fn hosted(all: &Properties, base: &Path) -> Result<Hosted, Invalid> {
    let compiler = value(all, "bot_compiler").map(|c| base.join(c));
    Ok(Hosted {
        compiler,
        at_once: count(all, "bot_compiles_at_once", Hosted::AT_ONCE)?,
        seconds: count(all, "bot_compile_seconds", Hosted::SECONDS)?,
        mib: count(all, "bot_compile_mib", Hosted::MIB)?,
    })
}

fn realm_labels(all: &Properties) -> Result<BTreeMap<String, RealmLabel>, Invalid> {
    let mut labels = BTreeMap::new();
    let realm_prefix = format!("{PREFIX}realm.");
    for key in all.string_property_names() {
        for suffix in [".label", ".label_href"] {
            if !key.starts_with(&realm_prefix) || !key.ends_with(suffix) {
                continue;
            }
            let (begin, end) = (realm_prefix.len(), key.len() - suffix.len());
            // Java's substring throws for a key the prefix and the suffix overlap in, `site.realm.label`.
            if begin > end {
                return Err(Invalid(format!("begin {begin}, end {end}, length {}", key.len())));
            }
            let realm = &key[begin..end];
            if realm.is_empty() || realm.contains('.') {
                return Err(Invalid(format!("{key}: a realm's label is site.realm.<key>{suffix}")));
            }
            let label = value(all, &format!("realm.{realm}.label"));
            let href = value(all, &format!("realm.{realm}.label_href"));
            if href.is_some() && label.is_none() {
                return Err(Invalid(format!("{key} links a label that site.realm.{realm}.label does not set")));
            }
            if let Some(label) = label {
                let href = match href {
                    None => None,
                    Some(h) => Some(label_href(&key, &h)?),
                };
                labels.insert(realm.to_string(), RealmLabel { text: label, href });
            }
        }
    }
    Ok(labels)
}

/// A label's link: a path of the site's own (`/faq#a`), or an https URL.
fn label_href(key: &str, href: &str) -> Result<String, Invalid> {
    if href.starts_with('/')
        && !href.starts_with("//")
        && !href.contains('\\')
        && href.encode_utf16().all(|c| c > u16::from(b' '))
    {
        return Ok(href.to_string());
    }
    match Uri::parse(href) {
        Ok(u) if u.scheme() == Some("https") && u.host().is_some() => Ok(href.to_string()),
        _ => Err(Invalid(format!("{key} is a path of the site's, starting with /, or an https URL, not {href}"))),
    }
}

fn invites(all: &Properties) -> Result<Invites, Invalid> {
    let mut codes = Vec::new();
    if let Some(list) = value(all, "invite_codes") {
        for c in string::split(&list, ',') {
            let code = string::strip(c);
            if code.is_empty() {
                continue;
            }
            if string::length(code) > MAX_INVITE || !code.encode_utf16().all(|ch| ch > u16::from(b' ') && ch < 127) {
                return Err(Invalid(format!(
                    "{PREFIX}invite_codes holds a code of more than {MAX_INVITE} characters, or of a space or a \
                     character outside ASCII"
                )));
            }
            codes.push(code.to_string());
        }
    }
    Ok(Invites { codes })
}

fn launcher(all: &Properties) -> Result<Launcher, Invalid> {
    let on = value(all, "launcher");
    if let Some(on) = &on
        && on != "true"
        && on != "false"
    {
        return Err(Invalid(format!("{PREFIX}launcher is true or false, not {on}")));
    }
    if value(all, "launcher_addresses").is_some() {
        return Err(Invalid(format!(
            "{PREFIX}launcher_addresses is gone: each world's link is its JVM's endpoint, which the world publishes; \
             set map.link_origin, the origin those endpoints are reached at"
        )));
    }
    Ok(Launcher {
        enabled: on.as_deref() == Some("true"),
        idle_days: count(all, "launcher_idle_days", Launcher::IDLE_DAYS)?,
    })
}

fn count(all: &Properties, key: &str, otherwise: i32) -> Result<i32, Invalid> {
    let Some(v) = value(all, key) else { return Ok(otherwise) };
    match number::parse_int(&v, 10) {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(Invalid(format!("{PREFIX}{key} is a count above 0, not {v}"))),
    }
}

fn provider(
    all: &Properties,
    base: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    id: &str,
) -> Result<Provider, Invalid> {
    let at = format!("oauth.{id}.");
    let known: &[(&str, &str)] = if id == "discord" { &DISCORD } else { &[] };
    let mut v = BTreeMap::new();
    for key in [
        "name",
        "authorize_url",
        "token_url",
        "user_url",
        "scope",
        "subject_field",
        "username_field",
        "display_field",
        "avatar_field",
    ] {
        let mut s = value(all, &format!("{at}{key}"));
        if s.is_none() {
            s = if key == "name" && known.is_empty() {
                Some(id.to_string())
            } else {
                known.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
            };
        }
        let s = match s {
            Some(s) => s,
            None if matches!(key, "username_field" | "display_field" | "avatar_field") => String::new(),
            None => return Err(Invalid(format!("{PREFIX}{at}{key} is missing"))),
        };
        v.insert(key, s);
    }
    let Some(client_id) = value(all, &format!("{at}client_id")) else {
        return Err(Invalid(format!("{PREFIX}{at}client_id is missing")));
    };
    let file = value(all, &format!("{at}client_secret_file"));
    let var = value(all, &format!("{at}client_secret_env"));
    if file.is_none() == var.is_none() {
        return Err(Invalid(format!(
            "{PREFIX}{at}client_secret_file or {PREFIX}{at}client_secret_env names the client secret, one of them"
        )));
    }
    let secret = if let Some(file) = file {
        let f = base.join(file);
        let text = std::fs::read(&f)
            .map_err(|e| crate::settings::io_message(&f, &e))
            .and_then(|b| {
                String::from_utf8(b).map_err(|e| format!("Input length = {}", e.utf8_error().error_len().unwrap_or(1)))
            })
            .map_err(|m| Invalid(format!("{PREFIX}{at}client_secret_file {} cannot be read: {m}", f.display())))?;
        string::strip(string::lines(&text).first().copied().unwrap_or("")).to_string()
    } else {
        let var = var.expect("one of the file and the variable");
        env(&var).map_or_else(String::new, |s| string::strip(&s).to_string())
    };
    if secret.is_empty() {
        return Err(Invalid(format!("{PREFIX}{at}client secret is empty")));
    }
    let pkce = value(all, &format!("{at}pkce"));
    let uri = |key: &str| -> Result<Uri, Invalid> {
        let s = &v[key];
        let u = create(s)?;
        if !matches!(u.scheme(), Some("https" | "http")) {
            return Err(Invalid(format!("{PREFIX}{at}{key} is an http(s) URL, not {s}")));
        }
        Ok(u)
    };
    Ok(Provider {
        id: id.to_string(),
        name: v["name"].clone(),
        client_id,
        client_secret: secret,
        authorize_url: uri("authorize_url")?,
        token_url: uri("token_url")?,
        user_url: uri("user_url")?,
        scope: v["scope"].clone(),
        pkce: pkce.is_none() || pkce.as_deref() == Some("true"),
        subject_field: v["subject_field"].clone(),
        username_field: v["username_field"].clone(),
        display_field: v["display_field"].clone(),
        avatar_field: v["avatar_field"].clone(),
    })
}

/// A `site.` setting, stripped; none for one unset or blank.
fn value(all: &Properties, key: &str) -> Option<String> {
    let s = all.get(&format!("{PREFIX}{key}"))?;
    (!string::is_blank(s)).then(|| string::strip(s).to_string())
}
