import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {before, test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {itemId} from "../gamedata/index.ts";
import {clientView} from "../game/facts.ts";
import type {LabBot, Script, Setup} from "../game/lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "../game/nodeWorld.ts";
import {BANK, EAST, ready, WILLOWS} from "../game/ready.ts";
import {Stage} from "../game/stage.ts";
import {compile} from "./compiler.ts";
import {marksOn} from "./code.ts";
import {hostOf} from "./host.ts";
import type {Compiled} from "./ir.ts";
import {defValue, start, tick, type TickResult} from "./run.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return r.program;
}

const LIB = compiled(source("library.ts"), null);

// One world for the file, booted before its tests: each test stages its own bot in it.
let stage: Stage;
before(async () => {
    if (!NO_WORLD) stage = await Stage.of(await bootLabWorld());
});
let bots = 0;

/**
 * A bot set up as `setup` says, in the world and seen by its client: `body` runs as the world ticks, then the bot leaves;
 * what `body` gives.
 */
async function staged<T>(setup: Omit<Setup, "name">, body: (b: LabBot) => T | Promise<T>): Promise<T> {
    const out: T[] = [];
    await stage.act(async () => {
        bots++;
        const b = await stage.join({...setup, name: `Lang${String(bots)}`});
        try {
            out.push(await body(b));
        } finally {
            stage.leave(b);
        }
    });
    if (out.length === 0) throw new Error("the staged body gave nothing");
    return out[0];
}

/** The host of a script run on the bot's realm. */
const hostFor = (b: LabBot) => hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);

function script(name: string, b: LabBot): Script {
    return scriptOf(compiled(source(name), LIB), b);
}

function scriptOf(program: Compiled, b: LabBot): Script {
    return {program, library: LIB, ...start(program, LIB, hostFor(b))};
}

/** The errors a script gets, each as the code it points at and the message. */
function refused(src: string): string[] {
    const r = compile(src, LIB);
    return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
}

/** One tick of the script, the world not moving. */
const once = (s: Script, b: LabBot): TickResult => tick(s.program, s.library, s.state, s.consts, hostFor(b));

/** The script's part of a game tick, as the lab runs it, then the world's tick. */
async function step(s: Script, b: LabBot): Promise<void> {
    b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
    await stage.next();
}

/** Game ticks of the script until `until` holds, at most `max`; whether it came to hold. */
async function stepUntil(s: Script, b: LabBot, until: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) await step(s, b);
    return until();
}

/** World ticks, nothing sent, until `until` holds, at most `max`; whether it came to hold. */
async function waitUntil(until: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) await stage.next();
    return until();
}

const held = (b: LabBot, name: string) =>
    (b.client.view?.client.inventory ?? []).filter((i) => i.id === itemId(name)).reduce((n, i) => n + i.amount, 0);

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
    const templates = readdirSync(SCRIPTS).filter(
        (f) => f.endsWith(".ts") && !f.endsWith(".d.ts") && f !== "library.ts",
    );
    assert.equal(templates.length, 12);
    for (const name of templates) compiled(source(name), LIB);
});

void worldTest("a compiled script is plain data", async () => {
    const p = compiled(source("woodcutter.ts"), LIB);
    await staged(ready(WILLOWS), (bot) => {
        const a = scriptOf(p, bot);
        const b = scriptOf(JSON.parse(JSON.stringify(p)) as Compiled, bot);
        assert.deepEqual(once(b, bot), once(a, bot));
    });
});

