import assert from "node:assert/strict";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {defFact} from "../lang/defFacts.ts";
import {defValue, isDef, type Value} from "../lang/value.ts";
import type {DefKind, Realm} from "../lang/api.ts";
import {
    ITEM_CONSTANTS,
    NPC_CONSTANTS,
    PRAYER_CONSTANTS,
    SCENERY_CONSTANTS,
    SPELL_CONSTANTS,
    STOCK,
    WALL_CONSTANTS,
} from "./defs.ts";

const SCRIPTS = fileURLToPath(new URL("../scripts/", import.meta.url));

/** Each kind's constants table and def interface, and its constants as the runtime has them. */
const KINDS: [DefKind, string, string, readonly (readonly [string, number])[], number][] = [
    ["item", "ItemId", "ItemDef", ITEM_CONSTANTS, STOCK.items],
    ["npc", "NpcId", "NpcDef", NPC_CONSTANTS, STOCK.npcs],
    ["scenery", "SceneryId", "SceneryDef", SCENERY_CONSTANTS, STOCK.scenery],
    ["wall", "WallId", "WallDef", WALL_CONSTANTS, STOCK.walls],
    ["prayer", "PrayerId", "PrayerDef", PRAYER_CONSTANTS, Infinity],
    ["spell", "SpellId", "SpellDef", SPELL_CONSTANTS, Infinity],
];

/** The scripts' types, as the lab's editor checks a script: built in, both realms' defs. */
function checked() {
    const probe = `${SCRIPTS}def-types-probe.ts`;
    const source = [
        "export type Defs = [ItemDef, NpcDef, SceneryDef, WallDef, PrayerDef, SpellDef];",
        ...KINDS.map(([, table], i) => `export const t${String(i)} = ${table};`),
    ].join("\n");
    const host = ts.createCompilerHost({});
    const read = host.readFile.bind(host);
    host.readFile = (f) => (f === probe ? source : read(f));
    const exists = host.fileExists.bind(host);
    host.fileExists = (f) => f === probe || exists(f);
    const options: ts.CompilerOptions = {
        target: ts.ScriptTarget.ES2022,
        noLib: true,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        strict: true,
        noEmit: true,
        types: [],
    };
    const program = ts.createProgram([probe, `${SCRIPTS}bot.d.ts`], options, host);
    const diags = ts.getPreEmitDiagnostics(program).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"));
    assert.deepEqual(diags, []);
    const checker = program.getTypeChecker();
    const file = program.getSourceFile(probe);
    if (!file) throw new Error("no probe");
    const alias = file.statements.find(ts.isTypeAliasDeclaration);
    if (!alias) throw new Error("no Defs");
    const defs = checker.getTypeArguments(checker.getTypeAtLocation(alias.type) as ts.TypeReference);
    const tables = file.statements
        .filter(ts.isVariableStatement)
        .map((v) => checker.getTypeAtLocation(v.declarationList.declarations[0].name));
    return {checker, tables, defs};
}

/**
 * A literal type's values, as the runtime would read them: a union's each, a number type NaN, a tuple a list, an item
 * its id.
 */
function valuesOf(checker: ts.TypeChecker, t: ts.Type): unknown[] {
    if (t.isUnion()) return t.types.flatMap((m) => valuesOf(checker, m));
    if (t.isNumberLiteral() || t.isStringLiteral()) return [t.value];
    if (t.flags & ts.TypeFlags.BooleanLiteral)
        return [(t as unknown as {intrinsicName: string}).intrinsicName === "true"];
    if (t.flags & ts.TypeFlags.Number) return [NaN];
    if (checker.isTupleType(t)) return [checker.getTypeArguments(t as ts.TypeReference).map((e) => one(checker, e))];
    const id = t.getProperty("id");
    if (id) return [{def: "item", id: one(checker, checker.getTypeOfSymbol(id))}];
    throw new Error(`not a literal: ${checker.typeToString(t)}`);
}

function one(checker: ts.TypeChecker, t: ts.Type): unknown {
    const [v, ...more] = valuesOf(checker, t);
    if (more.length > 0) throw new Error(`more than one value: ${checker.typeToString(t)}`);
    return v;
}

/** A fact as `valuesOf` reads its type: a def as its kind and id. */
const realValue = (v: Value): unknown => (Array.isArray(v) ? v.map(realValue) : isDef(v) ? {def: v.def, id: v.id} : v);

const key = (v: unknown) =>
    JSON.stringify(v, (_, x: unknown) => (typeof x === "number" && Number.isNaN(x) ? "NaN" : x));

void test("every def's declared values are the runtime's, either realm's, with every field its kind declares", () => {
    const {checker, tables, defs: interfaces} = checked();
    let defs = 0;
    for (const [k, [kind, table, iface, constants, stock]] of KINDS.entries()) {
        const generic = interfaces[k];
        const fields = generic
            .getProperties()
            .map((p) => p.name)
            .filter((n) => !n.startsWith("__@"));
        const props = tables[k].getProperties();
        assert.deepEqual(props.map((p) => p.name).sort(), constants.map(([n]) => n).sort(), table);
        for (const p of props) {
            const type = checker.getTypeOfSymbol(p);
            const declared = type
                .getProperties()
                .map((f) => f.name)
                .filter((n) => !n.startsWith("__@"));
            assert.deepEqual(declared, fields, `${table}.${p.name}'s fields`);
            assert.ok(checker.isTypeAssignableTo(type, generic), `${table}.${p.name} is a ${iface}`);
            const field = (f: string) => {
                const s = type.getProperty(f);
                if (!s) throw new Error(`${table}.${p.name} has no ${f}`);
                return valuesOf(checker, checker.getTypeOfSymbol(s));
            };
            const id = one(checker, checker.getTypeOfSymbol(type.getProperty("id") ?? assert.fail())) as number;
            const realms: Realm[] = id < stock ? ["radium", "kimchi"] : ["kimchi"];
            const doc = ts.displayPartsToString(p.getDocumentationComment(checker));
            assert.equal(
                doc.startsWith("Kimchi only"),
                id >= stock,
                `${table}.${p.name} says whether only Kimchi has it`,
            );
            for (const f of fields) {
                const got = new Set(field(f).map(key));
                const want = new Set(realms.map((r) => key(realValue(defFact(defValue(kind, id), f, r)))));
                // TypeScript writes `number | 1` as number: NaN, which no literal has, stands for any number.
                if (
                    got.size === 1 &&
                    got.has(key(NaN)) &&
                    [...want].every((w) => !Number.isNaN(Number(w)) || w === key(NaN))
                )
                    continue;
                assert.deepEqual([...got].sort(), [...want].sort(), `${table}.${p.name}.${f}`);
            }
            defs += 1;
        }
    }
    assert.ok(defs > 3000, `${String(defs)} defs checked`);
});
