// Programs of several files: the compiler's calls for them, and what it takes against what TypeScript takes.
import assert from "node:assert/strict";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {checkModule, compileModules, isRunnable} from "./compiler.ts";

const SCRIPTS = fileURLToPath(new URL("../scripts/", import.meta.url));

const ON_TICK = "export function onTick(): Action {\n    return idle();\n}\n";
const MOVES = "export function east(): Action {\n    return bot.walk(bot.x + 1, 0);\n}\n";
const MAIN = "scripts/main.ts";

/** A program: `main` the entry, scripts/main.ts, with `more` beside it. */
const program = (main: string, more: Record<string, string> = {}) => new Map([[MAIN, main], ...Object.entries(more)]);

void test("a program compiles from its entry; each error names its file", () => {
    const files = program(
        'import {east} from "../lib/moves";\nexport function onTick(): Action {\n    return east();\n}\n',
        {
            "lib/moves.ts": MOVES,
            "lib/unused.ts": "this is not imported",
        },
    );
    const r = compileModules(files, MAIN);
    assert.ok(r.ok);
    assert.deepEqual(r.program.files, [MAIN, "lib/moves.ts"]);
    assert.deepEqual(r.program.sources, [files.get(MAIN), MOVES]);

    const broken = new Map([
        ...files,
        ["lib/moves.ts", "export function east(): Action {\n    return bot.walk(;\n}\n"],
    ]);
    const errors = checkModule(broken, MAIN);
    assert.deepEqual(
        errors.map((e) => [e.file, broken.get(e.file)?.slice(e.at, e.end)]),
        [
            [MAIN, "east"],
            ["lib/moves.ts", ";"],
        ],
    );
    assert.deepEqual(checkModule(files, "lib/moves.ts"), [], "a library file needs no onTick");
    const run = compileModules(files, "lib/moves.ts");
    assert.ok(!run.ok);
    assert.deepEqual(run.errors, [
        {file: "lib/moves.ts", at: 0, end: 0, message: "A bot needs `export function onTick(): Action`."},
    ]);
});

void test("a file is a script when it exports a scriptConfig", () => {
    assert.ok(isRunnable(`export const scriptConfig = {lab: {}};\n${ON_TICK}`));
    assert.ok(isRunnable("/* a */ export const scriptConfig: ScriptConfig = {lab: {}};"));
    assert.ok(!isRunnable(ON_TICK));
    assert.ok(!isRunnable("// export const scriptConfig = {};\nconst s = 'export const scriptConfig';"));
    assert.ok(!isRunnable("export const scriptConfigs = {};"));
});

/** What TypeScript says of a program's files, as bot scripts each a file of a folder. */
function typeErrors(files: Map<string, string>): string[] {
    const root = `${SCRIPTS}link-check/`;
    const inMemory = new Map([...files].map(([p, text]) => [root + p, text]));
    const host = ts.createCompilerHost({});
    const read = host.readFile.bind(host);
    host.readFile = (f) => inMemory.get(f) ?? read(f);
    const exists = host.fileExists.bind(host);
    host.fileExists = (f) => inMemory.has(f) || exists(f);
    const dirExists = host.directoryExists?.bind(host);
    host.directoryExists = (d) => [...inMemory.keys()].some((f) => f.startsWith(`${d}/`)) || (dirExists?.(d) ?? false);
    const options: ts.CompilerOptions = {
        target: ts.ScriptTarget.ES2022,
        noLib: true,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        allowImportingTsExtensions: true,
        paths: {"@fastrsc/library": [`${SCRIPTS}library.ts`]},
        strict: true,
        noEmit: true,
        types: [],
    };
    const p = ts.createProgram([...inMemory.keys(), `${SCRIPTS}bot.d.ts`], options, host);
    return ts.getPreEmitDiagnostics(p).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
}

const compiles = (files: Map<string, string>) => compileModules(files, MAIN).ok;

const LEVEL = {"lib/level.ts": "export let level = 3;\n"};
const SPOT = {
    "lib/spot.ts": "export type Plan = number;\nexport interface Spot {\n    x: number;\n}\nexport const at = 1;\n",
};
const CYCLE = {
    "lib/even.ts":
        'import {isOdd} from "./odd";\nexport function isEven(n: number): boolean {\n    return n == 0 ? true : isOdd(n - 1);\n}\n',
    "lib/odd.ts":
        'import {isEven} from "./even.ts";\nexport function isOdd(n: number): boolean {\n    return n == 0 ? false : isEven(n - 1);\n}\n',
};
const BASE = {"scripts/base.ts": `export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\n${ON_TICK}`};

