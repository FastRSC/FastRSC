//! `PersistBench`: the persistence bench (design §7): one world of `--players` on the reference over MariaDB (`--kind
//! reference`) or on fastrsc's deployment over Postgres (`--kind deployment`), the same accounts and the same players
//! on both. Phases in order (`--phases`): `ramp` (logins at `--rate` a second) or `storm` (every player at once, the
//! server's login limits deciding), then a settle, `window` (a measured stretch under the world's autosave, with
//! `--churn` players a second logging out and in again), `shutdown` (the server's stop with everyone online: the
//! reference's `::shutdown` from an administrator, fastrsc's SIGTERM). What the database did in each stretch goes to
//! `db-*.tsv`, the stretches to `phases.tsv`, every client login to `logins.tsv`; [`persist_report`] reads them with
//! the flight recording.

use crate::atlas::Atlas;
use crate::bench::{self, PASSWORD, log};
use crate::client::{Client, nano_time};
use crate::dirs;
use crate::embedded_pg::EmbeddedPostgres;
use crate::error::{Error, Res, fail};
use crate::jformat;
use crate::mariadb_server::MariadbServer;
use crate::mix::{self, Activity, Mix, Plan};
use crate::persist_accounts::{self, PREFIX, Pools};
use crate::persist_load::{PersistLoad, Player, now_millis};
use crate::persist_micro;
use crate::persist_report;
use crate::persist_servers;
use crate::population::{Population, Rules};
use crate::servers::{self, Launched};
use crate::upstream_seed;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_java::SplittableRandom;
use fastrsc_java::decimal::parse_double;
use fastrsc_java::number::{parse_int, parse_long, round};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::persist::character_row::{CharacterRow, JavaKey};
use fastrsc_world::WorldImage;
use fastrsc_world::defs::DefinitionLoader;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A snapshot's counters, in a `TreeMap`'s order.
type Snapshot = BTreeMap<JavaKey, i64>;

fn key(k: &str) -> JavaKey {
    JavaKey(k.to_string())
}

fn or0(m: &Snapshot, k: &str) -> i64 {
    m.get(&key(k)).copied().unwrap_or(0)
}

fn get_opt<'a>(opts: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    opts.get(k).map_or(d, String::as_str)
}

fn port16(p: i32) -> Res<u16> {
    u16::try_from(p).map_err(|_| Error(format!("port out of range:{p}")))
}

fn sleep_ms(ms: i64) {
    std::thread::sleep(Duration::from_millis(ms.max(0) as u64));
}

/// `Files.write(path, lines)`: each line ended by a line feed.
fn write_lines(p: &Path, lines: &[String]) -> Res<()> {
    let mut text = String::new();
    for l in lines {
        text.push_str(l);
        text.push('\n');
    }
    std::fs::write(p, text)?;
    Ok(())
}

/// A `LinkedHashMap`'s put: a key put again keeps its place and takes the later value.
fn put(m: &mut Vec<(String, Snapshot)>, k: String, v: Snapshot) {
    match m.iter_mut().find(|e| e.0 == k) {
        Some(e) => e.1 = v,
        None => m.push((k, v)),
    }
}

pub struct PersistBench {
    opts: HashMap<String, String>,
    out: PathBuf,
    kind: String,
    data_root: PathBuf,
    conf: String,
    port: i32,
    db_port: i32,
    phases: Vec<String>,
    snapshots: Vec<(String, Snapshot)>,
    server: Option<Launched>,
    mariadb: Option<MariadbServer>,
    pg: Option<EmbeddedPostgres>,
    pg_url: Option<String>,
    waits: Arc<Mutex<HashMap<String, i64>>>,
    sampling: Arc<AtomicBool>,
}

pub fn main(opts: &HashMap<String, String>, positional: Option<&str>) -> Res<()> {
    if opts.contains_key("micro") {
        return persist_micro::run(opts);
    }
    if let Some(p) = positional
        && !opts.contains_key("out")
    {
        return report(Path::new(p));
    }
    let mut b = PersistBench::new(opts.clone())?;
    let ran = b.run();
    b.close();
    ran?;
    report(&b.out)
}

fn report(dir: &Path) -> Res<()> {
    let r = persist_report::run(dir)?;
    std::fs::write(dir.join("report.md"), &r)?;
    println!("{r}");
    Ok(())
}

