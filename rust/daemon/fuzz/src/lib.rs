//! A world's packet handlers fuzzed (rust/server/fuzz/README.md): two players of a world of the data root, the
//! translated plugins installed, each sent frames of any bytes through its family's decoder and the handlers as the
//! game thread hands them, ticks and view updates between them. A fault is the player's failed tick, as the server's
//! guard takes it; a panic, or a fault the guard does not take (a Java `Error`), stops the world: a crash.
//!
//! It needs the data root, named by `FASTRSC_DATA_ROOT`: the nightly's private input (docs/fuzzing.md).
//!
//! Under the fuzzer ([`init`]) each conf's world is booted and installed once, and each input runs in a fork of the
//! process ([`snapshot`]): on a copy of that world as installed, so that one input's world is every other's.

#[path = "../../../server/tests/support/mod.rs"]
pub mod support;

#[path = "../../../server/tests/support/packet_run.rs"]
pub mod packet_run;

pub mod lives;

use fastrsc_content_api::exec::{self, Listed};
use fastrsc_server::action::CoreTriggers;
use fastrsc_server::boot::{self, Loaded};
use fastrsc_server::model::GameWorld;
use fastrsc_server::net::Frame;
use fastrsc_server::player::packets::{self, Cx, Packets};
use fastrsc_server::player::player_tick;
use fastrsc_server::plugin_census::Instance;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::rng::{Streams, purpose};
use fastrsc_server::view::ViewUpdater;
use packet_run::Run;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Arc;

/// The confs a world is built of: the two realms the vectors play on.
const CONFS: [&str; 3] = ["rsccabbage.conf", "uranium.conf", "rsccoleslaw.conf"];
/// A client of each family, by its version.
const VERSIONS: [i32; 13] = [10009, 38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235];

struct Booted {
    loaded: Loaded,
    census: Vec<Instance>,
}

thread_local! {
    static BOOTED: RefCell<HashMap<usize, Rc<Booted>>> = RefCell::new(HashMap::new());
    /// Each conf's world as installed, with the lines it writes: what each input's fork starts from. Never dropped:
    /// the names its plugins' streams leak stay held to the process's end, where the leak check looks.
    static INSTALLED: ManuallyDrop<RefCell<HashMap<usize, (Run, support::Out)>>> =
        ManuallyDrop::new(RefCell::new(HashMap::new()));
}

fn booted(conf: usize) -> Rc<Booted> {
    BOOTED.with(|b| {
        b.borrow_mut()
            .entry(conf)
            .or_insert_with(|| {
                let root = support::common::data_root().expect("the data root");
                let loaded = boot::load(&root, CONFS[conf], &BTreeMap::new()).expect("the conf loads");
                let census = loaded.census.clone();
                Rc::new(Booted { loaded, census })
            })
            .clone()
    })
}

/// A fresh world of `conf` with the plugins installed, as `ContentVectors.content` builds one.
fn run(conf: usize, out: &support::Out) -> Run {
    let b = booted(conf);
    let config = b.loaded.config.clone();
    let tick = config.game.game_tick;
    let mut world =
        GameWorld::new(config, b.loaded.image.clone(), Streams::seeded(support::SEED), support::CLOCK_ORIGIN, tick);
    support::log_to(&mut world, out);
    let order = world.streams.stream(purpose::PLUGIN_ORDER, 0);
    let mut plugins = Vec::with_capacity(b.census.len());
    for i in &b.census {
        let place =
            if i.triggers.is_empty() { 0 } else { 1 + world.streams.next_int_below(order, i32::MAX).expect("a draw") };
        plugins.push((i.clone(), place));
    }
    world.content = Rc::new(CoreTriggers { natives: fastrsc_server::player::commands::natives(false) });
    exec::install(&mut world, &Listed::of(&plugins), fastrsc_content::table::make, false)
        .expect("the content installs");
    let packets = Packets::of(Arc::new(b.loaded.keys.clone()));
    let updater = ViewUpdater::new(&world);
    let recorder: Rc<dyn fastrsc_server::action::Native> =
        Rc::new(packet_run::Recorder { out: out.clone(), blocks: Rc::default() });
    Run {
        world,
        packets,
        players: [None; packet_run::PLAYERS],
        blocks: Rc::default(),
        written: HashMap::new(),
        watched: Vec::new(),
        recorder,
        extended: false,
        scripted: false,
        updater,
    }
}

/// Places the vectors' scripts use: Lumbridge's and Varrock's and the wilderness's.
const PLACES: [(i32, i32); 4] = [(220, 440), (120, 648), (130, 504), (215, 300)];

/// Boots every conf and installs its world, and sets up the forks: what the fuzzer calls before the first input.
pub fn init() {
    // The room a plugin's recursion has, as the game thread's (fastrsc_server::stack): one that would spend it fails
    // the plugin with a StackOverflowError, as on the game thread, and only a recursion outside any plugin's facade
    // call runs out of the stack. This thread's is Linux's default, 8 MB.
    fastrsc_server::stack::sized(8 << 20, 2 << 20);
    for conf in 0..CONFS.len() {
        let out: support::Out = Rc::default();
        let r = run(conf, &out);
        INSTALLED.with(|i| i.borrow_mut().insert(conf, (r, out)));
    }
    snapshot::init();
}