void test("anything outside the subset is an error at its code", () => {
    const wrap = (body: string) => `export function onTick(): Action {\n${body}\n}`;
    assert.deepEqual(refused(wrap(`for (let i = 0; i < 3; i++) {}\nreturn done();`)), [
        "for (let i = 0; i < 3; i++) {}: Use for (const x of list) or while.",
    ]);
    assert.deepEqual(refused(wrap(`const r = Math.random();\nreturn done();`)), [
        "random: Math.random is not supported in a bot.",
    ]);
    assert.deepEqual(refused(`class A {}\n${wrap("return done();")}`), [
        "class A {}: The top level holds variables and functions only; code runs in onTick.",
    ]);
    assert.deepEqual(refused(`function onTick(): Action {\nreturn done();\n}`), ["onTick: onTick must be exported."]);
    assert.deepEqual(refused("export function onTick() {\n    return walk(1, 2);\n}"), [
        "walk: `walk` is bot's: bot.walk(…).",
    ]);
    assert.deepEqual(refused("export function onTick() {\n    return bot.fly(1, 2);\n}"), ["fly: bot has no fly."]);
    assert.deepEqual(refused("export function onTick() {\n    return idle() ?? bot.idle();\n}"), [
        "idle: bot has no idle.",
    ]);
    assert.deepEqual(refused(`import {bot, ItemId} from "@fastrsc/radium";\n${wrap("return done();")}`), [
        "bot: bot is built in: no import needed.",
    ]);
    assert.deepEqual(refused(`import {type Action} from "@fastrsc/library";\n${wrap("return done();")}`), [
        "type Action: Action is built in: no import needed.",
    ]);
    assert.deepEqual(refused(`import {walkTo} from "@fastrsc/kimchi";\n${wrap("return done();")}`), [
        '"@fastrsc/kimchi": A bot imports from "@fastrsc/library" only: the game\'s names are built in.',
    ]);
    assert.deepEqual(refused(`const list = 1;\n${wrap("return done();")}`), [
        "list: `list` is built in: name it otherwise.",
    ]);
    assert.deepEqual(refused(wrap("const ItemId = 1;\nreturn done();")), [
        "ItemId: `ItemId` is built in: name it otherwise.",
    ]);
    assert.deepEqual(refused(`const x = 1;\n${wrap("x = 2;\nreturn done();")}`), ["x: `x` is a const."]);
    assert.deepEqual(refused(wrap("return walkTo(1, 2);")), [
        'walkTo: `walkTo` is in @fastrsc/library: import {walkTo} from "@fastrsc/library".',
    ]);
    assert.deepEqual(refused(`import {fly} from "@fastrsc/library";\n${wrap("return done();")}`), [
        "fly: @fastrsc/library has no `fly`.",
    ]);
    assert.deepEqual(refused(`import {walkTo} from "./library";\n${wrap("return done();")}`), [
        '"./library": A bot imports from "@fastrsc/library" only: the game\'s names are built in.',
    ]);
});

void worldTest(
    "one def or many: a def is a list of one to every fact, and is gone through only as list(defs)",
    async () => {
        const r = ready(BANK);
        await staged({...r, inventory: [...(r.inventory ?? []), {id: itemId("Coins"), amount: 7}]}, (b) => {
            const v = hostFor(b);
            for (const [name, kind, id] of [
                ["count", "item", itemId("Coins")],
                ["item", "item", itemId("Trout")],
                ["wearing", "item", itemId("bronze Axe")],
                ["banked", "item", itemId("Lobster")],
                ["nearestNpc", "npc", 95],
                ["nearestScenery", "scenery", 307],
            ] as const) {
                const one = defValue(kind, id);
                assert.deepEqual(v.bot(name, [one]), v.bot(name, [[one]]), name);
            }
            assert.equal(v.bot("count", [defValue("item", itemId("Coins"))]), 7);
        });
        const wrap = (body: string) =>
            `const food: Items = ItemId.TROUT;\nexport function onTick(): Action {\n${body}\n}`;
        const use = "Use list(defs) to go through one def or many.";
        assert.deepEqual(refused(wrap("for (const f of food) {}\nreturn done();")), [`food: ${use}`]);
        assert.deepEqual(refused(wrap("return food.includes(ItemId.TROUT) ? done() : done();")), [`food: ${use}`]);
        assert.deepEqual(refused(wrap("return food.length > 0 ? done() : done();")), [`food: ${use}`]);
        assert.deepEqual(refused(wrap("return food[0] == ItemId.TROUT ? done() : done();")), [`food: ${use}`]);
        const p = compiled(
            wrap(
                "let n = 0;\nfor (const f of list(food)) n += bot.count(f);\nreturn n == bot.count(food) && list([ItemId.TROUT, ItemId.COINS]).length == 2 ? done() : bot.x == 3 ? done() : done();",
            ),
            LIB,
        );
        await staged(ready(BANK), (b) => {
            assert.equal(once(scriptOf(p, b), b).error, null);
        });
    },
);

