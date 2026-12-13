import assert from "node:assert/strict";
import {test} from "node:test";
import {readFileSync} from "node:fs";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import type {Packet} from "../world.ts";
import {compile} from "./compiler.ts";
import type {Compiled} from "./ir.ts";
import {defName} from "../gamedata/index.ts";
import {start, tick, type Handle, type Host, type TickResult, type Value} from "./run.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return r.program;
}

const LIB = compiled(readFileSync(new URL("library.ts", SCRIPTS), "utf8"), null);

function refused(src: string): string[] {
    const r = compile(src, LIB);
    return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
}

/** Scenery and an option menu, as a host answers them: each tree its name and distance. */
interface Seen {
    name: string;
    distance: number;
}

function hostOf(trees: Seen[], menu: string[]): Host {
    const handle = (id: number): Handle => ({handle: "scenery", of: {kind: "scenery", id}});
    return {
        bot: (name, args) => {
            if (name === "scenery") return trees.map((_, i) => handle(i));
            if (name === "menu") return menu;
            if (name === "x") return 5;
            if (name === "nearestScenery") {
                const d = args?.[0] as {def: "scenery"; id: number};
                let best = -1;
                for (const [i, t] of trees.entries())
                    if (
                        defName("scenery", d.id) === `${t.name} Tree` &&
                        (best < 0 || t.distance < trees[best].distance)
                    )
                        best = i;
                return best < 0 ? undefined : handle(best);
            }
            throw new Error(`bot.${name}`);
        },
        member: (on, name) => {
            const t = trees[(on.of as {id: number}).id];
            if (name === "name") return t.name;
            if (name === "distance") return t.distance;
            throw new Error(`a tree's ${name}`);
        },
        def: (_, name) => {
            throw new Error(`a def's ${name}`);
        },
        lookup: () => "no lookups here",
        lacks: () => null,
        command: (fn, args) => {
            const a: Value = args[0];
            if (fn === "answer") return {packet: {k: "answer", option: Number(a)}, why: `option ${String(Number(a))}`};
            if (typeof a !== "object" || a === null || !("handle" in a)) return {warn: "no target"};
            const of = a.of as {kind: "scenery"; id: number};
            return {packet: {k: "interact", ref: of, op: 1} as Packet, why: trees[of.id].name};
        },
        compare: () => null,
    };
}

/** Ticks of `src` over the same world: what each sent, or its fault, and each warning's why. */
function run(src: string, trees: Seen[], menu: string[] = [], ticks = 1): string[] {
    const p = compiled(src, LIB);
    const host = hostOf(trees, menu);
    const s = start(p, LIB, host);
    const out: string[] = [];
    for (let i = 0; i < ticks; i++) out.push(said(tick(p, LIB, s.state, s.consts, host)));
    return out;
}

function said(r: TickResult): string {
    if (r.error) return `fault: ${r.error.message}`;
    const warns = r.marks.flatMap((m) => (m.k === "step" && m.state === "warn" && m.source ? [m.why] : []));
    return [...r.sent.map((x) => x.why), ...warns.map((w) => `warn: ${w}`)].join(", ");
}

const TREES = [
    {name: "Oak", distance: 6},
    {name: "Willow", distance: 2},
    {name: "Yew", distance: 4},
];

const BEST = `export function onTick(): Action {
    let best: Scenery | undefined = undefined;
    for (const s of bot.scenery) if (best == undefined || s.distance < best.distance) best = s;
    return best ? bot.interact(best) : done(WARNING);
}
`;

void test("the best so far is kept through a loop, from undefined", () => {
    assert.deepEqual(run(BEST, TREES), ["Willow"]);
    assert.deepEqual(run(BEST, []), ["warn: No best"]);
});

const KEPT = `let kept: Scenery | undefined;
let ticks = 0;
function nearest(): Scenery | undefined {
    let best: Scenery | undefined;
    for (const s of bot.scenery) if (!best || s.distance < best!.distance) best = s;
    return best;
}
export function onTick(): Action {
    ticks += 1;
    if (ticks == 1) kept = nearest();
    const now = nearest();
    if (now == undefined) return done(WARNING);
    if (kept === undefined) return done(WARNING, "nothing kept");
    return [bot.interact(kept), bot.interact(now ?? kept)];
}
`;

void test("what undefined reads and narrows as: ==, !=, !, ??, ! after a name, and a type without an initialiser", () => {
    assert.deepEqual(run(KEPT, TREES, [], 2), ["Willow, Willow", "Willow, Willow"]);
    assert.deepEqual(run(KEPT, []), ["warn: No now"]);
});

const MENU = `export function onTick(): Action {
    let pick: string | undefined = undefined;
    let i = 0;
    let at = -1;
    for (const o of bot.menu) {
        if (pick == undefined && o.includes("bank")) {
            pick = o;
            at = i;
        }
        i += 1;
    }
    return pick != undefined ? bot.answer(at) : done(WARNING);
}
`;

void test("an option menu's choice kept as text, or undefined", () => {
    assert.deepEqual(run(MENU, [], ["Hello", "I'd like to access my bank account please"]), ["option 1"]);
    assert.deepEqual(run(MENU, [], ["Hello"]), ["warn: No pick"]);
});

