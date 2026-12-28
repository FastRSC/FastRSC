//! The hosted engine serving realms over their links (docs/hosted-engine.md §9): each realm's link connected and run,
//! each world it serves on a thread of its own, the worlds' bots in fleets on one pool of workers. A link is the
//! server's messages read and the engine's sent ([`Connection`]): a byte stream (a JVM's Unix socket, or a pipe), or
//! the server's own link handed the messages where the engine runs in the server's process. fastrsc-hosted runs it
//! on sockets; a deployment's process, on its worlds' links.
//!
//! Its settings ([`Settings`]) are fastrsc-hosted's flags ([`args_of`]) or a deployment's `hosted.*` keys
//! ([`Settings::of_properties`]).

/// What the run says goes to the standard error: the standard output may be the link (`--stdio`).
macro_rules! say {
    ($($t:tt)*) => { eprintln!($($t)*) };
}

mod pool;
#[cfg(all(test, unix))]
mod realms;
mod settings;

use crate::Realm;
use crate::data::Defs;
use crate::fleet::{Grid, MARGIN_NS, Report, Spec};
use crate::hosted::HostedWorld;
use crate::link::stream::Stream;
use crate::link::{Commands, END_NONE, FromServer, STATE_FAULTED, Tick, ToServer, Wanted, merge_commands, section};
use crate::memory;
use crate::sleepword::SleepWords;
use crate::users::Users;
use pool::{Did, FleetId, Job, Make, Opts, Over, Pool, ToWorker};
use std::collections::{BTreeMap, HashMap};
use std::hash::Hasher;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, RwLock, Weak};

/// A realm the process serves: its name, which its lines begin with, its JVM's socket, its walker and placement files,
/// and whether its defs are Kimchi's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RealmSettings {
    pub name: String,
    pub socket: Option<PathBuf>,
    pub nav: PathBuf,
    pub placement: PathBuf,
    pub kimchi: bool,
}

impl RealmSettings {
    /// `name:socket=<path>,nav=<dir>,placement=<file>[,kimchi]`, the socket left out where the link is not one.
    pub fn parse(v: &str) -> Result<RealmSettings, String> {
        let bad = |why: &str| format!("--realm {v}: {why}");
        let (name, rest) = v.split_once(':').ok_or_else(|| bad("<name>:<key>=<value>,… is wanted"))?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err(bad("a name of a-z, 0-9 and -"));
        }
        let mut r = RealmSettings { name: name.into(), ..RealmSettings::default() };
        let (mut nav, mut placement) = (None, None);
        for part in rest.split(',') {
            match part.split_once('=') {
                Some(("socket", p)) if r.socket.is_none() => r.socket = Some(p.into()),
                Some(("nav", p)) if nav.is_none() => nav = Some(PathBuf::from(p)),
                Some(("placement", p)) if placement.is_none() => placement = Some(PathBuf::from(p)),
                None if part == "kimchi" && !r.kimchi => r.kimchi = true,
                _ => return Err(bad(&format!("{part:?} is no key, or a key given twice"))),
            }
        }
        r.nav = nav.ok_or_else(|| bad("nav= is wanted"))?;
        r.placement = placement.ok_or_else(|| bad("placement= is wanted"))?;
        Ok(r)
    }
}

#[derive(Default)]
pub struct Settings {
    pub command: String,
    pub realms: Vec<RealmSettings>,
    pub tables: Option<PathBuf>,
    pub defs: Option<PathBuf>,
    pub stdio: bool,
    pub bots: Option<PathBuf>,
    pub world: Option<u16>,
    pub user: Option<String>,
    pub script: Option<PathBuf>,
    pub ticks: u32,
    pub threads: Option<usize>,
    pub stats: Option<PathBuf>,
    pub check_views: bool,
    pub reconnect: u64,
    pub sleepwords: Option<PathBuf>,
    /// The walker's module and its SHA-256 (hex), which the realms walk with in a sandbox in place of the walker
    /// linked in (`walker::wasm`).
    pub walker: Option<PathBuf>,
    pub walker_sha256: Option<String>,
    pub burst: Option<u64>,
    /// The engine's threads' nice: below the worlds' where they share a process.
    pub nice: i32,
    /// The defs read where `defs` is not given: those a build carries.
    pub defs_built_in: Option<&'static str>,
    /// A pack of files read as a folder: the paths under it are its files, the realms' and the walker's module.
    pub pack: Option<Arc<Pack>>,
}

/// Files read from one place as a folder at `at`: the walker's release asset (docs/self-hosted-bots.md §10), each of its
/// files by its path in it, `/` between folders.
pub struct Pack {
    pub at: PathBuf,
    pub read: PackRead,
}

/// A pack's file by its path in it.
pub type PackRead = Box<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// The file at `p`: the pack's, where it lies under the pack, else the file system's.
fn read_file(pack: Option<&Pack>, p: &Path) -> Result<Vec<u8>, String> {
    if let Some(k) = pack
        && let Ok(rel) = p.strip_prefix(&k.at)
    {
        let rel: Vec<_> = rel.iter().map(|c| c.to_string_lossy()).collect();
        return (k.read)(&rel.join("/")).map_err(|e| format!("{}: {e}", p.display()));
    }
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

pub fn need<T: Clone>(o: &Option<T>, n: &str) -> Result<T, String> {
    o.clone().ok_or(format!("{n} is wanted"))
}

pub fn args_of(mut a: impl Iterator<Item = String>) -> Result<Settings, String> {
    let mut r = Settings { command: a.next().ok_or("a command is wanted")?, ticks: 300, ..Settings::default() };
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} wants a value"));
        match k.as_str() {
            "--realm" => {
                let realm = RealmSettings::parse(&v()?)?;
                if r.realms.iter().any(|o| o.name == realm.name) {
                    return Err(format!("realm {} given twice", realm.name));
                }
                r.realms.push(realm);
            }
            "--tables" => r.tables = Some(PathBuf::from(v()?)),
            "--defs" => r.defs = Some(PathBuf::from(v()?)),
            "--stdio" => r.stdio = true,
            "--bots" => r.bots = Some(PathBuf::from(v()?)),
            "--world" => r.world = Some(v()?.parse().map_err(|_| "--world is a number")?),
            "--user" => r.user = Some(v()?),
            "--script" => r.script = Some(PathBuf::from(v()?)),
            "--ticks" => r.ticks = v()?.parse().map_err(|_| "--ticks is a number")?,
            "--threads" => r.threads = Some(v()?.parse().map_err(|_| "--threads is a number")?),
            "--stats" => r.stats = Some(PathBuf::from(v()?)),
            "--check-views" => r.check_views = true,
            "--reconnect" => r.reconnect = v()?.parse().map_err(|_| "--reconnect is a number of seconds")?,
            "--sleepwords" => r.sleepwords = Some(PathBuf::from(v()?)),
            "--walker" => r.walker = Some(PathBuf::from(v()?)),
            "--walker-sha256" => r.walker_sha256 = Some(v()?),
            "--burst" => r.burst = Some(v()?.parse().map_err(|_| "--burst is a number of ticks")?),
            "--nice" => r.nice = nice(&v()?).map_err(|e| format!("--nice: {e}"))?,
            _ => return Err(format!("unknown option {k}")),
        }
    }
    if r.realms.is_empty() {
        return Err("a --realm is wanted".into());
    }
    let one = r.stdio || r.bots.is_some() || r.script.is_some() || r.command == "check-feed";
    if one && r.realms.len() > 1 {
        return Err("--stdio, --bots, --script and check-feed take one realm".into());
    }
    for realm in &r.realms {
        let socket = !r.stdio && r.command == "run";
        if realm.socket.is_some() != socket {
            return Err(format!(
                "realm {}: {}",
                realm.name,
                if socket { "socket= is wanted" } else { "no socket= here" }
            ));
        }
    }
    Ok(r)
}

