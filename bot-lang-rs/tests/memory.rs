//! Memory (mem.rs): `bot.memory` kept apart from the variables and saved by object, `memory.world` changed at once and
//! undone with its tick, `memory.user` asked by request and answered a world tick later, other bots' as their last
//! world tick left it; their caps, and what they refuse.

mod world;

use bot_lang::api::{BUDGET, RESAVE, STEP};
use bot_lang::mem::{BotImage, MemStore, MemoryStore};
use bot_lang::{Bot, Machine, Program};
use std::cell::RefCell;
use std::rc::Rc;
use world::{World, compile, shown};

/// Bots of one user on one world, each a program, a machine and a name, sharing a store.
struct Lab {
    store: Rc<RefCell<MemStore>>,
    host: World,
    bots: Vec<(Program, Machine<u32>, Bot<u32>, String)>,
}

impl Lab {
    fn new() -> Self {
        let store = Rc::new(RefCell::new(MemStore::new()));
        Lab { host: World { x: 3.0, read: Vec::new(), npcs: 1, store: Some(store.clone()) }, store, bots: Vec::new() }
    }

    /// A bot named `name` of `src`, started from its memory as saved.
    fn add(&mut self, name: &str, src: &str) -> usize {
        let p = compile(src);
        let mut m = Machine::new();
        let image = self.store.borrow_mut().load_bot(name).unwrap_or_default();
        let bot = m.start_from(&p, &mut self.host, &image).unwrap_or_else(|e| panic!("{name}: {}", e.message));
        self.bots.push((p, m, bot, name.to_owned()));
        self.bots.len() - 1
    }

    /// Bot `i`'s tick within `limit`, as a host runs one: undone past it, then its requests sent and its memory
    /// saved. Its fault, or "over".
    fn tick_within(&mut self, i: usize, limit: u32) -> Option<String> {
        let (p, m, bot, name) = &mut self.bots[i];
        let o = m.tick_within(p, bot, &mut self.host, false, limit);
        let (over, fault) = (o.over, o.error().map(|e| e.message.clone()));
        if over {
            m.undo(bot);
        }
        let mut store = self.store.borrow_mut();
        store.send(name, m.take_requests());
        store.save_bot(name, bot.take_save(p));
        if over { Some("over".into()) } else { fault }
    }

    fn tick(&mut self, i: usize) -> Option<String> {
        self.tick_within(i, BUDGET)
    }

    /// Every bot's tick, in order, then the world tick's end.
    fn world_tick(&mut self) -> Vec<Option<String>> {
        let out = (0..self.bots.len()).map(|i| self.tick(i)).collect();
        self.store.borrow_mut().end_tick();
        out
    }

    fn shown(&self, i: usize, name: &str) -> String {
        let (p, m, bot, _) = &self.bots[i];
        shown(p, m, bot, &self.host, name)
    }
}

fn script(top: &str, body: &str) -> String {
    format!("{top}\nexport function onTick(): Action {{\n    {body}\n    return idle();\n}}\n")
}

#[test]
fn bot_memory_reads_as_a_map_of_text_keys() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let out = \"\";",
            "bot.memory.set(\"x.1\", 1).set(\"x.2\", [2]).set(\"y\", new Map([[\"k\", \"v\"]]));
    const m = bot.memory;
    out = `${m.size} ${m.get(\"x.1\")} ${m.get(\"x.2\")} ${m.has(\"y\")} ${m.has(\"z\")} ${m.get(\"z\")}`;
    out += ` ${m.keys(\"x.\")} ${[...m.keys()]} ${m.delete(\"x.1\")} ${m.delete(\"x.1\")} ${m.size} ${m == bot.memory}`;
    out += ` ${bot.memory.get(\"y\").get(\"k\")} ${bot.memory}`;",
        ),
    );
    assert_eq!(lab.tick(b), None);
    assert_eq!(lab.shown(b, "out"), "3 1 2 true false undefined x.1,x.2 x.1,x.2,y true false 2 true v [memory]");
}

