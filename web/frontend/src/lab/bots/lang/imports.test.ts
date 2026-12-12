import assert from "node:assert/strict";
import {test} from "node:test";
import {readdirSync, readFileSync} from "node:fs";
import {formatScript} from "./format.ts";
import {exportsOf, fixImports, importEdit, namesUsed, PRETTIER, type Export, type TextEdit} from "./imports.ts";

const ALL = exportsOf(["walkTo", "have"]);
const ex = (name: string): Export => ALL.find((e) => e.name === name) ?? assert.fail(name);
const apply = (text: string, e: TextEdit | null) =>
    e == null ? text : text.slice(0, e.at) + e.text + text.slice(e.end);

void test("an import is added to its module's line, a type as a type", () => {
    const text = '// Cuts.\n\nimport {bot} from "@fastrsc/bot";\n\nlet x = 0;\n';
    assert.equal(
        apply(text, importEdit(text, ex("walk"))),
        '// Cuts.\n\nimport {bot, walk} from "@fastrsc/bot";\n\nlet x = 0;\n',
    );
    assert.equal(
        apply(text, importEdit(text, ex("Items"))),
        '// Cuts.\n\nimport {bot, type Items} from "@fastrsc/bot";\n\nlet x = 0;\n',
    );
    assert.equal(importEdit(text, ex("bot")), null);
});

void test("a new import line goes after the others, the bot's before the library's", () => {
    const lib = 'import {walkTo} from "@fastrsc/library";\n\nlet x = 0;\n';
    assert.equal(
        apply(lib, importEdit(lib, ex("bot"))),
        'import {bot} from "@fastrsc/bot";\nimport {walkTo} from "@fastrsc/library";\n\nlet x = 0;\n',
    );
    const bot = 'import {bot} from "@fastrsc/bot";\n\nlet x = 0;\n';
    assert.equal(
        apply(bot, importEdit(bot, ex("have"))),
        'import {bot} from "@fastrsc/bot";\nimport {have} from "@fastrsc/library";\n\nlet x = 0;\n',
    );
});

void test("the first import goes after the leading comment", () => {
    const text = "// Cuts.\n// Banks.\n\nlet x = 0;\n";
    assert.equal(
        apply(text, importEdit(text, ex("bot"))),
        '// Cuts.\n// Banks.\n\nimport {bot} from "@fastrsc/bot";\n\nlet x = 0;\n',
    );
    assert.equal(
        apply("let x = 0;\n", importEdit("let x = 0;\n", ex("bot"))),
        'import {bot} from "@fastrsc/bot";\n\nlet x = 0;\n',
    );
});

void test("fixing imports adds what is used, drops what is not, and keeps a name no module exports", () => {
    const text = `// Cuts.

import {bot, idle, type Items} from "@fastrsc/bot";
import {have, nope} from "@fastrsc/library";

const logs: Action = walkTo(1, 2) ?? nope();
`;
    assert.equal(
        fixImports(text, ALL),
        `// Cuts.

import {type Action} from "@fastrsc/bot";
import {nope, walkTo} from "@fastrsc/library";

const logs: Action = walkTo(1, 2) ?? nope();
`,
    );
    assert.equal(
        fixImports("// Cuts.\n\nexport function onTick() {\n    return walk(1, 2);\n}\n", ALL),
        '// Cuts.\n\nimport {walk} from "@fastrsc/bot";\n\nexport function onTick() {\n    return walk(1, 2);\n}\n',
    );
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
    const prettierrc = JSON.parse(
        readFileSync(new URL("../../../../.prettierrc.json", import.meta.url), "utf8"),
    ) as Record<string, unknown>;
    delete prettierrc.overrides;
    assert.deepEqual(PRETTIER, prettierrc, "the repository's settings");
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
