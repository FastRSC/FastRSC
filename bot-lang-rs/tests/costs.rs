//! What a traced tick took, by where in the code (`Outcome::costs`, `Outcome::totals`): each statement's and each
//! function's with all that ran within it, a route's price beside the tick's work (`Host::aside`) where it was asked
//! for; a tick's outermost statements together are the tick's; and none of it changes what the tick is charged.

use bot_lang::api::{Command, CompareOp, Name, STEP};
use bot_lang::{Cx, Host, Machine, Made, Program, Site, Value};

/// A host whose `bot.y` takes `route` units beside the tick's work, as a new route's plan does.
struct Lab {
    route: u32,
    aside: u32,
}

impl Host for Lab {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "npc"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, _: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        if name == Name::Y {
            self.aside += self.route;
        }
        Value::Num(5.0)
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

    fn aside(&mut self) -> u32 {
        std::mem::take(&mut self.aside)
    }
}

const ROUTE: u32 = 6_000;

/// A traced tick of `files`, `main.ts` its script.
struct Ran {
    files: Vec<(String, String)>,
    work: u32,
    aside: u32,
    costs: Vec<(Site, u32)>,
    totals: Vec<(Site, u32)>,
}

fn ran(files: &[(&str, &str)]) -> Ran {
    let mut fs = bot_lang_compile::Files::new();
    for (path, src) in files {
        fs.insert((*path).to_owned(), (*src).to_owned());
    }
    let c = bot_lang_compile::compile(&fs, "main.ts")
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    let p = Program::load(&c.ir_json()).expect("a program");
    let mut m = Machine::new();
    let mut plain = None;
    let mut out = None;
    for trace in [false, true] {
        let mut host = Lab { route: ROUTE, aside: 0 };
        let mut bot = m.start(&p, &mut host).expect("a start");
        let o = m.tick(&p, &mut bot, &mut host, trace);
        assert!(o.error().is_none(), "{:?}", o.error());
        if !trace {
            assert_eq!((o.costs().count(), o.totals().count()), (0, 0), "the trace's alone");
            plain = Some((o.work, o.host));
            continue;
        }
        assert_eq!(plain, Some((o.work, o.host)), "the same work charged with the trace and without");
        // The program's files by their index, the script's first, each with its text.
        let files = (0..files.len() as u32)
            .map(|i| {
                let path = p.file(i);
                let src = files.iter().find(|f| f.0 == path).unwrap_or_else(|| panic!("no {path}")).1;
                (path.to_owned(), src.to_owned())
            })
            .collect();
        out = Some(Ran {
            files,
            work: o.work,
            aside: o.aside(),
            costs: o.costs().collect(),
            totals: o.totals().collect(),
        });
    }
    out.expect("a traced tick")
}

impl Ran {
    fn text(&self, s: Site) -> &str {
        &self.files[s.file as usize].1[s.at as usize..s.end as usize]
    }

    /// The costs of the statements and calls whose text begins with `start`, in the order each first began.
    fn stmts(&self, start: &str) -> Vec<u32> {
        self.costs.iter().filter(|c| self.text(c.0).starts_with(start)).map(|c| c.1).collect()
    }

    /// The cost of the one statement or call whose text begins with `start`.
    fn stmt(&self, start: &str) -> u32 {
        let found = self.stmts(start);
        assert_eq!(found.len(), 1, "{start}: {found:?}");
        found[0]
    }

    /// The total of the function whose declaration's text holds `name(`.
    fn func(&self, name: &str) -> u32 {
        let key = format!("function {name}(");
        let found: Vec<u32> = self.totals.iter().filter(|c| self.text(c.0).contains(&key)).map(|c| c.1).collect();
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        found[0]
    }

    /// The statements of the function `name` that are within no other statement, together.
    fn outermost(&self, name: &str) -> u32 {
        let key = format!("function {name}(");
        let f = self.totals.iter().find(|c| self.text(c.0).contains(&key)).expect("the function").0;
        let within = |a: Site, b: Site| a.file == b.file && a.at >= b.at && a.end <= b.end;
        let inside: Vec<&(Site, u32)> = self.costs.iter().filter(|c| within(c.0, f)).collect();
        inside.iter().filter(|c| !inside.iter().any(|d| d.0 != c.0 && within(c.0, d.0))).map(|c| c.1).sum()
    }
}

