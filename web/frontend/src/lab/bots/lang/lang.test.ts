import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {attack, newSim, setBlocked, stepScript, view, type Script, type Sim, type Slot} from "../sim.ts";
import {compile} from "./compiler.ts";
import {marksOn} from "./code.ts";
import {hostOf} from "./host.ts";
import type {Compiled} from "./ir.ts";
import {start, tick, type TickResult} from "./run.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return r.program;
}

const LIB = compiled(source("library.ts"), null);

function script(name: string, s: Sim): Script {
    return scriptOf(compiled(source(name), LIB), s);
}

function scriptOf(program: Compiled, s: Sim): Script {
    return {program, library: LIB, ...start(program, LIB, hostOf(view(s)))};
}

/** The errors a script gets, each as the code it points at and the message. */
function refused(src: string): string[] {
    const r = compile(src, LIB);
    return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
}

const WILLOWS = {x: 19, y: 7};
const BANK = {x: 3, y: 9};

const slot = (item: string, worn = false): Slot => ({item, amount: 1, worn});

/** The bot at a tile with its axe worn, a pickaxe and three trout, and `logs` willow logs. */
function ready(at: {x: number; y: number}, logs = 0, seed = 1): Sim {
    const s = newSim(seed);
    s.me.inv = [slot("bronze Axe", true), slot("Bronze Pickaxe"), slot("Trout"), slot("Trout"), slot("Trout")];
    for (let i = 0; i < logs; i++) s.me.inv.push(slot("Willow Logs"));
    s.me.x = at.x;
    s.me.y = at.y;
    return s;
}

/** The bank open, as the banker opens it. */
const openBank = (s: Sim) => (s.window = {k: "bank", npc: 0, at: s.tick});

/** One tick of the script, the world not moving. */
const once = (b: Script, s: Sim): TickResult => tick(b.program, b.library, b.state, b.consts, hostOf(view(s)));

/** Where the tick's first command was made: the functions running, outermost first, and the command. */
const chain = (r: TickResult) => r.chain.map((c) => c.fn).join(" › ");

/** The packets the tick sends. */
const sent = (r: TickResult) => r.sent.map((x) => x.packet);

/** Where nothing could be done, and why: each done(WARNING), and each command whose target is not there. */
const warnings = (r: TickResult) =>
    r.marks.flatMap((m) => (m.k === "step" && m.state === "warn" && m.source ? [`${m.fn}: ${m.why}`] : []));

/** Each done(note), with its note. */
const notes = (r: TickResult) =>
    r.marks.flatMap((m) => (m.k === "step" && m.state === "met" && m.source ? [`${m.fn}: ${m.why}`] : []));

/** A script of `body`, its `onTick` and functions, importing everything it uses from @fastrsc/bot. */
const BOT = 'import {bot, done, idle, walk, WARNING, type Action} from "@fastrsc/bot";\n';

void test("the scripts type-check against the bot API", () => {
    const dir = fileURLToPath(SCRIPTS);
    const cfg = ts.getParsedCommandLineOfConfigFile(
        `${dir}tsconfig.json`,
        {},
        {
            ...ts.sys,
            onUnRecoverableConfigFileDiagnostic: (d) =>
                assert.fail(ts.flattenDiagnosticMessageText(d.messageText, "\n")),
        },
    );
    assert.ok(cfg);
    const p = ts.createProgram(cfg.fileNames, cfg.options);
    const diags = ts.getPreEmitDiagnostics(p).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
    assert.deepEqual(diags, []);
});

void test("the library and the templates compile", () => {
    for (const name of ["woodcutter.ts", "miner.ts"]) compiled(source(name), LIB);
});

void test("a compiled script is plain data", () => {
    const p = compiled(source("woodcutter.ts"), LIB);
    const s = ready(WILLOWS);
    const a = {program: p, library: LIB, ...start(p, LIB, hostOf(view(s)))};
    const copy = JSON.parse(JSON.stringify(p)) as Compiled;
    const b = {program: copy, library: LIB, ...start(copy, LIB, hostOf(view(s)))};
    assert.deepEqual(once(b, s), once(a, s));
});