/// SIGTERM came, or a realm's run failed with no reconnecting: each world's bots are let go of at its next tick, and
/// the run ends.
pub static TERM: AtomicBool = AtomicBool::new(false);

/// The memory the loads freed handed back to the system: the walker's world takes about twice its size while it is
/// built.
fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: a plain C call of glibc's, which takes no pointer.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// The realms' data, in `--realm`'s order, loaded one after another and each once: realms whose files are the same
/// share one `Realm`, realms of the same defs one `Defs`. The defs are read first, before any walker: a `--defs` that
/// does not parse is this load's failure, at once. Each realm walks with the walker linked in (`native_walkers`) or,
/// given `--walker`, the walker's module (`wasm_walkers`). It lives as long as the process: every world's thread and
/// worker reads it.
pub fn load(a: &Settings) -> Result<Vec<&'static Realm<'static>>, String> {
    let read = |p: &Path| read_file(a.pack.as_deref(), p);
    let (src, defs_from) = match (&a.defs, a.defs_built_in) {
        (Some(p), _) => (String::from_utf8(read(p)?).map_err(|_| "--defs: not UTF-8")?, p.display().to_string()),
        (None, Some(d)) => (d.to_string(), "the defs built in".into()),
        (None, None) => return Err("--defs is wanted".into()),
    };
    let mut defs: [Option<Arc<Defs>>; 2] = [None, None];
    for r in &a.realms {
        if defs[r.kimchi as usize].is_none() {
            // Defs::load panics on a table it cannot read: the defs' failing, not the engine's.
            let d = std::panic::catch_unwind(|| Defs::load(&src, r.kimchi))
                .map_err(|p| format!("{defs_from}: {}", crate::fleet::panic_text(&p)))?;
            defs[r.kimchi as usize] = Some(Arc::new(d));
        }
    }
    let mut walkers = match &a.walker {
        Some(module) => wasm_walkers(a, module)?,
        None => native_walkers(a)?,
    };
    // The module's walker reads the labels and paid legs too.
    let files = if a.walker.is_some() { &WALKER_FILES[..] } else { &WALKER_FILES[..4] };
    let mut loaded: Vec<(u64, &'static str, &'static Realm<'static>)> = Vec::new();
    let mut out = Vec::new();
    for r in &a.realms {
        let t0 = std::time::Instant::now();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for f in files {
            let f = read(&r.nav.join(f))?;
            h.write_usize(f.len());
            h.write(&f);
        }
        let placement = read(&r.placement)?;
        h.write_usize(placement.len());
        h.write(&placement);
        h.write_u8(r.kimchi as u8);
        let key = h.finish();
        if let Some(&(_, of, realm)) = loaded.iter().find(|l| l.0 == key) {
            say!("{}: the data of {of}, its files the same", r.name);
            out.push(realm);
            continue;
        }
        let walk = walkers(r)?;
        let d = defs[r.kimchi as usize].clone().expect("each realm's defs, read first");
        let text = std::str::from_utf8(&placement).map_err(|_| format!("{}: not UTF-8", r.placement.display()))?;
        let place = crate::data::Placement::parse(text).map_err(|e| format!("{}: {e}", r.placement.display()))?;
        let realm: &'static Realm<'static> = Box::leak(Box::new(Realm::new(walk, d, place)));
        realm.warm();
        // Before the next realm's load: the process's peak is then one load's over the realms before it.
        give_back();
        let name: &'static str = Box::leak(r.name.clone().into_boxed_str());
        say!("{name}: realm {} in {:.1} s", realm.name(), t0.elapsed().as_secs_f64());
        loaded.push((key, name, realm));
        out.push(realm);
    }
    Ok(out)
}

/// The files of a realm's `nav` folder that its walker is made of: the first four the linked walker's, all the module's.
const WALKER_FILES: [&str; 6] = ["walk", "cut", "edges", "sites", "labels", "paid"];

/// Makes a realm's walker.
type Walkers = Box<dyn FnMut(&RealmSettings) -> Result<Box<dyn crate::walker::Walk>, String>>;

/// The walker linked in, each realm's world planning on its table (the script ruler's load,
/// `walk::hosted::hosted_world_table`), kept in `--tables`, its tiles' ends sharing those of the realm it is a map over
/// (`walk::hosted::ends_shared_with`). Those missing are baked there first, a realm at a time with nothing else loaded,
/// a realm another's ends share before that one: the process's peak is then one realm's bake, or every realm loaded.
#[cfg(feature = "native-walker")]
fn native_walkers(a: &Settings) -> Result<Walkers, String> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let tables = need(&a.tables, "--tables")?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    // A realm whose ends share none first: another's may share them.
    let mut order: Vec<&RealmSettings> = a.realms.iter().collect();
    order.sort_by_key(|r| walk::hosted::ends_shared_with(&r.name).is_some());
    for r in order {
        let nav = |f: &str| read(&r.nav.join(f));
        let (walk, cut, edges) = (nav("walk")?, nav("cut")?, nav("edges")?);
        let share = walk::hosted::ends_shared_with(&r.name);
        let kept = walk::hosted::table_files_kept(&walk, &cut, &edges, &tables, &r.name, share)
            .map_err(|e| format!("{}: {e}", r.nav.display()))?;
        if !kept {
            let t0 = std::time::Instant::now();
            say!("{}: baking its table planner's files in {}", r.name, tables.display());
            let world =
                walk::hosted::hosted_world_table(&walk, &cut, &edges, &nav("sites")?, &tables, &r.name, share, threads)
                    .map_err(|e| format!("{}: {e}", r.nav.display()))?;
            drop(world);
            give_back();
            say!("{}: baked in {:.1} s", r.name, t0.elapsed().as_secs_f64());
        }
    }
    Ok(Box::new(move |r| {
        let nav = |f: &str| read(&r.nav.join(f));
        let [walk, cut, edges, sites] = ["walk", "cut", "edges", "sites"].map(nav);
        let (walk, cut, edges, sites) = (walk?, cut?, edges?, sites?);
        let share = walk::hosted::ends_shared_with(&r.name);
        let world = walk::hosted::hosted_world_table(&walk, &cut, &edges, &sites, &tables, &r.name, share, threads)
            .map_err(|e| format!("{}: {e}", r.nav.display()))?;
        let world: &'static walk::World = Box::leak(Box::new(world));
        Ok(Box::new(crate::walker::native::Native::new(world)) as Box<dyn crate::walker::Walk>)
    }))
}

#[cfg(not(feature = "native-walker"))]
fn native_walkers(_: &Settings) -> Result<Walkers, String> {
    Err("this build has no walker linked in: --walker <walk.wasm> is wanted".into())
}

/// The walker's module, checked against `--walker-sha256`, each realm's world planning on its labels
/// (`walk_world_hosted_labels`, as the lab's page plans).
#[cfg(feature = "wasm-walker")]
fn wasm_walkers(a: &Settings, module: &Path) -> Result<Walkers, String> {
    let pack = a.pack.clone();
    let read = move |p: &Path| read_file(pack.as_deref(), p);
    let sha = need(&a.walker_sha256, "--walker-sha256")?;
    let module =
        crate::walker::wasm::Module::load(&read(module)?, &sha).map_err(|e| format!("{}: {e}", module.display()))?;
    Ok(Box::new(move |r| {
        let nav = |f: &str| read(&r.nav.join(f));
        let files = crate::walker::wasm::Files {
            walk: nav("walk")?,
            cut: nav("cut")?,
            edges: nav("edges")?,
            labels: nav("labels")?,
            paid: nav("paid")?,
            sites: nav("sites")?,
        };
        let w = crate::walker::wasm::Wasm::hosted(&module, files).map_err(|e| format!("{}: {e}", r.nav.display()))?;
        Ok(Box::new(w) as Box<dyn crate::walker::Walk>)
    }))
}

