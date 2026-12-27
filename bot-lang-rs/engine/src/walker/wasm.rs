//! The walker's WebAssembly module in a Wasmtime sandbox (`wasm-walker`), the self-hosted engine's walker
//! (docs/self-hosted-bots.md §4.5): `Walk` over the module's `walk_e_*` exports (the walker's src/engine_ffi.rs).
//!
//! - **Only that module.** It is taken only at the SHA-256 asked for, and refused if it imports anything: no WASI, so
//!   no files, no network and no clock. It knows the engine only by its exports.
//! - **Bounded.** Its memory is capped (`MEMORY_CAP`), one instance and one memory a realm. Each call runs under an
//!   epoch deadline (`EPOCH` a tick, `CALL_TICKS` of them): a call past it traps, and answers as a walk that found
//!   nothing (a step `NoRoute`, a search none). A realm's world loads with no deadline.
//!
//! A realm has one instance, its calls one at a time, whichever thread makes them. Each handle (a scratch, keys, a key,
//! a profile, a navigator) holds the instance, is made there when first used, and frees what it names there when
//! dropped.
//!
//! A call that traps (its deadline past, its memory cap reached, a panic in the module) leaves the module wherever it
//! stopped, so the instance goes: the next call starts a new one of the same module, the realm's world loaded again
//! and its rules given again. Each handle made in the old one is made again in the new one when next used, from what
//! it was made of: the same scratch, keys, key and profile, and a navigator as a new one, its settings kept.

use bot_view::View;
use bot_walker::step::{Commands, Doors, Engage, Nearest, Out, ReachedMob};
use bot_walker::wire::{self, NavSeen, Words};
use bot_walker::{Keys, Map, Nav, NavState, Npcs, PlanKey, Profile, Scratch, Site, Walk};
use sha2::Digest;
use std::any::Any;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use wasmtime::{Config, Engine, Func, Instance, Memory, Store, StoreLimits, StoreLimitsBuilder, Val};

/// A handle's place in an instance that is no longer (`Handle::slot`).
const NOWHERE: (u64, u32) = (u64::MAX, 0);

/// The module's memory cap: a realm's hosted world on its labels is some 300 to 600 MB.
pub const MEMORY_CAP: usize = 2 << 30;
/// An epoch's length, and the epochs a call may run.
pub const EPOCH: Duration = Duration::from_millis(10);
pub const CALL_TICKS: u64 = 200;

/// The walker's module, compiled, checked and ready to instantiate: one a process.
#[derive(Clone)]
pub struct Module {
    engine: Engine,
    module: wasmtime::Module,
}

impl Module {
    /// The module of `bytes`, which must hash to `sha256` (hex); refused where it does not, or imports anything.
    pub fn load(bytes: &[u8], sha256: &str) -> Result<Module, String> {
        let got: String = sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(sha256.trim()) {
            return Err(format!("the walker's module hashes to {got}, not {sha256}: refused"));
        }
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config).map_err(|e| format!("the sandbox: {e}"))?;
        let module = wasmtime::Module::new(&engine, bytes).map_err(|e| format!("the walker's module: {e}"))?;
        let imports: Vec<String> = module.imports().map(|i| format!("{}::{}", i.module(), i.name())).collect();
        if !imports.is_empty() {
            return Err(format!("the walker's module imports {imports:?}: refused, the sandbox gives it nothing"));
        }
        let ticker = engine.clone();
        std::thread::Builder::new()
            .name("walker-epochs".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(EPOCH);
                    ticker.increment_epoch();
                }
            })
            .map_err(|e| format!("the sandbox's clock: {e}"))?;
        Ok(Module { engine, module })
    }

    /// The module Gradle builds for the tests (`FASTRSC_WALK_WASM`): a test that wants it fails without it.
    #[cfg(test)]
    pub fn of_test() -> &'static Module {
        static M: std::sync::OnceLock<Module> = std::sync::OnceLock::new();
        M.get_or_init(|| {
            let path = std::env::var("FASTRSC_WALK_WASM").expect("FASTRSC_WALK_WASM: the walker's module to test with");
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let sha: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            Module::load(&bytes, &sha).unwrap_or_else(|e| panic!("{path}: {e}"))
        })
    }
}

/// A realm's walker files, as its bake writes them (`walk_world_hosted_labels`'s).
pub struct Files {
    pub walk: Vec<u8>,
    pub cut: Vec<u8>,
    pub edges: Vec<u8>,
    pub labels: Vec<u8>,
    pub paid: Vec<u8>,
    pub sites: Vec<u8>,
}

