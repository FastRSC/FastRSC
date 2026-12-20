import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import {formatScript} from "./format.ts";

const FRONTEND = fileURLToPath(new URL("../../../../", import.meta.url));

/** `text` as the repository's Prettier CLI prints it at `file`, a path under web/frontend. */
const cli = (text: string, file: string) =>
    execFileSync(process.execPath, ["node_modules/prettier/bin/prettier.cjs", "--stdin-filepath", file], {
        cwd: FRONTEND,
        input: text,
        encoding: "utf8",
    });

const SCRIPT = "src/lab/bots/scripts/chains.ts";

// Each case: the source, then how a bot script prints it.
const CASES: [string, string][] = [
    [
        "function f() {\n    return heal() ?? flee();\n}\n",
        "function f() {\n    return (\n        heal() ??\n        flee()\n    );\n}\n",
    ],
    [
        "function f() {\n    return heal() ?? getPickaxe() ?? flee() ?? walkTo(75, 544);\n}\n",
        "function f() {\n    return (\n        heal() ??\n        getPickaxe() ??\n        flee() ??\n        walkTo(75, 544)\n    );\n}\n",
    ],
    [
        "function f() {\n    return bot.heal(a ?? b()) ?? flee(c ?? d);\n}\n",
        "function f() {\n    return (\n        bot.heal(a ?? b()) ??\n        flee(c ?? d)\n    );\n}\n",
    ],
    ["function f() {\n    return x ?? flee();\n}\n", "function f() {\n    return x ?? flee();\n}\n"],
    [
        "function f() {\n    return heal() ?? (a() || b());\n}\n",
        "function f() {\n    return heal() ?? (a() || b());\n}\n",
    ],
    ["function f() {\n    return heal() || flee();\n}\n", "function f() {\n    return heal() || flee();\n}\n"],
    ["const c = heal() ?? flee();\n", "const c = heal() ?? flee();\n"],
    ["go(heal() ?? flee());\n", "go(heal() ?? flee());\n"],
];

void test("a bot script's return of a ?? chain of calls is one call a line, however short", async () => {
    const source = CASES.map(([s]) => s).join("\n");
    const printed = CASES.map(([, p]) => p).join("\n");
    assert.equal(cli(source, SCRIPT), printed);
    assert.equal(cli(printed, SCRIPT), printed, "again");
    for (const [s, p] of CASES) {
        assert.equal(await formatScript(s, []), p, s);
        assert.equal(await formatScript(p, []), p, `again: ${s}`);
    }
});

void test("outside the bot scripts a ?? chain is Prettier's", () => {
    const source = "function f() {\n    return heal() ?? getPickaxe() ?? flee();\n}\n";
    assert.equal(cli(source, "src/lab/chains.ts"), source);
});
