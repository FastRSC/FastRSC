//! A tick within a limit (`Machine::tick_within`): its work and what the host takes beside it (`Host::aside`, a new
//! route's price) count against the limit together; a tick past it is over: it sends nothing, what it took until
//! then is its work, and undone (`Machine::undo`) its variables are as they were, as if it had not run.

use bot_lang::api::{BUDGET, Command, CompareOp, Name, STEP};
use bot_lang::{Cx, Host, Machine, Made, Program, Value};

/// A host whose `bot.y` is a route: bought at `PRICE` beside the tick's work when the tick has that left, else not.
struct Lab {
    /// `bot.x`: how far the script counts.
    spin: f64,
    aside: u32,
    bought: u32,
    refused: u32,
    left: Vec<u32>,
    /// What each fact read costs beside the read.
    heavy: u32,
}

const PRICE: u32 = 12_000 * STEP;

impl Host for Lab {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "npc"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        cx.charge(self.heavy);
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
        cx: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        cx.charge(self.heavy);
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

fn lab() -> Lab {
    Lab { spin: 0.0, aside: 0, bought: 0, refused: 0, left: Vec::new(), heavy: 0 }
}

fn compile(src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

/// Counts to `bot.x`, having written its variables first, then walks.
const WRITER: &str = "let ticks = 0;
let said = \"none\";
let seen = [0];

export function onTick(): Action {
    ticks += 1;
    said = `tick ${ticks}`;
    seen = [...seen, ticks];
    let k = 0;
    while (k < bot.x) k += 1;
    return bot.walk(ticks, k);
}
";

fn shown(m: &Machine<u32>, p: &Program, bot: &bot_lang::Bot<u32>) -> Vec<String> {
    bot.globals().iter().map(|v| m.show(p, &lab(), v)).collect()
}

#[test]
fn a_tick_past_its_limit_sends_nothing_and_undone_leaves_its_variables_as_they_were() {
    let p = compile(WRITER);
    for trace in [false, true] {
        let mut m = Machine::new();
        let mut host = lab();
        let mut bot = m.start(&p, &mut host).expect("a start");
        // Within the limit: as a tick without one.
        let o = m.tick_within(&p, &mut bot, &mut host, trace, 3000 * STEP);
        let once = o.work;
        assert!(!o.over && o.error().is_none() && o.wrote && o.sent().len() == 1 && once < 200 * STEP, "{once}");
        assert_eq!(shown(&m, &p, &bot), ["1", "tick 1", "0,1"]);
        let kept = bot.kept();
        // Told to count past it.
        host.spin = 100_000.0;
        let before = shown(&m, &p, &bot);
        let o = m.tick_within(&p, &mut bot, &mut host, trace, 3000 * STEP);
        assert!(o.over && o.sent().is_empty(), "{:?} {} {}", o.error(), o.work, o.sent().len());
        assert!(o.work > 3000 * STEP && o.work < (3000 + 20) * STEP, "what it took until it stopped: {}", o.work);
        assert!(o.error().is_some_and(|e| e.message.starts_with("More than 8 shares of work")));
        assert_eq!(shown(&m, &p, &bot), ["2", "tick 2", "0,1,2"], "what it wrote until then");
        m.undo(&mut bot);
        assert_eq!(shown(&m, &p, &bot), before, "its writes put back");
        assert_eq!(bot.kept(), kept);
        // The next tick is the second, not the third.
        host.spin = 0.0;
        let o = m.tick_within(&p, &mut bot, &mut host, trace, 3000 * STEP);
        assert!(!o.over && o.sent().len() == 1);
        assert_eq!(shown(&m, &p, &bot), ["2", "tick 2", "0,1,2"]);
        // No limit given is the tick's whole budget.
        host.spin = 100_000.0;
        let o = m.tick(&p, &mut bot, &mut host, trace);
        assert!(o.over && o.work > BUDGET && o.work < BUDGET + 20 * STEP);
    }
}

/// A tick whose CPU runs out while it tests facts (an `if` on what the host answers) stops as any other: the work the
/// test took past the limit is its work, and nothing is sent.
#[test]
fn a_tick_that_runs_out_inside_a_test_of_facts_is_over() {
    let p = compile(
        "export function onTick(): Action {
    if (bot.x && bot.y) return bot.walk(1, 2);
    return idle();
}
",
    );
    for trace in [false, true] {
        let mut m = Machine::new();
        let mut host = lab();
        let mut bot = m.start(&p, &mut host).expect("a start");
        host.spin = 10.0;
        let o = m.tick_within(&p, &mut bot, &mut host, trace, 3000 * STEP);
        assert!(!o.over && o.sent().len() == 1, "within its limit: {:?}", o.error());
        host.heavy = 4000 * STEP;
        let o = m.tick_within(&p, &mut bot, &mut host, trace, 3000 * STEP);
        assert!(o.sent().is_empty() && o.error().is_some() && o.work > 3000 * STEP, "{:?} {}", o.error(), o.work);
    }
}

#[test]
fn a_routes_price_counts_against_the_limit_with_the_work_and_one_it_does_not_cover_is_not_bought() {
    let p = compile(
        "export function onTick(): Action {
    let k = 0;
    while (k < bot.x) k += 1;
    const got = bot.y;
    let j = 0;
    while (j < 1000) j += 1;
    return got > 0 ? bot.walk(k, j) : idle();
}
",
    );
    for trace in [false, true] {
        let mut m = Machine::new();
        let mut host = lab();
        let mut bot = m.start(&p, &mut host).expect("a start");
        // The whole budget: the route bought, and the tick's work is its own, the price beside it.
        let o = m.tick(&p, &mut bot, &mut host, trace);
        let work = o.work;
        assert!(!o.over && o.aside() == PRICE && work > 3000 * STEP && work < 9000 * STEP, "{work}");
        assert!(host.left[0] > BUDGET - 100 * STEP);
        // A limit of the price and the work: just enough.
        let o = m.tick_within(&p, &mut bot, &mut host, trace, PRICE + work);
        assert!(!o.over && o.work == work && o.aside() == PRICE && o.sent().len() == 1);
        // A unit less: the route is bought, and the work after it goes past the limit. The route stays bought.
        let o = m.tick_within(&p, &mut bot, &mut host, trace, PRICE + work - 1);
        assert!(o.over && o.aside() == PRICE && o.sent().is_empty());
        assert_eq!(host.bought, 3);
        // Less than the price left when it is asked for: not bought, nothing taken, and the tick goes on.
        let o = m.tick_within(&p, &mut bot, &mut host, trace, PRICE - 1);
        assert!(!o.over && o.aside() == 0 && o.sent().len() == 1, "idle sent");
        assert_eq!((host.bought, host.refused), (3, 1));
        assert!(o.work < work, "the tick is charged its work alone: {}", o.work);
        // Work before the route leaves less for it.
        host.spin = 1000.0;
        let o = m.tick_within(&p, &mut bot, &mut host, trace, PRICE + 10000 * STEP);
        assert!(!o.over && o.aside() == 0);
        assert_eq!(host.refused, 2);
        assert!(*host.left.last().expect("asked") < PRICE);
    }
}

#[test]
fn a_variable_written_and_written_back_is_written_but_not_changed() {
    let p = compile(
        "let busy = false;
let note = 'a';
let n = 0;

export function onTick(): Action {
    busy = true;
    note = note + 'b';
    if (bot.x > 0) n += 1;
    note = 'a';
    busy = false;
    return bot.walk(1, 1);
}
",
    );
    let mut m = Machine::new();
    let mut host = lab();
    let mut bot = m.start(&p, &mut host).expect("a start");
    // Each variable back where it was, a text too: nothing for the next tick to run for.
    let o = m.tick(&p, &mut bot, &mut host, false);
    assert!(o.wrote && !o.changed);
    // One left with another value.
    host.spin = 1.0;
    let o = m.tick(&p, &mut bot, &mut host, false);
    assert!(o.wrote && o.changed);
}