/// What a realm's world is loaded from, again with each new instance.
enum Source {
    Input(Vec<u8>),
    Hosted(Files),
}

/// A realm's instance, its calls one at a time.
struct Live {
    module: Module,
    source: Source,
    /// The realm's rules (`wire::put_rules`), given to each instance once its world is loaded.
    rules: Option<Vec<u32>>,
    store: Store<StoreLimits>,
    instance: Instance,
    memory: Memory,
    funcs: std::collections::HashMap<&'static str, Func>,
    /// The realm's world in this instance.
    world: u32,
    /// This instance's number: one more for each the realm has had.
    serial: u64,
    /// A call trapped: the instance is past use until a new one is started (`ready`).
    broken: bool,
    /// The bytes handed in: their place in the module's memory, and its room.
    input: (u32, u32),
    view: Vec<u8>,
    words: Vec<u32>,
}

type Shared = Arc<Mutex<Live>>;

fn lock(s: &Shared) -> MutexGuard<'_, Live> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// The realm's instance, a new one started first where a call trapped in the last.
fn ready(s: &Shared) -> MutexGuard<'_, Live> {
    let mut l = lock(s);
    if l.broken
        && let Err(e) = l.renew()
    {
        eprintln!("walker module: a new instance: {e}");
    }
    l
}

fn i(v: u32) -> Val {
    Val::I32(v as i32)
}

fn instance(m: &Module) -> Result<(Store<StoreLimits>, Instance, Memory), String> {
    let limits = StoreLimitsBuilder::new().memory_size(MEMORY_CAP).instances(1).tables(4).memories(1).build();
    let mut store = Store::new(&m.engine, limits);
    store.limiter(|l| l);
    store.epoch_deadline_trap();
    store.set_epoch_deadline(u64::MAX / 2);
    let instance = Instance::new(&mut store, &m.module, &[]).map_err(|e| format!("the walker's module: {e}"))?;
    let memory = instance.get_memory(&mut store, "memory").ok_or("the walker's module has no memory")?;
    Ok((store, instance, memory))
}

impl Live {
    fn new(m: &Module, source: Source) -> Result<Live, String> {
        let (store, instance, memory) = instance(m)?;
        let mut l = Live {
            module: m.clone(),
            source,
            rules: None,
            store,
            instance,
            memory,
            funcs: Default::default(),
            world: 0,
            serial: 0,
            broken: false,
            input: (0, 0),
            view: Vec::new(),
            words: Vec::new(),
        };
        l.load()?;
        Ok(l)
    }

    /// A new instance in place of this one, its world and rules as they were.
    fn renew(&mut self) -> Result<(), String> {
        let (store, instance, memory) = instance(&self.module)?;
        (self.store, self.instance, self.memory) = (store, instance, memory);
        self.funcs.clear();
        self.input = (0, 0);
        self.world = 0;
        self.serial += 1;
        self.broken = false;
        let r = self.load();
        self.broken = r.is_err();
        r
    }

    /// The realm's world loaded into this instance, and its rules given.
    fn load(&mut self) -> Result<(), String> {
        let bytes = |l: &mut Live, b: &[u8]| -> Result<u32, String> {
            let at = l.alloc(b.len() as u32)?;
            l.memory.write(&mut l.store, at as usize, b).map_err(|e| e.to_string())?;
            Ok(at)
        };
        let source = std::mem::replace(&mut self.source, Source::Input(Vec::new()));
        let world = match &source {
            Source::Input(walk) => {
                let at = bytes(self, walk);
                at.and_then(|at| self.call_at("walk_e_world", &[i(at), i(walk.len() as u32)], false))
            }
            Source::Hosted(f) => (|| {
                let walk = bytes(self, &f.walk)?;
                let mut args = vec![i(walk), i(f.walk.len() as u32)];
                // The others the module reads and leaves: freed after.
                let mut kept = Vec::new();
                for b in [&f.cut, &f.edges, &f.labels, &f.paid, &f.sites] {
                    let at = bytes(self, b)?;
                    args.extend([i(at), i(b.len() as u32)]);
                    kept.push((at, b.len().max(1) as u32));
                }
                let world = self.call_at("walk_e_hosted", &args, false)?;
                for (at, cap) in kept {
                    self.call("walk_e_free", &[i(at), i(cap)])?;
                }
                Ok(world)
            })(),
        };
        self.source = source;
        match world?.unwrap_i32() as u32 {
            0 => return Err(format!("the walker's module does not read the realm's files ({})", self.last_panic())),
            w => self.world = w,
        }
        if let Some(rules) = self.rules.take() {
            let r = self
                .put([&as_bytes(&rules)])
                .and_then(|[at]| self.call_i32("walk_e_rules", &[i(self.world), i(at), i(rules.len() as u32)]));
            self.rules = Some(rules);
            if r != Ok(0) {
                return Err(format!("the walker's module refuses the realm's rules: {r:?}"));
            }
        }
        Ok(())
    }

