//! Writes what points each client family OpenRSC supports at a deployment's worlds into a new directory, from the
//! deployment's properties files and each world's conf and data root as it boots them (`ClientPointerTool`). An RSC
//! server sends no world list: each client carries its own.
//!
//! ```text
//! fastrsc-client-pointers <host> <out dir> <deployment.properties>...
//! ```
//!
//! - `rscplus/worlds/NN_<name>.ini`: rscplus's world files, for Jagex's 235 client: host, port and the login key;
//! - `custom/<world>/ip.txt`, `port.txt`: the custom client's, which takes the key from the server;
//! - `web.txt`: the web client's `wss://` URL, or for a world serving its upgrade on a `ws_server_path` of its own,
//!   behind a proxy that routes it by path, that path alone: on the website's own origin, wherever the client's page
//!   is served;
//! - `old-clients.txt`: the start parameters of the clients before 235: WinRune, rsc-c, the 177 and 38 web builds;
//! - `launcher.txt`: what a fork of OpenRSC's launcher changes, with this deployment's values.
//!
//! The authentic clients are pointed only at worlds that take them. Neither the database's password nor a world's
//! private key is read.

use fastrsc_backbone::deployment_config::{self, ConfigError, DeploymentConfig, World};
use fastrsc_bot_transport::BotSettings;
use fastrsc_java::properties::Properties;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::host::host_settings;
use fastrsc_world::config::{ConfSettings, ConfigException, ConfigParser, ServerConfig};
use num_bigint::BigUint;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// How the tool stops short, as Java's `main` meets it.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// An `IllegalArgumentException` or `FileAlreadyExistsException` from `targets` or `write`: `main` prints its
    /// message.
    Refused(String),
    /// Any other exception, which leaves `main` uncaught: its `toString`.
    Uncaught(String),
}

/// A world as its clients reach it: its conf as it boots, its data root's public key, the path its WebSocket upgrade
/// is served on (`ws_server_path`), and whether it opens its own WebSocket port at all (`upstream_websocket`).
pub struct Target {
    pub world: World,
    pub config: ServerConfig,
    pub exponent: BigUint,
    pub modulus: BigUint,
    pub ws_path: String,
    pub upstream_web_socket: bool,
}

impl Target {
    fn number(&self) -> i32 {
        self.world.number
    }

    fn port(&self) -> i32 {
        self.config.game.server_port
    }

    fn ws_port(&self) -> i32 {
        self.config.game.ws_server_port
    }

    fn members(&self) -> bool {
        self.config.game.member_world
    }

    /// Whether an authentic client logs in: with `custom_sprites` on, one of a version other than `client_version`, a
    /// custom one's, is refused (LoginRequest.java:218-224).
    fn authentic(&self) -> bool {
        !self.config.custom.want_custom_sprites
    }

    /// The custom client's version the world insists on, or 0 for any (LoginRequest.java:218-224).
    fn custom_version(&self) -> i32 {
        if self.config.game.enforce_custom_client_version { self.config.game.client_version } else { 0 }
    }

    /// Whether the world's own WebSocket listener starts: it needs `upstream_websocket` and both TLS files
    /// (`GameServer.listenWebSocket`).
    fn web_socket(&self) -> bool {
        self.upstream_web_socket
            && self.config.game.want_feature_websockets
            && !is_blank(&self.config.database.ssl_server_cert_path)
            && !is_blank(&self.config.database.ssl_server_key_path)
    }
}

