//! `fastrsc.backbone.importer.ImportCli`: the importer from a shell, until the hosting UI exists (design §9):
//!
//! ```text
//! ImportCli [--old-names] <deployment.properties> sqlite <upstream.db> <source server>
//! ImportCli [--old-names] <deployment.properties> mysql <jdbc url> <user> <password file> <table prefix> <source server>
//! ImportCli [--old-names] <deployment.properties> website <export.zip>
//! ```
//!
//! The deployment config names the database, the realm map (`import.<source> = <realm>`), the answers to the
//! policy's open hooks (`import_group.<n>`, `import_market`, `import_account_recovery`,
//! [`import_policy::configured`]) and, for each realm a source maps to, a world whose data root and conf give the
//! realm's skills, wield positions, name rules, bank size and `account_recovery`. Each account's name is asked on the
//! console, the old one by default; `--old-names` takes every old name without asking. The report goes to standard
//! output.

use crate::import_policy;
use crate::importer::{Importer, Realm, Source};
use crate::name_chooser::{self, NameChooser};
use crate::upstream_schema::UpstreamSchema;
use crate::website_export;
use fastrsc_backbone::Deployment;
use fastrsc_backbone::bus::Bus;
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment_config::{DeploymentConfig, World};
use fastrsc_java::properties::Properties;
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_world::config::{ConfSettings, ConfigParser, ServerConfig};
use fastrsc_world::defs::DefinitionLoader;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Runs the command; the process's exit status.
pub fn main(args: Vec<String>) -> i32 {
    match run(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut a = args;
    let old_names = match a.iter().position(|x| x == "--old-names") {
        Some(at) => {
            a.remove(at);
            true
        }
        None => false,
    };
    if a.len() < 3 {
        usage();
        return Ok(());
    }
    let file = Path::new(&a[0]);
    let config = DeploymentConfig::read(file).map_err(|e| e.to_string())?;
    let stdin = std::io::stdin();
    let mut prompt;
    let mut old = name_chooser::old_name;
    let names: &mut dyn NameChooser = if old_names {
        &mut old
    } else {
        prompt = name_chooser::prompt(stdin.lock(), std::io::stdout());
        &mut prompt
    };
    let policy = import_policy::configured(&config.imports, &properties(file)?)?;
    // Each account made goes on the deployment's bus with its rows, for the worlds running. A memory bus lives in its
    // worlds' process, not this one: none of them is reached, and each learns of it at its next boot. The import may
    // come before any world has booted: the config's realms are declared first, as a world's boot declares them
    // (Worlds.boot).
    let db = Database::open(config.database.clone()).map_err(|e| e.to_string())?;
    let bus: Arc<dyn Bus> = if config.memory_bus {
        Arc::new(MemoryBus::new(Mode::Stepped))
    } else {
        Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_secs(1)))
    };
    let d = Deployment::new(db, bus, config.expiry, config.bus_retention);
    let ran = (|| {
        for realm in &config.realms {
            d.define_realm(realm).map_err(|e| e.to_string())?;
        }
        let importer = Importer::new(&d, policy, realms(&config)?);
        let report = match a[1].as_str() {
            "sqlite" => {
                need(&a, 4)?;
                let mut src = UpstreamSchema::sqlite(Path::new(&a[2])).map_err(|e| e.to_string())?;
                let report = importer.import_all(&mut src, &Source::database(&a[3], now_ms()), names);
                let closed = src.close();
                let report = report.map_err(|e| e.to_string())?;
                closed.map_err(|e| e.to_string())?;
                report
            }
            "mysql" => {
                need(&a, 7)?;
                // The file's first line; an empty file is an empty password.
                let text = std::fs::read_to_string(&a[4]).map_err(|e| e.to_string())?;
                let password = fastrsc_java::string::lines(&text).first().map_or("", |l| fastrsc_java::string::trim(l));
                let mut src = UpstreamSchema::mysql(&a[2], &a[3], password, &a[5]).map_err(|e| e.to_string())?;
                let report = importer.import_all(&mut src, &Source::database(&a[6], now_ms()), names);
                let closed = src.close();
                let report = report.map_err(|e| e.to_string())?;
                closed.map_err(|e| e.to_string())?;
                report
            }
            "website" => {
                need(&a, 3)?;
                let keys = website_export::website_keys().map_err(|e| e.to_string())?;
                let trusted = website_export::trusting(keys);
                let contents = website_export::read(Path::new(&a[2]), &trusted).map_err(|e| e.to_string())?;
                website_export::import_into(&importer, &contents, &std::env::temp_dir(), names)
                    .map_err(|e| e.to_string())?
            }
            other => return Err(format!("a source is sqlite, mysql or website, not {other}")),
        };
        let mut out = std::io::stdout();
        write!(out, "{report}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())
    })();
    d.close();
    ran
}

fn need(a: &[String], n: usize) -> Result<(), String> {
    if a.len() != n {
        usage();
        return Err(format!("expected {n} arguments"));
    }
    Ok(())
}

