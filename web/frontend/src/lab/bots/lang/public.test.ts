import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {compileModule} from "./compiler.ts";

const SCRIPTS = fileURLToPath(new URL("../scripts/", import.meta.url));
const LIBRARY = `${SCRIPTS}library.ts`;

/** The names the declarations keep for themselves: brands, no script's to use. */
const INTERNAL = new Set(["defKind", "doneType"]);

void test("the library uses only what every script has: built in, public, and nothing imported", () => {
    const source = readFileSync(LIBRARY, "utf8");
    assert.doesNotMatch(source, /^import /m, "the library imports nothing");
    // As a person's folder checks a module of their own: the API built in, the language's library, nothing else.
    const program = ts.createProgram([LIBRARY, `${SCRIPTS}bot.d.ts`], {
        target: ts.ScriptTarget.ES2022,
        noLib: true,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        strict: true,
        noEmit: true,
        types: [],
    });
    const diags = ts.getPreEmitDiagnostics(program).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
    assert.deepEqual(diags, []);
    const checker = program.getTypeChecker();
    const file = program.getSourceFile(LIBRARY) ?? assert.fail("no library");
    const outside: string[] = [];
    const visit = (n: ts.Node) => {
        if (ts.isIdentifier(n)) {
            const s = checker.getSymbolAtLocation(n);
            const at = s?.declarations?.[0]?.getSourceFile().fileName;
            if (at && at !== LIBRARY && (INTERNAL.has(n.text) || !at.startsWith(SCRIPTS))) outside.push(n.text);
        }
        ts.forEachChild(n, visit);
    };
    visit(file);
    assert.deepEqual(outside, [], "names from outside the public declarations");
    // And as the bot compiler takes a library: every name it uses one a script has.
    const r = compileModule(new Map([["library.ts", source]]), "library.ts");
    assert.ok(r.ok, r.ok ? "" : r.errors.map((e) => e.message).join("; "));
});