/// The bench's process holding a listening TCP socket on `port`: its pid, -1 when nothing listens there, -2 when
/// something does that no readable process holds.
pub fn listener(port: i32) -> Res<i64> {
    Ok(match bench::listener(port16(port)?)? {
        0 => -1,
        -1 => -2,
        pid => pid,
    })
}

pub fn load_average() -> String {
    match std::fs::read_to_string("/proc/loadavg") {
        Ok(t) => format!("load {}", fastrsc_java::string::trim(&t)),
        Err(_) => "load ?".into(),
    }
}

/// utime + stime of the process and its descendants, and with `children` its waited-for children's too.
pub fn cpu_ticks(pid: i64, children: bool) -> i64 {
    if children {
        return bench::cpu_ticks(pid, true);
    }
    servers::tree(pid).into_iter().map(|p| bench::cpu_ticks(p, false)).sum()
}

impl PersistBench {
    fn new(opts: HashMap<String, String>) -> Res<PersistBench> {
        let out = std::path::absolute(opts.get("out").ok_or_else(|| Error("--out is required".into()))?)?;
        let kind = get_opt(&opts, "kind", "deployment").to_string();
        let conf = get_opt(&opts, "conf", "uranium.conf").to_string();
        let port = parse_int(get_opt(&opts, "port", "43320"), 10)?;
        let db_port = parse_int(get_opt(&opts, "db-port", "43345"), 10)?;
        std::fs::create_dir_all(&out)?;
        let source =
            std::path::absolute(opts.get("data-root").ok_or_else(|| Error("--data-root is required".into()))?)?;
        let data_root = bench::assembled_root(&opts, &source, &out.join("root"))?;
        Ok(PersistBench {
            opts,
            out,
            kind,
            data_root,
            conf,
            port,
            db_port,
            phases: Vec::new(),
            snapshots: Vec::new(),
            server: None,
            mariadb: None,
            pg: None,
            pg_url: None,
            waits: Arc::new(Mutex::new(HashMap::new())),
            sampling: Arc::new(AtomicBool::new(false)),
        })
    }

    fn server(&mut self) -> &mut Launched {
        self.server.as_mut().expect("the server started")
    }

