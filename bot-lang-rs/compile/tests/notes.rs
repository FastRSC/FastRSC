//! Notes (src/notes.rs, the runtime's src/notes.rs): `bot.setStatus` and `bot.log` compiled to keep their templates,
//! and what a tick writes of them.

use bot_lang::api::{Command, CompareOp, LOG_ENTRIES, Name};
use bot_lang::notes::{json_entry, json_status};
use bot_lang::{Bot, Cx, Host, Machine, Made, Program, Value};
use bot_lang_compile::{Files, compile};
use serde_json::{Value as J, json};

fn files(src: &str) -> Files {
    [("a.ts".to_owned(), src.to_owned())].into_iter().collect()
}

fn ir(src: &str) -> String {
    match compile(&files(src), "a.ts") {
        Ok(c) => c.ir_json(),
        Err(es) => panic!("{es:#?}"),
    }
}

fn refused(src: &str) -> Vec<String> {
    match compile(&files(src), "a.ts") {
        Ok(_) => panic!("it compiles"),
        Err(es) => es.into_iter().map(|e| e.message).collect(),
    }
}

/// Every node of the IR of kind `k`.
fn nodes<'a>(v: &'a J, k: &str, out: &mut Vec<&'a J>) {
    match v {
        J::Object(o) => {
            if o.get("k").and_then(J::as_str) == Some(k) {
                out.push(v);
            }
            o.values().for_each(|x| nodes(x, k, out));
        }
        J::Array(a) => a.iter().for_each(|x| nodes(x, k, out)),
        _ => {}
    }
}

fn kinds(ir: &J, k: &str) -> usize {
    let mut out = Vec::new();
    nodes(ir, k, &mut out);
    out.len()
}

/// A host whose bot stands at `x`: `bot.x`, and walk and idle as packets, "walk x y" and "idle".
struct Test {
    x: f64,
}

impl Host for Test {
    type Packet = String;

    fn kind_name(&self, _: u8) -> &str {
        "thing"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, _: &mut Cx<String>, name: Name, _: Option<&[Value<String>]>) -> Value<String> {
        match name {
            Name::X => Value::Num(self.x),
            _ => Value::Undef,
        }
    }

    fn member(&mut self, _: &mut Cx<String>, _: u8, _: u64, _: Name, _: Option<&[Value<String>]>) -> Value<String> {
        Value::Undef
    }

    fn command(&mut self, cx: &mut Cx<String>, cmd: Command, args: &[Value<String>]) -> Made<String> {
        let num = |v: &Value<String>| if let Value::Num(n) = v { *n } else { f64::NAN };
        match cmd {
            Command::Walk => {
                let (x, y) = (num(&args[0]), num(&args[1]));
                Made::Packet { packet: format!("walk {x} {y}"), why: cx.text("Walk"), idle: false }
            }
            _ => Made::Packet { packet: "idle".into(), why: cx.text(""), idle: true },
        }
    }

    fn compare(
        &mut self,
        _: &mut Cx<String>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<String>],
        _: CompareOp,
        _: f64,
    ) -> Option<bool> {
        None
    }

    fn def(&mut self, _: &mut Cx<String>, _: u8, _: i32, _: Name) -> Value<String> {
        Value::Undef
    }

    fn lookup(
        &mut self,
        _: &mut Cx<String>,
        _: u8,
        _: bool,
        _: &Value<String>,
    ) -> Result<Value<String>, Value<String>> {
        Ok(Value::Undef)
    }

    fn lacks(&mut self, _: &mut Cx<String>, _: &Value<String>) -> Option<Value<String>> {
        None
    }
}


struct Run {
    p: Program,
    m: Machine<String>,
    bot: Bot<String>,
    host: Test,
}

impl Run {
    fn new(src: &str) -> Self {
        let p = Program::load(&ir(src)).expect("it loads");
        let mut m = Machine::new();
        let mut host = Test { x: 3.0 };
        let bot = m.start(&p, &mut host).expect("it starts");
        Run { p, m, bot, host }
    }

    fn tick(&mut self) {
        let o = self.m.tick(&self.p, &mut self.bot, &mut self.host, false);
        assert!(o.error().is_none(), "{:?}", o.error());
    }

    fn status(&self) -> J {
        serde_json::from_str(&json_status(self.bot.notes().status())).unwrap()
    }

