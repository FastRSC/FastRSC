//! `fastrsc.backbone.admin.Operator`: the deployment as the operator's tools open it from a config file, as
//! `ImportCli` does: the database, the bus the running worlds read (Postgres's, unless the config's bus is memory,
//! whose worlds no tool outside their JVM reaches), the realms declared, each realm's name rules from the first world
//! of it the config lists, and the importer of website exports, shaped by those worlds and made at its first use.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fastrsc_addresses::client_addresses::ClientAddresses;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Mode};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_config::{ConfigError, DeploymentConfig, World};
use fastrsc_importer::import_cli;
use fastrsc_importer::import_policy::{self, ImportPolicy};
use fastrsc_importer::importer::{Importer, Realm};
use fastrsc_importer::website_export;
use fastrsc_java::properties::Properties;
use fastrsc_server::fault::Fault;
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::persist::{Slot, StoreError};
use fastrsc_server::player::look::{self, Rules as LookRules};
use fastrsc_server::player::wield_staff::Wield;
use fastrsc_server::player::xp;
use fastrsc_server::staff::stored_edits::{self, StoredEdits};
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::{DefinitionLoader, Definitions};

use crate::accounts::{Accounts, Error, RealmRules, Refusal, refuse};
use crate::staff_auctions::StaffAuctions;
use crate::staff_edits::StaffEdits;
use crate::staff_reads::CharacterState;

/// What `Operator.open` throws, by its message: the config that does not read, the database out of reach, a world's
/// conf that does not read; the database's failure where it is one (`Database.open`'s `DatabaseException`); and its
/// `toString()`, its class and its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenError(pub String, pub Option<StoreError>, pub String);

impl OpenError {
    /// A throwable of `class` that says `message`.
    pub fn thrown(class: &str, message: String) -> OpenError {
        let java = format!("{class}: {message}");
        OpenError(message, None, java)
    }

    /// The database's failure to open: its message as `to_string` gives it.
    pub fn database(e: StoreError) -> OpenError {
        let java = format!("{}: {}", e.exception(), e.message());
        OpenError(e.to_string(), Some(e), java)
    }

    /// `DeploymentConfig.read`'s failure: an `IOException` its `toString()` names, or an `IllegalArgumentException`.
    pub fn config(e: ConfigError) -> OpenError {
        let java = match &e {
            ConfigError::Io(t) => t.clone(),
            ConfigError::Invalid(m) => format!("{ILLEGAL_ARGUMENT}: {m}"),
        };
        OpenError(e.to_string(), None, java)
    }

    /// `toString()` of what was thrown.
    pub fn java_string(&self) -> &str {
        &self.2
    }

    /// `getMessage()` of what was thrown: its `toString()` past its class, `null` where it has none.
    pub fn message(&self) -> &str {
        self.2.split_once(": ").map_or("null", |(_, m)| m)
    }
}

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
/// An I/O failure's class where the port keeps only its message: `IOException`, of which Java's may be a subclass.
const IO: &str = "java.io.IOException";

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OpenError {}

/// The importer's parts, read of the realms' worlds at the first export: its policy and its realms.
type ImporterParts = (Arc<dyn ImportPolicy>, HashMap<String, Realm>);

/// What the accounts' importer and the staff edits' rules read after the open, behind the operator.
struct Shared {
    config: DeploymentConfig,
    raw: Properties,
    importer: Mutex<Option<ImporterParts>>,
    stored_edits: Mutex<HashMap<String, Arc<StoredEdits<'static>>>>,
    looks: Mutex<HashMap<String, Arc<LookRules<'static>>>>,
}

pub struct Operator {
    shared: Arc<Shared>,
    deployment: Deployment,
    accounts: Arc<Accounts>,
    staff_edits: Mutex<Option<Arc<StaffEdits>>>,
    staff_auctions: Mutex<Option<Arc<StaffAuctions>>>,
}

