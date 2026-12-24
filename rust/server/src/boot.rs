//! A world's boot from a data root on disk: its settings, its image and its plugin census, as `GameServer.boot`
//! and `Embedded.start` read them.

use crate::plugin_census::{self, Instance};
use crate::settings::Settings;
use fastrsc_world::WorldImage;
use fastrsc_world::config::{ConfSettings, ConfigParser, ServerConfig};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// What a world boots from.
pub struct Loaded {
    pub config: Arc<ServerConfig>,
    pub settings: Settings,
    pub image: Arc<WorldImage>,
    pub census: Vec<Instance>,
    /// The data root's login pair.
    pub keys: fastrsc_prelogin::rsa::RsaKeys,
}

/// The overrides `Embedded.start` lays over a conf, in its order: its own before the caller's, then the keys an
/// embedded world always has. `sequence` numbers the embedded servers of a process from 1.
pub fn embedded_overrides(sequence: u32, overrides: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut o = BTreeMap::new();
    o.insert("server_port".to_string(), "0".to_string());
    o.insert("io_threads".to_string(), "1".to_string());
    o.insert("server_name".to_string(), format!("embedded{sequence}"));
    o.extend(overrides.iter().map(|(k, v)| (k.clone(), v.clone())));
    o.insert("db_type".to_string(), "sqlite".to_string());
    o.insert("want_feature_websockets".to_string(), "false".to_string());
    o.insert("test_capability".to_string(), "true".to_string());
    o
}

/// The conf `conf` (absolute, or under the data root) over the data root's `connections.conf`, with `overrides` over
/// both; then the image and the census of the data root.
pub fn load(data_root: &Path, conf: &str, overrides: &BTreeMap<String, String>) -> Result<Loaded, String> {
    let conf_path = if Path::new(conf).is_absolute() { Path::new(conf).to_path_buf() } else { data_root.join(conf) };
    let raw = ConfSettings::empty()
        .read(&data_root.join("connections.conf"))
        .map_err(|e| format!("connections.conf: {e}"))?
        .read(&conf_path)
        .map_err(|e| format!("{}: {e}", conf_path.display()))?
        .r#override(overrides);
    let name = format!("{conf} + {} override(s)", overrides.len());
    let config = ConfigParser::parse(&raw, data_root, &name).map_err(|e| e.to_string())?;
    let settings = Settings::read(&raw, config.game.game_tick).map_err(|e| e.to_string())?;
    let image = WorldImage::build(data_root, &config).map_err(|e| e.to_string())?;
    let jar = data_root.join("plugins.jar");
    let census = if jar.is_file() {
        plugin_census::instances(Some(std::fs::read(&jar).map_err(|e| format!("plugins.jar: {e}"))?))?
    } else {
        let listed = data_root.join(plugin_census::FILE);
        if listed.is_file() {
            plugin_census::parse(
                &std::fs::read_to_string(&listed).map_err(|e| format!("{}: {e}", plugin_census::FILE))?,
            )?
        } else {
            Vec::new()
        }
    };
    let keys = fastrsc_prelogin::rsa::RsaKeys::load(data_root)?;
    Ok(Loaded { config: Arc::new(config), settings, image: Arc::new(image), census, keys })
}
