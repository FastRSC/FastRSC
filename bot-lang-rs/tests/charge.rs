//! What a tick's work costs and the caps on what it makes: each fault where a script, or a host, goes past one, and
//! the work charged up to it. The corpus's charges edge script (harness/scripts/charges.ts) holds the lab to the same.

use bot_lang::api::{
    ANSWER_ITEM, BUDGET, Command, CompareOp, MAX_HOST_TEXT, MAX_LIST, MAX_MESSAGE, Name, RUNAWAY, STEP,
};
use bot_lang::{Cx, Host, Machine, Made, Program, Value};

/// A host that answers at once: `inventory` a list of `items` handles, `realm` a text of `text` units, `x` a number
/// after charging `charge` units (`Cx::charge`), noting what the tick had left; `y` a number after charging `charge`
/// units and faulting with `fault` (`Cx::fault`).
#[derive(Default)]
struct Test {
    items: u64,
    text: usize,
    charge: u32,
    left: Vec<u32>,
    fault: Option<&'static str>,
}

impl Host for Test {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "thing"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Inventory => {
                let start = cx.list_start();
                for k in 0..self.items {
                    let h = cx.handle(0, k);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::Realm => cx.text(&"x".repeat(self.text)),
            Name::X => {
                self.left.push(cx.left());
                cx.charge(self.charge);
                Value::Num(3.0)
            }
            Name::Y => {
                cx.charge(self.charge);
                if let Some(f) = self.fault {
                    cx.fault(f);
                    cx.fault("not the first");
                }
                Value::Num(4.0)
            }
            _ => Value::Num(5.0),
        }
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, _: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        Value::Num(1.0)
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        Made::Packet { packet: cmd as u32, why: cx.text("go"), idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        Some(op.test(5.0, rhs))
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

fn compile(top: &str, body: &str) -> Program {
    let src = format!("{top}\n\nexport function onTick(): Action {{\n    {body}\n    return idle();\n}}\n");
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.clone());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}\n{src}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

/// One tick of the script, both with the trace and without: its work, and its fault's message if it faulted.
fn tick(host: &mut Test, top: &str, body: &str) -> (u32, Option<String>) {
    let p = compile(top, body);
    let mut m = Machine::new();
    let mut seen = Vec::new();
    for trace in [false, true] {
        let mut bot = m.start(&p, host).expect("a start");
        let o = m.tick(&p, &mut bot, host, trace);
        seen.push((o.work, o.error().map(|e| e.message.clone())));
    }
    assert_eq!(seen[0], seen[1], "the same work and fault with the trace and without");
    seen.pop().expect("a tick")
}

fn faults(top: &str, body: &str, message: &str) -> u32 {
    let (work, fault) = tick(&mut Test::default(), top, body);
    assert_eq!(fault.as_deref(), Some(message), "{body}");
    work
}

#[test]
fn a_tick_past_its_budget_faults() {
    let work = faults("", "while (true) {}", RUNAWAY);
    assert_eq!(work, (BUDGET / STEP + 1) * STEP, "the first step past it");
}

#[test]
fn a_text_past_the_longest_faults() {
    faults(
        "",
        "let t = \"ab\";\n    let i = 0;\n    while (i < 16) { t = t + t; i += 1; }",
        "A text of more than 65536 characters.",
    );
    faults(
        "",
        "let t = \"ab\";\n    let i = 0;\n    while (i < 15) { t = t + t; i += 1; }\n    t = `${t}x`;",
        "A text of more than 65536 characters.",
    );
}

#[test]
fn a_list_past_the_longest_faults() {
    // Copied a unit an item, a list grows past the longest only of constants: charged up to the one past it.
    let items = vec!["1"; MAX_LIST + 1].join(", ");
    let work = faults("", &format!("const a = [{items}];"), "A list of more than 16384 items.");
    assert!(work > MAX_LIST as u32 * STEP && work < (MAX_LIST as u32 + 10) * STEP, "{work}");
}

#[test]
fn lists_nested_past_the_deepest_fault() {
    let nested = |n: u32| format!("let a: unknown = 0;\n    let i = 0;\n    while (i < {n}) {{ a = [a]; i += 1; }}");
    faults("", &nested(65), "Lists nested more than 64 deep.");
    assert_eq!(tick(&mut Test::default(), "", &nested(64)).1, None);
}

#[test]
fn a_bot_keeps_at_most_its_kept_bytes() {
    // 4,096 items of 16 bytes are past 64 KB with their list's own 64; 4,092 are 64 KB.
    let grown = "let a = [0];\n    let i = 0;\n    while (i < 12) { a = [...a, ...a]; i += 1; }";
    faults("let g = [0];", &format!("{grown}\n    g = a;"), "More than 64 KB kept between ticks.");
    let zeros = vec!["0"; 4092].join(", ");
    assert_eq!(tick(&mut Test::default(), "let g = [0];", &format!("g = [{zeros}];")).1, None);
    // A text, 3 bytes a UTF-16 unit.
    let grown = "let t = \"abcd\";\n    let i = 0;\n    while (i < 13) { t = t + t; i += 1; }";
    faults("let g = \"\";", &format!("{grown}\n    g = t;"), "More than 64 KB kept between ticks.");
}

#[test]
fn a_top_level_past_the_kept_bytes_faults_at_start() {
    let top = "function grow(): string {\n    let t = \"abcd\";\n    let i = 0;\n    while (i < 13) { t = t + t; i += 1; }\n    return t;\n}\n\nconst big = grow();";
    let p = compile(top, "");
    let e = Machine::new().start(&p, &mut Test::default()).err().expect("a fault at start");
    assert_eq!(e.message, "More than 64 KB kept between ticks.");
}

#[test]
fn a_shared_list_costs_each_path_through_it() {
    let shared = "let a: unknown = [0];\n    let i = 0;\n    while (i < 40) { a = [a, a]; i += 1; }";
    let over = RUNAWAY;
    faults("", &format!("{shared}\n    let s = `${{a}}`;"), over);
    // Kept, each of its lists is one object, kept once.
    let (work, fault) = tick(&mut Test::default(), "let g: unknown = 0;", &format!("{shared}\n    g = a;"));
    assert_eq!(fault, None);
    assert!(work < 2000 * STEP, "{work}");
    faults(
        "",
        "let a: Action = [idle()];\n    let i = 0;\n    while (i < 40) { a = [a, a]; i += 1; }\n    return a;",
        over,
    );
    faults(
        "",
        "let a: Items = [ItemId.LOGS];\n    let i = 0;\n    while (i < 40) { a = [a, a]; i += 1; }\n    let n = bot.count(a);",
        over,
    );
}

#[test]
fn text_asked_of_the_game_is_short() {
    let long = "x".repeat(MAX_HOST_TEXT + 1);
    faults(
        "",
        &format!("let n = bot.heardAt(\"{long}\");"),
        &format!("More than {MAX_HOST_TEXT} characters of text asked of the game."),
    );
    let short = "x".repeat(MAX_HOST_TEXT);
    assert_eq!(tick(&mut Test::default(), "", &format!("let n = bot.heardAt(\"{short}\");")).1, None);
}

#[test]
fn a_hosts_fault_stops_the_script_at_its_answer_before_what_it_charged() {
    let mut host = Test { charge: BUDGET, fault: Some("A rule of the host's."), ..Test::default() };
    let (work, fault) = tick(&mut host, "", "let y = bot.y;\n    while (true) {}");
    assert_eq!(fault.as_deref(), Some("A rule of the host's."), "the first fault, not the budget's");
    assert!(work < 14 * STEP, "its charge not counted: {work}");
    let mut host = Test { charge: 7, ..Test::default() };
    assert_eq!(tick(&mut host, "", "let y = bot.y;").1, None, "no fault given");
}

#[test]
fn a_fault_message_is_cut_to_the_longest() {
    let (_, fault) = tick(
        &mut Test::default(),
        "",
        "let a = [0];\n    let i = 0;\n    while (i < 11) { a = [...a, ...a]; i += 1; }\n    return a;",
    );
    let message = fault.expect("a fault");
    assert!(message.starts_with("Not an action: [0, 0"), "{message}");
    assert_eq!(message.encode_utf16().count(), MAX_MESSAGE);
    assert!(message.ends_with('…'));
}

#[test]
fn what_the_host_makes_is_capped() {
    let mut host = Test { text: 3 << 20, ..Test::default() };
    let (_, fault) = tick(&mut host, "", "let a = bot.realm;\n    let b = bot.realm;");
    assert_eq!(fault.as_deref(), Some("More than 4 MB of lists and text made in one tick."));
}

#[test]
fn the_host_charges_its_own_work() {
    let over = RUNAWAY;
    let mut host = Test { charge: BUDGET, ..Test::default() };
    let (work, fault) = tick(&mut host, "", "let x = bot.x;");
    assert_eq!(fault.as_deref(), Some(over));
    assert!(work > BUDGET);
    // It is told what the tick has left, less what came before.
    assert!(host.left.iter().all(|&l| l < BUDGET && l > BUDGET - 14 * STEP), "{:?}", host.left);
    let mut host = Test { charge: 100, ..Test::default() };
    let (with, fault) = tick(&mut host, "", "let x = bot.x;");
    assert_eq!(fault, None);
    let mut host = Test::default();
    let (without, _) = tick(&mut host, "", "let x = bot.x;");
    assert_eq!(with, without + 100);
}

#[test]
fn an_answered_list_costs_its_items() {
    let mut few = Test { items: 10, ..Test::default() };
    let mut many = Test { items: 1010, ..Test::default() };
    let (a, _) = tick(&mut few, "", "let n = bot.inventory.length;");
    let (b, _) = tick(&mut many, "", "let n = bot.inventory.length;");
    assert_eq!(b - a, ANSWER_ITEM * 1000);
}

#[test]
fn a_tick_sends_at_most_max_commands() {
    let walks = |n: usize| {
        format!(
            "const a: Action[] = [];\n    let i = 0;\n    while (i < {n}) {{ a.push(bot.walk(i, i)); i += 1; }}\n    return a;"
        )
    };
    let (_, fault) = tick(&mut Test::default(), "", &walks(bot_lang::api::MAX_COMMANDS));
    assert_eq!(fault, None);
    let (_, fault) = tick(&mut Test::default(), "", &walks(bot_lang::api::MAX_COMMANDS + 1));
    assert_eq!(fault.as_deref(), Some("More than 64 commands in one tick."));
}
