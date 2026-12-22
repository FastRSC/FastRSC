// The forms of undefined a script writes, as the compiler takes or refuses them and TypeScript checks them; what they do
// as they run is the runtime's (bot-lang-rs: harness/scripts/optional.ts in tests/equivalence.rs' corpus, and
// tests/script_objects.rs for ?.[i]).
import assert from "node:assert/strict";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {compileModules} from "./compiler.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const SCRIPTS = new URL("../scripts/", import.meta.url);

function refused(src: string): string[] {
    const r = alone(src);
    return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
}

const BEST = `export function onTick(): Action {
    let best: Scenery | undefined = undefined;
    for (const s of bot.scenery()) if (best == undefined || s.distance < best.distance) best = s;
    return best ? bot.interact(best) : done(WARNING);
}
`;

const KEPT = `let kept: Scenery | undefined;
let ticks = 0;
function nearest(): Scenery | undefined {
    let best: Scenery | undefined;
    for (const s of bot.scenery()) if (!best || s.distance < best!.distance) best = s;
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

const CHAIN = `export function onTick(): Action {
    const far = bot.scenery().at(3);
    const near = bot.scenery().at(1);
    return (far?.distance ?? 9) > 5 && near?.distance == 2 ? bot.interact(near!) : done(WARNING);
}
`;

const LOOKUP = `export function onTick(): Action {
    const willow = bot.nearestScenery(SceneryId.TREE_WILLOW);
    const tree = bot.nearestScenery(SceneryId.TREE_OAK) ?? willow;
    if (willow === undefined && tree === undefined) return done(WARNING, "none");
    if (willow && willow.distance < 3) return bot.interact(willow);
    if (tree !== undefined) return bot.interact(tree);
    return willow?.distance == 9 ? done() : done(WARNING);
}
`;

void test("the forms that stay refused say what to write", () => {
    const wrap = (body: string, more = "") => `${more}export function onTick(): Action {\n${body}\n}\n`;
    assert.deepEqual(refused(wrap("const s = bot.scenery();\nreturn s.at?.(0) ? done() : done();")), [
        "s.at?.(0): ?.() is not supported: call a method by its name.",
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
    const p = ts.createProgram([...files.keys(), `${dir}bot.d.ts`], options, host);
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
