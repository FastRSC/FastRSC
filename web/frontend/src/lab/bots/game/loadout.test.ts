// bot.ensureLoadout and bot.openBank on the lab's world: a trip to the bank that settles each band, a loadout it
// refuses, the bank opened, and the bank's commands refused while it is closed or holds none.
import assert from "node:assert/strict";
import {test} from "node:test";
import {itemId} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {BANK, EAST} from "./ready.ts";
import {LabSession, type LabBot} from "./session.ts";

/** Food kept between 1 and 10, the valuable always banked, the loot banked at any trip. */
const USE = `const loadout: Loadout = {
    items: [
        {item: "Lobster", min: 1, target: 10},
        {item: [ItemId.RUNE_SCIMITAR, ItemId.DRAGON_MEDIUM_HELMET], max: 0},
        {item: [ItemId.BONES, ItemId.COINS], target: 0},
    ],
};
let food = 0;
let valuable = 0;
let loot = 0;
let held = "no";
export function onTick(): Action {
    food = bot.count(ItemId.LOBSTER);
    valuable = bot.count([ItemId.RUNE_SCIMITAR, ItemId.DRAGON_MEDIUM_HELMET]);
    loot = bot.count([ItemId.BONES, ItemId.COINS]);
    held = "no";
    return bot.ensureLoadout(loadout) ?? holds();
}
function holds(): Action {
    held = "held";
    return idle();
}
export const scriptConfig = {lab: {
    start: {x: ${String(EAST.x)}, y: ${String(EAST.y)}},
    inventory: [
        {item: ItemId.LOBSTER, amount: 2},
        {item: ItemId.RUNE_SCIMITAR, amount: 1},
        {item: ItemId.BONES, amount: 3},
        {item: ItemId.COINS, amount: 50},
    ],
    bank: [{item: ItemId.LOBSTER, amount: 20}],
}};
`;

const variable = (b: LabBot, name: string) => b.state[`script.ts#${name}`];

async function started(realm: Realm, name: string, src: string): Promise<{s: LabSession; b: LabBot}> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["script.ts", src]]),
        bots: [{name, entry: "script.ts"}],
    });
    return {s, b: s.bot(name) ?? assert.fail("no bot")};
}

for (const realm of REALMS) {
    void worldTest(`a valuable carried sends the bot to the bank, which settles every band, on ${realm}`, async () => {
        const {s, b} = await started(realm, "Labload", USE);
        for (let i = 0; i < 300 && variable(b, "held") !== "held"; i++) await s.step();
        assert.equal(variable(b, "held"), "held", "the loadout holds");
        assert.equal(variable(b, "food"), "10", "the food topped up to its target");
        assert.equal(variable(b, "valuable"), "0", "the valuable banked");
        assert.equal(variable(b, "loot"), "0", "the loot banked");
        const bank = (await s.character("Labload"))?.bank ?? [];
        const banked = (name: string) => bank.find((i) => i.item === itemId(name))?.amount;
        assert.equal(banked("Lobster"), 12);
        assert.equal(banked("rune Scimitar"), 1);
        assert.equal(banked("Bones"), 3);
        assert.equal(banked("Coins"), 50);
        assert.equal(b.stopped, null);
        s.close();
    });
}