    fn log(&self) -> Vec<J> {
        self.bot.notes().log_since(0).map(|e| serde_json::from_str(&json_entry(e)).unwrap()).collect()
    }
}

const STATUS: &str = "let kills = 0;
export function onTick(): Action {
    kills += 1;
    bot.setStatus(`Killed *${kills}* goblins at ${bot.x}`);
    return idle();
}
";

#[test]
fn a_template_in_place_is_its_index_and_values() {
    let ir: J = serde_json::from_str(&ir(STATUS)).unwrap();
    assert_eq!(ir["templates"], json!([["Killed *", "* goblins at ", ""]]));
    let mut t = Vec::new();
    nodes(&ir, "tmpl", &mut t);
    assert_eq!(t[0]["t"], 0);
    let mut r = Run::new(STATUS);
    r.tick();
    r.tick();
    assert_eq!(r.status(), json!({"md": true, "lines": [{"t": 0, "v": [2, 3]}]}));
}

#[test]
fn the_same_status_again_is_no_change() {
    let mut r = Run::new(
        "export function onTick(): Action {
    bot.setStatus(`At ${bot.x}`);
    return idle();
}
",
    );
    r.tick();
    let seq = r.bot.notes().status_seq();
    r.tick();
    r.tick();
    assert_eq!(r.bot.notes().status_seq(), seq);
    r.host.x = 4.0;
    r.tick();
    assert_eq!(r.bot.notes().status_seq(), seq + 1);
    assert_eq!(r.status()["lines"][0]["v"], json!([4]));
}

#[test]
fn a_list_of_lines_a_helper_and_markdown_off() {
    let src = "let kills = 0;
function food(): string { return `Food ${kills * 2}`; }
export function onTick(): Action {
    kills += 1;
    bot.setStatus([`Killed ${kills}`, food(), \"plain *text*\"], {markdown: false});
    return idle();
}
";
    let ir: J = serde_json::from_str(&ir(src)).unwrap();
    assert_eq!(ir["templates"], json!([["Killed ", ""]]));
    let mut r = Run::new(src);
    r.tick();
    assert_eq!(
        r.status(),
        json!({"md": false, "lines": [{"t": 0, "v": [1]}, {"text": "Food 2"}, {"text": "plain *text*"}]})
    );
}

#[test]
fn a_local_read_only_by_notes_keeps_its_template() {
    let src = "export function onTick(): Action {
    const at = bot.x;
    const s = `At ${at}, ${[1, 2]}`;
    bot.setStatus(s);
    bot.log(s);
    return idle();
}
";
    let ir: J = serde_json::from_str(&ir(src)).unwrap();
    assert_eq!(ir["templates"], json!([["At ", ", ", ""]]));
    assert_eq!(kinds(&ir, "hole"), 2);
    let mut r = Run::new(src);
    r.tick();
    assert_eq!(r.status()["lines"][0], json!({"t": 0, "v": [3, "1,2"]}));
    assert_eq!(r.log()[0]["line"], json!({"t": 0, "v": [3, "1,2"]}));
}

#[test]
fn a_local_read_elsewhere_is_made_text() {
    let src = "export function onTick(): Action {
    const s = `At ${bot.x}`;
    bot.setStatus(s);
    if (s.length > 100) return done();
    return idle();
}
";
    let ir: J = serde_json::from_str(&ir(src)).unwrap();
    assert!(ir.get("templates").is_none());
    assert_eq!(kinds(&ir, "hole"), 0);
    let mut r = Run::new(src);
    r.tick();
    assert_eq!(r.status()["lines"][0], json!({"text": "At 3"}));
}

#[test]
fn a_text_value_is_cut() {
    let mut r = Run::new(
        "export function onTick(): Action {
    let x = \"\";
    while (x.length < 200) x += \"x\";
    bot.setStatus(`Long: ${x}`);
    return idle();
}
",
    );
    r.tick();
    let v = r.status()["lines"][0]["v"][0].as_str().unwrap().to_owned();
    assert_eq!(v.encode_utf16().count(), 80);
    assert!(v.ends_with('…'));
}

