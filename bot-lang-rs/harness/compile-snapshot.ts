// The compiler's snapshot, for bot-lang-rs/compile's test (tests/snapshot.rs): what the compiler gives for each of a
// curated set of programs, the IR or the errors, and the fuzz target's seeds (bot-lang-rs/fuzz), the same programs.
// The compiler is its own reference: a change to what it gives shows up in the snapshot's diff.
//
//   cd web/frontend && node ../../bot-lang-rs/harness/compile-snapshot.ts
//
// It compiles with the lab's compiler.ts, the compiler built for WebAssembly, and the lab's tests boot the world's
// module on the lab's bundle: build those first (`:web:frontend:compilerWasm`, `:web:frontend:worldModule`,
// `:web:frontend:labBundle`). The sources: the library, the lab's scripts and every script the runtime's corpus runs
// (sources.ts); every program the lab's tests compile, taken as they run; programs of several files; and a catalogue
// reaching every error the compiler makes and the TypeScript it reads otherwise than TypeScript's own parser would.

import {createHash} from "node:crypto";
import {mkdirSync, readdirSync, rmSync, writeFileSync} from "node:fs";
import {registerHooks} from "node:module";
import {run} from "node:test";
import {compileModule, compileModules} from "../../web/frontend/src/lab/bots/lang/compiler.ts";
import {irJson} from "../../web/frontend/src/lab/bots/lang/export.ts";
import {CLICKER, edgeScripts, LANG, labScripts, MODULES_ENTRY, modulesProgram, source} from "./sources.ts";

const FRONTEND = new URL("../../web/frontend/", import.meta.url);
const COMPILER = new URL("src/lab/bots/lang/compiler.ts", FRONTEND).href;
const SNAPSHOT = new URL("../compile/tests/snapshot.json", import.meta.url);
const SEEDS = new URL("../fuzz/seeds/bot_compile/", import.meta.url);

const LIBRARY = source("library.ts");

/** The file a source alone is, as the lab's tests compile one. */
const SCRIPT = "script.ts";

/** Each program once, in order: what it is, its files, its entry, and whether it is run (needs onTick). */
interface Source {
    name: string;
    files: Map<string, string>;
    entry: string;
    run: boolean;
}
const sources = new Map<string, Source>();
/** Programs with lone surrogates aside: the Rust compiler takes UTF-8, as the page hands it over. */
const addFiles = (name: string, files: ReadonlyMap<string, string>, entry: string, run = true) => {
    const key = JSON.stringify([run, entry, [...files]]);
    if ([...files.values()].every((t) => t.isWellFormed()) && !sources.has(key)) {
        sources.set(key, {name, files: new Map(files), entry, run});
    }
};
/** A source alone, script.ts: run, needing onTick, or not, as a library file is. */
const add = (name: string, src: string, run = true) => addFiles(name, new Map([[SCRIPT, src]]), SCRIPT, run);

add("library.ts", LIBRARY, false);
for (const [name, src] of labScripts()) add(name, src);
add("corpus: clicker", CLICKER);
for (const [name, src] of Object.entries(LANG)) add(`corpus: ${name}`, src);
for (const [name, src] of edgeScripts()) add(`corpus: scripts/${name}.ts`, src);
addFiles("corpus: modules", modulesProgram(), MODULES_ENTRY);

// The lab's tests, run here with their compiler tapped: every program they compile. The tap is a module of its own
// (`tap:`), which the tests import in compiler.ts's place.
const tapped: {files: Map<string, string>; entry: string; run: boolean}[] = [];
(globalThis as {tapped?: typeof tapped}).tapped = tapped;
const TAP = "tap:compiler";
registerHooks({
    resolve(specifier, context, next) {
        if (specifier === TAP) return {url: TAP, shortCircuit: true};
        const r = next(specifier, context);
        return r.url === COMPILER && context.parentURL !== TAP ? {url: TAP, shortCircuit: true} : r;
    },
    load(url, context, next) {
        if (url !== TAP) return next(url, context);
        const body = `import {compileModule as module, compileModules as modules} from ${JSON.stringify(COMPILER)};
export {checkModule, isRunnable, LIBRARY_SOURCE} from ${JSON.stringify(COMPILER)};
export function compileModule(files, path) {
    globalThis.tapped.push({files: new Map(files), entry: path, run: false});
    return module(files, path);
}
export function compileModules(files, entry) {
    globalThis.tapped.push({files: new Map(files), entry, run: true});
    return modules(files, entry);
}`;
        return {format: "module", source: body, shortCircuit: true};
    },
});
const tests = [
    "lang/lang.test.ts",
    "lang/export.test.ts",
    "lang/imports.test.ts",
    "lang/optional.test.ts",
    "lang/link.test.ts",
].map((f) => new URL(`src/lab/bots/${f}`, FRONTEND).pathname);
let failed = 0;
// Every test enqueued has ended: the run does not, while lang.test.ts's world keeps Node running.
let open = 0;
let ended = 0;
for await (const event of run({files: tests, isolation: "none"})) {
    if (event.type === "test:fail") failed++;
    if (event.type === "test:enqueue") open++;
    if (event.type === "test:complete") ended++;
    if (ended > 0 && ended === open) break;
}
if (failed > 0) {
    // Thrown, it would leave Node running on the world's timers, saying nothing.
    console.error(`${failed} of the lab's tests failed`);
    process.exit(1);
}
if (tapped.length === 0) throw new Error("no source tapped from the lab's tests");
for (const t of tapped) addFiles("the lab's tests", t.files, t.entry, t.run);

// The catalogue: a script per error the compiler makes, and the TypeScript oxc's tree has otherwise than TypeScript's.
const LIBS = 'import {gather, inventoryFull, lowHP, walkNear} from "@fastrsc/library";\n';
const tick = (body: string, more = "") => `${LIBS}${more}\nexport function onTick(): Action {\n${body}\n}\n`;
const fn = (body: string) => tick("return done();", `function f(n: number): Action {\n${body}\n}\n`);