    fn func(&mut self, name: &'static str) -> Result<Func, String> {
        if let Some(f) = self.funcs.get(name) {
            return Ok(*f);
        }
        let f = self
            .instance
            .get_func(&mut self.store, name)
            .ok_or_else(|| format!("the walker's module has no {name}"))?;
        self.funcs.insert(name, f);
        Ok(f)
    }

    /// Export `name` called with `args`, under the call's deadline (`deadline`) or none; its one result, if any. A call
    /// that traps leaves the instance broken, and none is made in it after.
    fn call_at(&mut self, name: &'static str, args: &[Val], deadline: bool) -> Result<Val, String> {
        if self.broken {
            return Err(format!("{name}: the walker's module trapped"));
        }
        let f = self.func(name)?;
        self.store.set_epoch_deadline(if deadline { CALL_TICKS } else { u64::MAX / 2 });
        let mut out = [Val::I32(0)];
        let n = f.ty(&self.store).results().len();
        if let Err(e) = f.call(&mut self.store, args, &mut out[..n]) {
            self.broken = true;
            let said = self.last_panic();
            let why = if said.is_empty() { format!("{name}: {e}") } else { format!("{name}: {e} ({said})") };
            eprintln!("walker module: {why}");
            return Err(why);
        }
        Ok(out[0].clone())
    }

    /// The module's last panic, read without `call_at` (the instance may be the one that trapped); empty for none.
    fn last_panic(&mut self) -> String {
        let raw = |l: &mut Live, name: &'static str, args: &[Val]| -> Option<Val> {
            let f = l.func(name).ok()?;
            l.store.set_epoch_deadline(CALL_TICKS);
            let mut out = [Val::I32(0)];
            let n = f.ty(&l.store).results().len();
            f.call(&mut l.store, args, &mut out[..n]).ok()?;
            Some(out[0].clone())
        };
        let Some(at) = raw(self, "walk_alloc", &[i(256)]).map(|v| v.unwrap_i32() as u32).filter(|&a| a != 0) else {
            return String::new();
        };
        let Some(n) = raw(self, "walk_last_panic", &[i(at), i(256)]) else { return String::new() };
        let n = (n.unwrap_i32() as usize).min(256);
        let text = String::from_utf8_lossy(&self.memory.data(&self.store)[at as usize..at as usize + n]).into_owned();
        raw(self, "walk_e_free", &[i(at), i(256)]);
        text
    }

    fn call(&mut self, name: &'static str, args: &[Val]) -> Result<Val, String> {
        self.call_at(name, args, true)
    }

    fn call_i32(&mut self, name: &'static str, args: &[Val]) -> Result<i32, String> {
        Ok(self.call(name, args)?.unwrap_i32())
    }

    fn call_i64(&mut self, name: &'static str, args: &[Val]) -> Result<i64, String> {
        Ok(self.call(name, args)?.unwrap_i64())
    }

    fn handle(&mut self, name: &'static str, args: &[Val]) -> Result<u32, String> {
        match self.call(name, args)?.unwrap_i32() as u32 {
            0 => Err(format!("{name}: no handle ({})", self.last_panic())),
            h => Ok(h),
        }
    }

    fn alloc(&mut self, len: u32) -> Result<u32, String> {
        match self.call("walk_alloc", &[i(len.max(1))])?.unwrap_i32() as u32 {
            0 => Err("walk_alloc: none".into()),
            at => Ok(at),
        }
    }

    /// `parts` written into the input room, each at a 4-byte boundary; their places.
    fn put<const N: usize>(&mut self, parts: [&[u8]; N]) -> Result<[u32; N], String> {
        let len: usize = parts.iter().map(|p| p.len().next_multiple_of(4)).sum();
        if len as u32 > self.input.1 {
            if self.input.1 > 0 {
                self.call("walk_e_free", &[i(self.input.0), i(self.input.1)])?;
            }
            let cap = (len as u32).next_power_of_two().max(4096);
            self.input = (self.alloc(cap)?, cap);
        }
        let mut at = [0u32; N];
        let mut to = self.input.0 as usize;
        for (k, p) in parts.iter().enumerate() {
            at[k] = to as u32;
            self.memory.write(&mut self.store, to, p).map_err(|e| format!("the module's memory: {e}"))?;
            to += p.len().next_multiple_of(4);
        }
        Ok(at)
    }

    /// The answer buffer's `len` bytes.
    fn out(&mut self, len: i32) -> Result<Vec<u8>, String> {
        let at = self.call_i32("walk_e_out", &[])? as u32 as usize;
        let len = usize::try_from(len).map_err(|_| format!("an answer of {len} bytes"))?;
        let data = self.memory.data(&self.store);
        data.get(at..at + len).map(<[u8]>::to_vec).ok_or_else(|| "an answer past the module's memory".into())
    }

    fn out_words(&mut self, len: i32) -> Result<Vec<u32>, String> {
        Ok(self.out(len)?.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().expect("4 bytes"))).collect())
    }
}

