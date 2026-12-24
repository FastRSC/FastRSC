// The public API scripts are written against, every name and its signature: bot.d.ts, config.d.ts, language.d.ts and
// the library's exports, kept in api.txt with the API's version. A change that an old script could mean something
// else under, or not compile under, is breaking: a name gone or changed, or a new field a script's settings must
// have. Each needs a migration (bot-lang-rs/compile/src/migrate.rs) that names it in its `covers`, or, when old
// scripts mean the same under it (a parameter widened), its name in API_COMPATIBLE as the snapshot is written.
// `API=write` writes it; a name added needs nothing more.

import assert from "node:assert/strict";
import {readFileSync, writeFileSync} from "node:fs";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {API_VERSION, MIGRATIONS} from "./compiler.ts";

const SCRIPTS = fileURLToPath(new URL("../scripts/", import.meta.url));
const SNAPSHOT = fileURLToPath(new URL("./api.txt", import.meta.url));
const DECLARATIONS = ["bot.d.ts", "config.d.ts", "language.d.ts"];
/** The declarations of what a script writes, not reads: a field added that it must have breaks it. */
const WRITTEN = "config.d.ts";

/** A name of the API: its key, its signature, and whether a script must write it. */
interface Entry {
    key: string;
    text: string;
    required: boolean;
}

const printer = ts.createPrinter({removeComments: true});
const flat = (s: string) => s.replace(/\s+/g, " ").trim();

function entries(): Entry[] {
    const paths = [...DECLARATIONS, "library.ts"].map((f) => SCRIPTS + f);
    const program = ts.createProgram(paths, {
        target: ts.ScriptTarget.ES2022,
        noLib: true,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        strict: true,
        noEmit: true,
        types: [],
    });
    const checker = program.getTypeChecker();
    const out: Entry[] = [];
    for (const name of DECLARATIONS) {
        const file = program.getSourceFile(SCRIPTS + name) ?? assert.fail(name);
        const print = (n: ts.Node) => flat(printer.printNode(ts.EmitHint.Unspecified, n, file));
        const written = name === WRITTEN;
        for (const s of file.statements) {
            if (ts.isInterfaceDeclaration(s)) {
                const head = flat(
                    print(
                        ts.factory.updateInterfaceDeclaration(
                            s,
                            s.modifiers,
                            s.name,
                            s.typeParameters,
                            s.heritageClauses,
                            [],
                        ),
                    ),
                );
                out.push({key: `interface ${s.name.text}`, text: head, required: false});
                for (const m of s.members) {
                    const member =
                        m.name === undefined
                            ? ts.isCallSignatureDeclaration(m)
                                ? "()"
                                : ts.isConstructSignatureDeclaration(m)
                                  ? "new"
                                  : "[]"
                            : m.name.getText(file);
                    const required = written && !m.questionToken;
                    out.push({key: `${s.name.text}.${member}`, text: print(m), required});
                }
            } else if (ts.isTypeAliasDeclaration(s)) {
                out.push({key: `type ${s.name.text}`, text: print(s), required: false});
            } else if (ts.isVariableStatement(s)) {
                for (const d of s.declarationList.declarations)
                    out.push({key: d.name.getText(file), text: print(d), required: false});
            } else if (ts.isFunctionDeclaration(s) && s.name) {
                out.push({key: s.name.text, text: print(s), required: false});
            } else assert.fail(`${name}: a ${ts.SyntaxKind[s.kind]} the snapshot does not read`);
        }
    }
    const library = program.getSourceFile(`${SCRIPTS}library.ts`) ?? assert.fail("library.ts");
    const exports = checker.getExportsOfModule(checker.getSymbolAtLocation(library) ?? assert.fail("its module"));
    const printLib = (n: ts.Node) => flat(printer.printNode(ts.EmitHint.Unspecified, n, library));
    for (const e of exports) {
        // An interface by its members, as the declarations' are; a name that is a value too is that value besides.
        for (const d of e.declarations ?? [])
            if (ts.isInterfaceDeclaration(d))
                for (const m of d.members)
                    out.push({
                        key: `library.${e.name}.${m.name?.getText(library) ?? "[]"}`,
                        text: printLib(m),
                        required: false,
                    });
        if (!(e.flags & ts.SymbolFlags.Value)) continue;
        const type = checker.getTypeOfSymbol(e);
        const signatures = type.getCallSignatures();
        const texts = signatures.length
            ? signatures.map((s) => checker.signatureToString(s, undefined, ts.TypeFormatFlags.NoTruncation))
            : [checker.typeToString(type, undefined, ts.TypeFormatFlags.NoTruncation)];
        for (const text of texts) out.push({key: `library.${e.name}`, text: flat(text), required: false});
    }
    return out;
}

