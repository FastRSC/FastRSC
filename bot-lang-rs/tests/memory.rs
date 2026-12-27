//! Memory (mem.rs, store.rs): `bot.memory` and `bot.worldMemory` live objects of stores, saved by object and undone exactly with a tick; `bot.userMemory` asked by request and answered a world tick later; their
//! caps, and what they refuse.

mod world;

use bot_lang::api::{BUDGET, EARN, FIELD, FIND, SAVE_ITEM, SAVE_LIST, SAVE_SHIFT, STEP, TEXT_SHIFT};
use bot_lang::mem::{Image, MemStore, Piece, Streamed};
use bot_lang::memtree::{self, Kind};
use bot_lang::{Bot, Machine, Program};
use std::collections::HashMap;
use world::{World, compile, shown};

/// Bots of one user on one world, each a program, a machine and a name, sharing a store; a bot stopped is None.
struct Lab {
    store: MemStore<u32>,
    host: World,
    bots: Vec<Running>,
    /// The work of the last tick run.
    work: u32,
}

type Running = (Program, Machine<u32>, Option<Bot<u32>>, String);

impl Lab {
    fn new() -> Self {
        Lab { host: World { x: 3.0, read: Vec::new(), npcs: 1 }, store: MemStore::new(), bots: Vec::new(), work: 0 }
    }

    /// A bot named `name` of `src`, started from its memory as saved.
    fn add(&mut self, name: &str, src: &str) -> usize {
        let p = compile(src);
        let mut m = Machine::new();
        let (mem, read) = self.store.open(name);
        assert!(read, "{name}'s save reads");
        let bot = m.start_from(&p, &mut self.host, &mem).unwrap_or_else(|e| panic!("{name}: {}", e.message));
        self.bots.push((p, m, Some(bot), name.to_owned()));
        self.bots.len() - 1
    }

    /// Bot `i` stopped, its memory saved and closed.
    fn stop(&mut self, i: usize) {
        self.bots[i].2 = None;
        let name = self.bots[i].3.clone();
        self.store.close(&name);
    }

    /// Bot `i`, stopped, started again from its memory as saved.
    fn start(&mut self, i: usize) {
        let (mem, read) = self.store.open(&self.bots[i].3);
        assert!(read);
        let (p, m, bot, _) = &mut self.bots[i];
        *bot = Some(m.start_from(p, &mut self.host, &mem).expect("started"));
    }

    /// Bot `i`'s tick within `limit`, as a host runs one: undone past it or at a fault, then its requests sent and its
    /// memory saved. Its fault, or "over".
    fn tick_within(&mut self, i: usize, limit: u32) -> Option<String> {
        let (p, m, bot, _) = &mut self.bots[i];
        let bot = bot.as_mut().expect("running");
        let o = m.tick_within(p, bot, &mut self.host, false, limit);
        let (over, fault) = (o.over, o.error().map(|e| e.message.clone()));
        self.work = o.work;
        if fault.is_some() {
            m.undo(bot);
        }
        self.store.send(m.take_requests());
        self.store.save();
        if over { Some("over".into()) } else { fault }
    }

    fn tick(&mut self, i: usize) -> Option<String> {
        self.tick_within(i, BUDGET)
    }

    /// Every running bot's tick, in order, then the world tick's end.
    fn world_tick(&mut self) -> Vec<Option<String>> {
        let running: Vec<usize> = (0..self.bots.len()).filter(|&i| self.bots[i].2.is_some()).collect();
        let out = running.into_iter().map(|i| self.tick(i)).collect();
        self.store.end_tick();
        out
    }

    fn shown(&self, i: usize, name: &str) -> String {
        let (p, m, bot, _) = &self.bots[i];
        shown(p, m, bot.as_ref().expect("running"), &self.host, name)
    }

    /// Each field of bot `bot`'s memory as saved (None: the world's), shown.
    fn saved(&self, bot: Option<&str>) -> Vec<String> {
        let img = match bot {
            Some(b) => self.store.bot(b).cloned().unwrap_or_default(),
            None => self.store.world().clone(),
        };
        entries(&img)
    }

    /// Each field of bot `bot`'s memory as it is now (None: the world's), shown.
    fn live(&self, bot: Option<&str>) -> Vec<String> {
        entries(&self.store.live(bot).expect("open"))
    }

    fn kept(&self, i: usize) -> u32 {
        self.bots[i].2.as_ref().expect("running").kept()
    }

    /// Every running bot's counts, its memory's and the world's, against what they hold.
    fn audit(&self) {
        for (_, _, bot, name) in &self.bots {
            if let Some(bot) = bot {
                bot.audit().unwrap_or_else(|e| panic!("{name}: {e}"));
            }
        }
    }
}

/// Each store's saves as a host keeps them elsewhere (`Streamed`): its base and its log, by store (None the world's).
#[derive(Default)]
struct Elsewhere {
    stores: HashMap<Option<String>, (Streamed, Vec<u8>, Vec<u8>)>,
    wholes: u32,
    logs: u32,
}

impl Elsewhere {
    /// The saves `store` made since this last took them, sent.
    fn take(&mut self, store: &mut MemStore<u32>) {
        for (name, save) in store.take_saves() {
            let img = match &name {
                Some(b) => store.bot(b).cloned().expect("saved"),
                None => store.world().clone(),
            };
            let (sent, base, log) = self.stores.entry(name).or_default();
            match sent.next(&img, save.bytes) {
                Piece::Whole(b) => {
                    (*base, *log) = (b, Vec::new());
                    self.wholes += 1;
                }
                Piece::Log(l) => {
                    log.extend(l);
                    self.logs += 1;
                }
            }
            assert!(log.len() < base.len().max(64), "a log shorter than its base");
        }
    }

    /// Each store kept here read back is the store's save.
    fn check(&self, store: &MemStore<u32>, t: u32) {
        for (name, (_, base, log)) in &self.stores {
            let img = match name {
                Some(b) => store.bot(b).cloned().unwrap_or_default(),
                None => store.world().clone(),
            };
            assert_eq!(Image::from_parts(base, log).expect("read back"), img, "tick {t}: {name:?} kept elsewhere");
        }
    }
}

fn entries(img: &Image) -> Vec<String> {
    img.entries().into_iter().map(|(k, v)| format!("{k}={v}")).collect()
}

fn script(top: &str, body: &str) -> String {
    format!("{top}\nexport function onTick(): Action {{\n    {body}\n    return idle();\n}}\n")
}