fn as_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// What a handle is made of, again in each instance that it is used in.
enum Recipe {
    Scratch,
    Keys,
    Key {
        keys: Arc<Handle>,
        truth: Vec<u8>,
        pack: Vec<u32>,
    },
    Profile {
        keys: Arc<Handle>,
        key: Arc<Handle>,
    },
    /// A new navigator, then its settings (`walk_e_nav_set`'s banked, cheapest goal and crossings), each as last set.
    Nav {
        settings: Mutex<[Option<u64>; 3]>,
    },
}

/// A thing the module made: its place in the instance it was made in, made again in a new one when first used there,
/// and freed when the last holder drops it.
struct Handle {
    live: Shared,
    /// The instance it is in (`Live::serial`), and its place there.
    slot: Mutex<(u64, u32)>,
    recipe: Recipe,
}

impl Handle {
    fn new(live: &Shared, recipe: Recipe) -> Handle {
        Handle { live: live.clone(), slot: Mutex::new(NOWHERE), recipe }
    }

    fn made(live: &Shared, l: &Live, at: u32, recipe: Recipe) -> Handle {
        Handle { live: live.clone(), slot: Mutex::new((l.serial, at)), recipe }
    }

    /// Its place in `l`'s instance, made there first where it is not yet.
    fn at(&self, l: &mut Live) -> Result<u32, String> {
        let slot = *self.slot.lock().unwrap_or_else(|e| e.into_inner());
        if slot.0 == l.serial {
            return Ok(slot.1);
        }
        let at = self.make(l)?;
        *self.slot.lock().unwrap_or_else(|e| e.into_inner()) = (l.serial, at);
        Ok(at)
    }

    fn make(&self, l: &mut Live) -> Result<u32, String> {
        let world = l.world;
        match &self.recipe {
            Recipe::Scratch => l.handle("walk_e_scratch", &[i(world)]),
            Recipe::Keys => l.handle("walk_e_keys", &[i(world)]),
            Recipe::Key { keys, truth, pack } => {
                let keys = keys.at(l)?;
                let [t, p] = l.put([truth, &as_bytes(pack)])?;
                let args = [i(world), i(keys), i(t), i(truth.len() as u32), i(p), i(pack.len() as u32 / 2)];
                l.handle("walk_e_plan_key", &args)
            }
            Recipe::Profile { keys, key } => {
                let (keys, key) = (keys.at(l)?, key.at(l)?);
                l.handle("walk_e_profile", &[i(keys), i(key)])
            }
            Recipe::Nav { settings } => {
                let at = l.handle("walk_e_nav", &[])?;
                let settings = *settings.lock().unwrap_or_else(|e| e.into_inner());
                for (what, work) in settings.iter().enumerate() {
                    if let Some(work) = work {
                        l.call_i32("walk_e_nav_set", &[i(at), i(what as u32 + 1), Val::I64(*work as i64)])?;
                    }
                }
                Ok(at)
            }
        }
    }

    fn free(&self) -> &'static str {
        match self.recipe {
            Recipe::Scratch => "walk_e_scratch_free",
            Recipe::Keys => "walk_e_keys_free",
            Recipe::Key { .. } => "walk_e_key_free",
            Recipe::Profile { .. } => "walk_e_profile_free",
            Recipe::Nav { .. } => "walk_e_nav_free",
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let slot = *self.slot.get_mut().unwrap_or_else(|e| e.into_inner());
        let mut l = lock(&self.live);
        if slot.0 == l.serial && !l.broken {
            let _ = l.call(self.free(), &[i(slot.1)]);
        }
    }
}