    fn run(&mut self) -> Res<()> {
        let opts = self.opts.clone();
        let players = parse_int(get_opt(&opts, "players", "2000"), 10)?;
        let rate = parse_double(get_opt(&opts, "rate", "6"))?;
        let settle = parse_long(get_opt(&opts, "settle", "60"), 10)?;
        let window = parse_long(get_opt(&opts, "window", "300"), 10)?;
        let churn = parse_double(get_opt(&opts, "churn", "0.5"))?;
        let auto_save = opts.get("auto-save").map(String::as_str);
        let steps: Vec<String> = fastrsc_java::string::split(get_opt(&opts, "phases", "ramp,window,shutdown"), ',')
            .into_iter()
            .map(str::to_string)
            .collect();
        let config = bench::config(&self.data_root, &self.conf)?;
        let skills = SkillTable::of(&config);
        let hash = bench::password_hash()?;
        let play = get_opt(&opts, "load", "play") == "play";
        let churners = parse_int(get_opt(&opts, "churners", "100"), 10)?;
        let mut rows: Vec<CharacterRow> = Vec::new();
        let mut plans: Vec<Plan> = Vec::new();
        let mut sampled: HashSet<i32> = HashSet::new();
        let mut rules: Option<Rules> = None;
        if play {
            let image = Arc::new(WorldImage::build(&self.data_root, &config)?);
            let atlas = Arc::new(Atlas::new(image.clone()));
            let (r, kit) = bench::rules(&image, &config, atlas.clone());
            rules = Some(r);
            let drawn =
                Mix::new(get_opt(&opts, "mix", mix::DEFAULT), parse_double(get_opt(&opts, "crowding", "1.3"))?, atlas)
                    .plans(players, 1);
            // The sampled idlers go last, so every generator client's place in its population is its plan's number,
            // which a trading partner is found by.
            let mut order: Vec<usize> = Vec::new();
            let mut idlers: Vec<usize> = Vec::new();
            for (i, p) in drawn.iter().enumerate().take(players as usize) {
                if (idlers.len() as i32) < churners && p.activity == Activity::Idle {
                    idlers.push(i);
                } else {
                    order.push(i);
                }
            }
            let idle_count = idlers.len();
            order.extend(idlers);
            let mut at = vec![0i32; players as usize];
            for (k, &o) in order.iter().enumerate() {
                at[o] = k as i32;
            }
            for k in 0..players as usize {
                let p = &drawn[order[k]];
                plans.push(Plan {
                    activity: p.activity,
                    kind: p.kind,
                    site: p.site.clone(),
                    partner: if p.partner < 0 { -1 } else { at[p.partner as usize] },
                });
                rows.push(kit.row(&persist_accounts::name(k as i32), &hash, &plans[k], 1_000_003 + k as i64));
                if k >= players as usize - idle_count {
                    sampled.insert(k as i32);
                }
            }
            log(&format!("plans:\n{}", mix::summary(&plans)));
        } else {
            let loaded = DefinitionLoader::load(&self.data_root.join("conf/server"), &config)?;
            let pools = Pools::of(&loaded.definitions.items);
            rows.extend(persist_accounts::rows(
                players,
                &hash,
                &persist_accounts::homes(&self.data_root)?,
                &skills,
                &pools,
                1,
            ));
            for i in 0..players {
                sampled.insert(i);
            }
        }
        let first = rows.first().ok_or_else(|| Error("no accounts".into()))?;
        let admin_home = [first.x, first.y];
        rows.push(persist_accounts::admin(&hash, admin_home, &skills));
        log(&format!("{}: {} accounts; memory {}; {}", self.kind, rows.len(), bench::cgroup_memory(), load_average()));
        for p in [self.port, self.port + 1, self.db_port] {
            let holder = listener(p)?;
            if holder >= 0 {
                return fail(format!("port {p} is held by pid {holder}"));
            }
        }
        let scratch = dirs::of(&opts, "scratch", "FASTRSC_DATA", "scratch/load-persist/db")?
            .join(self.out.file_name().ok_or_else(|| Error(format!("no name in {}", self.out.display())))?);
        std::fs::create_dir_all(&scratch)?;
        let reference = self.kind == "reference";
        if reference {
            let m = self.mariadb.insert(MariadbServer::start(
                &scratch,
                port16(self.db_port)?,
                get_opt(&opts, "db-memory", "1G"),
            )?);
            let db_name = persist_servers::db_name(&self.data_root.join(&self.conf))?;
            m.create_upstream_schema(&db_name, &self.data_root.join("database"))?;
            {
                let mut c = m.connect(&db_name)?;
                upstream_seed::seed(&mut c, &rows, &skills)?;
            }
            log(&format!("mariadb up on {}, pid {}, seeded", self.db_port, m.pid()));
            let source =
                std::path::absolute(opts.get("data-root").ok_or_else(|| Error("--data-root is required".into()))?)?;
            self.server = Some(persist_servers::reference(
                &opts,
                &self.out,
                &source,
                &self.conf,
                self.port,
                self.db_port,
                auto_save,
            )?);
        } else {
            let pg = self.pg.insert(EmbeddedPostgres::start_on(
                &scratch.join("pg"),
                Some(port16(self.db_port)?),
                &[
                    ("shared_buffers", get_opt(&opts, "db-memory", "1GB").to_string()),
                    ("max_connections", "100".into()),
                    ("synchronous_commit", "on".into()),
                    ("fsync", "on".into()),
                    ("full_page_writes", "on".into()),
                    ("shared_preload_libraries", "pg_stat_statements".into()),
                    ("pg_stat_statements.track", "all".into()),
                    ("pg_stat_statements.track_utility", "on".into()),
                    ("pg_stat_statements.max", "5000".into()),
                    ("track_io_timing", "on".into()),
                    ("track_wal_io_timing", "on".into()),
                ],
            )?);
            let url = pg.jdbc_url("postgres", "postgres");
            let pg_port = pg.port();
            self.pg_url = Some(url.clone());
            Database::open(Config::of_url(&url, "postgres", Some(""), "bench seed")?)?.close();
            crate::seed::connect(&url, "postgres")?.script("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")?;
            persist_accounts::postgres(&url, "postgres", "radium", &rows)?;
            {
                let mut c = crate::seed::connect(&url, "postgres")?;
                c.script("VACUUM ANALYZE")?;
                c.script("CHECKPOINT")?;
            }
            log(&format!("postgres up on {pg_port}, pid {}, seeded", self.db_pid()));
            self.server = Some(persist_servers::deployment(
                &opts,
                &self.out,
                &self.data_root,
                &self.conf,
                self.port,
                &url,
                auto_save,
            )?);
        }
        self.await_port(240)?;
        let holder = listener(self.port)?;
        let pid = self.server().pid();
        if holder != pid {
            return fail(format!("port {} is held by pid {holder}, not the server's {pid}", self.port));
        }
        log(&format!("server up, pid {pid}"));
        sleep_ms(5000);
        let keys_root = if reference {
            std::path::absolute(opts.get("data-root").ok_or_else(|| Error("--data-root is required".into()))?)?
        } else {
            self.data_root.clone()
        };
        let keys = fastrsc_prelogin::rsa::RsaKeys::load(&keys_root).map_err(Error)?;
        let port = port16(self.port)?;
        let load = PersistLoad::new("127.0.0.1", port, PASSWORD, 10010, keys.exponent.clone(), keys.modulus.clone());
        let pop: Option<Arc<Population>> = if play {
            Some(Arc::new(Population::new(
                "127.0.0.1",
                port,
                PASSWORD,
                10010,
                keys.exponent.clone(),
                keys.modulus.clone(),
                rules.take().expect("a playing bench's rules"),
                None,
            )))
        } else {
            None
        };
        let admin = load.add(&format!("{PREFIX}admin"), admin_home[0], admin_home[1], -1);
        let starter = |i: i32| {
            let r = &rows[i as usize];
            if sampled.contains(&i) {
                load.add(&persist_accounts::name(i), r.x, r.y, i64::from(i));
            } else {
                let pop = pop.as_ref().expect("a playing bench's population");
                pop.add(Client::new(
                    pop,
                    &persist_accounts::name(i),
                    i,
                    plans[i as usize].clone(),
                    r.max_level.clone(),
                    i64::from(i),
                ));
            }
        };
        let online = || load.online() + pop.as_ref().map_or(0, |p| p.online() as i32);
        self.start_sampler()?;
        self.mark("idle", |_| {
            sleep_ms(20_000);
            Ok(())
        })?;
        for step in &steps {
            if bench::cgroup_memory() > parse_long(get_opt(&opts, "memory-limit", "29000000000"), 10)? {
                log(&format!("memory {} past the limit: stopping before {step}", bench::cgroup_memory()));
                break;
            }
            match step.as_str() {
                "ramp" => self.mark("ramp", |_| {
                    let start = nano_time();
                    for i in 0..players {
                        starter(i);
                        let wait = (start + (f64::from(i + 1) * 1e9 / rate) as i64 - nano_time()) / 1_000_000;
                        if wait > 0 {
                            sleep_ms(wait);
                        }
                    }
                    await_online(&online, players + 1, 600);
                    Ok(())
                })?,
                "storm" => self.mark("storm", |_| {
                    for i in 0..players {
                        starter(i);
                    }
                    await_online(&online, players + 1, 1200);
                    Ok(())
                })?,
                "window" => {
                    self.mark("settle", |_| {
                        sleep_ms(settle * 1000);
                        Ok(())
                    })?;
                    self.mark("window", |b| b.churn(&load, window, churn))?;
                }
                "shutdown" => self.mark("shutdown", |b| b.shutdown(&admin))?,
                _ => return fail(format!("phase {step}")),
            }
            log(&format!(
                "{step}: {} online; sampled logins {}, refused {}, unanswered {}, disconnects {}, errors {}, memory {}, {}",
                online(),
                load.logins.lock().expect("logins").len(),
                jformat::map(load.refusals()),
                load.unanswered.load(Ordering::SeqCst),
                load.disconnects.load(Ordering::SeqCst),
                load.errors.load(Ordering::SeqCst),
                bench::cgroup_memory(),
                load_average()
            ));
            if let Some(pop) = &pop {
                let logins = pop.logins.load(Ordering::SeqCst);
                log(&format!(
                    "  players: logins {} ({} ms mean, {} ms max), refused {}, unanswered {}, disconnects {}, errors {}",
                    logins,
                    if logins == 0 { 0 } else { pop.login_nanos.load(Ordering::SeqCst) / logins / 1_000_000 },
                    pop.login_max_nanos.load(Ordering::SeqCst) / 1_000_000,
                    jformat::map(pop.refusals()),
                    pop.unanswered.load(Ordering::SeqCst),
                    pop.disconnects.load(Ordering::SeqCst),
                    pop.errors.load(Ordering::SeqCst)
                ));
            }
        }
        self.sampling.store(false, Ordering::SeqCst);
        if let Some(pop) = &pop {
            let mut a = String::new();
            for (k, v) in pop.actions() {
                a.push_str(&format!("{k}\t{v}\n"));
            }
            a.push_str("\nmessages\n");
            for (k, v) in pop.top_messages(40) {
                a.push_str(&format!("{v}\t{k}\n"));
            }
            std::fs::write(self.out.join("actions.txt"), a)?;
        }
        let lines: Vec<String> =
            load.logins.lock().expect("logins").iter().map(|l| format!("{}\t{}", l[0], l[1])).collect();
        write_lines(&self.out.join("logins.tsv"), &lines)?;
        let late: Vec<String> =
            load.timeouts.lock().expect("timeouts").iter().map(|l| format!("{}\t{}", l[0], l[1])).collect();
        write_lines(&self.out.join("timeouts.tsv"), &late)?;
        let mut w: Vec<String> = self.waits.lock().expect("waits").iter().map(|(k, v)| format!("{k}\t{v}")).collect();
        w.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        write_lines(&self.out.join("waits.tsv"), &w)?;
        load.abandon();
        if let Some(pop) = &pop {
            pop.stop(1000);
        }
        Ok(())
    }