#[test]
fn bot_memory_reads_as_an_object_of_text_keys() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let out = \"\";",
            "bot.memory[\"x.1\"] = 1;
    bot.memory[\"x.2\"] = [2];
    bot.memory.y = new Map([[\"k\", \"v\"]]);
    const m = bot.memory;
    out = `${Object.keys(m).length} ${m[\"x.1\"]} ${m[\"x.2\"]} ${m.y !== undefined} ${m.z !== undefined} ${m.z}`;
    delete m[\"x.1\"];
    out += ` ${Object.keys(m)} ${Object.keys(m).length} ${m === bot.memory} ${bot.memory.y.get(\"k\")}`;",
        ),
    );
    assert_eq!(lab.tick(b), None);
    assert_eq!(lab.shown(b, "out"), "3 1 2 true false undefined x.2,y 2 true v");
    lab.audit();
}

#[test]
fn bot_memory_is_there_from_the_top_level_on_once_saved_and_holds_its_objects_as_they_were() {
    let src = script(
        "let at = bot.memory.ring;
let out = \"\";",
        "if (at === undefined) {
        const ring: unknown[] = [1];
        ring.push(ring);
        const shared = new Set([\"s\"]);
        const pair = new Map<string, unknown>([[\"a\", shared], [\"b\", shared], [\"ring\", ring]]);
        bot.memory.ring = ring;
        bot.memory.pair = pair;
        bot.memory.shared = shared;
        return idle();
    }
    const pair = bot.memory.pair;
    const ring = bot.memory.ring;
    out = `${ring[0]} ${ring[1] === ring} ${pair.get(\"a\") === pair.get(\"b\")} ${pair.get(\"a\") === bot.memory.shared}`;
    out += ` ${pair.get(\"ring\") === ring} ${at === ring} ${[...pair.get(\"a\")]}`;",
    );
    let mut lab = Lab::new();
    let b = lab.add("a", &src);
    assert_eq!(lab.tick(b), None);
    lab.store.end_tick();
    // A session later: the bot started again from what the store saved.
    let saved = lab.store.bot("a").cloned().expect("saved");
    let again = Image::from_bytes(&saved.to_bytes()).expect("read back");
    assert_eq!(again, saved);
    let mut lab2 = Lab::new();
    assert!(lab2.store.set_bot("a", again));
    let b = lab2.add("a", &src);
    assert_eq!(lab2.tick(b), None);
    assert_eq!(lab2.shown(b, "out"), "1 true true true true true s");
    lab2.audit();
}

#[test]
fn a_change_to_what_bot_memory_holds_is_saved_and_one_let_go_of_leaves_the_save() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let n = 0;",
            "n++;
    if (n === 1) bot.memory.l = [1, [2]];
    if (n === 2) bot.memory.l[1].push(3);
    if (n === 3) bot.memory.l.pop();",
        ),
    );
    // The root, the list and the list in it.
    assert_eq!(lab.tick(b), None);
    assert_eq!(lab.store.bot("a").expect("saved").objs.len(), 3);
    let shown = |lab: &Lab| lab.store.bot("a").expect("saved").show_key("l").expect("l");
    assert_eq!(shown(&lab), "[1, [2]]");
    assert_eq!(lab.tick(b), None);
    assert_eq!(shown(&lab), "[1, [2, 3]]");
    assert_eq!(lab.tick(b), None);
    assert_eq!(shown(&lab), "[1]");
    assert_eq!(lab.store.bot("a").expect("saved").objs.len(), 2);
    lab.audit();
}

#[test]
fn a_list_of_bot_memory_changed_is_charged_its_save_by_the_items_changed() {
    // A list of 8 items in memory, an item written once or twice in a tick: SAVE_ITEM each time, whatever its length,
    // and SAVE_LIST once.
    let cost = |changes: u32, in_memory: bool| {
        let mut lab = Lab::new();
        let b = lab.add(
            "a",
            &script(
                "const l = [1, 2, 3, 4, 5, 6, 7, 8];\nlet keep = l;\nlet d = 0;\nlet n = 0;",
                &format!(
                    "n++;
    if (n === 1 && {in_memory}) bot.memory.l = l;
    if (n === 1) return idle();
    const before = bot.cpu.used();
    let i = 0; while (i < {changes}) {{ l[0] = i; i += 1; }}
    d = bot.cpu.used() - before;"
                ),
            ),
        );
        assert_eq!(lab.tick(b), None);
        assert_eq!(lab.tick(b), None);
        lab.shown(b, "d").parse::<f64>().expect("a number").round() as u32
    };
    assert_eq!(cost(1, true) - cost(1, false), SAVE_LIST + SAVE_ITEM);
    assert_eq!(cost(2, true) - cost(2, false), SAVE_LIST + 2 * SAVE_ITEM);
}

#[test]
fn bot_memory_past_its_cap_faults_where_it_grew_apart_from_the_variables() {
    // 32 KB kept by a variable and 32 KB by memory are within their caps; 32 KB more in memory is not.
    for (more, says) in [("", None), ("bot.memory.b = [t + \"y\"];", Some("More than 64 KB in bot.memory."))] {
        let mut lab = Lab::new();
        let b = lab.add(
            "a",
            &script(
                "let g = \"\";",
                &format!(
                    "let t = \"x\";
    while (t.length < 16384) t += t;
    g = t;
    bot.memory.a = [t];
    {more}"
                ),
            ),
        );
        assert_eq!(lab.tick(b).as_deref(), says);
        // The tick that faulted is undone: none of what it wrote stands, nor is saved.
        assert_eq!(lab.store.bot("a").map(|i| i.entries().len()), Some(if says.is_none() { 1 } else { 0 }));
        assert_eq!(lab.store.live(Some("a")).map(|i| i.entries().len()), Some(if says.is_none() { 1 } else { 0 }));
        lab.audit();
    }
}

#[test]
fn what_memory_cannot_hold_faults_where_it_is_put() {
    for (code, says) in [
        ("bot.memory.t = bot.now;", "A Tick cannot be kept in memory: keep a number of ticks."),
        ("bot.memory.l = [bot.npcs()];", "Something seen cannot be kept in memory"),
        ("bot.memory.c = idle();", "An action cannot be kept in memory."),
        ("bot.memory.m = bot.userMemory;", "Memory cannot hold bot.userMemory or a request."),
        ("bot.worldMemory.t = [bot.now];", "A Tick cannot be kept in memory"),
        ("bot.worldMemory.r = bot.userMemory.set(\"x\", 1);", "Memory cannot hold bot.userMemory or a request."),
        ("const l: unknown[] = []; bot.memory.l = l; l.push(bot.now);", "A Tick cannot be kept in memory"),
        ("bot.memory.d = ItemId.LOGS; bot.worldMemory.d = ItemId.LOGS;", ""),
    ] {
        let mut lab = Lab::new();
        let b = lab.add("a", &script("", code));
        let got = lab.tick(b).unwrap_or_default();
        assert!(if says.is_empty() { got.is_empty() } else { got.contains(says) }, "{code}: {got}");
    }
}

#[test]
fn world_memory_is_changed_at_once_and_its_objects_are_the_same_for_the_users_bots() {
    let src = script(
        "let out = \"\";
let mine: unknown[] | undefined = undefined;",
        "const n = bot.worldMemory.n ?? 0;
    bot.worldMemory.n = n + 1;
    if (bot.worldMemory.l === undefined) bot.worldMemory.l = [];
    const l = bot.worldMemory.l;
    l.push(n);
    mine = l;
    out = `${n} ${bot.worldMemory.l} ${Object.keys(bot.worldMemory)} ${mine === bot.worldMemory.l}`;",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &src);
    let b = lab.add("b", &src);
    assert_eq!(lab.world_tick(), vec![None, None]);
    assert_eq!(lab.shown(a, "out"), "0 0 n,l true");
    assert_eq!(lab.shown(b, "out"), "1 0,1 n,l true");
    // a holds the list b pushed to.
    assert_eq!(lab.shown(a, "mine"), "0,1");
    assert_eq!(lab.saved(None), ["n=2", "l=[0, 1]"]);
    lab.audit();
}

#[test]
fn a_tick_past_its_limit_undoes_its_world_memory_and_drops_its_requests() {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            "let n = 0;\nlet r: unknown = undefined;",
            "n++;
    bot.worldMemory.w = n;
    bot.worldMemory.count = (bot.worldMemory.count ?? 0) + 1;
    delete bot.worldMemory.gone;
    r = bot.userMemory.set(\"u\", n);
    if (n === 2) {
        for (const k of Object.keys(bot.worldMemory)) delete bot.worldMemory[k];
        let i = 0;
        while (i < 1e9) i += 1;
    }",
        ),
    );
    let w = lab.add("w", &script("", "if (bot.worldMemory.gone === undefined) bot.worldMemory.gone = 1;"));
    assert_eq!(lab.tick(w), None);
    lab.stop(w);
    assert_eq!(lab.saved(None), ["gone=1"]);
    assert_eq!(lab.world_tick(), vec![None]);
    assert_eq!(lab.saved(None), ["w=1", "count=1"]);
    assert_eq!(lab.tick_within(b, BUDGET).as_deref(), Some("over"));
    lab.store.end_tick();
    assert_eq!(lab.saved(None), ["w=1", "count=1"]);
    assert_eq!(lab.live(None), ["w=1", "count=1"]);
    let user =
        lab.store.user().iter().map(|(k, v)| format!("{k}={}", bot_lang::mem::show(v).unwrap())).collect::<Vec<_>>();
    assert_eq!(user, ["u=1"]);
    lab.audit();
}

#[test]
fn a_request_of_user_memory_is_answered_a_world_tick_later_in_the_order_sent() {
    let src = script(
        "let r: any = undefined;\nlet s: any = undefined;\nlet out = \"\";",
        "if (r === undefined) {
        r = bot.userMemory.getAndIncrement(\"n\");
        s = bot.userMemory.set(\"last\", bot.x);
    }
    out += `${r.done}:${r.ok}:${r.value}:${bot.userMemory.get(\"n\")}:${s.ok} `;",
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
fn user_memory_past_its_caps_and_what_is_no_more_fault_where_they_are_asked() {
    for (code, says) in [
        (
            "let t = \"x\"; while (t.length < 8192) t += t; let k = 0; while (k < 5) { bot.worldMemory[`l${k}`] = t + k; k += 1; }",
            "More than 64 KB in bot.worldMemory.",
        ),
        (
            "let i = 0; while (i < 65) { bot.userMemory.set(\"k\", i); i += 1; }",
            "More than 64 requests of bot.userMemory in one tick.",
        ),
        (
            "let t = \"x\"; while (t.length < 16384) t += t; bot.userMemory.set(\"l\", t);",
            "A value of more than 16 KB for bot.userMemory.",
        ),
        ("const x = bot.userMemory.get(1 as unknown as string);", "bot.userMemory's keys are texts."),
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
    bot.userMemory.compareAndSet(\"k\", l, l);
    d = bot.cpu.used() - before;"
                ),
            ),
        );
        assert_eq!(lab.tick(b), None);
        lab.shown(b, "d").parse::<f64>().expect("a number").round() as u32
    };
    assert!(cost(1000) > cost(10) + 1000 * STEP, "{} {}", cost(1000), cost(10));
}

#[test]
fn many_bots_count_together_exactly_whichever_ticks_are_undone() {
    let src = script(
        "let ticks = bot.memory.ticks ?? 0;
let asked: MemoryRequest<number> | undefined = undefined;
let answered = 0;",
        "ticks += 1;
    bot.memory.ticks = ticks;
    bot.worldMemory.ticks = (bot.worldMemory.ticks ?? 0) + 1;
    const slot = `slot.${ticks % 8}`;
    const here = [ticks, 1];
    if (bot.worldMemory[slot] === undefined) bot.worldMemory[slot] = here;
    else delete bot.worldMemory[slot];
    if (asked === undefined || asked.done) {
        if (asked !== undefined && asked.ok) answered += 1;
        asked = bot.userMemory.getAndIncrement(\"asked\");
    }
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
        sent = lab.store.user().get("asked").map_or(0, |v| bot_lang::mem::show(v).unwrap().parse().unwrap());
        lab.store.end_tick();
    }
    lab.audit();
    let count = lab.store.world().show_key("ticks").unwrap();
    assert_eq!(count, stood.to_string());
    assert!(over > 64 * 40 / 8 && stood > 64 * 40 / 2, "{over} {stood}");
    let answered: u64 = (0..64).map(|b| lab.shown(b, "answered").parse::<u64>().unwrap()).sum();
    assert!(answered <= sent && sent > 0, "{answered} {sent}");
    let own: u64 = (0..64)
        .map(|b| lab.store.bot(&format!("bot{b}")).unwrap().show_key("ticks").unwrap().parse::<u64>().unwrap())
        .sum();
    assert_eq!(own, stood);
}

#[test]
fn a_tick_undone_takes_back_each_key_it_changed_however_often_and_another_bots_changes_stand() {
    let mut lab = Lab::new();
    let a = lab.add(
        "a",
        &script(
            "let n = 0;",
            "n++;
    const w = bot.worldMemory;
    w.s = `a${n}`;
    let i = 0;
    while (i < 50) {
        w.c = (w.c ?? 0) + 1;
        w[`k${i % 3}`] = [i, n];
        i += 1;
    }
    delete w.k1;
    w.k1 = \"again\";
    w.k2 = n;",
        ),
    );
    let b = lab.add(
        "b",
        &script(
            "let n = 0;",
            "n++;
    const w = bot.worldMemory;
    let i = 0;
    while (i < 20) {
        w.s = `b${i}`;
        w.c = (w.c ?? 0) + 1;
        delete w.k0;
        w[`new${i}`] = i;
        i += 1;
    }
    w.k2 = \"b\";
    if (n === 2) {
        for (const k of Object.keys(w)) delete w[k];
        w.c = -1;
        w.k1 = \"b\";
        let j = 0;
        while (j < 1e9) j += 1;
    }",
        ),
    );
    assert_eq!(lab.tick(a), None);
    let after_a = ["s=\"a1\"", "c=50", "k0=[48, 1]", "k2=1", "k1=\"again\""];
    assert_eq!(lab.saved(None), after_a);
    // b's first tick stands.
    assert_eq!(lab.tick(b), None);
    lab.store.end_tick();
    let after_b = lab.saved(None);
    assert_eq!(after_b[..4], ["s=\"b19\"", "c=70", "k2=\"b\"", "k1=\"again\""]);
    assert_eq!(lab.tick(a), None);
    let after_a2 = lab.saved(None);
    assert_eq!(after_a2[..3], ["s=\"a2\"", "c=120", "k2=2"]);
    // b's second tick changes each key many times, deletes them all and sets them again, then runs out: all taken
    // back, the save and the live store alike.
    assert_eq!(lab.tick(b).as_deref(), Some("over"));
    assert_eq!(lab.saved(None), after_a2);
    assert_eq!(lab.live(None), after_a2);
    lab.audit();
}

#[test]
fn bot_memory_saves_each_key_changed_once_whatever_changed_it_and_reads_back_so() {
    let src = script(
        "let n = 0;
let out = \"\";",
        "n++;
    out = `${bot.memory.k0} ${bot.memory.k2} ${bot.memory.lit} ${bot.memory.k3 !== undefined}`;
    let i = 0;
    while (i < 20) {
        bot.memory[`k${i % 4}`] = [n, i];
        bot.memory.lit = n;
        i += 1;
    }
    delete bot.memory.k3;
    delete bot.memory[`k${2}`];
    bot.memory[`k${2}`] = `back${n}`;
    if (n === 3) for (const k of Object.keys(bot.memory)) delete bot.memory[k];",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &src);
    assert_eq!(lab.tick(a), None);
    assert_eq!(lab.saved(Some("a")), ["k0=[1, 16]", "lit=1", "k1=[1, 17]", "k2=\"back1\""]);
    assert_eq!(lab.tick(a), None);
    assert_eq!(lab.shown(a, "out"), "1,16 back1 1 false");
    assert_eq!(lab.saved(Some("a")), ["k0=[2, 16]", "lit=2", "k1=[2, 17]", "k2=\"back2\""]);
    // A bot started from what was saved reads it as the bot left it.
    let mut lab2 = Lab::new();
    lab2.store.set_bot("a", lab.store.bot("a").cloned().expect("saved"));
    let a2 = lab2.add("a", &src);
    assert_eq!(lab2.tick(a2), None);
    assert_eq!(lab2.shown(a2, "out"), "2,16 back2 2 false");
    assert_eq!(lab.tick(a), None);
    assert_eq!(lab.saved(Some("a")), Vec::<String>::new());
    lab.audit();
}

#[test]
fn an_object_is_saved_and_read_back_with_its_fields_in_order_and_its_shape() {
    let src = script(
        "let out = \"\";",
        "if (bot.memory.o === undefined) {
        const o: Record<string, unknown> = {b: 1, a: [2], 3: \"x\", 1: \"y\"};
        const t: Record<string, number> = {};
        t[\"k\" + 1] = 1;
        t.k0 = 0;
        bot.memory.o = o;
        bot.memory.t = t;
        bot.worldMemory.w = {z: 1, y: {q: 2}};
        return idle();
    }
    const o = bot.memory.o;
    const t = bot.memory.t;
    const w = bot.worldMemory.w;
    let before = bot.cpu.used();
    const x = o.b;
    const shaped = bot.cpu.used() - before;
    before = bot.cpu.used();
    const y = t.k0;
    const indexed = bot.cpu.used() - before;
    out = `${Object.keys(o)} ${o.a[0]} ${Object.entries(t)} ${Object.keys(w)} ${w.y.q} ${indexed - shaped}`;",
    );
    let mut lab = Lab::new();
    let b = lab.add("a", &src);
    assert_eq!(lab.tick(b), None);
    lab.store.end_tick();
    let saved = lab.store.bot("a").cloned().expect("saved");
    let again = Image::from_bytes(&saved.to_bytes()).expect("read back");
    assert_eq!(again, saved);
    let mut lab2 = Lab::new();
    lab2.store.set_bot("a", again);
    let world = lab.store.world().clone();
    lab2.store.set_world(world);
    let b = lab2.add("a", &src);
    assert_eq!(lab2.tick(b), None);
    // `o.b` found by its shape, read back; `t.k0` by its index, as `t` had before.
    assert_eq!(lab2.shown(b, "out"), format!("1,3,b,a 2 k1,1,k0,0 z,y 2 {}", FIND - FIELD));
    assert_eq!(lab.store.world().show_key("w").expect("w"), "{z: 1, y: {q: 2}}");
}

#[test]
fn a_list_of_memory_is_saved_by_the_items_changed_and_reads_back_as_it_was() {
    // A list of 200 items: each tick changes a few at its ends and inside; its save grows by those alone, and is folded
    // into the list's record once its edits take as much.
    let src = script(
        "let n = 0;",
        "n++;
    if (n === 1) {
        const l: unknown[] = [];
        let i = 0;
        while (i < 200) { l.push(i); i += 1; }
        bot.memory.l = l;
        bot.memory.m = [[\"x\"]];
        return idle();
    }
    const l = bot.memory.l;
    l.push(n, [n]);
    l.unshift(`u${n}`);
    l[5] = n * 10;
    l[6] = l[5];
    if (n % 3 === 0) { l.pop(); l.shift(); l.shift(); }
    if (n % 4 === 0) { l.push(n); l.pop(); l.unshift(n); l.shift(); }
    if (n % 5 === 0) l[l.length + 2] = \"past\";
    bot.memory.m[0].push(n);
    bot.memory.m[0][0] = `y${n}`;",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &src);
    assert_eq!(lab.tick(a), None);
    for n in 2..=40 {
        let before = lab.store.bot("a").expect("saved").bytes();
        assert_eq!(lab.tick(a), None);
        let img = lab.store.bot("a").expect("saved");
        // Each tick's edits are some tens of bytes, never the list again, and folded into it once they take as much.
        let whole = img.compacted().bytes();
        assert!(
            img.bytes() < before + 128 && img.bytes() < 2 * whole + 256,
            "tick {n}: {} after {before}",
            img.bytes()
        );
        assert_eq!(lab.saved(Some("a")), lab.live(Some("a")), "tick {n}");
        let again = Image::from_bytes(&img.to_bytes()).expect("read back");
        assert_eq!(&again, img);
        let mut lab2 = Lab::new();
        assert!(lab2.store.set_bot("a", again));
        let (s2, read) = lab2.store.open("a");
        assert!(read);
        assert_eq!(entries(&lab2.store.live(Some("a")).expect("open")), lab.live(Some("a")), "tick {n}: reloaded");
        drop(s2);
    }
    lab.audit();
}

#[test]
fn a_fault_undoes_what_its_tick_changed_of_every_store_and_saves_none_of_it() {
    let mut lab = Lab::new();
    let a = lab.add("a", &script("", "if (bot.worldMemory.l === undefined) bot.worldMemory.l = [1, 2, 3];"));
    let b = lab.add(
        "b",
        &script(
            "let n = 0;\nlet r: unknown = undefined;",
            "n++;
    bot.memory.n = n;
    bot.worldMemory.w = [n];
    const l = bot.worldMemory.l;
    if (l !== undefined) { l.push(n); l.shift(); l[0] = n; bot.worldMemory.fromB = {n: n}; }
    r = bot.userMemory.set(\"u\", n);
    if (n === 2) {
        delete bot.worldMemory.w;
        bot.memory.l = [bot.now];
    }",
        ),
    );
    assert_eq!(lab.world_tick(), vec![None, None]);
    let stores: [Option<&str>; 3] = [Some("a"), Some("b"), None];
    let saved: Vec<Vec<String>> = stores.iter().map(|s| lab.saved(*s)).collect();
    assert_eq!(saved[2], ["l=[1, 3, 1]", "w=[1]", "fromB={n: 1}"]);
    let kept = (lab.kept(a), lab.kept(b));
    assert!(lab.tick(b).expect("a fault").contains("A Tick cannot be kept in memory"));
    lab.store.end_tick();
    for (s, was) in stores.iter().zip(&saved) {
        assert_eq!(&lab.saved(*s), was, "{s:?} saved");
        assert_eq!(&lab.live(*s), was, "{s:?} live");
    }
    assert_eq!((lab.kept(a), lab.kept(b)), kept);
    let user =
        lab.store.user().iter().map(|(k, v)| format!("{k}={}", bot_lang::mem::show(v).unwrap())).collect::<Vec<_>>();
    assert_eq!(user, ["u=1"]);
    lab.audit();
}

#[test]
fn a_write_into_another_bots_graph_is_not_faulted_for_a_ring_none_reaches() {
    // a and b hold x; x leaves world memory and is a's. a hangs a ring of 48 KB on x and lets go of it: none reaches
    // it, but a counts it until a count of its own. b writes 24 KB into x, past a's cap as counted, within it as reached.
    let own = script(
        "let held: any = undefined;\nlet n = 0;",
        "n++;
    if (held === undefined) held = bot.worldMemory.x;
    if (n === 2) delete bot.worldMemory.x;
    if (n === 3) {
        let t = \"x\";
        while (t.length < 16384) t += t;
        const ring: any = {t: t};
        ring.self = ring;
        held.ring = ring;
    }
    if (n === 4) delete held.ring;",
    );
    let writer = script(
        "let held: any = undefined;\nlet n = 0;",
        "n++;
    if (held === undefined) held = bot.worldMemory.x;
    if (n === 5) {
        let t = \"y\";
        while (t.length < 8192) t += t;
        held.big = [t];
    }",
    );
    let mut lab = Lab::new();
    let a = lab.add("a", &script("", "if (bot.worldMemory.x === undefined) bot.worldMemory.x = {};"));
    assert_eq!(lab.tick(a), None);
    lab.stop(a);
    let a = lab.add("a", &own);
    lab.add("b", &writer);
    for _ in 0..4 {
        assert_eq!(lab.world_tick(), vec![None, None]);
        lab.audit();
    }
    // a keeps x and the ring none reaches.
    assert!(lab.kept(a) > 48 << 10, "{}", lab.kept(a));
    assert_eq!(lab.world_tick(), vec![None, None]);
    // b's write stood, and a keeps x and what b put on it.
    assert!(lab.kept(a) > 24 << 10 && lab.kept(a) < 26 << 10, "{}", lab.kept(a));
    lab.audit();
}

/// Three bots writing at random to their memory, the world's and each other's, holding what they read in their
/// variables, changing lists at their ends and inside, writing into objects that other bots keep and hanging rings on
/// them, some ticks run out or fault and are undone, bots stopped and started again: after each tick every graph's
/// counts are what a count from scratch makes them, each store's save is what it holds and reads back so, and a tick
/// undone leaves every store as it was.
#[test]
fn stores_shared_by_bots_count_save_and_undo_exactly_at_random() {
    let src = script(
        "let seed = bot.memory.seed ?? (bot.x * 7919);
let held: unknown[] = [];
let objs: any[] = [];
let n = 0;",
        "n++;
    seed = (seed + bot.x * 31) % 2147483648;
    let ops = 0;
    while (ops < 24) {
        ops += 1;
        seed = (seed * 1103515245 + 12345) % 2147483648;
        const r = seed % 1000;
        const q = Math.floor(seed / 1000) % 1000;
        const to = Math.floor(r / 10) % 2 === 0 ? bot.memory : bot.worldMemory;
        if (to !== undefined) {
            const key = `k${r % 3}`;
            const lk = `l${r % 3}`;
            const ok = `o${r % 2}`;
            const op = Math.floor(r / 40) % 11 + (q % 3 === 0 ? 11 : 0);
            if (op === 0) to[key] = n;
            else if (op === 1) to[lk] = [n, [n, `t${n}`]];
            else if (op === 2) to[key] = {v: n, w: {x: [n]}};
            else if (op === 3 && held.length > 0) to[key] = held[r % held.length];
            else if (op === 4) delete to[r % 2 === 0 ? key : lk];
            else if (op === 5 && to[lk] !== undefined) to[lk].push(n);
            else if (op === 6 && to[key] !== undefined) held.push(to[key]);
            else if (op === 7) held.shift();
            else if (op === 8) {
                const o: any = {n: n};
                o.self = o;
                to[key] = o;
            } else if (op === 9) {
                const s = to === bot.memory ? bot.worldMemory : bot.memory;
                to[key] = s[`k${(r + 2) % 3}`];
            } else if (op === 10 && held.length > 0) {
                const l: unknown[] = [held[0]];
                held.push(l);
                to[key] = l;
            } else if (op === 11 && to[lk] !== undefined) {
                if (q % 2 === 0) to[lk].pop();
                else to[lk].shift();
            } else if (op === 12 && to[lk] !== undefined) {
                if (q % 2 === 0) to[lk].unshift(n, [`u${n}`]);
                else to[lk].push(n, n);
            } else if (op === 13 && to[lk] !== undefined) {
                to[lk][q % 5] = q % 2 === 0 ? n : [n];
            } else if (op === 14) {
                if (to[ok] === undefined) to[ok] = {n: n, kids: [{n: n}]};
                objs.push(to[ok]);
            } else if (op === 15 && objs.length > 0) {
                const o = objs[q % objs.length];
                if (q % 4 === 0) {
                    let t = \"r\";
                    while (t.length < 2048) t += t;
                    const ring: any = {n: n, t: t + n};
                    ring.self = ring;
                    o.ring = ring;
                } else if (q % 4 === 1) delete o.ring;
                else if (q % 4 === 2) o.kids.push({n: n});
                else o.kids.shift();
            } else if (op === 16 && objs.length > 0 && q % 7 === 0) {
                let t = \"z\";
                while (t.length < 4096 * (1 + q % 2)) t += t;
                objs[q % objs.length].big = [t, t + n];
            } else if (op === 17 && q % 20 === 0) {
                to[key] = [n];
                const l: unknown[] = [];
                to[lk] = l;
                l.push(bot.now);
            } else if (op === 18 && q % 3 === 0) {
                delete to[ok];
            } else if (op === 19 && objs.length > 0) {
                objs.shift();
            }
        }
    }
    while (objs.length > 6) objs.shift();
    while (held.length > 8) held.shift();
    bot.memory.seed = seed;",
    );
    let (mut overs, mut faults, mut stops, mut edited) = (0, 0, 0, 0);
    // Each run its bots' positions from a salt of its own, which their seeds mix in each tick.
    for salt in 0..4u32 {
        let mut lab = Lab::new();
        lab.store.keep_saves();
        let mut elsewhere = Elsewhere::default();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            lab.host.x = 3.0 + (i as u32 + salt * 5) as f64;
            lab.add(name, &src);
        }
        let names: [Option<&str>; 4] = [Some("a"), Some("b"), Some("c"), None];
        for t in 0..300u32 {
            if t % 3 == 1 {
                // The owner's edit between ticks, of a store as it is: what the bots hold of it changed in place.
                let n = names[(t / 3 % 4) as usize];
                if let Some(live) = lab.store.live(n) {
                    let kind = if n.is_some() { Kind::Bot } else { Kind::World };
                    let tree = memtree::show_image(kind, &live).expect("readable").tree;
                    let keys: Vec<String> = tree["items"]
                        .as_array()
                        .expect("items")
                        .iter()
                        .map(|p| p[0].as_str().expect("a field").to_owned())
                        .collect();
                    let any = keys.get((t as usize * 7) % keys.len().max(1)).cloned().unwrap_or("k0".into());
                    let r = t / 3 % 3;
                    let num = |x: u32| serde_json::json!({"t": "num", "v": x});
                    // Values of the shapes the script writes at each key, so that its turns go on as they would.
                    let edits = match t / 3 % 9 {
                        0 => serde_json::json!([{"at": [{"key": any}], "delete": true}]),
                        1 => {
                            serde_json::json!([{"at": [{"key": format!("k{r}")}], "set": {"t": "obj", "items": [["v", num(t)], ["w", {"t": "obj", "items": [["x", {"t": "list", "items": [num(t)]}]]}]]}}])
                        }
                        2 => {
                            serde_json::json!([{"at": [{"key": format!("l{r}")}], "set": {"t": "list", "items": [num(t), {"t": "list", "items": [num(t), {"t": "text", "v": "e"}]}]}}])
                        }
                        3 => {
                            serde_json::json!([{"at": [{"key": format!("l{r}")}], "add": num(t)}, {"at": [{"key": format!("k{r}")}], "set": num(t)}])
                        }
                        4 => {
                            serde_json::json!([{"at": [{"key": format!("o{}", r % 2)}, {"key": "n"}], "set": num(t)}, {"at": [{"key": format!("o{}", r % 2)}, {"key": "kids"}], "add": {"t": "obj", "items": [["n", num(t)]]}}])
                        }
                        5 => serde_json::json!([{"at": [{"key": format!("l{r}")}, {"index": 0}], "delete": true}]),
                        6 => {
                            serde_json::json!([{"at": [{"key": format!("o{}", r % 2)}, {"key": "ring"}], "delete": true}, {"at": [{"key": format!("l{r}")}, {"index": 1}], "set": num(t)}])
                        }
                        7 if t % 4 == 0 => serde_json::json!([{"clear": true}]),
                        _ => {
                            serde_json::json!([{"at": [{"key": "pad"}], "set": {"t": "text", "v": "p".repeat((t as usize * 131) % 3000)}}])
                        }
                    };
                    if lab.store.edit(n, edits.to_string().as_bytes()).expect("readable").is_ok() {
                        edited += 1;
                    }
                    elsewhere.take(&mut lab.store);
                    elsewhere.check(&lab.store, t);
                    lab.audit();
                    assert_eq!(lab.saved(n), entries(&lab.store.live(n).expect("open")), "tick {t}: {n:?} edited");
                }
            }
            for i in 0..3 {
                if lab.bots[i].2.is_none() {
                    if t % 7 == 0 {
                        lab.start(i);
                        lab.audit();
                    }
                    continue;
                }
                let before: Vec<Option<Vec<String>>> =
                    names.iter().map(|n| lab.store.live(*n).map(|img| entries(&img))).collect();
                let limit = if (t * 3 + i as u32).is_multiple_of(11) { 2000 + t * 37 % 4000 } else { BUDGET };
                lab.host.x = ((t * 7 + i as u32 * 13 + salt * 29) % 89) as f64;
                let fault = lab.tick_within(i, limit);
                elsewhere.take(&mut lab.store);
                elsewhere.check(&lab.store, t);
                match fault.as_deref() {
                    None => {}
                    Some(f) => {
                        match f {
                            "over" => overs += 1,
                            f if f.contains("More than 64 KB") || f.contains("A Tick cannot be kept") => faults += 1,
                            f => panic!("tick {t} of bot {i}: {f}"),
                        }
                        let after: Vec<Option<Vec<String>>> =
                            names.iter().map(|n| lab.store.live(*n).map(|img| entries(&img))).collect();
                        for (k, (x, y)) in after.iter().zip(&before).enumerate() {
                            if x != y {
                                let (x, y) = (x.clone().unwrap_or_default(), y.clone().unwrap_or_default());
                                let gone: Vec<&String> = y.iter().filter(|e| !x.contains(e)).collect();
                                let new: Vec<&String> = x.iter().filter(|e| !y.contains(e)).collect();
                                panic!("tick {t} of bot {i} undone ({f}): store {k} lost {gone:?}, gained {new:?}");
                            }
                        }
                    }
                }
                lab.audit();
                for n in names {
                    if let Some(live) = lab.store.live(n) {
                        assert!(!lab.store.over(n), "tick {t}: {n:?} over its cap");
                        assert_eq!(lab.saved(n), entries(&live), "tick {t}: the save of {n:?}");
                    }
                }
                if t % 10 == 9 {
                    // Each save read back: as bytes, and as a store opened from it.
                    for n in names {
                        let img = match n {
                            Some(b) => lab.store.bot(b).cloned().unwrap_or_default(),
                            None => lab.store.world().clone(),
                        };
                        let again = Image::from_bytes(&img.to_bytes()).expect("read back");
                        assert_eq!(again, img, "tick {t}: {n:?} read back");
                        let mut other: MemStore<u32> = MemStore::new();
                        match n {
                            Some(b) => {
                                assert!(other.set_bot(b, again));
                                assert!(other.open(b).1);
                            }
                            None => assert!(other.set_world(again)),
                        }
                        assert_eq!(entries(&other.live(n).expect("open")), entries(&img), "tick {t}: {n:?} opened");
                    }
                }
            }
            lab.store.end_tick();
            elsewhere.take(&mut lab.store);
            if t % 13 == 5 {
                let i = (t / 13 % 3) as usize;
                if lab.bots[i].2.is_some() {
                    let name = lab.bots[i].3.clone();
                    let live = lab.live(Some(&name));
                    lab.stop(i);
                    elsewhere.take(&mut lab.store);
                    elsewhere.check(&lab.store, t);
                    stops += 1;
                    lab.audit();
                    assert_eq!(lab.saved(Some(&name)), live, "{name} saved as it stopped");
                }
            }
        }
        assert!(elsewhere.wholes > 20 && elsewhere.logs > 100, "{} {}", elsewhere.wholes, elsewhere.logs);
    }
    assert!(overs > 10 && faults > 10 && stops > 10 && edited > 200, "{overs} {faults} {stops} {edited}");
}

/// The work of `body` in a bot's second tick: `c` its variable, declared by `decl`, and `T` a text of `n` characters
/// (a power of 2), which its first tick makes, then runs `setup` and, where `stored`, moves `c` into `bot.memory`. `N`
/// in `body` is `n`.
fn work_of(decl: &str, setup: &str, body: &str, n: u32, stored: bool) -> u32 {
    let mut lab = Lab::new();
    let b = lab.add(
        "a",
        &script(
            &format!("{decl}\nlet T = \"\";\nlet tk = 0;\nlet d = 0;"),
            &format!(
                "tk++;
    if (tk === 1) {{
        T = \"x\";
        while (T.length < {n}) T += T;
        {setup}
        if ({stored}) bot.memory.c = c;
        return idle();
    }}
    const before = bot.cpu.used();
    {}
    d = bot.cpu.used() - before;",
                body.replace('N', &n.to_string())
            ),
        ),
    );
    assert_eq!(lab.tick(b), None, "{body}: its first tick");
    assert_eq!(lab.tick(b), None, "{body}");
    lab.audit();
    lab.shown(b, "d").parse::<f64>().expect("a number").round() as u32
}

/// What `body` is charged by its values' bytes as `c`'s store saves them: its work with `T` of `n` characters against
/// one, `c` in `bot.memory`, less the same out of it.
fn bytes_charge(decl: &str, setup: &str, body: &str, n: u32) -> i64 {
    let w = |n: u32, stored: bool| work_of(decl, setup, body, n, stored) as i64;
    (w(n, true) - w(1, true)) - (w(n, false) - w(1, false))
}

/// A `STEP` per 2^SAVE_SHIFT bytes.
fn per_bytes(bytes: u64) -> i64 {
    ((bytes >> SAVE_SHIFT) * STEP as u64) as i64
}

/// A text of `n` ASCII characters as a save writes it: its tag, its length and its bytes.
fn text_slot(n: u64) -> u64 {
    1 + if n < 128 { 1 } else { 2 } + n
}

#[test]
fn each_write_into_a_memory_is_charged_the_bytes_its_save_writes_of_it_before_the_write() {
    let obj = "let c: Record<string, unknown> = {x: \"\", y: 0};";
    let map = "let c = new Map<unknown, unknown>([[\"k\", 0]]);";
    let set = "let c = new Set<unknown>();";
    let list = "let c: unknown[] = [1, 2];";
    let long = text_slot(4096);
    // Each key's bytes and the value's, as `mem::slot_bytes`: a short key 3 or 4 and an undefined item 1 (the rest),
    // and each `T`, of 4,096 characters 4,099 against 3. `T` as a key is charged its text besides (`SAVE_ENTRY`'s).
    let cases: &[(&str, &str, &str, u64, u64, bool)] = &[
        (obj, "", "c.x = T;", 3, 1, false),
        (obj, "", "c.z = T;", 3, 1, false),
        (obj, "", "c[\"k\" + tk] = T;", 4, 1, false),
        (obj, "", "Object.assign(c, {x: T});", 3, 1, false),
        (map, "", "c.set(\"k\", T);", 3, 1, false),
        (map, "", "c.set(\"j\", T);", 3, 1, false),
        (map, "c.set(T, 1);", "c.delete(T);", 0, 1, true),
        (set, "", "c.add(T);", 0, 1, true),
        (list, "", "c.push(T, T);", 0, 2, false),
        (list, "", "c.unshift(T);", 0, 1, false),
        (list, "", "c[0] = T;", 0, 1, false),
        (list, "", "c[4] = T;", 2, 1, false),
        (list, "", "c.splice(1, 0, T);", 0, 1, false),
    ];
    let key_text = (4096 >> TEXT_SHIFT) * STEP as i64;
    for &(decl, setup, body, rest, texts, key) in cases {
        let key = if key { key_text } else { 0 };
        let charged = per_bytes(rest + texts * long) - per_bytes(rest + texts * text_slot(1)) + key;
        assert_eq!(bytes_charge(decl, setup, body, 4096), charged, "{body}");
    }
    // A list made longer: an undefined item a byte.
    assert_eq!(bytes_charge(list, "", "c.length = 2 + N;", 1024), per_bytes(1024) - per_bytes(1));
    // A list sorted is saved again whole, charged by what it holds as counted (`RESAVE`), no less than its bytes.
    let sorted = bytes_charge("let c: string[] = [\"b\", \"a\"];", "c[0] = T;", "c.sort();", 4096);
    assert!(sorted >= per_bytes(long), "{sorted}");
    // Moved in, or copied from another memory, a list's record: its tag, its count and its items, beside its text's
    // cost.
    let record = per_bytes(2 + long) + (4096 >> TEXT_SHIFT) * STEP as i64;
    for body in ["bot.memory.k = [T];", "bot.memory.k = bot.worldMemory.w;"] {
        let w = |n: u32| work_of(list, "bot.worldMemory.w = [T];", body, n, true) as i64;
        assert_eq!(w(4096) - w(1), record, "{body}");
    }
}

#[test]
fn texts_swapped_into_a_memory_are_charged_each_time_so_its_saves_stay_within_the_work_paid() {
    // Two texts of 4,096 characters kept in variables, put into four fields of bot.memory in turn each tick: the same
    // values each other tick, already in the store, each write its 4,099 bytes again. A tick's saves are never more
    // than 2^SAVE_SHIFT bytes a STEP of its work, so a bot earning EARN a tick saves at most EARN / STEP of them.
    let src = script(
        "let a = \"a\";\nlet b = \"b\";\nlet tk = 0;",
        "tk++;
    if (tk === 1) { while (a.length < 4096) { a += a; b += b; } }
    const v = tk % 2 === 0 ? a : b;
    bot.memory.w = v;
    bot.memory.x = v;
    bot.memory.y = v;
    bot.memory.z = v;",
    );
    let mut lab = Lab::new();
    lab.store.keep_saves();
    let i = lab.add("a", &src);
    let mut works = Vec::new();
    for tk in 1..=20 {
        assert_eq!(lab.tick(i), None);
        let saved: usize = lab.store.take_saves().iter().map(|(_, s)| s.bytes.len()).sum();
        assert!(saved > 4 * 4096, "tick {tk}: {saved} bytes saved");
        assert!((saved as u64) >> SAVE_SHIFT <= (lab.work / STEP) as u64, "tick {tk}: {saved} bytes for {}", lab.work);
        works.push(lab.work);
    }
    // Each tick pays its four writes' bytes, a STEP per 16 of them.
    assert!(works[2..].iter().all(|&w| w >= 4 * per_bytes(text_slot(4096)) as u32), "{works:?}");
    assert_eq!((EARN / STEP) << SAVE_SHIFT, 47_616, "the most a bot's saves write a tick at its earnings");
    lab.audit();
}

/// An edit by the store's owner (`MemStore::edit`), as JSON.
fn edit(lab: &mut Lab, bot: Option<&str>, edits: &str) -> Result<(), String> {
    lab.store.edit(bot, edits.as_bytes()).expect("a store that reads")
}

#[test]
fn an_edit_changes_the_live_store_in_place_and_a_script_holding_what_it_changes_sees_it() {
    let mut lab = Lab::new();
    lab.store.keep_saves();
    let mut elsewhere = Elsewhere::default();
    let a = lab.add(
        "a",
        &format!(
            "let held: any = undefined;\nlet items: any = undefined;\nlet out = \"\";\nexport function onTick(): Action {{
    if (held === undefined) {{
        bot.memory.pad = \"{}\";
        bot.memory.o = {{x: 1, y: 2}};
        bot.memory.l = [1, 2, 3];
        held = bot.memory.o;
        items = bot.memory.l;
    }}
    out = `${{held.x}} ${{held.y}} ${{items}} ${{bot.memory.o === held}} ${{bot.memory.l === items}}`;
    return idle();
}}
",
            "p".repeat(1000)
        ),
    );
    assert_eq!(lab.world_tick(), vec![None]);
    elsewhere.take(&mut lab.store);
    assert_eq!(lab.shown(a, "out"), "1 2 1,2,3 true true");
    let (wholes, logs) = (elsewhere.wholes, elsewhere.logs);
    edit(
        &mut lab,
        Some("a"),
        r#"[{"at":[{"key":"o"},{"key":"x"}],"set":{"t":"num","v":5}},
            {"at":[{"key":"o"},{"key":"y"}],"delete":true},
            {"at":[{"key":"l"},{"index":1}],"set":{"t":"num","v":20}},
            {"at":[{"key":"l"}],"add":{"t":"num","v":4}},
            {"at":[{"key":"n"}],"set":{"t":"obj","items":[["deep",{"t":"list","items":[{"t":"text","v":"t"}]}]]}}]"#,
    )
    .expect("done");
    lab.audit();
    elsewhere.take(&mut lab.store);
    assert_eq!((elsewhere.wholes, elsewhere.logs), (wholes, logs + 1), "the edit goes as the log's next part");
    elsewhere.check(&lab.store, 1);
    assert_eq!(lab.world_tick(), vec![None]);
    assert_eq!(lab.shown(a, "out"), "5 undefined 1,20,3,4 true true", "the objects held are the store's, changed");
    assert_eq!(lab.saved(Some("a")), lab.live(Some("a")));
    // An item taken from among the others: the list written whole, in the log all the same.
    edit(&mut lab, Some("a"), r#"[{"at":[{"key":"l"},{"index":0}],"delete":true}]"#).expect("done");
    elsewhere.take(&mut lab.store);
    elsewhere.check(&lab.store, 2);
    assert_eq!(lab.world_tick(), vec![None]);
    assert_eq!(lab.shown(a, "out"), "5 undefined 20,3,4 true true");
    // A field deleted that the script holds: what it holds leaves the store and is its own.
    let kept = lab.kept(a);
    edit(&mut lab, Some("a"), r#"[{"at":[{"key":"o"}],"delete":true}]"#).expect("done");
    lab.audit();
    assert!(lab.kept(a) > kept, "the bot keeps what left the store");
    assert_eq!(lab.world_tick(), vec![None]);
    assert_eq!(lab.shown(a, "out"), "5 undefined 20,3,4 false true");
    elsewhere.take(&mut lab.store);
    elsewhere.check(&lab.store, 3);
    assert_eq!(elsewhere.wholes, wholes, "every edit went as a log part");
    // A crash: what was kept elsewhere, base and log, loads the store with every edit.
    let (_, base, log) = &elsewhere.stores[&Some("a".to_owned())];
    let mut after = Lab::new();
    after.store.set_bot("a", Image::from_parts(base, log).expect("read back"));
    let b = after.add("a", &script("let out = \"\";", "out = `${bot.memory.o} ${bot.memory.l} ${bot.memory.n.deep}`;"));
    assert_eq!(after.world_tick(), vec![None]);
    assert_eq!(after.shown(b, "out"), "undefined 20,3,4 t");
    assert_eq!(after.saved(Some("a")), lab.saved(Some("a")));
}

#[test]
fn an_edit_and_a_scripts_writes_stand_in_the_order_made_the_later_on_a_key_both_wrote() {
    let mut lab = Lab::new();
    let a = lab.add(
        "a",
        &script(
            "let n = 0;\nlet out = \"\";",
            "n++;
    out = `${bot.memory.k} ${bot.memory.e} ${bot.worldMemory.w} ${bot.worldMemory.e}`;
    bot.memory.k = n;
    bot.worldMemory.w = n;",
        ),
    );
    assert_eq!(lab.world_tick(), vec![None]);
    // The edit after the script's tick: on the key both write, the edit stands until the script writes it again.
    edit(
        &mut lab,
        Some("a"),
        r#"[{"at":[{"key":"k"}],"set":{"t":"text","v":"edited"}},{"at":[{"key":"e"}],"set":{"t":"num","v":7}}]"#,
    )
    .expect("done");
    edit(&mut lab, None, r#"[{"at":[{"key":"e"}],"set":{"t":"num","v":8}}]"#).expect("done");
    assert_eq!(lab.live(Some("a")), ["k=\"edited\"", "e=7"]);
    assert_eq!(lab.world_tick(), vec![None]);
    assert_eq!(lab.shown(a, "out"), "edited 7 1 8", "the edits read as the script's tick begins");
    assert_eq!(
        lab.saved(Some("a")),
        ["k=2", "e=7"],
        "the script's later write stands; the key it did not write keeps the edit"
    );
    assert_eq!(lab.saved(None), ["w=2", "e=8"]);
    // Made on a store whatever changed since it was read: no edit is refused for a script's write.
    for n in 0..3 {
        edit(&mut lab, Some("a"), &format!(r#"[{{"at":[{{"key":"e"}}],"set":{{"t":"num","v":{n}}}}}]"#)).expect("done");
        assert_eq!(lab.world_tick(), vec![None]);
    }
    assert_eq!(lab.saved(Some("a")), ["k=5", "e=2"]);
    lab.audit();
}

#[test]
fn an_edit_past_a_limit_or_a_place_that_is_not_changes_nothing_and_a_stopped_bots_store_is_edited_too() {
    let mut lab = Lab::new();
    let a = lab.add(
        "a",
        &script("let held: any = undefined;", "if (held === undefined) { bot.memory.l = [1]; held = bot.memory.l; }"),
    );
    assert_eq!(lab.world_tick(), vec![None]);
    let big = "x".repeat(40_000);
    let why = edit(&mut lab, Some("a"), &format!(r#"[{{"at":[{{"key":"l"}},{{"index":0}}],"set":{{"t":"num","v":2}}}},{{"at":[{{"key":"b"}}],"set":{{"t":"text","v":"{big}"}}}}]"#))
        .expect_err("past the cap");
    assert!(why.starts_with("bot.memory would take ") && why.ends_with(" of its 65,536."), "{why}");
    let why = edit(
        &mut lab,
        Some("a"),
        r#"[{"at":[{"key":"l"},{"index":0}],"set":{"t":"num","v":2}},{"at":[{"key":"nope"}],"delete":true}]"#,
    )
    .expect_err("no such key");
    assert_eq!(why, "Nothing at \"nope\".");
    assert_eq!(lab.live(Some("a")), ["l=[1]"], "all or none");
    lab.audit();
    lab.stop(a);
    edit(&mut lab, Some("a"), r#"[{"at":[{"key":"l"}],"add":{"t":"num","v":2}}]"#).expect("done");
    assert_eq!(lab.saved(Some("a")), ["l=[1, 2]"]);
    lab.start(a);
    assert_eq!(lab.live(Some("a")), ["l=[1, 2]"]);
    assert_eq!(lab.store.edit(Some("a"), b"[]"), Some(Ok(())));
}