#[derive(Clone)]
struct Key {
    h: Arc<Handle>,
    hash: u64,
}

impl PartialEq for Key {
    fn eq(&self, o: &Key) -> bool {
        if Arc::ptr_eq(&self.h, &o.h) {
            return true;
        }
        if self.hash != o.hash {
            return false;
        }
        let mut l = ready(&self.h.live);
        let (a, b) = match (self.h.at(&mut l), o.h.at(&mut l)) {
            (Ok(a), Ok(b)) => (a, b),
            _ => return false,
        };
        l.call_i32("walk_e_key_eq", &[i(a), i(b)]) == Ok(1)
    }
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.hash.hash(h);
    }
}

struct WasmNav {
    h: Handle,
    seen: NavSeen,
}

impl WasmNav {
    fn set(&mut self, what: u32, work: u64) {
        if let (Recipe::Nav { settings }, 1..=3) = (&self.h.recipe, what) {
            settings.lock().unwrap_or_else(|e| e.into_inner())[what as usize - 1] = Some(work);
        }
        let mut l = ready(&self.h.live);
        let r = self.h.at(&mut l).and_then(|at| {
            let n = l.call_i32("walk_e_nav_set", &[i(at), i(what), Val::I64(work as i64)])?;
            l.out_words(n)
        });
        if let Ok(w) = r {
            let _ = wire::nav(&mut Words::new(&w), &mut self.seen);
        }
    }
}

impl NavState for WasmNav {
    fn clone_nav(&self) -> Box<dyn NavState> {
        let settings = match &self.h.recipe {
            Recipe::Nav { settings } => *settings.lock().unwrap_or_else(|e| e.into_inner()),
            _ => unreachable!("a navigator's recipe"),
        };
        let recipe = || Recipe::Nav { settings: Mutex::new(settings) };
        let live = &self.h.live;
        let mut l = ready(live);
        let made = self.h.at(&mut l).and_then(|at| l.handle("walk_e_nav_clone", &[i(at)]));
        let h = match made {
            Ok(at) => Handle::made(live, &l, at, recipe()),
            Err(_) => Handle::new(live, recipe()),
        };
        drop(l);
        Box::new(WasmNav { h, seen: self.seen.clone() })
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn allow(&mut self, work: u64) {
        self.set(0, work)
    }
    fn priced(&self) -> u64 {
        self.seen.priced
    }
    fn plan_work(&self) -> u64 {
        self.seen.plan_work
    }
    fn plans(&self) -> u32 {
        self.seen.plans
    }
    fn pending(&self) -> bool {
        self.seen.pending
    }
    fn bytes(&self) -> usize {
        self.seen.bytes
    }
    fn lacking(&self) -> Option<u32> {
        self.seen.lacking
    }
    fn crossing(&self) -> Option<(u32, u32)> {
        self.seen.crossing
    }
    fn banked(&mut self) {
        self.set(1, 0)
    }
    fn cheapest_goal(&mut self) {
        self.set(2, 0)
    }
    fn take_crossings(&mut self, tick_ms: u32) {
        self.set(3, tick_ms as u64)
    }
    fn held_stretch(&self) -> (&[u32], usize, u32) {
        (&self.seen.held, self.seen.held_at, self.seen.held_serial)
    }
}

/// A realm's walker in the module.
pub struct Wasm {
    live: Shared,
    map: Map,
}

fn handle_of<T: 'static>(s: &dyn Any) -> &T {
    s.downcast_ref().expect("a handle of the walker's module")
}

fn scratch_of(s: &Scratch) -> &Handle {
    handle_of::<Handle>(s.0.as_any())
}

fn keys_of(k: &Keys) -> &Arc<Handle> {
    handle_of::<Arc<Handle>>(k.0.as_any())
}

fn nav_of(n: &mut Nav) -> &mut WasmNav {
    n.0.as_any_mut().downcast_mut().expect("a navigator of the walker's module")
}

fn profile_of(p: &Profile) -> &Handle {
    p.0.downcast_ref::<Handle>().expect("a profile of the walker's module")
}

impl Wasm {
    /// A realm's hosted world on its labels, as the lab's page plans (`walk_world_hosted_labels`).
    pub fn hosted(m: &Module, f: Files) -> Result<Wasm, String> {
        Wasm::of(Live::new(m, Source::Hosted(f))?)
    }

