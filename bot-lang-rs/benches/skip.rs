//! What a skipped tick costs in the runtime: the last run's inputs' versions asked and compared (`Watch::changed`),
//! with a host that tells a version from a table; and what watching a run costs over not watching it. By the inputs
//! the run read from, up to `MAX_INPUTS`. Then the lab's: a traced run watched, the same recorded (`Recorded`), and
//! every read's change told (`Watch::changes`).
//!
//!   cargo bench --bench skip

use bot_lang::api::{BUDGET, Command, CompareOp, Name};
use bot_lang::{Cx, Host, Inputs, MAX_INPUTS, Machine, Made, Program, Recorded, Value, Watch, Watched};
use std::hint::black_box;
use std::time::Instant;

/// A bot holding `items` things, each an input of its own; and its inventory, one more.
struct World {
    items: u64,
    versions: Vec<u64>,
    read: Vec<(u64, u64)>,
}

impl Inputs for World {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        out.append(&mut self.read);
    }

    fn version(&mut self, key: u64) -> u64 {
        self.versions[key as usize]
    }
}

impl Host for World {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "slot"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<u32>, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        self.read.push((0, self.versions[0]));
        let start = cx.list_start();
        for k in 0..self.items {
            let h = cx.handle(0, k);
            cx.push_item(h);
        }
        cx.list_from(start)
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, id: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        self.read.push((id + 1, self.versions[id as usize + 1]));
        Value::Num(id as f64)
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        let why = cx.text("go");
        Made::Packet { packet: cmd as u32, why, idle: false }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        _: CompareOp,
        _: f64,
    ) -> Option<bool> {
        None
    }

    fn def(&mut self, cx: &mut Cx<u32>, _: u8, _: i32, _: Name) -> Value<u32> {
        cx.text("Logs")
    }

    fn lookup(&mut self, _: &mut Cx<u32>, kind: u8, _: bool, _: &Value<u32>) -> Result<Value<u32>, Value<u32>> {
        Ok(Value::Def { kind, id: 1 })
    }

    fn lacks(&mut self, _: &mut Cx<u32>, _: &Value<u32>) -> Option<Value<u32>> {
        None
    }
}

const SUMS: &str = "export function onTick(): Action {
    let s = 0;
    for (const h of bot.inventory) s += h.x;
    return bot.walk(s, 1);
}
";

fn spread(mut runs: Vec<f64>) -> String {
    runs.sort_by(|a, b| a.total_cmp(b));
    format!("{:>6.0} {:>6.0} {:>6.0}", runs[0], runs[runs.len() / 2], runs[runs.len() - 1])
}

fn timed(mut f: impl FnMut()) -> String {
    const REPS: u32 = 20_000;
    f();
    spread(
        (0..9)
            .map(|_| {
                let t = Instant::now();
                for _ in 0..REPS {
                    f();
                }
                t.elapsed().as_nanos() as f64 / REPS as f64
            })
            .collect(),
    )
}

fn main() {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), SUMS.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|_| panic!("the script compiles"));
    let p = Program::load(&c.ir_json()).expect("a program");
    println!(
        "{:>6} | {:>20} | {:>20} | {:>20}",
        "inputs", "skip ns (min med max)", "run ns (min med max)", "watched run ns"
    );
    let mut lab = Vec::new();
    for inputs in [1, 4, 16, MAX_INPUTS, MAX_INPUTS + 1, 1000] {
        let items = inputs as u64 - 1;
        let mut host = World { items, versions: vec![7; inputs], read: Vec::new() };
        let mut m = Machine::new();
        let mut bot = m.start(&p, &mut host).expect("a start");
        let mut watch = Watch::new();
        m.tick_within(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false, BUDGET);
        assert_eq!(watch.blind(), inputs > MAX_INPUTS);
        let skip = timed(|| {
            black_box(watch.changed_within(&mut host, BUDGET));
        });
        let plain = timed(|| {
            host.read.clear();
            black_box(m.tick_within(&p, &mut bot, &mut host, false, BUDGET).work);
        });
        let watched = timed(|| {
            watch.clear();
            let mut w = Watched { host: &mut host, watch: &mut watch };
            black_box(m.tick_within(&p, &mut bot, &mut w, false, BUDGET).work);
        });
        let traced = timed(|| {
            watch.clear();
            let mut w = Watched { host: &mut host, watch: &mut watch };
            black_box(m.tick_within(&p, &mut bot, &mut w, true, BUDGET).work);
        });
        let mut notes = Vec::new();
        let recorded = timed(|| {
            watch.clear();
            notes.clear();
            let w = Watched { host: &mut host, watch: &mut watch };
            black_box(m.tick_within(&p, &mut bot, &mut Recorded::new(w, &mut notes), true, BUDGET).work);
        });
        let mut changed = Vec::new();
        let changes = timed(|| {
            changed.clear();
            watch.changes(&mut host, BUDGET, &mut changed);
            black_box(&changed);
        });
        println!("{inputs:>6} | {skip:>20} | {plain:>20} | {watched:>20}");
        lab.push(format!("{inputs:>6} | {traced:>20} | {recorded:>20} | {changes:>20}"));
    }
    println!("\n{:>6} | {:>20} | {:>20} | {:>20}", "inputs", "traced watched ns", "traced recorded ns", "changes ns");
    for l in lab {
        println!("{l}");
    }
    println!(
        "inputs: what the run read from, a thing held each and the inventory. Past {MAX_INPUTS} nothing is skipped."
    );
}