    /// A stretch: its wall-clock span, the database's counters, the processes' CPU and I/O before and after.
    fn mark(&mut self, name: &str, step: impl FnOnce(&mut PersistBench) -> Res<()>) -> Res<()> {
        let from = now_millis();
        let s = self.snapshot()?;
        put(&mut self.snapshots, format!("{name}.from"), s);
        step(self)?;
        let to = now_millis();
        if name != "shutdown" {
            let s = self.snapshot()?;
            put(&mut self.snapshots, format!("{name}.to"), s);
        }
        self.phases.push(format!("{name}\t{from}\t{to}"));
        write_lines(&self.out.join("phases.tsv"), &self.phases)?;
        let mut lines = Vec::new();
        for (k, m) in &self.snapshots {
            for (key, v) in m {
                lines.push(format!("{k}\t{}\t{v}", key.0));
            }
        }
        write_lines(&self.out.join("db-snapshots.tsv"), &lines)
    }

    fn churn(&mut self, load: &PersistLoad, seconds: i64, per_second: f64) -> Res<()> {
        if self.kind == "deployment" {
            crate::seed::connect(self.pg_url.as_deref().expect("a deployment's Postgres"), "postgres")?
                .query("SELECT pg_stat_statements_reset()", &[])?;
        }
        let mut r = SplittableRandom::new(7);
        let end = now_millis() + seconds * 1000;
        let mut next = now_millis();
        while now_millis() < end {
            if per_second > 0.0 && now_millis() >= next {
                load.relog_random(&mut r);
                next += (1000.0 / per_second) as i64;
            }
            sleep_ms(50);
        }
        if self.kind == "deployment" {
            let mut lines = Vec::new();
            let mut c = crate::seed::connect(self.pg_url.as_deref().expect("a deployment's Postgres"), "postgres")?;
            for rs in c.query(
                "SELECT calls, total_exec_time, rows, wal_bytes, shared_blks_hit, shared_blks_read, shared_blks_dirtied, \
                 shared_blks_written, regexp_replace(query, '\\s+', ' ', 'g') FROM pg_stat_statements ORDER BY total_exec_time DESC \
                 LIMIT 60",
                &[],
            )? {
                lines.push(format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    get::long(&rs, 1)?,
                    fastrsc_java::decimal::double_to_string(get::double(&rs, 2)?),
                    get::long(&rs, 3)?,
                    get::long(&rs, 4)?,
                    get::long(&rs, 5)?,
                    get::long(&rs, 6)?,
                    get::long(&rs, 7)?,
                    get::long(&rs, 8)?,
                    get::opt_string(&rs, 9)?.unwrap_or_else(|| "null".into())
                ));
            }
            write_lines(&self.out.join("statements.tsv"), &lines)?;
        }
        Ok(())
    }

    /// The server's stop with everyone online, then the database's counters every 250 ms until it exits: the
    /// reference's `::shutdown 30` (its shortest, Admins.java:877-889; upstream has no shutdown hook, so a SIGTERM
    /// saves no one), fastrsc's SIGTERM, which its shutdown hook answers with everyone's final save.
    fn shutdown(&mut self, admin: &Player) -> Res<()> {
        let mut series: Vec<String> = Vec::new();
        let t0 = now_millis();
        if self.kind == "reference" {
            *admin.command.lock().expect("command") = Some("shutdown 30".into());
        } else {
            servers::terminate(self.server().process.id());
        }
        let mut exited: i64 = -1;
        let deadline = t0 + 600_000;
        while now_millis() < deadline {
            let s = self.snapshot()?;
            series.push(format!(
                "{}\t{}\t{}\t{}",
                now_millis() - t0,
                or0(&s, "commits"),
                or0(&s, "db.cpu"),
                or0(&s, "db.write_bytes")
            ));
            if exited < 0 && !self.server().alive() {
                exited = now_millis();
            }
            if exited > 0 && now_millis() - exited > 5000 {
                break;
            }
            sleep_ms(250);
        }
        series.insert(0, format!("exited\t{}", if exited < 0 { -1 } else { exited - t0 }));
        if self.kind == "deployment" {
            let mut c = crate::seed::connect(self.pg_url.as_deref().expect("a deployment's Postgres"), "postgres")?;
            let rs = c.query(
                &format!(
                    "SELECT count(*), extract(epoch FROM max(saved_at)) * 1000 FROM characters WHERE saved_at >= to_timestamp({})",
                    fastrsc_java::decimal::double_to_string(t0 as f64 / 1000.0)
                ),
                &[],
            )?;
            let n = get::long(&rs[0], 1)?;
            series.insert(
                0,
                format!("saved_after\t{n}\t{}", if n == 0 { -1 } else { get::double(&rs[0], 2)? as i64 - t0 }),
            );
        }
        write_lines(&self.out.join("shutdown.tsv"), &series)?;
        let s = self.snapshot()?;
        put(&mut self.snapshots, "shutdown.to".into(), s);
        Ok(())
    }

    /// The database's own counters (all numeric), its processes' CPU ticks and bytes written, and the server's CPU.
    fn snapshot(&mut self) -> Res<Snapshot> {
        let mut m = Snapshot::new();
        m.insert(key("wall"), now_millis());
        if let Some(my) = &self.mariadb {
            for (k, v) in my.status()? {
                m.insert(key(&format!("my.{k}")), v);
            }
            let commits = or0(&m, "my.Com_commit");
            m.insert(key("commits"), commits);
        } else if self.pg.is_some() {
            let mut c = crate::seed::connect(self.pg_url.as_deref().expect("a deployment's Postgres"), "postgres")?;
            numeric(&mut c, "SELECT * FROM pg_stat_database WHERE datname = 'postgres'", "pg.db.", &mut m, None)?;
            numeric(&mut c, "SELECT * FROM pg_stat_wal", "pg.wal.", &mut m, None)?;
            numeric(&mut c, "SELECT * FROM pg_stat_io", "pg.io.", &mut m, Some("object"))?;
            numeric(&mut c, "SELECT * FROM pg_stat_user_tables", "pg.t.", &mut m, Some("relname"))?;
            numeric(&mut c, "SELECT * FROM pg_stat_checkpointer", "pg.ckpt.", &mut m, None)?;
            let commits = or0(&m, "pg.db.xact_commit");
            m.insert(key("commits"), commits);
        }
        let mut apps: HashMap<i64, String> = HashMap::new();
        if self.pg.is_some() {
            let mut c = crate::seed::connect(self.pg_url.as_deref().expect("a deployment's Postgres"), "postgres")?;
            for rs in
                c.query("SELECT pid, coalesce(nullif(application_name, ''), backend_type) FROM pg_stat_activity", &[])?
            {
                apps.insert(get::long(&rs, 1)?, fastrsc_java::regex::replace_all(&get::string(&rs, 2)?, "\\d+", "N")?);
            }
        }
        let cpu_io = self.db_cpu_io(&mut m, &apps);
        m.insert(key("db.cpu"), cpu_io[0]);
        m.insert(key("db.write_bytes"), cpu_io[1]);
        m.insert(key("db.read_bytes"), cpu_io[2]);
        if let Some(s) = self.server.as_mut()
            && s.alive()
        {
            let pid = s.pid();
            m.insert(key("server.cpu"), cpu_ticks(pid, false));
            m.insert(key("server.rss_kb"), bench::rss_kb(pid));
        }
        Ok(m)
    }

    /// The database's wait states every 200 ms: Postgres's client backends by state and wait event (lock, I/O, WAL),
    /// MariaDB's connections by command and state; counted into `waits.tsv`.
    fn start_sampler(&mut self) -> Res<()> {
        self.sampling.store(true, Ordering::SeqCst);
        let source = match (&self.pg_url, &self.mariadb) {
            (Some(url), _) => Sampled::Postgres(url.clone()),
            (None, Some(m)) => Sampled::Mariadb(m.connect("")),
            (None, None) => return fail("no database to sample"),
        };
        let sampling = self.sampling.clone();
        let waits = self.waits.clone();
        std::thread::Builder::new()
            .name("db sampler".into())
            .spawn(move || {
                if let Err(e) = sample(source, &sampling, &waits) {
                    log(&format!("sampler: {e}"));
                }
            })
            .expect("a sampler thread");
        Ok(())
    }

    fn db_pid(&self) -> i64 {
        if let Some(m) = &self.mariadb {
            return m.pid();
        }
        self.pg.as_ref().and_then(|pg| pg.postmaster().ok()).unwrap_or(-1)
    }

    /// CPU ticks (exited children's too), bytes written and read, of the database's processes; each process's bytes
    /// written into `m` by its title too.
    fn db_cpu_io(&self, m: &mut Snapshot, apps: &HashMap<i64, String>) -> [i64; 3] {
        let pid = self.db_pid();
        if pid < 0 {
            return [0; 3];
        }
        let cpu = cpu_ticks(pid, true);
        let mut w = 0;
        let mut r = 0;
        for p in servers::tree(pid) {
            let Ok(cmdline) = std::fs::read_to_string(format!("/proc/{p}/cmdline")) else {
                continue;
            };
            let title = fastrsc_java::string::trim(&cmdline.replace('\0', " ")).to_string();
            let title = if apps.contains_key(&p) && title.contains("127.0.0.1(") {
                format!("client {}", apps[&p])
            } else if title.contains("127.0.0.1(") {
                "client backend".into()
            } else if let Some(t) = title.strip_prefix("postgres: ") {
                t.to_string()
            } else if title.contains("mariadbd") {
                "mariadbd".into()
            } else if title.contains("postgres") {
                "postmaster".into()
            } else {
                title
            };
            let Ok(io) = std::fs::read_to_string(format!("/proc/{p}/io")) else {
                continue;
            };
            for l in fastrsc_java::string::lines(&io) {
                if let Some(v) = l.strip_prefix("write_bytes:") {
                    let Ok(v) = parse_long(fastrsc_java::string::trim(v), 10) else {
                        break;
                    };
                    w += v;
                    *m.entry(key(&format!("proc.{title}.write_bytes"))).or_insert(0) += v;
                } else if let Some(v) = l.strip_prefix("read_bytes:") {
                    let Ok(v) = parse_long(fastrsc_java::string::trim(v), 10) else {
                        break;
                    };
                    r += v;
                }
            }
        }
        [cpu, w, r]
    }

    fn await_port(&mut self, seconds: i64) -> Res<()> {
        let deadline = nano_time() + seconds * 1_000_000_000;
        let addr = SocketAddr::from(([127, 0, 0, 1], port16(self.port)?));
        while nano_time() < deadline {
            let server = self.server();
            if !server.alive() {
                return fail(format!("the server exited with {}", server.exit_value()));
            }
            match TcpStream::connect_timeout(&addr, Duration::from_millis(500)) {
                Ok(_) => return Ok(()),
                Err(_) => sleep_ms(500),
            }
        }
        fail(format!("the server never listened on {}", self.port))
    }

    fn close(&mut self) {
        self.sampling.store(false, Ordering::SeqCst);
        if let Some(s) = self.server.as_mut()
            && s.alive()
        {
            servers::terminate(s.process.id());
            let deadline = Instant::now() + Duration::from_secs(300);
            loop {
                match s.process.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                    _ => {
                        let _ = s.process.kill();
                        let _ = s.process.wait();
                        break;
                    }
                }
            }
        }
        if let Some(mut m) = self.mariadb.take() {
            m.close();
        }
        if let Some(mut pg) = self.pg.take() {
            pg.close();
        }
    }
}