void test("an action is returned: one made and not returned is an error, and so are null, async and await", () => {
    const wrap = (body: string, more = "") => `export function onTick(): Action {\n${body}\n}\n${more}`;
    assert.deepEqual(refused(wrap("bot.walk(1, 2);\nreturn done();")), [
        "bot.walk(1, 2): bot.walk(…) does nothing unless returned: return it.",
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
            `let n = 0;\nexport function onTick(): Action {\ncount();\nreturn done();\n}\nfunction count() {\nn += 1;\nreturn n;\n}`,
        ),
        [],
        "a function that does not act may be called for what it does",
    );
    assert.deepEqual(refused(wrap("return null;")), [
        "null: Write done() for no action, undefined for no value; not null.",
    ]);
    assert.deepEqual(refused(`export async function onTick(): Action {\nreturn done();\n}`), [
        "async: A bot's functions are not async: a function returns its action.",
    ]);
    assert.deepEqual(refused(wrap("await sleep(5);\nreturn done();")), [
        "await sleep(5): A bot does not await: a function returns its action.",
    ]);
});

void worldTest(
    "done() and done(WARNING) are nothing, so ?? goes on past them; idle() is an action, so ?? stops at it",
    async () => {
        const src = `export function onTick(): Action {
    return first() ?? second() ?? third() ?? bot.walk(1, 2);
}
function first(): Action {
    return done("Nothing first");
}
function second(): Action {
    if (bot.x > 10) return done(WARNING, "Too far east");
    return done();
}
function third(): Action {
    return bot.x > ${WILLOWS.x} ? idle() : done(WARNING);
}`;
        await staged(ready(WILLOWS), async (bot) => {
            const b = scriptOf(compiled(src, LIB), bot);
            let r = once(b, bot);
            const east = `X ≤ ${String(WILLOWS.x)}`;
            assert.deepEqual(sent(r), [{k: "walk", x: 1, y: 2}]);
            assert.deepEqual(warnings(r), ["second: Too far east (X > 10)", `third: ${east}`]);
            assert.deepEqual(notes(r), ["first: Nothing first"]);
            const steps = r.marks.flatMap((m) => (m.k === "step" && !m.source ? [`${m.fn}: ${m.state} ${m.why}`] : []));
            assert.deepEqual(steps, [
                "first: met Nothing first",
                "second: warn Too far east (X > 10)",
                `third: warn ${east}`,
            ]);
            const lines = marksOn(src, r, [], b.program).notes.map((n) => `${n.line} ${n.cls} ${n.text}`);
            assert.deepEqual(lines, [
                "4 info Nothing first",
                "1 info Nothing first",
                "7 warn Too far east (X > 10)",
                "1 warn Too far east (X > 10)",
                `11 warn ${east}`,
                `1 warn ${east}`,
                "1 run to (1, 2)",
            ]);
            assert.equal(chain(r), "walk");
            await stage.teleport(bot, EAST.x, EAST.y);
            r = once(b, bot);
            assert.deepEqual(sent(r), [{k: "idle"}]);
            assert.equal(chain(r), "third › idle");
        });
    },
);

void worldTest("WARNING is done's first argument and nothing else; a text there is a note", async () => {
    const wrap = (body: string) => `export function onTick(): Action {\n${body}\n}`;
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
    const typed = `export function onTick(): Action {
    return done((WARNING as DoneType), \`\${bot.x}\`);
}`;
    assert.deepEqual(refused(typed), []);
    const note = compiled(wrap('return done("warning");'), LIB);
    await staged(ready(WILLOWS), (b) => {
        const r = once(scriptOf(note, b), b);
        assert.deepEqual([warnings(r), notes(r)], [[], ["onTick: warning"]]);
    });
});

