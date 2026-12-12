import assert from "node:assert/strict";
import {test} from "node:test";
import {readFileSync} from "node:fs";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import type {Packet} from "../world.ts";
import {compile} from "./compiler.ts";
import type {Compiled} from "./ir.ts";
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
        bot: (name) => {
            if (name === "scenery") return trees.map((_, i) => handle(i));
            if (name === "menu") return menu;
            if (name === "x") return 5;
            throw new Error(`bot.${name}`);
        },
        member: (on, name) => {
            const t = trees[(on.of as {id: number}).id];
            if (name === "name") return t.name;
            if (name === "distance") return t.distance;
            if (name === "exists") return true;
            throw new Error(`a tree's ${name}`);
        },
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

const BOT = 'import {bot, answer, done, interact, WARNING, type Action, type Scenery} from "@fastrsc/bot";\n';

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

const BEST = `${BOT}export function onTick(): Action {
    let best: Scenery | undefined = undefined;
    for (const s of bot.scenery) if (best == undefined || s.distance < best.distance) best = s;
    return best ? interact(best) : done(WARNING);
}
`;

void test("the best so far is kept through a loop, from undefined", () => {
    assert.deepEqual(run(BEST, TREES), ["Willow"]);
    assert.deepEqual(run(BEST, []), ["warn: Not best"]);
});

const KEPT = `${BOT}let kept: Scenery | undefined;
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
    return [interact(kept), interact(now ?? kept)];
}
`;

void test("what undefined reads and narrows as: ==, !=, !, ??, ! after a name, and a type without an initialiser", () => {
    assert.deepEqual(run(KEPT, TREES, [], 2), ["Willow, Willow", "Willow, Willow"]);
    assert.deepEqual(run(KEPT, []), ["warn: No now"]);
});

const MENU = `${BOT}export function onTick(): Action {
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
    return pick != undefined ? answer(at) : done(WARNING);
}
`;

void test("an option menu's choice kept as text, or undefined", () => {
    assert.deepEqual(run(MENU, [], ["Hello", "I'd like to access my bank account please"]), ["option 1"]);
    assert.deepEqual(run(MENU, [], ["Hello"]), ["warn: No pick"]);
});

void test("undefined faults where TypeScript would throw, and where == and === would part", () => {
    const fact = `${BOT}export function onTick(): Action {
    let best: Scenery | undefined = undefined;
    return best!.distance > 1 ? done() : done(WARNING);
}
`;
    assert.deepEqual(run(fact, TREES), ["fault: undefined has no distance: test for undefined first."]);
    const action = `${BOT}export function onTick(): Action {
    const a: Action = done();
    return a == undefined ? done() : done(WARNING);
}
`;
    assert.deepEqual(run(action, TREES), ["fault: An action is never undefined: test it with ??."]);
});

void test("the forms that stay refused say what to write", () => {
    const wrap = (body: string, more = "") => `${BOT}${more}export function onTick(): Action {\n${body}\n}\n`;
    assert.deepEqual(refused(wrap("const s = bot.scenery.at(0);\nreturn s?.distance == 1 ? done() : done();")), [
        "s?.distance: ?. is not supported: test for undefined first, `x == undefined ? … : x.y`.",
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

void test("the forms type-check as a bot script", () => {
    const dir = fileURLToPath(SCRIPTS);
    const files = new Map([BEST, KEPT, MENU].map((src, i) => [`${dir}optional-check-${String(i)}.ts`, src]));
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
        paths: {"@fastrsc/bot": [`${dir}bot.d.ts`]},
        strict: true,
        noEmit: true,
        types: [],
    };
    const p = ts.createProgram([...files.keys(), `${dir}language.d.ts`], options, host);
    const diags = ts.getPreEmitDiagnostics(p).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
    assert.deepEqual(diags, []);
});