fn await_online(online: &impl Fn() -> i32, target: i32, seconds: i64) {
    let deadline = nano_time() + seconds * 1_000_000_000;
    while f64::from(online()) < f64::from(target) * 0.99 && nano_time() < deadline {
        sleep_ms(500);
    }
}

/// Sums each numeric column, keyed by `prefix`, the row's `by` column when given, and the column. Numeric as pgjdbc
/// types them: `int2`, `int4`, `int8` and `oid` (BIGINT), `numeric`, `float4` (REAL) and `float8` (DOUBLE, in
/// thousandths).
fn numeric(c: &mut Conn, sql: &str, prefix: &str, m: &mut Snapshot, by: Option<&str>) -> Res<()> {
    for rs in c.query(sql, &[])? {
        let row_key = match by {
            None => prefix.to_string(),
            Some(b) => {
                let at = rs
                    .columns()
                    .iter()
                    .position(|c| c.name() == b)
                    .ok_or_else(|| Error(format!("The column name {b} was not found in this ResultSet.")))?;
                format!("{prefix}{}.", get::opt_string(&rs, at + 1)?.unwrap_or_else(|| "null".into()))
            }
        };
        for (i, column) in rs.columns().iter().enumerate() {
            let read = |e: &dyn std::fmt::Display| Error(format!("column {}: {e}", i + 1));
            let (v, double) = match column.type_().name() {
                "int2" | "int4" | "int8" => (get::opt_long(&rs, i + 1)?.map(|v| v as f64), false),
                "oid" => (rs.try_get::<_, Option<u32>>(i).map_err(|e| read(&e))?.map(f64::from), false),
                "numeric" => (if get::is_null(&rs, i + 1)? { None } else { Some(get::double(&rs, i + 1)?) }, false),
                "float4" => (rs.try_get::<_, Option<f32>>(i).map_err(|e| read(&e))?.map(f64::from), false),
                "float8" => (rs.try_get::<_, Option<f64>>(i).map_err(|e| read(&e))?, true),
                _ => continue,
            };
            if let Some(v) = v {
                *m.entry(key(&format!("{row_key}{}", column.name()))).or_insert(0) +=
                    round(v * if double { 1000.0 } else { 1.0 });
            }
        }
    }
    Ok(())
}