void worldTest(
    "several commands go in one tick, in order; nested lists and nothing in them are flattened; at most 4",
    async () => {
        await staged(ready(WILLOWS), (b) => {
            several(b);
        });
    },
);

function several(b: LabBot) {
    const run = (list: string) => {
        const src = `export function onTick(): Action {\n    return ${list};\n}`;
        return {src, r: tick(compiled(src, LIB), LIB, {}, {}, hostFor(b))};
    };
    const {r} = run("[bot.walk(1, 1), [done(), bot.walk(2, 2)], done(WARNING), bot.walk(3, 3)]");
    assert.deepEqual(sent(r), [
        {k: "walk", x: 1, y: 1},
        {k: "walk", x: 2, y: 2},
        {k: "walk", x: 3, y: 3},
    ]);
    const five = run("[bot.walk(1, 1), bot.walk(2, 2), bot.walk(3, 3), bot.walk(4, 4), bot.walk(5, 5)]");
    assert.equal(five.r.error?.message, "More than 4 commands in one tick.");
    assert.equal(
        five.src.slice(five.r.error.at, five.r.error.end).split("\n")[0],
        "return [bot.walk(1, 1), bot.walk(2, 2), bot.walk(3, 3), bot.walk(4, 4), bot.walk(5, 5)];",
    );
    assert.deepEqual(sent(five.r), []);
}

void worldTest(
    "a list the script keeps is its own: never flattened, and an error when returned as an action",
    async () => {
        const src = `let grid = [[1, 2], [3, 4]];
export function onTick(): Action {
    grid = [...grid, [5]];
    if (grid.length > 3) return grid;
    return grid[0][1] == 2 ? idle() : done();
}`;
        await staged(ready(WILLOWS), (bot) => {
            const b = scriptOf(compiled(src, LIB), bot);
            assert.deepEqual(sent(once(b, bot)), [{k: "idle"}]);
            assert.deepEqual(b.state.grid, [[1, 2], [3, 4], [5]]);
            const r = once(b, bot);
            assert.equal(r.error?.message, "Not an action: [[1, 2], [3, 4], [5], [5]].");
            assert.equal(src.slice(r.error.at, r.error.end), "return grid;");
        });
    },
);

void worldTest(
    "a script's own function of a library name is its own; the library's code still calls the library's",
    async () => {
        const src = `import {gather} from "@fastrsc/library";
export function onTick(): Action {
    return inventoryFull() ? gather([SceneryId.TREE_WILLOW]) : bot.stop("not full");
}
function inventoryFull() {
    return bot.x == ${WILLOWS.x};
}`;
        await staged(ready(WILLOWS), async (bot) => {
            const b = scriptOf(compiled(src, LIB), bot);
            assert.equal(
                chain(once(b, bot)),
                "gather › interact",
                "the library's inventoryFull: not full, so it gathers",
            );
            await stage.teleport(bot, WILLOWS.x - 1, WILLOWS.y);
            assert.equal(chain(once(b, bot)), "stop");
        });
    },
);

void worldTest("a command is a packet: what it targets, resolved", async () => {
    await staged({...ready(WILLOWS), inventory: [{id: itemId("Iron Axe"), amount: 1}]}, (b) => {
        const r = once(script("woodcutter.ts", b), b);
        assert.equal(chain(r), "have › equip", "no axe worn: it wields the one it holds");
        assert.deepEqual(sent(r), [{k: "equip", slot: 0}]);
    });
});