const TOPS = [
    "",
    "export function onTick() { return 1; }",
    "export function onTick() { return walk(1, 2); }",
    "export function onTick() { return bot.walk; }",
    "export function onTick() { return bot.fly(1); }",
    "export function onTick() { return bot.idle(); }",
    "const bot = 1;",
    "let list = 1;",
    "function done() {}",
    "function Action() {}",
    "const ItemId = 1;",
    "export default function () {}",
    "export default function onTick() {}",
    "declare function g(): Action;",
    "function g(): Action;\nfunction g(): Action { return done(); }",
    "function g(): Action;",
    "async function g() { return done(); }",
    "export async function g() { return done(); }",
    "export default async function g() {}",
    "function* g() {}",
    "export function g() { return done(); }",
    "function onTick() { return done(); }",
    "function g() {}\nfunction g() {}",
    "let g = 1;\nfunction g() {}",
    "let x = 1, x = 2;",
    "export const x = 1;",
    "declare const x: number;",
    "export declare const x: number;",
    "var x = 1;",
    "using x = 1;",
    "await using x = 1;",
    "let [a] = [1];",
    "let {a} = {a: 1};",
    "let x;",
    "const x;",
    "let x: number;",
    "let x: number | undefined;",
    "let x: undefined | number[];",
    "const x: number | undefined;",
    "let x: number | null;",
    "let x = undefined;",
    "let x: number | undefined, y: number | undefined = 2;",
    "let x = 1, y;",
    "class A {}",
    "export class A {}",
    "enum E { A }",
    "const enum E { A }",
    "namespace N {}",
    "declare module 'm' {}",
    "declare global {}",
    "interface I { a: number }",
    "export interface I { a: number }",
    "export default interface I { a: number }",
    "type T = number;",
    "export type T = number;",
    "export {};",
    "export {x};",
    "export * from './x';",
    "export default 1;",
    "export = 1;",
    "import x = require('x');",
    "import './x';",
    'import "@fastrsc/radium";',
    'import {} from "@fastrsc/radium";',
    'import * as all from "@fastrsc/radium";',
    'import def from "@fastrsc/radium";',
    'import def, {bot as b2} from "@fastrsc/radium";',
    'import {walkNear} from "@fastrsc/kimchi";',
    'import {bot as b} from "@fastrsc/library";',
    'import {type Action} from "@fastrsc/library";',
    'import {ItemId} from "@fastrsc/library";',
    'import {walk as go} from "@fastrsc/radium";',
    'import {walk as walk} from "@fastrsc/radium";',
    'import {"walk" as go} from "@fastrsc/radium";',
    'import {fly} from "@fastrsc/radium";',
    'import {type fly} from "@fastrsc/radium";',
    'import type {bot as b} from "@fastrsc/radium";',
    'import type {walk} from "@fastrsc/radium";',
    'import type {Seen} from "@fastrsc/radium";',
    'import {type Seen, type Npc} from "@fastrsc/radium";',
    'import {Seen} from "@fastrsc/radium";',
    'import {bot} from "@fastrsc/radium";',
    'import {WARNING} from "@fastrsc/radium";',
    'import type {WARNING} from "@fastrsc/radium";',
    'import {type DoneType} from "@fastrsc/radium";',
    // What the realm imports named, ambient.
    "export function onTick() { return bot.walk(1, 2); }",
    "export function onTick() { return bot.walk; }",
    "let s: Seen | undefined;",
    "let s: Seen | undefined = undefined;\nlet n: Npc | undefined = undefined;",
    "type T = Seen;",
    "const w: DoneType = WARNING;",
    "const d = done;",
    "const b2 = bot;",
    "let x: Items = ItemId.COINS;",
    'import {fly} from "@fastrsc/library";',
    'import {gather} from "@fastrsc/library";',
    'import {walkNear} from "./library";',
    "import {x} from 'other';",
    "1;",
    ";",
    '"use strict";',
    "x = 1;",
    "label: {}",
    "if (true) {}",
    "@dec function g() {}",
    "#!/usr/bin/env node",
    "return 1;",
    "debugger;",
];
const STATEMENTS = [
    // Sets and Maps: made with new, read and changed.
    "const s = new Set([n]);\nif (s.has(n)) n = s.size;",
    "const m = new Map([[n, 1]]);\nn = m.get(n) ?? 0;",
    "for (const k of new Set([n]).keys()) n = k;",
    "const s = new Set([n]);\ns.add(2);",
    "const m = new Map([[n, 1]]);\nm.set(n, 2);",
    "const m = new Map();\nm.clear();",
    "const s = new Set();\ns.delete(1);",
    "const s = new Set([n]);\ns.forEach(n);",
    "const s = new Set([n]);\ns.has(n);",
    // Lists changed in place.
    "const a = [n];\na.push(1, 2);\na.unshift(0);",
    "const a = [n];\nn = a.pop() ?? a.shift() ?? 0;",
    "const a = [n];\na[0] = 1;\na[n] += 2;\na[1]++;",
    "const a = [[n]];\na[0][0] = 1;",
    "const a = [n];\n(a)[0] = 1;",
    "const a = [n];\na?.[0] = 1;",
    "const a = [n];\na.length = 0;",
    "const a = [n];\na.length -= 1;",
    "const a = [n];\na.splice(0, 1, 2, 3);\nn = a.splice(-1).length;",
    "const a = ['b', 'a'];\na.sort();\na.reverse();",
    "const a = [n];\na.sort((x, y) => x - y);\na.sort((x: number, y: number) => { return y - x; });",
    "const a = [n];\na.sort((x, y) => x + y);",
    "const a = [n];\na.sort((x, y) => y - y);",
    "const a = [n];\nconst f = (x: number, y: number) => x - y;\na.sort(f);",
    "n = Array.isArray(n) ? 1 : 0;",
    "n = Array.from([n]).length;",
    "n = ItemId.COINS.value + ItemId.SHARK.heals + NpcId.MAN.hits + (ItemId.COINS.stackable ? 1 : 0);",
    "const w = new WeakMap();",
    "const w = new WeakSet();",
    "const d = new Date();",
    "const s = new bot.Set();",
    "const s = Set([n]);",
    "const s = Map;",
    "const s = new Set([1], [2]);",
    "const Set = 1;",
    // A Tick: compared and moved by its methods alone.
    "n = bot.now + 1;",
    "n = -bot.movedAt;",
    "n = +bot.now;",
    "if (bot.now < bot.movedAt) n = 1;",
    "if (bot.now == bot.movedAt) n = 1;",
    "if (bot.now === bot.movedAt) n = 1;",
    "switch (bot.now) { default: n = 1; }",
    "n = bot.now.ticks;",
    "if (bot.now.isAfter(1)) n = 1;",
    "const t: Tick = bot.now; if (t.after(2).isBefore(bot.movedAt) || t.is(bot.movedAt.before(n))) n = 1;",
    "if (bot.heardAt('x')?.after(3).isAfter(bot.now) || bot.idleLogoutAt !== undefined) n = 1;",
    "for (let i = 0; i < 3; i++) {}",
    "for (const k in [1]) {}",
    "do {} while (false);",
    "for (const x of [1]) {}",
    "for (let x of [1]) x += 1;",
    "for (var x of [1]) {}",
    "for (x of [1]) {}",
    "for ((x) of [1]) {}",
    "for (const a, b of [1]) {}",
    "for (const [a] of [[1]]) {}",
    "for (const x = 1 of [1]) {}",
    "for await (const x of [1]) {}",
    "for (using x of [1]) {}",
    "while (true) break;",
    "while (true) { continue; }",
    "outer: while (true) { break outer; }",
    "while (true) { continue outer; }",
    "break;",
    "continue;",
    "switch (1) { case 1: break; }",
    "switch (1) { case 1: continue; }",
    "switch (1) { default: break; default: break; }",
    "switch (q) { case 1: break; }",
    "switch (1) { case q: break; }\nbreak;",
    "return;",
    "return null;",
    "return undefined;",
    "return bot.walk(1, 2);",
    "bot.walk(1, 2);",
    "done();",
    "done(WARNING);",
    "done('a');",
    "done(WARNING, 'a');",
    "done('a', WARNING);",
    "WARNING;",
    "WARNING = 1;",
    "const w = WARNING;",
    "let w: DoneType = WARNING;",
    "done(1);",
    "idle(1);",
    "f(1);",
    "f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17);",
    "gather(['Tree']);",
    "inventoryFull();",
    "lowHP;",
    "walkNear(NpcId.BOB, 1, 2);",
    "function g() {}",
    "async function g() {}",
    "throw 1;",
    "try {} catch {}",
    "class A {}",
    "interface I {}",
    "type T = 1;",
    "enum E {}",
    "label: while (true) {}",
    "debugger;",
    "with (bot) {}",
    "var v = 1;",
    "using u = 1;",
    "await using u = 1;",
    "let a = 1, b;",
    "let [a] = [1];",
    "const {a} = {a: 1};",
    "let a;",
    "const a;",
    "let n = 1;",
    "let a = a;",
    "let a = 1;\nlet a = 2;",
    "let a = 1;\n{ let a = 2; }",
    "const c = 1;\nc = 2;",
    "const c = 1;\nc++;",
    "let v = 1;\nv++;\n++v;\nv--;\n--v;",
    "let v = 1;\n(v)++;",
    "let v = 1;\n++(v);",
    "let v = 1;\n(v) = 2;",
    "let v = 1;\n((v)) += 2;",
    "let v = 1;\nv **= 2;",
    "let v = 1;\nv &&= 2;",
    "let v = 1;\nv <<= 2;",
    "let v = 1;\nv = v = 2;",
    "let v = 1;\nv = (v += 1);",
    "let v = 1;\nv as number = 2;",
    "let v = 1;\nv! = 2;",
    "let v = [1];\nv[0] = 2;",
    "let v = [1];\n[v] = [[2]];",
    "let v = 1;\n({v} = {v: 2});",
    "bot.x = 1;",
    "bot = 1;",
    "walk = 1;",
    "f = 1;",
    "Action = 1;",
    "n = 1;",
    "n += 1;",
    "q = 1;",
    "1 + 2;",
    "bot.x;",
    "n;",
    "'str';",
    "`t`;",
    "(bot.walk(1, 2));",
    "(f(1));",
    "await f(1);",
    "await 1;",
    "f(1) ?? done();",
    "f(...[1]);",
    "bot.walk(...[1, 2]);",
    "bot.level(...['Hits']);",
    "x++;",
    ";",
    "{}",
    "{ let a = 1; }",
    "if (n) {} else if (n) {} else {}",
    "if (n) n += 1;",
    "if (q) {}",
    "while (q) {}",
    "return [1, , 2];",
    "return [, 1];",
    "return [1, , ];",
    "return [1,,];",
    "return [ /* c */ , 1];",
    "return [...n];",
    "return Math.random();",
    "return Math.min();",
    "return Math.min(1, 2, 3, 4, 5, 6, 7, 8, 9);",
    "return Math.PI;",
    "return Math;",
    "return Date;",
    "return Date.now();",
    "return bot;",
    "return bot.x;",
    "return bot.hits;",
    "return bot.level;",
    "return bot.level();",
    "return bot.level('Hits', 1);",
    "return bot.x();",
    "return bot.fly();",
    "return bot.act(bot.walk(1, 2));",
    "return bot?.x;",
    "return bot.inventory?.length;",
    "return bot.inventory.at?.(0);",
    "return bot?.level('Hits');",
    "return bot.inventory?.[0];",
    "return bot.inventory!.length;",
    "return bot.nearestNpc(['Goblin'])?.x;",
    "return bot.nearestNpc(['Goblin']).fly;",
    "return bot.nearestNpc(['Goblin']).fly();",
    "return bot.inventory.at(0, 1);",
    "return bot.inventory.includes();",
    "return bot['x'];",
    "return bot['level']('Hits');",
    "return (bot.level)('Hits');",
    "return (f)(1);",
    "return f<number>(1);",
    "return f;",
    "return walk;",
    "return done;",
    "return q;",
    "return q();",
    "return n();",
    "return gather;",
    "return Infinity;",
    "return -Infinity;",
    "return NaN;",
    "return this;",
    "return super.x;",
    "return super();",
    "return import('x');",
    "return import.meta;",
    "return new.target;",
    "return new Date();",
    "return typeof n;",
    "return void n;",
    "return delete n;",
    "return ~n;",
    "return ++n;",
    "return n++;",
    "return -n;",
    "return +n;",
    "return !n;",
    "return - -n;",
    "return n ** 2;",
    "return n << 1;",
    "return n & 1;",
    "return n | 1;",
    "return n ^ 1;",
    "return n >>> 1;",
    "return n in [1];",
    "return n instanceof Date;",
    "return (n, 1);",
    "return n = 1;",
    "return n += 1;",
    "return n ??= 1;",
    "return n === 1 && n !== 2 || n == 3 && n != 4;",
    "return n ?? 1 ?? 2;",
    "return 1 ?? 2 || 3;",
    "return (1 ?? 2) || 3;",
    "return n > 1 ? 2 : 3;",
    "return n ? n ? 1 : 2 : 3;",
    "return n as number;",
    "return <number>n;",
    "return n!;",
    "return n satisfies number;",
    "return (((n)));",
    "return f<number>;",
    "return () => 1;",
    "return function () {};",
    "return class {};",
    "return {a: 1};",
    "return /re/g;",
    "return 10n;",
    "return 010;",
    "return 09;",
    "return 08.5;",
    "return 0x1F + 0b11 + 0o17 + 1_000 + 1e3 + .5 + 5. + 0.1e-7 + 1e400 + 0.1 + 1e21 + 1e-7;",
    "return 123456789012345678901234567890;",
    "return 4.35;",
    "return 0.000001;",
    "return 2e-7;",
    "return 9007199254740993;",
    "return '\\u{1F600}' + '😀' + 'é' + '日' + '\\0' + '\\x41' + '\\u0041';",
    "return '\\uD800' + '\\uDC00\\uD800';",
    "return '\\b\\f\\n\\r\\t\\v\\'\\\"\\\\';",
    "return '\\u2028\\u2029\\u0085\\u007f\\u0019';",
    "return `a${n}b${n}c`;",
    "return `😀${n}é${'日'}`;",
    "return `\\n${n}\\u{1F600}`;",
    "return `${n}`;",
    "return ``;",
    "return f`x`;",
    "return 'a' + `b`;",
    "return [1, 'a', true, false, [2]];",
    "return [...[1], ...[2]];",
    "return null ?? 1;",
    "return undefined ?? 1;",
    "let u: number | undefined;\nreturn u == undefined ? done() : u === undefined ? idle() : done();",
    "let u: number | undefined = undefined;\nu = n;\nreturn u != undefined && u !== undefined && u! > 0 ? done() : idle();",
    "let u: number[] | undefined;\nfor (const x of [1, 2]) if (!u) u = [x];\nreturn u ? done() : idle();",
    "let u: number | undefined = undefined;\nreturn (u ?? n) > 0 ? done() : idle();",
    "return [undefined, n, [undefined]].includes(undefined) ? done() : idle();",
    "return `${undefined}` == 'undefined' ? done() : idle();",
    "switch (n) { case undefined: break; }",
    "let u: number | undefined = undefined;\nreturn u?.toString;",
    "return undefined;",
    "undefined;",
    "undefined = 1;",
    "return undefined();",
    "return undefined.x;",
    "let undefined = 1;",
    "for (const undefined of [1]) {}",
    "return void 0;",
    "return typeof n == 'undefined' ? done() : idle();",
    "return n.x.y;",
    "return n.length;",
    "return n.x;",
    "return n[0][1];",
    "return n.at(0);",
    "return 'abc'.includes('a');",
    "return [1].indexOf(1);",
    "return Math.min(1, 2);",
    "return Math.max(...[1]);",
    "return Math.floor(1.5);",
    "return Math.round(n);",
    "return Math.sqrt(n);",
    "return Math.abs(n);",
    "return Math.ceil(n);",
    "return Math.hypot(1, 2);",
    "return Math?.min(1);",
    "return bot.walk(1);",
    "return bot.walk(1, 2, 3);",
    "return bot.stop('a');",
    "return bot.stop();",
    "return done(WARNING, n > 1 ? 'a' : 'b');",
    "return done(WARNING, `${n}`);",
    "return done() ?? done(WARNING);",
    "return done('a');",
    "return done(`${n}`);",
    "return done('warning');",
    "return done(n > 1 ? 'a' : WARNING);",
    "return done('a', WARNING);",
    "return done('a', 'b');",
    "return done(WARNING, 'a', 'b');",
    "return done(WARNING, WARNING);",
    "return done(WARNING, 'a', WARNING);",
    "return done((WARNING));",
    "return done(WARNING as DoneType, 'a');",
    "return done(WARNING!);",
    "return done(...[WARNING]);",
    "return done(WARNING, ...['a']);",
    "return done(...['a']);",
    "return WARNING;",
    "return [WARNING];",
    "return WARNING();",
    "return WARNING.x;",
    "return done(WARNING) ?? WARNING;",
    "return [bot.walk(1, 2), idle()];",
    "return f(1) ?? bot.walk(1, 2);",
    "return gather(['Tree']) ?? walkNear(NpcId.BOB, 1, 2);",
    "return lowHP() ? idle() : done();",
    "return walkNear(NpcId.BOB, 1, 2) ?? f(2);",
    "return n > 1 ? f(1) : g2();",
    "return #x in n;",
    "return n.#x;",
    "return n?.#x;",
    "return n.#x();",
    "return yield;",
    "return arguments;",
    "return eval;",
    "return (bot);",
    "return (bot).x;",
    "return bot.x?.y;",
    "return n?.();",
    "return f?.(1);",
    "return walk?.(1, 2);",
    "return (walk)(1, 2);",
    "return [1][0]();",
    "return n.x();",
    "return n.at(0)();",
    "return new.target;",
    "return <Action>done();",
    "return done() as Action;",
];
const FUNCTIONS = [
    "function g(a, a) { return done(); }",
    "function g(a = 1) { return done(); }",
    "function g(a?: number) { return done(); }",
    "function g(...a: number[]) { return done(); }",
    "function g(...[a]) { return done(); }",
    "function g([a]: number[]) { return done(); }",
    "function g({a}: {a: number}) { return done(); }",
    "function g({a} = {a: 1}) { return done(); }",
    "function g(this: number, a: number) { return done(); }",
    "function g(this: number) { return done(); }",
    "function g(public a: number) { return done(); }",
    "function g(readonly a: number) { return done(); }",
    "function g(@dec a: number) { return done(); }",
    "function g<T>(a: T): Action { return done(); }",
    "function g(a: number): Action { let a = 1; return done(); }",
    "function g(a: number): Action { const a = 1; return done(); }",
    "function g(): Action { 'use strict'; return done(); }",
    "function g(): Action { 'a'; 'b'; n; return done(); }",
    "function g() { return n; }",
    "function g() { n += 1; return n; }",
    "function g(): Action { return h(); }\nfunction h(): Action { return idle(); }",
    "function g(): Action { return h() ?? k(); }\nfunction h(): Action { return k(); }\nfunction k(): Action { return done(); }",
    "function g(): Action { if (n) return h(); return done(); }\nfunction h() { return 1; }",
    "function g() { return g(); }",
    "function g(): Action { return f(1) ?? walkNear(NpcId.BOB, 1, 2); }",
    "function __proto__(): Action { return done(); }",
    "function constructor(): Action { return done(); }",
    "function toString(): Action { return done(); }",
    "function hasOwnProperty() { return 1; }",
    "function g(): Action {}",
    "function g(): Action { switch (n) { case 1: return done(); default: return idle(); } }",
    "function g(): Action { switch (n) { case q: n += 1; } return done(); }",
    "function g(): Action { while (n) { switch (n) { case 1: continue; } } return done(); }",
    "function g(): Action { switch (n) { case 1: while (n) break; continue; } return done(); }",
    "function g(a: Items): Action { for (const x of a) n += 1; return done(); }",
    "function g(a: Items): Action { return a.length > 0 && a[0] == 'Coins' && a.includes('Coins') ? done() : idle(); }",
    "function g(a: Items): Action { const b: Items = a; let c: Items = 'Coins'; return b.indexOf(c) > 0 ? done() : idle(); }",
    "const a: Items = ['Coins'];\nfunction g(): Action { return a.at(0) == 'Coins' ? done() : idle(); }",
    "function g(a: Items): Action { for (const x of list(a)) n += list(x).length; return list(a)[0] == 'x' ? done() : idle(); }",
    "function g(a: Items): Action { return list(a, a) ? done() : list ? idle() : done(); }",
    "function g(a: Items<number>, b: Items[]): Action { return a.length + b.length > 0 ? done() : idle(); }",
    "function g(a: number | undefined): Action { return a == undefined ? done() : idle(); }",
    "function h(): number | undefined { return n > 1 ? n : undefined; }\nfunction g(): Action { return h() != undefined ? done() : idle(); }",
    "function h(): number | undefined { return; }\nfunction g(): Action { return h() ? done() : idle(); }",
    "function h(): number | undefined { if (n > 1) return n; }\nfunction g(): Action { return h() ?? 0 ? done() : idle(); }",
    "function g(a?: number): Action { return done(); }",
    "function g(undefined: number): Action { return done(); }",
    "function undefined(): Action { return done(); }",
    "function g(a: number | undefined = undefined): Action { return done(); }",
];
const catalogue: string[] = [];
for (const t of TOPS) {
    catalogue.push(`${t}\n${tick("return done();")}`, `${LIBS}${t}`, t);
}
for (const s of STATEMENTS) {
    catalogue.push(tick(`let n = 1;\n${s}\nreturn done();`), fn(s), tick(s, "let n = 1;\nconst k = 2;"));
}
for (const f of FUNCTIONS) catalogue.push(tick("let n = 1;\nreturn g(1) ?? done();", `let n = 1;\n${f}`));
for (const c of catalogue) add("catalogue", c);
// The library's errors: its imports, its variables, what it exports.
for (const c of [
    "let x = 1;",
    "export const x = 1;",
    'import {gather} from "@fastrsc/library";',
    'import {bot, done} from "@fastrsc/radium";\nexport function onTick() { return done(); }',
    "export function onTick() { return done(); }",
    "export function f(): Action { return bot.x > 1 ? done() : bot.walk(1, 2); }",
    'import {walkNear} from "@fastrsc/library";\nexport function f() { return walkNear(NpcId.BOB, 1, 2); }',
    "function f() {}\nexport function g() {}",
    "export default function g() {}",
    "export function onTick(): Action { return 1; }",
    "async function g() {}",
    "",
]) {
    add("catalogue, the library", c, false);
    add("catalogue, the library", `${LIBRARY}\n${c}`, false);
}
// Defs: constants, lookups and commands, either realm's.
for (const s of [
    "return ItemId.COINS.id > 0 ? done() : idle();",
    "return ItemId.COINS?.id > 0 ? done() : idle();",
    "return ItemId.NOT_A_THING ? done() : idle();",
    "return ItemId ? done() : idle();",
    "return ItemDef ? done() : idle();",
    "return ItemDef.byName ? done() : idle();",
    "return ItemDef.byName('Coins') == ItemId.COINS ? done() : idle();",
    "return ItemDef.byName('Nothing at all') ? done() : idle();",
    "return ItemDef.byName('Party Hat') ? done() : idle();",
    "return NpcDef.byName('Goblin') ? done() : idle();",
    "return ItemDef.byId(10) == ItemId.COINS ? done() : idle();",
    "return ItemDef.byId(100000) ? done() : idle();",
    "return ItemDef.byId(-1) ? done() : idle();",
    "return ItemDef.byId(bot.x) ? done() : idle();",
    "return ItemDef.byName(bot.messages.at(-1) ?? '') ? done() : idle();",
    "return ItemDef.byName() ? done() : idle();",
    "return ItemDef.fly(1) ? done() : idle();",
    "return ItemId.COINS.fly ? done() : idle();",
    "return ItemId.COINS.name(1) ? done() : idle();",
    "return ItemId.BONECRUSHER ? done() : idle();",
    "return bot.interact(bot.nearestScenery(SceneryId.TREE_WILLOW), 'Chop');",
    "return bot.interact(bot.nearestScenery(SceneryId.TREE_WILLOW), 'Mine');",
    "return bot.interact(bot.nearestScenery([SceneryId.TREE_WILLOW, SceneryId.ROCK_IRON]), 'Smash');",
    "return bot.interact(bot.nearestScenery(list([SceneryId.TREE_WILLOW])), 'Smash');",
    "return bot.interact(bot.nearestNpc(NpcId.BANKER), 'Bank');",
    "return bot.interact(bot.nearestWall(WallId.DOOR), bot.messages.at(-1) ?? '');",
    "return bot.nearestScenery(SceneryId.TREE_WILLOW, {command: 'Fish'}) ? done() : idle();",
    "return bot.nearestNpc(NpcId.BANKER, {command: 'Talk'}) !== undefined ? done() : idle();",
    "return bot.nearestNpc(NpcId.GOBLIN_LVL7, {inCombat: false, command: 'Attack'}) ? done() : idle();",
    "return bot.nearestNpc(NpcId.GOBLIN_LVL7, {inCombat: bot.inCombat}) ? done() : idle();",
    "return bot.nearestScenery(SceneryId.TREE_WILLOW, {}) ? done() : idle();",
    "return bot.nearestScenery(SceneryId.TREE_WILLOW, 'Chop') ? done() : idle();",
    "return bot.nearestScenery(SceneryId.TREE_WILLOW, {inCombat: true}) ? done() : idle();",
    "return bot.nearestScenery(SceneryId.TREE_WILLOW, {command: 'Chop', command: 'Chop'}) ? done() : idle();",
    "return bot.nearestWall(WallId.DOOR, {['command']: 'Open'}) ? done() : idle();",
    "return bot.nearestNpc(NpcId.BANKER, {command: 'Talk'}, 1) ? done() : idle();",
    "return bot.itemCommand(bot.item(ItemId.TROUT), 'Eat');",
    "return bot.seenBy(1, 2) ? done() : idle();",
    "return bot.seenBy(1, 2, {npcIds: NpcId.BAKER, range: 8}) ? done() : idle();",
    "return bot.seenBy([[1, 2], [3, 4]], {range: 5}).at(0) ? done() : idle();",
    "return bot.seenBy([[1, 2]], {npcs: bot.npcs(), npcIds: [NpcId.BAKER]}).length > 0 ? done() : idle();",
    "return bot.seenBy([[1, 2]], {}).length > 0 ? done() : idle();",
    "return bot.seenBy(1, 2, 3) ? done() : idle();",
    "return bot.seenBy(1, 2, {range: 1}, 4) ? done() : idle();",
    "return bot.seenBy(1, {range: 1}) ? done() : idle();",
    "return bot.seenBy([[1, 2]], {sees: true}).length > 0 ? done() : idle();",
    "return bot.sceneryAt(1, 2, SceneryId.TREE_WILLOW)?.def == SceneryId.TREE_WILLOW ? done() : idle();",
    "return bot.wallsAt(1, 2).length === 0 ? done() : idle();",
    "return (bot.nearestNpc(NpcId.BANKER) ?? bot.opponent)?.sees(1, 2) ? done() : idle();",
    "return (ItemDef.byId(bot.x)?.value ?? 0) > 1 ? done() : idle();",
    "return bot.inventory?.[0] ? done() : idle();",
    "return bot.item(ItemId.COINS)?.def?.name == 'Coins' ? done() : idle();",
]) {
    add("catalogue, defs", tick(s));
    add("catalogue, the library's defs", `export function f(): Action {\n    ${s}\n}`, false);
}
for (const c of [
    "export function f() { return ItemId.COINS; }",
    "export function f() { return ItemId.BONECRUSHER; }",
]) {
    add("catalogue, the library's defs", c, false);
}
// Either realm's defs, each behind bot.realm where only one has it.
add(
    "catalogue, both realms",
    'export function onTick(): Action {\n    return bot.realm == "kimchi" && bot.count(ItemId.BONECRUSHER) > 0 ? done() : done(WARNING);\n}\n',
);

