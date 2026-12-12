import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {compile} from "./compiler.ts";
import {irJson, irOfJson} from "./export.ts";
import type {Compiled} from "./ir.ts";

const source = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

void test("a compiled script's JSON reads back as the program, Infinity and all", () => {
    const lib = compiled(source("library.ts"), null);
    const src = `import {bot, done, idle, type Action} from "@fastrsc/bot";
const far = Infinity;
export function onTick(): Action {
    return bot.x < far ? idle() : done();
}`;
    for (const p of [lib, compiled(source("woodcutter.ts"), lib), compiled(src, lib)]) {
        const json = irJson(p);
        assert.ok(!json.includes(p.source.slice(0, 40)), "without the source");
        assert.deepEqual(irOfJson(json, p.source), p);
    }
    assert.match(irJson(compiled(src, lib)), /"v":\{"num":"Infinity"\}/);
});
