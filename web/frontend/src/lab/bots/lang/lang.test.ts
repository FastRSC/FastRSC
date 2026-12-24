// The bot language as the lab compiles it and shows a run of it: what the compiler takes and refuses, and the marks a
// run leaves on the code (code.ts). What a script does as it runs is the runtime's and the engine's (bot-lang-rs: the
// corpus of harness/scripts in tests/equivalence.rs, tests/watch.rs, tests/limit.rs, compile/tests/modules.rs).
import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {nodeWorldSource, worldTest} from "../game/nodeWorld.ts";
import {LabSession, oneFile} from "../game/session.ts";
import {compileModules} from "./compiler.ts";
import {irJson, irOfJson} from "./export.ts";
import {marksOn} from "./code.ts";
import type {Compiled} from "./ir.ts";
import type {TickResult} from "./value.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

function compiled(src: string): Compiled {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return r.program;
}

/** The errors a script gets, each as the code it points at and the message. */
function refused(src: string): string[] {
    const r = alone(src);
    return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
}

/** The first run of `src`, alone in a run of the lab's, its bot where its config starts it. */
async function firstRun(src: string): Promise<TickResult> {
    const s = await LabSession.start(nodeWorldSource(), {
        seed: "2",
        ...oneFile(src),
        bots: [{name: "Lang", entry: "script.ts"}],
    });
    try {
        const b = s.bot("Lang");
        assert.ok(b);
        for (let i = 0; i < 5 && b.run === null; i++) await s.step();
        assert.ok(b.run, "it ran");
        return b.run;
    } finally {
        s.close();
    }
}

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
    for (const name of templates) compiled(source(name));
});

void test("a compiled script is plain data: its IR read back writes the same", () => {
    const p = compiled(source("woodcutter.ts"));
    const again = irOfJson(irJson(p), p.sources);
    assert.equal(irJson(again), irJson(p));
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
    assert.deepEqual(refused(`import {walkNear} from "@fastrsc/kimchi";\n${wrap("return done();")}`), [
        '"@fastrsc/kimchi": A bot imports from "@fastrsc/library" and its own files only: the game\'s names are built in.',
    ]);
    assert.deepEqual(refused(`const list = 1;\n${wrap("return done();")}`), [
        "list: `list` is built in: name it otherwise.",
    ]);
    assert.deepEqual(refused(wrap("const ItemId = 1;\nreturn done();")), [
        "ItemId: `ItemId` is built in: name it otherwise.",
    ]);
    assert.deepEqual(refused(`const x = 1;\n${wrap("x = 2;\nreturn done();")}`), ["x: `x` is a const."]);
    assert.deepEqual(refused(wrap("return walkNear(NpcId.BOB, 1, 2);")), [
        'walkNear: `walkNear` is in @fastrsc/library: import {walkNear} from "@fastrsc/library".',
    ]);
    assert.deepEqual(refused(`import {fly} from "@fastrsc/library";\n${wrap("return done();")}`), [
        "fly: @fastrsc/library has no `fly`.",
    ]);
    assert.deepEqual(refused(`import {walkNear} from "./library";\n${wrap("return done();")}`), [
        '"./library": There is no file library.ts.',
    ]);
});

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

void test("a def is named by its constant or looked up; what is known as it compiles is checked then", () => {
    const wrap = (body: string) => `export function onTick(): Action {\n${body}\n}`;
    assert.deepEqual(refused(wrap('return NpcDef.byName("Goblin") ? done() : idle();')), [
        'NpcDef.byName("Goblin"): 5 npcs are named "Goblin": name one, NpcId.GOBLIN_LVL13, NpcId.GOBLIN_LVL7, NpcId.GOBLIN_RED_ARMOUR_LVL13, NpcId.GOBLIN_GREEN_ARMOUR_LVL13, NpcId.GOBLIN_OBSERVATORY.',
    ]);
    assert.deepEqual(refused(wrap('return ItemDef.byName("Coinz") ? done() : idle();')), [
        'ItemDef.byName("Coinz"): No item is named "Coinz".',
    ]);
    assert.deepEqual(refused(wrap("return ItemId.BONECRUSHER ? done() : idle();")), [
        "ItemId.BONECRUSHER: BONECRUSHER is Kimchi only; this runs on Radium.",
    ]);
    assert.deepEqual(
        refused(wrap('return bot.realm == "kimchi" && ItemId.BONECRUSHER ? done() : idle();')),
        [],
        "Kimchi's, named where Kimchi alone runs it",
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
    const near = (options: string) => refused(wrap(`bot.nearestGroundItem(ItemId.BONES, ${options})`));
    assert.deepEqual(near("{within: {x: bot.x, y: 2, r: 3}, fits: true}"), []);
    assert.deepEqual(near("{fits: bot.freeSlots > 0}"), []);
    assert.deepEqual(near("{within: {r: 3, y: 2, x: 1}}"), [], "its fields in any order");
    const square = "{x: …, y: …, r: …}";
    assert.deepEqual(near("{within: {x: 1, y: 2}}"), [
        `{x: 1, y: 2}: bot.nearestGroundItem's within needs its r: it is ${square}.`,
    ]);
    assert.deepEqual(near("{within: {x: 1, y: 2, r: 3, z: 4}}"), [
        `z: bot.nearestGroundItem's within has no z: it is ${square}.`,
    ]);
    assert.deepEqual(near("{within: [1, 2, 3]}"), [
        `[1, 2, 3]: bot.nearestGroundItem's within is written in place: ${square}.`,
    ]);
    assert.deepEqual(near("{inCombat: true}"), [
        "inCombat: bot.nearestGroundItem has no option inCombat: its options are {within: {x: …, y: …, r: …}, fits: …}.",
    ]);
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
        const program = compiled(src);
        const r = await firstRun(src);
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
    // At the willows of Seers' Village.
    const src = `import {gather} from "@fastrsc/library";
export const scriptConfig: ScriptConfig = {lab: {start: {x: 512, y: 443}}};
export function onTick(): Action {
    return gather(SceneryId.TREE_WILLOW);
}`;
    const program = compiled(src);
    const r = await firstRun(src);
    const libSrc = source("library.ts");
    const m = marksOn(libSrc, r, [], program, program.files.indexOf("@fastrsc/library"));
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
    const program = compiled(src);
    const r = await firstRun(src);
    const faded = marksOn(src, r, [], program)
        .tints.filter((t) => t.cls === "faded")
        .map((t) => src.slice(t.at, t.end));
    assert.deepEqual(faded.slice(0, 3), [
        "const tree = bot.nearestScenery(SceneryId.TREE_WILLOW);",
        "let a = 1",
        "b = 2;",
    ]);
});