// scriptConfig: a literal, settled as the script compiles.
for (const c of [
    "export const scriptConfig: ScriptConfig = {lab: {start: {x: 1, y: -2}, stats: {Woodcut: 30}}};",
    "export const scriptConfig = {lab: {inventory: [{item: ItemId.IRON_AXE, amount: 1, worn: true}], bank: []}};",
    'export const scriptConfig = {lab: {quests: {"Cook\'s assistant": -1}, cache: {"a b": "x\\n😀", t: true, n: 0}}};',
    "export const scriptConfig = {lab: {cache: {s: `plain`}}};",
    "export const scriptConfig = ({lab: {start: {x: 1, y: 2}}});",
    "export const scriptConfig = {};",
    "export const scriptConfig = {lab: {start: {x: bot.x, y: 2}}};",
    "export const scriptConfig = {lab: {start: {x: 1 + 1, y: 2}}};",
    "export const scriptConfig = {lab: {start: {x: 1.5, y: 2}}};",
    "export const scriptConfig = {lab: {start: {x: -0.5, y: 2}}};",
    "export const scriptConfig = {lab: {begin: 1}};",
    "export const scriptConfig = {other: 1};",
    "export const scriptConfig = {lab: 1};",
    "export const scriptConfig = 1;",
    "export const scriptConfig = {lab: {cache: {1: 2}}};",
    "export const scriptConfig = {lab: {cache: {a: 1, a: 2}}};",
    "export const scriptConfig = {lab: {cache: {[`a`]: 1}}};",
    "export const scriptConfig = {lab: {cache: {a() {}}}};",
    "export const scriptConfig = {lab: {cache: {...{}}}};",
    "export const scriptConfig = {lab: {inventory: [, 1]}};",
    "export const scriptConfig = {lab: {inventory: [...[]]}};",
    "export const scriptConfig = {lab: {inventory: [ItemId.NOT_A_THING]}};",
    "export const scriptConfig = {lab: {inventory: [ItemDef.byName('Coins')]}};",
    "export const scriptConfig = {lab: {cache: {s: `${1}`}}};",
    "export let scriptConfig = {};",
    "export const scriptConfig;",
    "export const scriptConfig = {}, other = 1;",
    "export const scriptConfig = {};\nexport const scriptConfig = {};",
    "const ItemId = 1;\nexport const scriptConfig = {lab: {bank: [{item: ItemId.COINS, amount: 1}]}};",
    "export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\nexport const other = 1;",
    "export const scriptConfig = {lab: {start: {x: 1, y: 2}, radium: {start: {x: 3, y: 4}}, kimchi: {inventory: []}}};",
    "export const scriptConfig = {lab: {bank: [], kimchi: {bank: [{item: ItemId.BONECRUSHER, amount: 1}]}}};",
    "export const scriptConfig = {lab: {radium: {}, kimchi: {}}};",
    "export const scriptConfig = {lab: {kimchi: {kimchi: {}}}};",
    "export const scriptConfig = {lab: {kimchi: {stats: {Woodcut: bot.x}}}};",
    "export const scriptConfig = {lab: {radium: 1}};",
    "export const scriptConfig = {lab: {coleslaw: {}}};",
    "export const scriptConfig = {kimchi: {lab: {}}};",
]) {
    add("catalogue, scriptConfig", tick("return done();", `${c}\n`));
    add("catalogue, scriptConfig in the library", c, false);
}