void test("anything outside the subset is an error at its code", () => {
    const wrap = (body: string) => `${BOT}export function onTick(): Action {\n${body}\n}`;
    assert.deepEqual(refused(wrap(`for (let i = 0; i < 3; i++) {}\nreturn done();`)), [
        "for (let i = 0; i < 3; i++) {}: Use for (const x of list) or while.",
    ]);
    assert.deepEqual(refused(wrap(`const r = Math.random();\nreturn done();`)), [
        "random: Math.random is not supported in a bot.",
    ]);
    assert.deepEqual(refused(`class A {}\n${wrap("return done();")}`), [
        "class A {}: The top level holds variables and functions only; code runs in onTick.",
    ]);
    assert.deepEqual(refused(`${BOT}function onTick(): Action {\nreturn done();\n}`), [
        "onTick: onTick must be exported.",
    ]);
    assert.deepEqual(refused("export function onTick() {\n    return walk(1, 2);\n}"), [
        'walk: `walk` is in @fastrsc/bot: import {walk} from "@fastrsc/bot".',
    ]);
    assert.deepEqual(refused(`import {fly} from "@fastrsc/bot";\n${wrap("return done();")}`), [
        "fly: @fastrsc/bot has no `fly`.",
    ]);
    assert.deepEqual(refused(`const x = 1;\n${wrap("x = 2;\nreturn done();")}`), ["x: `x` is a const."]);
    assert.deepEqual(refused(wrap("return walkTo(1, 2);")), [
        'walkTo: `walkTo` is in @fastrsc/library: import {walkTo} from "@fastrsc/library".',
    ]);
    assert.deepEqual(refused(`import {fly} from "@fastrsc/library";\n${wrap("return done();")}`), [
        "fly: @fastrsc/library has no `fly`.",
    ]);
    assert.deepEqual(refused(`import {walkTo} from "./library";\n${wrap("return done();")}`), [
        '"./library": A bot imports from "@fastrsc/bot" and "@fastrsc/library" only.',
    ]);
});

void test("one name or many: a name is a list of one to every fact, and is gone through only as list(names)", () => {
    const s = ready(BANK);
    s.me.inv.push({item: "Coins", amount: 7, worn: false});
    const v = hostOf(view(s));
    for (const [name, one] of [
        ["count", "Coins"],
        ["item", "Trout"],
        ["wearing", "bronze Axe"],
        ["banked", "Lobster"],
        ["nearestNpc", "Banker"],
        ["nearestScenery", "Willow Tree"],
    ]) {
        assert.deepEqual(v.bot(name, [one]), v.bot(name, [[one]]), name);
    }
    const wrap = (body: string) =>
        `import {bot, done, list, type Action, type Items} from "@fastrsc/bot";\nconst food: Items = "Trout";\nexport function onTick(): Action {\n${body}\n}`;
    const use = "Use list(names) to go through one name or many.";
    assert.deepEqual(refused(wrap("for (const f of food) {}\nreturn done();")), [`food: ${use}`]);
    assert.deepEqual(refused(wrap('return food.includes("Trout") ? done() : done();')), [`food: ${use}`]);
    assert.deepEqual(refused(wrap("return food.length > 0 ? done() : done();")), [`food: ${use}`]);
    assert.deepEqual(refused(wrap('return food[0] == "Trout" ? done() : done();')), [`food: ${use}`]);
    const p = compiled(
        wrap(
            'let n = 0;\nfor (const f of list(food)) n += bot.count(f);\nreturn n == bot.count(food) && list(["Trout", "Coins"]).length == 2 ? done() : bot.x == 3 ? done() : done();',
        ),
        LIB,
    );
    const r = once(scriptOf(p, s), s);
    assert.equal(r.error, null);
});

