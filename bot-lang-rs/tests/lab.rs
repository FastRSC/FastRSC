//! What the lab reads of a run besides what it sends: a tick's work split between the interpreter and the host and by
//! function, a script's variables kept by name over an edit, the read that made a tick run again, in words, and a
//! value and a tick's commands as the lab shows them.

use bot_lang::api::{ANSWER_ITEM, BUDGET, Command, CompareOp, Name, again_cost, ask_cost, command_cost};
use bot_lang::{Bot, Changed, Cx, Host, Inputs, Machine, Made, Program, Value, Watch, Watched};

/// A host of a bot at `x` holding `items` things, each a handle of kind 1; `x` costs `charge` units beyond its cost.
/// Every command is made: its packet its number, what it does "go", or nothing for a logout.
struct Lab {
    x: f64,
    items: u64,
    charge: u32,
    /// What the answer under way was read from.
    read: Vec<(u64, u64)>,
}

const KINDS: [&str; 3] = ["npc", "slot", "ground"];

/// Its inputs: 0 the inventory, its version what it holds; 1 the bot's tile. A thing held is the same all session.
impl Inputs for Lab {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        out.append(&mut self.read);
    }

    fn version(&mut self, key: u64) -> u64 {
        if key == 0 { self.items } else { self.x.to_bits() }
    }
}

impl Host for Lab {
    type Packet = u32;

    fn kind_name(&self, kind: u8) -> &str {
        KINDS[kind as usize]
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Inventory => {
                self.read.push((0, self.items));
                let start = cx.list_start();
                for k in 0..self.items {
                    let h = cx.handle(1, k);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::X => {
                self.read.push((1, self.x.to_bits()));
                cx.charge(self.charge);
                Value::Num(self.x)
            }
            _ => Value::Num(5.0),
        }
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, id: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        Value::Num(id as f64)
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        let why = cx.text(if cmd == Command::Logout { "" } else { "go" });
        Made::Packet { packet: cmd as u32, why, idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        on: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        if on.is_none() {
            self.read.push((1, self.x.to_bits()));
        }
        Some(op.test(on.map_or(self.x, |(_, id)| id as f64), rhs))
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

fn compile(src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}\n{src}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

/// The bot's top-level variable `name`.
fn global<'a>(p: &Program, bot: &'a Bot<u32>, name: &str) -> &'a Value<u32> {
    let i = p.globals().position(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}"));
    &bot.globals()[i]
}

#[test]
fn a_ticks_work_is_the_interpreters_and_the_hosts_and_each_functions_own() {
    let p = compile(
        "function twice(n: number): number {
    return n * 2 + bot.x;
}

function act(): Action {
    return bot.walk(twice(1), twice(2));
}

export function onTick(): Action {
    let n = bot.inventory.length;
    return act();
}
",
    );
    let mut host = Lab { x: 3.0, items: 7, charge: 40, read: Vec::new() };
    let mut m = Machine::new();
    let mut seen = Vec::new();
    for trace in [false, true] {
        let mut bot = m.start(&p, &mut host).expect("a start");
        let o = m.tick(&p, &mut bot, &mut host, trace);
        assert!(o.error().is_none(), "{:?}", o.error());
        let by: Vec<(String, u32)> = o.by().into_iter().map(|(n, w)| (n.to_owned(), w)).collect();
        seen.push((o.work, o.host, by));
    }
    assert_eq!((seen[0].0, seen[0].1), (seen[1].0, seen[1].1), "the same work with the trace and without");
    assert!(seen[0].2.is_empty(), "by function is the trace's");
    let (work, host_work, by) = seen.pop().expect("a tick");
    assert_eq!(
        host_work,
        ask_cost(Name::Inventory, false)
            + 7 * ANSWER_ITEM
            + ask_cost(Name::X, false)
            + 40
            + again_cost(Name::X, 0, false)
            + command_cost(Command::Walk),
        "the host's answers: their costs, a list's items, and what they charged; bot.x asked again, its repeat price",
    );
    assert!(work > host_work);
    // Each function's own work, in the order each first spent some; together, the tick's.
    assert_eq!(by.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["onTick", "act", "twice"]);
    assert_eq!(by.iter().map(|(_, w)| w).sum::<u32>(), work);
    // Both calls of twice are its own: two `bot.x`, charged, and the arithmetic.
    assert!(by[2].1 > 2 * (again_cost(Name::X, 0, false) + 40));
}

#[test]
fn a_faulting_ticks_work_is_the_function_it_faulted_in() {
    let p = compile(
        "function spin(): number {
    let n = 0;
    while (true) {
        n += 1;
    }
    return n;
}

export function onTick(): Action {
    let n = spin();
    return idle();
}
",
    );
    let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick(&p, &mut bot, &mut host, true);
    assert!(o.error().is_some());
    let by = o.by();
    assert_eq!(by.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["onTick", "spin"]);
    assert_eq!(by.iter().map(|(_, w)| w).sum::<u32>(), o.work);
    assert!(by[1].1 > by[0].1);
}

