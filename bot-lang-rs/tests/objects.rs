//! Lists, Sets and Maps changed in place (obj.rs): what a change reads as JavaScript reads it, that each is one object
//! wherever it is held, from tick to tick and through an edit, what a change costs and keeps, the skip after one, and
//! a tick undone.

mod world;

use bot_lang::api::{BUDGET, MAX_KEPT, STEP};
use bot_lang::{Bot, Machine, Program, Watch, Watched};
use world::{World, compile, refused, shown, started, tick};

const SEMANTICS: &str = "let out = \"\";
export function onTick(): Action {
    const a = [1, 2];
    const b = a;
    out += `${b.push(3, 4)} ${a} ${a.pop()} ${a.shift()} ${a.unshift(7, 8)} ${a} ${a.pop()} ${[].pop()} ${[].shift()}`;
    const c = [1];
    c[3] = 9;
    c[0] += 10;
    c[1] = c[1] ?? 5;
    out += `|${c.length} ${c} ${c[2]}`;
    const s = new Set([1]);
    out += `|${s.add(2).add(1).add(3).size} ${[...s]} ${s.delete(2)} ${s.delete(2)} ${[...s]} ${s.add(2) == s} ${[...s]}`;
    const m = new Map([[\"a\", 1], [\"b\", 2]]);
    m.set(\"a\", 5).set(\"c\", 3);
    out += `|${[...m.keys()]} ${[...m.values()]} ${m.delete(\"b\")} ${m.size} ${m.get(\"b\")}`;
    m.clear();
    out += ` ${m.size} ${m.get(\"a\")}`;
    const l = [1, 2];
    for (const x of l) { out += `;${x}`; if (x < 4) l.push(x + 2); }
    const t = new Set([1, 2, 3]);
    for (const x of t) { out += `:${x}`; if (x == 1) { t.delete(2); t.add(4); } }
    const u = new Set([1, 2]);
    for (const x of u) { out += `!${x}`; if (x == 1) { u.clear(); u.add(5); } }
    const w = new Map([[1, \"x\"], [2, \"y\"]]);
    for (const e of w) { out += `#${e}`; if (e[1] == \"x\") { w.delete(1); w.set(1, \"z\"); } }
    const inner = [0];
    const outer = [inner, inner];
    inner.push(1);
    out += `|${outer[0] == outer[1]} ${outer[1]} ${new Set([inner]).has(outer[0])}`;
    return idle();
}
";

#[test]
fn changes_read_as_javascript_reads_them() {
    let (p, mut m, mut bot, mut host) = started(SEMANTICS);
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    // As node prints the same script, but that a list shows an item undefined as `undefined`, where JavaScript shows
    // none.
    assert_eq!(
        shown(&p, &m, &bot, &host, "out"),
        "4 1,2,3,4 4 1 4 7,8,2,3 3 undefined undefined|4 11,5,undefined,9 undefined|3 1,2,3 true false 1,3 true 1,3,2\
         |a,b,c 5,2,3 true 2 undefined 0 undefined;1;2;3;4;5:1:3:4!1!5#1,x#2,y#1,z|true 0,1 true"
    );
}

#[test]
fn what_changes_nothing_or_cannot_be_changed_is_refused_or_faults() {
    let head = "export function onTick(): Action {\n    ";
    let tail = "\n    return idle();\n}\n";
    assert!(refused(&format!("{head}const a = [1];\n    a.length;{tail}")).contains("does nothing on its own"));
    for (code, says) in [
        ("const a = [1];\n    a[-1] = 2;", "A list's index is a whole number from 0."),
        ("const a = [1];\n    a[1.5] = 2;", "A list's index is a whole number from 0."),
        ("const a = [1];\n    a[16384] = 2;", "A list of more than 16384 items."),
        ("const s = new Set([1]) as unknown as number[];\n    s[0] = 2;", "Only a list is indexed."),
        ("const s = new Set([1]) as unknown as number[];\n    s.push(2);", "A Set has no push."),
        ("const a = [1] as unknown as Set<number>;\n    a.add(2);", "A list has no add."),
        ("const m = new Map<number, number>() as unknown as Set<number>;\n    m.add(2);", "A Map has no add."),
        ("const a: unknown[] = [];\n    a.push(a);\n    const t = `${a}`;", "Lists nested more than 64 deep."),
        (
            "const a: unknown[] = [];\n    a.push(a);\n    return a as unknown as Action;",
            "Lists nested more than 64 deep.",
        ),
    ] {
        let (p, mut m, mut bot, mut host) = started(&format!("{head}{code}{tail}"));
        let got = tick(&p, &mut m, &mut bot, &mut host).unwrap_or_default();
        assert!(got.contains(says), "{code}: {got}");
    }
}

#[test]
fn an_object_is_one_wherever_it_is_held_from_tick_to_tick_and_through_an_edit() {
    let src = "let g: number[] = [];
let h: number[] = [];
let pair: number[][] = [];
let s = new Set<number>();
let out = \"\";
export function onTick(): Action {
    if (pair.length == 0) { h = g; pair = [g, g]; }
    g.push(g.length);
    s.add(g.length % 2);
    out = `${h} ${pair[1]} ${pair[0] == g} ${s.size}`;
    return idle();
}
";
    let (p, mut m, mut bot, mut host) = started(src);
    for _ in 0..3 {
        assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    }
    assert_eq!(shown(&p, &m, &bot, &host, "out"), "0,1,2 0,1,2 true 2");
    // Copied, the bot's objects hold each other as the original's do, and are its own.
    let mut copy = bot.clone();
    assert_eq!(tick(&p, &mut m, &mut copy, &mut host), None);
    assert_eq!(shown(&p, &m, &copy, &host, "out"), "0,1,2,3 0,1,2,3 true 2");
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "out"), "0,1,2,3 0,1,2,3 true 2");
    // Edited: the same.
    let mut again = m.restart(&p, &mut host, &p, &bot).expect("a restart");
    assert_eq!(tick(&p, &mut m, &mut again, &mut host), None);
    assert_eq!(shown(&p, &m, &again, &host, "out"), "0,1,2,3,4 0,1,2,3,4 true 2");
    // One item more, and `out` 4 characters longer.
    assert_eq!(again.kept(), bot.kept() + 16 + 4 * 3);
}

/// The CPU `bot.cpu` counts across `step`, with `setup` before it: `n` the size of what is set up.
fn cost(top: &str, setup: &str, step: &str) -> u32 {
    let src = format!(
        "{top}
let d = 0;
export function onTick(): Action {{
    {setup}
    const before = bot.cpu.used();
    {step}
    d = bot.cpu.used() - before;
    return idle();
}}
"
    );
    let p = compile(&src);
    let mut m = Machine::new();
    let mut host = World { x: 3.0, read: Vec::new(), npcs: 0 };
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick_within(&p, &mut bot, &mut host, false, BUDGET);
    assert!(o.error().is_none(), "{step}: {:?}", o.error());
    let d: f64 = shown(&p, &m, &bot, &host, "d").parse().expect("a number");
    d.round() as u32
}

#[test]
fn a_change_costs_the_same_however_big_what_it_changes() {
    let fill = |n: u32| format!("let i = 0;\n    while (i < {n}) {{ g.push(i); i += 1; }}");
    let top = "let g: number[] = [];";
    let one = cost(top, &fill(1), "g.push(1);");
    let both = format!("{top}\nlet h: number[] = [];");
    for n in [16, 1024, 1500] {
        assert_eq!(cost(top, &fill(n), "g.push(1);"), one, "push on {n}");
        assert_eq!(cost(top, &fill(n), "const x = g.pop();"), cost(top, &fill(1), "const x = g.pop();"), "pop on {n}");
        assert_eq!(cost(top, &fill(n), "g[0] = 5;"), cost(top, &fill(1), "g[0] = 5;"), "write on {n}");
        // Kept once, a list costs nothing more to hold in another variable.
        assert_eq!(cost(&both, &fill(n), "h = g;"), cost(&both, &fill(1), "h = g;"), "assigned on {n}");
    }
    // A Set's add: the same but where its index is made again, which is spread over the adds before it.
    let top = "let s = new Set<number>();";
    let fill = |n: u32| format!("let i = 0;\n    while (i < {n}) {{ s.add(i); i += 1; }}");
    let one = cost(top, &fill(0), "s.add(-1);");
    assert_eq!(cost(top, &fill(100), "s.add(-1);"), one);
    let (half, all) = (cost(top, "", &fill(512)), cost(top, "", &fill(1024)));
    assert!(all <= 2 * half + 100 * STEP, "{half} {all}");
}

const KEPT: &str = "let g: string[] = [];
export function onTick(): Action {
    let t = \"0123456789\";
    while (t.length < 1000) t += t;
    let i = 0;
    while (i < 40) {
        g.push(t);
        i += 1;
    }
    return idle();
}
";

#[test]
fn what_a_change_keeps_faults_at_the_line_that_keeps_it_past_the_kept_bytes() {
    let (p, mut m, mut bot, mut host) = started(KEPT);
    // 40 texts of 1280 characters, 3 bytes each: 150 KB.
    let o = m.tick(&p, &mut bot, &mut host, false);
    let e = o.error().expect("a fault");
    assert_eq!(e.message, format!("More than {} KB kept between ticks.", MAX_KEPT >> 10));
    assert_eq!(&KEPT[e.site.at as usize..e.site.end as usize], "g.push(t)");
}

#[test]
fn objects_that_hold_each_other_are_let_go_of_once_no_variable_reaches_them() {
    let (p, mut m, mut bot, mut host) = started(
        "let g: unknown = 0;
export function onTick(): Action {
    let i = 0;
    while (i < 100) {
        const a: unknown[] = [];
        a.push(a);
        g = a;
        i += 1;
    }
    return idle();
}
",
    );
    // 100 rings a tick, of one item each: 64 KB of them by the 41st tick, each counted again from the variables then.
    for k in 0..60 {
        assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None, "tick {k}");
        assert!(bot.kept() <= MAX_KEPT, "tick {k}");
    }
}

const SKIP: &str = "let seen = new Set<number>();
let log: number[] = [];
export function onTick(): Action {
    const x = bot.x;
    if (!seen.has(x)) seen.add(x);
    const scratch = [x];
    scratch.push(1);
    return bot.walk(seen.size, 0);
}
";

/// A tick watched: whether it changed the bot's state, and what it sent.
fn watched(p: &Program, m: &mut Machine<u32>, bot: &mut Bot<u32>, host: &mut World, watch: &mut Watch) -> (bool, u32) {
    watch.clear();
    let o = m.tick_within(p, bot, &mut Watched { host, watch }, false, BUDGET);
    assert!(o.error().is_none(), "{:?}", o.error());
    (o.changed, o.sent()[0].packet)
}

#[test]
fn a_change_to_a_kept_object_runs_the_next_tick_and_one_made_in_the_tick_does_not() {
    let (p, mut m, mut bot, mut host) = started(SKIP);
    let mut watch = Watch::new();
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (true, 1));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (false, 1));
    assert!(!watch.changed(&mut host));
    host.x = 4.0;
    assert!(watch.changed(&mut host));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (true, 2));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (false, 2));
}

#[test]
fn a_tick_undone_puts_back_every_change() {
    let (p, mut m, mut bot, mut host) = started(
        "let a = [1, 2, 3];
let s = new Set([\"a\", \"b\"]);
let mp = new Map([[1, \"x\"], [2, \"y\"]]);
let out = \"\";
export function onTick(): Action {
    a.push(4, 5);
    a.unshift(0);
    const x = a.pop();
    const y = a.shift();
    a[1] = 7;
    a[9] = 8;
    s.delete(\"a\");
    s.add(\"c\");
    let i = 0;
    while (i < 20) { s.add(`k${i}`); i += 1; }
    mp.set(1, \"z\");
    mp.delete(2);
    mp.set(3, \"w\");
    mp.clear();
    mp.set(4, \"v\");
    out = `${a} ${[...s]} ${[...mp]}`;
    while (bot.x == 5) {}
    return idle();
}
",
    );
    let shown_all =
        |m: &Machine<u32>, bot: &Bot<u32>, host: &World| ["a", "s", "mp"].map(|n| shown(&p, m, bot, host, n)).join(" ");
    let before = shown_all(&m, &bot, &host);
    let kept = bot.kept();
    host.x = 5.0;
    let o = m.tick_within(&p, &mut bot, &mut host, false, 3000);
    assert!(o.over);
    m.undo(&mut bot);
    assert_eq!(shown_all(&m, &bot, &host), before);
    assert_eq!(bot.kept(), kept);
    host.x = 3.0;
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(
        shown(&p, &m, &bot, &host, "out"),
        "1,7,3,4,undefined,undefined,undefined,undefined,undefined,8 b,c,k0,k1,k2,k3,k4,k5,k6,k7,k8,k9,k10,k11,k12,k13,k14,k15,k16,k17,k18,k19 4,v"
    );
}

/// A comparison of a member with a number, its object no thing of the game's, or of the game's fact the host does not
/// test: each side evaluated once, the left first. One with what is no number faults.
#[test]
fn a_member_compared_is_evaluated_once() {
    let src = "let out = \"\";
let n = 0;
function f(): number[] { n += 1; return [1, 2]; }
export function onTick(): Action {
    const q = [[1], [2, 2], [3, 3, 3]];
    const a = q.shift()!.length < 5;
    const b = 3 < q.shift()!.length;
    const c = f().length < 5;
    const d = q.length < q.shift()!.length;
    const e = bot.x < n + f()[0];
    const h = n + f()[0] <= bot.x;
    out += `${a} ${b} ${c} ${d} ${e} ${h} ${q.length} ${n}`;
    return idle();
}
";
    let (p, mut m, mut bot, mut host) = started(src);
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "out"), "true false true true false true 0 3");
    let src = "export function onTick(): Action {
    const u: number[] = [];
    return u.length < u[0]! ? idle() : done();
}
";
    let (p, mut m, mut bot, mut host) = started(src);
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host).as_deref(), Some("Not a number."));
}