#[cfg(not(feature = "wasm-walker"))]
fn wasm_walkers(_: &Settings, _: &Path) -> Result<Walkers, String> {
    Err("this build runs no walker's module: leave --walker out".into())
}

/// The script at `path` compiled with the files it imports from its folder ([`compile_in`]).
#[cfg(feature = "socket")]
pub fn compile(path: &Path) -> Result<bot_lang::Program, String> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().map_or("script.ts".into(), |n| n.to_string_lossy().into_owned());
    compile_in(folder, &name)
}

/// The most files a folder's script compiles among, and their bytes: an account's (docs/hosted-engine.md §12.1).
#[cfg(feature = "socket")]
pub const FOLDER_FILES: usize = 256;
#[cfg(feature = "socket")]
pub const FOLDER_BYTES: usize = 2 << 20;

/// Script `entry` of `folder` (its path there, `/` between folders) compiled with the files it imports, as the website
/// compiles an account's (`bot_lang_compile::script`): every script of the folder ([`folder_files`]), each of the
/// current bot API.
#[cfg(feature = "socket")]
pub fn compile_in(folder: &Path, entry: &str) -> Result<bot_lang::Program, String> {
    let files = folder_files(folder)?;
    let entry = entry.replace('\\', "/");
    if !files.contains_key(&entry) {
        return Err(format!("{entry}: no such script in {}", folder.display()));
    }
    let out = compile_answer(files, &entry, Vec::new())?;
    let ir = bot_lang_compile::script::ir_of(&out, &entry)?;
    bot_lang::Program::load(&ir).map_err(|e| format!("{entry}: {e}"))
}

/// The scripts of `folder` a script compiles among, by their paths there (`/` between folders): every `.ts` file,
/// `node_modules` and dot folders left out, held to an account's [`FOLDER_FILES`] and [`FOLDER_BYTES`]. Declaration
/// files (`.d.ts`, the library's `bot.d.ts` and `defs/` among them) are left out too: no import reaches one, and the
/// compiler has the bot API's built in.
#[cfg(feature = "socket")]
pub fn folder_files(folder: &Path) -> Result<bot_lang_compile::Files, String> {
    let mut files = bot_lang_compile::Files::new();
    let mut bytes = 0;
    let mut todo = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        let read = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in read {
            let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = e.file_name().to_string_lossy().into_owned();
            let kind = e.file_type().map_err(|err| format!("{}: {err}", e.path().display()))?;
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if kind.is_dir() {
                todo.push((e.path(), format!("{prefix}{name}/")));
            } else if kind.is_file() && name.ends_with(".ts") && !name.ends_with(".d.ts") {
                let text = std::fs::read_to_string(e.path()).map_err(|err| format!("{}: {err}", e.path().display()))?;
                bytes += text.len();
                files.insert(format!("{prefix}{name}"), text);
                if files.len() > FOLDER_FILES || bytes > FOLDER_BYTES {
                    return Err(format!(
                        "{}: more than {FOLDER_FILES} scripts or {} MiB of them",
                        folder.display(),
                        FOLDER_BYTES >> 20
                    ));
                }
            }
        }
    }
    Ok(files)
}

/// `entry` of `files` compiled, each file `api` names migrated from that version first, on a stack as deep as the
/// website's compile has (a script's nesting is its writer's): `bot_lang_compile::script::answer`'s answer.
#[cfg(feature = "socket")]
pub fn compile_answer(
    files: bot_lang_compile::Files,
    entry: &str,
    api: Vec<(String, u32)>,
) -> Result<serde_json::Value, String> {
    let e = entry.to_owned();
    std::thread::Builder::new()
        .stack_size(COMPILE_STACK)
        .spawn(move || bot_lang_compile::script::answer(files, Some(e), api))
        .map_err(|e| format!("the compile's thread: {e}"))?
        .join()
        .map_err(|_| format!("{entry}: the compile failed"))
}

/// The stack a script compiles on: `bot-lang-compile`'s.
#[cfg(feature = "socket")]
const COMPILE_STACK: usize = 256 << 20;

/// The process's monotonic clock, in ns: the frames' coming and the deadlines are on it.
pub fn now_ns() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

/// A bot of the list, its seat's number the link's.
pub struct Listed {
    pub world: u16,
    pub seat: u32,
    pub spec: Spec,
}

/// Whether the bots are the worlds' own (BOTS), not a list's.
pub fn from_link(a: &Settings) -> bool {
    a.bots.is_none() && a.script.is_none()
}

/// What a world's thread is handed: a tick's frame as it came, the bots its world wants run, or a memory ask of a seat.
enum ToWorld {
    Tick(Box<Tick>, u64),
    Bots(Vec<Wanted>),
    Memory(Box<crate::link::MemoryAsk>),
}

/// What a link's reader and its worlds tell its thread.
enum Event {
    Frame(FromServer, u64),
    Lost(String),
    /// A world's join is done: its bots' seats are all gone, or its frames stopped. Whether it went well, and its bots
    /// not gone.
    Done(u16, u32, bool, Vec<Listed>),
}

/// What every realm's worlds share: the users' memory, the sleep words, the programs, the workers.
pub struct Shared {
    users: Arc<Users>,
    sleep_words: Option<Arc<SleepWords>>,
    programs: Programs,
    pool: Pool,
}

/// The programs the links brought (PROGRAM), by their IR's SHA-256, each loaded once in the process whatever worlds and
/// realms run it, and kept while a world holds it (until FORGET).
#[derive(Default)]
struct Programs {
    by: Mutex<HashMap<[u8; 32], Weak<bot_lang::Program>>>,
}

impl Programs {
    fn load(&self, sha256: [u8; 32], ir: &str) -> Result<Arc<bot_lang::Program>, String> {
        let held = |by: &HashMap<[u8; 32], Weak<bot_lang::Program>>| by.get(&sha256).and_then(Weak::upgrade);
        if let Some(p) = held(&self.by.lock().unwrap_or_else(|e| e.into_inner())) {
            return Ok(p);
        }
        // A load that panics is the program's not loading, not the world's thread ending.
        let loaded = std::panic::catch_unwind(|| bot_lang::Program::load(ir))
            .map_err(|p| format!("engine error: {}", crate::fleet::panic_text(&p)))?;
        let p = Arc::new(loaded.map_err(|e| e.to_string())?);
        let mut by = self.by.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(q) = held(&by) {
            return Ok(q);
        }
        by.retain(|_, w| w.strong_count() > 0);
        by.insert(sha256, Arc::downgrade(&p));
        Ok(p)
    }
}

pub fn run(a: &Settings, bots: Vec<Listed>) -> Result<(), String> {
    if bots.is_empty() && !from_link(a) {
        return Err("no bots".into());
    }
    let realms = load(a)?;
    let shared = shared(a)?;
    say!("{} realms on {} workers; {} bots", realms.len(), shared.pool.len(), bots.len());
    if a.stdio {
        let name: &'static str = Box::leak(a.realms[0].name.clone().into_boxed_str());
        let link = Stream::open(std::io::stdin(), std::io::stdout()).map_err(|e| e.to_string())?;
        let link = Connection::of_stream(link, std::io::stdout(), Box::new(|| {}));
        return match drive(a, name, link, bots, realms[0], &shared)? {
            Ended::Done => Ok(()),
            Ended::Lost(why, _) => Err(why),
        };
    }
    #[cfg(unix)]
    {
        let links: Vec<Box<dyn Connect>> = a
            .realms
            .iter()
            .map(|r| Box::new(Socket(r.socket.clone().expect("a socket"))) as Box<dyn Connect>)
            .collect();
        run_with(a, bots, &realms, &shared, links)
    }
    #[cfg(not(unix))]
    Err("no Unix socket here: --stdio".into())
}

