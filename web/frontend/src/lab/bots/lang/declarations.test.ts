import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {KIMCHI_SKILLS, SKILLS} from "../gamedata/index.ts";
import {ITEM_ROWS, NPC_ROWS, QUEST_ROWS, SCENERY_ROWS, WALL_ROWS} from "../gamedata/defs.ts";
import {REALMS, type Realm} from "./api.ts";
import {narrowed, packageFile, packageOf, shownText, type Declared} from "./declarations.ts";

const ITEMS = "interface ItemIds {\n    /** Kimchi only: on Radium, using it stops the bot. */\n    readonly X: 1;\n}";

void test("each file is shown in its package's folder, without the references to the others", () => {
    assert.deepEqual(
        ["bot.d.ts", "language.d.ts", "config.d.ts", "defs/items.d.ts", "kimchi.d.ts", "defs/kimchi/items.d.ts"].map(
            packageFile,
        ),
        [
            "@fastrsc/radium/bot.d.ts",
            "@fastrsc/radium/language.d.ts",
            "@fastrsc/radium/config.d.ts",
            "@fastrsc/radium/defs/items.d.ts",
            "@fastrsc/kimchi/kimchi.d.ts",
            "@fastrsc/kimchi/defs/items.d.ts",
        ],
    );
    const bot =
        '// The API.\n\n/// <reference path="./language.d.ts" />\n/// <reference path="./defs/items.d.ts" />\n\nlet b;\n';
    assert.equal(shownText(bot, "kimchi"), "// The API.\n\nlet b;\n");
    assert.equal(shownText(ITEMS, "radium"), narrowed(ITEMS, "radium"));
});

void test("on Radium, what only Kimchi has is struck through; on Kimchi it is as declared", () => {
    const text = ITEMS;
    assert.match(narrowed(text, "radium"), /\/\*\* @deprecated Kimchi only:/);
    assert.equal(narrowed(text, "kimchi"), text);
});

const SCRIPTS = fileURLToPath(new URL("../scripts/", import.meta.url));

/** The API's declaration files, as the lab has them (scriptSources.ts): by their paths in scripts/. */
const FILES: Declared[] = ["bot.d.ts", "language.d.ts", "config.d.ts", "kimchi.d.ts"]
    .concat(
        readdirSync(`${SCRIPTS}defs`)
            .filter((f) => f.endsWith(".d.ts"))
            .map((f) => `defs/${f}`),
    )
    .concat(readdirSync(`${SCRIPTS}defs/kimchi`).map((f) => `defs/kimchi/${f}`))
    .map((path) => ({path, text: readFileSync(SCRIPTS + path, "utf8")}));

/** Each package's files, where the lab's editor has them, and their texts as `realm`'s editor shows them. */
const packages = (realm: Realm) =>
    new Map(FILES.map((f) => [`node_modules/${packageFile(f.path)}`, shownText(f.text, realm)]));

/** TypeScript as the lab's editor runs it on `realm`, with a script of `source` beside both packages. */
function service(realm: Realm, source: string) {
    const files = new Map([...packages(realm), ["scripts/main.ts", source]]);
    const options: ts.CompilerOptions = {target: ts.ScriptTarget.ES2022, noLib: true, strict: true, noEmit: true};
    const host: ts.LanguageServiceHost = {
        getScriptFileNames: () => [...files.keys()],
        getScriptVersion: () => "1",
        getScriptSnapshot: (f) => {
            const text = files.get(f);
            return text === undefined ? undefined : ts.ScriptSnapshot.fromString(text);
        },
        getCurrentDirectory: () => "",
        getCompilationSettings: () => options,
        getDefaultLibFileName: () => "lib.d.ts",
        fileExists: (f) => files.has(f),
        readFile: (f) => files.get(f),
    };
    return ts.createLanguageService(host);
}

