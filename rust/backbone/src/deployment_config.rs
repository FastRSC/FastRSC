//! `fastrsc.backbone.DeploymentConfig`: what one process of a deployment boots (design §8): the deployment's database
//! and bus, its realms, and the worlds this process runs. Read from a properties file:
//!
//! ```text
//! database.url = jdbc:postgresql://db.example/fastrsc
//! database.user = fastrsc
//! database.password_file = /etc/fastrsc/database-password   (optional; its first line)
//! database.pool = 8
//! bus = postgres                                             (or memory, when every world is in this process)
//! expiry_seconds = 30                                       (at least three times heartbeat_seconds)
//! heartbeat_seconds = 5
//! bus_retention_minutes = 60
//! game_log_retention_days = 90                              (optional; unset keeps 365 days of game_log)
//! login_history_retention_days = 365                        (optional; unset keeps 365 days of the login history)
//! realms = radium, kimchi
//! realm.radium.data_root = /srv/fastrsc/server              (optional; each world of the realm's, unless it names one)
//! realm.radium.conf = /etc/fastrsc/radium.conf              (optional; likewise: the realm's rules)
//! realm.radium.overrides = spawn_auction_npcs=false         (optional; before each world's own)
//! world.1.name = Uranium
//! world.1.realm = radium
//! world.1.data_root = /srv/fastrsc/uranium                  (its realm's unless set)
//! world.1.conf = uranium.conf                               (its realm's unless set)
//! world.1.overrides = server_port=43594, server_name=Uranium
//! world.1.take_over = false
//! world.1.store_lanes = 8
//! world.1.lazy_autosaves = true                             (optional: false makes autosaves wait for the log's flush)
//! world.1.log_dir = /var/log/fastrsc                        (optional; the data root's logs by default)
//! import.preservation = radium                              (the importer's source servers, by name, to realms)
//! import.uranium = radium
//! import.cabbage = kimchi
//! import.coleslaw = kimchi
//! metrics.listen = 127.0.0.1:9460                           (this process's metrics endpoint, host:port or off)
//! ```
//!
//! A world's `server_name` is its name unless an override names another, and its `world_number` its number, which no
//! override may change. Worlds boot in number order. A realm is one ruleset (design §8): its worlds take its conf, and
//! `max_players_per_ip` counts across them, so a world's own overrides may not set it. The `import.*` keys are the
//! importer's realm map (design §9): a source server named there (metadata.txt's Server, or the name an operator gives
//! a database) imports into that realm, one not named is refused. `deployment.example.properties` beside the Java
//! module is this project's deployment; `deploy/` holds its two realms.

use crate::database::Config;
use fastrsc_java::properties::Properties;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The highest world number: a 235 client's private message id carries the sender's world in two bytes
/// (Payload235Generator.java:527). A client before 205 is sent a friend's world in one byte, where a number past what
/// it shows goes out as one fixed value (`rev177.Generator`, `rev203.Generator`).
pub const MAX_WORLD_NUMBER: i32 = 65_535;

/// The settings that are a realm's and never one world's: `max_players_per_ip` counts across its worlds;
/// `want_experience_cap` decides how its characters' experience is held, and a world with it would load a count past
/// an unsigned int's as that int's top and save it so (Xp.loaded). In `Set.of`'s order for these two.
pub const REALM_ONLY: [&str; 2] = ["max_players_per_ip", "want_experience_cap"];

/// How many heartbeat intervals the expiry is at least (docs/backbone.md, Heartbeat and expiry): a world back from an
/// outage beats within an interval of the database answering, inside the grace of one expiry the first world back
/// gives it, and a world that is merely slow misses two beats in a row before anyone may reap it.
pub const EXPIRY_BEATS: i64 = 3;

/// `metrics.listen`'s default (`MetricsEndpoint.DEFAULT`).
pub const METRICS_DEFAULT: &str = "127.0.0.1:9460";

/// Why a config was refused: `IllegalArgumentException` (its message is what the process prints), or the file could
/// not be read (`IOException`, its `toString`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    Invalid(String),
    Io(String),
}

impl std::fmt::Display for ConfigError {
    /// What `Main` prints for it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Invalid(m) => f.write_str(m),
            ConfigError::Io(e) => write!(f, "could not read the config: {e}"),
        }
    }
}

fn invalid(m: impl Into<String>) -> ConfigError {
    ConfigError::Invalid(m.into())
}

/// A world this process boots: its number (unique across the deployment), name, realm and upstream conf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub number: i32,
    pub name: String,
    pub realm: String,
    pub data_root: PathBuf,
    pub conf: String,
    /// In `LinkedHashMap`'s order: `server_name`, `world_number`, then the realm's and the world's own.
    pub overrides: Vec<(String, String)>,
    pub take_over: bool,
    pub store_lanes: i32,
    pub log_dir: PathBuf,
    pub lazy_autosaves: bool,
}

