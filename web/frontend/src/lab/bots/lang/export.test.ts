import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {compileModule, compileModules} from "./compiler.ts";
import {irJson, irOfJson} from "./export.ts";
import type {Compiled} from "./ir.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const source = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");

function compiled(src: string): Compiled {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

void test("a compiled script's JSON reads back as the program, Infinity and all", () => {
    const lib = ((r) => (r.ok ? r.program : assert.fail("the library compiles")))(
        compileModule(new Map([["library.ts", source("library.ts")]]), "library.ts"),
    );
    const src = `const far = Infinity;
export function onTick(): Action {
    return bot.x < far ? idle() : done();
}`;
    for (const p of [lib, compiled(source("woodcutter.ts")), compiled(src)]) {
        const json = irJson(p);
        assert.ok(!json.includes(p.sources[0].slice(0, 40)), "without the source");
        assert.deepEqual(irOfJson(json, p.sources), p);
    }
    assert.match(irJson(compiled(src)), /"v":\{"num":"Infinity"\}/);
});
