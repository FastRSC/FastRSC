//! The skip (`Watch`): a tick runs its script again just when an input the last run read from has another version, the
//! first such read named; it asks the host no question of the script's to find out; and a run that read from more
//! inputs than `MAX_INPUTS` is not skipped.

use bot_lang::api::{BUDGET, Command, CompareOp, Name};
use bot_lang::{
    Changed, Cx, Host, Inputs, Lin, MAX_INPUTS, Machine, Made, Operand, Other, Program, Test, Value, Watch, Watched,
};
use std::collections::BTreeMap;

/// A host of a bot holding `items` things, each a handle of kind 0. Its inputs: `INVENTORY`; the bot's own facts, each
/// by its name; a thing's facts, by `THING` and the thing. An input's version is `versions`' for it, 0 at the start,
/// and a fact's answer: a Tick for a tick's.
struct World {
    items: u64,
    /// Whether it takes a test of the bot's facts as one input (`Host::tested`), each by `TESTED` and its place.
    takes: bool,
    tests: Vec<Taken>,
    versions: BTreeMap<u64, u64>,
    read: Vec<(u64, u64)>,
    /// The script's questions answered, and the versions told.
    asked: u32,
    told: u32,
    /// The names the trace's words asked (`Host::shown`).
    shown: u32,
}

const INVENTORY: u64 = 1 << 32;
const THING: u64 = 2 << 32;
const TESTED: u64 = 3 << 32;

/// A test taken: a fact of the bot's by its name, with its operation; compared with another or a number, or truthy.
struct Taken {
    a: (Name, Option<Lin>),
    op: Option<CompareOp>,
    b: Result<(Name, Option<Lin>), f64>,
}

impl Taken {
    fn holds(&self, versions: &BTreeMap<u64, u64>) -> bool {
        let num = |(name, lin): (Name, Option<Lin>)| {
            let n = versions.get(&(name as u64)).copied().unwrap_or(0) as f64;
            lin.map_or(n, |l| l.apply(n))
        };
        let a = num(self.a);
        match self.op {
            None => a != 0.0,
            Some(op) => op.test(a, self.b.map_or_else(|k| k, num)),
        }
    }
}

impl World {
    fn new(items: u64) -> World {
        World {
            items,
            takes: false,
            tests: Vec::new(),
            versions: BTreeMap::new(),
            read: Vec::new(),
            asked: 0,
            told: 0,
            shown: 0,
        }
    }

    fn reads(&mut self, key: u64) -> f64 {
        let version = self.versions.get(&key).copied().unwrap_or(0);
        self.read.push((key, version));
        version as f64
    }

    fn changes(&mut self, key: u64) {
        *self.versions.entry(key).or_default() += 1;
    }
}

impl Inputs for World {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        out.append(&mut self.read);
    }

    fn version(&mut self, key: u64) -> u64 {
        self.told += 1;
        if key >= TESTED {
            return self.tests[(key - TESTED) as usize].holds(&self.versions) as u64;
        }
        self.versions.get(&key).copied().unwrap_or(0)
    }
}

