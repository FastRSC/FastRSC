import assert from "node:assert/strict";
import {test} from "node:test";
import {readdirSync, readFileSync} from "node:fs";
import {formatScript} from "./format.ts";
import {exportsOf, fixImports, importEdit, namesUsed, PRETTIER, type Export, type TextEdit} from "./imports.ts";
import {importedFiles} from "./modules.ts";

void test("a script's files are the ones it imports, theirs too, and no others", () => {
    const files = new Map([
        ["a.ts", 'import {b} from "./lib/b";\nimport {go} from "@fastrsc/library";\n'],
        ["lib/b.ts", 'export {c} from "../c.ts";\n'],
        ["c.ts", 'import {a} from "./a";\n'],
        ["d.ts", ""],
    ]);
    assert.deepEqual([...importedFiles(files, "a.ts")].sort(), ["a.ts", "c.ts", "lib/b.ts"]);
    assert.deepEqual([...importedFiles(files, "d.ts")], ["d.ts"]);
});

const ALL = exportsOf(["walkTo", "have"]);
const ex = (name: string): Export => ALL.find((e) => e.name === name) ?? assert.fail(name);
const apply = (text: string, e: TextEdit | null) =>
    e == null ? text : text.slice(0, e.at) + e.text + text.slice(e.end);

void test("a library function is added to the library's import line", () => {
    const text = '// Cuts.\n\nimport {have} from "@fastrsc/library";\n\nlet x = 0;\n';
    assert.equal(
        apply(text, importEdit(text, ex("walkTo"))),
        '// Cuts.\n\nimport {have, walkTo} from "@fastrsc/library";\n\nlet x = 0;\n',
    );
    assert.equal(importEdit(text, ex("have")), null);
});

void test("the first import goes after the leading comment", () => {
    const text = "// Cuts.\n// Banks.\n\nlet x = 0;\n";
    assert.equal(
        apply(text, importEdit(text, ex("have"))),
        '// Cuts.\n// Banks.\n\nimport {have} from "@fastrsc/library";\n\nlet x = 0;\n',
    );
    assert.equal(
        apply("let x = 0;\n", importEdit("let x = 0;\n", ex("have"))),
        'import {have} from "@fastrsc/library";\n\nlet x = 0;\n',
    );
});

void test("fixing imports adds what is used, drops what is not, and keeps a name the library does not export", () => {
    const text = `// Cuts.

import {have, nope} from "@fastrsc/library";

const logs: Action = walkTo(1, 2) ?? nope() ?? bot.walk(1, 2);
`;
    assert.equal(
        fixImports(text, ALL),
        `// Cuts.

import {nope, walkTo} from "@fastrsc/library";

const logs: Action = walkTo(1, 2) ?? nope() ?? bot.walk(1, 2);
`,
    );
    assert.equal(
        fixImports("// Cuts.\n\nexport function onTick() {\n    return have(1, ItemId.LOGS, true);\n}\n", ALL),
        '// Cuts.\n\nimport {have} from "@fastrsc/library";\n\nexport function onTick() {\n    return have(1, ItemId.LOGS, true);\n}\n',
    );
    const plain = "// Cuts.\n\nexport function onTick() {\n    return bot.walk(1, 2);\n}\n";
    assert.equal(fixImports(plain, ALL), plain, "the built-in names are no imports");
});

void test("a name used is one outside comments and strings, not a property, a key or a name declared", () => {
    const code = `// walk
function have() { return {done: 1, x: bot.walk, s: "take", t: \`\${drop(a)} and \${ {b: c}.d }\`}; }
const x = cond ? WARNING : idle; /* deposit */ f(a?: Items);`;
    const used = namesUsed(code);
    for (const n of ["a", "bot", "c", "WARNING", "cond", "drop", "f", "idle", "Items"]) assert.ok(used.has(n), n);
    for (const n of ["walk", "have", "done", "x", "s", "t", "take", "b", "d", "deposit"]) assert.ok(!used.has(n), n);
});

void test("Format leaves every template script as it is", async () => {
    const dir = new URL("../scripts/", import.meta.url);
    const workflows = [...readFileSync(new URL("library.ts", dir), "utf8").matchAll(/export function (\w+)/g)].map(
        (m) => m[1],
    );
    const {overrides, ...prettierrc} = JSON.parse(
        readFileSync(new URL("../../../../.prettierrc.json", import.meta.url), "utf8"),
    ) as {overrides: {files: string; options: Record<string, unknown>}[]};
    const {plugins, ...scripts} = overrides.find((o) => o.files === "src/lab/bots/scripts/**")?.options ?? {};
    assert.deepEqual(PRETTIER, {...prettierrc, ...scripts}, "the repository's settings for the scripts");
    assert.deepEqual(plugins, ["./src/lab/bots/lang/chains.ts"], "the plugin Format passes");
    for (const name of readdirSync(dir).filter(
        (f) => f.endsWith(".ts") && !f.endsWith(".d.ts") && f !== "library.ts",
    )) {
        const text = readFileSync(new URL(name, dir), "utf8");
        assert.equal(await formatScript(text, exportsOf(workflows)), text, name);
    }
});

void test("the quick fix writes a long import again, one name a line, as Prettier does", () => {
    const names = [
        "bankDeposit",
        "eat",
        "gather",
        "have",
        "haveCoins",
        "inventoryFull",
        "lowHP",
        "shopBuy",
        "walkNear",
    ];
    const text = `// Cuts.\n\nimport {\n${names.map((n) => `    ${n},\n`).join("")}} from "@fastrsc/library";\n\nlet x = 0;\n`;
    const all = exportsOf([...names, "walkTo"]);
    const walkTo = all.find((e) => e.name === "walkTo") ?? assert.fail();
    assert.equal(
        apply(text, importEdit(text, walkTo)),
        `// Cuts.\n\nimport {\n${[...names, "walkTo"].map((n) => `    ${n},\n`).join("")}} from "@fastrsc/library";\n\nlet x = 0;\n`,
    );
});