/// `[conf, version of player 0, version of player 1, place]`, then commands, each a byte whose bit 7 picks the player
/// and whose low two bits the command: `0` a frame (`opcode, length byte, payload`; bit 2 a hosted command, bit 3 a
/// map control's), `1` a tick, `2` an item given (`id u16, amount u8`), `3` a stat set (`skill, level`).
///
/// After [`init`], on a fork of its conf's installed world; else on a world installed for it.
pub fn world_packets(data: &[u8]) {
    if data.len() < 4 {
        return;
    }
    let conf = usize::from(data[0]) % CONFS.len();
    if !snapshot::ready() {
        let out: support::Out = Rc::default();
        play(&mut run(conf, &out), &out, data);
        return;
    }
    let on_installed = || {
        INSTALLED.with(|i| {
            let mut i = i.borrow_mut();
            let (r, out) = i.get_mut(&conf).expect("every conf installed at init");
            play(r, out, data);
        })
    };
    if snapshot::in_fork(on_installed) {
        return;
    }
    // The fork crashed: on the process's own world the input crashes the process, where the fuzzer reports it.
    on_installed();
    panic!("an input that ended its fork abnormally ran through on the world it was forked from");
}

fn play(r: &mut Run, out: &support::Out, data: &[u8]) {
    let (x, y) = PLACES[usize::from(data[3]) % PLACES.len()];
    for (k, v) in [data[1], data[2]].iter().enumerate() {
        let version = VERSIONS[usize::from(*v) % VERSIONS.len()];
        r.exec(out, &["player", &k.to_string(), &(x + k as i32).to_string(), &y.to_string(), &version.to_string()]);
    }
    let mut at = 4;
    let mut ticks = 0;
    while at < data.len() && ticks < 48 {
        let op = data[at];
        at += 1;
        let k = usize::from(op >> 7);
        let p = r.players[k].expect("a player made");
        match op & 3 {
            0 => {
                if data.len() - at < 2 {
                    break;
                }
                let (opcode, n) = (i32::from(data[at]), usize::from(data[at + 1]).min(data.len() - at - 2));
                let payload = data[at + 2..at + 2 + n].to_vec();
                at += 2 + n;
                let family = r.world.player(p).profile.family;
                let length = if family == Family::R235 && n + 1 < 160 { n as i32 + 1 } else { n as i32 };
                let mut frame = Frame::read(opcode, payload, length, true);
                frame.hosted = op & 4 != 0;
                frame.map = op & 8 != 0 && !frame.hosted;
                r.world.player_mut(p).incoming.push_back(frame);
            }
            2 => {
                if data.len() - at < 3 {
                    break;
                }
                let id = i32::from(u16::from_be_bytes([data[at], data[at + 1]]) % 1500);
                let amount = i32::from(data[at + 2]) + 1;
                at += 3;
                r.exec(out, &["inv", &k.to_string(), &id.to_string(), &amount.to_string(), "0", "0"]);
            }
            3 => {
                if data.len() - at < 2 {
                    break;
                }
                let skill = usize::from(data[at]) % r.world.skills.count();
                let level = i32::from(data[at + 1] % 100) + 1;
                at += 2;
                let q = r.world.player_mut(p);
                q.level[skill] = level;
                q.max_level[skill] = level;
            }
            _ => {
                tick(r);
                ticks += 1;
            }
        }
        out.borrow_mut().clear();
    }
    tick(r);
}

/// A fault the server's tick takes: what `GameServer.guard` counts as a failed tick, or contains. Any other stops
/// the world.
fn taken(what: &str, r: Result<(), fastrsc_server::fault::Fault>) {
    if let Err(e) = r {
        assert!(e.is_runtime(), "{what} stopped the world: {e}");
    }
}

/// The phases of `GameServer.tick` the players' packets reach: the world's events, the NPCs, each player's tick
/// (its packets handled), the view updates.
fn tick(r: &mut Run) {
    taken("the events", r.world.run_non_player_events());
    r.world.events.cleanup();
    taken("the NPCs", fastrsc_server::npc::npc_ai::process(&mut r.world));
    for p in r.players.into_iter().flatten() {
        let mut seams = Seams;
        let mut cx = Cx { packets: &r.packets, seams: &mut seams };
        let ticked = player_tick::process_tick(&mut r.world, p, &mut cx);
        if ticked.is_err() {
            r.world.stop_player_events(p);
        }
        taken("a player's tick", ticked);
    }
    r.updater.start_updates(&mut r.world);
    for p in r.players.into_iter().flatten() {
        taken("a view update", r.updater.send_update_packets(&mut r.world, p));
    }
    for p in r.players.into_iter().flatten() {
        let q = r.world.player_mut(p);
        q.mob.has_moved = false;
        q.mob.teleporting = false;
        q.mob.sprite_changed = false;
        q.appearance_changed = false;
        drop(q.out.take());
    }
    r.world.advance_tick();
}

/// The server's seams as the vectors' world has them, the generic log the world's own.
struct Seams;