void test("an action is returned: one made and not returned is an error, and so are null, async and await", () => {
    const wrap = (body: string, more = "") => `${BOT}export function onTick(): Action {\n${body}\n}\n${more}`;
    assert.deepEqual(refused(wrap("walk(1, 2);\nreturn done();")), [
        "walk(1, 2): walk(…) does nothing unless returned: return it.",
    ]);
    assert.deepEqual(refused(wrap("step();\nreturn done();", "function step(): Action {\nreturn idle();\n}")), [
        "step(): step(…) does nothing unless returned: return it.",
    ]);
    assert.deepEqual(
        refused(
            wrap(
                "relay();\nreturn done();",
                "function relay(): Action {\nreturn step();\n}\nfunction step(): Action {\nreturn idle();\n}",
            ),
        ),
        ["relay(): relay(…) does nothing unless returned: return it."],
    );
    assert.deepEqual(
        refused(
            `${BOT}let n = 0;\nexport function onTick(): Action {\ncount();\nreturn done();\n}\nfunction count() {\nn += 1;\nreturn n;\n}`,
        ),
        [],
        "a function that does not act may be called for what it does",
    );
    assert.deepEqual(refused(wrap("return null;")), [
        "null: Write done() for no action, undefined for no value; not null.",
    ]);
    assert.deepEqual(refused(`${BOT}export async function onTick(): Action {\nreturn done();\n}`), [
        "async: A bot's functions are not async: a function returns its action.",
    ]);
    assert.deepEqual(refused(wrap("await sleep(5);\nreturn done();")), [
        "await sleep(5): A bot does not await: a function returns its action.",
    ]);
});

void test("done() and done(WARNING) are nothing, so ?? goes on past them; idle() is an action, so ?? stops at it", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}export function onTick(): Action {
    return first() ?? second() ?? third() ?? walk(1, 2);
}
function first(): Action {
    return done("Nothing first");
}
function second(): Action {
    if (bot.x > 10) return done(WARNING, "Too far east");
    return done();
}
function third(): Action {
    return bot.x > 100 ? idle() : done(WARNING);
}`;
    const b = scriptOf(compiled(src, LIB), s);
    let r = once(b, s);
    assert.deepEqual(sent(r), [{k: "walk", x: 1, y: 2}]);
    assert.deepEqual(warnings(r), ["second: Too far east (X > 10)", "third: X ≤ 100"]);
    assert.deepEqual(notes(r), ["first: Nothing first"]);
    const steps = r.marks.flatMap((m) => (m.k === "step" && !m.source ? [`${m.fn}: ${m.state} ${m.why}`] : []));
    assert.deepEqual(steps, ["first: met Nothing first", "second: warn Too far east (X > 10)", "third: warn X ≤ 100"]);
    const lines = marksOn(src, r, [], b.program).notes.map((n) => `${n.line} ${n.cls} ${n.text}`);
    assert.deepEqual(lines, [
        "5 info Nothing first",
        "2 info Nothing first",
        "8 warn Too far east (X > 10)",
        "2 warn Too far east (X > 10)",
        "12 warn X ≤ 100",
        "2 warn X ≤ 100",
        "2 run to (1, 2)",
    ]);
    assert.equal(chain(r), "walk");
    s.me.x = 101;
    r = once(b, s);
    assert.deepEqual(sent(r), [{k: "idle"}]);
    assert.equal(chain(r), "third › idle");
});

void test("WARNING is done's first argument and nothing else; a text there is a note", () => {
    const wrap = (body: string) => `${BOT}export function onTick(): Action {\n${body}\n}`;
    const use = "WARNING is done's first argument: done(WARNING) or done(WARNING, why).";
    assert.deepEqual(refused(wrap('return done("Too far", WARNING);')), [
        "WARNING: WARNING comes first: done(WARNING, why).",
    ]);
    assert.deepEqual(refused(wrap('return done("Too far", "east");')), [
        'done("Too far", "east"): done takes a note, or WARNING and a why: done(WARNING, why).',
    ]);
    assert.deepEqual(refused(wrap('return done(WARNING, "a", "b");')), [
        'done(WARNING, "a", "b"): done takes 0 to 2 arguments.',
    ]);
    assert.deepEqual(refused(wrap("const w = WARNING;\nreturn done();")), [`WARNING: ${use}`]);
    assert.deepEqual(refused(wrap("return bot.x > 1 ? done(WARNING) : [WARNING];")), [`WARNING: ${use}`]);
    assert.deepEqual(refused(wrap("return done(WARNING, WARNING);")), [`WARNING: ${use}`]);
    assert.deepEqual(refused(wrap("return WARNING();")), ["WARNING: `WARNING` is not a function."]);
    const typed = `import {bot, done, WARNING, type Action, type DoneType} from "@fastrsc/bot";