/** The snapshot as its file has it: a line `version N`, then a line `key<TAB>signature` for each, by key. */
const format = (version: number, es: readonly Entry[]): string =>
    [
        `version ${String(version)}`,
        ...[...es].sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0)).map((e) => `${e.key}\t${e.text}`),
    ].join("\n") + "\n";

function parse(text: string): {version: number; byKey: Map<string, string[]>} {
    const [head = "", ...lines] = text.trimEnd().split("\n");
    const version = Number(/^version (\d+)$/.exec(head)?.[1] ?? assert.fail(`api.txt: ${head}`));
    const byKey = new Map<string, string[]>();
    for (const l of lines) {
        const tab = l.indexOf("\t");
        const key = l.slice(0, tab);
        byKey.set(key, [...(byKey.get(key) ?? []), l.slice(tab + 1)]);
    }
    return {version, byKey};
}

/** The breaking changes from `old` to `now`, each as what changed in its key, less those `covered`. */
function breaking(
    old: ReadonlyMap<string, readonly string[]>,
    now: readonly Entry[],
    covered: ReadonlySet<string>,
): string[] {
    const byKey = new Map<string, Entry[]>();
    for (const e of now) byKey.set(e.key, [...(byKey.get(e.key) ?? []), e]);
    const out: string[] = [];
    for (const [key, texts] of old) {
        if (covered.has(key)) continue;
        const es = byKey.get(key);
        if (!es) out.push(`${key}: gone`);
        else if (es.map((e) => e.text).join("\n") !== texts.join("\n")) out.push(`${key}: changed`);
    }
    for (const [key, es] of byKey)
        if (!old.has(key) && !covered.has(key) && es.some((e) => e.required)) out.push(`${key}: new, and required`);
    return out.sort();
}

void test("the API's names and signatures are those of api.txt, at the API's version", () => {
    const now = entries();
    const text = format(API_VERSION, now);
    let saved = "";
    try {
        saved = readFileSync(SNAPSHOT, "utf8");
    } catch {
        // None yet.
    }
    const old = saved === "" ? {version: API_VERSION, byKey: new Map<string, string[]>()} : parse(saved);
    const covered = new Set([
        ...MIGRATIONS.slice(old.version).flatMap((m) => m.covers),
        ...(process.env.API_COMPATIBLE ?? "").split(",").filter((k) => k !== ""),
    ]);
    // None yet: nothing a script was written against.
    const broken = saved === "" ? [] : breaking(old.byKey, now, covered);
    const why = `breaking without a migration that covers it (bot-lang-rs/compile/src/migrate.rs): ${broken.join("; ")}`;
    if (process.env.API === "write") {
        assert.deepEqual(broken, [], why);
        writeFileSync(SNAPSHOT, text);
        return;
    }
    assert.deepEqual(broken, [], why);
    assert.ok(old.version <= API_VERSION, "api.txt is of a later version than the migrations'");
    assert.equal(saved, text, "the API changed: API=write node --test src/lab/bots/lang/apiSnapshot.test.ts");
});

void test("a name gone, changed, or newly required of a script's settings is breaking; one added is not", () => {
    const e = (key: string, text: string, required = false): Entry => ({key, text, required});
    const old = new Map([
        ["Bot.a", ["readonly a: number;"]],
        ["Bot.b", ["b(): void;"]],
        ["Bot.c", ["readonly c: string;"]],
    ]);
    const now = [e("Bot.a", "readonly a: number;"), e("Bot.c", "c(): string;"), e("Bot.d", "d(): void;")];
    assert.deepEqual(breaking(old, now, new Set()), ["Bot.b: gone", "Bot.c: changed"]);
    assert.deepEqual(breaking(old, now, new Set(["Bot.b", "Bot.c"])), []);
    const config = [...now, e("ScriptConfig.x", "x: number;", true), e("ScriptConfig.y", "y?: number;")];
    assert.deepEqual(breaking(new Map(), config, new Set()), ["ScriptConfig.x: new, and required"]);
});