// Where UTF-16 offsets and UTF-8 offsets part: characters of one, two, three and four bytes before the code.
for (const prefix of ["// é\n", "// 日本\n", "// 😀😀\n", "/* 𐐨 */ ", "﻿", "//  \n"]) {
    for (const s of [
        "return bot.walk(1);",
        "return q;",
        "return [1, , 2];",
        "let v = 1;\n(v) = 2;",
        "return '😀' + n;",
    ]) {
        add("catalogue, positions", prefix + tick(`let n = 1;\n${s}`));
    }
}

// Programs of several files: how files import each other, and every error of it.
const ON_TICK = "export function onTick(): Action {\n    return idle();\n}\n";
const MOVES = "export function east(): Action {\n    return bot.walk(bot.x + 1, 0);\n}\n";
const program = (main: string, more: Record<string, string> = {}) =>
    new Map([["scripts/main.ts", main], ...Object.entries(more)]);
const MODULES: [string, Map<string, string>][] = [
    [
        "a library file",
        program('import {east} from "../lib/moves";\nexport function onTick(): Action {\n    return east();\n}\n', {
            "lib/moves.ts": MOVES,
        }),
    ],
    [
        "with .ts",
        program('import {east} from "./moves.ts";\nexport function onTick(): Action {\n    return east();\n}\n', {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "renamed",
        program('import {east as go} from "./moves";\nexport function onTick(): Action {\n    return go();\n}\n', {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "renamed, not returned",
        program(
            'import {east as go} from "./moves";\nexport function onTick(): Action {\n    go();\n    return idle();\n}\n',
            {"scripts/moves.ts": MOVES},
        ),
    ],
    ["no file", program(`import {east} from "./nope";\n${ON_TICK}`)],
    ["outside", program(`import {east} from "../../nope";\n${ON_TICK}`)],
    ["a package", program(`import {east} from "lodash";\n${ON_TICK}`)],
    [
        "no name",
        program(`import {west} from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    ["no name in the library", program(`import {nope} from "@fastrsc/library";\n${ON_TICK}`)],
    [
        "a default import",
        program(`import east from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "a namespace import",
        program(`import * as moves from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "a string name",
        program(`import {"east" as e} from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    ["a side effect", program(`import "./moves";\n${ON_TICK}`, {"scripts/moves.ts": MOVES})],
    ["export list", program(`function f(): Action {\n    return idle();\n}\nexport {f};\n${ON_TICK}`)],
    [
        "re-export",
        program(`export {east} from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "re-export all",
        program(`export * from "./moves";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    ["export default", program("export default function onTick(): Action {\n    return idle();\n}\n")],
    [
        "two names",
        program(`import {east} from "./moves";\nimport {east} from "./other";\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
            "scripts/other.ts": MOVES,
        }),
    ],
    [
        "its own name",
        program(`import {east} from "./moves";\nfunction east(): Action {\n    return idle();\n}\n${ON_TICK}`, {
            "scripts/moves.ts": MOVES,
        }),
    ],
    [
        "state, read",
        program(
            'import {level} from "../lib/level";\nexport function onTick(): Action {\n    return bot.walk(level, 0);\n}\n',
            {"lib/level.ts": "export let level = 3;\n"},
        ),
    ],
    [
        "state, set",
        program(
            'import {level} from "../lib/level";\nexport function onTick(): Action {\n    level = 1;\n    return idle();\n}\n',
            {"lib/level.ts": "export let level = 3;\n"},
        ),
    ],
    [
        "types",
        program(
            `import {type Spot, at} from "../lib/spot";\nimport type {Plan} from "../lib/spot";\nimport type {Nope} from "../lib/spot";\n${ON_TICK}`,
            {
                "lib/spot.ts":
                    "export type Plan = number;\nexport interface Spot {\n    x: number;\n}\nexport function at(): number {\n    return 1;\n}\n",
            },
        ),
    ],
    [
        "a type as a value",
        program(
            'import {Plan} from "../lib/spot";\nexport function onTick(): Action {\n    return Plan ? idle() : idle();\n}\n',
            {"lib/spot.ts": "export type Plan = number;\n"},
        ),
    ],
    [
        "a script's config",
        program(
            'import {scriptConfig as base} from "./base";\nexport const scriptConfig = {lab: {...base.lab, stats: {Woodcut: 30}}, ...{}};\n' +
                ON_TICK,
            {
                "scripts/base.ts": "export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\n",
            },
        ),
    ],
    [
        "a script's config, spread wrong",
        program(
            'import {scriptConfig as base} from "./base";\nexport const scriptConfig = {...base.lab};\n' + ON_TICK,
            {
                "scripts/base.ts": "export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\n",
            },
        ),
    ],
    [
        "a script's config, no field",
        program(
            'import {scriptConfig as base} from "./base";\nexport const scriptConfig = {lab: base.lab.nope};\n' +
                ON_TICK,
            {
                "scripts/base.ts": "export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\n",
            },
        ),
    ],
    [
        "a script's config, read",
        program(
            'import {scriptConfig as base} from "./base";\nexport function onTick(): Action {\n    return base ? idle() : idle();\n}\n',
            {"scripts/base.ts": "export const scriptConfig = {lab: {}};\n"},
        ),
    ],
    ["a script's config, itself", program(`export const scriptConfig = {lab: scriptConfig.lab};\n${ON_TICK}`)],
    [
        "a script's onTick",
        program(
            'import {onTick as other} from "./other";\nexport function onTick(): Action {\n    return other();\n}\n',
            {"scripts/other.ts": ON_TICK},
        ),
    ],
    [
        "functions in a cycle",
        program(
            'import {isEven} from "./even";\nexport function onTick(): Action {\n    return isEven(2) ? idle() : idle();\n}\n',
            {
                "scripts/even.ts":
                    'import {isOdd} from "./odd";\nexport const zero = 0;\nexport function isEven(n: number): boolean {\n    return n == zero ? true : isOdd(n - 1);\n}\n',
                "scripts/odd.ts":
                    'import {isEven, zero} from "./even";\nexport function isOdd(n: number): boolean {\n    return n == zero ? false : isEven(n - 1);\n}\n',
            },
        ),
    ],
    [
        "a cycle read as it starts",
        program('import {both} from "./b";\nexport function onTick(): Action {\n    return bot.walk(both(), 0);\n}\n', {
            "scripts/a.ts": 'import {B} from "./b";\nexport const A = B + 1;\n',
            "scripts/b.ts":
                'import {A} from "./a";\nexport const B = 2;\nexport function both(): number {\n    return A + B;\n}\n',
        }),
    ],
    [
        "a cycle read through a function",
        program('import {both} from "./b";\nexport function onTick(): Action {\n    return bot.walk(both(), 0);\n}\n', {
            "scripts/a.ts": 'import {getB} from "./b";\nexport const A = getB();\n',
            "scripts/b.ts":
                'import {A} from "./a";\nconst B = 2;\nexport function getB(): number {\n    return B;\n}\nexport function both(): number {\n    return A + B;\n}\n',
        }),
    ],
    [
        "configs in a cycle",
        program('import {scriptConfig as other} from "./b";\nexport const scriptConfig = other;\n' + ON_TICK, {
            "scripts/b.ts": 'import {scriptConfig as other} from "./main";\nexport const scriptConfig = other;\n',
        }),
    ],
    [
        "an imported file's errors",
        program('import {east} from "./moves";\nexport function onTick(): Action {\n    return east();\n}\n', {
            "scripts/moves.ts": "export function east(): Action {\n    return bot.walk(;\n}\n",
        }),
    ],
    ["no onTick", program(MOVES)],
    ["onTick not exported", program("function onTick(): Action {\n    return idle();\n}\n")],
];
for (const [name, files] of MODULES) addFiles(`catalogue, modules: ${name}`, files, "scripts/main.ts");

/**
 * JSON laid out to be read and diffed: a value on one line when it fits in 120 columns, else its items or fields one a
 * line, each laid out so.
 */
function layout(v: unknown, indent = ""): string {
    const flat = JSON.stringify(v);
    if (indent.length + flat.length <= 120 || v === null || typeof v !== "object") return flat;
    const inner = `${indent}  `;
    if (Array.isArray(v)) return `[\n${v.map((x) => inner + layout(x, inner)).join(",\n")}\n${indent}]`;
    const fields = Object.entries(v).map(([k, x]) => `${inner}${JSON.stringify(k)}: ${layout(x, inner)}`);
    return `{\n${fields.join(",\n")}\n${indent}}`;
}

let ok = 0;
const entries = [...sources.values()].map(({name, files, entry, run}) => {
    const r = run ? compileModules(files, entry) : compileModule(files, entry);
    const of = {
        name,
        files: Object.fromEntries([...files].map(([p, t]) => [p, t.split("\n")])),
        entry,
        run,
    };
    if (!r.ok)
        return {
            ...of,
            errors: r.errors.map((e) => [e.file, e.at, e.end, e.message]),
        };
    ok++;
    return {...of, ir: JSON.parse(irJson(r.program)) as unknown};
});
writeFileSync(SNAPSHOT, `${layout(entries)}\n`);

rmSync(SEEDS, {recursive: true, force: true});
mkdirSync(SEEDS, {recursive: true});
for (const {files, entry} of sources.values()) {
    // The fuzz target's form: the files, each after a line `//@file <path>`, the entry first; a file alone as it is.
    const seed =
        files.size === 1
            ? (files.get(entry) ?? "")
            : [entry, ...[...files.keys()].filter((p) => p !== entry)]
                  .map((p) => `//@file ${p}\n${files.get(p)}`)
                  .join("");
    const name = createHash("sha256").update(seed).digest("hex").slice(0, 16);
    writeFileSync(new URL(name, SEEDS), seed);
}
console.log(
    `${entries.length} programs (${tapped.length} compiles tapped from the lab's tests), ${ok} of them compiled, in ` +
        `${SNAPSHOT.pathname}; ${readdirSync(SEEDS).length} seeds in ${SEEDS.pathname}`,
);
// lang.test.ts's world keeps Node running.
process.exit(0);
