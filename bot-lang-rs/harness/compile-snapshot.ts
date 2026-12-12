// The compiler's snapshot, for bot-lang-rs/compile's test (tests/snapshot.rs): what the compiler gives for each of a
// curated set of sources, the IR or the errors, and the fuzz target's seeds (bot-lang-rs/fuzz), the same sources.
// The compiler is its own reference: a change to what it gives shows up in the snapshot's diff.
//
//   cd web/frontend && node ../../bot-lang-rs/harness/compile-snapshot.ts
//
// It compiles with the lab's compiler.ts, the compiler built for WebAssembly, and the lab's tests boot the world's
// module on the lab's bundle: build those first (`:web:frontend:compilerWasm`, `:web:frontend:worldModule`,
// `:web:frontend:labBundle`). The sources: the library, the lab's scripts and every script the runtime's corpus runs
// (sources.ts); every source the lab's tests compile, taken as they run; and a catalogue reaching every error the
// compiler makes and the TypeScript it reads otherwise than TypeScript's own parser would.

import {createHash} from "node:crypto";
import {mkdirSync, readdirSync, rmSync, writeFileSync} from "node:fs";
import {registerHooks} from "node:module";
import {run} from "node:test";
import {compile} from "../../web/frontend/src/lab/bots/lang/compiler.ts";
import {irJson} from "../../web/frontend/src/lab/bots/lang/export.ts";
import type {Compiled} from "../../web/frontend/src/lab/bots/lang/ir.ts";
import {CLICKER, edgeScripts, LANG, labScripts, source} from "./sources.ts";

const FRONTEND = new URL("../../web/frontend/", import.meta.url);
const COMPILER = new URL("src/lab/bots/lang/compiler.ts", FRONTEND).href;
const SNAPSHOT = new URL("../compile/tests/snapshot.json", import.meta.url);
const SEEDS = new URL("../fuzz/seeds/bot_compile/", import.meta.url);

const LIBRARY = source("library.ts");
const LIB = (() => {
    const r = compile(LIBRARY, null);
    if (!r.ok) throw new Error("the library does not compile");
    return r.program;
})();
const LIB_JSON = irJson(LIB);

/** Each source once, in order: what it is, the text, and whether it is compiled against the library. */
interface Source {
    name: string;
    src: string;
    lib: boolean;
}
const sources = new Map<string, Source>();
/** Sources with lone surrogates aside: the Rust compiler takes UTF-8, as the page hands it over. */
const add = (name: string, src: string, lib = true) => {
    const key = `${lib ? 1 : 0}${src}`;
    if (src.isWellFormed() && !sources.has(key)) sources.set(key, {name, src, lib});
};

add("library.ts", LIBRARY, false);
for (const [name, src] of labScripts()) add(name, src);
add("corpus: clicker", CLICKER);
for (const [name, src] of Object.entries(LANG)) add(`corpus: ${name}`, src);
for (const [name, src] of edgeScripts()) add(`corpus: scripts/${name}.ts`, src);

// The lab's tests, run here with their compiler tapped: every source they compile, with its library. The tap is a
// module of its own (`tap:`), which the tests import in compiler.ts's place.
const tapped: {src: string; library: Compiled | null}[] = [];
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
        const body = `import {compile as compiled} from ${JSON.stringify(COMPILER)};
export function compile(src, library) {
    globalThis.tapped.push({src, library});
    return compiled(src, library);
}`;
        return {format: "module", source: body, shortCircuit: true};
    },
});
const tests = ["lang/lang.test.ts", "lang/export.test.ts", "lang/imports.test.ts", "lang/optional.test.ts"].map(
    (f) => new URL(`src/lab/bots/${f}`, FRONTEND).pathname,
);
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
if (failed > 0) throw new Error(`${failed} of the lab's tests failed`);
if (tapped.length === 0) throw new Error("no source tapped from the lab's tests");
for (const t of tapped) {
    if (t.library != null && irJson(t.library) !== LIB_JSON) throw new Error("a test compiled with another library");
    add("the lab's tests", t.src, t.library != null);
}

// The catalogue: a script per error the compiler makes, and the TypeScript oxc's tree has otherwise than TypeScript's.
const BOT =
    'import {bot, done, idle, list, walk, stop, WARNING, type Action, type DoneType, type Items} from "@fastrsc/bot";\n';