const GUARDED = `export function onTick(): Action {
    if (bot.realm == "kimchi" && bot.count(ItemId.DRAGON_WOODCUTTING_AXE) > 0) return idle();
    return bot.count(ItemId.COINS) > 0 && bot.level("Runecraft") > 0 ? idle() : done();
}
`;

void test("a script of both realms that names Kimchi's behind bot.realm type-checks on either", () => {
    for (const realm of REALMS) {
        const ls = service(realm, GUARDED);
        const errors = [
            ...ls.getSyntacticDiagnostics("scripts/main.ts"),
            ...ls.getSemanticDiagnostics("scripts/main.ts"),
        ];
        assert.deepEqual(
            errors.map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n")),
            [],
            realm,
        );
        const deprecated = ls
            .getSuggestionDiagnostics("scripts/main.ts")
            .filter((d) => d.reportsDeprecated)
            .map((d) => GUARDED.slice(d.start, d.start + d.length));
        assert.deepEqual(deprecated, realm === "radium" ? ["DRAGON_WOODCUTTING_AXE"] : [], realm);
    }
});

void test("a name goes to the package that declares it: Kimchi's to @fastrsc/kimchi, the rest to @fastrsc/radium", () => {
    const ls = service("radium", GUARDED);
    const at = (name: string) =>
        (ls.getDefinitionAtPosition("scripts/main.ts", GUARDED.indexOf(name)) ?? []).map((d) => d.fileName);
    assert.deepEqual(at("DRAGON_WOODCUTTING_AXE"), ["node_modules/@fastrsc/kimchi/defs/items.d.ts"]);
    assert.deepEqual(at("COINS"), ["node_modules/@fastrsc/radium/defs/items.d.ts"]);
    assert.deepEqual(at("realm"), ["node_modules/@fastrsc/radium/bot.d.ts"]);
});

const ALIASES = [
    "ItemName",
    "NpcName",
    "SceneryName",
    "WallName",
    "PrayerName",
    "SpellName",
    "QuestName",
    "Skill",
    "KimchiSkill",
];

void test("hovers and errors name the name types, and their completions are both realms' names", () => {
    const source = `${ALIASES.map((a, i) => `declare const v${i}: ${a};`).join("\n")}
const bad: ItemName = "Nope";
const some: ItemName = "";
`;
    const ls = service("radium", source);
    const hover = (at: string) =>
        ts.displayPartsToString(ls.getQuickInfoAtPosition("scripts/main.ts", source.indexOf(at))?.displayParts);
    assert.deepEqual(
        ALIASES.map((_, i) => hover(`v${i}:`)),
        ALIASES.map((a, i) => `const v${i}: ${a}`),
    );
    assert.deepEqual(
        ls.getSemanticDiagnostics("scripts/main.ts").map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n")),
        [`Type '"Nope"' is not assignable to type 'ItemName'.`, `Type '""' is not assignable to type 'ItemName'.`],
    );
    const completions = (
        ls.getCompletionsAtPosition("scripts/main.ts", source.indexOf('""') + 1, {})?.entries ?? []
    ).map((e) => e.name);
    assert.ok(completions.includes("Coins") && completions.includes("Air talisman"), completions.join());
});

void test("no name is declared in both packages: Kimchi's only add to Radium's", () => {
    /** A package's names: each declaration's, and each interface's members as `Interface.member`. */
    const names = (text: string) => {
        const file = ts.createSourceFile("p.d.ts", text, ts.ScriptTarget.ES2022);
        const out: string[] = [];
        for (const s of file.statements) {
            if (ts.isInterfaceDeclaration(s)) {
                for (const m of s.members) if (m.name) out.push(`${s.name.text}.${m.name.getText(file)}`);
            } else if (ts.isTypeAliasDeclaration(s) || ts.isFunctionDeclaration(s)) {
                out.push(s.name?.text ?? "");
            } else if (ts.isVariableStatement(s)) {
                for (const d of s.declarationList.declarations) out.push(d.name.getText(file));
            }
        }
        return out;
    };
    const [radium, kimchi] = REALMS.map((pkg) =>
        FILES.filter((f) => packageOf(f.path) === pkg).flatMap((f) => names(shownText(f.text, "kimchi"))),
    );
    assert.ok(radium.length > 1000 && kimchi.length > 100);
    const both = new Set(radium);
    assert.deepEqual(
        kimchi.filter((n) => both.has(n)),
        [],
    );
    assert.equal(new Set(kimchi).size, kimchi.length, "nothing declared twice in Kimchi's");
});