impl Operator {
    fn new(config: DeploymentConfig, raw: Properties, scratch: &Path) -> Result<Operator, OpenError> {
        let db = Database::open(config.database.clone()).map_err(OpenError::database)?;
        let deployment = open(&config, db);
        let shared = Arc::new(Shared {
            config,
            raw,
            importer: Mutex::new(None),
            stored_edits: Mutex::new(HashMap::new()),
            looks: Mutex::new(HashMap::new()),
        });
        let made = (|| -> Result<Arc<Accounts>, OpenError> {
            let importers = shared.clone();
            let keys = website_export::website_keys().map_err(|e| OpenError::thrown(IO, e.to_string()))?;
            let accounts = Accounts::new(
                deployment.clone(),
                name_rules(&shared.config)?,
                Box::new(move |d: &Deployment| {
                    let (policy, realms) = importers.importer()?;
                    Ok(Importer::new(d, policy, realms))
                }),
                Arc::new(website_export::trusting(keys)),
                scratch.to_path_buf(),
                Arc::new(now_ms),
            );
            let mut rules: Vec<ClientAddresses> = Vec::new();
            for w in &shared.config.worlds {
                let raw = import_cli::raw(w).map_err(|e| OpenError::thrown(IO, e))?;
                rules.push(
                    ClientAddresses::read(|k| raw.get(k))
                        .map_err(|e| OpenError::thrown("fastrsc.world.config.ConfigException", e.0))?,
                );
            }
            let public_only = rules.iter().any(|r| r.public_only);
            accounts.address_rules(
                public_only,
                Arc::new(move |name: &str| rules.iter().any(|r| r.is_operator_local(name))),
            );
            Ok(accounts)
        })();
        match made {
            Ok(accounts) => Ok(Operator {
                shared,
                deployment,
                accounts,
                staff_edits: Mutex::new(None),
                staff_auctions: Mutex::new(None),
            }),
            Err(e) => {
                deployment.close();
                Err(e)
            }
        }
    }

    /// The tools' deployment from `file`; an export's database is written under `scratch` while it is read.
    pub fn open(file: &Path, scratch: &Path) -> Result<Operator, OpenError> {
        let config = DeploymentConfig::read(file).map_err(OpenError::config)?;
        Operator::new(config, import_cli::properties(file).map_err(|e| OpenError::thrown(IO, e))?, scratch)
    }

    /// [`Operator::open`], a connection waited for `connect_timeout` at most, from the pool or the server, rather
    /// than the config's own, and a call that times out on the pool failed at once (`Database.PoolTimeout`).
    pub fn open_waiting(file: &Path, scratch: &Path, connect_timeout: Duration) -> Result<Operator, OpenError> {
        let mut c = DeploymentConfig::read(file).map_err(OpenError::config)?;
        let socket = c.database.socket_timeout;
        c.database = c.database.clone().with_timeouts(connect_timeout, socket).with_pool_wait_once();
        Operator::new(c, import_cli::properties(file).map_err(|e| OpenError::thrown(IO, e))?, scratch)
    }

    /// Reads what [`Operator::open`] reads of `file` but the database: the config, and each realm's worlds, which
    /// shape the importer and the name rules; fails as `open` would. Each realm's rules ([`Accounts::rules`]).
    pub fn check(file: &Path) -> Result<Vec<(String, RealmRules)>, OpenError> {
        let config = DeploymentConfig::read(file).map_err(OpenError::config)?;
        import_policy::configured(
            &config.imports,
            &import_cli::properties(file).map_err(|e| OpenError::thrown(IO, e))?,
        )
        .map_err(|e| OpenError::thrown(ILLEGAL_ARGUMENT, e))?;
        import_cli::realms(&config).map_err(|e| OpenError::thrown(ILLEGAL_ARGUMENT, e))?;
        name_rules(&config)
    }

    pub fn accounts(&self) -> &Arc<Accounts> {
        &self.accounts
    }

    /// The website's staff edits of characters (docs/staff-edits.md), each realm's stored rows edited by its first
    /// world's rules.
    pub fn staff_edits(&self) -> Arc<StaffEdits> {
        let mut held = self.staff_edits.lock().unwrap_or_else(|e| e.into_inner());
        held.get_or_insert_with(|| {
            let shared = self.shared.clone();
            Arc::new(StaffEdits::new(self.accounts.clone(), Arc::new(move |realm: &str| shared.stored_edits_of(realm))))
        })
        .clone()
    }

    /// The realms' auction houses on the website, and the staff's deletes of their listings (docs/staff-pages.md).
    pub fn staff_auctions(&self) -> Arc<StaffAuctions> {
        let mut held = self.staff_auctions.lock().unwrap_or_else(|e| e.into_inner());
        held.get_or_insert_with(|| Arc::new(StaffAuctions::new(self.accounts.clone()))).clone()
    }

