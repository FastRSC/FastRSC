// Records the lab's TypeScript runtime (web/frontend/src/lab/bots/lang/run.ts) running scenarios in the lab's sim, for
// bot-lang-rs's differential test: each program's IR, and per tick every Host call with its answer, the whole
// TickResult and the state when it was written. The Rust runtime replays the answers and must give the same.
//
//   node bot-lang-rs/harness/record.ts [corpus.json.gz]
//
// The scenarios: the woodcutter, the miner and a woodcutter that clicks every tick over thousands of ticks on several
// seeds, the world disturbed at random (deaths, fights, felled trees, a blocked bridge, empty shops, teleports); the
// scripts of lang.test.ts and sim.test.ts as those tests run them; and scripts/*.ts here, which reach every value, fault
// and mark the runtime has. Beside them, text vectors: what JavaScript makes of numbers and strings the runtime shows.

import {writeFileSync} from "node:fs";
import {gzipSync} from "node:zlib";
import {
    attack,
    die,
    fell,
    newSim,
    resume,
    setBlocked,
    setOutOfStock,
    shutDoors,
    stepScript,
    teleport,
    view,
    type Script,
    type Sim,
    type Slot,
} from "../../web/frontend/src/lab/bots/sim.ts";
import {compile} from "../../web/frontend/src/lab/bots/lang/compiler.ts";
import {irJson} from "../../web/frontend/src/lab/bots/lang/export.ts";
import {hostOf} from "../../web/frontend/src/lab/bots/lang/host.ts";
import type {Compiled} from "../../web/frontend/src/lab/bots/lang/ir.ts";
import {words} from "../../web/frontend/src/lab/bots/lang/view.ts";
import {
    isCmd,
    start,
    tick,
    type Host,
    type Mark,
    type State,
    type TickResult,
    type Value,
} from "../../web/frontend/src/lab/bots/lang/run.ts";
import {CLICKER, edgeScripts, LANG, source} from "./sources.ts";

function compiled(src: string, lib: Compiled | null, name: string): Compiled {
    const r = compile(src, lib);
    if (!r.ok) throw new Error(`${name}: ${r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n")}`);
    return r.program;
}

const LIB = compiled(source("library.ts"), null, "library.ts");

/** A value as the corpus writes it: what JSON lacks (undefined, NaN, ±Infinity, -0, handles, commands) as objects. */
function enc(v: Value): unknown {
    if (v === undefined) return {u: 1};
    if (typeof v === "number")
        return Number.isFinite(v) && !Object.is(v, -0) ? v : {n: Object.is(v, -0) ? "-0" : String(v)};
    if (v === null || typeof v === "boolean" || typeof v === "string") return v;
    if (Array.isArray(v)) return v.map(enc);
    if (isCmd(v)) return {c: v.fn, p: v.cmd};
    return {h: v.handle, of: v.of};
}

const encArgs = (a: Value[] | null) => (a == null ? null : a.map(enc));

/** The host, each call noted with its answer, in order. */
function recorder(h: Host, calls: unknown[]): Host {
    return {
        bot: (name, args) => {
            const r = h.bot(name, args);
            calls.push(["bot", name, encArgs(args), enc(r)]);
            return r;
        },
        member: (on, name, args) => {
            const r = h.member(on, name, args);
            calls.push(["member", enc(on), name, encArgs(args), enc(r)]);
            return r;
        },
        command: (fn, args) => {
            const r = h.command(fn, args);
            calls.push(["command", fn, encArgs(args), "warn" in r ? {warn: r.warn} : {p: r.packet, why: r.why}]);
            return r;
        },
        compare: (on, name, args, op, rhs) => {
            const r = h.compare(on, name, args, op, rhs);
            calls.push(["compare", on == null ? null : enc(on), name, encArgs(args), op, enc(rhs), r]);
            return r;
        },
    };
}

function encMark(m: Mark): unknown[] {
    const at = [m.k, m.at, m.end, m.lib];
    switch (m.k) {
        case "if":
            return [...at, m.holds, m.parts];
        case "test":
            return [...at, m.holds];
        case "loop":
            return [...at, m.n];
        case "case":
            return [...at, m.value];
        case "ran":
            return at;
        case "step":
            return [...at, m.fn, m.state, m.why, m.source];
    }
}

function encResult(r: TickResult): unknown {
    return {
        sent: r.sent.map((x) => [x.packet, x.fn, x.why, x.site.at, x.site.end, x.site.lib]),
        marks: r.marks.map(encMark),
        chain: r.chain.map((c) => [c.fn, c.imported, c.at, c.end, c.lib]),
        wrote: r.wrote,
        error: r.error && [r.error.message, r.error.at, r.error.end, r.error.lib],
        work: r.work,
    };
}

