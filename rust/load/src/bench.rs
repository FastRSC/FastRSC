//! `Bench`: one bench (design §11, phase 6): a deployment's accounts seeded into its Postgres, one JVM per realm
//! booting that realm's worlds live, then each world filled with playing clients at a login rate within its limits;
//! once every world is in and settled, measured windows. Each window writes its lines to the out directory's `.tsv`
//! files; the report reads them with the JVMs' flight recordings.
//!
//! Given `--server-cpus`, the server JVMs and Postgres run on those CPUs alone (the i5 stand-in); the generator, this
//! process, is started on others by its caller.

use crate::atlas::Atlas;
use crate::client::{Client, nano_time};
use crate::dirs;
use crate::embedded_pg::EmbeddedPostgres;
use crate::error::{Error, Res, fail};
use crate::jformat;
use crate::kit::Kit;
use crate::mariadb_server::MariadbServer;
use crate::mix::{self, Mix, Plan};
use crate::population::{Population, Rules};
use crate::seed;
use crate::servers::{self, Launched};
use crate::upstream_seed;
use crate::wire;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_daemon::{data_root_tool, rsa_key_tool};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::persist::character_row::CharacterRow;
use fastrsc_world::WorldImage;
use fastrsc_world::config::{ConfSettings, ConfigParser, ServerConfig};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

pub const PASSWORD: &str = "password1";

/// One realm's JVM: its conf, its worlds, and what its clients need.
pub struct Realm {
    pub name: String,
    pub conf: String,
    pub worlds: i32,
    pub heap: String,
    pub config: ServerConfig,
    pub kit: Kit,
    pub mix: Mix,
}

/// One world under load.
pub struct World {
    pub def: servers::World,
    pub realm: usize,
    pub plans: Vec<Plan>,
    pub rows: Vec<CharacterRow>,
}

pub fn log(line: &str) {
    println!("{} {}", jformat::instant(SystemTime::now()), line);
}

pub fn account(world: i32, i: i32) -> String {
    format!("w{world}p{i}")
}

/// `row` as an admin (group 1), at `at` when given.
pub fn guest(mut r: CharacterRow, at: Option<&[i32]>) -> CharacterRow {
    r.group_id = 1;
    if let Some(at) = at {
        r.x = at[0];
        r.y = at[1];
    }
    // The Java tool's copy is made with the constructor that leaves the experience caps unknown and the account's
    // version, ban, flags and recovery change at their defaults, which a kit's row holds already.
    r.exp_caps = None;
    r
}

/// The bench's password's hash, as every bench account holds it: bcrypt with a salt from a fixed stream.
pub fn password_hash() -> Res<String> {
    let mut streams = fastrsc_server::rng::streams::Streams::seeded(1);
    let stream = streams.stream("bcrypt-salt", 0);
    let salt = fastrsc_server::login::bcrypt::gensalt(10, &mut streams, stream)?;
    Ok(fastrsc_server::login::bcrypt::hashpw(PASSWORD, &salt)?)
}

/// A realm's conf, as a world of it boots: `connections.conf`, then the conf itself.
pub fn config(root: &Path, conf: &str) -> Res<ServerConfig> {
    let settings = ConfSettings::empty().read(&root.join("connections.conf"))?.read(&root.join(conf))?;
    Ok(ConfigParser::parse(&settings, root, conf)?)
}

/// What a realm's conf decides for its clients, and its kit.
pub fn rules(image: &Arc<WorldImage>, config: &ServerConfig, atlas: Arc<Atlas>) -> (Rules, Kit) {
    let skills = SkillTable::of(config);
    let kit = Kit::new(
        &image.definitions,
        SkillTable::of(config),
        config.custom.want_equipment_tab,
        config.game.want_fatigue,
    );
    let banker = image.definitions.npc(95);
    let eq = |c: &Option<String>| c.as_deref().is_some_and(|c| fastrsc_java::string::equals_ignore_case("bank", c));
    let banker_command = match banker {
        None => 0,
        Some(b) if eq(&b.command1) => 1,
        Some(b) if eq(&b.command2) => 2,
        Some(_) => 0,
    };
    let limitations = wire::limitations(&image.definitions, skills.count());
    let rules = Rules {
        atlas,
        skills,
        stackable: Arc::new(kit.stackable()),
        notes: config.bank.want_bank_notes,
        drop_x: config.custom.want_drop_x,
        right_click_bank: config.bank.right_click_bank,
        batching: config.custom.batch_progression,
        custom_banks: config.bank.want_custom_banks,
        banker_command,
        limitations,
    };
    (rules, kit)
}

/// The corpora's embedded jar, which the bench's data roots are assembled from: `--reference-jar`, else the corpus's
/// (FASTRSC_CORPUS).
pub fn reference_jar(opts: &HashMap<String, String>) -> Res<PathBuf> {
    let source = fastrsc_server::host::data_root_manifest::SOURCE;
    dirs::of(opts, "reference-jar", "FASTRSC_CORPUS", &format!("jars/{}.jar", &source[..9]))
}

