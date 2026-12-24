//! The stack a bot's tick takes at its deepest: `MAX_CALLS` calls running at once, each as deep in its code as a
//! program loads (`MAX_NESTING`, and the IR's own depth), runs on a thread of `api::TICK_STACK` / 2. The tick runs in a
//! child process, where a stack too small ends only the child.

use bot_lang::api::{Command, CompareOp, MAX_CALLS, Name, TICK_STACK};
use bot_lang::{Cx, Host, Made, Program, Value};

struct Lab;

impl Host for Lab {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "npc"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, _: &mut Cx<u32>, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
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
        _: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        Some(op.test(1.0, rhs))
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
        0
    }
}

/// A program whose `f` calls itself `calls` deep, each call `blocks` blocks and then `exprs` expressions deep in its
/// code where it makes the next.
fn source(calls: u32, blocks: u32, exprs: u32) -> String {
    let mut f = String::from("function f(n: number): number {\n");
    for _ in 0..blocks {
        f.push_str("if (n >= 0) {\n");
    }
    f.push_str("if (n === 0) return 1;\nreturn ");
    for _ in 0..exprs {
        f.push_str("(1 + ");
    }
    f.push_str("f(n - 1)");
    for _ in 0..exprs {
        f.push(')');
    }
    f.push_str(";\n");
    for _ in 0..blocks {
        f.push_str("}\n");
    }
    f.push_str("return 0;\n}\n");
    format!(
        "{f}export const scriptConfig: ScriptConfig = {{}};\nexport function onTick(): Action {{ f({calls}); return idle(); }}\n"
    )
}

/// `src`'s IR, if it compiles.
fn ir(src: &str) -> Option<String> {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    Some(bot_lang_compile::compile(&files, "main.ts").ok()?.ir_json())
}

fn load(src: &str) -> Option<Program> {
    Program::load(&ir(src)?).ok()
}

/// `f` on a thread of `stack` bytes; None if it panicked.
fn on<T: Send + 'static>(stack: usize, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::Builder::new().stack_size(stack).spawn(f).expect("a thread").join().ok()
}

/// What the compiler, the website's, takes: far more than a tick, on a thread of its own.
const COMPILER_STACK: usize = 1 << 30;

/// The deepest `n` that `loads(n)` takes, by halves below `high`.
fn deepest(high: u32, loads: impl Fn(u32) -> bool) -> u32 {
    let (mut lo, mut hi) = (0, high);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if loads(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The deepest programs: the most calls, each as deep as a program loads in blocks alone, in expressions alone, and in
/// half the blocks with the most expressions inside them.
fn deepest_programs() -> Vec<String> {
    let blocks = deepest(1000, |b| load(&source(1, b, 0)).is_some());
    let exprs = deepest(1000, |e| load(&source(1, 0, e)).is_some());
    let mixed = deepest(1000, |e| load(&source(1, blocks / 2, e)).is_some());
    if std::env::var("TICK_STACK_MEASURE").is_ok() {
        eprintln!(
            "the deepest programs: {} calls, each {blocks} blocks, {exprs} expressions, or {} blocks and {mixed} \
             expressions deep",
            MAX_CALLS - 1,
            blocks / 2
        );
    }
    [(blocks, 0), (0, exprs), (blocks / 2, mixed)].map(|(b, e)| source(MAX_CALLS - 1, b, e)).to_vec()
}

/// Loads the deepest programs and runs their ticks on a thread of `stack` bytes, the engine's work on a program it is
/// sent; true if they ran without fault.
fn tick_on(stack: usize) -> bool {
    let irs = on(COMPILER_STACK, || {
        deepest_programs().iter().map(|s| ir(s).expect("the deepest program compiles")).collect::<Vec<_>>()
    })
    .expect("the compiler");
    on(stack, move || {
        for ir in &irs {
            let p = Program::load(ir).expect("the deepest program loads");
            let mut m = bot_lang::Machine::new();
            let mut host = Lab;
            let mut bot = m.start(&p, &mut host).expect("a start");
            let o = m.tick(&p, &mut bot, &mut host, false);
            assert!(o.error().is_none(), "the tick ran: {:?}", o.error().map(|e| &e.message));
            assert_eq!(o.sent().len(), 1);
        }
    })
    .is_some()
}

/// Whether the deepest tick runs on `stack` bytes, run in a child process of this test.
fn runs_in(stack: usize) -> bool {
    let out = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "child", "--nocapture", "--test-threads", "1"])
        .env("TICK_STACK_CHILD", stack.to_string())
        .output()
        .expect("the child");
    out.status.success()
}

#[test]
fn child() {
    if let Ok(stack) = std::env::var("TICK_STACK_CHILD") {
        assert!(tick_on(stack.parse().expect("a size")));
    }
}

#[test]
fn the_deepest_tick_runs_on_half_a_ticks_stack_and_a_calls_more_is_refused() {
    assert!(runs_in(TICK_STACK / 2), "the deepest tick on {} B", TICK_STACK / 2);
    if std::env::var("TICK_STACK_MEASURE").is_ok() {
        let kib = deepest(64 << 10, |k| !runs_in(k as usize * 1024)) + 1;
        eprintln!("the deepest tick runs on {kib} KiB");
    }
    let faulted = on(COMPILER_STACK, || {
        let p = load(&source(MAX_CALLS, 1, 1)).expect("a program");
        let mut m = bot_lang::Machine::new();
        let mut bot = m.start(&p, &mut Lab).expect("a start");
        m.tick(&p, &mut bot, &mut Lab, false).error().is_some()
    });
    assert_eq!(faulted, Some(true), "a call past MAX_CALLS faults");
}