void test("what one takes the other does: TypeScript, and the compiler where its subset is no narrower", () => {
    const both: [string, Map<string, string>][] = [
        ["a library file", program(`import {east} from "../lib/moves";\n${ON_TICK}`, {"lib/moves.ts": MOVES})],
        ["with .ts", program(`import {east} from "../lib/moves.ts";\n${ON_TICK}`, {"lib/moves.ts": MOVES})],
        [
            "renamed",
            program('import {east as go} from "./moves";\nexport function onTick(): Action {\n    return go();\n}\n', {
                "scripts/moves.ts": MOVES,
            }),
        ],
        [
            "state, read",
            program(
                'import {level} from "../lib/level";\nexport function onTick(): Action {\n    return bot.walk(level, 0);\n}\n',
                LEVEL,
            ),
        ],
        [
            "types and a constant",
            program(
                'import {type Spot, at} from "../lib/spot";\nimport type {Plan} from "../lib/spot";\nconst p: Plan = at;\nlet s: Spot | undefined;\n' +
                    ON_TICK,
                SPOT,
            ),
        ],
        [
            "functions in a cycle",
            program(
                'import {isEven} from "../lib/even";\nexport function onTick(): Action {\n    return isEven(2) ? idle() : done();\n}\n',
                CYCLE,
            ),
        ],
        [
            "a script's config and onTick",
            program(
                'import {onTick as base, scriptConfig as config} from "./base";\nexport const scriptConfig = {lab: {...config.lab, stats: {Woodcut: 30}}};\nexport function onTick(): Action {\n    return base();\n}\n',
                BASE,
            ),
        ],
        ["the library", program(`import {walkNear} from "@fastrsc/library";\n${ON_TICK}`)],
    ];
    for (const [name, files] of both) {
        assert.deepEqual(typeErrors(files), [], `${name}: TypeScript takes it`);
        assert.ok(compiles(files), `${name}: the compiler takes it`);
    }

    const neither: [string, Map<string, string>][] = [
        ["no file", program(`import {east} from "./nope";\n${ON_TICK}`)],
        ["no name", program(`import {west} from "./moves";\n${ON_TICK}`, {"scripts/moves.ts": MOVES})],
        ["a default import", program(`import east from "./moves";\n${ON_TICK}`, {"scripts/moves.ts": MOVES})],
        [
            "state, set",
            program(
                'import {level} from "../lib/level";\nexport function onTick(): Action {\n    level = 1;\n    return idle();\n}\n',
                LEVEL,
            ),
        ],
        [
            "a type as a value",
            program(
                'import {Plan} from "../lib/spot";\nexport function onTick(): Action {\n    return bot.walk(Plan, 0);\n}\n',
                SPOT,
            ),
        ],
        [
            "the same name twice",
            program(`import {east} from "./moves";\nconst east = 1;\n${ON_TICK}`, {"scripts/moves.ts": MOVES}),
        ],
    ];
    for (const [name, files] of neither) {
        assert.notDeepEqual(typeErrors(files), [], `${name}: TypeScript refuses it`);
        assert.ok(!compiles(files), `${name}: the compiler refuses it`);
    }

    // The subset is narrower here, each refusal saying what to write instead.
    const narrower: [string, Map<string, string>][] = [
        [
            "a namespace import",
            program(
                'import * as moves from "./moves";\nexport function onTick(): Action {\n    return moves.east();\n}\n',
                {
                    "scripts/moves.ts": MOVES,
                },
            ),
        ],
        [
            "a cycle read as it starts",
            program(
                'import {A} from "../lib/a";\nexport function onTick(): Action {\n    return bot.walk(A, 0);\n}\n',
                {
                    "lib/a.ts": 'import {B} from "./b";\nexport const A = B + 1;\n',
                    "lib/b.ts":
                        'import {A} from "./a";\nexport const B = 2;\nexport function both(): number {\n    return A + B;\n}\n',
                },
            ),
        ],
        [
            "a script's config read as a value",
            program(
                'import {scriptConfig as config} from "./base";\nexport function onTick(): Action {\n    return bot.walk(config.lab.start.x, 0);\n}\n',
                BASE,
            ),
        ],
    ];
    for (const [name, files] of narrower) {
        assert.deepEqual(typeErrors(files), [], `${name}: TypeScript takes it`);
        assert.ok(!compiles(files), `${name}: the compiler refuses it`);
    }
});

/**
 * A use of number, string and boolean values, each in one file and across two: `decls` at the top of a file, `use` the
 * condition onTick tests. Across, the declarations are lib/kinds.ts's, every name of them imported.
 */