/// `String.isBlank`.
fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// The process's run: the report's lines on standard output, a refusal's message or an uncaught exception's line on
/// standard error.
pub fn main(args: &[String]) -> ExitCode {
    if args.len() < 3 {
        eprintln!("usage: ClientPointerTool <host> <out dir> <deployment.properties>...");
        return ExitCode::from(2);
    }
    match run(args) {
        Ok(report) => {
            for line in report {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(Failure::Refused(m)) => {
            eprintln!("{m}");
            ExitCode::from(1)
        }
        Err(Failure::Uncaught(e)) => {
            // The JVM's line for an exception out of main, without its stack trace.
            eprintln!("Exception in thread \"main\" {e}");
            ExitCode::from(1)
        }
    }
}

fn run(args: &[String]) -> Result<Vec<String>, Failure> {
    let mut worlds = Vec::new();
    for arg in &args[2..] {
        worlds.extend(read(&path_of(arg))?.worlds);
    }
    write(&args[0], &targets(worlds)?, &path_of(&args[1]))
}

/// `Path.of`'s string: runs of `/` as one, and no trailing `/` but the root's.
fn path_of(s: &str) -> PathBuf {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    PathBuf::from(out)
}

/// The file's worlds, without reading its database password file.
pub fn read(file: &Path) -> Result<DeploymentConfig, Failure> {
    let bytes = std::fs::read(file).map_err(|e| Failure::Uncaught(io(file, &e)))?;
    let text = String::from_utf8(bytes).map_err(|_| Failure::Uncaught(MALFORMED.to_string()))?;
    let loaded =
        Properties::load(&text).map_err(|m| Failure::Uncaught(format!("java.lang.IllegalArgumentException: {m}")))?;
    let mut p = Properties::new();
    for key in loaded.string_property_names() {
        if key != "database.password_file" {
            let value = loaded.get(&key).unwrap_or_default().to_string();
            p.put(key, value);
        }
    }
    let absolute = std::path::absolute(file).map_err(|e| Failure::Uncaught(io(file, &e)))?;
    deployment_config::of(&p, absolute.parent().unwrap_or(Path::new("/"))).map_err(|e| match e {
        ConfigError::Invalid(m) => Failure::Uncaught(format!("java.lang.IllegalArgumentException: {m}")),
        ConfigError::Io(e) => Failure::Uncaught(e),
    })
}

const MALFORMED: &str = "java.nio.charset.MalformedInputException: Input length = 1";

/// The `IOException`'s `toString`, as `Files` throws it for `file`.
fn io(file: &Path, e: &std::io::Error) -> String {
    let shown = file.display();
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("java.nio.file.NoSuchFileException: {shown}"),
        std::io::ErrorKind::PermissionDenied => format!("java.nio.file.AccessDeniedException: {shown}"),
        std::io::ErrorKind::IsADirectory => "java.io.IOException: Is a directory".to_string(),
        std::io::ErrorKind::NotADirectory => format!("java.nio.file.NotDirectoryException: {shown}"),
        std::io::ErrorKind::AlreadyExists => format!("java.nio.file.FileAlreadyExistsException: {shown}"),
        std::io::ErrorKind::InvalidData => MALFORMED.to_string(),
        _ => {
            let text = e.to_string();
            let reason = text.split(" (os error").next().unwrap_or_default();
            format!("java.nio.file.FileSystemException: {shown}: {reason}")
        }
    }
}

fn config_exception(e: ConfigException) -> Failure {
    Failure::Uncaught(format!("fastrsc.world.config.ConfigException: {e}"))
}

/// What a world boots from: `connections.conf`, then `conf` (relative to the data root, or absolute), then
/// `overrides` (GameServer.java:778-781), each file's failure naming it as `Files.readAllLines` does.
fn confs(data_root: &Path, conf: &str, overrides: &BTreeMap<String, String>) -> Result<ConfSettings, Failure> {
    let conf_path = if Path::new(conf).is_absolute() { PathBuf::from(conf) } else { data_root.join(conf) };
    let connections = data_root.join("connections.conf");
    let raw = ConfSettings::empty().read(&connections).map_err(|e| Failure::Uncaught(io(&connections, &e)))?;
    let raw = raw.read(&conf_path).map_err(|e| Failure::Uncaught(io(&conf_path, &e)))?;
    Ok(raw.r#override(overrides))
}

/// Each world's conf and public key, by number; a world in two files, or on a pair a live world refuses, is refused.
pub fn targets(worlds: Vec<World>) -> Result<Vec<Target>, Failure> {
    let mut by_number: BTreeMap<i32, Target> = BTreeMap::new();
    for w in worlds {
        if by_number.contains_key(&w.number) {
            return Err(Failure::Refused(format!("world {} is in two of the files", w.number)));
        }
        let raw = confs(&w.data_root, &w.conf, &w.overrides_map())?;
        let config = ConfigParser::parse(&raw, &w.data_root, &w.conf).map_err(config_exception)?;
        let (exponent, modulus) =
            RsaKeys::load_public(&w.data_root).map_err(|m| Failure::Uncaught(format!("java.io.IOException: {m}")))?;
        if let Some(known) = RsaKeys::known_public(&modulus) {
            return Err(Failure::Refused(format!(
                "world {}'s data root holds {known}, which a live world refuses: make its pair with RsaKeyTool generate",
                w.number
            )));
        }
        let ws_path = host_settings::ws_server_path(&raw).map_err(config_exception)?;
        let upstream_web_socket = BotSettings::read(&raw).map_err(config_exception)?.upstream_web_socket;
        by_number.insert(w.number, Target { world: w, config, exponent, modulus, ws_path, upstream_web_socket });
    }
    Ok(by_number.into_values().collect())
}

/// `[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?`, whole.
fn is_host(host: &str) -> bool {
    let b = host.as_bytes();
    match (b.first(), b.last()) {
        (Some(first), Some(last)) => {
            first.is_ascii_alphanumeric()
                && last.is_ascii_alphanumeric()
                && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'.' || *c == b'-')
        }
        _ => false,
    }
}

/// Writes the pointers for `host` into `out`, new or empty; returns a line a world saying what it got.
pub fn write(host: &str, targets: &[Target], out: &Path) -> Result<Vec<String>, Failure> {
    if !is_host(host) {
        return Err(Failure::Refused(format!("the host is a name or an IPv4 address: {host}")));
    }
    if out.exists() {
        let mut entries = std::fs::read_dir(out).map_err(|e| Failure::Uncaught(io(out, &e)))?;
        if entries.next().is_some() {
            return Err(Failure::Refused(format!(
                "{} has files already; the pointers go into a new or empty directory",
                out.display()
            )));
        }
    }
    let worlds_dir = out.join("rscplus/worlds");
    create_directories(&worlds_dir)?;
    let mut report = Vec::new();
    let mut rscplus = 0;
    for t in targets {
        let mut got = Vec::new();
        if t.authentic() {
            rscplus += 1;
            let name = format!("{}{}_{}.ini", if rscplus < 10 { "0" } else { "" }, rscplus, t.world.name);
            ascii(&worlds_dir.join(name), &rscplus_world(host, t))?;
            got.push("rscplus");
        }
        let custom = out.join("custom").join(t.number().to_string());
        create_directories(&custom)?;
        ascii(&custom.join("ip.txt"), host)?;
        ascii(&custom.join("port.txt"), &t.port().to_string())?;
        got.push("custom");
        if t.web_socket() {
            got.push("web");
        }
        if t.authentic() {
            got.push("old clients");
        }
        report.push(format!(
            "world {}: {}{}",
            t.number(),
            got.join(", "),
            if t.web_socket() {
                ""
            } else {
                "; no web client: no WebSocket listener (want_feature_websockets, upstream_websocket and both TLS files)"
            }
        ));
    }
    ascii(&out.join("web.txt"), &web(host, targets))?;
    ascii(&out.join("old-clients.txt"), &old_clients(host, targets))?;
    ascii(&out.join("launcher.txt"), &launcher(host, targets))?;
    Ok(report)
}

/// rscplus's keys (rscplus `World.java:38-49`), as its own world files hold them; `servertype`'s bit 1 is members
/// (`JConfig.java:226`).
fn rscplus_world(host: &str, t: &Target) -> String {
    format!(
        "name={}\nurl={host}\nport={}\nservertype={}\nrsa_pub_key={}\nrsa_exponent={}\nhiscores_url=\n\
         registration_api_url=\nworld_population_url=\nserver_extension=\nworld_id=\ndownload_flag=\n",
        t.world.name,
        t.port(),
        if t.members() { 1 } else { 0 },
        t.modulus,
        t.exponent
    )
}

fn web(host: &str, targets: &[Target]) -> String {
    let mut b = String::from(
        "# The web client (the custom client compiled to JavaScript): a world's server, as ?server=<url> on the\n\
         # client's page or window.OPENRSC.server. A world has one where its WebSocket listener starts:\n\
         # want_feature_websockets and upstream_websocket on and both TLS files set (ssl_server_cert_path,\n\
         # ssl_server_key_path). A world\n\
         # with a ws_server_path of its own is that path, on the origin of the page the client is served from.\n",
    );
    for t in targets {
        if t.web_socket() {
            b.push_str(&format!("{} {}\n", t.number(), wss(host, t)));
        } else {
            b.push_str(&format!("# {}: no WebSocket listener\n", t.number()));
        }
    }
    b
}

fn wss(host: &str, t: &Target) -> String {
    if t.ws_path == "/" { format!("wss://{host}:{}/", t.ws_port()) } else { t.ws_path.clone() }
}

fn old_clients(host: &str, targets: &[Target]) -> String {
    let mut b = String::from(
        "# The clients before 235 that OpenRSC supports, each world's start parameters; only the worlds that take an\n\
         # authentic client. The 38 client sends its password in plain text and takes no key.\n\
         #   WinRune, as OpenRSC's launcher starts it (ClientLauncher.java:243-247): its arguments.\n\
         #   rsc-c: a 177 build's arguments, and the options.ini lines both builds read (key in hexadecimal).\n\
         #   The 177 and 38 web builds (mudclient177-deob-teavm, mudclient38-deob-teavm): the page's #fragment. They\n\
         #   connect over WebSocket, wss:// from an https page; only where the world has a WebSocket listener.\n",
    );
    for t in targets {
        if !t.authentic() {
            continue;
        }
        let members = if t.members() { "members" } else { "free" };
        let exponent = hex(&t.exponent);
        let modulus = hex(&t.modulus);
        let port = t.port();
        b.push_str(&format!("\nworld {}\n", t.number()));
        b.push_str(&format!(
            "WinRune       members={} address={host} port={port} version=2003 rsaExponent={} rsaModulus={}\n",
            t.members(),
            t.exponent,
            t.modulus
        ));
        b.push_str(&format!("rsc-c         {members} {host} {port} {exponent} {modulus}\n"));
        b.push_str(&format!(
            "options.ini   server = {host} | port = {port} | rsa_exponent = {exponent} | rsa_modulus = {modulus}\n"
        ));
        if t.web_socket() {
            let ws_port = t.ws_port();
            b.push_str(&format!("177 web       #{members},{host},{ws_port},{},{}\n", t.exponent, t.modulus));
            b.push_str(&format!("38 web        #{members},{host},{ws_port}\n"));
        }
    }
    b
}

/// rsc-c's form of a key number: hexadecimal, zero-padded to a multiple of eight digits (rsc-c README.md, usage).
fn hex(n: &BigUint) -> String {
    let h = n.to_str_radix(16);
    "0".repeat((8 - h.len() % 8) % 8) + &h
}

fn launcher(host: &str, targets: &[Target]) -> String {
    let mut b = String::from(
        "# What a fork of OpenRSC's launcher (PC_Launcher) changes to point at this deployment. Its servers are\n\
         # compiled in, one button a server and no world list; a fork gives each realm a world chooser, or a button\n\
         # a world.\n\
         #\n\
         # ConfigCreator.java:33-70   createPreservationConfig, createUraniumConfig, create2001scapeConfig write\n\
         #                            rscplus world files for game.openrsc.com with OpenRSC's own key: instead, one\n\
         #                            a world, as rscplus/worlds/ here.\n\
         # ClientUpdater.java:35-43   the files those are written to, 01_RSC Preservation.ini and 02_RSC Uranium.ini:\n\
         #                            rscplus/worlds/'s names.\n\
         # ClientLauncher.java:18-176 each server's launch: the custom client's host and port (setOpenRSCClientEndpoint,\n\
         #                            :44, :62, :87, :129, :171), as custom/<world>/; WinRune's port (:51, :94, :154)\n\
         #                            and key (:244), as old-clients.txt; the web client's page (:55, :103, :163),\n\
         #                            opened with web.txt's ?server=.\n\
         # WorldPopulations.java:51   the players online, read from rsc.vet: fastrsc serves no such page.\n\
         # MainWindow.java            the server cards (Preservation, Uranium, Cabbage, Coleslaw, 2001scape, OpenPK).\n\
         #\n\
         # world  TCP    WebSocket  authentic clients  custom client\n",
    );
    for t in targets {
        let ws = if t.web_socket() { t.ws_port().to_string() } else { "-".to_string() };
        let custom =
            if t.custom_version() == 0 { "any version".to_string() } else { format!("version {}", t.custom_version()) };
        let authentic = if t.authentic() { "yes" } else { "no" };
        b.push_str(&format!("{:<6} {:<6} {ws:<10} {authentic:<18} {custom}\n", t.number(), t.port()));
    }
    b.push_str(&format!("\nhost {host}\n"));
    b
}

/// `Files.createDirectories`.
fn create_directories(dir: &Path) -> Result<(), Failure> {
    std::fs::create_dir_all(dir).map_err(|e| Failure::Uncaught(io(dir, &e)))
}

/// `Files.writeString` in US-ASCII: text that is not ASCII is refused before the file is opened.
fn ascii(file: &Path, text: &str) -> Result<(), Failure> {
    if let Some(c) = text.chars().find(|c| !c.is_ascii()) {
        return Err(Failure::Uncaught(format!(
            "java.nio.charset.UnmappableCharacterException: Input length = {}",
            c.len_utf16()
        )));
    }
    std::fs::write(file, text).map_err(|e| Failure::Uncaught(io(file, &e)))
}