export function onTick(): Action {
    return done((WARNING as DoneType), \`\${bot.x}\`);
}`;
    assert.deepEqual(refused(typed), []);
    assert.deepEqual(
        refused(
            `import {done, type Action} from "@fastrsc/bot";\nexport function onTick(): Action {\n    return done(WARNING);\n}`,
        ),
        ['WARNING: `WARNING` is in @fastrsc/bot: import {WARNING} from "@fastrsc/bot".'],
    );
    const s = ready(WILLOWS);
    const note = compiled(wrap('return done("warning");'), LIB);
    const r = once(scriptOf(note, s), s);
    assert.deepEqual([warnings(r), notes(r)], [[], ["onTick: warning"]]);
});

void test("several commands go in one tick, in order; nested lists and nothing in them are flattened; at most 4", () => {
    const s = ready(WILLOWS);
    const run = (list: string) => {
        const src = `${BOT}export function onTick(): Action {\n    return ${list};\n}`;
        return {src, r: tick(compiled(src, LIB), LIB, {}, {}, hostOf(view(s)))};
    };
    const {r} = run("[walk(1, 1), [done(), walk(2, 2)], done(WARNING), walk(3, 3)]");
    assert.deepEqual(sent(r), [
        {k: "walk", x: 1, y: 1},
        {k: "walk", x: 2, y: 2},
        {k: "walk", x: 3, y: 3},
    ]);
    const five = run("[walk(1, 1), walk(2, 2), walk(3, 3), walk(4, 4), walk(5, 5)]");
    assert.equal(five.r.error?.message, "More than 4 commands in one tick.");
    assert.equal(
        five.src.slice(five.r.error.at, five.r.error.end).split("\n")[0],
        "return [walk(1, 1), walk(2, 2), walk(3, 3), walk(4, 4), walk(5, 5)];",
    );
    assert.deepEqual(sent(five.r), []);
});

void test("a list the script keeps is its own: never flattened, and an error when returned as an action", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}let grid = [[1, 2], [3, 4]];
export function onTick(): Action {
    grid = [...grid, [5]];
    if (grid.length > 3) return grid;
    return grid[0][1] == 2 ? idle() : done();
}`;
    const b = scriptOf(compiled(src, LIB), s);
    assert.deepEqual(sent(once(b, s)), [{k: "idle"}]);
    assert.deepEqual(b.state.grid, [[1, 2], [3, 4], [5]]);
    const r = once(b, s);
    assert.equal(r.error?.message, "Not an action: [[1, 2], [3, 4], [5], [5]].");
    assert.equal(src.slice(r.error.at, r.error.end), "return grid;");
});

void test("a script's own function of a library name is its own; the library's code still calls the library's", () => {
    const s = ready(WILLOWS);
    const src = `import {bot, stop, type Action} from "@fastrsc/bot";