    pub fn deployment(&self) -> &Deployment {
        &self.deployment
    }

    pub fn properties(&self) -> &Properties {
        &self.shared.raw
    }

    pub fn config(&self) -> &DeploymentConfig {
        &self.shared.config
    }

    /// The importer the config describes: its realm map and policy, each mapped realm shaped by its first world;
    /// read at the first call, so a config the importer cannot read fails it.
    pub fn importer(&self) -> Result<(), Error> {
        self.shared.importer().map(|_| ())
    }

    /// The world feed's appearance token of a character as its last save stored it, the look a world gives it as it
    /// loads it (`Look`), by the rules and definitions of the first world of `realm` in the config; none where the
    /// realm has no world there, or that world's data root holds no game data.
    pub fn look(&self, realm: &str, s: &CharacterState) -> Result<Option<String>, Error> {
        let Some(rules) = self.shared.look_rules(realm)? else {
            return Ok(None);
        };
        let inventory: Vec<Slot> = s
            .inventory
            .iter()
            .enumerate()
            .map(|(i, x)| Slot {
                slot: i as i32,
                id: x.item,
                amount: x.amount as i32,
                noted: x.noted == Some(true),
                wielded: x.worn == Some(true),
            })
            .collect();
        let equipment: Vec<Slot> = s
            .equipment
            .iter()
            .map(|x| Slot { slot: x.slot, id: x.item, amount: x.amount as i32, noted: x.noted, wielded: false })
            .collect();
        let worn = rules.stored(&s.appearance, &inventory, &equipment)?;
        Ok(Some(look::token(&worn, 0, true)))
    }

    /// Whether `realm`'s worn items go to an equipment tab (`want_equipment_tab`); none where [`Operator::look`]
    /// has no rules.
    pub fn equipment_tab(&self, realm: &str) -> Result<Option<bool>, Error> {
        Ok(self.shared.look_rules(realm)?.map(|r| r.equipment_tab))
    }

    /// The staff commands' Discord webhooks the deployment's realms name, each with its world's data root: of each
    /// realm's first world's conf, where it wants them (`want_discord_staff_commands`), each URL once; `log` told of
    /// a conf that does not read.
    pub fn staff_commands_webhooks(&self, log: &dyn Fn(&str)) -> Vec<(String, PathBuf)> {
        let config = &self.shared.config;
        let mut out: Vec<(String, PathBuf)> = Vec::new();
        for realm in &config.realms {
            if let Some(w) = config.worlds.iter().find(|w| w.realm == *realm) {
                match import_cli::conf(w) {
                    Ok(sc) => {
                        let d = &sc.discord;
                        if d.want_discord_staff_commands
                            && !out.iter().any(|(url, _)| *url == d.discord_staff_commands_webhook_url)
                        {
                            out.push((d.discord_staff_commands_webhook_url.clone(), w.data_root.clone()));
                        }
                    }
                    Err(e) => log(&format!("world {}'s conf could not be read: {e}", w.number)),
                }
            }
        }
        out
    }

    pub fn close(&self) {
        self.deployment.close();
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn open(config: &DeploymentConfig, db: Database) -> Deployment {
    let bus: Arc<dyn Bus> = if config.memory_bus {
        Arc::new(MemoryBus::new(Mode::Stepped))
    } else {
        Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_secs(1)))
    };
    let d = Deployment::new(db, bus, config.expiry, config.bus_retention);
    for realm in &config.realms {
        d.define_realm(realm).expect("a realm the config declares is defined");
    }
    d
}

/// `IllegalStateException(message)`.
fn illegal_state(message: String) -> Error {
    Error::Thrown(Fault::illegal_state(message))
}

impl Shared {
    fn importer(&self) -> Result<ImporterParts, Error> {
        let mut held = self.importer.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((policy, realms)) = held.as_ref() {
            return Ok((policy.clone(), realms.clone()));
        }
        let made = import_policy::configured(&self.config.imports, &self.raw)
            .and_then(|policy| Ok((policy, import_cli::realms(&self.config)?)))
            .map_err(|e| illegal_state(format!("the importer could not read its realms' worlds: {e}")))?;
        *held = Some((made.0.clone(), made.1.clone()));
        Ok(made)
    }

    fn first_world(&self, realm: &str) -> Option<&World> {
        self.config.worlds.iter().find(|w| w.realm == realm)
    }

