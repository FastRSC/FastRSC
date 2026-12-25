//! `FakeBots`'s watch (web's test fixture FakeBots.java:57-145): hosted bots for a demo of the bots pages, on an
//! endpoint's map links, each watched bot's parts each tick as the engine hub would post them ([`BotWatch`]): its
//! state, its turn's CPU, a chat line now and then, its variables when asked, and its status and log (a kill counted
//! every third tick, logged every fifth), to its page and its owner's list. Its memory asks stay the test's
//! (FakeBots.java:149-336), over the twin's `memory`. A deliberate deviation (design §2, D-hosted-engine).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use fastrsc_java::random::{Lcg, Random};
use fastrsc_map::json::Node;
use fastrsc_server::net::bot_watch::{self, ASK, BotWatch, FRESH, Part};
use fastrsc_server::net::engine_frames::{
    STATE_FAULTED, STATE_RUNNING, STATE_STOPPED, TURN_LATE, TURN_RAN, TURN_SAT_OUT,
};

/// A bot of the endpoint's realm: its character, its world, its state (`running`, …) and why.
#[derive(Clone, Debug)]
pub struct Bot {
    pub name: String,
    pub world: i32,
    pub state: String,
    pub why: String,
}

impl Bot {
    /// The bots of `json`, a list of `{"name", "world", "state", "why"}`.
    pub fn list(json: &str) -> Result<Vec<Bot>, String> {
        let n = Node::parse(json).map_err(|e| format!("{e:?}"))?;
        Ok(n.elements()
            .map(|b| Bot {
                name: b.path("name").as_string_or(""),
                world: b.path("world").as_int_or(0),
                state: b.path("state").as_string_or(""),
                why: b.path("why").as_string_or(""),
            })
            .collect())
    }
}

const SAID: [&str; 7] = [
    "Selling lobsters 150 ea",
    "Anyone got a spare pickaxe?",
    "lol",
    "gz",
    "Buying iron ore",
    "Where is the bank?",
    "Nice weather",
];
const GAME: [&str; 5] = [
    "You catch a lobster.",
    "You manage to mine some copper.",
    "You need a tinderbox to light a fire.",
    "You eat the shrimp.",
    "Your inventory is too full.",
];
/// The templates of the bots' program: a status's line and a log entry's.
const TEMPLATES: &str = "[[\"Killed **\",\"** \",\"s\"],[\"Banked `\",\"` *lobsters*\"]]";
const TICK: Duration = Duration::from_millis(640);

/// The bots ticking until dropped.
pub struct FakeBots {
    stopped: Arc<AtomicBool>,
    watch: Arc<BotWatch>,
}

impl FakeBots {
    /// `bots` watched on `watch` from now on.
    pub fn start(watch: Arc<BotWatch>, bots: Vec<Bot>) -> Result<FakeBots, String> {
        let stopped = Arc::new(AtomicBool::new(false));
        let mut ticks = Ticks { watch: watch.clone(), bots, rng: Lcg::new(11), vars_asked: HashMap::new(), tick: 0 };
        let stop = stopped.clone();
        std::thread::Builder::new()
            .name("fake bots".into())
            .spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(TICK);
                    ticks.tick();
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(FakeBots { stopped, watch })
    }
}

impl Drop for FakeBots {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.watch.close();
    }
}

struct Ticks {
    watch: Arc<BotWatch>,
    bots: Vec<Bot>,
    rng: Lcg,
    vars_asked: HashMap<String, i64>,
    tick: i32,
}