    /// The world of a walker file's bytes (`bot_inputs::Input::write`'s).
    pub fn of_input(m: &Module, walk: &[u8]) -> Result<Wasm, String> {
        Wasm::of(Live::new(m, Source::Input(walk.to_vec()))?)
    }

    fn of(mut l: Live) -> Result<Wasm, String> {
        let n = l.call_at("walk_e_map", &[i(l.world)], false)?.unwrap_i32();
        let map = Map::parse(&l.out(n)?)?;
        Ok(Wasm { live: Arc::new(Mutex::new(l)), map })
    }

    /// The realm's instance, a new one first where the last trapped.
    fn l(&self) -> MutexGuard<'_, Live> {
        ready(&self.live)
    }

    /// A call that traps: the module's answer buffer is left held (`walk_e_trap`).
    #[cfg(test)]
    pub fn trap(&self) -> Result<(), String> {
        self.l().call("walk_e_trap", &[]).map(drop)
    }
}

impl Drop for Wasm {
    fn drop(&mut self) {
        let mut l = lock(&self.live);
        let world = l.world;
        if !l.broken {
            let _ = l.call("walk_e_world_free", &[i(world)]);
        }
    }
}

impl Walk for Wasm {
    fn map(&self) -> Map {
        self.map.clone()
    }

    fn rules(&mut self, doors: &Doors, npcs: &Npcs) {
        let mut w = Vec::new();
        wire::put_rules(&mut w, doors, npcs);
        let mut l = self.l();
        let r = l.put([&as_bytes(&w)]).and_then(|[at]| {
            let world = l.world;
            l.call_i32("walk_e_rules", &[i(world), i(at), i(w.len() as u32)])
        });
        assert_eq!(r, Ok(0), "the walker's module takes the realm's rules");
        l.rules = Some(w);
    }

    fn bank_at(&self, x: u32, y: u32) -> Option<usize> {
        let mut l = self.l();
        let world = l.world;
        l.call_i32("walk_e_bank_at", &[i(world), i(x), i(y)]).ok().and_then(|b| usize::try_from(b).ok())
    }

    fn in_bank_area(&self, x: u32, y: u32) -> bool {
        let mut l = self.l();
        let world = l.world;
        l.call_i32("walk_e_in_bank_area", &[i(world), i(x), i(y)]) == Ok(1)
    }

    fn kimchi_only_bank(&self, x: u32, y: u32) -> bool {
        self.l().call_i32("walk_e_kimchi_only_bank", &[i(x), i(y)]) == Ok(1)
    }

    fn line(&self, fx: u32, fy: u32, tx: u32, ty: u32) -> bool {
        let mut l = self.l();
        let world = l.world;
        l.call_i32("walk_e_line", &[i(world), i(fx), i(fy), i(tx), i(ty)]) == Ok(1)
    }

    fn fire_lines(&self, x: u32, y: u32, r: u32) -> u128 {
        let mut l = self.l();
        let world = l.world;
        let b = l.call_i32("walk_e_fire_lines", &[i(world), i(x), i(y), i(r)]).and_then(|n| l.out(n));
        b.ok().and_then(|b| b.try_into().ok()).map_or(0, u128::from_le_bytes)
    }

    fn component(&self, t: u32) -> Option<u16> {
        let mut l = self.l();
        let world = l.world;
        l.call_i32("walk_e_component", &[i(world), i(t)]).ok().and_then(|c| u16::try_from(c).ok())
    }

    fn map_components(&self) -> Vec<u16> {
        let mut l = self.l();
        let world = l.world;
        let b = l.call_i32("walk_e_map_components", &[i(world)]).and_then(|n| l.out(n)).expect("the map's components");
        b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
    }

    fn site_steps(&self, s: &Site, x: u32, y: u32) -> Option<u8> {
        let mut l = self.l();
        let args =
            [i(l.world), i(s.x as u32), i(s.y as u32), i(s.id as u32), i(s.dir as u32), i(s.wall as u32), i(x), i(y)];
        l.call_i32("walk_e_site_steps", &args).ok().and_then(|n| u8::try_from(n).ok())
    }

    fn assumed(&self, t: u32) -> Option<Vec<i32>> {
        let mut l = self.l();
        let world = l.world;
        let n = l.call_i32("walk_e_assumed", &[i(world), i(t)]).ok().filter(|&n| n >= 0)?;
        Some(l.out_words(n).ok()?.into_iter().map(|w| w as i32).collect())
    }