import {gather} from "@fastrsc/library";
export function onTick(): Action {
    return inventoryFull() ? gather(["Willow Tree"]) : stop("not full");
}
function inventoryFull() {
    return bot.x == ${WILLOWS.x};
}`;
    const b = scriptOf(compiled(src, LIB), s);
    assert.equal(chain(once(b, s)), "gather › interact", "the library's inventoryFull: not full, so it gathers");
    s.me.x -= 1;
    assert.equal(chain(once(b, s)), "stop");
});

void test("a command is a packet: what it targets, resolved", () => {
    const s = newSim(1);
    const r = once(script("woodcutter.ts", s), s);
    assert.equal(chain(r), "have › equip", "no axe worn: it wields the one it holds");
    assert.deepEqual(sent(r), [{k: "equip", slot: 0}]);
});

void test("a full pack is counted once and banked through the banker, until it is empty", () => {
    const s = ready(WILLOWS, 24);
    s.me.inv.push(slot("Oak Logs"));
    const b = script("woodcutter.ts", s);
    let r = once(b, s);
    assert.equal(b.state.trips, 1);
    assert.equal(b.state.banking, true);
    assert.equal(chain(r), "bank › walkNear › walkTo › walk", "no banker in view: to the bank");
    assert.deepEqual(sent(r), [{k: "walk", x: BANK.x, y: BANK.y}]);
    once(b, s);
    assert.equal(b.state.trips, 1, "not counted again while the pack stays full");
    s.me.x = BANK.x;
    s.me.y = BANK.y;
    s.me.inv = s.me.inv.slice(0, 20);
    s.me.inv.push(slot("Oak Logs"));
    r = once(b, s);
    assert.equal(chain(r), "bank › bankDeposit › openBank › talkTo", "banking with the pack no longer full");
    s.menu = {npc: 0, options: ["I'd like to access my bank account please", "What is this place?"]};
    r = once(b, s);
    assert.equal(chain(r), "bank › bankDeposit › openBank › choose › answer");
    assert.deepEqual(sent(r), [{k: "answer", option: 0}]);
    s.menu = null;
    openBank(s);
    r = once(b, s);
    assert.deepEqual(
        sent(r),
        [
            {k: "deposit", item: "Willow Logs", amount: 15},
            {k: "deposit", item: "Oak Logs", amount: 1},
        ],
        "every kind of log in one tick",
    );
    s.me.inv = s.me.inv.filter((i) => !i.item.endsWith("Logs"));
    r = once(b, s);
    assert.equal(b.state.banking, false);
    assert.equal(chain(r), "gather › interact", "back to the willows");
    while (s.me.inv.length < 30) s.me.inv.push(slot("Willow Logs"));
    once(b, s);
    assert.equal(b.state.trips, 2, "counted again once the pack fills again");
});

void test("a fight interrupts banking, which resumes afterwards", () => {
    const s = ready(WILLOWS, 25, 5);
    const b = script("woodcutter.ts", s);
    once(b, s);
    attack(s);
    let r = once(b, s);
    assert.equal(chain(r), "fight › idle");
    s.combat = null;
    r = once(b, s);
    assert.equal(chain(r), "bank › walkNear › walkTo › walk");
    assert.equal(b.state.trips, 1);
});

void test("out of food, staying fed fetches more from the bank before eating", () => {
    const s = ready(BANK);
    s.me.inv = [slot("bronze Axe", true)];
    s.me.hp = 10;
    const b = script("woodcutter.ts", s);
    let r = once(b, s);
    assert.equal(chain(r), "heal › have › bankWithdraw › openBank › talkTo");
    openBank(s);
    s.bankSeen = {...s.bank};
    r = once(b, s);
    assert.equal(chain(r), "heal › have › bankWithdraw › withdraw");
    assert.deepEqual(sent(r), [{k: "withdraw", item: "Lobster", amount: 4}]);
    s.me.inv.push(slot("Lobster"));
    r = once(b, s);
    assert.equal(chain(r), "heal › eat › itemCommand");
    assert.deepEqual(sent(r), [{k: "itemCommand", slot: 1}]);
});

void test("a warning is noted where it is, and the script goes on to the next rung", () => {
    const s = ready(BANK);
    s.me.inv = [slot("bronze Axe", true)];
    s.me.hp = 10;
    s.bank = {};
    s.bankSeen = {};
    const r = once(script("woodcutter.ts", s), s);
    assert.deepEqual(warnings(r), ["bankWithdraw: No Shark, Lobster or Trout in the bank"]);
    assert.equal(chain(r), "gather › interact");
});

void test("a blocked path is noted with its reason, and the bot stops after 5 minutes without running every tick", () => {
    const s = ready(BANK);
    setBlocked(s, true);
    const b = script("woodcutter.ts", s);
    const r = once(b, s);
    assert.deepEqual(warnings(r), ["gather: Not reachable 16, 10", "walkTo: Not reachable 19, 7"]);
    while (!s.stopped && s.tick < 1000) stepScript(s, b);
    assert.equal(s.stopped, "No logs for 5 minutes");
    assert.equal(s.tick, 469);
    const ran = s.evals.filter((e) => e.why != null).length;
    assert.ok(ran < 10, `ran on ${ran} of the last ${s.evals.length} ticks`);
});

void test("a done(WARNING) says the condition that led to it, with the values", () => {
    const s = ready(WILLOWS);
    s.me.inv = [];
    s.bankSeen = {};
    const src = `${BOT}import {have} from "@fastrsc/library";
