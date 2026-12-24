import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {isDeepStrictEqual} from "node:util";
import {QUESTS} from "../gamedata/index.ts";
import {QUEST_STAGES} from "../gamedata/quests.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {compileModule, compileModules} from "../lang/compiler.ts";
import type {Compiled} from "../lang/ir.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";
import {StartRefused, startOf} from "./start.ts";

/** A run's one bot, running `script.ts`. */
const BOTS = [{name: "Labbot", entry: "script.ts"}];

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const SCRIPTS = new URL("../scripts/", import.meta.url);
const text = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");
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

function compiled(src: string): Compiled {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

const configured = (lab: string, realms = "") =>
    compiled(
        `export const scriptConfig: ScriptConfig = {${realms}lab: ${lab}};\nexport function onTick(): Action {\n    return idle();\n}\n`,
    );

void test("each template says where its bot starts and what it has there, the realms' own fields in place of the shared", () => {
    const of = (file: string) => compiled(text(file)).config;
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
        const r = alone(
            `export const scriptConfig = {lab: ${lab}};\nexport function onTick(): Action {\n    return idle();\n}\n`,
        );
        return r.ok ? [] : r.errors.map((e) => e.message);
    };
    assert.deepEqual(refused("{start: {x: 1, y: 2}, kimchi: {radium: {}}}"), [
        "scriptConfig.lab.kimchi has no `radium`: its fields are start, stats, inventory, bank, quests, cache.",
    ]);
    assert.deepEqual(refused("{start: {x: 1, y: 2}, kimchi: {stats: {Woodcut: bot.x}}}"), [
        "scriptConfig is written out: numbers, texts, true or false, defs (ItemId.COINS), lists and objects, and another file's scriptConfig; nothing worked out.",
    ]);
    assert.deepEqual(refused("{start: {x: 1, y: 2}, radium: 1}"), [
        "scriptConfig.lab.radium is an object: {start, stats, inventory, bank, quests, cache}.",
    ]);
    const r = alone(
        "export const scriptConfig = {kimchi: {}};\nexport function onTick(): Action {\n    return idle();\n}\n",
    );
    assert.deepEqual(r.ok ? [] : r.errors.map((e) => e.message), [
        "scriptConfig has no `kimchi`: its fields are realms, lab.",
    ]);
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
    const none = compiled("export function onTick(): Action {\n    return idle();\n}\n");
    assert.equal(none.config, undefined);
    assert.deepEqual(startOf(none.config, "kimchi"), {setup: {x: 120, y: 648}, cache: []});
});

void test("Kimchi's items and skills start a bot on Kimchi; on Radium the run is refused, saying which", () => {
    const KIMCHI = 'realms: ["kimchi"], ';
    const item = configured("{start: {x: 1, y: 2}, bank: [{item: ItemId.BONECRUSHER, amount: 1}]}", KIMCHI);
    assert.deepEqual(startOf(item.config, "kimchi").setup.bank, [{id: 1560, amount: 1}]);
    assert.throws(() => startOf(item.config, "radium"), {
        name: "Error",
        message: "scriptConfig.lab.bank[0].item: Bonecrusher is Kimchi's, and this is Radium.",
    });
    const skill = configured("{start: {x: 1, y: 2}, stats: {Runecraft: 20}}", KIMCHI);
    assert.deepEqual(startOf(skill.config, "kimchi").setup.levels, {18: 20});
    assert.throws(() => startOf(skill.config, "radium"), StartRefused);
    // A script of both realms gives them in lab.kimchi alone.
    const both = (lab: string) => {
        const src = `export const scriptConfig = {lab: ${lab}};\nexport function onTick(): Action {\n    return idle();\n}\n`;
        const r = alone(src);
        return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
    };
    assert.deepEqual(both("{start: {x: 1, y: 2}, bank: [{item: ItemId.BONECRUSHER, amount: 1}]}"), [
        "ItemId.BONECRUSHER: BONECRUSHER is Kimchi only; this sets up Radium too: give it in lab.kimchi.",
    ]);
    assert.deepEqual(both("{start: {x: 1, y: 2}, stats: {Runecraft: 20}}"), [
        "Runecraft: Runecraft is Kimchi only; this sets up Radium too: give it in lab.kimchi.",
    ]);
    assert.deepEqual(both("{start: {x: 1, y: 2}, kimchi: {stats: {Runecraft: 20}}}"), []);
});