#[test]
fn a_ticks_outermost_statements_are_the_tick_and_a_call_has_what_it_called() {
    let r = ran(&[(
        "main.ts",
        "function dear(n: number): number {
    let k = 0;
    while (k < 200) k += 1;
    return k + n;
}

function far(): number {
    return bot.y;
}

export function onTick(): Action {
    const a = dear(1);
    let sum = 0;
    for (const x of [1, 2, 3, 4, 5]) {
        sum += dear(x);
    }
    const at = far();
    if (sum > at) {
        return bot.walk(
            dear(2),
            far(),
        );
    }
    return idle();
}
",
    )]);
    // The tick: its work and the routes' prices, onTick's total, and its outermost statements together.
    assert_eq!(r.func("onTick"), r.work + 2 * ROUTE);
    assert_eq!(r.outermost("onTick"), r.work + 2 * ROUTE);
    // A cheap-looking line has what it called: the six calls of dear are dear's total.
    let (once, looped) = (r.stmt("const a = dear(1)"), r.stmt("for (const x"));
    assert!(once > 200 * STEP, "{once}");
    assert!(looped > 5 * (once - 10 * STEP) && looped < 5 * (once + 20 * STEP), "{looped} for five of {once}");
    let body = r.stmt("sum += dear(x)");
    assert!(body < looped && body > 5 * (once - 10 * STEP), "the loop's body, its five runs together: {body}");
    let arg = r.stmt("dear(2)");
    let dear = r.func("dear");
    assert!(dear < once + body + arg && dear > once + body + arg - 7 * 10 * STEP, "{dear} of {once}, {body} and {arg}");
    assert_eq!(r.outermost("dear"), dear, "a function's statements are its total");
    // Its own lines within: the loop is nearly all of it.
    assert!(r.stmt("while (k < 200)") > dear * 9 / 10);
    // The route's price is on the line that asked, here and in the function it asked through.
    assert!(r.stmt("const at = far()") > ROUTE && r.stmt("const at = far()") < ROUTE + 100 * STEP);
    assert_eq!(r.func("far"), r.stmt("return bot.y"));
    assert!(r.func("far") > 2 * ROUTE);
    // A statement of several lines: each call in it has its own, within the statement's.
    let (walk, route) = (r.stmt("return bot.walk("), r.stmts("far()")[1]);
    assert!(arg > 200 * STEP && route > ROUTE && walk > arg + route, "{walk} of {arg} and {route}");
    assert_eq!(r.aside, 2 * ROUTE);
    // A statement the tick did not reach has none.
    assert!(!r.costs.iter().any(|c| r.text(c.0).starts_with("return idle()")));
}

#[test]
fn a_function_that_calls_itself_counts_once() {
    let r = ran(&[(
        "main.ts",
        "function down(n: number): number {
    if (n <= 0) return 0;
    return 1 + down(n - 1);
}

export function onTick(): Action {
    const d = down(20);
    return d > 0 ? idle() : done();
}
",
    )]);
    let (call, total) = (r.stmt("const d = down(20)"), r.func("down"));
    assert!(total < call && total > call - 10 * STEP, "down's {total} within its call's {call}");
    // A statement running within itself is its outermost run's: the return has every deeper call once, and is the
    // total but for the test before it. The test, which ends before the next begins, has its twenty-one runs.
    let (test, ret) = (r.stmt("if (n <= 0)"), r.stmt("return 1 + down(n - 1)"));
    assert!(ret < total && ret > total - 10 * STEP, "{ret} of {total}");
    assert!(test > 21 * 3 * STEP && test + ret > total, "{test}");
    assert_eq!(r.func("onTick"), r.work);
    assert_eq!(r.outermost("onTick"), r.work);
}

#[test]
fn a_function_of_another_file_called_from_two_places_has_both_and_each_place_its_own() {
    let r = ran(&[
        (
            "main.ts",
            "import {count} from \"./util\";

function first(): number {
    return count(50);
}

function second(): number {
    return count(300);
}

export function onTick(): Action {
    const a = first();
    const b = second();
    return a + b > 0 ? idle() : done();
}
",
        ),
        (
            "util.ts",
            "export function count(to: number): number {
    let k = 0;
    while (k < to) k += 1;
    return k;
}
",
        ),
    ]);
    let (a, b) = (r.stmt("const a = first()"), r.stmt("const b = second()"));
    assert!(b > 4 * a, "{a} and {b}");
    let count = r.func("count");
    assert!(count < a + b && count > a + b - 40 * STEP, "count's {count} of {a} and {b}");
    assert_eq!(r.outermost("count"), count);
    // The other file's lines are its own file's.
    let lib = r.files.iter().position(|f| f.0.contains("util")).expect("the file") as u32;
    let looped = r.costs.iter().find(|c| r.text(c.0).starts_with("while (k < to)")).expect("its loop");
    assert_eq!(looped.0.file, lib);
    assert!(looped.1 > count * 8 / 10);
    assert_eq!(r.outermost("onTick"), r.work);
}

#[test]
fn a_remainder_costs_rem_beside_its_node_and_rem_far_where_its_numbers_lie_far_apart() {
    use bot_lang::api::{REM, REM_FAR, rem_cost};
    let r = ran(&[(
        "main.ts",
        "export function onTick(): Action {
    const k = bot.y;
    const big = k * 1e300;
    const int = k * 1e15;
    const sum = big + k;
    const near = int % 3;
    const far = big % 3;
    const tiny = k % 1e-310;
    const none = big % 0;
    return near + far + tiny + none + sum > 0 ? idle() : done();
}
",
    )]);
    let plain = r.stmt("const sum = big + k");
    assert_eq!(r.stmt("const near = int % 3"), plain + REM, "5e15 by 3: 51 bits apart");
    assert_eq!(r.stmt("const far = big % 3"), plain + REM_FAR, "5e300 by 3");
    assert_eq!(r.stmt("const tiny = k % 1e-310"), plain + REM_FAR, "a subnormal's exponent its leading bit's");
    assert_eq!(r.stmt("const none = big % 0"), plain + REM);
    // At the edge: 2^53 by 1 lies 53 apart, 2^54 by 1 54; the least subnormal 2^-1074 against 2^-1021 53, 2^-1020 54.
    assert_eq!(rem_cost(2f64.powi(53), 1.0), REM);
    assert_eq!(rem_cost(-2f64.powi(54), 1.5), REM_FAR);
    assert_eq!(rem_cost(2f64.powi(-1021), 5e-324), REM);
    assert_eq!(rem_cost(2f64.powi(-1020), 5e-324), REM_FAR);
    assert_eq!(rem_cost(3.0, 1e300), REM, "the smaller by the larger");
    assert_eq!(rem_cost(f64::INFINITY, 3.0), REM);
    assert_eq!(rem_cost(f64::NAN, 3.0), REM);
}
