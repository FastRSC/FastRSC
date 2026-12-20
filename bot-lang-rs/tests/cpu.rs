//! `bot.cpu` (`Name::CpuRemaining`, `Name::CpuUsed`): what the tick has taken of its limit, counted as it is charged,
//! the routes it bought with its work; and the watch's rule for it (`Watch::changed_within`): a tick runs again for
//! `remaining(n)` only when its answer would be another, and never for `used()`.

use bot_lang::api::{BUDGET, Command, CompareOp, EARN, Name, STEP, UNITS_PER_CPU, command_cost};
use bot_lang::{Changed, Cx, Host, Inputs, Machine, Made, Program, Value, Watch, Watched};

/// A host whose `bot.y` is a route: bought at `PRICE` beside the tick's work when the tick has that left, else not.
struct Lab {
    /// `bot.x`: how far the script counts.
    spin: f64,
    aside: u32,
    bought: u32,
    refused: u32,
    left: Vec<u32>,
    /// The facts the host was asked to compare.
    compared: Vec<Name>,
}

const PRICE: u32 = 12_000 * STEP;

impl Host for Lab {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "npc"
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        if name != Name::Y {
            return Value::Num(self.spin);
        }
        self.left.push(cx.left());
        if cx.left() < PRICE {
            self.refused += 1;
            return Value::Num(0.0);
        }
        self.aside += PRICE;
        self.bought += 1;
        Value::Num(1.0)
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, id: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        Value::Num(id as f64)
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        let why = cx.text("go");
        Made::Packet { packet: cmd as u32, why, idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        name: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        self.compared.push(name);
        Some(op.test(self.spin, rhs))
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

    fn aside(&mut self) -> u32 {
        std::mem::take(&mut self.aside)
    }
}

/// Nothing it answers changes while a test watches it.
impl Inputs for Lab {
    fn depended(&mut self, _: &mut Vec<(u64, u64)>) {}

    fn version(&mut self, _: u64) -> u64 {
        0
    }
}

fn lab() -> Lab {
    Lab { spin: 0.0, aside: 0, bought: 0, refused: 0, left: Vec::new(), compared: Vec::new() }
}

fn compile(src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

fn globals(m: &Machine<u32>, p: &Program, bot: &bot_lang::Bot<u32>) -> Vec<f64> {
    bot.globals().iter().map(|v| m.show(p, &lab(), v).parse().expect("a number")).collect()
}

const CPU: f64 = UNITS_PER_CPU as f64;

#[test]
fn used_rises_through_a_tick_as_it_is_charged_routes_and_all_and_remaining_is_the_limit_less_it() {
    // Reads used at its start, after a count to `bot.x`, after a route (`bot.y`), and last of all.
    let p = compile(
        "let a = 0;
let b = 0;
let c = 0;
let d = 0;
let had = 0;

export function onTick(): Action {
    a = bot.cpu.used();
    let k = 0;
    while (k < bot.x) k += 1;
    b = bot.cpu.used();
    const r = bot.y;
    c = bot.cpu.used();
    had = (bot.cpu.remaining(126) ? 1 : 0) + (bot.cpu.remaining(134.4) ? 2 : 0);
    d = bot.cpu.used();
    return bot.walk(r, k);
}
",
    );
    for trace in [false, true] {
        let mut m = Machine::new();
        let mut host = lab();
        host.spin = 100.0;
        let mut bot = m.start(&p, &mut host).expect("a start");
        let limit = 294 * UNITS_PER_CPU;
        let o = m.tick_within(&p, &mut bot, &mut host, trace, limit);
        assert!(!o.over && o.error().is_none());
        let took = (o.work + o.aside()) as f64;
        let [a, b, c, d, had] = globals(&m, &p, &bot)[..] else { panic!("five variables") };
        assert!(a > 0.0 && a * CPU < 10.0 * STEP as f64, "a few nodes in: {a}");
        assert!(b > a + 300.0 * STEP as f64 / CPU && b * CPU < 1500.0 * STEP as f64, "the count: {b}");
        assert!(
            c - b >= PRICE as f64 / CPU && (c - b) * CPU < (PRICE + 40 * STEP) as f64,
            "the route's price: {}",
            c - b
        );
        // The last reading is the tick's charge, but for what came after it: the assignment and the walk.
        let walk = (20 * STEP + command_cost(Command::Walk)) as f64;
        assert!(d * CPU <= took && took - d * CPU < walk, "{} of {took}", d * CPU);
        // 294 CPU, some 182.3 taken: 111.7 left.
        assert_eq!(had, 0.0, "neither 126 nor 134.4 left of {}", 294.0 - c);
        let mut wide = lab();
        wide.spin = 100.0;
        let mut bot = m.start(&p, &mut wide).expect("a start");
        m.tick_within(&p, &mut bot, &mut wide, trace, limit + 1300 * STEP);
        assert_eq!(globals(&m, &p, &bot)[4], 1.0, "18.2 more: 126 left, not 134.4");
        // Units, not time: the same again.
        let mut again = lab();
        again.spin = 100.0;
        let mut bot = m.start(&p, &mut again).expect("a start");
        m.tick_within(&p, &mut bot, &mut again, !trace, limit);
        assert_eq!(globals(&m, &p, &bot)[..4], [a, b, c, d]);
    }
}

#[test]
fn a_script_that_stops_while_anything_remains_is_never_stopped_and_one_step_more_is() {
    let careful = compile(
        "export function onTick(): Action {
    let k = 0;
    while (bot.cpu.remaining(1.6)) k += 1;
    return bot.walk(1, k);
}
",
    );
    let careless = compile(
        "export function onTick(): Action {
    let k = 0;
    while (bot.cpu.remaining(1.6) || k < bot.x) k += 1;
    return bot.walk(1, k);
}
",
    );
    for limit in [300 * STEP, 3000 * STEP, 7777 * STEP, BUDGET] {
        let mut m = Machine::new();
        let mut host = lab();
        let mut bot = m.start(&careful, &mut host).expect("a start");
        let o = m.tick_within(&careful, &mut bot, &mut host, false, limit);
        assert!(!o.over && o.sent().len() == 1, "within {limit}");
        // It stopped with less than the 1600 mCPU left it asked for, and a turn of the loop.
        assert!(o.work <= limit && limit - o.work <= 1600 + 10 * STEP, "{} of {limit}", o.work);
        // The same loop going on a thousand turns past nothing left: stopped at the limit.
        host.spin = 1e9;
        let mut bot = m.start(&careless, &mut host).expect("a start");
        let o = m.tick_within(&careless, &mut bot, &mut host, false, limit);
        assert!(o.over && o.work > limit && o.work < limit + 20 * STEP);
    }
}