export function onTick(): Action {
    return bot.wearing(["rune Axe"]) ? done() : have(1, ["rune Axe"], true);
}`;
    const r = once(scriptOf(compiled(src, LIB), s), s);
    assert.deepEqual(warnings(r), ["bankWithdraw: No rune Axe in the bank"]);
});

void test("a done(WARNING) explained by calls without arguments reads without stray spaces", () => {
    const s = ready(WILLOWS, 25);
    const src = `${BOT}import {inventoryFull, lowHP} from "@fastrsc/library";
export function onTick(): Action {
    if (inventoryFull()) return done(WARNING);
    return done();
}
function both(): Action {
    if (lowHP() || inventoryFull()) return done(WARNING);
    return done();
}`;
    assert.deepEqual(warnings(once(scriptOf(compiled(src, LIB), s), s)), ["onTick: Inventory full"]);
    const either = src.replace("if (inventoryFull()) return done(WARNING);", "return both();");
    assert.deepEqual(warnings(once(scriptOf(compiled(either, LIB), s), s)), ["both: Low hp || inventory full"]);
});

void test("an onTick that falls off its end is an error at its closing brace, after a library function returned", () => {
    const src = `${BOT}import {lowHP} from "@fastrsc/library";
export function onTick(): Action {
    if (lowHP()) return idle();
}`;
    const s = ready(WILLOWS);
    const r = tick(compiled(src, LIB), LIB, {}, {}, hostOf(view(s)));
    assert.equal(r.error?.message, "onTick returned no action.");
    assert.deepEqual([r.error.at, r.error.end, r.error.lib], [src.length - 1, src.length, false]);
});

void test("every name is a variable of its own, __proto__ and Object's names too", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}let early = valueOf;
let __proto__ = 1;
let constructor = 2;
const valueOf = 3;
export function onTick(): Action {
    __proto__ += 1;
    constructor += valueOf;
    return early == 3 ? done() : idle();
}`;
    const b = scriptOf(compiled(src, LIB), s);
    const r = once(b, s);
    assert.equal(r.error, null);
    assert.deepEqual(sent(r), [{k: "idle"}], "a variable read before its value is set is undefined");
    assert.deepEqual(Object.entries(b.state), [
        ["early", undefined],
        ["__proto__", 2],
        ["constructor", 5],
    ]);
});