function kinds(decls: string, use: string): [Map<string, string>, Map<string, string>] {
    const tick = `export function onTick(): Action {\n    return ${use} ? idle() : done();\n}\n`;
    const names = [...decls.matchAll(/^(?:function|let|const) (\w+)/gm)].map((m) => m[1]);
    const exported = decls.replace(/^(function|let|const) /gm, "export $1 ");
    return [
        program(`${decls}\n${tick}`),
        program(`import {${names.join(", ")}} from "../lib/kinds";\n${tick}`, {"lib/kinds.ts": exported}),
    ];
}

void test("what TypeScript refuses of numbers, strings and booleans the compiler refuses, in one file or across two", () => {
    const COUNTED = 'let runs = 0;\nfunction counted(): string {\n    runs += 1;\n    return runs + "";\n}\n';
    const INFERRED = 'function counted() {\n    return "1";\n}\n';
    const refusedByBoth: [string, string, string][] = [
        ["a string function compared with a number", COUNTED, "counted() > 0"],
        ["its type inferred", INFERRED, "counted() > 0"],
        ["a string taken from", 'const word = "a";\n', "word - 1 > 0"],
        ["a string multiplied", 'const word = "a";\n', "word * 2 > 0"],
        ["a boolean added to", "const yes = true;\n", "yes + 1 > 0"],
        ["a number and a string equal", "const n = 1;\n", 'n == "1"'],
        ["a boolean fact and a number equal", "const n = 1;\n", "bot.inCombat == n"],
        ["a number fact compared with a string", 'const word = "a";\n', "bot.x > word"],
        ["Math of a string", 'const word = "a";\n', "Math.floor(word) > 0"],
        ["a string argument", "function half(n: number): number {\n    return n / 2;\n}\n", 'half("2") > 0'],
        ["a string returned as a number", 'function half(n: number): number {\n    return "2";\n}\n', "half(2) > 0"],
        [
            "a string set where a number was",
            'let n = 0;\nfunction set(): boolean {\n    n = "1";\n    return true;\n}\n',
            "set()",
        ],
        [
            "a string added to a number variable",
            'let n = 0;\nfunction set(): boolean {\n    n += "1";\n    return true;\n}\n',
            "set()",
        ],
        ["a declared number given a string", 'const n: number = "1";\n', "n > 0"],
        [
            "a switch on a number with a string case",
            'function pick(n: number): boolean {\n    switch (n) {\n        case "1":\n            return true;\n    }\n    return false;\n}\n',
            "pick(1)",
        ],
    ];
    for (const [name, decls, use] of refusedByBoth) {
        for (const [how, files] of [
            ["in one file", kinds(decls, use)[0]],
            ["across two", kinds(decls, use)[1]],
        ] as const) {
            assert.notDeepEqual(typeErrors(files), [], `${name}, ${how}: TypeScript refuses it`);
            const r = compileModules(files, MAIN);
            assert.ok(!r.ok, `${name}, ${how}: the compiler refuses it`);
        }
    }

    // What TypeScript takes and the runtime does not: `-` of a string, `<` of booleans.
    const narrower: [string, string][] = [
        ['const word = "a";\n', "-word > 0"],
        ["const yes = true;\n", "yes < false"],
    ];
    for (const [decls, use] of narrower) {
        for (const files of kinds(decls, use)) {
            assert.deepEqual(typeErrors(files), [], `TypeScript takes ${use}`);
            assert.ok(!compileModules(files, MAIN).ok, `the compiler refuses ${use}`);
        }
    }

    const takenByBoth: [string, string, string][] = [
        ["a string joined with a number", 'const word = "a";\n', 'word + 1 == "a1"'],
        ["strings compared", 'const word = "a";\n', 'word < "b"'],
        ["a number function compared", "function counted(): number {\n    return 1;\n}\n", "counted() > 0"],
        [
            "a number added to a string variable",
            'let s = "a";\nfunction add(): boolean {\n    s += 1;\n    return true;\n}\n',
            "add()",
        ],
        ["a number fact compared with a number", "const n = 1;\n", "bot.x > n"],
        ["Math of a number fact", "const n = 1;\n", "Math.floor(bot.x / n) > 0"],
    ];
    for (const [name, decls, use] of takenByBoth) {
        for (const [how, files] of [
            ["in one file", kinds(decls, use)[0]],
            ["across two", kinds(decls, use)[1]],
        ] as const) {
            assert.deepEqual(typeErrors(files), [], `${name}, ${how}: TypeScript takes it`);
            const r = compileModules(files, MAIN);
            assert.ok(r.ok, `${name}, ${how}: ${r.ok ? "" : r.errors.map((e) => e.message).join("; ")}`);
        }
    }
});