impl Host for World {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "slot"
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        self.asked += 1;
        if matches!(name, Name::Now | Name::MovedAt | Name::HeardAt | Name::IdleLogoutAt) {
            return Value::tick(self.reads(name as u64));
        }
        if name != Name::Inventory {
            return Value::Num(self.reads(name as u64));
        }
        self.reads(INVENTORY);
        let start = cx.list_start();
        for k in 0..self.items {
            let h = cx.handle(0, k);
            cx.push_item(h);
        }
        cx.list_from(start)
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, id: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        self.asked += 1;
        Value::Num(self.reads(THING + id))
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        self.asked += 1;
        let why = cx.text("go");
        Made::Packet { packet: cmd as u32, why, idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        on: Option<(u8, u64)>,
        name: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        self.asked += 1;
        let x = self.reads(on.map_or(name as u64, |(_, id)| THING + id));
        Some(op.test(x, rhs))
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

    fn shown(&mut self, _: &mut Cx<u32>, _: &Value<u32>) -> Option<String> {
        self.shown += 1;
        Some("Logs".to_owned())
    }

    fn tested(&mut self, _: &mut Cx<u32>, test: Option<&Test<'_, u32>>, holds: bool) -> bool {
        let own = |o: &Operand<'_, u32>| (o.name, o.lin);
        let taken = match test {
            _ if !self.takes => return false,
            Some(Test::Truthy(a)) => Taken { a: own(a), op: None, b: Err(0.0) },
            Some(Test::Compare(a, op, Other::Num(k))) => Taken { a: own(a), op: Some(*op), b: Err(*k) },
            Some(Test::Compare(a, op, Other::Fact(b))) => Taken { a: own(a), op: Some(*op), b: Ok(own(b)) },
            None => return false,
        };
        assert_eq!(taken.holds(&self.versions), holds, "the test as the run came to it");
        self.read.push((TESTED + self.tests.len() as u64, holds as u64));
        self.tests.push(taken);
        true
    }
}

fn compile(src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

/// Reads each thing held, the bot's tile twice over, and its fatigue.
const SUMS: &str = "export function onTick(): Action {
    let s = 0;
    for (const h of bot.inventory) s += h.x + h.x;
    if (bot.x > 2 || bot.x + bot.x > 7) s += 1;
    return bot.walk(s, bot.fatigue);
}
";

fn ran(p: &Program, host: &mut World) -> Watch {
    let mut m = Machine::new();
    let mut bot = m.start(p, host).expect("a start");
    let mut watch = Watch::new();
    let o = m.tick_within(p, &mut bot, &mut Watched { host, watch: &mut watch }, false, BUDGET);
    assert!(o.error().is_none() && o.sent().len() == 1);
    watch
}

#[test]
fn a_tick_skips_only_while_no_input_the_run_read_from_has_changed_and_names_the_first_read_of_one_that_has() {
    let p = compile(SUMS);
    let mut host = World::new(5);
    let watch = ran(&p, &mut host);
    // The inventory, five things, the tile and the fatigue, each once however often asked.
    assert_eq!(watch.len(), 8);
    assert!(!watch.blind());
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    let fact = |on, name| Some(Changed::Fact { on, name });
    let inputs = [
        (INVENTORY, fact(None, Name::Inventory)),
        (THING, fact(Some(0), Name::X)),
        (THING + 4, fact(Some(0), Name::X)),
        (Name::X as u64, fact(None, Name::X)),
        (Name::Fatigue as u64, fact(None, Name::Fatigue)),
    ];
    for (key, named) in inputs {
        let was = host.versions.clone();
        host.changes(key);
        assert_eq!(watch.changed_within(&mut host, BUDGET), named, "input {key}");
        assert!(watch.changed(&mut host));
        host.versions = was;
        assert_eq!(watch.changed_within(&mut host, BUDGET), None, "input {key} as it was");
    }
    // What the run read nothing from changes nothing: a thing it does not hold, a fact it did not ask.
    host.changes(THING + 5);
    host.changes(Name::Y as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    // With several changed, the one the run read first.
    host.changes(Name::Fatigue as u64);
    host.changes(THING + 2);
    assert_eq!(watch.changed_within(&mut host, BUDGET), fact(Some(0), Name::X));
}

#[test]
fn the_watch_asks_a_version_for_each_input_and_no_question_of_the_scripts() {
    let p = compile(SUMS);
    for items in [0, 1, 30, MAX_INPUTS as u64 - 3] {
        let mut host = World::new(items);
        let watch = ran(&p, &mut host);
        // Two questions for each thing, the inventory, three or four of the tile, the fatigue and the walk.
        assert!(host.asked as u64 >= 2 * items + 5, "{} questions", host.asked);
        assert_eq!(watch.len() as u64, items + 3);
        let (asked, told) = (host.asked, host.told);
        assert_eq!(told, 0, "no version is asked for while a script runs");
        for _ in 0..10 {
            assert_eq!(watch.changed_within(&mut host, BUDGET), None);
        }
        assert_eq!(host.asked, asked, "no question asked again");
        assert_eq!(host.told as u64, 10 * (items + 3), "a version for each input, each check");
    }
}

#[test]
fn a_run_that_read_from_more_inputs_than_a_tick_is_skipped_by_runs_every_tick() {
    let p = compile(SUMS);
    // The most: the inventory, the tile, the fatigue and the things.
    let mut host = World::new(MAX_INPUTS as u64 - 3);
    let watch = ran(&p, &mut host);
    assert_eq!(watch.len(), MAX_INPUTS);
    assert!(!watch.blind());
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    // One more: not skipped, and nothing asked to tell.
    for items in [MAX_INPUTS as u64 - 2, 500] {
        let mut host = World::new(items);
        let watch = ran(&p, &mut host);
        assert!(watch.blind());
        assert!(watch.len() <= MAX_INPUTS);
        assert_eq!(watch.changed_within(&mut host, BUDGET), Some(Changed::Blind));
        assert!(watch.changed(&mut host));
        assert_eq!(host.told, 0);
    }
}

#[test]
fn a_cleared_watch_keeps_nothing_of_the_run_before() {
    let p = compile(SUMS);
    let mut host = World::new(500);
    let mut watch = ran(&p, &mut host);
    assert!(watch.blind());
    watch.clear();
    assert!(watch.is_empty() && !watch.blind());
    host.changes(INVENTORY);
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
}

/// Tests of the bot's facts: two Ticks compared, one with an operation, one used only as a condition.
const TESTS: &str = "export function onTick(): Action {
    let s = 0;
    if (bot.now.isAfter(bot.movedAt)) s += 1;
    if (!bot.fatigue) s += 2;
    if (bot.level(\"Hits\") * 2 < bot.maxLevel(\"Hits\")) s += 4;
    return bot.walk(s, 0);
}
";

#[test]
fn a_test_of_facts_the_host_takes_is_one_input_that_changes_only_with_what_the_test_comes_to() {
    let p = compile(TESTS);
    let fact = |name| Some(Changed::Fact { on: None, name });
    // A host that takes no test: each fact its own input.
    let mut host = World::new(0);
    let watch = ran(&p, &mut host);
    assert_eq!(watch.len(), 5);
    host.changes(Name::MovedAt as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), fact(Name::MovedAt));

    let mut host = World::new(0);
    host.takes = true;
    let watch = ran(&p, &mut host);
    assert_eq!(watch.len(), 3);
    let at_start = host.versions.clone();
    // Each change that leaves what its test comes to alone is none.
    for (key, n) in [(Name::MovedAt, 3), (Name::Level, 5), (Name::MaxLevel, 1)] {
        for _ in 0..n {
            host.changes(key as u64);
        }
    }
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    // One that flips it is named by the test's first fact.
    host.versions = at_start.clone();
    host.changes(Name::Now as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), fact(Name::Now));
    host.versions = at_start.clone();
    host.changes(Name::Fatigue as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), fact(Name::Fatigue));
    host.versions = at_start;
    for _ in 0..3 {
        host.changes(Name::MaxLevel as u64);
    }
    host.changes(Name::Level as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), fact(Name::Level));
}