void test("the names byName takes and the skills are both realms' together", () => {
    const program = ts.createProgram([`${SCRIPTS}bot.d.ts`], {noLib: true, strict: true, noEmit: true});
    const checker = program.getTypeChecker();
    const file = program.getSourceFile(`${SCRIPTS}bot.d.ts`) ?? assert.fail("no API");
    const members = (alias: string) => {
        const s = checker.resolveName(alias, file, ts.SymbolFlags.Type, false) ?? assert.fail(alias);
        const t = checker.getDeclaredTypeOfSymbol(s);
        return (t.isUnion() ? t.types : [t]).map((x) => (x as ts.StringLiteralType).value).sort();
    };
    const named = (rows: readonly (readonly unknown[])[]) =>
        [...new Set(rows.map((r) => r[0] as string))].filter((n) => n.trim() !== "").sort();
    assert.deepEqual(members("ItemName"), named(ITEM_ROWS));
    assert.deepEqual(members("NpcName"), named(NPC_ROWS));
    assert.deepEqual(members("SceneryName"), named(SCENERY_ROWS));
    assert.deepEqual(members("WallName"), named(WALL_ROWS));
    assert.deepEqual(members("QuestName"), QUEST_ROWS.map((r) => r[1]).sort());
    assert.deepEqual(members("Skill"), [...SKILLS, ...KIMCHI_SKILLS].sort());
    assert.deepEqual(members("KimchiSkill"), [...KIMCHI_SKILLS].sort());
});

void test("a lab start's quests are named as the quest list names them, each name's hover saying its stages", () => {
    const source = `export const scriptConfig: ScriptConfig = {
    lab: {
        start: {x: 1, y: 2},
        quests: {"Cook's assistant": 1, "Peeling the Onion": 2},
        radium: {quests: "done"},
        kimchi: {quests: {all: "done", "Cooks assistant": -1}},
    },
};
`;
    for (const realm of REALMS) {
        const ls = service(realm, source);
        const hover = ls.getQuickInfoAtPosition("scripts/main.ts", source.indexOf("Cook's"));
        assert.equal(
            ts.displayPartsToString(hover?.documentation),
            "1 quest point.\n- `0` not started\n- `1` the cook asked for milk, an egg and flour\n- `-1` done",
            realm,
        );
        assert.deepEqual(
            ls
                .getSemanticDiagnostics("scripts/main.ts")
                .map((d) => source.slice(d.start, (d.start ?? 0) + (d.length ?? 0))),
            ['"Cooks assistant"'],
            `${realm}: a name the quest list has not is an error`,
        );
        // On Radium its doc is the strike-through's: the editor shows it as deprecated, saying why.
        const peeling = ls.getQuickInfoAtPosition("scripts/main.ts", source.indexOf("Peeling"));
        const said =
            realm === "radium"
                ? ts.displayPartsToString(peeling?.tags?.find((t) => t.name === "deprecated")?.text)
                : ts.displayPartsToString(peeling?.documentation);
        assert.match(said, /^Kimchi only: Radium has no such quest\. 2 quest points\.\n- `0` not started/, realm);
        const completions = (
            ls.getCompletionsAtPosition("scripts/main.ts", source.indexOf('"Cook') + 1, {})?.entries ?? []
        ).map((e) => e.name);
        assert.ok(completions.includes("Dragon slayer") && completions.includes("Rune mysteries (members)"), realm);
    }
});