impl World {
    pub fn overrides_map(&self) -> BTreeMap<String, String> {
        self.overrides.iter().cloned().collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentConfig {
    pub database: Config,
    pub memory_bus: bool,
    pub expiry: Duration,
    pub heartbeat: Duration,
    pub bus_retention: Duration,
    pub game_log_retention_days: Option<i32>,
    pub login_history_retention_days: Option<i32>,
    pub realms: Vec<String>,
    pub worlds: Vec<World>,
    pub imports: BTreeMap<String, String>,
    pub metrics_listen: String,
}

impl DeploymentConfig {
    /// The record's constructor's checks, on whole seconds.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        database: Config,
        memory_bus: bool,
        expiry_seconds: i64,
        heartbeat_seconds: i64,
        bus_retention: Duration,
        game_log_retention_days: Option<i32>,
        login_history_retention_days: Option<i32>,
        realms: Vec<String>,
        worlds: Vec<World>,
        imports: BTreeMap<String, String>,
        metrics_listen: String,
    ) -> Result<DeploymentConfig, ConfigError> {
        if heartbeat_seconds <= 0 {
            return Err(invalid(format!("heartbeat_seconds is more than 0, not {heartbeat_seconds}")));
        }
        let least = heartbeat_seconds.saturating_mul(EXPIRY_BEATS);
        if expiry_seconds < least {
            return Err(invalid(format!(
                "expiry_seconds is at least {EXPIRY_BEATS} times heartbeat_seconds ({heartbeat_seconds}), {least}, not {expiry_seconds}: a world back from an outage, or one that misses a beat, would be reaped while it still beats"
            )));
        }
        Ok(DeploymentConfig {
            database,
            memory_bus,
            expiry: Duration::from_secs(expiry_seconds as u64),
            heartbeat: Duration::from_secs(heartbeat_seconds as u64),
            bus_retention,
            game_log_retention_days,
            login_history_retention_days,
            realms,
            worlds,
            imports,
            metrics_listen,
        })
    }

    pub fn read(file: &Path) -> Result<DeploymentConfig, ConfigError> {
        let text = std::fs::read(file).map_err(|e| io(file, &e))?;
        let text = String::from_utf8(text)
            .map_err(|_| ConfigError::Io("java.nio.charset.MalformedInputException: Input length = 1".to_string()))?;
        let p = Properties::load(&text).map_err(invalid)?;
        let absolute = std::path::absolute(file).map_err(|e| io(file, &e))?;
        of(&p, absolute.parent().unwrap_or(Path::new("/")))
    }
}

/// An `IOException`'s `toString`, as `Files` throws it for `file`.
fn io(file: &Path, e: &std::io::Error) -> ConfigError {
    let shown = file.display();
    ConfigError::Io(match e.kind() {
        std::io::ErrorKind::NotFound => format!("java.nio.file.NoSuchFileException: {shown}"),
        std::io::ErrorKind::PermissionDenied => format!("java.nio.file.AccessDeniedException: {shown}"),
        std::io::ErrorKind::IsADirectory => "java.io.IOException: Is a directory".to_string(),
        _ => format!("java.nio.file.FileSystemException: {shown}: {e}"),
    })
}

/// `Integer.parseInt`.
fn parse_int(v: &str) -> Result<i32, ConfigError> {
    v.parse::<i32>().map_err(|_| invalid(format!("For input string: \"{v}\"")))
}

/// `Long.parseLong`.
fn parse_long(v: &str) -> Result<i64, ConfigError> {
    v.parse::<i64>().map_err(|_| invalid(format!("For input string: \"{v}\"")))
}

/// `Boolean.parseBoolean`.
fn parse_boolean(v: &str) -> bool {
    v.eq_ignore_ascii_case("true")
}

/// Java's `trim`: every char at or below a space off both ends.
fn trim(v: &str) -> &str {
    v.trim_matches(|c: char| c <= ' ')
}

fn blank(v: &str) -> bool {
    v.chars().all(char::is_whitespace)
}

/// `base` what a relative path in `p` is relative to.
pub fn of(p: &Properties, base: &Path) -> Result<DeploymentConfig, ConfigError> {
    let mut password = None;
    if let Some(password_file) = p.get("database.password_file")
        && !blank(password_file)
    {
        let path = base.join(trim(password_file));
        let text = std::fs::read(&path).map_err(|e| io(&path, &e))?;
        let text = String::from_utf8(text)
            .map_err(|_| ConfigError::Io("java.nio.charset.MalformedInputException: Input length = 1".to_string()))?;
        let first = text
            .split(['\n', '\r'])
            .next()
            .filter(|_| !text.is_empty())
            .ok_or_else(|| invalid("java.util.NoSuchElementException".to_string()))?;
        password = Some(trim(first).to_string());
    }
    let pool = parse_int(trim(p.get_or("database.pool", "8")))?;
    let db =
        Config::of_url(required(p, "database.url")?, required(p, "database.user")?, password.as_deref(), "fastrsc")
            .map_err(|e| invalid(e.to_string()))?
            .with_pool(pool.max(0) as usize);
    let bus = trim(p.get_or("bus", "postgres"));
    if bus != "postgres" && bus != "memory" {
        return Err(invalid(format!("bus is postgres or memory, not {bus}")));
    }
    let realms = list(p.get_or("realms", ""));
    let mut imports = BTreeMap::new();
    let mut numbers = std::collections::BTreeSet::new();
    let names = p.string_property_names();
    for key in &names {
        if let Some(source) = key.strip_prefix("import.") {
            let source = trim(source).to_lowercase();
            let realm = trim(p.get(key).unwrap_or_default());
            if source.is_empty() || !realms.iter().any(|r| r == realm) {
                return Err(invalid(format!(
                    "{key} names realm {realm}, which is not among the realms {}",
                    java_list(&realms)
                )));
            }
            imports.insert(source, realm.to_string());
        }
        if key.starts_with("world.") {
            let parts: Vec<&str> = key.splitn(3, '.').collect();
            if parts.len() != 3 {
                return Err(invalid(format!("not world.<number>.<key>: {key}")));
            }
            numbers.insert(parse_int(parts[1])?);
        }
    }
    for key in &names {
        if key.starts_with("realm.") {
            let parts: Vec<&str> = key.splitn(3, '.').collect();
            if parts.len() != 3
                || !realms.iter().any(|r| r == parts[1])
                || !["data_root", "conf", "overrides"].contains(&parts[2])
            {
                return Err(invalid(format!(
                    "not realm.<one of {}>.data_root, .conf or .overrides: {key}",
                    java_list(&realms)
                )));
            }
        }
    }
    let mut worlds = Vec::new();
    for n in numbers {
        if !(1..=MAX_WORLD_NUMBER).contains(&n) {
            return Err(invalid(format!(
                "world {n}: a world's number is 1 to {MAX_WORLD_NUMBER}, which a 235 client's private message carries in two bytes, and 0 is this world in a friend's status"
            )));
        }
        let at = format!("world.{n}.");
        let name = required(p, &format!("{at}name"))?;
        let realm = required(p, &format!("{at}realm"))?;
        if !realms.iter().any(|r| r == realm) {
            return Err(invalid(format!("world {n}'s realm {realm} is not among the realms {}", java_list(&realms))));
        }
        let of_realm = format!("realm.{realm}.");
        let mut overrides: Vec<(String, String)> =
            vec![("server_name".to_string(), name.to_string()), ("world_number".to_string(), n.to_string())];
        for (k, v) in overrides_of(p, &format!("{of_realm}overrides"))? {
            put(&mut overrides, k, v);
        }
        let own = overrides_of(p, &format!("{at}overrides"))?;
        for key in REALM_ONLY {
            if own.iter().any(|(k, _)| k == key) {
                return Err(invalid(format!(
                    "{at}overrides sets {key}, which is the realm's, one value for all of its worlds: set it in {of_realm}overrides or the realm's conf"
                )));
            }
        }
        for (k, v) in own {
            put(&mut overrides, k, v);
        }
        let number = overrides.iter().find(|(k, _)| k == "world_number").map(|(_, v)| v.clone()).unwrap_or_default();
        if number != n.to_string() {
            return Err(invalid(format!(
                "world {n}'s overrides set world_number={number}, not its number: a private message's id is told apart across the deployment by it"
            )));
        }
        let data_root = base.join(either(p, &format!("{at}data_root"), &format!("{of_realm}data_root"))?);
        let log_dir = p.get(&format!("{at}log_dir"));
        let conf = either(p, &format!("{at}conf"), &format!("{of_realm}conf"))?.to_string();
        let take_over = parse_boolean(trim(p.get_or(&format!("{at}take_over"), "false")));
        let store_lanes = parse_int(trim(p.get_or(&format!("{at}store_lanes"), "8")))?;
        let log_dir = match log_dir {
            Some(d) if !blank(d) => base.join(trim(d)),
            _ => data_root.join("logs"),
        };
        let lazy_autosaves = parse_boolean(trim(p.get_or(&format!("{at}lazy_autosaves"), "true")));
        worlds.push(World {
            number: n,
            name: name.to_string(),
            realm: realm.to_string(),
            data_root,
            conf,
            overrides,
            take_over,
            store_lanes,
            log_dir,
            lazy_autosaves,
        });
    }
    if worlds.is_empty() {
        return Err(invalid("no world.<number>.* keys: this JVM boots no world"));
    }
    let expiry = seconds(p, "expiry_seconds", 30)?;
    let heartbeat = seconds(p, "heartbeat_seconds", 5)?;
    let retention_minutes = parse_long(trim(p.get_or("bus_retention_minutes", "60")))?;
    let game_log = retention_days("game_log_retention_days", p.get("game_log_retention_days"))?;
    let login_history = retention_days("login_history_retention_days", p.get("login_history_retention_days"))?;
    let metrics_listen = metrics(p.get_or("metrics.listen", METRICS_DEFAULT))?;
    DeploymentConfig::new(
        db,
        bus == "memory",
        expiry,
        heartbeat,
        // A negative retention keeps nothing past now, as Java's negative duration does at the prune.
        Duration::from_secs(retention_minutes.max(0) as u64 * 60),
        game_log,
        login_history,
        realms,
        worlds,
        imports,
        metrics_listen,
    )
}

fn put(m: &mut Vec<(String, String)>, k: String, v: String) {
    match m.iter_mut().find(|(key, _)| *key == k) {
        Some(e) => e.1 = v,
        None => m.push((k, v)),
    }
}

/// How many days `game_log_retention_days` and `login_history_retention_days` keep when unset.
pub const RETENTION_DAYS: i32 = 365;

/// `game_log_retention_days`: how many days before today `game_log` keeps, a whole day dropped once its every line is
/// older; unset keeps [`RETENTION_DAYS`]. Abuse reports, staff rows and hand-overs are kept whatever it says.
/// `login_history_retention_days`: likewise for the login history (`game_session_log`, `login_refusals`), a whole
/// month dropped once its every row is older.
fn retention_days(key: &str, value: Option<&str>) -> Result<Option<i32>, ConfigError> {
    let Some(value) = value.filter(|v| !blank(v)) else {
        return Ok(Some(RETENTION_DAYS));
    };
    let days = parse_int(trim(value))?;
    if days < 1 {
        return Err(invalid(format!("{key} is at least 1, not {days}; unset keeps {RETENTION_DAYS} days")));
    }
    Ok(Some(days))
}

/// `MetricsEndpoint.address`'s checks: `host:port`, a port alone, or `off`.
fn metrics(listen: &str) -> Result<String, ConfigError> {
    let v = trim(listen);
    if !v.eq_ignore_ascii_case("off") {
        let port = v.rfind(':').map_or(v, |colon| &v[colon + 1..]);
        let port = port
            .parse::<i32>()
            .map_err(|_| invalid(format!("the metrics endpoint listens at host:port, a port, or off; not {listen}")))?;
        if !(0..=0xFFFF).contains(&port) {
            return Err(invalid(format!("port out of range:{port}")));
        }
    }
    Ok(v.to_string())
}

fn overrides_of(p: &Properties, key: &str) -> Result<Vec<(String, String)>, ConfigError> {
    let mut out = Vec::new();
    for kv in list(p.get_or(key, "")) {
        let eq = kv.find('=').filter(|&e| e > 0).ok_or_else(|| invalid(format!("not key=value in {key}: {kv}")))?;
        put(&mut out, trim(&kv[..eq]).to_string(), trim(&kv[eq + 1..]).to_string());
    }
    Ok(out)
}

/// `key`, else `otherwise`; one of them is required.
fn either<'a>(p: &'a Properties, key: &str, otherwise: &str) -> Result<&'a str, ConfigError> {
    if let Some(v) = p.get(key)
        && !blank(v)
    {
        return Ok(trim(v));
    }
    match p.get(otherwise) {
        Some(w) if !blank(w) => Ok(trim(w)),
        _ => Err(invalid(format!("the deployment config needs {key} or {otherwise}"))),
    }
}

fn seconds(p: &Properties, key: &str, otherwise: i64) -> Result<i64, ConfigError> {
    parse_long(trim(p.get_or(key, &otherwise.to_string())))
}

fn required<'a>(p: &'a Properties, key: &str) -> Result<&'a str, ConfigError> {
    match p.get(key) {
        Some(v) if !blank(v) => Ok(trim(v)),
        _ => Err(invalid(format!("the deployment config needs {key}"))),
    }
}

fn list(v: &str) -> Vec<String> {
    v.split(',').map(trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// `List.toString`.
fn java_list(v: &[String]) -> String {
    format!("[{}]", v.join(", "))
}