void worldTest("a full pack is counted once and banked through the banker, until it is empty", async () => {
    await staged(ready(WILLOWS, 24, true), async (bot) => {
        const b = script("woodcutter.ts", bot);
        let r = once(b, bot);
        assert.equal(b.state.trips, 1);
        assert.equal(b.state.banking, true);
        assert.equal(chain(r), "bank › bankDeposit › openBank › talkTo", "a banker in view: banking through it");
        once(b, bot);
        assert.equal(b.state.trips, 1, "not counted again while the pack stays full");
        // As the lab runs it: the banker's menu answered, the bank opened, every kind of log deposited in one tick.
        const runs: TickResult[] = [];
        const banked = await stepUntil(
            b,
            bot,
            () => {
                if (bot.run && runs.at(-1) !== bot.run) runs.push(bot.run);
                return held(bot, "Willow Logs") + held(bot, "Oak Logs") === 0;
            },
            200,
        );
        assert.ok(banked, `the logs banked: ${bot.log.map((l) => l.text).join(" | ")}`);
        assert.ok(runs.some((x) => chain(x) === "bank › bankDeposit › openBank › answer"));
        assert.ok(
            runs.some(
                (x) =>
                    JSON.stringify(sent(x)) ===
                    JSON.stringify([
                        {k: "deposit", item: itemId("Willow Logs"), amount: 24},
                        {k: "deposit", item: itemId("Oak Logs"), amount: 1},
                    ]),
            ),
            "every kind of log in one tick",
        );
        r = once(b, bot);
        assert.equal(b.state.banking, false);
        assert.equal(chain(r).split(" › ")[0], "gather", "back to the willows");
        await stage.staff(() => `::item ${String(itemId("Willow Logs"))} 25 ${bot.client.name}`);
        assert.equal(bot.client.view?.client.inventory.length, 30);
        once(b, bot);
        assert.equal(b.state.trips, 2, "counted again once the pack fills again");
    });
});

void worldTest("a fight interrupts banking, which resumes afterwards", async () => {
    // Strong enough to see the mugger off, and low enough a level for it to attack.
    const fighter = {0: 12, 1: 12, 2: 12, 3: 15};
    await staged({...ready(WILLOWS, 25), levels: {...ready(WILLOWS).levels, ...fighter}}, async (bot) => {
        const b = script("woodcutter.ts", bot);
        once(b, bot);
        assert.equal(b.state.trips, 1);
        await stage.attack(bot);
        const fighting = () => (bot.client.view?.self.sprite ?? 0) >= 8;
        assert.ok(await waitUntil(fighting, 20), "the mugger attacks");
        let r = once(b, bot);
        assert.equal(chain(r), "fight › idle");
        assert.ok(await waitUntil(() => !fighting(), 200), "the fight ends");
        r = once(b, bot);
        assert.equal(chain(r).split(" › ")[0], "bank");
        assert.equal(b.state.trips, 1);
    });
});

/** Inside the bank, a bronze axe wielded and nothing else, at 4 hits of 10. */
const hungry = (bank: Setup["bank"]): Omit<Setup, "name"> => ({
    ...ready(BANK),
    inventory: [{id: itemId("bronze Axe"), amount: 1, w: true}],
    ...(bank ? {bank} : {}),
});

void worldTest("out of food, staying fed fetches more from the bank before eating", async () => {
    await staged(hungry(undefined), async (bot) => {
        await stage.damage(bot, 6);
        const b = script("woodcutter.ts", bot);
        let r = once(b, bot);
        assert.equal(chain(r), "heal › have › bankWithdraw › openBank › talkTo");
        assert.ok(await stepUntil(b, bot, () => bot.client.view?.client.bank.open === true, 30), "the bank opens");
        r = once(b, bot);
        assert.equal(chain(r), "heal › have › bankWithdraw › withdraw");
        assert.deepEqual(sent(r), [{k: "withdraw", item: itemId("Lobster"), amount: 4}]);
        assert.ok(await stepUntil(b, bot, () => held(bot, "Lobster") > 0, 10), "lobsters withdrawn");
        r = once(b, bot);
        assert.equal(chain(r), "heal › eat › itemCommand");
        assert.deepEqual(sent(r), [{k: "itemCommand", slot: 1, command: 0}]);
    });
});