    fn scratch(&self) -> Scratch {
        Scratch(Box::new(Handle::new(&self.live, Recipe::Scratch)))
    }

    fn work(&self, s: &Scratch) -> u64 {
        let mut l = self.l();
        let r = scratch_of(s).at(&mut l).and_then(|s| l.call_i64("walk_e_work", &[i(s)]));
        r.map_or(0, |w| w as u64)
    }

    fn keys(&self) -> Keys {
        Keys(Box::new(Arc::new(Handle::new(&self.live, Recipe::Keys))))
    }

    fn plan_key(&self, keys: &mut Keys, truth: &[bool], pack: &[(u32, u32)]) -> PlanKey {
        let keys = keys_of(keys).clone();
        let truth: Vec<u8> = truth.iter().map(|&t| t as u8).collect();
        let pack: Vec<u32> = pack.iter().flat_map(|&(id, n)| [id, n]).collect();
        let h = Arc::new(Handle::new(&self.live, Recipe::Key { keys, truth, pack }));
        let mut l = self.l();
        let hash = h.at(&mut l).and_then(|at| l.call_i64("walk_e_key_hash", &[i(at)]));
        drop(l);
        PlanKey(Box::new(Key { h, hash: hash.expect("a key of the walker's module") as u64 }))
    }

    fn profile(&self, keys: &Keys, key: &PlanKey) -> Option<Profile> {
        let (keys, key) = (keys_of(keys).clone(), handle_of::<Key>(key.0.as_any()).h.clone());
        let h = Handle::new(&self.live, Recipe::Profile { keys, key });
        let mut l = self.l();
        let made = h.at(&mut l).is_ok();
        drop(l);
        made.then(|| Profile(Arc::new(h)))
    }

    fn refuses(&self, p: &Profile) -> Option<String> {
        let mut l = self.l();
        let (world, p) = (l.world, profile_of(p).at(&mut l).ok()?);
        let n = l.call_i32("walk_e_refuses", &[i(world), i(p)]).ok().filter(|&n| n >= 0)?;
        Some(String::from_utf8_lossy(&l.out(n).ok()?).into_owned())
    }

    fn same_profile(&self, a: &Profile, b: &Profile) -> bool {
        self.compared(a, b).is_ok_and(|r| r >= 0 && r & 1 != 0)
    }

    fn same_funds(&self, a: &Profile, b: &Profile) -> bool {
        self.compared(a, b).is_ok_and(|r| r >= 0 && r & 2 != 0)
    }

    fn navigator(&self) -> Nav {
        let h = Handle::new(&self.live, Recipe::Nav { settings: Mutex::new([None; 3]) });
        let mut n = WasmNav { h, seen: NavSeen::default() };
        n.set(4, 0);
        Nav(Box::new(n))
    }

    fn step(
        &self,
        n: &mut Nav,
        s: &mut Scratch,
        p: &Profile,
        key: u64,
        view: &View,
        goals: &[u32],
        out: &mut Commands,
    ) {
        self.stepped(n, s, p, key, view, 0, goals, out)
    }

    fn engage(&self, n: &mut Nav, s: &mut Scratch, p: &Profile, key: u64, view: &View, e: &Engage, out: &mut Commands) {
        let mut w = Vec::with_capacity(wire::ENGAGE_WORDS);
        wire::put_engage(&mut w, e);
        self.stepped(n, s, p, key, view, 1, &w, out)
    }

    fn spent(&self, n: &Nav, _: &Scratch) -> u64 {
        n.0.as_any().downcast_ref::<WasmNav>().expect("a navigator of the walker's module").seen.spent
    }

    fn nearest_engaged(
        &self,
        s: &mut Scratch,
        view: &View,
        targets: &[Engage],
        radius: u32,
        prefer: Option<usize>,
        walk_out: &mut Vec<u32>,
    ) -> Option<Nearest> {
        let mut l = self.l();
        let (world, s) = (l.world, scratch_of(s).at(&mut l).ok()?);
        let mut v = std::mem::take(&mut l.view);
        v.clear();
        view.write(&mut v);
        let mut w = std::mem::take(&mut l.words);
        w.clear();
        for e in targets {
            wire::put_engage(&mut w, e);
        }
        let r = l.put([&v, &as_bytes(&w)]).and_then(|[va, ta]| {
            let prefer = prefer.map_or(-1, |p| p as i32);
            let args =
                [i(world), i(s), i(va), i(v.len() as u32), i(ta), i(targets.len() as u32), i(radius), Val::I32(prefer)];
            l.call_i32("walk_e_nearest", &args)
        });
        (l.view, l.words) = (v, w);
        let n = r.ok().filter(|&n| n >= 0)?;
        let w = l.out_words(n).ok()?;
        walk_out.clear();
        walk_out.extend_from_slice(&w[2..]);
        Some(Nearest { target: w[0] as usize, steps: w[1] })
    }