/** Loadouts that are not ones, and what the script stops saying: a name made as it runs is looked up then. */
const REFUSED: [string, RegExp][] = [
    ["{items: [{item: ItemId.BONES, min: 5, target: 2}]}", /Bones's band is not min ≤ target ≤ max\./],
    ['{items: [{item: ItemId.BONES, min: 1}, {item: [ItemId.COINS, "Bones"], min: 0}]}', /Bones is in two bands\./],
    ['{items: [{item: "Bo" + "nez", min: 1}]}', /no item is named "Bonez"\./],
    ["{items: [{item: ItemId.BONES}]}", /Bones's band has no min, target or max\./],
];

for (const [loadout, says] of REFUSED) {
    void worldTest(`the loadout ${loadout} stops the script, saying why`, async () => {
        const src = `export function onTick(): Action {
    return bot.ensureLoadout(${loadout});
}
export const scriptConfig = {lab: {start: {x: ${String(BANK.x)}, y: ${String(BANK.y)}}}};
`;
        const {s, b} = await started("radium", "Labbad", src);
        for (let i = 0; i < 5 && b.stopped === null; i++) await s.step();
        assert.match(b.stopped ?? "", says);
        s.close();
    });
}

void test("a loadout's item named by a literal no item has is the compiler's error, naming the closest", () => {
    const src = `export function onTick(): Action {
    return bot.ensureLoadout({items: [{item: "Bonez", min: 1}]});
}
`;
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    assert.ok(!r.ok, "it compiles");
    assert.deepEqual(
        r.errors.map((e) => [src.slice(e.at, e.end), e.message]),
        [['"Bonez"', '"Bonez" is no ItemName: did you mean "Bones"?']],
    );
});

for (const realm of REALMS) {
    void worldTest(`bot.openBank walks to the nearest bank and opens it, on ${realm}`, async () => {
        const src = `let open = "no";
let x = 0;
let y = 0;
export function onTick(): Action {
    open = bot.bankOpen ? "yes" : "no";
    x = bot.x;
    y = bot.y;
    return bot.openBank() ?? idle();
}
export const scriptConfig = {lab: {start: {x: ${String(EAST.x)}, y: ${String(EAST.y)}}}};
`;
        const {s, b} = await started(realm, "Labopen", src);
        for (let i = 0; i < 300 && variable(b, "open") !== "yes"; i++) await s.step();
        assert.equal(variable(b, "open"), "yes", "the bank open");
        const [x, y] = [Number(variable(b, "x")), Number(variable(b, "y"))];
        assert.ok(x >= 498 && x <= 504 && y >= 447 && y <= 453, `in Seers' bank: (${String(x)}, ${String(y)})`);
        assert.equal(b.stopped, null);
        s.close();
    });
}

/**
 * Starts near Seers' bank, inside it and east of it, whose walk there is free; and one farther, where the call buys a
 * plan (500,000 CPU, api.rs ROUTE_PLAN).
 */
const NEAR_BANK: [{x: number; y: number}, boolean][] = [
    [{x: 503, y: 452}, false],
    [{x: 498, y: 448}, false],
    [EAST, false],
    [{x: 540, y: 470}, true],
];

for (const realm of REALMS) {
    for (const [start, plan] of NEAR_BANK) {
        const what = plan ? "buys a plan" : "buys no plan";
        void worldTest(`bot.openBank from (${String(start.x)}, ${String(start.y)}) ${what}, on ${realm}`, async () => {
            const src = `let open = "no";
let most = 0;
export function onTick(): Action {
    open = bot.bankOpen ? "yes" : "no";
    const before = bot.cpu.used();
    const act = bot.openBank();
    most = Math.max(most, bot.cpu.used() - before);
    return act ?? idle();
}
export const scriptConfig = {lab: {start: {x: ${String(start.x)}, y: ${String(start.y)}}}};
`;
            const {s, b} = await started(realm, "Labnear", src);
            for (let i = 0; i < 120 && variable(b, "open") !== "yes"; i++) await s.step();
            assert.equal(variable(b, "open"), "yes", "the bank open");
            const most = Number(variable(b, "most"));
            assert.equal(most >= 500_000, plan, `the dearest call cost ${String(most)} CPU`);
            assert.equal(b.stopped, null);
            s.close();
        });
    }
}

/** A bank command the bank cannot take, on a realm, and what the bot is warned. */
const REFUSED_COMMANDS: [Realm, string, string][] = [
    ["radium", "bot.withdraw(ItemId.LOBSTER, 1)", "The bank is not open"],
    ["radium", "bot.deposit(ItemId.COINS, 1)", "The bank is not open"],
    ["kimchi", "bot.equipFromBank(ItemId.LOBSTER)", "The bank is not open"],
    ["kimchi", "bot.depositWorn()", "The bank is not open"],
    ["radium", "bot.openBank() ?? bot.withdraw(ItemId.BONES, 1)", "Bones is not banked"],
];

for (const [realm, command, says] of REFUSED_COMMANDS) {
    void worldTest(`${command} on ${realm} sends nothing, warning "${says}"`, async () => {
        const src = `export function onTick(): Action {
    return ${command};
}
export const scriptConfig = {lab: {
    start: {x: ${String(BANK.x)}, y: ${String(BANK.y)}},
    inventory: [{item: ItemId.COINS, amount: 5}],
    bank: [{item: ItemId.LOBSTER, amount: 1}],
}};
`;
        const {s, b} = await started(realm, "Labshut", src);
        const warned = () => b.log.some((l) => !l.server && l.text.includes(says));
        for (let i = 0; i < 60 && !warned(); i++) await s.step();
        assert.ok(warned(), b.log.map((l) => l.text).join("\n"));
        assert.equal(b.stopped, null);
        s.close();
    });
}