void worldTest("a warning is noted where it is, and the script goes on to the next rung", async () => {
    await staged(hungry([]), async (bot) => {
        await stage.damage(bot, 6);
        const b = script("woodcutter.ts", bot);
        // The bank is seen empty once open.
        assert.ok(await stepUntil(b, bot, () => bot.client.view?.client.bank.open === true, 30), "the bank opens");
        const r = once(b, bot);
        assert.deepEqual(warnings(r), ["bankWithdraw: No Shark, Lobster or Trout in the bank"]);
        assert.equal(chain(r).split(" › ")[0], "gather");
        const noted = bot.log.filter((l) => l.text.includes("No Shark, Lobster or Trout in the bank"));
        await stepUntil(b, bot, () => false, 10);
        assert.equal(
            bot.log.filter((l) => l.text.includes("No Shark, Lobster or Trout in the bank")).length,
            Math.max(1, noted.length),
            "noted once while it holds",
        );
    });
});

void worldTest(
    "with no way to the willows, each way is noted with its reason, and the bot stops after 5 minutes",
    async () => {
        // Lumbridge, where a death leaves it: no willow in view, and the willows not within the client's region.
        await staged(ready({x: 120, y: 648}), async (bot) => {
            const b = script("woodcutter.ts", bot);
            const r = once(b, bot);
            assert.deepEqual(warnings(r), ["gather: No target", "walkTo: Not reachable 506, 440"]);
            await stepUntil(b, bot, () => bot.stopped !== null, 1000);
            assert.equal(bot.stopped, "No logs for 5 minutes");
            const ran = bot.evals.filter((e) => e.why != null).length;
            assert.ok(ran < 10, `ran on ${ran} of the last ${bot.evals.length} ticks`);
        });
    },
);

void worldTest("a done(WARNING) says the condition that led to it, with the values", async () => {
    const src = `import {have} from "@fastrsc/library";
export function onTick(): Action {
    return bot.wearing([ItemId.RUNE_AXE]) ? done() : have(1, [ItemId.RUNE_AXE], true);
}`;
    await staged({...ready(WILLOWS), inventory: []}, async (bot) => {
        const b = scriptOf(compiled(src, LIB), bot);
        // It opens the bank to look, and finds none there.
        const seen = await stepUntil(b, bot, () => bot.client.bankSeen !== null, 40);
        assert.ok(
            seen,
            `the bank seen: ${bot.run ? chain(bot.run) : ""} ${JSON.stringify(bot.run?.marks.filter((m) => m.k === "step"))} ${bot.log.map((l) => l.text).join(" | ")}`,
        );
        const r = once(b, bot);
        assert.deepEqual(warnings(r), ["bankWithdraw: No rune Axe in the bank"]);
    });
});

void worldTest("a done(WARNING) explained by calls without arguments reads without stray spaces", async () => {
    const src = `import {inventoryFull, lowHP} from "@fastrsc/library";
export function onTick(): Action {
    if (inventoryFull()) return done(WARNING);
    return done();
}
function both(): Action {
    if (lowHP() || inventoryFull()) return done(WARNING);
    return done();
}`;
    const either = src.replace("if (inventoryFull()) return done(WARNING);", "return both();");
    await staged(ready(WILLOWS, 25), (b) => {
        assert.deepEqual(warnings(once(scriptOf(compiled(src, LIB), b), b)), ["onTick: Inventory full"]);
        assert.deepEqual(warnings(once(scriptOf(compiled(either, LIB), b), b)), ["both: Low hp || inventory full"]);
    });
});

void worldTest(
    "an onTick that falls off its end is an error at its closing brace, after a library function returned",
    async () => {
        const src = `import {lowHP} from "@fastrsc/library";
export function onTick(): Action {
    if (lowHP()) return idle();
}`;
        await staged(ready(WILLOWS), (b) => {
            const r = tick(compiled(src, LIB), LIB, {}, {}, hostFor(b));
            assert.equal(r.error?.message, "onTick returned no action.");
            assert.deepEqual([r.error.at, r.error.end, r.error.lib], [src.length - 1, src.length, false]);
        });
    },
);

void worldTest("every name is a variable of its own, __proto__ and Object's names too", async () => {
    const src = `let early = valueOf;
let __proto__ = 1;
let constructor = 2;
const valueOf = 3;
export function onTick(): Action {
    __proto__ += 1;
    constructor += valueOf;
    return early == 3 ? done() : idle();
}`;
    await staged(ready(WILLOWS), (bot) => {
        const b = scriptOf(compiled(src, LIB), bot);
        const r = once(b, bot);
        assert.equal(r.error, null);
        assert.deepEqual(sent(r), [{k: "idle"}], "a variable read before its value is set is undefined");
        assert.deepEqual(Object.entries(b.state), [
            ["early", undefined],
            ["__proto__", 2],
            ["constructor", 5],
        ]);
    });
});

