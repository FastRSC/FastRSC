import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {isDeepStrictEqual} from "node:util";
import {REALMS} from "../lang/api.ts";
import {compile} from "../lang/compiler.ts";
import type {Compiled} from "../lang/ir.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";
import {StartRefused, startOf} from "./start.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const text = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");
const LIBRARY = compiled(text("library.ts"), null);
const TEMPLATES = [
    "woodcutter.ts",
    "powerchopper.ts",
    "miner.ts",
    "oreminer.ts",
    "fighter.ts",
    "shopper.ts",
    "lootrun.ts",
    "fisher.ts",
    "fishcook.ts",
    "stallthief.ts",
    "harvest.ts",
    "processor.ts",
];

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

const configured = (lab: string) =>
    compiled(
        `export const scriptConfig: ScriptConfig = {lab: ${lab}};\nexport function onTick(): Action {\n    return idle();\n}\n`,
        LIBRARY,
    );

void test("each template says where its bot starts and what it has there, the realms' own fields in place of the shared", () => {
    const of = (file: string) => compiled(text(file), LIBRARY).config;
    const differ = new Set(["woodcutter.ts", "miner.ts", "oreminer.ts", "fisher.ts", "fishcook.ts"]);
    for (const file of TEMPLATES) {
        const radium = startOf(of(file), "radium");
        assert.ok(radium.setup.x > 0 && radium.setup.y > 0, file);
        assert.equal(isDeepStrictEqual(startOf(of(file), "kimchi"), radium), !differ.has(file), file);
    }
    const bag = {id: 1263, amount: 1};
    for (const file of ["miner.ts", "fisher.ts", "fishcook.ts"]) {
        assert.deepEqual(startOf(of(file), "radium").setup.bank, [bag], `${file}: a sleeping bag where fatigue is`);
        assert.equal(startOf(of(file), "kimchi").setup.bank, undefined, `${file}: none on Kimchi`);
    }
    assert.deepEqual(startOf(of("oreminer.ts"), "kimchi").setup.bank, [{id: 373, amount: 10}]);
    assert.deepEqual(startOf(of("oreminer.ts"), "radium").setup.bank, [{id: 373, amount: 10}, bag]);
    const woodcutter = {x: 501, y: 456, levels: {8: 30}};
    assert.deepEqual(startOf(of("woodcutter.ts"), "radium"), {
        setup: {...woodcutter, inventory: [{id: 12, amount: 1, w: false}], bank: [bag]},
        quests: [],
        cache: [],
    });
    assert.deepEqual(startOf(of("woodcutter.ts"), "kimchi"), {
        setup: {
            ...woodcutter,
            inventory: [
                {id: 12, amount: 1, w: true},
                {id: 1480, amount: 1, w: false},
            ],
        },
        quests: [],
        cache: [],
    });
});

void test("a realm's fields replace the shared ones on that realm only, and are checked as they are", () => {
    const p = configured(
        "{start: {x: 1, y: 2}, stats: {Attack: 5}, inventory: [{item: ItemId.COINS, amount: 5}], radium: {start: {x: 3, y: 4}}, kimchi: {inventory: [], stats: {Harvesting: 7}}}",
    );
    assert.deepEqual(startOf(p.config, "radium").setup, {
        x: 3,
        y: 4,
        levels: {0: 5},
        inventory: [{id: 10, amount: 5, w: false}],
    });
    assert.deepEqual(startOf(p.config, "kimchi").setup, {x: 1, y: 2, levels: {19: 7}});
    const refused = (lab: string) => {
        const r = compile(
            `export const scriptConfig = {lab: ${lab}};\nexport function onTick(): Action {\n    return idle();\n}\n`,
            LIBRARY,
        );
        return r.ok ? [] : r.errors.map((e) => e.message);
    };
    assert.deepEqual(refused("{start: {x: 1, y: 2}, kimchi: {radium: {}}}"), [
        "scriptConfig.lab.kimchi has no `radium`: its fields are start, stats, inventory, bank, quests, cache.",
    ]);
    assert.deepEqual(refused("{start: {x: 1, y: 2}, kimchi: {stats: {Woodcut: bot.x}}}"), [
        "scriptConfig is written out: numbers, texts, true or false, defs (ItemId.COINS), lists and objects; nothing worked out.",
    ]);
    assert.deepEqual(refused("{start: {x: 1, y: 2}, radium: 1}"), [
        "scriptConfig.lab.radium is an object: {start, stats, inventory, bank, quests, cache}.",
    ]);
    const r = compile(
        "export const scriptConfig = {kimchi: {}};\nexport function onTick(): Action {\n    return idle();\n}\n",
        LIBRARY,
    );
    assert.deepEqual(r.ok ? [] : r.errors.map((e) => e.message), ["scriptConfig has no `kimchi`: its fields are lab."]);
});