void test("scriptConfig is a literal the compiler reads: anything worked out is an error at its code", () => {
    const refused = (src: string) => {
        const r = alone(`${src}\nexport function onTick(): Action {\n    return idle();\n}\n`);
        return r.ok ? [] : r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`);
    };
    const literal =
        "scriptConfig is written out: numbers, texts, true or false, defs (ItemId.COINS), lists and objects, and another file's scriptConfig; nothing worked out.";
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
    assert.deepEqual(
        refused("export const scriptConfig = {lab: {start: {x: 1, y: 2}}};\nexport const other = 1;"),
        [],
        "a file exports what it likes beside its scriptConfig",
    );
    assert.ok(
        compileModule(new Map([["base.ts", "export const scriptConfig = {};"]]), "base.ts").ok,
        "a script imported, not run, keeps its scriptConfig",
    );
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
            const s = await LabSession.start(nodeWorldSource(realm), {seed: "7", ...oneFile(source), bots: BOTS});
            const c = await s.character("Labbot");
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
            s.close();
        },
    );
}

void test('quests: "done" is each of the realm\'s quests done; {all: "done", …} then the stages it names', () => {
    const quests = (lab: string, realm: Realm = "radium") => startOf(configured(lab).config, realm).setup.quests;
    const id = (name: string) => QUESTS.find((q) => q.name === name)?.id;
    const radium = Object.fromEntries(QUESTS.filter((q) => !q.kimchiOnly).map((q) => [q.id, -1]));
    const kimchi = Object.fromEntries(QUESTS.map((q) => [q.id, -1]));
    assert.equal(Object.keys(radium).length, 50);
    assert.equal(Object.keys(kimchi).length, 52);
    assert.deepEqual(quests('{start: {x: 1, y: 2}, quests: "done"}'), radium);
    assert.deepEqual(quests('{start: {x: 1, y: 2}, quests: "done"}', "kimchi"), kimchi);
    const mixed = quests(`{start: {x: 1, y: 2}, quests: {all: "done", "Cook's assistant": 1}}`, "kimchi");
    assert.deepEqual(mixed, {...kimchi, [String(id("Cook's assistant"))]: 1});
    assert.deepEqual(quests(`{start: {x: 1, y: 2}, quests: {"Cook's assistant": 1}}`), {
        [String(id("Cook's assistant"))]: 1,
    });
    assert.equal(quests("{start: {x: 1, y: 2}}"), undefined, "no quests, no stages");
    assert.throws(() => quests('{start: {x: 1, y: 2}, quests: "all"}'), {
        message: 'scriptConfig.lab.quests is "done" or an object.',
    });
    assert.throws(() => quests("{start: {x: 1, y: 2}, quests: {all: -1}}"), {
        message: 'scriptConfig.lab.quests.all is "done".',
    });
    assert.throws(() => quests('{start: {x: 1, y: 2}, quests: {"Peeling the Onion": 1}}'), {
        message: "scriptConfig.lab.quests: Peeling the Onion is Kimchi's, and this is Radium.",
    });
    // A quest no realm has is the compiler's error; a configuration that has one anyway is refused as it starts.
    const unknown = compileModule(
        new Map([["script.ts", 'export const scriptConfig: ScriptConfig = {lab: {quests: {"No such quest": 2}}};\n']]),
        "script.ts",
    );
    assert.deepEqual(unknown.ok ? [] : unknown.errors.map((e) => e.message), [
        '"No such quest" is no key of QuestNames: did you mean "Doric\'s quest"?',
    ]);
    assert.throws(() => startOf({lab: {start: {x: 1, y: 2}, quests: {"No such quest": 2}}}, "radium"), {
        message: "scriptConfig.lab.quests: there is no quest No such quest.",
    });
    const cache = (lab: string, realm: Realm = "radium") =>
        startOf(configured(lab).config, realm).cache.map((e) => (e.kind === "cache" ? [e.key, e.type, e.value] : []));
    assert.deepEqual(
        cache(
            '{start: {x: 1, y: 2}, quests: {"Shield of Arrav": -2, "Dragon slayer": 2}, cache: {arrav_gang: 1, a: 2}}',
        ),
        [
            ["arrav_gang", "int", "1"],
            ["read_arrav", "boolean", "true"],
            ["a", "int", "2"],
        ],
        "a done quest's keys, the script's own in their place",
    );
    const done = cache('{start: {x: 1, y: 2}, quests: "done"}');
    assert.deepEqual(
        done.find(([key]) => key === "owns_ship"),
        ["owns_ship", "boolean", "true"],
    );
    assert.equal(
        done.some(([key]) => key === "ogre_makeover_voucher"),
        false,
        "Kimchi's quest's keys on Kimchi only",
    );
    assert.ok(
        cache('{start: {x: 1, y: 2}, quests: "done"}', "kimchi").some(([key]) => key === "ogre_makeover_voucher"),
    );
    assert.deepEqual(quests('{start: {x: 1, y: 2}, quests: {"Peeling the Onion": 1}}', "kimchi"), {
        [String(id("Peeling the Onion"))]: 1,
    });
});

for (const realm of REALMS) {
    void worldTest(`a run starts its bot with every quest done but a stage the table names, on ${realm}`, async () => {
        // A stage the table says the server sets, and what it means.
        const [name, stage] = ["Dragon slayer", 2];
        assert.ok(QUEST_STAGES[name][stage]);
        const source = `export const scriptConfig: ScriptConfig = {
    lab: {start: {x: 122, y: 647}, quests: {all: "done", "${name}": ${String(stage)}}},
};
export function onTick(): Action {
    return idle();
}
`;
        const s = await LabSession.start(nodeWorldSource(realm), {seed: "7", ...oneFile(source), bots: BOTS});
        const c = await s.character("Labbot");
        assert.ok(c, "the bot's character");
        const mine = QUESTS.filter((q) => realm === "kimchi" || !q.kimchiOnly);
        const id = mine.find((q) => q.name === name)?.id;
        assert.deepEqual(
            new Map(c.quests.map((q) => [q.id, q.stage])),
            new Map(mine.map((q) => [q.id, q.id === id ? stage : -1])),
        );
        const points = s
            .quests()
            .filter((q) => q.quest !== id && mine.some((m) => m.id === q.quest))
            .reduce((n, q) => n + q.questPoints, 0);
        assert.ok(points > 100, "the realm's quests give points");
        assert.equal(c.questPoints, points, "the points of the quests done, as a save stores them");
        const keys = new Map(c.cache.map((e) => [e.key, e.value]));
        assert.equal(keys.get("arrav_gang"), "1", "Shield of Arrav done, as a Phoenix");
        assert.equal(keys.has("owns_ship"), false, "Dragon slayer not done");
        s.close();
    });
}

void worldTest(
    "a script reads the experience, quest stages and quest points its scriptConfig starts it with",
    async () => {
        const source = `export const scriptConfig: ScriptConfig = {
    lab: {start: {x: 122, y: 647}, stats: {Attack: 12}, quests: {"Black knight's fortress": 2, "Cook's assistant": -1}},
};
let seen = "";
export function onTick(): Action {
    seen = \`\${bot.xp("Attack")} \${bot.xp("Mining")} \${bot.questStage("Black knight's fortress")} \${bot.questStage("Cook's assistant")} \${bot.questPoints}\`;
    return idle();
}
`;
        const s = await LabSession.start(nodeWorldSource("radium"), {seed: "7", ...oneFile(source), bots: BOTS});
        for (let i = 0; i < 3; i++) await s.step();
        assert.equal(
            s.bot("Labbot")?.state["script.ts#seen"],
            "1584 0 2 -1 1",
            "level 12's experience; stage 2, not done; Cook's assistant done, its quest point",
        );
        s.close();
    },
);