const encState = (s: State) => Object.fromEntries(Object.entries(s).map(([k, v]) => [k, enc(v)]));

interface Recording {
    name: string;
    program: string;
    start: {calls: unknown[]; state: unknown; consts: unknown};
    ticks: {calls: unknown[]; result: unknown; state?: unknown}[];
    /** The sim's ticks that ran nothing and sent the last run's commands again. */
    skipped?: number;
}

const programs: Record<string, string> = {library: irJson(LIB)};

/** A scenario's script, started over `s`, and its recording. */
class Rec {
    readonly b: Script;
    readonly out: Recording;

    constructor(name: string, programName: string, src: string, s: Sim) {
        const program = compiled(src, LIB, name);
        programs[programName] ??= irJson(program);
        if (programs[programName] !== irJson(program)) throw new Error(`${programName} compiled two ways`);
        const calls: unknown[] = [];
        const st = start(program, LIB, recorder(hostOf(view(s)), calls));
        this.b = {program, library: LIB, ...st};
        this.out = {
            name,
            program: programName,
            start: {calls, state: encState(st.state), consts: encState(st.consts)},
            ticks: [],
        };
    }

    private note(calls: unknown[], r: TickResult) {
        this.out.ticks.push({calls, result: encResult(r), ...(r.wrote ? {state: encState(this.b.state)} : {})});
    }

    /** One tick of the script, the world not moving. */
    once(s: Sim): TickResult {
        const calls: unknown[] = [];
        const r = tick(this.b.program, LIB, this.b.state, this.b.consts, recorder(hostOf(view(s)), calls));
        this.note(calls, r);
        return r;
    }

    /** One game tick of the sim: the script runs when something it read or a variable changed. */
    step(s: Sim) {
        const calls: unknown[] = [];
        const before = s.run;
        stepScript(s, this.b, (h) => recorder(h, calls));
        if (s.run !== before && s.run) this.note(calls, s.run);
        else this.out.skipped = (this.out.skipped ?? 0) + 1;
    }
}

const recordings: Recording[] = [];