#[test]
fn a_fact_read_outside_a_test_the_host_took_is_its_own_input() {
    let p = compile(&TESTS.replace("bot.walk(s, 0)", "bot.walk(s, `${bot.movedAt}`.length)"));
    let mut host = World::new(0);
    host.takes = true;
    let watch = ran(&p, &mut host);
    assert_eq!(watch.len(), 4);
    host.changes(Name::MovedAt as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), Some(Changed::Fact { on: None, name: Name::MovedAt }));
}

#[test]
fn a_tick_read_from_bot_now_printed_or_kept_is_no_input_and_compared_is_one() {
    let now = Some(Changed::Fact { on: None, name: Name::Now });
    let printed = "let kept = bot.now;
const until = bot.now.after(40);
export function onTick(): Action {
    const t = bot.now;
    kept = t.after(1);
    return bot.walk(`${t} ${kept}`.length, 0);
}
";
    let mut host = World::new(0);
    let watch = ran(&compile(printed), &mut host);
    assert_eq!(watch.len(), 0);
    host.changes(Name::Now as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    // Compared, kept from this tick or not, with a fact's Tick in a test the host takes or not: an input.
    for (takes, compare) in [
        (false, "t.isAfter(kept)"),
        (true, "t.after(2).isAfter(bot.movedAt)"),
        (false, "t.after(2).isAfter(bot.movedAt)"),
        (true, "bot.movedAt.after(1).is(t)"),
    ] {
        let src = printed.replace("`${t} ${kept}`.length", &format!("{compare} ? 1 : 0"));
        let mut host = World::new(0);
        host.takes = takes;
        let watch = ran(&compile(&src), &mut host);
        host.changes(Name::Now as u64);
        assert_eq!(watch.changed_within(&mut host, BUDGET), now, "{compare}, taken {takes}");
    }
    // A Tick kept from an earlier run, compared with one read in a test the host takes, the tick printed too: the
    // test's input alone.
    let src = printed.replace("`${t} ${kept}`.length", "`${t} ${kept}`.length + (bot.now.isAfter(until) ? 1 : 0)");
    let mut host = World::new(0);
    host.takes = true;
    let watch = ran(&compile(&src), &mut host);
    assert_eq!(watch.len(), 1);
    host.changes(Name::Now as u64);
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    // Read again in a test the host takes after it was printed: its input once more, by the test.
    let src = printed.replace("`${t} ${kept}`.length", "bot.now.isAfter(bot.movedAt) ? 1 : 0");
    for takes in [false, true] {
        let mut host = World::new(0);
        host.takes = takes;
        let watch = ran(&compile(&src), &mut host);
        let at_start = host.versions.clone();
        host.changes(Name::MovedAt as u64);
        let moved = if takes { None } else { Some(Changed::Fact { on: None, name: Name::MovedAt }) };
        assert_eq!(watch.changed_within(&mut host, BUDGET), moved, "taken {takes}");
        host.versions = at_start;
        host.changes(Name::Now as u64);
        assert_eq!(watch.changed_within(&mut host, BUDGET), now, "taken {takes}");
    }
}

/// A warning returned through an `if`, its condition reading a thing held, a fact of it and one of the bot's.
const WARNS: &str = "export function onTick(): Action {
    const h = bot.inventory[0];
    if (h !== undefined && h.x < 3 && bot.fatigue < 50) return done(WARNING);
    return bot.walk(1, 1);
}
";