void test("a function of any name is the script's own, __proto__ too", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}function __proto__(): Action {
    return idle();
}
export function onTick(): Action {
    return __proto__();
}`;
    const p = compiled(src, LIB);
    assert.deepEqual(Object.keys(p.fns), ["__proto__", "onTick"]);
    assert.deepEqual(sent(once(scriptOf(p, s), s)), [{k: "idle"}]);
});

void test("a tick that never ends is stopped with an error at the loop", () => {
    const src = `${BOT}export function onTick(): Action {\n    while (true) {}\n}`;
    const p = compiled(src, LIB);
    const s = newSim(1);
    const r = tick(p, LIB, {}, {}, hostOf(view(s)));
    assert.equal(src.slice(r.error?.at, r.error?.end), "while (true) {}");
});

void test("the script runs again only when something it read or a variable changed", () => {
    const s = ready(WILLOWS);
    const b = script("woodcutter.ts", s);
    for (let i = 0; i < 60; i++) stepScript(s, b);
    const ran = s.evals.filter((e) => e.why != null).length;
    assert.ok(ran < 40, `ran on ${ran} of 60 ticks`);
    assert.ok(
        s.me.inv.some((i) => i.item === "Willow Logs"),
        "and it chopped willows",
    );
});

void test("what did not run is faded; each condition, loop and switch is hinted with what it came to", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}export function onTick(): Action {
    let n = 0;
    for (const x of [1, 2, 3]) n += x;
    switch (n) {
        case 6:
            break;
    }
    if (n > 5 && n < 3 && bot.x > 0) return idle();
    return n == 6 ? done() : idle();
}
function unused(): Action {
    return done();
}`;
    const program = compiled(src, LIB);
    const r = tick(program, LIB, {}, {}, hostOf(view(s)));
    const m = marksOn(src, r, [], program);
    const lines = src.split("\n");
    const counts = m.notes.filter((n) => n.cls === "info").map((n) => `${lines[n.line].trim()} ${n.text}`);
    assert.deepEqual(counts, ["for (const x of [1, 2, 3]) n += x; ×3", "switch (n) { → 6"]);
    const tinted = (cls: string) => m.tints.filter((t) => t.cls === cls).map((t) => src.slice(t.at, t.end));
    assert.deepEqual(tinted("held"), ["n > 5", "n == 6"]);
    assert.deepEqual(tinted("not"), ["n < 3"]);
    assert.deepEqual(tinted("met"), ["done"], "the done() returned is marked done");
    const faded = m.tints.filter((t) => t.cls === "faded").map((t) => src.slice(t.at, t.end).split("\n")[0]);
    assert.deepEqual(faded, ["bot.x > 0", "return idle();", "idle()", "function unused(): Action {"]);
});

void test("the library's code is marked as the script's is, each in its own text", () => {
    const s = ready(WILLOWS);
    const src = `import {gather} from "@fastrsc/library";
${BOT}export function onTick(): Action {
    return gather(["Willow Tree"]);
}`;
    const program = compiled(src, LIB);
    const r = tick(program, LIB, {}, {}, hostOf(view(s)));
    const libSrc = source("library.ts");
    const m = marksOn(libSrc, r, [], LIB, true);
    const text = (cls: string) => m.tints.filter((t) => t.cls === cls).map((t) => libSrc.slice(t.at, t.end));
    assert.ok(text("acting").includes("interact(target)"), text("acting").join(" | "));
    const faded = text("faded").map((t) => t.split("\n")[0]);
    assert.ok(
        faded.some((t) => t.startsWith("export function pickUp(")),
        "a function not called is faded",
    );
    assert.ok(!faded.some((t) => t.startsWith("export function gather(")), "gather ran");
    assert.ok(
        m.notes.some((n) => n.cls === "run"),
        "what it sends is noted where it is sent",
    );
    assert.ok(text("not").includes("bot.freeSlots == 0"), "inventoryFull() answered no");
    const script = marksOn(src, r, [], program);
    assert.ok(
        script.tints.every((t) => t.end <= src.length),
        "the script gets only its own marks",
    );
});

void test("a declaration not reached is faded whole, from its keyword to its semicolon", () => {
    const s = ready(WILLOWS);
    const src = `${BOT}export function onTick(): Action {
    if (bot.x >= 0) return idle();
    const tree = bot.nearestScenery(["Willow Tree"]);
    let a = 1, b = 2;
    return tree.exists ? done() : idle();
}`;
    const program = compiled(src, LIB);
    const r = tick(program, LIB, {}, {}, hostOf(view(s)));
    const faded = marksOn(src, r, [], program)
        .tints.filter((t) => t.cls === "faded")
        .map((t) => src.slice(t.at, t.end));
    assert.deepEqual(faded.slice(0, 3), ['const tree = bot.nearestScenery(["Willow Tree"]);', "let a = 1", "b = 2;"]);
});