function mulberry(seed: number) {
    let a = seed >>> 0;
    return () => {
        a = (a + 0x6d2b79f5) >>> 0;
        let t = a;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

/** Disturbs the world now and then: what a long run of a real bot meets. */
function disturb(s: Sim, rnd: () => number) {
    if (rnd() > 1 / 90) return;
    const r = rnd();
    if (r < 0.15) die(s);
    else if (r < 0.3) attack(s);
    else if (r < 0.45) fell(s);
    else if (r < 0.55) teleport(s);
    else if (r < 0.65) setBlocked(s, !s.blocked);
    else if (r < 0.75) setOutOfStock(s, !s.outOfStock);
    else if (r < 0.82) s.me.hp = Math.max(1, Math.floor(s.me.maxHp * rnd() * 0.6));
    else if (r < 0.88) s.me.inv = s.me.inv.filter(() => rnd() < 0.5);
    else if (r < 0.91) s.bank = {};
    else if (r < 0.94) shutDoors(s);
    else s.me.inv.push({item: "Coins", amount: 1 + Math.floor(rnd() * 60), worn: false});
}

/** A script over `ticks` game ticks of a disturbed world; a stopped bot goes on. */
function long(name: string, programName: string, src: string, seed: number, ticks: number, always = false) {
    const s = newSim(seed);
    s.always = always;
    const rec = new Rec(name, programName, src, s);
    const rnd = mulberry(seed * 7919 + ticks);
    for (let i = 0; i < ticks; i++) {
        disturb(s, rnd);
        rec.step(s);
        if (s.stopped) resume(s);
    }
    recordings.push(rec.out);
}

// The templates, long and disturbed, change-driven as the lab runs them and every tick.
for (const seed of [1, 7, 31, 1234]) {
    long(`woodcutter seed ${seed}`, "woodcutter", source("woodcutter.ts"), seed, 4000);
    long(`miner seed ${seed}`, "miner", source("miner.ts"), seed, 4000);
}
long("woodcutter every tick", "woodcutter", source("woodcutter.ts"), 99, 3000, true);
// A woodcutter that clicks its tree every tick, batching or not: the most a script asks of the runtime.
long("clicker every tick", "clicker", CLICKER, 97, 3000, true);
long("clicker seed 5", "clicker", CLICKER, 5, 4000);
long("miner every tick", "miner", source("miner.ts"), 98, 3000, true);

// The lab's other scripts, the ports, long and disturbed: each reaches facts and commands the templates do not.
const PORTS = ["fighter", "oreminer", "powerchopper", "shopper", "lootrun", "fisher", "fishcook", "stallthief"];
for (const name of [...PORTS, "harvest", "processor"]) long(`${name} seed 3`, name, source(`${name}.ts`), 3, 2500);
long("stallthief every tick", "stallthief", source("stallthief.ts"), 8, 1500, true);
long("shearer seed 4", "shearer", source("harvest.ts").replace("const shear = false;", "const shear = true;"), 4, 2500);
{
    const s = newSim(3);
    s.bank["uncut sapphire"] = 40;
    s.bankSeen = {...s.bank};
    const rec = new Rec("processor with sapphires", "processor", source("processor.ts"), s);
    for (let i = 0; i < 600 && !s.stopped; i++) rec.step(s);
    recordings.push(rec.out);
}

// sim.test.ts, as it runs.
{
    const s = newSim(17);
    const rec = new Rec("sim: recovers after deaths", "woodcutter", source("woodcutter.ts"), s);
    const run = (n: number) => {
        for (let i = 0; i < n && !s.stopped; i++) rec.step(s);
    };
    run(40);
    die(s);
    run(300);
    die(s);
    run(1500);
    recordings.push(rec.out);
}
{
    const s = newSim(4);
    const rec = new Rec("sim: out of stock", "woodcutter", source("woodcutter.ts"), s);
    s.bank = {};
    die(s);
    s.me.inv = [{item: "Coins", amount: 30, worn: false}];
    setOutOfStock(s, true);
    for (let i = 0; i < 400 && !s.stopped; i++) rec.step(s);
    setOutOfStock(s, false);
    for (let i = 0; i < 400 && !s.stopped; i++) rec.step(s);
    recordings.push(rec.out);
}
{
    const s = newSim(31);
    const rec = new Rec("sim: change-driven", "woodcutter", source("woodcutter.ts"), s);
    for (let i = 0; i < 2500; i++) {
        if (i === 400) die(s);
        if (i === 900) attack(s);
        if (i === 1200) setOutOfStock(s, true);
        if (i === 1250) die(s);
        if (i === 1700) setOutOfStock(s, false);
        rec.step(s);
    }
    recordings.push(rec.out);
}
{
    const s = newSim(1);
    const rec = new Rec("sim: a warning logged once", "woodcutter", source("woodcutter.ts"), s);
    s.bank = {};
    s.bankSeen = {};
    s.me.inv = [{item: "bronze Axe", amount: 1, worn: true}];
    s.me.hp = 10;
    for (let i = 0; i < 20; i++) {
        rec.step(s);
        s.me.x = 3;
        s.me.y = 9;
    }
    recordings.push(rec.out);
}

// lang.test.ts, as it runs: the world set for each tick.
const WILLOWS = {x: 19, y: 7};
const BANK = {x: 3, y: 9};
const slot = (item: string, worn = false): Slot => ({item, amount: 1, worn});
function ready(at: {x: number; y: number}, logs = 0, seed = 1): Sim {
    const s = newSim(seed);
    s.me.inv = [slot("bronze Axe", true), slot("Bronze Pickaxe"), slot("Trout"), slot("Trout"), slot("Trout")];
    for (let i = 0; i < logs; i++) s.me.inv.push(slot("Willow Logs"));
    s.me.x = at.x;
    s.me.y = at.y;
    return s;
}
{
    const s = ready(WILLOWS);
    const rec = new Rec("lang: rungs", "lang rungs", LANG.rungs, s);
    rec.once(s);
    s.me.x = 101;
    rec.once(s);
    recordings.push(rec.out);
}
for (const name of ["lists", "five", "forever", "hints", "chop"]) {
    const s = ready(WILLOWS);
    const rec = new Rec(`lang: ${name}`, `lang ${name}`, LANG[name], s);
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(WILLOWS);
    const rec = new Rec("lang: grid", "lang grid", LANG.grid, s);
    for (let i = 0; i < 6; i++) rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(WILLOWS);
    const rec = new Rec("lang: shadow", "lang shadow", LANG.shadow, s);
    rec.once(s);
    s.me.x -= 1;
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(WILLOWS);
    s.me.inv = [];
    s.bankSeen = {};
    const rec = new Rec("lang: explain", "lang explain", LANG.explain, s);
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = newSim(1);
    const rec = new Rec("lang: equip", "woodcutter", source("woodcutter.ts"), s);
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(WILLOWS, 24);
    s.me.inv.push(slot("Oak Logs"));
    const rec = new Rec("lang: banking", "woodcutter", source("woodcutter.ts"), s);
    rec.once(s);
    rec.once(s);
    s.me.x = BANK.x;
    s.me.y = BANK.y;
    s.me.inv = s.me.inv.slice(0, 20);
    s.me.inv.push(slot("Oak Logs"));
    rec.once(s);
    s.menu = {npc: 0, options: ["I'd like to access my bank account please", "What is this place?"]};
    rec.once(s);
    s.menu = null;
    s.window = {k: "bank", npc: 0, at: s.tick};
    rec.once(s);
    s.me.inv = s.me.inv.filter((i) => !i.item.endsWith("Logs"));
    rec.once(s);
    while (s.me.inv.length < 30) s.me.inv.push(slot("Willow Logs"));
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(BANK);
    s.me.inv = [slot("bronze Axe", true)];
    s.me.hp = 10;
    s.bank = {};
    s.bankSeen = {};
    const rec = new Rec("lang: a warning noted", "woodcutter", source("woodcutter.ts"), s);
    rec.once(s);
    recordings.push(rec.out);
}
{
    const s = ready(BANK);
    setBlocked(s, true);
    const rec = new Rec("lang: blocked", "woodcutter", source("woodcutter.ts"), s);
    rec.once(s);
    while (!s.stopped && s.tick < 1000) rec.step(s);
    recordings.push(rec.out);
}
// The same scripts, long and disturbed, every tick.
for (const name of ["rungs", "lists", "hints", "chop", "shadow", "explain"]) {
    long(`lang ${name} long`, `lang ${name}`, LANG[name], 5, 1500, true);
}
long("lang grid long", "lang grid", LANG.grid, 5, 40, true);

// The edge scripts: every value, fault and mark.
for (const [name, src] of edgeScripts()) {
    for (const seed of [2, 3]) long(`edge ${name} seed ${seed}`, `edge ${name}`, src, seed, 700, true);
}

// Text as JavaScript makes it, beyond what the scripts reach: numbers as String() writes them (by their bits), names
// in words, strings quoted, a "$" replaced, strings compared and searched, a first letter capitalised.
const vrnd = mulberry(42);
const pick = (chars: string[], max: number) =>
    Array.from({length: Math.floor(vrnd() * max)}, () => chars[Math.floor(vrnd() * chars.length)]).join("");
const bits = new DataView(new ArrayBuffer(8));
const numbers: [string, string][] = [];
for (let i = 0; i < 5000; i++) {
    const r = vrnd();
    let x: number;
    if (r < 0.4) {
        bits.setUint32(0, Math.floor(vrnd() * 2 ** 32));
        bits.setUint32(4, Math.floor(vrnd() * 2 ** 32));
        x = bits.getFloat64(0);
    } else if (r < 0.7) x = Math.round(vrnd() * 1e6) / 10 ** Math.floor(vrnd() * 12);
    else if (r < 0.85) x = (vrnd() - 0.5) * 10 ** Math.floor(vrnd() * 60 - 30);
    else x = Math.floor(vrnd() * 2 ** 53) * (vrnd() < 0.5 ? 1 : -1) * 2 ** Math.floor(vrnd() * 30);
    bits.setFloat64(0, x);
    numbers.push([bits.getBigUint64(0).toString(16), String(x)]);
}
const idChars = [..."aAbBhHpPzZxXY09_$"];
const names = Array.from({length: 3000}, () => pick(idChars, 14)).filter((n) => n !== "");
const textChars = [..."ab Z$&'`1\"\\\n\t\u0001\u001fé日😀\u2028ßǆ𐐨\u00a0\ufeff"];
const texts = Array.from({length: 3000}, () => pick(textChars, 10));
const vectors = {
    numbers,
    words: names.map((n) => [n, words(n)]),
    quoted: texts.map((t) => [t, JSON.stringify(t)]),
    replaced: texts.map((t) => [t, "no $ carried".replace("$", t)]),
    compared: texts
        .slice(1)
        .map((t, i) => [texts[i], t, texts[i] < t, texts[i].indexOf(t.slice(0, 2)), texts[i].length]),
    capped: texts.map((t) => [t, t.charAt(0).toUpperCase() + t.slice(1), t.trim()]),
};

const out = process.argv[2] ?? new URL("../tests/corpus.json.gz", import.meta.url).pathname;
const json = JSON.stringify({programs, recordings, vectors});
writeFileSync(out, gzipSync(json, {level: 9}));
const ticks = recordings.reduce((n, r) => n + r.ticks.length, 0);
const calls = recordings.reduce((n, r) => n + r.ticks.reduce((m, t) => m + t.calls.length, 0), 0);
console.log(
    `${recordings.length} scenarios, ${ticks} ticks, ${calls} host calls; ${json.length} bytes, gzipped to ${out}`,
);