#[test]
fn a_warnings_condition_in_words_is_the_traces_alone_and_charges_and_reads_nothing() {
    let p = compile(WARNS);
    let mut runs = Vec::new();
    for trace in [false, true] {
        let mut host = World::new(2);
        let mut m = Machine::new();
        let mut bot = m.start(&p, &mut host).expect("a start");
        let mut watch = Watch::new();
        let o = m.tick_within(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, trace, BUDGET);
        assert!(o.error().is_none() && o.sent().is_empty());
        let why: Vec<String> = o
            .marks()
            .iter()
            .filter_map(|m| match m.kind {
                bot_lang::MarkKind::Step { why, .. } => Some(o.text(why).to_owned()),
                _ => None,
            })
            .collect();
        runs.push((o.work, watch.len(), host.asked, host.read.len(), host.shown, why));
    }
    let (quiet, traced) = (&runs[0], &runs[1]);
    assert_eq!(traced.0, quiet.0, "the same work");
    assert_eq!(traced.1, quiet.1, "the same inputs watched");
    assert_eq!(traced.2, quiet.2, "the same questions asked");
    assert_eq!(traced.3, quiet.3, "nothing more read");
    assert_eq!(quiet.4, 0, "no name asked without the trace");
    assert!(traced.4 > 0, "the thing named for the words");
    // A fact compared with a number as one test (`Host::compare`) has no value read: it reads in words.
    assert_eq!(traced.5, ["Logs there && Logs's x < 3 && fatigue < 50"], "the condition as it read");
}