    fn reached_mobs(
        &self,
        s: &mut Scratch,
        from: u32,
        targets: &[ReachedMob],
        radius: u32,
        steps: bool,
        out: &mut Vec<Option<u32>>,
    ) {
        let mut w = Vec::with_capacity(targets.len() * wire::REACHED_WORDS);
        for m in targets {
            wire::put_reached(&mut w, m);
        }
        let mut l = self.l();
        let world = l.world;
        let r = scratch_of(s).at(&mut l).and_then(|s| Ok((s, l.put([&as_bytes(&w)])?))).and_then(|(s, [at])| {
            let args = [i(world), i(s), i(from), i(at), i(targets.len() as u32), i(radius), i(steps as u32)];
            l.call_i32("walk_e_reached", &args)
        });
        out.clear();
        match r.and_then(|n| l.out_words(n)) {
            Ok(w) => out.extend(w.into_iter().map(|s| (s != u32::MAX).then_some(s))),
            Err(_) => out.resize(targets.len(), None),
        }
    }

    fn reached_mobs_most(&self, targets: &[ReachedMob], radius: u32, steps: bool) -> u64 {
        let mut w = Vec::with_capacity(targets.len() * wire::REACHED_WORDS);
        for m in targets {
            wire::put_reached(&mut w, m);
        }
        let mut l = self.l();
        l.put([&as_bytes(&w)])
            .and_then(|[at]| {
                l.call_i64("walk_e_reached_most", &[i(at), i(targets.len() as u32), i(radius), i(steps as u32)])
            })
            .map_or(u64::MAX, |m| m as u64)
    }

    fn reachable(&self, s: &mut Scratch, from: u32, x: u32, y: u32, radius: u32) -> Option<u32> {
        let mut l = self.l();
        let world = l.world;
        let r = scratch_of(s)
            .at(&mut l)
            .and_then(|s| l.call_i64("walk_e_reachable", &[i(world), i(s), i(from), i(x), i(y), i(radius)]));
        r.ok().and_then(|n| u32::try_from(n).ok())
    }
}

impl Wasm {
    /// `walk_e_same_profile`'s answer on `a` and `b`.
    fn compared(&self, a: &Profile, b: &Profile) -> Result<i32, String> {
        let mut l = self.l();
        let (a, b) = (profile_of(a).at(&mut l)?, profile_of(b).at(&mut l)?);
        l.call_i32("walk_e_same_profile", &[i(a), i(b)])
    }

    /// A navigator's call (`walk_e_step`): a step toward `goals`, or (`engage` 1) the action `goals` holds.
    #[allow(clippy::too_many_arguments)]
    fn stepped(
        &self,
        n: &mut Nav,
        s: &mut Scratch,
        p: &Profile,
        key: u64,
        view: &View,
        engage: u32,
        goals: &[u32],
        out: &mut Commands,
    ) {
        let nav = nav_of(n);
        let mut l = self.l();
        let world = l.world;
        let held = (|| Ok::<_, String>((nav.h.at(&mut l)?, scratch_of(s).at(&mut l)?, profile_of(p).at(&mut l)?)))();
        let mut v = std::mem::take(&mut l.view);
        v.clear();
        view.write(&mut v);
        let r = held.and_then(|h| Ok((h, l.put([&v, &as_bytes(goals)])?))).and_then(|((nav, s, p), [va, ga])| {
            let args = [
                i(world),
                i(nav),
                i(s),
                i(p),
                Val::I64(key as i64),
                i(va),
                i(v.len() as u32),
                i(engage),
                i(ga),
                i(goals.len() as u32),
            ];
            l.call_i32("walk_e_step", &args)
        });
        l.view = v;
        let read =
            r.and_then(|n| if n < 0 { Err(format!("walk_e_step: {n}")) } else { l.out_words(n) }).and_then(|w| {
                let mut r = Words::new(&w);
                wire::commands(&mut r, out).map_err(|e| format!("{e:?}"))?;
                wire::nav(&mut r, &mut nav.seen).map_err(|e| format!("{e:?}"))
            });
        if read.is_err() {
            out.clear();
            out.outs.push(Out::NoRoute);
        }
    }
}