#[test]
fn the_log_keeps_its_last_entries() {
    let src = "let n = 0;
export function onTick(): Action {
    n += 1;
    bot.log(`Entry ${n}`);
    if (n % 2 === 0) bot.log(\"even\");
    return idle();
}
";
    let mut r = Run::new(src);
    for _ in 0..60 {
        r.tick();
    }
    let log = r.log();
    assert_eq!(log.len(), LOG_ENTRIES);
    assert_eq!(log.last().unwrap()["line"], json!({"text": "even"}));
    assert_eq!(log[log.len() - 2]["line"], json!({"t": 0, "v": [60]}));
    assert_eq!(r.bot.notes().log_seq(), 90);
    assert_eq!(r.bot.notes().log_since(88).count(), 2);
}

#[test]
fn a_new_starts_notes_go_on_counting_from_the_last_starts() {
    let src = "let n = 0;
export function onTick(): Action {
    n += 1;
    bot.setStatus(`At ${n}`);
    bot.log(`Entry ${n}`);
    return idle();
}
";
    let mut first = Run::new(src);
    for _ in 0..3 {
        first.tick();
    }
    let prev = first.bot.notes().clone();
    let mut again = Run::new(src);
    again.bot.notes_mut().follow(&prev);
    again.tick();
    let n = again.bot.notes();
    assert_eq!((n.run(), prev.run()), (1, 0), "a start of its own");
    assert!(n.status_seq() > prev.status_seq(), "its status told again, whatever it is");
    assert_eq!(n.log_seq(), prev.log_seq() + 1);
    assert_eq!(n.log_since(prev.log_seq()).count(), 1, "only its own entry is new");
    assert_eq!(n.log_since(0).count(), 1, "its log is its own");
    assert_eq!(again.status(), json!({"md": true, "lines": [{"t": 0, "v": [1]}]}));
}

#[test]
fn an_edited_programs_notes_begin_anew_its_variables_kept() {
    let mut r = Run::new(
        "let n = 0;
export function onTick(): Action {
    n += 1;
    bot.setStatus(`Tick ${n}`);
    bot.log(`Tick ${n}: at ${bot.x}`);
    return idle();
}
",
    );
    r.tick();
    r.tick();
    let prev = r.bot.notes().clone();
    let edited = Program::load(&ir("let n = 0;
export function onTick(): Action {
    n += 1;
    if (n > 2) bot.log(`Fished ${n}`);
    return idle();
}
"))
    .expect("it loads");
    let mut again = r.m.restart(&edited, &mut r.host, &r.p, &r.bot).expect("a restart");
    let n = again.notes();
    assert_eq!(n.run(), prev.run() + 1, "a start of its own: its log goes whole");
    assert!(n.status_seq() != prev.status_seq(), "its status told again");
    assert!(n.status().is_empty(), "the old program's status is not the new one's");
    assert_eq!(n.log_since(0).count(), 0, "the old program's entries are of its templates, not these");
    let o = r.m.tick(&edited, &mut again, &mut r.host, false);
    assert!(o.error().is_none(), "{:?}", o.error());
    let log: Vec<J> = again.notes().log_since(0).map(|e| serde_json::from_str(&json_entry(e)).unwrap()).collect();
    assert_eq!(log.iter().map(|e| e["line"].clone()).collect::<Vec<_>>(), [json!({"t": 0, "v": [3]})], "n kept");
}

#[test]
fn a_tick_that_faults_keeps_no_notes() {
    let src = "let n = 0;
export function onTick(): Action {
    n += 1;
    bot.setStatus(`Tick ${n}`);
    bot.log(`Tick ${n}`);
    if (n === 2) while (true) n += 0;
    return idle();
}
";
    let mut r = Run::new(src);
    r.tick();
    let o = r.m.tick(&r.p, &mut r.bot, &mut r.host, false);
    assert!(o.error().is_some());
    assert_eq!(r.status()["lines"][0]["v"], json!([1]));
    assert_eq!(r.log().len(), 1);
}

#[test]
fn notes_are_refused_where_unclear() {
    let ok = |call: &str| format!("export function onTick(): Action {{\n    {call};\n    return idle();\n}}\n");
    assert_eq!(refused(&ok("bot.log([`a`, `b`])")), ["bot.log writes one line: log each apart."]);
    assert_eq!(refused(&ok("bot.setStatus([])")), ["A status has 1 to 8 lines."]);
    let opts = "The options are written in place: {markdown: false}.";
    assert_eq!(refused(&ok("bot.setStatus(`a`, {md: false})")), [opts]);
    let flag = refused(&ok("bot.setStatus(`a`, {markdown: bot.x > 1})"));
    assert_eq!(flag, ["markdown is true or false, written in place."]);
}