#[test]
fn bot_memory_is_there_from_the_top_level_on_once_saved_and_holds_its_objects_as_they_were() {
    let src = script(
        "let at = bot.memory.get(\"ring\");
let out = \"\";",
        "if (at === undefined) {
        const ring: unknown[] = [1];
        ring.push(ring);
        const shared = new Set([\"s\"]);
        const pair = new Map<string, unknown>([[\"a\", shared], [\"b\", shared], [\"ring\", ring]]);
        bot.memory.set(\"ring\", ring).set(\"pair\", pair).set(\"shared\", shared);
        return idle();
    }
    const pair = bot.memory.get(\"pair\");
    const ring = bot.memory.get(\"ring\");
    out = `${ring[0]} ${ring[1] === ring} ${pair.get(\"a\") === pair.get(\"b\")} ${pair.get(\"a\") === bot.memory.get(\"shared\")}`;
    out += ` ${pair.get(\"ring\") === ring} ${at === ring} ${[...pair.get(\"a\")]}`;",
    );
    let mut lab = Lab::new();
    let b = lab.add("a", &src);
    assert_eq!(lab.tick(b), None);
    lab.store.borrow_mut().end_tick();
    // A session later: the bot started again from what the store saved.
    let saved = lab.store.borrow().bot("a").cloned().expect("saved");
    let again = BotImage::from_bytes(&saved.to_bytes()).expect("read back");
    assert_eq!(again, saved);
    let mut lab2 = Lab::new();
    lab2.store.borrow_mut().set_bot("a", again);
    let b = lab2.add("a", &src);
    assert_eq!(lab2.tick(b), None);
    assert_eq!(lab2.shown(b, "out"), "1 true true true true true s");
}

#[test]
fn a_change_to_what_bot_memory_holds_is_saved_and_one_let_go_of_leaves_the_save() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let n = 0;",
            "n++;
    if (n === 1) bot.memory.set(\"l\", [1, [2]]);
    if (n === 2) bot.memory.get(\"l\")[1].push(3);
    if (n === 3) bot.memory.get(\"l\").pop();",
        ),
    );
    assert_eq!(lab.tick(b), None);
    assert_eq!(lab.store.borrow().bot("a").expect("saved").objs.len(), 2);
    let shown = |lab: &Lab| lab.store.borrow().bot("a").expect("saved").show_key("l").expect("l");
    assert_eq!(shown(&lab), "[1, [2]]");
    assert_eq!(lab.tick(b), None);
    assert_eq!(shown(&lab), "[1, [2, 3]]");
    assert_eq!(lab.tick(b), None);
    assert_eq!(shown(&lab), "[1]");
    assert_eq!(lab.store.borrow().bot("a").expect("saved").objs.len(), 1);
}

#[test]
fn an_object_of_bot_memory_changed_is_charged_its_save_once_a_tick() {
    // A list of 8 items in memory, changed once or twice in a tick: RESAVE and a unit an item, once.
    let cost = |changes: u32, in_memory: bool| {
        let mut lab = Lab::new();
        let b = lab.add(
            "a",
            &script(
                &format!(
                    "const l = [1, 2, 3, 4, 5, 6, 7, 8];\nlet m = {in_memory} ? bot.memory.set(\"l\", l) : 0;\nlet keep = l;\nlet d = 0;"
                ),
                &format!(
                    "const before = bot.cpu.used();
    let i = 0; while (i < {changes}) {{ l[0] = i; i += 1; }}
    d = bot.cpu.used() - before;"
                ),
            ),
        );
        assert_eq!(lab.tick(b), None);
        (lab.shown(b, "d").parse::<f64>().expect("a number") * 1000.0).round() as u32
    };
    let items = 8 * 16 / 16 * STEP;
    assert_eq!(cost(1, true) - cost(1, false), RESAVE + items);
    assert_eq!(cost(2, true) - cost(2, false), RESAVE + items);
}

#[test]
fn bot_memory_past_its_cap_faults_where_it_grew_apart_from_the_variables() {
    // 48 KB kept by a variable and 48 KB by memory are within their caps; 48 KB more in memory is not.
    for (more, says) in [("", None), ("bot.memory.set(\"b\", [t + \"y\"]);", Some("More than 64 KB in bot.memory."))] {
        let mut lab = Lab::new();
        let b = lab.add(
            "a",
            &script(
                "let g = \"\";",
                &format!(
                    "let t = \"x\";
    while (t.length < 16384) t += t;
    g = t;
    bot.memory.set(\"a\", [t]);
    {more}"
                ),
            ),
        );
        assert_eq!(lab.tick(b).as_deref(), says);
        assert_eq!(lab.store.borrow().bot("a").map(|i| i.roots.len()), if says.is_none() { Some(1) } else { None });
    }
}

#[test]
fn what_memory_cannot_hold_faults_where_it_is_put() {
    for (code, says) in [
        ("bot.memory.set(\"t\", bot.now);", "A Tick cannot be kept in memory: keep a number of ticks."),
        ("bot.memory.set(\"l\", [bot.npcs()]);", "Something seen cannot be kept in memory"),
        ("bot.memory.set(\"c\", idle());", "An action cannot be kept in memory."),
        ("bot.memory.set(\"m\", bot.memory);", "Memory cannot hold memory or a request."),
        ("memory.world.set(\"t\", [bot.now]);", "A Tick cannot be kept in memory"),
        ("memory.world.set(\"r\", memory.user.set(\"x\", 1));", "Memory cannot hold memory or a request."),
        ("const l: unknown[] = []; bot.memory.set(\"l\", l); l.push(bot.now);", "A Tick cannot be kept in memory"),
        ("bot.memory.set(\"d\", ItemId.LOGS); memory.world.set(\"d\", ItemId.LOGS);", ""),
    ] {
        let mut lab = Lab::new();
        let b = lab.add("a", &script("", code));
        let got = lab.tick(b).unwrap_or_default();
        assert!(if says.is_empty() { got.is_empty() } else { got.contains(says) }, "{code}: {got}");
    }
}

#[test]
fn world_memory_is_changed_at_once_read_as_copies_and_shared_by_the_users_bots() {
    let src = script(
        "let out = \"\";",
        "const n = memory.world.getAndIncrement(\"n\");
    const l = memory.world.get(\"l\") ?? [];
    l.push(n);
    memory.world.set(\"l\", l);
    const copy = memory.world.get(\"l\");
    copy.push(99);
    out = `${n} ${memory.world.get(\"l\")} ${memory.world.incrementAndGet(\"n\")} ${memory.world.getAndAdd(\"n\", -1)}`;
    out += ` ${memory.world.compareAndSet(\"c\", undefined, [1])} ${memory.world.compareAndSet(\"c\", [2], 3)}`;
    out += ` ${memory.world.compareAndSet(\"c\", [1], 3)} ${memory.world.get(\"c\")} ${memory.world.setIfAbsent(\"c\", 4)}`;
    out += ` ${memory.world.getAndSet(\"c\", 5)} ${memory.world.keys()} ${memory.world.size}`;",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &src);
    let b = lab.add("b", &src);
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.shown(a, "out"), "0 0 2 2 true false true 3 false 3 c,l,n 3");
    assert_eq!(lab.shown(b, "out"), "1 0,1 3 3 false false false 5 false 5 c,l,n 3");
}

#[test]
fn a_tick_past_its_limit_undoes_its_world_memory_and_drops_its_requests() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let n = 0;\nlet r: unknown = undefined;",
            "n++;
    memory.world.set(\"w\", n);
    memory.world.getAndIncrement(\"count\");
    memory.world.delete(\"gone\");
    r = memory.user.set(\"u\", n);
    if (n === 2) {
        memory.world.clear();
        let i = 0;
        while (i < 1e9) i += 1;
    }",
        ),
    );
    lab.store.borrow().shared().world.expect("a world").borrow_mut().put("gone", Some(Rc::from(&[1u8][..])));
    assert_eq!(lab.world_tick(), vec![None]);
    let world = |lab: &Lab| {
        let w = lab.store.borrow().shared().world.expect("a world");
        let w = w.borrow();
        w.iter().map(|(k, v)| format!("{k}={}", bot_lang::mem::show(v).expect("a value"))).collect::<Vec<_>>()
    };
    assert_eq!(world(&lab), ["count=1", "w=1"]);
    assert_eq!(lab.tick_within(b, BUDGET).as_deref(), Some("over"));
    lab.store.borrow_mut().end_tick();
    assert_eq!(world(&lab), ["count=1", "w=1"]);
    let user = lab
        .store
        .borrow()
        .user()
        .iter()
        .map(|(k, v)| format!("{k}={}", bot_lang::mem::show(v).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(user, ["u=1"]);
}

#[test]
fn a_request_of_user_memory_is_answered_a_world_tick_later_in_the_order_sent() {
    let src = script(
        "let r: any = undefined;\nlet s: any = undefined;\nlet out = \"\";",
        "if (r === undefined) {
        r = memory.user.getAndIncrement(\"n\");
        s = memory.user.set(\"last\", bot.x);
    }
    out += `${r.done}:${r.ok}:${r.value}:${memory.user.get(\"n\")}:${s.ok} `;",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &src);
    let b = lab.add("b", &src);
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.shown(a, "out"), "false:undefined:undefined:undefined:undefined true:true:0:2:true ");
    assert_eq!(lab.shown(b, "out"), "false:undefined:undefined:undefined:undefined true:true:1:2:true ");
}

#[test]
fn another_bots_memory_reads_as_its_last_world_tick_left_it() {
    let mut lab = Lab::new();
    let a = lab.add("a", &script("let n = 0;", "n++;\n    bot.memory.set(\"n\", n).set(\"l\", [n, [n]]);"));
    let b = lab.add(
        "b",
        &script(
            "let out = \"\";",
            "const a = memory.of(\"a\");
    out += `${a === undefined ? \"none\" : `${a.get(\"n\")} ${a.get(\"l\")} ${a.has(\"l\")} ${a.keys()} ${a.size}`} ${memory.of(\"c\")};`;",
        ),
    );
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.shown(a, "n"), "2");
    assert_eq!(lab.shown(b, "out"), "none undefined;1 1,1 true l,n 2 undefined;");
}

#[test]
fn shared_memory_past_its_caps_faults_where_it_is_put() {
    for (code, says) in [
        (
            "let t = \"x\"; while (t.length < 16384) t += t; memory.world.set(\"l\", [t]);",
            "A value of more than 16 KB for memory.world.",
        ),
        (
            "let t = \"x\"; while (t.length < 8192) t += t; let k = 0; while (k < 9) { memory.world.set(`l${k}`, t); k += 1; }",
            "More than 64 KB in memory.world.",
        ),
        (
            "let i = 0; while (i < 65) { memory.user.set(\"k\", i); i += 1; }",
            "More than 64 requests of memory.user in one tick.",
        ),
        (
            "let t = \"x\"; while (t.length < 16384) t += t; memory.user.set(\"l\", t);",
            "A value of more than 16 KB for memory.user.",
        ),
        (
            "memory.world.set(\"t\", \"x\"); memory.world.getAndIncrement(\"t\");",
            "memory.world's \"t\" holds no number.",
        ),
        (
            "const s = new Set([1]); const k = s.keys(\"x\" as never);",
            "Only memory's keys are found by what they start with.",
        ),
        ("const x = memory.world.get(1 as unknown as string);", "memory.world's keys are texts."),
    ] {
        let mut lab = Lab::new();
        let b = lab.add("a", &script("", code));
        let got = lab.tick(b).unwrap_or_default();
        assert!(got.contains(says), "{code}: {got}");
    }
}

#[test]
fn compare_and_set_is_charged_by_what_it_compares() {
    let cost = |n: usize| {
        let mut lab = Lab::new();
        let b = lab.add(
            "a",
            &script(
                "let d = 0;",
                &format!(
                    "const l: number[] = [];
    let i = 0; while (i < {n}) {{ l.push(i); i += 1; }}
    const before = bot.cpu.used();
    memory.world.compareAndSet(\"k\", l, l);
    d = bot.cpu.used() - before;"
                ),
            ),
        );
        assert_eq!(lab.tick(b), None);
        (lab.shown(b, "d").parse::<f64>().expect("a number") * 1000.0).round() as u32
    };
    assert!(cost(1000) > cost(10) + 1000 * STEP, "{} {}", cost(1000), cost(10));
}

#[test]
fn many_bots_count_together_exactly_whichever_ticks_are_undone() {
    let src = script(
        "let ticks = bot.memory.get<number>(\"ticks\") ?? 0;
let asked: MemoryRequest<number> | undefined = undefined;
let answered = 0;",
        "ticks += 1;
    bot.memory.set(\"ticks\", ticks);
    memory.world.getAndIncrement(\"ticks\");
    const slot = `slot.${ticks % 8}`;
    const here = [ticks, 1];
    if (!memory.world.setIfAbsent(slot, here)) memory.world.compareAndSet(slot, here, undefined);
    if (asked === undefined || asked.done) {
        if (asked !== undefined && asked.ok) answered += 1;
        asked = memory.user.getAndIncrement(\"asked\");
    }
    const first = memory.of(\"bot0\");
    const seen = first === undefined ? 0 : first.get<number>(\"ticks\") ?? 0;
    let spin = 0;
    while (spin < (ticks * 7919) % 97 * 4) spin += 1;",
    );
    let mut lab = Lab::new();
    for b in 0..64 {
        lab.add(&format!("bot{b}"), &src);
    }
    let (mut stood, mut over, mut sent) = (0u64, 0u64, 0u64);
    for t in 0..40u32 {
        for b in 0..64 {
            // Some ticks run out of their limit, and are undone.
            let limit = if (t * 64 + b) % 5 == 0 { 300 } else { BUDGET };
            let fault = lab.tick_within(b as usize, limit);
            stood += fault.is_none() as u64;
            over += fault.is_some() as u64;
            assert!(fault.is_none() || fault.as_deref() == Some("over"), "{fault:?}");
        }
        sent = lab.store.borrow().user().get("asked").map_or(0, |v| bot_lang::mem::show(v).unwrap().parse().unwrap());
        lab.store.borrow_mut().end_tick();
    }
    let s = lab.store.borrow();
    let count = s.world().get("ticks").and_then(|v| bot_lang::mem::show(v)).unwrap();
    assert_eq!(count, stood.to_string());
    assert!(over > 64 * 40 / 8 && stood > 64 * 40 / 2, "{over} {stood}");
    let answered: u64 = (0..64).map(|b| lab.shown(b, "answered").parse::<u64>().unwrap()).sum();
    assert!(answered <= sent && sent > 0, "{answered} {sent}");
    let own: u64 =
        (0..64).map(|b| s.bot(&format!("bot{b}")).unwrap().show_key("ticks").unwrap().parse::<u64>().unwrap()).sum();
    assert_eq!(own, stood);
}