type Ran = (u32, u32, Option<Changed>);

/// A tick as the engine runs it: the script only when a read of the last run would read differently.
#[allow(clippy::too_many_arguments)]
fn tick(
    p: &Program,
    m: &mut Machine<u32>,
    bot: &mut bot_lang::Bot<u32>,
    host: &mut Lab,
    watch: &mut Watch,
    ran: &mut Vec<Ran>,
    limit: u32,
    first: bool,
) {
    let changed = if first { None } else { watch.changed_within(host, limit) };
    if first || changed.is_some() {
        watch.clear();
        let o = m.tick_within(p, bot, &mut Watched { host, watch }, false, limit);
        ran.push((limit / EARN, o.sent()[0].packet, changed));
    }
}

/// Walks one way with a new route's 168 CPU left as it asks, another without.
const THRIFTY: &str = "export function onTick(): Action {
    if (bot.cpu.remaining(168)) return bot.walk(1, 1);
    return bot.walk(2, 2);
}
";

#[test]
fn a_watched_script_runs_again_for_remaining_only_when_its_answer_would_be_another() {
    let p = compile(THRIFTY);
    let mut m = Machine::new();
    let mut host = lab();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let mut watch = Watch::new();
    let mut ran: Vec<Ran> = Vec::new();
    // The bucket rising from one tick's earnings to eight, then full for a while: run again once, as 168 CPU and the
    // few units the call comes after are there.
    let wake = Some(Changed::Fact { on: None, name: Name::CpuRemaining });
    tick(&p, &mut m, &mut bot, &mut host, &mut watch, &mut ran, EARN, true);
    for ticks in 2..=8 {
        tick(&p, &mut m, &mut bot, &mut host, &mut watch, &mut ran, ticks * EARN, false);
    }
    for _ in 0..20 {
        tick(&p, &mut m, &mut bot, &mut host, &mut watch, &mut ran, BUDGET, false);
    }
    let walk = Command::Walk as u32;
    assert_eq!(ran, [(1, walk, None), (5, walk, wake)], "a run at the start, and one when the answer turned");
    // Spent again: once more as it turns back, and not while it stays so.
    ran.clear();
    for ticks in [6, 5, 4, 3, 2, 3, 4] {
        tick(&p, &mut m, &mut bot, &mut host, &mut watch, &mut ran, ticks * EARN, false);
    }
    assert_eq!(ran, [(4, walk, wake)]);
    // To the unit: 168 CPU and what the run had taken as it asked.
    ran.clear();
    let mut at = None;
    for limit in 168 * UNITS_PER_CPU..168 * UNITS_PER_CPU + 20 * STEP {
        tick(&p, &mut m, &mut bot, &mut host, &mut watch, &mut ran, limit, false);
        if at.is_none() && !ran.is_empty() {
            at = Some(limit - 168 * UNITS_PER_CPU);
        }
    }
    assert_eq!(ran.len(), 1);
    assert!(at.is_some_and(|used| used > 0 && used < 10 * STEP), "{at:?} units into the tick");
}