void test("a pack's stack is one slot, what does not stack a slot each; a script without a start starts in Lumbridge", () => {
    const p = configured(
        "{start: {x: 1, y: 2}, inventory: [{item: ItemId.COINS, amount: 5}, {item: ItemId.LOBSTER, amount: 2, worn: false}]}",
    );
    assert.deepEqual(startOf(p.config, "radium").setup.inventory, [
        {id: 10, amount: 5, w: false},
        {id: 373, amount: 1, w: false},
        {id: 373, amount: 1, w: false},
    ]);
    const none = compiled("export function onTick(): Action {\n    return idle();\n}\n", LIBRARY);
    assert.equal(none.config, undefined);
    assert.deepEqual(startOf(none.config, "kimchi"), {setup: {x: 120, y: 648}, quests: [], cache: []});
});

void test("Kimchi's items and skills start a bot on Kimchi; on Radium the run is refused, saying which", () => {
    const item = configured("{start: {x: 1, y: 2}, bank: [{item: ItemId.BONECRUSHER, amount: 1}]}");
    assert.deepEqual(startOf(item.config, "kimchi").setup.bank, [{id: 1560, amount: 1}]);
    assert.throws(() => startOf(item.config, "radium"), {
        name: "Error",
        message: "scriptConfig.lab.bank[0].item: Bonecrusher is Kimchi's, and this is Radium.",
    });
    const skill = configured("{start: {x: 1, y: 2}, stats: {Runecraft: 20}}");
    assert.deepEqual(startOf(skill.config, "kimchi").setup.levels, {18: 20});
    assert.throws(() => startOf(skill.config, "radium"), StartRefused);
});

void test("scriptConfig is a literal the compiler reads: anything worked out is an error at its code", () => {
    const refused = (src: string) => {
        const r = compile(`${src}\nexport function onTick(): Action {\n    return idle();\n}\n`, LIBRARY);
        return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
    };
    const literal =
        "scriptConfig is written out: numbers, texts, true or false, defs (ItemId.COINS), lists and objects; nothing worked out.";
    assert.deepEqual(refused("export const scriptConfig: ScriptConfig = {lab: {start: {x: bot.x, y: 2}}};"), [
        `bot.x: ${literal}`,
    ]);
    assert.deepEqual(refused("const x = 1;\nexport const scriptConfig: ScriptConfig = {lab: {start: {x, y: 2}}};"), [
        "x: Name each field: name: value.",
    ]);
    assert.deepEqual(refused("export const scriptConfig: ScriptConfig = {lab: {start: {x: 1 + 1, y: 2}}};"), [
        `1 + 1: ${literal}`,
    ]);
    assert.deepEqual(refused("export const scriptConfig = {lab: {begin: {x: 1, y: 2}}};"), [
        "begin: scriptConfig.lab has no `begin`: its fields are start, stats, inventory, bank, quests, cache, radium, kimchi.",
    ]);
    assert.deepEqual(refused("export let scriptConfig = {};"), [
        "export let scriptConfig = {};: scriptConfig is a const.",
    ]);
    assert.deepEqual(refused("export const scriptConfig = {lab: {start: {x: 1.5, y: 2}}};"), [
        "1.5: scriptConfig's numbers are whole.",
    ]);
    assert.deepEqual(refused("export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\nexport const other = 1;"), [
        "export const other = 1;: A variable is not exported.",
    ]);
    const r = compile("export const scriptConfig = {};", null);
    assert.deepEqual(r.ok ? [] : r.errors.map((e) => e.message), [
        "The library has no scriptConfig: a script's is its own.",
    ]);
});

for (const realm of REALMS) {
    void worldTest(
        `a run starts its bot with the quest stages and cache its scriptConfig gives, on ${realm}`,
        async () => {
            const source = `export const scriptConfig: ScriptConfig = {
    lab: {
        start: {x: 122, y: 647},
        stats: {Attack: 12},
        quests: {"Black knight's fortress": 2},
        cache: {lab_note: 7, lab_flag: true, lab_text: "a b"},
    },
};
export function onTick(): Action {
    return idle();
}
`;
            const s = await LabSession.start(nodeWorldSource(realm), {seed: "7", source}, LIBRARY);
            const c = await s.character();
            assert.ok(c, "the bot's character");
            assert.deepEqual([c.x, c.y], [122, 647]);
            assert.equal(c.skills[0].max, 12);
            assert.equal(c.quests.find((q) => q.id === 0)?.stage, 2);
            assert.deepEqual(
                c.cache.filter((e) => e.key.startsWith("lab_")).sort((a, b) => a.key.localeCompare(b.key)),
                [
                    {key: "lab_flag", type: "boolean", value: "true"},
                    {key: "lab_note", type: "int", value: "7"},
                    {key: "lab_text", type: "string", value: "a b"},
                ],
            );
            await assert.rejects(
                LabSession.start(
                    nodeWorldSource(realm),
                    {seed: "7", source: source.replace("Black knight's fortress", "No such quest")},
                    LIBRARY,
                ),
                {message: "scriptConfig.lab.quests: there is no quest No such quest."},
            );
        },
    );
}