void worldTest("a function of any name is the script's own, __proto__ too", async () => {
    const src = `function __proto__(): Action {
    return idle();
}
export function onTick(): Action {
    return __proto__();
}`;
    const p = compiled(src, LIB);
    assert.deepEqual(Object.keys(p.fns), ["__proto__", "onTick"]);
    await staged(ready(WILLOWS), (b) => {
        assert.deepEqual(sent(once(scriptOf(p, b), b)), [{k: "idle"}]);
    });
});

void worldTest("a tick that never ends is stopped with an error at the loop", async () => {
    const src = `export function onTick(): Action {\n    while (true) {}\n}`;
    const p = compiled(src, LIB);
    await staged(ready(WILLOWS), (b) => {
        const r = tick(p, LIB, {}, {}, hostFor(b));
        assert.equal(src.slice(r.error?.at, r.error?.end), "while (true) {}");
    });
});

void worldTest("the script runs again only when something it read or a variable changed", async () => {
    await staged(ready(WILLOWS), async (bot) => {
        const b = script("woodcutter.ts", bot);
        await stepUntil(b, bot, () => held(bot, "Willow Logs") > 0, 200);
        assert.ok(held(bot, "Willow Logs") > 0, "it chopped willows");
        const ran = bot.evals.filter((e) => e.why != null).length;
        assert.ok(ran < bot.evals.length / 2, `ran on ${ran} of the last ${bot.evals.length} ticks`);
    });
});