impl Ticks {
    fn tick(&mut self) {
        self.tick += 1;
        let tick = self.tick;
        let mut parts = Vec::new();
        for b in &self.bots {
            let folded = bot_watch::fold(&b.name);
            if !self.watch.watched(&folded) && !self.watch.listed(&folded) {
                continue;
            }
            let now = self.watch.nanos();
            let took = self.watch.take(&folded, now, self.vars_asked.get(&folded).copied().unwrap_or(i64::MIN));
            let fresh = took & FRESH != 0;
            let vars = (took & ASK != 0).then(|| {
                self.vars_asked.insert(folded.clone(), now);
                vars(b, tick)
            });
            let running = b.state == "running";
            let state = match (fresh, b.state.as_str()) {
                (false, _) => 0,
                (true, "running") => STATE_RUNNING,
                (true, "faulted") => STATE_FAULTED,
                (true, _) => STATE_STOPPED,
            };
            let (mut turn, mut taken, mut bucket) = (0, 0, 0);
            if running {
                let r = self.rng.next_int_bound(20);
                turn = match r {
                    0 => TURN_SAT_OUT,
                    1 => TURN_LATE,
                    _ => TURN_RAN,
                };
                taken = if turn == TURN_SAT_OUT { 0 } else { 400 + i64::from(self.rng.next_int_bound(9000)) };
                bucket = 180_000 + i64::from(self.rng.next_int_bound(60_000));
            }
            let mut lines = Vec::new();
            if running && self.rng.next_int_bound(4) == 0 {
                let said = GAME[self.rng.next_int_bound(GAME.len() as i32) as usize];
                lines.push(["game".to_string(), String::new(), said.to_string()]);
            }
            if self.rng.next_int_bound(9) == 0 {
                let said = SAID[self.rng.next_int_bound(SAID.len() as i32) as usize];
                lines.push(["public".to_string(), "Zezima".to_string(), said.to_string()]);
            }
            if self.rng.next_int_bound(40) == 0 {
                lines.push(["pm".to_string(), "Lynx".to_string(), "u there?".to_string()]);
            }
            let status = (running && (fresh || tick % 3 == 0)).then(|| status(tick / 3));
            let log = if running && tick % 5 == 0 { vec![entry(tick)] } else { Vec::new() };
            if state == 0 && turn == 0 && lines.is_empty() && vars.is_none() && status.is_none() && log.is_empty() {
                continue;
            }
            parts.push(Part {
                name: folded,
                world: b.world,
                tick,
                full: fresh,
                state,
                why: if fresh { b.why.clone() } else { String::new() },
                turn,
                taken,
                bucket,
                lines,
                vars,
                status,
                log_whole: fresh,
                log: Some(log),
                program: fresh.then(|| "fake".to_string()),
                templates: fresh.then(|| TEMPLATES.to_string()),
            });
        }
        self.watch.post(parts);
    }
}

/// A status of `kills` kills, a line of template 0, as `BotNotes.status` reads it.
fn status(kills: i32) -> String {
    format!("{{\"md\":true,\"lines\":[{{\"t\":0,\"v\":[{kills},{{\"def\":\"npc\",\"id\":62,\"name\":\"Goblin\"}}]}}]}}")
}

/// A log entry of tick `tick`, a line of template 1, as `BotNotes.entry` reads it.
fn entry(tick: i32) -> String {
    format!("{{\"tick\":{tick},\"md\":true,\"line\":{{\"t\":1,\"v\":[{}]}}}}", tick * 3)
}

/// A script's variables as the engine shows them: each by `file#name`, its value as a template shows it.
fn vars(b: &Bot, tick: i32) -> String {
    let file = format!("scripts/{}.ts", b.name.to_lowercase());
    let q = |s: &str| fastrsc_map::json::Value::Str(s.to_string()).to_json();
    format!(
        "{{{}:{},{}:{},{}:{},\"scripts/lib/walk.ts#lastPath\":{},{}:{{\"x\":418,\"z\":486}},{}:{}}}",
        q(&format!("{file}#state")),
        q(if tick % 30 < 20 { "fishing" } else { "banking" }),
        q(&format!("{file}#caught")),
        tick / 3,
        q(&format!("{file}#trips")),
        tick / 90,
        q(&format!("[{}, {}]", 120 + tick % 7, 648 - tick % 5)),
        q(&format!("{file}#spot")),
        q(&format!("{file}#target")),
        q(if tick % 2 == 0 { "Fishing spot" } else { "null" }),
    )
}