#[test]
fn bot_cpu_compared_with_a_number_is_the_runtimes_to_answer_not_the_hosts() {
    let p = compile(
        "let seen = 0;

export function onTick(): Action {
    seen = (bot.cpu.used() < 336 ? 1 : 0) + (0 <= bot.cpu.used() ? 2 : 0) + (bot.x > 3 ? 4 : 0);
    return bot.walk(1, 1);
}
",
    );
    let mut m = Machine::new();
    let mut host = lab();
    host.spin = 5.0;
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick(&p, &mut bot, &mut host, false);
    assert!(o.error().is_none());
    assert_eq!(globals(&m, &p, &bot), [7.0]);
    assert_eq!(host.compared, [Name::X], "bot.x alone asked of the host");
}

#[test]
fn used_alone_never_runs_a_watched_script_again() {
    let p = compile(
        "export function onTick(): Action {
    return bot.walk(1, bot.cpu.used() < 336 ? 1 : 2);
}
",
    );
    let mut m = Machine::new();
    let mut host = lab();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let mut watch = Watch::new();
    m.tick_within(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false, BUDGET);
    for limit in [1, 300 * STEP, 3000 * STEP, 12_000 * STEP, BUDGET] {
        assert_eq!(watch.changed_within(&mut host, limit), None, "within {limit}");
    }
}

#[test]
fn a_loop_on_remaining_is_one_read_and_wakes_as_each_of_its_answers_would() {
    // Counts while 42 CPU remain: thousands of answers, yes until the last.
    let p = compile(
        "export function onTick(): Action {
    let k = 0;
    while (bot.cpu.remaining(42)) k += 1;
    return bot.walk(1, 1);
}
",
    );
    let mut m = Machine::new();
    let mut host = lab();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let mut watch = Watch::new();
    let limit = 168 * UNITS_PER_CPU;
    let o = m.tick_within(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false, limit);
    assert!(!o.over && o.work > 84 * UNITS_PER_CPU);
    assert_eq!(watch.len(), 1, "one read, however often asked");
    // The same limit: every answer as it was. A unit more or less: the last yes, or the first no, another.
    let wake = Some(Changed::Fact { on: None, name: Name::CpuRemaining });
    assert_eq!(watch.changed_within(&mut host, limit), None);
    let (mut least, mut most) = (limit, limit);
    while watch.changed_within(&mut host, least - 1).is_none() {
        least -= 1;
    }
    while watch.changed_within(&mut host, most + 1).is_none() {
        most += 1;
    }
    assert!(most - least < 20 * STEP, "the same answers within a turn of the loop alone: {least} to {most}");
    assert_eq!(watch.changed_within(&mut host, least - 1), wake);
    assert_eq!(watch.changed_within(&mut host, most + 1), wake);
}

#[test]
fn the_compiler_takes_bot_cpus_two_methods_and_no_other_use_of_it() {
    let refused = |body: &str| {
        let mut files = bot_lang_compile::Files::new();
        files.insert("main.ts".to_owned(), format!("export function onTick(): Action {{\n    {body}\n}}\n"));
        let e = bot_lang_compile::compile(&files, "main.ts").err().expect("refused");
        e[0].message.clone()
    };
    assert_eq!(refused("const c = bot.cpu; return idle();"), "Call bot.cpu.remaining(n) or bot.cpu.used().");
    assert_eq!(refused("const c = bot.cpu.used; return idle();"), "Call bot.cpu.used(…).");
    assert_eq!(refused("const c = bot.cpu.bucket; return idle();"), "bot.cpu has no bucket.");
    assert_eq!(refused("const c = bot.cpu.limit(); return idle();"), "bot.cpu has no limit.");
    assert!(refused("const c = bot.cpu.remaining(); return idle();").contains("bot.cpu.remaining"));
    assert!(refused("const c = bot.cpu.used(1); return idle();").contains("bot.cpu.used"));
}
