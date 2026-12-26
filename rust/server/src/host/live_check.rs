//! What a live boot checks of each world before any of them boots (design §2, §5).

use super::data_root_manifest::{self, DataRootManifest, Unreadable};
use super::host_settings::HostSettings;
use super::unsupported_settings;
use crate::not_built::Mode;
use crate::settings::Settings;
use fastrsc_bot_transport::BotSettings;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_world::config::{ConfSettings, ConfigParser, ServerConfig};
use std::collections::BTreeMap;
use std::path::Path;

/// Upstream's login RSA key size (Crypto.java:105).
pub const RSA_BITS: u64 = 512;

/// Why a live boot does not go on.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// A world a live boot refuses, and why.
    Refused(String),
    /// A setting the boot itself would refuse.
    Config(String),
    /// A conf, a manifest or a key that cannot be read.
    Io(String),
}

impl Failure {
    /// The line a live boot ends with on standard error.
    pub fn line(&self) -> String {
        match self {
            Failure::Refused(m) | Failure::Config(m) => m.clone(),
            Failure::Io(e) => format!("could not read the confs: {e}"),
        }
    }
}

/// What a world boots from: `connections.conf`, then `conf` (relative to the data root, or absolute), then
/// `overrides`.
pub fn confs(data_root: &Path, conf: &str, overrides: &BTreeMap<String, String>) -> std::io::Result<ConfSettings> {
    let conf_path = if Path::new(conf).is_absolute() { Path::new(conf).to_path_buf() } else { data_root.join(conf) };
    Ok(ConfSettings::empty().read(&data_root.join("connections.conf"))?.read(&conf_path)?.r#override(overrides))
}

/// What a world that passed boots with.
pub struct Checked {
    pub config: ServerConfig,
    pub settings: Settings,
    pub host: HostSettings,
    pub bot_transport: BotSettings,
}

/// The settings world `world` will boot with, read as its boot reads them, its sleep words' among them
/// (LiveCheck.java:50): a world that serves players runs without
/// the test capability, contains a "not built" refusal instead of stopping its tick on it, asks for no setting this
/// server does not support ([`unsupported_settings`]), and serves a login RSA pair of its own, of at least
/// upstream's 512 bits, that no list of public pairs holds. Lockstep, `boot_seed`, `clock_origin` and the digest
/// already need the test capability ([`Settings::read`]), so a world that passes has none of them. Hosts that drive
/// worlds (tests, replays, the harness) boot the world themselves and never come here.
///
/// `world` is how the refusal names the world; `hosted_store` that its host makes its store, so that its confs name
/// none (Settings.java:217-219).
pub fn check(
    world: &str,
    data_root: &Path,
    conf: &str,
    overrides: &BTreeMap<String, String>,
    hosted_store: bool,
) -> Result<Checked, Failure> {
    let raw = confs(data_root, conf, overrides).map_err(|e| Failure::Io(e.to_string()))?;
    let config = ConfigParser::parse(&raw, data_root, conf).map_err(|e| Failure::Config(e.to_string()))?;
    let settings = Settings::read(&raw, config.game.game_tick).map_err(|e| Failure::Config(e.to_string()))?;
    let named = |k: &str| raw.get(k).is_some_and(|v| !fastrsc_java::string::trim(v).is_empty());
    let scratch = raw.get("store_scratch").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    if hosted_store && (named("store_host") || named("store_database") || scratch) {
        return Err(Failure::Config(
            "a world on its deployment's store names no store_host, store_database or store_scratch".to_string(),
        ));
    }
    let host = HostSettings::read(&raw).map_err(|e| Failure::Config(e.to_string()))?;
    let bot_transport = BotSettings::read(&raw).map_err(|e| Failure::Config(e.to_string()))?;
    BotSettings::check_overrides(overrides, &bot_transport).map_err(|e| Failure::Config(e.to_string()))?;
    settings.sleepwords.check(data_root, settings.test_capability).map_err(|e| Failure::Config(e.message))?;
    if settings.test_capability {
        return Err(Failure::Refused(format!(
            "{world}: a live world boots without test_capability; lockstep, the seed and clock injection, the digest \
             and the test commands exist only for a host that drives its worlds"
        )));
    }
    if settings.not_built == Mode::Stop {
        return Err(Failure::Refused(format!(
            "{world}: a live world boots with not_built=contain (or unset): not_built=stop would stop its tick at \
             the first action fastrsc has not built"
        )));
    }
    let unsupported = unsupported_settings::refusals(&config, data_root);
    if !unsupported.is_empty() {
        return Err(Failure::Refused(format!("{world}: {}", unsupported.join("; "))));
    }
    // A published or short login pair is refused, a deliberate deviation (design §2, D-public-rsa-key).
    let keys = RsaKeys::load(data_root).map_err(Failure::Io)?;
    if let Some(known) = RsaKeys::known_public(&keys.modulus) {
        return Err(Failure::Refused(format!(
            "{world}: the data root's login RSA pair is {known}; make a fresh one with \
             fastrsc.server.login.RsaKeyTool generate (docs/deploy.md)"
        )));
    }
    let bits = keys.modulus.bits();
    if bits < RSA_BITS {
        return Err(Failure::Refused(format!(
            "{world}: the data root's login RSA key has {bits} bits, fewer than upstream's {RSA_BITS} \
             (Crypto.java:105)"
        )));
    }
    Ok(Checked { config, settings, host, bot_transport })
}

/// A port's opening settings, by setting, each value as shown.
type Opening = [(&'static str, String); 5];

/// What a world's bot transport endpoint opens its WebSocket port with, which the port's first opener's settings decide
/// for every path on it (`fastrsc_bot_transport::BotTransport::listen_web_socket`): by setting, its value as shown.
fn port_opening(c: &Checked) -> Opening {
    let db = &c.config.database;
    [
        ("bind_address", format!("{:?}", c.host.bind_address)),
        (
            "ssl_server_cert_path and ssl_server_key_path",
            format!(
                "{} {}",
                fastrsc_java::string::trim(&db.ssl_server_cert_path),
                fastrsc_java::string::trim(&db.ssl_server_key_path)
            ),
        ),
        ("trusted_proxies", format!("{:?}", c.host.client_addresses.trusted)),
        ("client_address_headers", format!("{:?}", c.host.client_addresses.headers)),
        ("ws_origins", format!("{:?}", c.host.ws_origins)),
    ]
}

/// Refuses worlds of one process whose bot transport endpoints share a WebSocket port (`fastrsc_websocket_port`)
/// but not what the port is opened with: its address, its certificate, the proxies it trusts and the headers that
/// name a client behind them, and the origins a browser's upgrade is taken from. The port's first opener's would
/// serve the others' paths too. `worlds` are each world's name for the refusal and its checked settings.
pub fn shared_ports(worlds: &[(String, Checked)]) -> Result<(), Failure> {
    let mut first: Vec<(i32, &str, Opening)> = Vec::new();
    for (name, c) in worlds {
        let port = c.bot_transport.endpoint_port;
        if !c.bot_transport.enabled || port == 0 || c.bot_transport.endpoint_name.is_none() {
            continue;
        }
        let opening = port_opening(c);
        let Some((_, other, theirs)) = first.iter().find(|(p, _, _)| *p == port) else {
            first.push((port, name.as_str(), opening));
            continue;
        };
        if let Some(((key, mine), (_, was))) = opening.iter().zip(theirs.iter()).find(|((_, a), (_, b))| a != b) {
            return Err(Failure::Refused(format!(
                "{name} and {other} share the WebSocket port {port} (fastrsc_websocket_port) but not its {key}:                  {mine} and {was}; worlds on one port take the same bind_address, certificate, trusted_proxies,                  client_address_headers and ws_origins"
            )));
        }
    }
    Ok(())
}

/// How many of a data root's differences a refusal names.
pub const NAMED: usize = 20;

/// Refuses a data root without the manifest its assembly writes, with one from another reference than the
/// corpora's, or that differs from it: a file it lists missing or changed, or a file under `conf/` it does not list,
/// each named. The files at the top of the data root that it does not list are the deployment's and change in
/// place: the IP ban and mute files an operator edits, the word files staff's commands rewrite, a world on its own's
/// logs, a conf kept there.
pub fn data_root(root: &Path) -> Result<(), Failure> {
    // A data root other than the one assembled is refused, a deliberate deviation (design §2, D-data-root-manifest):
    // upstream boots on whatever its working directory holds (ServerConfiguration.java:86, PluginJarLoader.java:32).
    let shown = root.display();
    let manifest = match DataRootManifest::read(root) {
        Ok(m) => m,
        Err(Unreadable::Malformed(e)) => {
            return Err(Failure::Refused(format!("{shown}: {} {e}", data_root_manifest::FILE)));
        }
        Err(Unreadable::Io(e)) => return Err(Failure::Io(e.to_string())),
    };
    let again = "; assemble it again with fastrsc.server.DataRootTool (docs/deploy.md)";
    let Some(m) = manifest else {
        return Err(Failure::Refused(format!(
            "{shown}: no {}; assemble the data root with fastrsc.server.DataRootTool (docs/deploy.md)",
            data_root_manifest::FILE
        )));
    };
    if m.source != data_root_manifest::SOURCE || m.jar != data_root_manifest::JAR {
        return Err(Failure::Refused(format!(
            "{shown}: the data root is the reference's at {} (jar {}), not at {} (jar {}), which the corpora were \
             recorded on{again}",
            m.source,
            m.jar,
            data_root_manifest::SOURCE,
            data_root_manifest::JAR
        )));
    }
    let differences = m.differences(root).map_err(|e| Failure::Io(e.to_string()))?;
    if !differences.is_empty() {
        let named = differences[..NAMED.min(differences.len())].join(", ");
        let more = differences.len().saturating_sub(NAMED);
        let and_more = if more > 0 { format!(", and {more} more") } else { String::new() };
        return Err(Failure::Refused(format!(
            "{shown}: the data root differs from its manifest: {named}{and_more}{again}"
        )));
    }
    Ok(())
}