void worldTest(
    "what did not run is faded; each condition, loop and switch is hinted with what it came to",
    async () => {
        const src = `export function onTick(): Action {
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
        const r = await staged(ready(WILLOWS), (b) => tick(program, LIB, {}, {}, hostFor(b)));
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
    },
);

void worldTest("the library's code is marked as the script's is, each in its own text", async () => {
    const src = `import {gather} from "@fastrsc/library";
export function onTick(): Action {
    return gather(SceneryId.TREE_WILLOW);
}`;
    const program = compiled(src, LIB);
    const r = await staged(ready(WILLOWS), (b) => tick(program, LIB, {}, {}, hostFor(b)));
    const libSrc = source("library.ts");
    const m = marksOn(libSrc, r, [], LIB, true);
    const text = (cls: string) => m.tints.filter((t) => t.cls === cls).map((t) => libSrc.slice(t.at, t.end));
    assert.ok(text("acting").includes("bot.interact(target)"), text("acting").join(" | "));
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

void worldTest("a declaration not reached is faded whole, from its keyword to its semicolon", async () => {
    const src = `export function onTick(): Action {
    if (bot.x >= 0) return idle();
    const tree = bot.nearestScenery(SceneryId.TREE_WILLOW);
    let a = 1, b = 2;
    return tree ? done() : idle();
}`;
    const program = compiled(src, LIB);
    const r = await staged(ready(WILLOWS), (b) => tick(program, LIB, {}, {}, hostFor(b)));
    const faded = marksOn(src, r, [], program)
        .tints.filter((t) => t.cls === "faded")
        .map((t) => src.slice(t.at, t.end));
    assert.deepEqual(faded.slice(0, 3), [
        "const tree = bot.nearestScenery(SceneryId.TREE_WILLOW);",
        "let a = 1",
        "b = 2;",
    ]);
});

void test("a def is named by its constant or looked up; what is known as it compiles is checked then", () => {
    const wrap = (body: string) => `export function onTick(): Action {\n${body}\n}`;
    assert.deepEqual(refused(wrap('return NpcDef.byName("Goblin") ? done() : idle();')), [
        'NpcDef.byName("Goblin"): 5 npcs are named "Goblin": name one, NpcId.GOBLIN_LVL13, NpcId.GOBLIN_LVL7, NpcId.GOBLIN_RED_ARMOUR_LVL13, NpcId.GOBLIN_GREEN_ARMOUR_LVL13, NpcId.GOBLIN_OBSERVATORY.',
    ]);
    assert.deepEqual(refused(wrap('return ItemDef.byName("Coinz") ? done() : idle();')), [
        'ItemDef.byName("Coinz"): No item is named "Coinz".',
    ]);
    assert.deepEqual(
        refused(wrap("return ItemId.BONECRUSHER ? done() : idle();")),
        [],
        "Kimchi's, named on either realm",
    );
    assert.deepEqual(refused(wrap('return bot.interact(bot.nearestNpc(NpcId.BANKER), "Talk");')), [
        '"Talk": NpcId.BANKER has no command "Talk": its commands are "Bank", "Collect".',
    ]);
    assert.deepEqual(refused(wrap('return ItemDef.byName("Coins") == ItemId.COINS ? done() : idle();')), []);
});

void test("a lookup's options are an object written in place, its command checked against the defs", () => {
    const wrap = (body: string) => `export function onTick(): Action {\nreturn ${body} ? done() : idle();\n}`;
    assert.deepEqual(refused(wrap('bot.nearestNpc(NpcId.BANKER, {command: "Talk"})')), [
        '"Talk": NpcId.BANKER has no command "Talk": its commands are "Bank", "Collect".',
    ]);
    assert.deepEqual(refused(wrap("bot.nearestNpc(NpcId.BANKER, {inCombat: false, command: 'Bank'})")), []);
    assert.deepEqual(refused(wrap("bot.nearestNpc(NpcId.BANKER, {inCombat: bot.inCombat})")), []);
    assert.deepEqual(refused(wrap("bot.nearestScenery(SceneryId.TREE_WILLOW, {})")), []);
    assert.deepEqual(refused(wrap('bot.nearestScenery(SceneryId.TREE_WILLOW, "Chop")')), [
        '"Chop": bot.nearestScenery\'s options are written in place: {command: …}.',
    ]);
    assert.deepEqual(refused(wrap("bot.nearestScenery(SceneryId.TREE_WILLOW, {inCombat: true})")), [
        "inCombat: bot.nearestScenery has no option inCombat: its options are {command: …}.",
    ]);
    assert.deepEqual(refused(wrap("bot.nearestNpc(NpcId.BANKER, {command: 'Bank', command: 'Bank'})")), [
        "command: command is given twice.",
    ]);
});

void worldTest("a lookup's options reach the host in order: the command, then inCombat", async () => {
    const src = `export function onTick(): Action {
    return bot.nearestNpc(NpcId.BANKER, {inCombat: false}) && bot.nearestScenery(SceneryId.TREE_WILLOW, {command: "Chop"}) && bot.nearestNpc(NpcId.BANKER) ? done() : idle();
}`;
    await staged(ready(BANK), (b) => {
        const calls: unknown[][] = [];
        const host = hostFor(b);
        const s = scriptOf(compiled(src, LIB), b);
        tick(s.program, s.library, s.state, s.consts, {
            ...host,
            bot: (name, args) => {
                if (name.startsWith("nearest")) calls.push([name, ...(args ?? []).slice(1)]);
                return host.bot(name, args);
            },
        });
        assert.deepEqual(calls, [["nearestNpc", undefined, false], ["nearestScenery", "Chop"], ["nearestNpc"]]);
    });
});

void worldTest("a lookup the script makes as it runs finds undefined for a name or an id no def has", async () => {
    const src = `export function onTick(): Action {
    const named = ItemDef.byName(\`\${bot.x}\`);
    return named === undefined && ItemDef.byId(-1) === undefined ? done(WARNING, "none") : idle();
}`;
    await staged(ready(WILLOWS), (b) => {
        const r = once(scriptOf(compiled(src, LIB), b), b);
        assert.equal(r.error, null);
        assert.ok(r.marks.some((m) => m.k === "step" && m.state === "warn" && m.why.startsWith("none")));
    });
});