/// Runs one of the server's tools in process, as its binary runs it: its output goes into the failure of a run that
/// does not exit 0.
fn run_tool(
    name: &str,
    tool: fn(&[String], &mut dyn std::io::Write, &mut dyn std::io::Write) -> i32,
    args: &[String],
) -> Res<()> {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    if tool(args, &mut out, &mut err) != 0 {
        return fail(format!("{name} failed: {}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err)));
    }
    Ok(())
}

/// A data root of the bench's own, which a live boot takes (LiveCheck): `data-root-tool` assembles one from the
/// corpora's embedded jar with the login pair in `--rsa`, or a fresh one beside it, and every other entry of `source`
/// linked in beside its files (upstream's confs and database, for the reference's runs), but its logs and the packet
/// filter's files, which a live server writes, so the source stays as it was. One already assembled is kept.
pub fn assembled_root(opts: &HashMap<String, String>, source: &Path, into: &Path) -> Res<PathBuf> {
    let manifest = fastrsc_server::host::data_root_manifest::FILE;
    if !into.join(manifest).exists() {
        let pair = match opts.get("rsa") {
            Some(r) => std::path::absolute(r)?,
            None => into.with_file_name(format!(
                "{}-pair",
                into.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
            )),
        };
        if !pair.join("client.pem").exists() {
            run_tool("rsa-key-tool", rsa_key_tool::run, &["generate".into(), pair.display().to_string()])?;
        }
        run_tool(
            "data-root-tool",
            data_root_tool::run,
            &[
                "assemble".into(),
                into.display().to_string(),
                "--reference".into(),
                reference_jar(opts)?.display().to_string(),
                "--rsa".into(),
                pair.display().to_string(),
            ],
        )?;
    }
    let skip = ["logs", "ipbans.txt", "ipmutes.txt", "ipbans.temp", "ipmutes.temp", "client.pem", "server.pem"];
    for e in std::fs::read_dir(source)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let at = into.join(&name);
        if !skip.contains(&name.as_str()) && std::fs::symlink_metadata(&at).is_err() {
            std::os::unix::fs::symlink(e.path(), &at)?;
        }
    }
    Ok(into.to_path_buf())
}

/// [`assembled_root`], with each conf it lacks copied from `confs`.
pub fn linked_root(
    opts: &HashMap<String, String>,
    source: &Path,
    into: &Path,
    confs: &Path,
    needed: &[String],
) -> Res<PathBuf> {
    assembled_root(opts, source, into)?;
    for conf in needed {
        if !into.join(conf).exists() {
            std::fs::copy(confs.join(conf), into.join(conf))?;
        }
    }
    Ok(into.to_path_buf())
}

fn get<'a>(opts: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    opts.get(k).map_or(d, String::as_str)
}

/// The command line's options in the order given, which a Java `HashMap`'s order keeps for keys that share a bucket.
pub static OPTION_ORDER: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// `opts.toString()` of the Java tool's `HashMap<String, String>`, its keys put in the command line's order
/// ([`OPTION_ORDER`]), any others after them in sorted order.
pub fn opts_string(opts: &HashMap<String, String>) -> String {
    let mut m: fastrsc_java::HashMap<String, String> = fastrsc_java::HashMap::new();
    let given = OPTION_ORDER.get().map_or(&[][..], Vec::as_slice);
    let mut rest: Vec<&String> = opts.keys().filter(|k| !given.contains(k)).collect();
    rest.sort();
    for k in given.iter().filter(|k| opts.contains_key(*k)).chain(rest) {
        m.put(k.clone(), opts[k].clone());
    }
    jformat::map(m.iter().map(|(k, v)| (k.clone(), v.clone())))
}

pub struct Bench {
    opts: HashMap<String, String>,
    out: PathBuf,
    memory_limit: i64,
    cpus: Option<String>,
}

impl Bench {
    pub fn new(opts: HashMap<String, String>) -> Res<Bench> {
        let out = std::path::absolute(opts.get("out").ok_or_else(|| Error("--out is required".into()))?)?;
        let memory_limit = get(&opts, "memory-limit", "29000000000").parse()?;
        let cpus = opts.get("server-cpus").cloned();
        std::fs::create_dir_all(&out)?;
        Ok(Bench { opts, out, memory_limit, cpus })
    }

    fn check_memory(&self, at: &str) -> Res<()> {
        let m = cgroup_memory();
        if m > self.memory_limit {
            return fail(format!("memory {m} past the limit {at}"));
        }
        Ok(())
    }

