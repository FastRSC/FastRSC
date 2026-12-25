//! `WebSettings`: the website's settings, one properties file (`deploy/web.properties`):
//!
//! - the world map's, each under `map.` ([`MapSettings`]);
//! - the deployment as the operator's tools read it ([`Operator`]): `database.*`, the realms and each one's first
//!   world, `import.*`, and the admin module's `admin.map_player_logins`, `admin.map_session_days`,
//!   `admin.map_session_max_days`, `admin.scratch` and `admin.max_export_bytes`;
//! - the admin API's HTTP surface, off unless `admin.bind` is set: then on that loopback address and `admin.port`,
//!   behind `admin.secret_file`, for scripts and `curl`;
//! - sign-up and sign-in, each under `site.` ([`SiteSettings`]).
//!
//! Paths are relative to the file's folder.

use std::path::{Path, PathBuf};

use fastrsc_addresses::trusted::host_address;
use fastrsc_admin::accounts::MapPolicy;
use fastrsc_admin::admin_api::{self, SettingsError};
use fastrsc_admin::operator::Operator;
use fastrsc_game_data::server_conf::absolute;
use fastrsc_java::properties::Properties;

use crate::map::map_settings::MapSettings;
use crate::site_settings::SiteSettings;

pub const MAP: &str = "map.";

#[derive(Clone, Debug)]
pub struct WebSettings {
    pub file: PathBuf,
    pub map: MapSettings,
    pub map_policy: MapPolicy,
    pub scratch: PathBuf,
    /// The admin API's HTTP surface; none for none.
    pub admin_http: Option<admin_api::Settings>,
    pub site: SiteSettings,
}

/// Why the settings do not load: an `IllegalArgumentException` naming the key, for a setting missing, unreadable or
/// refused, or another throwable (a file that does not read, a deployment that does not check).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    Invalid(String),
    Thrown(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Invalid(m) | LoadError::Thrown(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<SettingsError> for LoadError {
    fn from(e: SettingsError) -> LoadError {
        match e {
            SettingsError::IllegalArgument(m) => LoadError::Invalid(m),
            SettingsError::Thrown(m) => LoadError::Thrown(m),
        }
    }
}

impl WebSettings {
    /// Reads `file`, and what the deployment reads besides the database (each realm's first world).
    pub fn load(file: &Path) -> Result<WebSettings, LoadError> {
        Self::load_with(file, &|k| std::env::var(k).ok())
    }

    /// [`load`](Self::load), the environment read through `env`.
    pub fn load_with(file: &Path, env: &dyn Fn(&str) -> Option<String>) -> Result<WebSettings, LoadError> {
        let bytes = std::fs::read(file).map_err(|e| LoadError::Thrown(crate::settings::io_message(file, &e)))?;
        let text = String::from_utf8(bytes)
            .map_err(|_| LoadError::Thrown("java.nio.charset.MalformedInputException: Input length = 1".into()))?;
        let all = Properties::load(&text).map_err(LoadError::Invalid)?;
        let file = absolute(file).map_err(|e| LoadError::Thrown(e.to_string()))?;
        let base = file.parent().expect("an absolute file has a folder").to_path_buf();
        let mut map = Properties::new();
        for key in all.string_property_names() {
            if let Some(own) = key.strip_prefix(MAP) {
                let value = all.get(&key).expect("a key named has a value").to_string();
                map.put(own.to_string(), value);
            }
        }
        let map = MapSettings::of(&map, &base).map_err(|e| LoadError::Invalid(format!("{MAP}{}", e.0)))?;
        Operator::check(&file).map_err(|e| LoadError::Thrown(e.message().to_string()))?;
        let mut admin_http = None;
        if all.get("admin.bind").is_some() {
            let http = admin_api::Settings::of(&all, &base)?;
            if !http.bind.ip().is_loopback() {
                return Err(LoadError::Invalid(format!(
                    "admin.bind is a loopback address here, not {}: the website's JVM serves the internet, and the \
                     admin API only its own box",
                    host_address(http.bind.ip())
                )));
            }
            admin_http = Some(http);
        }
        let site = SiteSettings::of(&all, &base, env).map_err(|e| LoadError::Invalid(e.0))?;
        Ok(WebSettings {
            map_policy: admin_api::Settings::map_policy(&all)?,
            scratch: admin_api::Settings::scratch(&all, &base),
            file,
            map,
            admin_http,
            site,
        })
    }
}
