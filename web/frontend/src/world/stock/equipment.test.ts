import assert from "node:assert/strict";
import {test} from "node:test";
import {EquipmentInventory, inventoryTabCloses} from "./equipment.ts";
import {AUTHENTIC_FLAGS, emptyModel, type Command, type GuiModel, type ItemInfo, type MenuEntry} from "./model.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;
const LEFT = W - 248;

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    81: {name: "Bronze Longsword", stackable: false, command: null, wearable: true, wield: true, basePrice: 68},
    11: {name: "Bronze Arrows", stackable: true, command: null, wearable: true, wield: true, basePrice: 1},
    597: {
        name: "Charged Dragonstone Amulet",
        stackable: false,
        command: "Rub,Empty",
        wearable: true,
        wield: false,
        basePrice: 1,
    },
};

function model(): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null, {...AUTHENTIC_FLAGS, equipmentTab: true, customBanks: true}),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 81, amount: 1, noted: false, wielded: false},
        ],
        equipment: new Map([
            [4, {id: 81, amount: 1}],
            [9, {id: 11, amount: 250}],
        ]),
        equipmentStats: [3, 5, 4, 0, 0],
    };
}

/** One frame with the pointer at `x`, `y` and `click`: the commands sent, and the menu entries added. */
function frame(panel: EquipmentInventory, m: GuiModel, x: number, y: number, click = 0) {
    const sent: Command[] = [];
    const entries: MenuEntry[] = [];
    const f: Frame = {
        s: new Surface(W, H, stockAssets().fonts),
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: String},
        pointer: {x, y, down: 0},
        click,
        menu: (label, actor, priority, command) => entries.push({label, actor, priority, command}),
    };
    panel.draw(f);
    return {sent, entries, click: f.click};
}

/** The middle of paper-doll slot `slot` (mudclient.java:87-88). */
function dollSlot(slot: number): [number, number] {
    const xs = [98, 98, 98, 153, 43, 43, 98, 98, 43, 153, 153];
    const ys = [5, 85, 125, 85, 85, 165, 165, 45, 45, 45, 165];
    return [LEFT + xs[slot] + 24, 36 + ys[slot] + 16];
}

void test("both tabs draw, and the toggle under them switches", () => {
    const panel = new EquipmentInventory();
    const m = model();
    assert.equal(frame(panel, m, LEFT + 60, 250, 1).click, 0);
    assert.equal(panel.tabEquipmentIndex, 1);
    frame(panel, m, LEFT + 60, 250, 1);
    assert.equal(panel.tabEquipmentIndex, 1, "the shown tab's half does nothing");
    frame(panel, m, LEFT + 180, 250, 1);
    assert.equal(panel.tabEquipmentIndex, 0);
});

void test("the inventory tab's slot under the pointer adds the client's entries; wielded items are not in it", () => {
    const panel = new EquipmentInventory();
    const {entries} = frame(panel, model(), LEFT + 49 + 24, 36 + 17);
    assert.deepEqual(
        entries.map((e) => [e.label, e.priority]),
        [
            ["Wield", 630],
            ["Use", 650],
            ["Drop", 660],
            ["Examine", 3600],
        ],
    );
    assert.deepEqual(entries[0].command, {kind: "inv_equip", slot: 1});
});

void test("a left click on a worn item removes it; a right click adds Remove, its commands, Use, Drop, Examine", () => {
    const panel = new EquipmentInventory();
    panel.tabEquipmentIndex = 1;
    const m = model();
    assert.deepEqual(frame(panel, m, ...dollSlot(4), 1).sent, [{kind: "equipment_remove", slot: 4}]);
    assert.deepEqual(frame(panel, m, ...dollSlot(0), 1).sent, [], "an empty slot");
    const {entries, sent} = frame(panel, m, ...dollSlot(9), 2);
    assert.deepEqual(sent, []);
    const actor = "@lre@Bronze Arrows";
    assert.deepEqual(entries, [
        {label: "Remove", actor, priority: 619, command: {kind: "equipment_remove", slot: 9}},
        {label: "Use", actor, priority: 651, command: {kind: "equipment_use", slot: 9}},
        {label: "Drop", actor, priority: 663, command: {kind: "equipment_drop", slot: 9}},
        {label: "Examine", actor, priority: 3600, command: {kind: "inv_examine", id: 11, noted: false}},
    ]);
    assert.deepEqual(frame(panel, m, ...dollSlot(9)).entries, [], "no click, no entries");
    m.equipment.set(3, {id: 597, amount: 1});
    assert.deepEqual(
        frame(panel, m, ...dollSlot(3), 2).entries.map((e) => [e.label, e.priority, e.command]),
        [
            ["Remove", 619, {kind: "equipment_remove", slot: 3}],
            ["Rub", 642, {kind: "equipment_command", slot: 3, command: 0}],
            ["Empty", 642, {kind: "equipment_command", slot: 3, command: 1}],
            ["Use", 651, {kind: "equipment_use", slot: 3}],
            ["Drop", 663, {kind: "equipment_drop", slot: 3}],
            ["Examine", 3600, {kind: "inv_examine", id: 597, noted: false}],
        ],
        "a worn item's commands in the client's order",
    );
});

void test("the panel closes below 90 + 6 × 34 with the equipment tab, below 36 + 6 × 34 without", () => {
    assert.equal(inventoryTabCloses(W, LEFT, 294, true), false);
    assert.equal(inventoryTabCloses(W, LEFT, 295, true), true);
    assert.equal(inventoryTabCloses(W, LEFT - 1, 100, true), true);
    assert.equal(inventoryTabCloses(W, LEFT, 240, false), false);
    assert.equal(inventoryTabCloses(W, LEFT, 241, false), true);
});