fn usage() {
    eprintln!("ImportCli [--old-names] <deployment.properties> sqlite <upstream.db> <source server>");
    eprintln!(
        "ImportCli [--old-names] <deployment.properties> mysql <jdbc url> <user> <password file> <table prefix> <source server>"
    );
    eprintln!("ImportCli [--old-names] <deployment.properties> website <export.zip>");
}

/// The config file's keys as they stand, for the ones [`DeploymentConfig`] does not read.
pub fn properties(file: &Path) -> Result<Properties, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    Properties::load(&text).map_err(|e| e.to_string())
}

/// Each realm the map names, shaped by the first world of it in the config.
pub fn realms(config: &DeploymentConfig) -> Result<HashMap<String, Realm>, String> {
    let mut out = HashMap::new();
    for realm in config.imports.values().collect::<BTreeSet<_>>() {
        let w = config
            .worlds
            .iter()
            .find(|x| x.realm == *realm)
            .ok_or_else(|| format!("realm {realm} has no world in this config to read its shape from"))?;
        out.insert(realm.clone(), self::realm(w)?);
    }
    Ok(out)
}

/// `Settings.accountRecovery` (Settings.java:285-287): `account_recovery` as `strictBool` reads it, true unless set.
fn account_recovery(raw: &ConfSettings) -> Result<bool, String> {
    let Some(v) = raw.get("account_recovery").map(fastrsc_java::string::trim).filter(|v| !v.is_empty()) else {
        return Ok(true);
    };
    match v.to_ascii_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        lower => Err(format!("account_recovery is true or false, not {lower}")),
    }
}

/// A realm as one of its worlds boots it: the skill table, every wearable item's slot, the name rules, the bank, the
/// presets, the auction house, `account_recovery`.
pub fn realm(w: &World) -> Result<Realm, String> {
    let raw = raw(w)?;
    let sc = ConfigParser::parse(&raw, &w.data_root, &w.conf).map_err(|e| e.message)?;
    let skills = SkillTable::of(&sc);
    let defs =
        Arc::new(DefinitionLoader::load(&w.data_root.join("conf/server"), &sc).map_err(|e| e.to_string())?.definitions);
    let columns: Vec<String> = skills.short_names.iter().map(|s| fastrsc_java::string::to_lower_case(s)).collect();
    let worn = defs.clone();
    let defined = defs.clone();
    let stacks = defs;
    Ok(Realm {
        skills: columns,
        start_level: skills.min_levels.clone(),
        start_xp: skills.new_xp(),
        // ItemDefinition.getWieldPosition for a wieldable item (PlayerService.java:263-267).
        wield_position: Arc::new(move |id| match worn.item(id) {
            Some(d) if d.is_wearable => d.worn_item_index,
            _ => -1,
        }),
        name_can_contain_mod: sc.client.char_name_can_contain_mod,
        name_can_equal_global: sc.client.char_name_can_equal_global,
        max_bank_size: max_bank_size(&sc),
        bank_presets: sc.custom.want_bank_presets,
        item_defined: Arc::new(move |id| defined.item(id).is_some()),
        stackable: Arc::new(move |id| stacks.item(id).is_some_and(|d| d.is_stackable)),
        auction_house: sc.custom.spawn_auction_npcs,
        account_recovery: account_recovery(&raw)?,
    })
}

/// `World.maxBankSize` (World.java:147, ItemId.java:1661).
pub fn max_bank_size(sc: &ServerConfig) -> i32 {
    if sc.game.member_world { if sc.bank.want_custom_banks { 1592 } else { 192 } } else { 48 }
}

/// The world's conf as it boots: connections.conf, its conf, its overrides.
pub fn conf(w: &World) -> Result<ServerConfig, String> {
    ConfigParser::parse(&raw(w)?, &w.data_root, &w.conf).map_err(|e| e.message)
}

/// The world's conf as its keys read, before parsing: `connections.conf`, its conf, its overrides.
pub fn raw(w: &World) -> Result<ConfSettings, String> {
    let conf: PathBuf =
        if Path::new(&w.conf).is_absolute() { PathBuf::from(&w.conf) } else { w.data_root.join(&w.conf) };
    let connections = w.data_root.join("connections.conf");
    Ok(ConfSettings::empty()
        .read(&connections)
        .map_err(|e| read_failed(&connections, &e))?
        .read(&conf)
        .map_err(|e| read_failed(&conf, &e))?
        .r#override(&w.overrides_map()))
}

/// The message of what `Files.readAllLines` throws for `file`: its path for one missing or forbidden, the decoder's for
/// one not UTF-8.
fn read_failed(file: &Path, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => file.display().to_string(),
        std::io::ErrorKind::IsADirectory => "Is a directory".to_string(),
        std::io::ErrorKind::InvalidData => "Input length = 1".to_string(),
        _ => format!("{}: {e}", file.display()),
    }
}