    pub fn run(&self) -> Res<()> {
        let opts = &self.opts;
        let out = &self.out;
        let players: i32 = get(opts, "players", "2000").parse()?;
        let rate: f64 =
            fastrsc_java::decimal::parse_double(get(opts, "rate", "4")).map_err(|e| Error(format!("{e:?}")))?;
        let settle: u64 = get(opts, "settle", "60").parse()?;
        let window: u64 = get(opts, "window", "120").parse()?;
        let window_count: i32 = get(opts, "windows", "1").parse()?;
        let crowding: f64 =
            fastrsc_java::decimal::parse_double(get(opts, "crowding", "1.3")).map_err(|e| Error(format!("{e:?}")))?;
        let mix_spec = get(opts, "mix", mix::DEFAULT).to_string();
        // Accounts for clients the bench does not drive, a real client's (docs/real-client.md): seeded into the first
        // world as admins at --guest-at, else at its first player's start, and never logged in by the bench.
        let guests: Vec<String> = opts.get("guests").map_or(Vec::new(), |g| g.split(',').map(str::to_string).collect());
        let guest_at: Option<Vec<i32>> = match opts.get("guest-at") {
            Some(g) => Some(g.split(',').map(str::parse).collect::<Result<_, _>>()?),
            None => None,
        };
        let hold_file = opts.get("hold-file").map(PathBuf::from);
        let still_file = opts.get("still-file").map(PathBuf::from);
        // Ports: from --port up, or the first free ones of 43300 to 43349, each checked unbound before the servers
        // start and owned by the JVM that was given it before any client connects.
        let port_range: [u16; 2] = match opts.get("port") {
            Some(p) => {
                let p: u16 = p.parse()?;
                [p, p + 99]
            }
            None => [43300, 43349],
        };
        let mut used_ports: HashSet<u16> = HashSet::new();
        let mut specs: Vec<Vec<String>> = Vec::new();
        for r in get(opts, "realms", "radium=uranium.conf:1").split(',') {
            specs.push(
                fastrsc_java::regex::split(r.trim(), "[=:]", 0)
                    .map_err(|e| Error(format!("{e:?}")))?
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            );
        }
        let root = linked_root(
            opts,
            &std::path::absolute(opts.get("data-root").ok_or_else(|| Error("--data-root is required".into()))?)?,
            &out.join("root"),
            &dirs::of(opts, "conf-dir", "FASTRSC_REFERENCE", "server")?,
            &specs.iter().map(|s| s[1].clone()).collect::<Vec<_>>(),
        )?;
        let hash = password_hash()?;
        let mut realms: Vec<(Realm, Arc<Rules>)> = Vec::new();
        let mut worlds: Vec<World> = Vec::new();
        let mut number = 1;
        for s in &specs {
            let realm_name = s[0].clone();
            let conf = s[1].clone();
            let count: i32 = s[2].parse()?;
            let config = config(&root, &conf)?;
            let t0 = nano_time();
            let image = Arc::new(WorldImage::build(&root, &config)?);
            let atlas = Arc::new(Atlas::new(image.clone()));
            log(&format!("{realm_name} ({conf}): atlas in {} ms\n{}", (nano_time() - t0) / 1_000_000, atlas.summary()));
            let (rules, kit) = rules(&image, &config, atlas.clone());
            let default_heap = if count > 1 { "5g" } else { "2g" };
            let heap = opts
                .get(&format!("server-heap-{realm_name}"))
                .cloned()
                .unwrap_or_else(|| get(opts, "server-heap", default_heap).to_string());
            let realm = Realm {
                name: realm_name.clone(),
                conf: conf.clone(),
                worlds: count,
                heap,
                config,
                kit,
                mix: Mix::new(&mix_spec, crowding, atlas),
            };
            let ri = realms.len();
            for w in 0..count {
                let dot = conf.find('.').unwrap_or(conf.len());
                let base = &conf[if conf.starts_with("rsc") { 3 } else { 0 }..dot];
                let mut chars = base.chars();
                let first =
                    chars.next().map(|c| fastrsc_java::string::to_upper_case(&c.to_string())).unwrap_or_default();
                let name = format!("{first}{}{number}", chars.as_str());
                let port = free_port(port_range[0], port_range[1], &used_ports)?;
                used_ports.insert(port);
                let def =
                    servers::World { number, name: name.clone(), realm: realm_name.clone(), conf: conf.clone(), port };
                let plans = realm.mix.plans(players, i64::from(number));
                let mut rows = Vec::new();
                for i in 0..players {
                    rows.push(realm.kit.row(
                        &account(number, i),
                        &hash,
                        &plans[i as usize],
                        i64::from(number) * 1_000_003 + i64::from(i),
                    ));
                }
                if w == 0 {
                    for g in &guests {
                        let seed = i64::from(fastrsc_java::JavaHash::java_hash(g));
                        rows.push(guest(realm.kit.row(g, &hash, &plans[0], seed), guest_at.as_deref()));
                    }
                    log(&format!("{name}'s plans:\n{}", mix::summary(&plans)));
                }
                worlds.push(World { def, realm: ri, plans, rows });
                number += 1;
            }
            realms.push((realm, Arc::new(rules)));
        }
        std::fs::write(
            out.join("run.txt"),
            format!("args {}\ncpus {}\nstart {}\n", opts_string(opts), self.cpus.as_deref().unwrap_or("null"), box_()),
        )?;
        let reference = get(opts, "kind", "deployment") == "reference";
        if reference && worlds.len() != 1 {
            return fail("the reference runs one world a JVM: --realms <realm>=<conf>:1");
        }
        self.check_memory("before the database")?;
        let mut pg: Option<EmbeddedPostgres> = None;
        let mut mariadb: Option<MariadbServer> = None;
        let mut jvms: Vec<Launched> = Vec::new();
        let result = self.body(
            &root,
            &realms,
            &worlds,
            players,
            rate,
            settle,
            window,
            window_count,
            hold_file,
            still_file,
            port_range,
            &mut used_ports,
            reference,
            &mut pg,
            &mut mariadb,
            &mut jvms,
        );
        let mut stops = String::new();
        for j in jvms.iter_mut() {
            let ms = j.stop();
            stops.push_str(&format!("{}\t{}\n", j.name, ms));
        }
        std::fs::write(out.join("stops.tsv"), stops)?;
        if let Some(mut pg) = pg {
            pg.close();
        }
        if let Some(mut m) = mariadb {
            m.close();
            if out.join("mariadb").exists() {
                std::fs::remove_dir_all(out.join("mariadb"))?;
            }
        }
        std::fs::OpenOptions::new()
            .append(true)
            .open(out.join("run.txt"))?
            .write_all(format!("end {}\n", box_()).as_bytes())?;
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn body(
        &self,
        root: &Path,
        realms: &[(Realm, Arc<Rules>)],
        worlds: &[World],
        players: i32,
        rate: f64,
        settle: u64,
        window: u64,
        window_count: i32,
        hold_file: Option<PathBuf>,
        still_file: Option<PathBuf>,
        port_range: [u16; 2],
        used_ports: &mut HashSet<u16>,
        reference: bool,
        pg_slot: &mut Option<EmbeddedPostgres>,
        mariadb_slot: &mut Option<MariadbServer>,
        jvms: &mut Vec<Launched>,
    ) -> Res<()> {
        let opts = &self.opts;
        let out = &self.out;
        let cpus = self.cpus.as_deref();
        let t0 = nano_time();
        let db: Box<dyn Db>;
        if reference {
            // Upstream on MariaDB with its own schema, as its live servers run (PersistServers, MariadbServer).
            let w = &worlds[0];
            let db_port = free_port(port_range[0], port_range[1], used_ports)?;
            used_ports.insert(db_port);
            let ws_port = free_port(port_range[0], port_range[1], used_ports)?;
            used_ports.insert(ws_port);
            let m =
                mariadb_slot.insert(MariadbServer::start(&out.join("mariadb"), db_port, get(opts, "db-memory", "1G"))?);
            if let Some(cpus) = cpus {
                servers::pin(m.pid(), cpus)?;
            }
            let db_name = crate::persist_servers::db_name(&root.join(&w.def.conf))?;
            m.create_upstream_schema(&db_name, &root.join("database"))?;
            {
                let mut c = m.connect(&db_name)?;
                upstream_seed::seed(&mut c, &w.rows, &realms[w.realm].1.skills)?;
            }
            db = Box::new(MariadbDb { port: m.port, pid_file_pid: m.pid() });
            log(&format!("seeded {players} accounts into MariaDB in {} ms", (nano_time() - t0) / 1_000_000));
            let r = &realms[w.realm].0;
            jvms.push(servers::reference(opts, out, &r.name, root, &w.def, ws_port, db_port, &r.heap, cpus)?);
        } else {
            let pg = pg_slot.insert(servers::postgres(opts, &out.join("pg"), cpus)?);
            let url = pg.jdbc_url("postgres", "postgres");
            db = Box::new(PostgresDb { url: url.clone(), postmaster: pg.postmaster()? });
            Database::open(Config::of_url(&url, "postgres", Some(""), "bench seed")?)?.close();
            let accounts: Vec<seed::Accounts> =
                worlds.iter().map(|w| seed::Accounts { realm: w.def.realm.clone(), rows: w.rows.clone() }).collect();
            seed::postgres(&url, "postgres", &accounts, 6)?;
            vacuum(&url)?;
            log(&format!(
                "seeded {} accounts in {} ms",
                worlds.len() as i64 * i64::from(players),
                (nano_time() - t0) / 1_000_000
            ));
            let memory_bus = opts.contains_key("memory-bus");
            if opts.contains_key("one-process") {
                // --one-process: every realm's worlds in one server process, as the production host runs them.
                let all: Vec<servers::World> = worlds.iter().map(|w| w.def.clone()).collect();
                self.check_memory("before the deployment")?;
                let heap = get(opts, "server-heap", "5g");
                jvms.push(servers::deployment(opts, out, ONE_PROCESS, root, &url, &all, heap, cpus, memory_bus)?);
            }
            for (ri, (r, _)) in realms.iter().enumerate().filter(|_| !opts.contains_key("one-process")) {
                let mine: Vec<servers::World> =
                    worlds.iter().filter(|w| w.realm == ri).map(|w| w.def.clone()).collect();
                self.check_memory(&format!("before {}", r.name))?;
                jvms.push(servers::deployment(opts, out, &r.name, root, &url, &mine, &r.heap, cpus, memory_bus)?);
            }
        }
        for w in worlds {
            let owner = if jvms.len() == 1 { 0 } else { w.realm };
            await_port(jvms, owner, w.def.port, 900)?;
        }
        log(&format!("servers up: {}", jformat::list(jvms.iter().map(|j| format!("{} {}", j.name, j.pid())))));
        std::thread::sleep(Duration::from_secs(5));
        let keys = fastrsc_prelogin::rsa::RsaKeys::load(root).map_err(Error)?;
        let mut pops: Vec<Arc<Population>> = Vec::new();
        for w in worlds {
            let rules = realms[w.realm].1.clone();
            pops.push(Arc::new(Population::new(
                "127.0.0.1",
                w.def.port,
                PASSWORD,
                10010,
                keys.exponent.clone(),
                keys.modulus.clone(),
                Rules::clone_of(&rules),
                None,
            )));
        }
        let probe = Probe {
            jvms: jvms.iter().map(|j| (j.name.clone(), j.pid())).collect(),
            db,
            statements: opts.contains_key("pg-statements"),
            one_process: !reference && opts.contains_key("one-process"),
        };
        probe.window("idle", 20, out, worlds, realms, &pops)?;
        let mut ramps = Vec::new();
        for (w, pop) in worlds.iter().zip(&pops) {
            let pop = pop.clone();
            let plans = w.plans.clone();
            let levels: Vec<Vec<i32>> = w.rows.iter().map(|r| r.max_level.clone()).collect();
            let number = w.def.number;
            ramps.push(std::thread::Builder::new().name(format!("ramp {}", w.def.name)).spawn(move || {
                let start = nano_time();
                let mut i = 0;
                while i < players && !pop.stopping() {
                    let c = Client::new(
                        &pop,
                        &account(number, i),
                        i,
                        plans[i as usize].clone(),
                        levels[i as usize].clone(),
                        i64::from(i),
                    );
                    pop.add(c);
                    let due = start + ((f64::from(i + 1)) * 1e9 / rate) as i64;
                    let wait = (due - nano_time()) / 1_000_000;
                    if wait > 0 {
                        std::thread::sleep(Duration::from_millis(wait as u64));
                    }
                    i += 1;
                }
            })?);
        }
        let mut aborted = false;
        while ramps.iter().any(|r| !r.is_finished()) {
            std::thread::sleep(Duration::from_secs(5));
            if cgroup_memory() > self.memory_limit {
                log(&format!("memory {} past the limit during the ramp: stopping", cgroup_memory()));
                aborted = true;
                break;
            }
            self.log_progress(worlds, &pops);
        }
        let deadline = nano_time() + 900_000_000_000;
        while !aborted && pops.iter().any(|p| (p.online() as f64) < f64::from(players) * 0.99) && nano_time() < deadline
        {
            std::thread::sleep(Duration::from_secs(5));
            self.log_progress(worlds, &pops);
            if cgroup_memory() > self.memory_limit {
                aborted = true;
            }
        }
        if !aborted && let Some(hold) = &hold_file {
            log(&format!("all in; holding until {} exists", hold.display()));
            let mut still = false;
            let mut s = 1;
            while !hold.exists() && cgroup_memory() <= self.memory_limit {
                std::thread::sleep(Duration::from_secs(1));
                if !still && still_file.as_ref().is_some_and(|f| f.exists()) {
                    pops.iter().for_each(|p| p.stand_still());
                    still = true;
                    log("standing still");
                }
                if s % 30 == 0 {
                    self.log_progress(worlds, &pops);
                }
                s += 1;
            }
            log("hold released");
        }
        if !aborted {
            log(&format!("all in; settling {settle} s"));
            std::thread::sleep(Duration::from_secs(settle));
            let mut i = 0;
            while i < window_count && cgroup_memory() <= self.memory_limit {
                probe.window(&format!("w{i}"), window, out, worlds, realms, &pops)?;
                i += 1;
            }
        }
        for (w, p) in worlds.iter().zip(&pops) {
            let logins = p.logins.load(Ordering::SeqCst);
            let mean = if logins == 0 { 0 } else { p.login_nanos.load(Ordering::SeqCst) / logins / 1_000_000 };
            log(&format!(
                "{}: logins {} (mean {} ms, max {} ms), refused {}, unanswered {}, disconnects {}, errors {}",
                w.def.name,
                logins,
                mean,
                p.login_max_nanos.load(Ordering::SeqCst) / 1_000_000,
                jformat::map(p.refusals()),
                p.unanswered.load(Ordering::SeqCst),
                p.disconnects.load(Ordering::SeqCst),
                p.errors.load(Ordering::SeqCst)
            ));
        }
        for p in &pops {
            let p = p.clone();
            std::thread::spawn(move || p.stop(60_000));
        }
        std::thread::sleep(Duration::from_secs(20));
        Ok(())
    }

    fn log_progress(&self, worlds: &[World], pops: &[Arc<Population>]) {
        let mut b = String::from("online");
        for (w, p) in worlds.iter().zip(pops) {
            b.push_str(&format!(" {}={}/{}", w.def.name, p.online(), p.started()));
        }
        log(&format!("{b}, memory {} MB, {}", cgroup_memory() / (1 << 20), loadavg()));
    }
}

impl Rules {
    /// Another population's copy of a realm's rules: the atlas and the item flags shared.
    pub fn clone_of(r: &Rules) -> Rules {
        Rules {
            atlas: r.atlas.clone(),
            skills: r.skills.clone(),
            stackable: r.stackable.clone(),
            notes: r.notes,
            drop_x: r.drop_x,
            right_click_bank: r.right_click_bank,
            batching: r.batching,
            custom_banks: r.custom_banks,
            banker_command: r.banker_command,
            limitations: r.limitations.clone(),
        }
    }
}

fn vacuum(url: &str) -> Res<()> {
    let mut c = seed::connect(url, "postgres")?;
    c.script("VACUUM ANALYZE")?;
    c.script("CHECKPOINT")?;
    Ok(())
}

/// The deployment's database for the probe: its process (CPU with its children, PSS) and six counters, each a total
/// since it started: log bytes (Postgres's WAL, InnoDB's redo), bytes written and read, commits, rows inserted, rows
/// updated or deleted.
pub trait Db: Send + Sync {
    fn name(&self) -> &str;
    fn pid(&self) -> i64;
    fn stats(&self) -> [i64; 6];
    /// Starts counting statements afresh, where the database counts them.
    fn reset_statements(&self) {}
    /// The statements run since the reset, the most called first: calls, rows, ms executing, the query.
    fn statements(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct PostgresDb {
    pub url: String,
    pub postmaster: i64,
}

impl Db for PostgresDb {
    fn name(&self) -> &str {
        "postgres"
    }

    fn pid(&self) -> i64 {
        self.postmaster
    }

    fn reset_statements(&self) {
        let done = seed::connect(&self.url, "postgres").and_then(|mut c| {
            c.script("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")?;
            c.query("SELECT pg_stat_statements_reset()", &[])?;
            Ok(())
        });
        if let Err(e) = done {
            log(&format!("pg statements: {e}"));
        }
    }

    fn statements(&self) -> Vec<String> {
        use fastrsc_backbone::sql::get;
        let read = seed::connect(&self.url, "postgres").and_then(|mut c| {
            let rows = c.query(
                "SELECT calls, rows, total_exec_time, regexp_replace(query, '\\s+', ' ', 'g') FROM pg_stat_statements ORDER BY calls DESC LIMIT 60",
                &[],
            )?;
            let mut out = Vec::new();
            for r in &rows {
                out.push(format!(
                    "{}\t{}\t{}\t{}",
                    get::long(r, 1)?,
                    get::long(r, 2)?,
                    jformat::fixed(get::double(r, 3)?, 3),
                    get::opt_string(r, 4)?.unwrap_or_else(|| "null".into())
                ));
            }
            Ok(out)
        });
        read.unwrap_or_else(|e: Error| {
            log(&format!("pg statements: {e}"));
            Vec::new()
        })
    }

    fn stats(&self) -> [i64; 6] {
        use fastrsc_backbone::sql::get;
        let read = seed::connect(&self.url, "postgres").and_then(|mut c| {
            let mut v = [0i64; 6];
            let r = c.query("SELECT wal_bytes FROM pg_stat_wal", &[])?;
            v[0] = get::long(&r[0], 1)?;
            let r =
                c.query("SELECT coalesce(sum(write_bytes), 0), coalesce(sum(read_bytes), 0) FROM pg_stat_io", &[])?;
            v[1] = get::long(&r[0], 1)?;
            v[2] = get::long(&r[0], 2)?;
            let r = c.query(
                "SELECT sum(xact_commit), sum(tup_inserted), sum(tup_updated) + sum(tup_deleted) FROM pg_stat_database",
                &[],
            )?;
            v[3] = get::long(&r[0], 1)?;
            v[4] = get::long(&r[0], 2)?;
            v[5] = get::long(&r[0], 3)?;
            Ok(v)
        });
        read.unwrap_or_else(|e: Error| {
            log(&format!("pg stats: {e}"));
            [0; 6]
        })
    }
}

/// MariaDB's `SHOW GLOBAL STATUS`: the redo log, InnoDB's data written and read, commits and its row counts.
pub struct MariadbDb {
    pub port: u16,
    pub pid_file_pid: i64,
}

impl Db for MariadbDb {
    fn name(&self) -> &str {
        "mariadb"
    }

    fn pid(&self) -> i64 {
        self.pid_file_pid
    }

    fn stats(&self) -> [i64; 6] {
        use mysql::prelude::Queryable;
        let opts = mysql::OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(self.port)
            .user(Some(crate::mariadb_server::USER))
            .pass(Some(""))
            .prefer_socket(false);
        let read = mysql::Conn::new(opts).and_then(|mut c| c.query::<(String, String), _>("SHOW GLOBAL STATUS"));
        match read {
            Ok(rows) => {
                let st: BTreeMap<String, i64> =
                    rows.into_iter().filter_map(|(k, v)| v.parse().ok().map(|n| (k, n))).collect();
                let g = |k: &str| st.get(k).copied().unwrap_or(0);
                [
                    g("Innodb_os_log_written"),
                    g("Innodb_data_written"),
                    g("Innodb_data_read"),
                    g("Handler_commit"),
                    g("Innodb_rows_inserted"),
                    g("Innodb_rows_updated") + g("Innodb_rows_deleted"),
                ]
            }
            Err(e) => {
                log(&format!("mariadb stats: {e}"));
                [0; 6]
            }
        }
    }
}

/// The measurements around a window: per JVM its CPU and resident memory, Postgres's CPU, memory and I/O, this
/// process's CPU, the box's load and the cgroup's memory, and per world what its clients received and did.
pub struct Probe {
    jvms: Vec<(String, i64)>,
    db: Box<dyn Db>,
    /// Whether each window's statements are written (--pg-statements): calls, rows and time per statement.
    statements: bool,
    /// Every world in one server process (--one-process), named [`ONE_PROCESS`].
    one_process: bool,
}

/// The one server process's name under --one-process.
pub const ONE_PROCESS: &str = "deployment";

fn append(f: &Path, lines: &[String]) -> Res<()> {
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(f)?;
    for l in lines {
        file.write_all(l.as_bytes())?;
        file.write_all(b"\n")?;
    }
    Ok(())
}

fn f3(v: f64) -> String {
    jformat::fixed(v, 3)
}

fn now_millis() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Probe {
    #[allow(clippy::too_many_arguments)]
    fn window(
        &self,
        name: &str,
        seconds: u64,
        out: &Path,
        worlds: &[World],
        realms: &[(Realm, Arc<Rules>)],
        pops: &[Arc<Population>],
    ) -> Res<()> {
        let me = i64::from(std::process::id());
        let cpu0: Vec<i64> = self.jvms.iter().map(|j| cpu_ticks(j.1, false)).collect();
        let postmaster = self.db.pid();
        let pg_cpu0 = cpu_ticks(postmaster, true);
        let self_cpu0 = cpu_ticks(me, false);
        let pg0 = self.db.stats();
        if self.statements {
            self.db.reset_statements();
        }
        let view0: Vec<Vec<i64>> = pops.iter().map(|p| p.in_view()).collect();
        let logins0: Vec<i64> = pops.iter().map(|p| p.logins.load(Ordering::SeqCst)).collect();
        let bytes0: Vec<i64> = pops.iter().map(|p| p.bytes_in.load(Ordering::SeqCst)).collect();
        let acts0: Vec<BTreeMap<String, i64>> = pops.iter().map(|p| p.actions()).collect();
        let sched0 = self.threads();
        let box0 = box_();
        let from = now_millis();
        std::thread::sleep(Duration::from_secs(seconds));
        let to = now_millis();
        let s = (to - from) as f64 / 1000.0;
        let box1 = box_();
        let mut sched = Vec::new();
        for (k, v) in self.threads() {
            if let Some((_, a)) = sched0.iter().find(|(k0, _)| *k0 == k)
                && v[0] > a[0]
            {
                sched.push(format!("{name}\t{k}\t{}\t{}", v[0] - a[0], v[1] - a[1]));
            }
        }
        append(&out.join("schedstat.tsv"), &sched)?;
        let mut procs = Vec::new();
        for (i, (jname, pid)) in self.jvms.iter().enumerate() {
            procs.push(format!(
                "{name}\t{jname}\t{}\t{}",
                f3((cpu_ticks(*pid, false) - cpu0[i]) as f64 / 100.0 / s),
                rss_kb(*pid) / 1024
            ));
        }
        let pg1 = self.db.stats();
        procs.push(format!(
            "{name}\t{}\t{}\t{}",
            self.db.name(),
            f3((cpu_ticks(postmaster, true) - pg_cpu0) as f64 / 100.0 / s),
            pss_kb(postmaster) / 1024
        ));
        procs.push(format!(
            "{name}\tgenerator\t{}\t{}",
            f3((cpu_ticks(me, false) - self_cpu0) as f64 / 100.0 / s),
            rss_kb(me) / 1024
        ));
        append(&out.join("processes.tsv"), &procs)?;
        if self.statements {
            let st: Vec<String> = self.db.statements().iter().map(|l| format!("{name}\t{}\t{l}", f3(s))).collect();
            append(&out.join("statements.tsv"), &st)?;
        }
        append(
            &out.join("postgres.tsv"),
            &[format!(
                "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                f3(s),
                pg1[0] - pg0[0],
                pg1[1] - pg0[1],
                pg1[2] - pg0[2],
                pg1[3] - pg0[3],
                pg1[4] - pg0[4],
                pg1[5] - pg0[5]
            )],
        )?;
        let mut lines = Vec::new();
        let mut acts = Vec::new();
        for (i, (w, p)) in worlds.iter().zip(pops).enumerate() {
            let realm = &realms[w.realm].0;
            lines.push(format!(
                "{name}\t{}\t{}\t{from}\t{to}\t{}\t{}\t{}\t{}",
                w.def.name,
                if self.one_process { ONE_PROCESS } else { &realm.name },
                p.online(),
                p.bytes_in.load(Ordering::SeqCst) - bytes0[i],
                realm.config.game.game_tick,
                p.logins.load(Ordering::SeqCst) - logins0[i]
            ));
            for (k, v) in p.actions() {
                acts.push(format!("{name}\t{}\t{k}\t{}", w.def.name, v - acts0[i].get(&k).copied().unwrap_or(0)));
            }
        }
        append(&out.join("windows.tsv"), &lines)?;
        let mut views = Vec::new();
        for (i, (w, p)) in worlds.iter().zip(pops).enumerate() {
            let a = p.in_view();
            let mut vb = format!("{name}\t{}", w.def.name);
            for (k, v) in a.iter().enumerate() {
                vb.push_str(&format!("\t{}", v - view0[i][k]));
            }
            views.push(vb);
        }
        append(&out.join("inview.tsv"), &views)?;
        append(&out.join("actions.tsv"), &acts)?;
        let mut msgs = Vec::new();
        if let (Some(w), Some(p)) = (worlds.first(), pops.first()) {
            for (k, v) in p.top_messages(40) {
                msgs.push(format!("{name}\t{}\t{v}\t{k}", w.def.name));
            }
        }
        append(&out.join("messages.tsv"), &msgs)?;
        append(&out.join("box.tsv"), &[format!("{name}\t{box0}\t{box1}")])?;
        log(&format!("window {name}: {} {}", jformat::list(&procs), jformat::list(&lines)));
        Ok(())
    }

    /// Every thread of each JVM, keyed by JVM and thread id: the nanoseconds it ran and waited on a run queue
    /// (`/proc/<pid>/task/<tid>/schedstat`). The report names the threads from the recording's thread ids, as a long
    /// thread name's comm is cut to its first and last characters.
    fn threads(&self) -> Vec<(String, [i64; 2])> {
        let mut out = Vec::new();
        for (jname, pid) in &self.jvms {
            let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
                continue;
            };
            for t in tasks.flatten() {
                let Ok(text) = std::fs::read_to_string(t.path().join("schedstat")) else {
                    continue;
                };
                let f: Vec<&str> = text.trim().split(' ').collect();
                if let (Some(a), Some(b)) =
                    (f.first().and_then(|v| v.parse().ok()), f.get(1).and_then(|v| v.parse().ok()))
                {
                    out.push((format!("{jname}\t{}", t.file_name().to_string_lossy()), [a, b]));
                }
            }
        }
        out
    }
}

/// The box's load average and the cgroup's memory.
pub fn box_() -> String {
    format!("{}\tmemory.current {} MB", loadavg(), cgroup_memory() / (1 << 20))
}

pub fn loadavg() -> String {
    match std::fs::read_to_string("/proc/loadavg") {
        Ok(t) => {
            let f: Vec<&str> = t.split_whitespace().collect();
            format!("load {} {} {}", f[0], f[1], f[2])
        }
        Err(_) => "load ?".into(),
    }
}

pub fn cgroup_memory() -> i64 {
    std::fs::read_to_string("/sys/fs/cgroup/memory.current").ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

fn digits(l: &str) -> i64 {
    l.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

/// VmRSS of the process, kB.
pub fn rss_kb(pid: i64) -> i64 {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("VmRSS:")).map(digits))
        .unwrap_or(0)
}

/// The proportional set of a process and its descendants, kB: shared memory (Postgres's buffers) counted once.
pub fn pss_kb(pid: i64) -> i64 {
    let mut total = 0;
    for p in servers::tree(pid) {
        if let Ok(t) = std::fs::read_to_string(format!("/proc/{p}/smaps_rollup")) {
            total += t.lines().filter(|l| l.starts_with("Pss:")).map(digits).sum::<i64>();
        }
    }
    total
}

/// utime + stime of the process, in clock ticks; with `children`, its descendants' too and the reaped children's
/// (cutime + cstime), as Postgres's backends come and go.
pub fn cpu_ticks(pid: i64, children: bool) -> i64 {
    let all = if children { servers::tree(pid) } else { vec![pid] };
    let mut total = 0;
    for p in all {
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{p}/stat")) else {
            continue;
        };
        let Some(at) = stat.rfind(')') else {
            continue;
        };
        let f: Vec<&str> = stat[at + 2..].split(' ').collect();
        let n = |i: usize| f.get(i).and_then(|v| v.trim().parse::<i64>().ok());
        if let (Some(u), Some(s)) = (n(11), n(12)) {
            total += u + s;
            if children
                && p == pid
                && let (Some(cu), Some(cs)) = (n(13), n(14))
            {
                total += cu + cs;
            }
        }
    }
    total
}

/// Waits for `port` to be listened on by `owner`'s process, which a connection alone cannot tell: another session's
/// server on the port would take this bench's clients. Fails if another process holds it, or a server exits.
pub fn await_port(jvms: &mut [Launched], owner: usize, port: u16, seconds: u64) -> Res<()> {
    let deadline = nano_time() + seconds as i64 * 1_000_000_000;
    while nano_time() < deadline {
        for j in jvms.iter_mut() {
            if !j.alive() {
                let code = j.exit_value();
                return fail(format!("{} exited with {code}", j.name));
            }
        }
        let holder = listener(port)?;
        let o = &jvms[owner];
        if holder == o.pid() {
            return Ok(());
        }
        if holder > 0 {
            return fail(format!("port {port} is held by pid {holder}, not {}'s {}", o.name, o.pid()));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    fail(format!("{} never listened on {port}", jvms[owner].name))
}

/// The first port from `from` to `to` that nothing listens on and this process can bind, not in `taken`.
pub fn free_port(from: u16, to: u16, taken: &HashSet<u16>) -> Res<u16> {
    for p in from..=to {
        if taken.contains(&p) || listener(p)? != 0 {
            continue;
        }
        if std::net::TcpListener::bind(("0.0.0.0", p)).is_ok() {
            return Ok(p);
        }
    }
    fail(format!("no free port from {from} to {to}"))
}

/// The pid of the process with a socket listening on `port` (any address), from `/proc/net/tcp` and `tcp6` and each
/// process's descriptors; 0 when nothing listens, -1 when something does that no readable process holds.
pub fn listener(port: u16) -> Res<i64> {
    let mut inodes: HashSet<String> = HashSet::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(text) = std::fs::read_to_string(table) else {
            continue;
        };
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 10 || f[3] != "0A" {
                continue;
            }
            let local = f[1];
            if let Some(at) = local.rfind(':')
                && at > 0
                && u32::from_str_radix(&local[at + 1..], 16).ok() == Some(u32::from(port))
            {
                inodes.insert(format!("socket:[{}]", f[9]));
            }
        }
    }
    if inodes.is_empty() {
        return Ok(0);
    }
    for proc in std::fs::read_dir("/proc")?.flatten() {
        let name = proc.file_name().to_string_lossy().into_owned();
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(fds) = std::fs::read_dir(proc.path().join("fd")) else {
            continue;
        };
        for fd in fds.flatten() {
            if let Ok(link) = std::fs::read_link(fd.path())
                && inodes.contains(&link.to_string_lossy().into_owned())
            {
                return Ok(name.parse().unwrap_or(-1));
            }
        }
    }
    Ok(-1)
}