const CHAIN = `export function onTick(): Action {
    const far = bot.scenery.at(3);
    const near = bot.scenery.at(1);
    return (far?.distance ?? 9) > 5 && near?.distance == 2 ? bot.interact(near!) : done(WARNING);
}
`;

void test("?. reads undefined where what it reads from is undefined, and goes on where it is not", () => {
    assert.deepEqual(run(CHAIN, TREES), ["Willow"]);
    assert.deepEqual(run(CHAIN, []), ["warn: Not distance to far ?? 9 > 5 && distance to near = 2"]);
});

const LOOKUP = `export function onTick(): Action {
    const willow = bot.nearestScenery(SceneryId.TREE_WILLOW);
    const tree = bot.nearestScenery(SceneryId.TREE_OAK) ?? willow;
    if (willow === undefined && tree === undefined) return done(WARNING, "none");
    if (willow && willow.distance < 3) return bot.interact(willow);
    if (tree !== undefined) return bot.interact(tree);
    return willow?.distance == 9 ? done() : done(WARNING);
}
`;

void test("a lookup that finds nothing is undefined: ===, !==, if (x), ?? between values, and ?. on it", () => {
    assert.deepEqual(run(LOOKUP, [TREES[1]]), ["Willow"]);
    assert.deepEqual(run(LOOKUP, [TREES[0]]), ["Oak"]);
    assert.deepEqual(run(LOOKUP, [{name: "Willow", distance: 5}]), ["Willow"]);
    assert.deepEqual(run(LOOKUP, []), ["warn: none (No willow && no tree)"]);
});

void test("undefined faults where TypeScript would throw, and where == and === would part", () => {
    const fact = `export function onTick(): Action {
    let best: Scenery | undefined = undefined;
    return best!.distance > 1 ? done() : done(WARNING);
}
`;
    assert.deepEqual(run(fact, TREES), ["fault: undefined has no distance: test for undefined first."]);
    const action = `export function onTick(): Action {
    const a: Action = done();
    return a == undefined ? done() : done(WARNING);
}
`;
    assert.deepEqual(run(action, TREES), ["fault: An action is never undefined: test it with ??."]);
});

void test("the forms that stay refused say what to write", () => {
    const wrap = (body: string, more = "") => `${more}export function onTick(): Action {\n${body}\n}\n`;
    assert.deepEqual(refused(wrap("const s = bot.scenery;\nreturn s?.[0] ? done() : done();")), [
        "s?.[0]: Write a?.at(i) for a?.[i].",
    ]);
    assert.deepEqual(refused(wrap("return bot?.x == 1 ? done() : done();")), [
        "bot?.x: bot is always there: write bot. for bot?..",
    ]);
    assert.deepEqual(refused(wrap("return;")), ["return;: Return a value: an action, done() for none, or undefined."]);
    assert.deepEqual(refused(wrap("let s: Scenery | null = null;\nreturn done();")), [
        "null: Write done() for no action, undefined for no value; not null.",
    ]);
    assert.deepEqual(refused(wrap("let s: Scenery;\nreturn done();")), [
        "s: Scenery: A variable needs a value; one typed `T | undefined` starts as undefined.",
    ]);
    assert.deepEqual(refused(wrap("return done();", "function f(s?: Scenery): Action { return done(); }\n")), [
        "s?: Scenery: A parameter is a plain name: no default, rest or `?`; type it `T | undefined` and pass undefined.",
    ]);
});

/** What TypeScript says of the sources, as bot scripts. */
function typeErrors(sources: string[]): string[] {
    const dir = fileURLToPath(SCRIPTS);
    const files = new Map(sources.map((src, i) => [`${dir}optional-check-${String(i)}.ts`, src]));
    const host = ts.createCompilerHost({});
    const read = host.readFile.bind(host);
    host.readFile = (f) => files.get(f) ?? read(f);
    const exists = host.fileExists.bind(host);
    host.fileExists = (f) => files.has(f) || exists(f);
    const options: ts.CompilerOptions = {
        target: ts.ScriptTarget.ES2022,
        noLib: true,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        strict: true,
        noEmit: true,
        types: [],
    };
    const p = ts.createProgram([...files.keys(), `${dir}fastrsc.d.ts`], options, host);
    return ts.getPreEmitDiagnostics(p).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
}

void test("the forms type-check as a bot script", () => {
    assert.deepEqual(typeErrors([BEST, KEPT, MENU, CHAIN, LOOKUP]), []);
});

void test("a command takes the thing itself: a lookup's maybe-undefined is a type error till the script handles it", () => {
    const src = `export function onTick(): Action {
    return bot.interact(bot.nearestScenery(SceneryId.TREE_WILLOW));
}
`;
    const errors = typeErrors([src]);
    assert.equal(errors.length, 1);
    assert.match(errors[0], /^Argument of type 'Scenery<\{ id: 307; name: "Willow Tree"; /);
    assert.equal(
        errors[0].split("\n")[1]?.trim(),
        "Type 'undefined' is not assignable to type 'Scenery<SceneryDef<string>> | Wall<WallDef<string>> | Npc<NpcDef<string>>'.",
    );
});