    /// The rules a stored character of `realm` is edited by: the first world of it in the config, as it boots. Each
    /// realm's definitions, conf and skill names are held for the process's life, as the Java map holds them.
    fn stored_edits_of(&self, realm: &str) -> Result<Arc<StoredEdits<'static>>, Error> {
        if let Some(held) = self.stored_edits.lock().unwrap_or_else(|e| e.into_inner()).get(realm) {
            return Ok(held.clone());
        }
        let Some(w) = self.first_world(realm) else {
            return refuse(Refusal::NotFound, format!("realm {realm} has no world in this deployment's config"));
        };
        let not_read = |m: String| illegal_state(format!("world {}'s conf could not be read: {m}", w.number));
        let sc: &'static ServerConfig = Box::leak(Box::new(import_cli::conf(w).map_err(not_read)?));
        let loaded = DefinitionLoader::load(&w.data_root.join("conf/server"), sc)
            .map_err(|e| not_read(e.message.unwrap_or_default()))?;
        let defs: &'static Definitions = Box::leak(Box::new(loaded.definitions));
        let skills: &'static SkillTable = Box::leak(Box::new(SkillTable::of(sc)));
        let uncapped = xp::uncapped(sc);
        let rules = Arc::new(StoredEdits::stored(
            defs,
            import_cli::max_bank_size(sc),
            sc.game.restrict_item_id,
            sc.game.player_level_limit,
            uncapped,
            stored_edits::experience_cap(sc, uncapped),
            sc.game.want_fatigue,
            !sc.custom.want_openpk_points,
            &skills.names,
            Wield { defs, config: sc, skill_names: &skills.short_names },
        ));
        let mut held = self.stored_edits.lock().unwrap_or_else(|e| e.into_inner());
        Ok(held.entry(realm.to_string()).or_insert(rules).clone())
    }

    fn look_rules(&self, realm: &str) -> Result<Option<Arc<LookRules<'static>>>, Error> {
        if let Some(held) = self.looks.lock().unwrap_or_else(|e| e.into_inner()).get(realm) {
            return Ok(Some(held.clone()));
        }
        let Some(w) = self.first_world(realm) else {
            return Ok(None);
        };
        if !w.data_root.join("conf/server").is_dir() {
            return Ok(None);
        }
        let sc = import_cli::conf(w)
            .map_err(|m| illegal_state(format!("world {}'s conf could not be read: {m}", w.number)))?;
        let defs = self.stored_edits_of(realm)?.defs;
        let rules = Arc::new(LookRules {
            definitions: defs,
            equipment_tab: sc.custom.want_equipment_tab,
            custom_sprites: sc.custom.want_custom_sprites,
        });
        let mut held = self.looks.lock().unwrap_or_else(|e| e.into_inner());
        Ok(Some(held.entry(realm.to_string()).or_insert(rules).clone()))
    }
}

/// Each realm's rules from the first world of it in the config; a realm with none there takes upstream's defaults
/// ([`RealmRules::DEFAULT`]).
pub fn name_rules(config: &DeploymentConfig) -> Result<Vec<(String, RealmRules)>, OpenError> {
    let mut out = Vec::new();
    for realm in &config.realms {
        let mut rules = RealmRules::DEFAULT;
        if let Some(w) = config.worlds.iter().find(|w| w.realm == *realm) {
            let sc = import_cli::conf(w).map_err(|e| OpenError::thrown(IO, e))?;
            rules = RealmRules {
                can_contain_mod: sc.client.char_name_can_contain_mod,
                can_equal_global: sc.client.char_name_can_equal_global,
                combat_mask: if sc.retro.divided_good_evil { -1 } else { sc.game.combat_level_non_melee_mask },
                combat_xp_rate: sc.game.combat_exp_rate,
                skilling_xp_rate: sc.game.skilling_exp_rate,
                tick_ms: sc.game.game_tick,
                skills: SkillTable::of(&sc).count() as i32,
                max_players: sc.game.max_players,
                iron_man: sc.custom.spawn_iron_man_npcs || sc.game.character_creation_mode == 1,
                authentic_clients: !sc.custom.want_custom_sprites,
                auction_house: sc.custom.spawn_auction_npcs,
            };
        }
        out.push((realm.clone(), rules));
    }
    Ok(out)
}