impl fastrsc_server::login::world_entry::Seams for Seams {}

impl packets::Seams for Seams {
    fn as_entry(&mut self) -> &mut dyn fastrsc_server::login::world_entry::Seams {
        self
    }
}

/// Each input in a fork of the process, on its copy of what the process holds: the worlds as installed, which the
/// process itself never plays on. The fork's coverage comes back through memory shared with it, the sanitizer's
/// counters added to the process's own, where the fuzzer reads them once the input is done.
#[cfg(fuzzing)]
mod snapshot {
    use std::io::{Error, ErrorKind};
    use std::sync::OnceLock;

    unsafe extern "C" {
        /// The linker's bounds of the section the sanitizer's 8-bit edge counters are in (cargo-fuzz's
        /// `-sanitizer-coverage-inline-8bit-counters`), the one the fuzzer reads.
        static mut __start___sancov_cntrs: u8;
        static mut __stop___sancov_cntrs: u8;
    }

    /// The memory a fork writes its counters into, shared with the process.
    static SHARED: OnceLock<usize> = OnceLock::new();

    fn counters() -> (*mut u8, usize) {
        let start = &raw mut __start___sancov_cntrs;
        let stop = &raw mut __stop___sancov_cntrs;
        (start, stop as usize - start as usize)
    }

    pub fn init() {
        SHARED.get_or_init(|| {
            let (_, len) = counters();
            // SAFETY: a fresh anonymous mapping, never unmapped.
            let at = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len.max(1),
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED | libc::MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };
            assert!(at != libc::MAP_FAILED, "the counters' shared memory: {}", Error::last_os_error());
            at as usize
        });
    }

    pub fn ready() -> bool {
        SHARED.get().is_some()
    }

    static ALT_STACK: std::sync::Once = std::sync::Once::new();

    /// The fuzzer's handler of SIGSEGV run on a stack of its own: on the one a stack overflow spent there is no room
    /// for it, and the kernel kills the process (a fork's core then holds the wait past the timeout) with no report
    /// and no input written. libFuzzer installs it without one after the target's init, so this runs at the first
    /// input; a fork inherits both.
    fn alt_stack() {
        const SIZE: usize = 1 << 20;
        // SAFETY: a fresh anonymous mapping, never unmapped, made this thread's alternate signal stack; the handler
        // set again is the one installed, with SA_ONSTACK added.
        unsafe {
            let at = libc::mmap(
                std::ptr::null_mut(),
                SIZE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            assert!(at != libc::MAP_FAILED, "the signal stack: {}", Error::last_os_error());
            let stack = libc::stack_t { ss_sp: at, ss_flags: 0, ss_size: SIZE };
            assert!(libc::sigaltstack(&stack, std::ptr::null_mut()) == 0, "sigaltstack: {}", Error::last_os_error());
            let mut action: libc::sigaction = std::mem::zeroed();
            assert!(libc::sigaction(libc::SIGSEGV, std::ptr::null(), &mut action) == 0, "sigaction");
            action.sa_flags |= libc::SA_ONSTACK;
            assert!(libc::sigaction(libc::SIGSEGV, &action, std::ptr::null_mut()) == 0, "sigaction");
        }
    }

    /// Runs `play` in a fork, which then ends; whether it ended as it should, its coverage added to the process's.
    /// A fork the process outlives is killed: one still running when the fuzzer stops the process for a timeout.
    pub fn in_fork(play: impl FnOnce()) -> bool {
        ALT_STACK.call_once(alt_stack);
        let shared = *SHARED.get().expect("init") as *mut u8;
        let (start, len) = counters();
        // SAFETY: the fork runs this thread alone; the fuzzer's other thread, which samples the memory used, holds
        // no lock the fork takes.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork: {}", Error::last_os_error());
        if pid == 0 {
            // SAFETY: the counters are the section's bytes; the shared memory is `len` bytes.
            unsafe {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                std::ptr::write_bytes(start, 0, len);
            }
            play();
            // SAFETY: as above; `_exit` skips the process's exit handlers, which are the fuzzer's.
            unsafe {
                std::ptr::copy_nonoverlapping(start, shared, len);
                libc::_exit(0)
            }
        }
        let mut status = 0;
        // SAFETY: the fork's pid; a signal (the fuzzer's timer) interrupts the wait, which goes on.
        while unsafe { libc::waitpid(pid, &mut status, 0) } != pid {
            let e = Error::last_os_error();
            assert_eq!(e.kind(), ErrorKind::Interrupted, "waitpid: {e}");
        }
        if !libc::WIFEXITED(status) || libc::WEXITSTATUS(status) != 0 {
            return false;
        }
        for i in 0..len {
            // SAFETY: both are `len` bytes.
            unsafe { *start.add(i) = (*start.add(i)).saturating_add(*shared.add(i)) };
        }
        true
    }
}

/// Outside the fuzzer: each input on a world installed for it.
#[cfg(not(fuzzing))]
mod snapshot {
    pub fn init() {}

    pub fn ready() -> bool {
        false
    }

    pub fn in_fork(play: impl FnOnce()) -> bool {
        play();
        true
    }
}