const LIBS = 'import {gather, inventoryFull, lowHP, walkTo} from "@fastrsc/library";\n';
const tick = (body: string, more = "") => `${BOT}${LIBS}${more}\nexport function onTick(): Action {\n${body}\n}\n`;
const fn = (body: string) => tick("return done();", `function f(n: number): Action {\n${body}\n}\n`);

const TOPS = [
    "",
    "export function onTick() { return 1; }",
    'import {walk} from "@fastrsc/bot";\nexport function onTick() { return walk(1, 2); }',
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
    'import "@fastrsc/bot";',
    'import {} from "@fastrsc/bot";',
    'import * as all from "@fastrsc/bot";',
    'import def from "@fastrsc/bot";',
    'import def, {bot as b2} from "@fastrsc/bot";',
    'import {walk as go} from "@fastrsc/bot";',
    'import {walk as walk} from "@fastrsc/bot";',
    'import {"walk" as go} from "@fastrsc/bot";',
    'import {fly} from "@fastrsc/bot";',
    'import {type fly} from "@fastrsc/bot";',
    'import type {bot as b} from "@fastrsc/bot";',
    'import type {walk} from "@fastrsc/bot";',
    'import type {Seen} from "@fastrsc/bot";',
    'import {type Seen, type Npc} from "@fastrsc/bot";',
    'import {Seen} from "@fastrsc/bot";',
    'import {bot} from "@fastrsc/bot";',
    'import {WARNING} from "@fastrsc/bot";',
    'import type {WARNING} from "@fastrsc/bot";',
    'import {type DoneType} from "@fastrsc/bot";',
    'import {fly} from "@fastrsc/library";',
    'import {gather} from "@fastrsc/library";',
    'import {walkTo} from "./library";',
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
    "return walk(1, 2);",
    "walk(1, 2);",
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
    "walkTo(1, 2);",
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
    "(walk(1, 2));",
    "(f(1));",
    "await f(1);",
    "await 1;",
    "f(1) ?? done();",
    "f(...[1]);",
    "walk(...[1, 2]);",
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
    "return bot.act(walk(1, 2));",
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
    "return walk(1);",
    "return walk(1, 2, 3);",
    "return stop('a');",
    "return stop();",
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
    "return [walk(1, 2), idle()];",
    "return f(1) ?? walk(1, 2);",
    "return gather(['Tree']) ?? walkTo(1, 2);",
    "return lowHP() ? idle() : done();",
    "return walkTo(1, 2) ?? f(2);",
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
    "function g(): Action { return f(1) ?? walkTo(1, 2); }",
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
    catalogue.push(`${t}\n${tick("return done();")}`, `${BOT}${t}`, t);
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
    'import {bot, done} from "@fastrsc/bot";\nexport function onTick() { return done(); }',
    "function f() {}\nexport function g() {}",
    "export default function g() {}",
    "export function onTick(): Action { return 1; }",
    "async function g() {}",
    "",
]) {
    add("catalogue, the library", c, false);
    add("catalogue, the library", `${LIBRARY}\n${c}`, false);
}
// Where UTF-16 offsets and UTF-8 offsets part: characters of one, two, three and four bytes before the code.
for (const prefix of ["// é\n", "// 日本\n", "// 😀😀\n", "/* 𐐨 */ ", "﻿", "//  \n"]) {
    for (const s of ["return walk(1);", "return q;", "return [1, , 2];", "let v = 1;\n(v) = 2;", "return '😀' + n;"]) {
        add("catalogue, positions", prefix + tick(`let n = 1;\n${s}`));
    }
}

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
const entries = [...sources.values()].map(({name, src, lib}) => {
    const r = compile(src, lib ? LIB : null);
    const of = {name, lib, src: src.split("\n")};
    if (!r.ok) return {...of, errors: r.errors.map((e) => [e.at, e.end, e.message])};
    ok++;
    return {...of, ir: JSON.parse(irJson(r.program)) as unknown};
});
writeFileSync(SNAPSHOT, `${layout(entries)}\n`);

rmSync(SEEDS, {recursive: true, force: true});
mkdirSync(SEEDS, {recursive: true});
for (const {src} of sources.values()) {
    const name = createHash("sha256").update(src).digest("hex").slice(0, 16);
    writeFileSync(new URL(name, SEEDS), src);
}
console.log(
    `${entries.length} sources (${tapped.length} compiles tapped from the lab's tests), ${ok} of them compiled, in ` +
        `${SNAPSHOT.pathname}; ${readdirSync(SEEDS).length} seeds in ${SEEDS.pathname}`,
);
// lang.test.ts's world keeps Node running.
process.exit(0);
