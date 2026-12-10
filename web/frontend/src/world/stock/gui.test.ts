import assert from "node:assert/strict";
import {test} from "node:test";
import {bankValue, matches} from "./bank.ts";
import {INVENTORY_TAB, MAGIC_TAB, STATS_TAB, StockGui} from "./gui.ts";
import {emptyModel, type Command, type GuiModel, type ItemInfo} from "./model.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    1277: {name: "Bronze 2-handed Sword", stackable: false, command: null, wearable: true, wield: true, basePrice: 80},
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    33: {name: "Air-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 4},
};

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 1277, amount: 1, noted: false, wielded: true},
            {id: 20, amount: 1, noted: false, wielded: false},
        ],
        ...over,
    };
}

/** One frame with the pointer at `x`, `y` and `click` (1 left, 2 right), the commands it sent. */
function frame(gui: StockGui, m: GuiModel, x: number, y: number, click = 0): Command[] {
    const sent: Command[] = [];
    gui.pointer.x = x;
    gui.pointer.y = y;
    gui.click = click;
    gui.draw(new Surface(W, H, stockAssets().fonts), stockAssets(), m, {
        command: (c) => sent.push(c),
        num: String,
    });
    return sent;
}

/** The middle of inventory slot `i`. */
const slot = (i: number): [number, number] => [W - 248 + (i % 5) * 49 + 24, 36 + Math.trunc(i / 5) * 34 + 17];

void test("hovering a tab's icon opens its panel, and leaving the panel's box closes it", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    assert.equal(gui.showUiTab, INVENTORY_TAB);
    frame(gui, m, W - 120, 200);
    assert.equal(gui.showUiTab, INVENTORY_TAB, "inside the inventory's box");
    frame(gui, m, W - 300, 200);
    assert.equal(gui.showUiTab, 0);
    frame(gui, m, W - 20 - 66, 14);
    assert.equal(gui.showUiTab, STATS_TAB);
    frame(gui, m, W - 20 - 99, 14);
    assert.equal(gui.showUiTab, MAGIC_TAB, "another icon, the panel open");
    frame(gui, m, W - 100, 260);
    assert.equal(gui.showUiTab, 0, "below the magic panel's 240");
});

void test("the pointer is the GUI's on the bar and an open panel, and the map's elsewhere", () => {
    const gui = new StockGui();
    const m = model();
    assert.equal(gui.wantsPointer(W, W - 100, 10, m), true);
    assert.equal(gui.wantsPointer(W, W - 100, 100, m), false);
    frame(gui, m, W - 20, 14);
    assert.equal(gui.wantsPointer(W, 10, 400, m), true, "an open panel closes as the pointer leaves");
    assert.equal(gui.wantsPointer(W, 10, 400, model({bank: {items: [], memory: true}})), true);
});

void test("a left click on an item takes its top option, by the client's priorities", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    assert.deepEqual(frame(gui, m, ...slot(1), 1), [{kind: "inv_unequip", slot: 1}]);
    assert.deepEqual(frame(gui, m, ...slot(2), 1), [{kind: "inv_command", slot: 2, command: 0}]);
    assert.deepEqual(frame(gui, m, ...slot(0), 1), [{kind: "inv_use", slot: 0}]);
});

void test("a right click opens the menu, whose line chosen sends its option", () => {
    const gui = new StockGui();
    const m = model();
    frame(gui, m, W - 20, 14);
    const [x, y] = slot(0);
    assert.deepEqual(frame(gui, m, x, y, 2), []);
    assert.equal(gui.anythingOpen(), true);
    // "Choose option", then Use, Drop, Examine, a line each of font 1's height and one.
    assert.deepEqual(frame(gui, m, x, y - 7 + 2 * 15 + 3, 1), [{kind: "inv_drop", slot: 0}]);
});

void test("a duel menu's entry that the client sends nothing for closes the menu and sends nothing", () => {
    const gui = new StockGui();
    const duel = {
        stage: "offer" as const,
        withName: "Zezima",
        theirs: [],
        mine: [],
        rules: [false, false, false, false],
        accepted: false,
        otherAccepted: false,
    };
    const worn = (inventory: GuiModel["inventory"]): GuiModel =>
        model({
            flags: {...emptyModel(() => null).flags, equipmentTab: true},
            equipment: new Map([[4, {id: 1277, amount: 1}]]),
            inventory,
            duel,
        });
    // The duel's equipment toggle, then the first worn item, at the dialog's place on this screen (148, 114).
    frame(gui, worn([]), 148 + 360, 114 + 245, 1);
    const [x, y] = [148 + 217 + 24, 114 + 31 + 16];
    assert.deepEqual(frame(gui, worn([]), x, y, 2), []);
    assert.deepEqual(frame(gui, worn([]), x, y, 1), [], "no unworn copy held");
    assert.equal(gui.menuBox(new Surface(W, H, stockAssets().fonts)), null);
    const copy = [{id: 1277, amount: 1, noted: false, wielded: false}];
    frame(gui, worn(copy), x, y, 2);
    assert.deepEqual(frame(gui, worn(copy), x, y, 1), [{kind: "duel_offer_equipment", index: 0, amount: 1}]);
});

void test("the bank's search matches every word in an item's name, and its value sums base prices", () => {
    assert.equal(matches(ITEMS[33], "rune"), true);
    assert.equal(matches(ITEMS[33], "air  RUNE"), true);
    assert.equal(matches(ITEMS[33], "fire rune"), false);
    assert.equal(matches(ITEMS[10], ""), true);
    assert.equal(
        bankValue(model(), [
            {id: 10, amount: 500},
            {id: 33, amount: 25},
            {id: 999, amount: 3},
        ]),
        600,
    );
});