/// What every realm's worlds share, made from `a`: the process's users' memory, the sleep words, the programs, and
/// the workers.
pub fn shared(a: &Settings) -> Result<Arc<Shared>, String> {
    let workers = a.threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    Ok(Arc::new(Shared {
        users: Arc::new(Users::for_process()),
        sleep_words: match &a.sleepwords {
            Some(p) => {
                let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                let w = SleepWords::parse(&text).map_err(|e| format!("{}: {e}", p.display()))?;
                say!("{}: {} sleep words", p.display(), w.len());
                Some(Arc::new(w))
            }
            None => None,
        },
        programs: Programs::default(),
        pool: Pool::new(workers, a.nice),
    }))
}

/// Each realm of `a`, `realms` its data in the same order, run over its link from `links`, each on a thread of its
/// own: one failing with no reconnecting, or panicking, ends the others as SIGTERM does ([`each_realm`]).
pub fn run_with(
    a: &Settings,
    bots: Vec<Listed>,
    realms: &[&'static Realm<'static>],
    shared: &Arc<Shared>,
    links: Vec<Box<dyn Connect>>,
) -> Result<(), String> {
    let mut bots = Some(bots);
    let mut runs: Vec<(String, Run<'_>)> = Vec::new();
    for ((r, &realm), link) in a.realms.iter().zip(realms).zip(links) {
        let bots = bots.take().unwrap_or_default();
        let name: &'static str = Box::leak(r.name.clone().into_boxed_str());
        runs.push((
            r.name.clone(),
            Box::new(move || {
                lower_priority(a.nice);
                link_loop(a, name, &*link, realm, bots, shared)
            }),
        ));
    }
    each_realm(runs, &|| TERM.store(true, Ordering::SeqCst))
}

/// Each realm of `a`, `realms` its data in the same order, run over its link from `links` on a thread of its own and
/// apart from the others ([`each_realm_apart`]): a run that fails, or panics, is its realm's alone, its link connected
/// again `again` later while the other realms' bots run on. Returns once SIGTERM has ended every run.
pub fn run_apart(
    a: &Settings,
    realms: &[&'static Realm<'static>],
    shared: &Arc<Shared>,
    links: Vec<Box<dyn Connect>>,
    again: std::time::Duration,
) {
    let mut runs: Vec<(String, Again<'_>)> = Vec::new();
    for ((r, &realm), link) in a.realms.iter().zip(realms).zip(links) {
        let name: &'static str = Box::leak(r.name.clone().into_boxed_str());
        runs.push((
            r.name.clone(),
            Box::new(move || {
                lower_priority(a.nice);
                link_loop(a, name, &*link, realm, Vec::new(), shared)
            }),
        ));
    }
    each_realm_apart(runs, again, &TERM);
}

/// A realm's run that may run again.
type Again<'a> = Box<dyn Fn() -> Result<(), String> + Send + Sync + 'a>;

/// Each of `runs` on a thread of its own, by its realm's name, until `stop`: one that ends is run again `again` later
/// (each second of the wait looking at `stop`), a failure or a panic logged with its realm's name, and no other run
/// touched by it.
fn each_realm_apart(runs: Vec<(String, Again<'_>)>, again: std::time::Duration, stop: &AtomicBool) {
    std::thread::scope(|s| {
        for (name, run) in runs {
            std::thread::Builder::new()
                .name(format!("{name} link loop"))
                .spawn_scoped(s, move || {
                    while !stop.load(Ordering::SeqCst) {
                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(&run)) {
                            Ok(Ok(())) if stop.load(Ordering::SeqCst) => return,
                            Ok(Ok(())) => {
                                say!("{name}: its link's run ended: connected again in {} s", again.as_secs())
                            }
                            Ok(Err(e)) => say!("{name}: {e}: its link connected again in {} s", again.as_secs()),
                            Err(panic) => say!(
                                "ALERT {name}: a panic in its link's loop ({}): its link connected again in {} s, the \
                                 other realms' bots running on",
                                crate::fleet::panic_text(&panic),
                                again.as_secs()
                            ),
                        }
                        let until = std::time::Instant::now() + again;
                        while !stop.load(Ordering::SeqCst) && std::time::Instant::now() < until {
                            std::thread::sleep(
                                until
                                    .saturating_duration_since(std::time::Instant::now())
                                    .min(std::time::Duration::from_secs(1)),
                            );
                        }
                    }
                })
                .expect("a realm's link loop thread");
        }
    });
}

/// A realm's run on a thread of its own.
type Run<'a> = Box<dyn FnOnce() -> Result<(), String> + Send + 'a>;

/// Each of `runs` on a thread of its own, by its realm's name: the first to fail, or to panic, has `stop` called so
/// that the others end, and its failure is the outcome once every one has. A run that panicked panics again here once
/// the others have ended, rather than its realm's bots standing still while the others run on.
fn each_realm(runs: Vec<(String, Run<'_>)>, stop: &(dyn Fn() + Sync)) -> Result<(), String> {
    let (ends, ended) = channel::<(String, Result<(), String>)>();
    std::thread::scope(|s| {
        for (name, run) in runs {
            let ends = ends.clone();
            s.spawn(move || match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
                Ok(r) => {
                    let _ = ends.send((name, r));
                }
                Err(panic) => {
                    let _ = ends.send((name, Err("a panic in its link's loop".to_string())));
                    std::panic::resume_unwind(panic)
                }
            });
        }
        drop(ends);
        let mut first = None;
        for (name, r) in ended {
            if let Err(e) = r {
                stop();
                first.get_or_insert(format!("{name}: {e}"));
            }
        }
        first.map_or(Ok(()), Err)
    })
}

/// A link to a realm's worlds as the engine uses it: the server's messages read, waiting for each; the engine's sent,
/// in order; and the link let go of, which ends the reading.
pub struct Connection {
    pub read: Box<dyn FnMut() -> Result<FromServer, String> + Send>,
    pub send: Box<dyn FnMut(ToServer) -> Result<(), String> + Send>,
    pub close: Box<dyn FnOnce() + Send>,
}

impl Connection {
    /// The link on a byte stream, `link` read and its writing `to`, `close` letting go of both.
    pub fn of_stream<R: Read + Send + 'static, L: Write + Send + 'static, W: Write + Send + 'static>(
        mut link: Stream<R, L>,
        mut to: W,
        close: Box<dyn FnOnce() + Send>,
    ) -> Connection {
        let mut out = Vec::new();
        let mut writer = link.take_writer();
        Connection {
            read: Box::new(move || link.read().map_err(|e| e.to_string())),
            send: Box::new(move |m| {
                out.clear();
                writer.write(&m, &mut out);
                to.write_all(&out).and_then(|()| to.flush()).map_err(|e| format!("the link's writing: {e}"))
            }),
            close,
        }
    }
}

/// Lets go of a link when dropped.
struct Closing(Option<Box<dyn FnOnce() + Send>>);

impl Drop for Closing {
    fn drop(&mut self) {
        if let Some(c) = self.0.take() {
            c();
        }
    }
}

/// Where a realm's link comes from: connected, its HELLO sent, as often as it is lost.
pub trait Connect: Send + Sync {
    /// The link; tried again for up to `for_s` seconds while the server does not answer.
    fn connect(&self, for_s: u64) -> Result<Connection, String>;
}

/// A realm's link on its JVM's Unix socket.
#[cfg(unix)]
struct Socket(PathBuf);

#[cfg(unix)]
impl Connect for Socket {
    fn connect(&self, for_s: u64) -> Result<Connection, String> {
        let s = connect(&self.0, for_s)?;
        let clone = |s: &std::os::unix::net::UnixStream| s.try_clone().map_err(|e| e.to_string());
        let link = Stream::open(clone(&s)?, clone(&s)?).map_err(|e| e.to_string())?;
        // The link's reader stops, and the JVM sees the link go.
        let ended = clone(&s)?;
        Ok(Connection::of_stream(link, s, Box::new(move || drop(ended.shutdown(std::net::Shutdown::Both)))))
    }
}

/// Realm `name`'s link from `link`: connected, run, and connected again as `--reconnect` has it.
fn link_loop(
    a: &Settings,
    name: &'static str,
    link: &dyn Connect,
    realm: &'static Realm<'static>,
    mut bots: Vec<Listed>,
    shared: &Arc<Shared>,
) -> Result<(), String> {
    loop {
        let ended = drive(a, name, link.connect(a.reconnect)?, bots, realm, shared);
        match ended {
            Ok(Ended::Done) => return Ok(()),
            Ok(Ended::Lost(why, left)) if a.reconnect > 0 && (!left.is_empty() || from_link(a)) => {
                say!("{name}: the link is lost ({why}): {} bots to open again once it is back", left.len());
                // The worlds' own bots come again with the WELCOME (BOTS), each opened again by its token.
                bots = if from_link(a) { Vec::new() } else { left };
            }
            Ok(Ended::Lost(why, _)) => return Err(why),
            Err(e) if a.reconnect > 0 && from_link(a) && !TERM.load(Ordering::SeqCst) => {
                say!("{name}: {e}: the link let go of, to be connected again in 10 s");
                for _ in 0..10 {
                    if TERM.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                bots = Vec::new();
            }
            Err(e) => return Err(e),
        }
    }
}

/// The JVM's socket at `path`, tried again each second for up to `for_s` seconds while it does not answer.
#[cfg(unix)]
fn connect(path: &Path, for_s: u64) -> Result<std::os::unix::net::UnixStream, String> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(for_s);
    loop {
        match std::os::unix::net::UnixStream::connect(path) {
            Ok(s) => return Ok(s),
            Err(e) if std::time::Instant::now() >= until || TERM.load(Ordering::SeqCst) => {
                return Err(format!("{}: {e}", path.display()));
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_secs(1)),
        }
    }
}

/// The answer to a MEMORY ask of a store not held.
fn not_held(ask: u32) -> ToServer {
    ToServer::MemoryAnswer(Box::new(memory::not_held(ask)))
}

/// `v` as a nice: 0 to 19.
fn nice(v: &str) -> Result<i32, String> {
    match v.parse() {
        Ok(n) if (0..=19).contains(&n) => Ok(n),
        _ => Err(format!("{v}: a nice of 0 to 19 is wanted")),
    }
}

/// The calling thread's nice raised to `nice`, below the threads of the process left at 0: the worlds' ticks, where
/// the engine shares their process, take the CPU first. Nothing for 0.
pub fn lower_priority(nice: i32) {
    #[cfg(target_os = "linux")]
    if nice != 0 {
        unsafe extern "C" {
            fn setpriority(which: i32, who: u32, prio: i32) -> i32;
            fn gettid() -> i32;
        }
        const PRIO_PROCESS: i32 = 0;
        // SAFETY: plain C calls of glibc's, which take no pointer: Linux's setpriority of a thread id sets that
        // thread's nice alone.
        let r = unsafe { setpriority(PRIO_PROCESS, gettid() as u32, nice) };
        if r != 0 {
            say!("a thread's nice of {nice} not set: {}", std::io::Error::last_os_error());
        }
    }
}

/// How a run on a link ended: every bot gone, or the link lost with the bots not gone yet.
enum Ended {
    Done,
    Lost(String, Vec<Listed>),
}

/// Runs realm `name`'s bots over its link: its messages read on a thread of their own, sent on another, each world's
/// on its own, its bots on the workers.
fn drive(
    a: &Settings,
    name: &'static str,
    link: Connection,
    bots: Vec<Listed>,
    realm: &'static Realm<'static>,
    shared: &Arc<Shared>,
) -> Result<Ended, String> {
    let Connection { read: mut read_link, send: mut to, close } = link;
    // However the run ends, the link is let go of once it has: its reader stops.
    let _close = Closing(Some(close));
    let stepped = a.stdio;
    let (events, events_in) = channel::<Event>();
    let (frames, frames_in) = channel::<ToServer>();
    let lost = events.clone();
    let nice = a.nice;
    std::thread::Builder::new()
        .name(format!("{name} link writer"))
        .spawn(move || {
            lower_priority(nice);
            for f in frames_in {
                if let Err(e) = to(f) {
                    let _ = lost.send(Event::Lost(e));
                    return;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let welcome = read_link()?;
    let FromServer::Welcome { protocol, worlds: served } = welcome else {
        return Err(format!("the link began with {welcome:?}, not WELCOME"));
    };
    say!("{name}: welcome: protocol {protocol}, worlds {served:?}");
    let mut by_world: BTreeMap<u16, Vec<Listed>> = BTreeMap::new();
    for b in bots {
        by_world.entry(b.world).or_default().push(b);
    }
    if from_link(a) {
        for &(w, _, _) in &served {
            by_world.entry(w).or_default();
        }
    }
    // Each world's join's thread, which ends once its sender goes: the link lost, or the world gone from it (LEFT). Its
    // frames carry its join: the server lets go of those of a join it left, so a world that leaves and joins again
    // takes no command of its earlier join's bots, and the server's frames, in order on the link, go to the thread of
    // the join they came under.
    let world_events = events.clone();
    let spawn = |w: u16, tick_ms: u32, join: u32, bots: Vec<Listed>| -> Result<(u32, Sender<ToWorld>), String> {
        let (tx, rx) = channel();
        let (events, frames, opts, shared) =
            (world_events.clone(), frames.clone(), Opts::of(a, name, tick_ms, shared), shared.clone());
        std::thread::Builder::new()
            .name(format!("{name} world {w}"))
            // Its world's programs are loaded on it.
            .stack_size(bot_lang::api::TICK_STACK)
            .spawn(move || {
                lower_priority(nice);
                let (ok, left) = world_thread(w, join, realm, bots, opts, &shared, rx, frames).unwrap_or_else(|e| {
                    say!("{name} world {w}: {e}");
                    (false, Vec::new())
                });
                let _ = events.send(Event::Done(w, join, ok, left));
            })
            .map_err(|e| e.to_string())?;
        Ok((join, tx))
    };
    // Each world's join, as the WELCOME and the JOINEDs gave them.
    let mut joins: HashMap<u16, u32> = served.iter().map(|&(w, _, j)| (w, j)).collect();
    let mut worlds: HashMap<u16, (u32, Sender<ToWorld>)> = HashMap::new();
    for (w, bots) in by_world {
        let Some(&(_, tick_ms, join)) = served.iter().find(|s| s.0 == w) else {
            return Err(format!("world {w} is not served on this link"));
        };
        worlds.insert(w, spawn(w, tick_ms, join, bots)?);
    }
    if stepped {
        frames.send(Commands::new(served[0].0, served[0].2).take_any()).map_err(|e| e.to_string())?;
    }
    std::thread::Builder::new()
        .name(format!("{name} link reader"))
        .spawn(move || {
            lower_priority(nice);
            loop {
                match read_link() {
                    Ok(f) => {
                        if events.send(Event::Frame(f, now_ns())).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = events.send(Event::Lost(e.to_string()));
                        return;
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let (mut left, mut ok) = (worlds.len(), true);
    let (mut lost, mut again) = (None::<String>, Vec::new());
    // The worlds' joins that left the link, whose threads' ends are no run's failure.
    let mut gone: std::collections::HashSet<(u16, u32)> = std::collections::HashSet::new();
    // The worlds' own bots run until SIGTERM, on whichever worlds the link serves then, none for a while maybe.
    let open_ended = from_link(a);
    loop {
        let e = match events_in.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(e) => e,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if left == 0 && TERM.load(Ordering::SeqCst) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match e {
            Event::Frame(FromServer::Tick(t), at) => match worlds.get(&t.world) {
                Some((_, w)) => {
                    let _ = w.send(ToWorld::Tick(t, at));
                }
                // A stepping host waits for a frame a tick of every world it serves.
                None if stepped && lost.is_none() => {
                    let join =
                        *joins.get(&t.world).ok_or_else(|| format!("the server: a TICK of world {}", t.world))?;
                    frames.send(Commands::new(t.world, join).take_any()).map_err(|e| e.to_string())?
                }
                None => {}
            },
            Event::Frame(FromServer::Bots { world, bots }, _) => {
                if let Some((_, w)) = worlds.get(&world) {
                    let _ = w.send(ToWorld::Bots(bots));
                }
            }
            Event::Frame(FromServer::Joined { world, tick_ms, join }, _) => {
                if worlds.contains_key(&world) || joins.get(&world).is_some_and(|&j| j >= join) {
                    return Err(format!("the server: world {world} joined the link again as join {join}"));
                }
                joins.insert(world, join);
                say!("{name}: world {world} joined the link ({tick_ms} ms ticks, join {join})");
                if open_ended && lost.is_none() {
                    worlds.insert(world, spawn(world, tick_ms, join, Vec::new())?);
                    left += 1;
                }
            }
            Event::Frame(FromServer::Left { world }, _) => {
                say!("{name}: world {world} left the link");
                if let Some((join, _)) = worlds.remove(&world) {
                    gone.insert((world, join));
                }
            }
            Event::Frame(FromServer::Memory(a), _) => {
                if a.seat == 0 {
                    // A store no seat holds: the user's at the process's keeper where a fleet of any realm holds the
                    // user, else as its row holds it, answered off the worlds' threads.
                    let (frames, users) = (frames.clone(), shared.users.clone());
                    std::thread::Builder::new()
                        .name(format!("{name} memory ask {}", a.ask))
                        .spawn(move || {
                            let answer = memory::answer_unseated(&a, &users);
                            let _ = frames.send(ToServer::MemoryAnswer(Box::new(answer)));
                        })
                        .map_err(|e| e.to_string())?;
                } else if let Some((_, w)) = worlds.get(&a.world) {
                    let _ = w.send(ToWorld::Memory(a));
                } else {
                    frames.send(not_held(a.ask)).map_err(|e| e.to_string())?;
                }
            }
            Event::Frame(FromServer::Error(e), _) => return Err(format!("the server: {e}")),
            Event::Frame(f, _) => return Err(format!("the server sent {f:?} after WELCOME")),
            Event::Lost(e) => {
                // Each world's thread is told no more frames come, and hands back its bots not gone.
                lost.get_or_insert(e);
                worlds.clear();
                if left == 0 {
                    break;
                }
            }
            Event::Done(w, join, good, bots) => {
                if gone.remove(&(w, join)) {
                    say!("{name} world {w}: its bots ended with it");
                } else {
                    if worlds.get(&w).is_some_and(|(j, _)| *j == join) {
                        worlds.remove(&w);
                    }
                    ok &= good;
                    again.extend(bots);
                    // A world of the link's own bots ends only with the link, a LEFT or a SIGTERM: one that ended
                    // otherwise failed, and the run ends with it.
                    if open_ended && lost.is_none() && !TERM.load(Ordering::SeqCst) {
                        ok = false;
                        worlds.clear();
                    }
                }
                left -= 1;
                if left == 0 && (!open_ended || !ok || lost.is_some() || TERM.load(Ordering::SeqCst)) {
                    break;
                }
            }
        }
    }
    // Every frame made written before the run ends: a SIGTERM's DETACHes and memory last of all. The writer ends once
    // the worlds' fleets, which hold the link's frames too, are gone.
    drop(frames);
    match lost {
        Some(why) => Ok(Ended::Lost(why, again)),
        None if ok => Ok(Ended::Done),
        None => Err("a world's run failed".into()),
    }
}

impl Opts {
    fn of(a: &Settings, realm: &'static str, tick_ms: u32, shared: &Shared) -> Opts {
        Opts {
            realm,
            from_link: from_link(a),
            tick_ms,
            ticks: a.ticks,
            stepped: a.stdio,
            check_views: a.check_views,
            stats: a.stats.clone(),
            users: shared.users.clone(),
            sleep_words: shared.sleep_words.clone(),
            burst: a.burst,
        }
    }
}

/// Which worker each of a world's users' bots are on: a user's bots on one, a new user's on the worker carrying the
/// fewest bots of the process's; a user gone from the map once their last bot on their worker went.
#[derive(Default)]
struct Dealer {
    user_thread: HashMap<String, usize>,
}

impl Dealer {
    /// The worker of `n` bots of `user` the world asks for: the user's, or the one carrying fewest.
    fn thread(&mut self, user: &str, n: usize, pool: &Pool) -> usize {
        if let Some(&t) = self.user_thread.get(user) {
            return t;
        }
        let t = pool.least(n);
        self.user_thread.insert(user.to_owned(), t);
        t
    }

    /// Worker `t`'s fleet of the world ticked, `gone` its users whose last bot on it went.
    fn did(&mut self, t: usize, gone: &[String]) {
        for u in gone {
            if self.user_thread.get(u) == Some(&t) {
                self.user_thread.remove(u);
            }
        }
    }
}

/// The workers holding a fleet of a world's join, told to end them where the world's thread ends early.
struct Fleets<'p> {
    pool: &'p Pool,
    id: FleetId,
    on: Vec<usize>,
}

impl Drop for Fleets<'_> {
    fn drop(&mut self) {
        for &t in &self.on {
            let _ = self.pool.send(t, ToWorker::End(self.id));
        }
    }
}

/// World `w`'s bots in its fleets on the workers, each tick's frame applied to the world's mirror once and handed to
/// them; its frames of join `join`.
#[allow(clippy::too_many_arguments)]
fn world_thread(
    w: u16,
    join: u32,
    realm: &'static Realm<'static>,
    bots: Vec<Listed>,
    o: Opts,
    shared: &Shared,
    rx: Receiver<ToWorld>,
    frames: Sender<ToServer>,
) -> Result<(bool, Vec<Listed>), String> {
    let (r, pool) = (o.realm, &shared.pool);
    let mirror: Arc<RwLock<HostedWorld<'static, 'static>>> = Arc::new(RwLock::new(HostedWorld::new(realm)));
    let (did_tx, did_rx) = channel::<(usize, Did)>();
    let (ended_tx, ended_rx) = channel::<Over>();
    let mut fleets = Fleets { pool, id: pool.fleet_id(), on: Vec::new() };
    let make = |bots: Vec<Listed>| {
        let m = Make {
            realm,
            world: w,
            join,
            opts: o.clone(),
            bots,
            mirror: mirror.clone(),
            did: did_tx.clone(),
            ended: ended_tx.clone(),
            frames: frames.clone(),
        };
        ToWorker::Make(fleets.id, Box::new(m))
    };
    // A user's bots on one worker: the users dealt out, the most bots first, each to the worker carrying fewest.
    let mut users: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, b) in bots.iter().enumerate() {
        users.entry(&b.spec.user).or_default().push(i);
    }
    let mut by_size: Vec<&Vec<usize>> = users.values().collect();
    by_size.sort_by_key(|u| std::cmp::Reverse(u.len()));
    let mut deal = Dealer::default();
    let mut shares: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for u in by_size {
        let t = deal.thread(&bots[u[0]].spec.user, u.len(), pool);
        shares.entry(t).or_default().extend(u);
    }
    let mut next_seat = bots.iter().map(|b| b.seat).max().unwrap_or(0) + 1;
    say!("{r} world {w}: {} bots of {} users on {} workers", bots.len(), users.len(), shares.len());
    let mut bots: Vec<Option<Listed>> = bots.into_iter().map(Some).collect();
    for (t, share) in shares {
        let mine: Vec<Listed> = share.into_iter().map(|i| bots[i].take().expect("dealt once")).collect();
        pool.send(t, make(mine))?;
        fleets.on.push(t);
    }

    let period = o.tick_ms as u64 * 1_000_000;
    let mut grid = Grid::new(period);
    let (mut times, mut total, mut ticks) = (Vec::new(), Report::default(), 0u64);
    let mut stats = match &o.stats {
        Some(p) => {
            Some(std::io::BufWriter::new(std::fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()))?))
        }
        None => None,
    };
    if let Some(s) = &mut stats {
        writeln!(s, "tick\tengine_ns\tbots\tran\tgated\tlate\tsat_out\tover\tfaults\twork")
            .map_err(|e| e.to_string())?;
    }
    let mut done = vec![false; pool.len()];
    let mut last_panic: Option<std::time::Instant> = None;
    // The programs the link brought (PROGRAM), loaded through the process's, and what the next tick's frame tells the
    // world.
    let mut programs: HashMap<[u8; 32], Result<Arc<bot_lang::Program>, String>> = HashMap::new();
    let mut pending = Commands::new(w, join);
    while let Ok(got) = rx.recv() {
        let (tick, at) = match got {
            ToWorld::Tick(tick, at) => (tick, at),
            ToWorld::Memory(a) => {
                match deal.user_thread.get(&a.user) {
                    Some(&t) => pool.send(t, ToWorker::Memory(fleets.id, a))?,
                    None => frames.send(not_held(a.ask)).map_err(|e| e.to_string())?,
                }
                continue;
            }
            ToWorld::Bots(wanted) => {
                for b in wanted {
                    match b {
                        Wanted::Program { sha256, ir } => {
                            programs.insert(sha256, shared.programs.load(sha256, &ir));
                        }
                        Wanted::Forget { sha256 } => {
                            programs.remove(&sha256);
                        }
                        Wanted::Run { bot, user, character, token, program, mine } => {
                            let program = match programs.get(&program) {
                                Some(Ok(p)) => p.clone(),
                                Some(Err(e)) => {
                                    say!("{r} world {w}: bot {bot} ({character}): its program does not load: {e}");
                                    pending.status(
                                        0,
                                        bot,
                                        STATE_FAULTED,
                                        END_NONE,
                                        0,
                                        &format!("its program does not load: {e}"),
                                        &[],
                                    );
                                    continue;
                                }
                                None => {
                                    return Err(format!("bot {bot} runs a program the link never brought"));
                                }
                            };
                            let t = deal.thread(&user, 1, pool);
                            if !fleets.on.contains(&t) {
                                pool.send(t, make(Vec::new()))?;
                                fleets.on.push(t);
                            }
                            let seat = next_seat;
                            next_seat += 1;
                            let spec = Spec { id: bot, user, name: character, token, program, mine };
                            pool.send(t, ToWorker::Run(fleets.id, seat, spec))?;
                        }
                        Wanted::Stop { bot } => {
                            for &t in &fleets.on {
                                pool.send(t, ToWorker::Stop(fleets.id, bot))?;
                            }
                        }
                    }
                }
                continue;
            }
        };
        // Stepped, the world waits for the engine: a tick's length less the margin from the frame's coming; on the
        // socket, the world's next tick's start on its grid less the margin.
        let deadline = if o.stepped { at + period - MARGIN_NS } else { grid.deadline(tick.tick, at) };
        let mut snapshot = false;
        // A section that does not read breaks the protocol: the run on the link fails.
        let feed = section(&tick).map_err(|e| format!("tick {}: the server's WORLD section: {e}", tick.tick))?;
        let applied = {
            let mut m = mirror.write().unwrap_or_else(|e| e.into_inner());
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.ended(tick.tick, feed.as_ref())))
        };
        match applied {
            Ok(Ok(())) => {}
            Ok(Err(lost)) => {
                say!("{r} world {w} tick {}: the mirror is lost ({lost:?}): a snapshot asked for", tick.tick);
                snapshot = true;
            }
            Err(_) => {
                // The engine's bug applying the world's frame: the mirror dropped and a snapshot asked for; a second
                // within a minute ends the run.
                if last_panic.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(60)) {
                    return Err(format!(
                        "tick {}: a second panic applying the world's frame within a minute",
                        tick.tick
                    ));
                }
                last_panic = Some(std::time::Instant::now());
                say!(
                    "{r} world {w} tick {}: a panic applying the world's frame: the mirror dropped, a snapshot asked for",
                    tick.tick
                );
                mirror.clear_poison();
                *mirror.write().unwrap_or_else(|e| e.into_inner()) = HostedWorld::new(realm);
                snapshot = true;
            }
        }
        let n = tick.tick;
        let job = Arc::new(*tick);
        for &t in &fleets.on {
            pool.send(t, ToWorker::Tick(fleets.id, Job { tick: job.clone(), deadline }))?;
        }
        let (mut report, mut held) = (Report::default(), vec![Vec::new(); pool.len()]);
        let (mut answers, mut failed) = (Vec::new(), false);
        for _ in 0..fleets.on.len() {
            let (t, d) = did_rx.recv().map_err(|_| "a worker ended")?;
            if d.failed {
                fleets.on.retain(|&f| f != t);
                failed = true;
                continue;
            }
            deal.did(t, &d.gone);
            report.add(&d.report);
            held[t] = d.frames;
            answers.extend(d.answers);
            done[t] = d.done;
        }
        if failed {
            return Err(format!("tick {n}: a panic in a fleet's tick"));
        }
        let engine_ns = now_ns() - at;
        let term = TERM.load(Ordering::SeqCst);
        if if fleets.on.is_empty() { term } else { fleets.on.iter().all(|&t| done[t]) } {
            if term {
                let all: Vec<ToServer> = held.into_iter().flatten().collect();
                if !all.is_empty() {
                    for f in merge_commands(w, join, all) {
                        frames.send(f).map_err(|e| e.to_string())?;
                    }
                }
            }
            break;
        }
        let mut c = std::mem::replace(&mut pending, Commands::new(w, join));
        if snapshot {
            c.snapshot();
        }
        if o.stepped {
            let mut all: Vec<ToServer> = held.into_iter().flatten().collect();
            all.extend(c.take());
            for f in merge_commands(w, join, all).into_iter().chain(answers) {
                frames.send(f).map_err(|e| e.to_string())?;
            }
        } else if let Some(f) = c.take() {
            frames.send(f).map_err(|e| e.to_string())?;
        }
        if report.bots > 0 {
            times.push(engine_ns);
            ticks += 1;
            total.add(&report);
        }
        if let Some(s) = &mut stats {
            let r = &report;
            writeln!(
                s,
                "{n}\t{engine_ns}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                r.bots, r.ran, r.gated, r.late, r.sat_out, r.over, r.faults, r.work
            )
            .map_err(|e| e.to_string())?;
        }
    }
    let ended = fleets.on.len();
    drop(fleets);
    drop((did_tx, ended_tx));
    let (mut wrong, mut checked, mut differing, mut left) = (false, 0, 0, Vec::new());
    for e in ended_rx.iter().take(ended) {
        for l in &e.lines {
            say!("{r} world {w}: {l}");
        }
        wrong |= e.wrong;
        checked += e.checked;
        differing += e.differing;
        left.extend(e.left);
    }
    if let Some(s) = &mut stats {
        s.flush().map_err(|e| e.to_string())?;
    }
    times.sort_unstable();
    let q = |p: usize| times.get((times.len().max(1) - 1) * p / 100).copied().unwrap_or(0) as f64 / 1e3;
    let r_ = &total;
    say!(
        "{r} world {w}: {ticks} ticks with bots; engine time a tick p50 {:.0} µs, p99 {:.0} µs, max {:.0} µs; bot-ticks \
         {}: ran {} ({} gated), late {} ({} past their user's burst cap), sat out {}, over {}; faults {}; work a bot-tick \
         run {:.0} CPU",
        q(50),
        q(99),
        q(100),
        r_.bots,
        r_.ran,
        r_.gated,
        r_.late,
        r_.capped,
        r_.sat_out,
        r_.over,
        r_.faults,
        r_.work as f64 / r_.ran.max(1) as f64
    );
    say!(
        "SUMMARY realm={r} world={w} ticks={ticks} bot_ticks={} ran={} gated={} late={} sat_out={} over={} faults={} \
         engine_p50_us={:.0} engine_p99_us={:.0} engine_max_us={:.0} views_checked={checked} views_differing={differing} \
         wrong={wrong}",
        r_.bots,
        r_.ran,
        r_.gated,
        r_.late,
        r_.sat_out,
        r_.over,
        r_.faults,
        q(50),
        q(99),
        q(100)
    );
    let views_ok = !o.check_views || (differing == 0 && checked > 0);
    Ok((!wrong && views_ok, left))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder holding the library's declarations, each larger than a script may be (`script::FILE_MOST`), compiles:
    /// they are no scripts of its.
    #[cfg(feature = "socket")]
    #[test]
    fn a_folder_compiles_beside_the_librarys_declarations() {
        let dir = std::env::temp_dir().join(format!("engine-compile-in-{}", std::process::id()));
        let library = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/frontend/src/lab/bots/scripts"));
        std::fs::create_dir_all(dir.join("defs")).unwrap();
        let items = std::fs::read(library.join("defs/items.d.ts")).unwrap();
        assert!(items.len() > bot_lang_compile::script::FILE_MOST);
        std::fs::write(dir.join("defs/items.d.ts"), items).unwrap();
        std::fs::write(dir.join("bot.d.ts"), std::fs::read(library.join("bot.d.ts")).unwrap()).unwrap();
        std::fs::write(
            dir.join("main.ts"),
            "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action {\n    return idle();\n}\n",
        )
        .unwrap();
        let compiled = compile_in(&dir, "main.ts");
        std::fs::remove_dir_all(&dir).unwrap();
        compiled.expect("the script, its folder's declarations aside");
    }

    #[test]
    fn a_defs_ts_that_does_not_parse_fails_the_load_before_any_bake() {
        let defs = include_str!("../../../../web/frontend/src/lab/bots/gamedata/defs.ts");
        let head = "export const MENU_OPENERS: ";
        assert!(defs.contains(head));
        let dir = std::env::temp_dir().join(format!("engine-bad-defs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("defs.ts"), defs.replace(head, "export const NO_OPENERS: ")).unwrap();
        let at = |f: &str| dir.join(f).display().to_string();
        let keys: std::collections::BTreeMap<String, String> = [
            ("hosted.defs", at("defs.ts")),
            ("hosted.sleepwords", at("words.json")),
            ("hosted.tables", at("tables")),
            ("hosted.realm.radium.nav", at("nav")),
            ("hosted.realm.radium.placement", at("nav/placement.tsv")),
            ("hosted.realm.radium.definitions", "stock".to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let s = Settings::of_properties(&keys, &["radium"]).expect("settings").expect("hosted");
        let loaded = load(&s).map(|realms| realms.len());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Err(format!("{}: defs.ts has no MENU_OPENERS", at("defs.ts"))), loaded);
    }

    /// A realm's run that panics ends the other realm's, and the panic comes out once both have ended.
    #[test]
    fn a_realms_panic_ends_the_others_run_and_comes_out_after_it() {
        let stopped = AtomicBool::new(false);
        let saw_stop = AtomicBool::new(false);
        let waits = || -> Result<(), String> {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !stopped.load(Ordering::SeqCst) && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            saw_stop.store(stopped.load(Ordering::SeqCst), Ordering::SeqCst);
            Ok(())
        };
        let runs: Vec<(String, Run<'_>)> = vec![
            ("radium".into(), Box::new(|| panic!("a bug in the link's loop"))),
            ("kimchi".into(), Box::new(waits)),
        ];
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            each_realm(runs, &|| stopped.store(true, Ordering::SeqCst))
        }));
        assert!(ran.is_err(), "the panic comes out");
        assert!(saw_stop.load(Ordering::SeqCst), "the other realm's run was told to end");
    }

    /// A realm's run that fails ends the others', and is the outcome.
    #[test]
    fn a_realms_failure_ends_the_others_run_and_is_the_outcome() {
        let stopped = AtomicBool::new(false);
        let runs: Vec<(String, Run<'_>)> = vec![
            ("radium".into(), Box::new(|| Err("the link is lost".to_string()))),
            (
                "kimchi".into(),
                Box::new(|| {
                    while !stopped.load(Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Ok(())
                }),
            ),
        ];
        assert_eq!(
            each_realm(runs, &|| stopped.store(true, Ordering::SeqCst)),
            Err("radium: the link is lost".to_string())
        );
    }

    /// Apart, a realm's run that panics, then fails, is run again each time, while the other realm's one run goes on
    /// untouched; both end at the stop.
    #[test]
    fn apart_a_realms_panic_and_failure_run_its_link_again_and_leave_the_others_run_alone() {
        use std::sync::atomic::AtomicUsize;
        let stop = AtomicBool::new(false);
        let (radium, kimchi, kimchi_ended) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
        let runs: Vec<(String, Again<'_>)> = vec![
            (
                "radium".into(),
                Box::new(|| match radium.fetch_add(1, Ordering::SeqCst) {
                    0 => panic!("a bug in the link's loop"),
                    1 => Err("the link is lost".to_string()),
                    _ => {
                        while !stop.load(Ordering::SeqCst) {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                        }
                        Ok(())
                    }
                }),
            ),
            (
                "kimchi".into(),
                Box::new(|| {
                    kimchi.fetch_add(1, Ordering::SeqCst);
                    while !stop.load(Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    kimchi_ended.store(true, Ordering::SeqCst);
                    Ok(())
                }),
            ),
        ];
        std::thread::scope(|s| {
            let apart = s.spawn(|| each_realm_apart(runs, std::time::Duration::from_millis(20), &stop));
            let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while radium.load(Ordering::SeqCst) < 3 {
                assert!(std::time::Instant::now() < until, "radium's link not run again");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(kimchi.load(Ordering::SeqCst), 1, "kimchi's run once");
            assert!(!kimchi_ended.load(Ordering::SeqCst), "kimchi's run goes on");
            stop.store(true, Ordering::SeqCst);
            apart.join().unwrap();
        });
        assert_eq!(radium.load(Ordering::SeqCst), 3, "radium's: the panic, the failure, the run the stop ended");
        assert!(kimchi_ended.load(Ordering::SeqCst));
    }

    #[test]
    fn a_users_bots_share_a_worker_and_the_user_goes_from_the_map_with_their_last_bot() {
        let pool = Pool::new(2, 0);
        let mut d = Dealer::default();
        let a = d.thread("a", 1, &pool);
        assert_eq!(d.thread("a", 1, &pool), a, "a user's bots on one worker");
        let b = d.thread("b", 1, &pool);
        assert_ne!(a, b, "a new user on the worker carrying fewest");
        d.did(a, &["a".to_owned()]);
        d.did(b, &["b".to_owned()]);
        assert!(d.user_thread.is_empty(), "each user gone with their last bot");
        // A user gone from a worker they had moved off is not taken from the worker they are on.
        let t = d.thread("c", 1, &pool);
        d.did(1 - t, &["c".to_owned()]);
        assert_eq!(d.user_thread.get("c"), Some(&t));
    }
}