/// What the sampler reads: Postgres by its URL, MariaDB on a connection made for it.
enum Sampled {
    Postgres(String),
    Mariadb(Res<mysql::Conn>),
}

fn merge(waits: &Mutex<HashMap<String, i64>>, k: String) {
    *waits.lock().expect("waits").entry(k).or_insert(0) += 1;
}

fn sample(source: Sampled, sampling: &AtomicBool, waits: &Mutex<HashMap<String, i64>>) -> Res<()> {
    match source {
        Sampled::Postgres(url) => {
            let mut c = crate::seed::connect(&url, "postgres")?;
            while sampling.load(Ordering::SeqCst) {
                for rs in c.query(
                    "SELECT coalesce(state, '-') || ' ' || coalesce(wait_event_type, '-') || ':' || coalesce(wait_event, '-') FROM \
                     pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid() AND application_name NOT \
                     LIKE 'PostgreSQL JDBC%'",
                    &[],
                )? {
                    merge(waits, get::opt_string(&rs, 1)?.unwrap_or_else(|| "null".into()));
                }
                merge(waits, "samples".into());
                sleep_ms(200);
            }
        }
        Sampled::Mariadb(c) => {
            use mysql::prelude::Queryable;
            let mut c = c?;
            let text = |r: &mysql::Row, k: &str| r.get_opt::<Option<String>, _>(k).and_then(Result::ok).flatten();
            while sampling.load(Ordering::SeqCst) {
                let rows: Vec<mysql::Row> = c.query("SHOW PROCESSLIST")?;
                for r in &rows {
                    if !text(r, "Info")
                        .is_some_and(|i| fastrsc_java::string::equals_ignore_case("SHOW PROCESSLIST", &i))
                    {
                        merge(
                            waits,
                            format!(
                                "{} {}",
                                text(r, "Command").unwrap_or_else(|| "null".into()),
                                text(r, "State").unwrap_or_else(|| "null".into())
                            ),
                        );
                    }
                }
                merge(waits, "samples".into());
                sleep_ms(200);
            }
        }
    }
    Ok(())
}