void test("a name a realm has not is an error where it can run on that realm, in one file or across files", () => {
    const AXE = "bot.count(ItemId.DRAGON_WOODCUTTING_AXE) > 0";
    const tick = (body: string, top = "") => `${top}export function onTick(): Action {\n${body}\n}\n`;
    const helper = `export function axe(): boolean {\n    return ${AXE};\n}\n`;
    const withLib = (body: string, top = "") =>
        program(tick(body, `import {axe} from "../lib/axe";\n${top}`), {"lib/axe.ts": helper});
    // [what, the files, compiles]: TypeScript takes each.
    const table: [string, Map<string, string>, boolean][] = [
        ["unguarded", program(tick(`    return ${AXE} ? idle() : done();`)), false],
        [
            "the wrong branch",
            program(
                tick(
                    "    return idle();",
                    `const axes: Items =\n    bot.realm == "radium" ? [ItemId.DRAGON_WOODCUTTING_AXE] : [];\n`,
                ),
            ),
            false,
        ],
        ["the right branch", program(tick(`    return bot.realm == "kimchi" && ${AXE} ? idle() : done();`)), true],
        [
            "after an early exit",
            program(tick(`    if (bot.realm !== "kimchi") return idle();\n    return ${AXE} ? idle() : done();`)),
            true,
        ],
        ["behind ?:", program(tick(`    return bot.realm == "radium" ? idle() : ${AXE} ? idle() : done();`)), true],
        ["behind ||", program(tick(`    return bot.realm != "kimchi" || ${AXE} ? idle() : done();`)), true],
        [
            "in a switch's case",
            program(
                tick(
                    `    switch (bot.realm) {\n        case "kimchi":\n            return ${AXE} ? idle() : done();\n    }\n    return idle();`,
                ),
            ),
            true,
        ],
        [
            "a helper called behind a guard",
            withLib(`    return bot.realm == "kimchi" && axe() ? idle() : done();`),
            true,
        ],
        ["a helper called on both realms", withLib(`    return axe() ? idle() : done();`), false],
        [
            "a helper called on both realms in a script of Kimchi",
            withLib("    return axe() ? idle() : done();", 'export const scriptConfig = {realms: ["kimchi"]};\n'),
            true,
        ],
        [
            "scriptConfig's lab.kimchi",
            program(
                tick(
                    "    return idle();",
                    "export const scriptConfig = {lab: {start: {x: 1, y: 2}, kimchi: {bank: [{item: ItemId.DRAGON_WOODCUTTING_AXE, amount: 1}]}}};\n",
                ),
            ),
            true,
        ],
        [
            "scriptConfig's lab, for both realms",
            program(
                tick(
                    "    return idle();",
                    "export const scriptConfig = {lab: {start: {x: 1, y: 2}, bank: [{item: ItemId.DRAGON_WOODCUTTING_AXE, amount: 1}]}};\n",
                ),
            ),
            false,
        ],
    ];
    for (const [what, files, compiles] of table) {
        assert.deepEqual(typeErrors(files), [], `${what}: TypeScript takes it`);
        const r = compileModules(files, MAIN);
        assert.equal(r.ok, compiles, `${what}: ${r.ok ? "compiles" : r.errors.map((e) => e.message).join("; ")}`);
        if (!r.ok) {
            const [e] = r.errors;
            assert.match(e.message, /^DRAGON_WOODCUTTING_AXE is Kimchi only; .*Radium/, what);
            assert.equal(files.get(e.file)?.slice(e.at, e.end), "ItemId.DRAGON_WOODCUTTING_AXE", what);
        }
    }
});

void test("a library file's realm errors are those of the scripts that import it", () => {
    const helper = "export function axe(): boolean {\n    return bot.count(ItemId.DRAGON_WOODCUTTING_AXE) > 0;\n}\n";
    const user = (config: string) =>
        `import {axe} from "../lib/axe";\nexport const scriptConfig = ${config};\nexport function onTick(): Action {\n    return axe() ? idle() : done();\n}\n`;
    const files = new Map([
        ["scripts/kimchi.ts", user('{realms: ["kimchi"]}')],
        ["scripts/both.ts", user("{}")],
        ["lib/axe.ts", helper],
    ]);
    assert.deepEqual(checkModule(files, "scripts/kimchi.ts"), []);
    assert.deepEqual(
        checkModule(files, "lib/axe.ts").map((e) => e.message),
        [
            "DRAGON_WOODCUTTING_AXE is Kimchi only; scripts/both.ts runs this on Radium (via axe(…) at scripts/both.ts:4).",
        ],
    );
    files.delete("scripts/both.ts");
    assert.deepEqual(checkModule(files, "lib/axe.ts"), [], "imported by a script of Kimchi alone");
});