const BEFORE: &str = "let n = 0;
let names = [\"a\", \"b\"];
let same = names;
let gone = 1;
const K = 5;

export function onTick(): Action {
    n += K;
    return idle();
}
";

const AFTER: &str = "const K = 7;
let added = [1];
let same = [\"x\"];
let names = [\"z\"];
let n = 100;

export function onTick(): Action {
    n += K;
    if (same == names) {
        added = [2, 3];
    }
    return idle();
}
";

#[test]
fn an_edit_keeps_the_variables_it_still_declares_by_name_and_no_constant() {
    let (before, after) = (compile(BEFORE), compile(AFTER));
    let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let mut old = m.start(&before, &mut host).expect("a start");
    m.tick(&before, &mut old, &mut host, false);
    assert!(matches!(global(&before, &old, "n"), Value::Num(n) if *n == 5.0));

    let mut bot = m.restart(&after, &mut host, &before, &old).expect("a restart");
    assert!(matches!(global(&after, &bot, "n"), Value::Num(n) if *n == 5.0), "kept, not started again");
    assert!(matches!(global(&after, &bot, "K"), Value::Num(k) if *k == 7.0), "a constant is the new program's");
    let shown = |m: &Machine<u32>, bot: &Bot<u32>, name: &str| {
        m.show(&after, &Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() }, global(&after, bot, name))
    };
    assert_eq!(shown(&m, &bot, "names"), "a,b");
    assert_eq!(shown(&m, &bot, "same"), "a,b");
    assert_eq!(shown(&m, &bot, "added"), "1");
    // What it keeps is counted as the old bot counted it: two lists of two texts of a unit, and the new one's list
    // and its item.
    assert_eq!(bot.kept(), old.kept() + bot_lang::api::OBJ_BYTES + bot_lang::api::ITEM_BYTES);

    // The list two variables held is still one list.
    let o = m.tick(&after, &mut bot, &mut host, true);
    assert!(o.error().is_none(), "{:?}", o.error());
    assert!(matches!(global(&after, &bot, "n"), Value::Num(n) if *n == 12.0));
    assert_eq!(shown(&m, &bot, "added"), "2,3");
}

#[test]
fn a_command_kept_over_an_edit_is_sent_as_it_was_made() {
    let script = |make: &str| {
        format!(
            "let saved = [idle()];
let made = false;

function {make}(): Action {{
    return bot.walk(1, 2);
}}

export function onTick(): Action {{
    if (!made) {{
        saved = [{make}()];
        made = true;
    }}
    return saved;
}}
"
        )
    };
    let (before, after) = (compile(&script("first")), compile(&script("second")));
    let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let mut old = m.start(&before, &mut host).expect("a start");
    let o = m.tick(&before, &mut old, &mut host, true);
    let chain = |o: &bot_lang::Outcome<u32>| o.chain().iter().map(|c| o.name(c.fun).to_owned()).collect::<Vec<_>>();
    assert_eq!(chain(&o), ["first", "walk"]);
    let sites: Vec<_> = o.chain().iter().map(|c| (c.site, c.f)).collect();

    let mut bot = m.restart(&after, &mut host, &before, &old).expect("a restart");
    for trace in [false, true] {
        let o = m.tick(&after, &mut bot, &mut host, trace);
        assert!(o.error().is_none(), "{:?}", o.error());
        assert_eq!(o.sent().len(), 1);
        assert_eq!(chain(&o), ["first", "walk"], "the function it was made in, by its name then");
        assert_eq!(o.chain().iter().map(|c| (c.site, c.f)).collect::<Vec<_>>(), sites);
        assert_eq!(o.doing(), "▶ go");
    }
}

#[test]
fn a_tick_says_what_it_sends() {
    let doing = |body: &str| {
        let p = compile(&format!("export function onTick(): Action {{\n    return {body};\n}}\n"));
        let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
        let mut m = Machine::new();
        let mut bot = m.start(&p, &mut host).expect("a start");
        let o = m.tick(&p, &mut bot, &mut host, false);
        assert!(o.error().is_none(), "{:?}", o.error());
        o.doing()
    };
    assert_eq!(doing("done()"), "");
    assert_eq!(doing("idle()"), "waiting: idle");
    assert_eq!(doing("[idle(), idle()]"), "waiting: idle");
    // What each command does, or its name where the host says nothing of it.
    assert_eq!(doing("[bot.walk(1, 2), idle(), bot.logout()]"), "▶ go · go · logout");
}

#[test]
fn a_value_is_shown_as_a_template_shows_it() {
    let p = compile(
        "let things = [1, \"a\", true, undefined];
let held = bot.inventory;
let nested = [[1, 2], [3]];
let long = \"\";

export function onTick(): Action {
    long = long + \"0123456789\";
    return idle();
}
",
    );
    let mut host = Lab { x: 0.0, items: 2, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let mut bot = m.start(&p, &mut host).expect("a start");
    for _ in 0..120 {
        m.tick(&p, &mut bot, &mut host, false);
    }
    let shown = |name: &str| m.show(&p, &host, global(&p, &bot, name));
    assert_eq!(shown("things"), "1,a,true,undefined");
    assert_eq!(shown("held"), "[slot],[slot]");
    assert_eq!(shown("nested"), "1,2,3");
    // Cut at the longest message, "…" ending it.
    let long = shown("long");
    assert_eq!(long.chars().count(), bot_lang::api::MAX_MESSAGE);
    assert!(long.ends_with('…'));
}

#[test]
fn the_read_that_changed_is_named_as_the_lab_names_it() {
    let host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let label = |c: Changed| c.label(&host);
    assert_eq!(label(Changed::Fact { on: None, name: Name::Fatigue }).as_deref(), Some("fatigue"));
    assert_eq!(label(Changed::Fact { on: None, name: Name::FreeSlots }).as_deref(), Some("free slots"));
    assert_eq!(label(Changed::Fact { on: Some(0), name: Name::X }).as_deref(), Some("x of a npc"));
    assert_eq!(
        label(Changed::Fact { on: Some(2), name: Name::CombatLevel }).as_deref(),
        Some("combat level of a ground item")
    );
    assert_eq!(label(Changed::Command(Command::Walk)), None);
    assert_eq!(label(Changed::Blind), None);
}

#[test]
fn a_watch_says_which_read_changed_the_first_the_run_made() {
    let p = compile(
        "export function onTick(): Action {
    let held = bot.inventory;
    if (held.length > 0 && held[0].x == 0 && bot.x > 2) {
        return bot.walk(bot.x, 1);
    }
    return idle();
}
",
    );
    let mut host = Lab { x: 3.0, items: 1, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let mut watch = Watch::new();
    m.tick(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false);
    // The inventory, and the bot's tile: `held[0].x` is the same all session, and the walk reads the tile again.
    assert_eq!(watch.len(), 2);
    assert_eq!(watch.changed_within(&mut host, BUDGET), None);
    assert!(!watch.changed(&mut host));

    host.x = 4.0;
    let changed = watch.changed_within(&mut host, BUDGET).expect("a change");
    assert_eq!(changed, Changed::Fact { on: None, name: Name::X });
    assert_eq!(changed.label(&host).as_deref(), Some("x"));

    // The inventory was read first: with both changed, it is the one named.
    host.items = 2;
    let changed = watch.changed_within(&mut host, BUDGET).expect("a change");
    assert_eq!(changed, Changed::Fact { on: None, name: Name::Inventory });
    assert_eq!(changed.label(&host).as_deref(), Some("inventory"));
    assert!(watch.changed(&mut host));
}

/// An edit matches the variables of a program of many in time linear in them, however alike their names: the
/// restart costs about what a start does.
#[test]
fn an_edit_of_a_program_of_many_variables_takes_about_a_start() {
    let prefix = "v".repeat(200);
    let program = |tag: &str| {
        let mut src = String::new();
        for i in 0..4000 {
            src.push_str(&format!("let {prefix}{tag}{i:05} = 0;\n"));
        }
        src.push_str("export function onTick(): Action {\n    return idle();\n}\n");
        compile(&src)
    };
    let (before, after) = (program("a"), program("b"));
    let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let old = m.start(&before, &mut host).expect("a start");
    let at = std::time::Instant::now();
    let _ = m.start(&after, &mut host).expect("a start");
    let start = at.elapsed();
    let at = std::time::Instant::now();
    let _ = m.restart(&after, &mut host, &before, &old).expect("a restart");
    let restart = at.elapsed();
    assert!(
        restart < start * 4 + std::time::Duration::from_millis(50),
        "a restart of {restart:?}, a start of {start:?}"
    );
}

/// What a bot keeps counts each list and object it holds beside its items, an empty one too.
#[test]
fn an_empty_object_kept_counts_its_own_record() {
    let (none, some) = (
        compile("let a = 0;\nexport function onTick(): Action {\n    return idle();\n}\n"),
        compile("let a = [[], {}, []];\nexport function onTick(): Action {\n    return idle();\n}\n"),
    );
    let mut host = Lab { x: 0.0, items: 0, charge: 0, read: Vec::new() };
    let mut m = Machine::new();
    let (a, b) = (m.start(&none, &mut host).expect("a start"), m.start(&some, &mut host).expect("a start"));
    assert!(
        b.kept() >= a.kept() + 3 * bot_lang::api::ITEM_BYTES + 4 * bot_lang::api::OBJ_BYTES,
        "{} against {}",
        b.kept(),
        a.kept()
    );
}
