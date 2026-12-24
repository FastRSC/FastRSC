// What the page draws of a bot from its engine's report (drawn.ts): the game windows it has open, what it holds, and the
// world round it.
import assert from "node:assert/strict";
import {test} from "node:test";
import {drawnWorld, heldOf, screensOf} from "./drawn.ts";
import type {Report} from "./engine.ts";

/** A report of a bot in the world with nothing open, `over` it. */
const report = (over: Partial<Report> = {}): Report => ({
    name: "Labbot",
    life: "running",
    gone: null,
    refused: null,
    open: true,
    inWorld: true,
    stopped: false,
    fault: null,
    index: 3,
    at: [120, 648],
    walking: false,
    levels: [],
    fatigue: 0,
    sleeping: false,
    inventory: [],
    worn: [],
    bankOpen: false,
    bank: [],
    shop: null,
    menu: null,
    trade: null,
    lines: [],
    turn: null,
    saved: 0,
    out: false,
    why: null,
    work: 0,
    taken: 0,
    over: false,
    view: null,
    hints: [],
    ...over,
});

void test("a bot with nothing open shows no window", () => {
    assert.equal(screensOf(report()), null);
});

void test("the open bank shows its stacks in their slots, the pack beside it", () => {
    const s = screensOf(
        report({
            bankOpen: true,
            bank: [
                [10, 500],
                [1, 1],
            ],
            inventory: [
                [4, 1, 1],
                [10, 3, 2],
            ],
        }),
    );
    assert.ok(s?.windows.bank);
    assert.deepEqual(s.bank, [
        {slot: 0, id: 10, amount: 500},
        {slot: 1, id: 1, amount: 1},
    ]);
    assert.deepEqual(s.pack, [
        {slot: 0, id: 4, amount: 1, equipped: true, noted: false},
        {slot: 1, id: 10, amount: 3, equipped: false, noted: true},
    ]);
});

void test("the open shop keeps its stock's order and its prices' terms", () => {
    const shop = screensOf(
        report({
            shop: {
                general: true,
                sell: 40,
                buy: 130,
                sensitivity: 1,
                items: [
                    [135, 2, 3],
                    [1, 0, 1],
                ],
            },
        }),
    )?.windows.shop;
    assert.deepEqual(shop, {
        general: true,
        sellModifier: 40,
        buyModifier: 130,
        sensitivity: 1,
        items: [
            {id: 135, amount: 2, base: 3},
            {id: 1, amount: 0, base: 1},
        ],
    });
});

void test("the dialogue's options show alone; an empty list shows none", () => {
    assert.deepEqual(screensOf(report({menu: ["Yes please", "No thanks"]}))?.windows, {
        menu: ["Yes please", "No thanks"],
    });
    assert.equal(screensOf(report({menu: []})), null);
});

void test("a trade names its partner from the view, each side's offer in order, the confirm screen once it shows", () => {
    const players: NonNullable<Report["view"]>["players"] = [[7, "Rival", 121, 648, 2, 10, 10, 3, 0, null, 0]];
    const trade = (confirm: string | null) =>
        screensOf(
            report({
                view: {npcs: [], players, ground: []},
                trade: {
                    with: 7,
                    confirm,
                    theirs: [[10, 5, false]],
                    ours: [[4, 1, true]],
                    accepted: false,
                    theyAccepted: true,
                },
            }),
        )?.windows.trade;
    assert.deepEqual(trade(null), {
        partner: "Rival",
        mine: [{id: 4, amount: 1, noted: true}],
        theirs: [{id: 10, amount: 5, noted: false}],
        accepted: false,
        theyAccepted: true,
        confirm: false,
    });
    assert.equal(trade("Rival")?.confirm, true);
});

void test("what the bot holds: its pack, and its equipment tab's items only on a world with one", () => {
    const r = report({
        inventory: [
            [4, 1, 1],
            [10, 3, 2],
        ],
        worn: [[4, 1314, 1]],
    });
    assert.deepEqual(heldOf(r, false), {
        inventory: [
            {id: 4, amount: 1, wielded: true},
            {id: 10, amount: 3, wielded: false},
        ],
        equipment: null,
    });
    assert.deepEqual(heldOf(r, true).equipment, [{slot: 4, id: 1314, amount: 1}]);
    assert.deepEqual(heldOf(null, true), {inventory: [], equipment: []});
});

void test("the world drawn: the bot's view, its own player marked, and the places changed since the boot", () => {
    const w = drawnWorld(
        report({
            view: {
                npcs: [[5, 3, 122, 650, 9, 4, 7, 2, "Hi"]],
                players: [
                    [3, "Labbot", 120, 648, 0, 10, 10, 3, 0, null, 0],
                    [7, "Rival", 121, 648, 2, 10, 10, 255, 0, null, 0],
                ],
                ground: [[119, 647, 10, 25, 0]],
            },
        }),
        [
            [0, 118, 646, 0, 1 * 8 + 2],
            [1, 117, 646, 1, -1],
        ],
        40,
        "radium",
        new Set(),
        new Map([[3, {appearance: "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0", worn: "4:70:1"}]]),
    );
    assert.equal(w.tick, 40);
    assert.deepEqual(
        w.players.map((p) => [p.appearance, p.worn]),
        [
            ["1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0", "4:70:1"],
            [null, null],
        ],
        "each player's look as the world gives it",
    );
    assert.deepEqual(
        w.players.map((p) => [p.name, p.sees, p.combatLvl]),
        [
            ["Labbot", true, 3],
            ["Rival", false, null],
        ],
    );
    const [npc] = w.npcs;
    assert.deepEqual(
        [npc.serverIndex, npc.id, npc.x, npc.z, npc.inCombat, npc.hp, npc.maxHp, npc.dmg, npc.msg],
        [5, 3, 122, 650, true, 4, 7, 2, "Hi"],
    );
    assert.deepEqual(
        w.groundItems.map((g) => [g.id, g.x, g.z, g.amount]),
        [[10, 119, 647, 25]],
    );
    assert.deepEqual(
        w.objects.map((o) => [o.id, o.x, o.z, o.dir]),
        [[1, 118, 646, 2]],
        "scenery: its id and direction",
    );
    assert.deepEqual(
        w.wallObjects.map((o) => [o.id, o.x, o.z]),
        [[-1, 117, 646]],
        "a boundary gone",
    );
});
