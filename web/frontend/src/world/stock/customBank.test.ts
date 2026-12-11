import assert from "node:assert/strict";
import {test} from "node:test";
import type {BankUi} from "./bank.ts";
import {customBankOrigin, drawCustomBankScreen} from "./customBank.ts";
import {
    AMOUNT_X,
    AUTHENTIC_FLAGS,
    emptyModel,
    type BankItem,
    type Command,
    type GuiModel,
    type ItemInfo,
} from "./model.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;
const FLAGS = {...AUTHENTIC_FLAGS, customBanks: true, equipmentTab: true, bankNotes: true};

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    81: {name: "Bronze Longsword", stackable: false, command: null, wearable: true, wield: true, basePrice: 68},
    517: {name: "Iron ore certificate", stackable: true, command: null, wearable: false, wield: false, basePrice: 10},
};

function model(items: BankItem[], memory = false): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null, FLAGS),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
        ],
        bank: {items, memory},
    };
}

function newUi(): BankUi {
    return {pointer: {x: -1, y: -1}, click: 0, bankPage: 0, bankSelected: -1, bankSearch: "", bankSearchFocused: false};
}

/**
 * One frame with the pointer at `x`, `y`, `click` (1 left, 2 right) and `down` (1 the left button held): the commands it
 * sent, and the surface.
 */
function frame(ui: BankUi, m: GuiModel, x: number, y: number, click = 0, down = 0): {sent: Command[]; s: Surface} {
    const sent: Command[] = [];
    const pointer = {x, y, down};
    ui.pointer = pointer;
    ui.click = click;
    const s = new Surface(W, H, stockAssets().fonts);
    if (m.bank === null) throw new Error("no bank");
    drawCustomBankScreen(s, stockAssets(), m, m.bank, ui, {command: (c) => sent.push(c), num: String});
    return {sent, s};
}

const {x: X, y: Y} = customBankOrigin(new Surface(W, H, []));
/** The middle of bank slot `i` of the shown page. */
const bankSlot = (i: number): [number, number] => [X + 6 + (i % 10) * 49 + 24, Y + 57 + Math.trunc(i / 10) * 34 + 17];
/** The middle of inventory slot `i`. */
const invSlot = (i: number): [number, number] => [X + 6 + (i % 10) * 49 + 24, Y + 225 + Math.trunc(i / 10) * 34 + 17];

const BANK: BankItem[] = [
    {id: 10, amount: 500},
    {id: 20, amount: 3},
    {id: 81, amount: 1},
];

void test("the screen draws in its default state and in the bank memory", () => {
    for (const memory of [false, true]) {
        const ui = newUi();
        const m = model(BANK, memory);
        assert.deepEqual(frame(ui, m, ...bankSlot(0)).sent, []);
        assert.deepEqual(frame(ui, m, ...invSlot(0)).sent, []);
        assert.deepEqual(frame(ui, m, X + 100, Y + 210).sent, []);
    }
});

void test("a left click withdraws one of a bank item and deposits one of an inventory item", () => {
    const ui = newUi();
    const m = model(BANK);
    assert.deepEqual(frame(ui, m, ...bankSlot(1), 1).sent, [{kind: "bank_withdraw", id: 20, amount: 1, noted: false}]);
    assert.deepEqual(frame(ui, m, ...invSlot(0), 1).sent, [{kind: "bank_deposit", id: 10, amount: 1, uncert: false}]);
    assert.deepEqual(frame(ui, m, ...invSlot(5), 1).sent, [], "an empty slot");
});

void test("the right-click menus withdraw and deposit the amounts their lines name, capped at what there is", () => {
    const ui = newUi();
    const m = model(BANK);
    const [bx, by] = bankSlot(1);
    assert.deepEqual(frame(ui, m, bx, by, 2).sent, []);
    // Name, then Withdraw-1, Withdraw-5, …, a line of 14 px each from 20 px down.
    const withdraw5 = frame(ui, m, bx + 5, by + 20 + 14 + 7, 1).sent;
    assert.deepEqual(withdraw5, [{kind: "bank_withdraw", id: 20, amount: 3, noted: false}]);
    const [ix, iy] = invSlot(1);
    assert.deepEqual(frame(ui, m, ix, iy, 2).sent, []);
    // Deposit-1 to Deposit-All, the sixth line, from 15 px down.
    const depositAll = frame(ui, m, ix + 5, iy + 15 + 5 * 14 + 7, 1).sent;
    assert.deepEqual(depositAll, [{kind: "bank_deposit", id: 20, amount: 2, uncert: false}]);
});

void test("Withdraw-X and Deposit-X send the prompt's amount", () => {
    const ui = newUi();
    const m = model(BANK);
    const [bx, by] = bankSlot(1);
    frame(ui, m, bx, by, 2);
    const withdrawX = frame(ui, m, bx + 5, by + 20 + 4 * 14 + 7, 1).sent;
    assert.deepEqual(withdrawX, [{kind: "bank_withdraw", id: 20, amount: AMOUNT_X, noted: false}]);
    const [ix, iy] = invSlot(1);
    frame(ui, m, ix, iy, 2);
    const depositX = frame(ui, m, ix + 5, iy + 15 + 4 * 14 + 7, 1).sent;
    assert.deepEqual(depositX, [{kind: "bank_deposit", id: 20, amount: AMOUNT_X, uncert: false}]);
});

void test("the prompt's last withdrawal is offered again, All then before All-But-1", () => {
    const ui = {...newUi(), lastXAmount: 7};
    const m = model(BANK);
    const [bx, by] = bankSlot(0);
    const line = (i: number): Command[] => {
        frame(ui, m, bx, by, 2);
        return frame(ui, m, bx + 5, by + 20 + i * 14 + 7, 1).sent;
    };
    assert.deepEqual(line(4), [{kind: "bank_withdraw", id: 10, amount: 7, noted: false}]);
    assert.deepEqual(line(5), [{kind: "bank_withdraw", id: 10, amount: AMOUNT_X, noted: false}]);
    assert.deepEqual(line(6), [{kind: "bank_withdraw", id: 10, amount: 500, noted: false}]);
    assert.deepEqual(line(7), [{kind: "bank_withdraw", id: 10, amount: 499, noted: false}]);
    ui.lastXAmount = 10;
    assert.deepEqual(
        line(4),
        [{kind: "bank_withdraw", id: 10, amount: AMOUNT_X, noted: false}],
        "one of the menu's own",
    );
});

void test("Withdraw as Certificate withdraws noted, where the realm sends the byte; Item withdraws items", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, X + 460, Y + 213, 1);
    assert.deepEqual(frame(ui, m, ...bankSlot(1), 1).sent, [{kind: "bank_withdraw", id: 20, amount: 1, noted: true}]);
    const plain = model(BANK);
    plain.flags = {...FLAGS, bankNotes: false};
    assert.deepEqual(frame(ui, plain, ...bankSlot(1), 1).sent, [
        {kind: "bank_withdraw", id: 20, amount: 1, noted: false},
    ]);
    frame(ui, m, X + 380, Y + 213, 1);
    assert.deepEqual(frame(ui, m, ...bankSlot(1), 1).sent, [{kind: "bank_withdraw", id: 20, amount: 1, noted: false}]);
});

void test("a certificate's menu adds Uncert+Deposit-X and Uncert+Deposit-All", () => {
    const ui = newUi();
    const m = model(BANK);
    m.inventory = [...m.inventory, {id: 517, amount: 7, noted: false, wielded: false}];
    const [ix, iy] = invSlot(3);
    frame(ui, m, ix, iy, 2);
    const uncertX = frame(ui, m, ix + 5, iy + 15 + 6 * 14 + 7, 1).sent;
    assert.deepEqual(uncertX, [{kind: "bank_deposit", id: 517, amount: AMOUNT_X, uncert: true}]);
    frame(ui, m, ix, iy, 2);
    const uncertAll = frame(ui, m, ix + 5, iy + 15 + 7 * 14 + 7, 1).sent;
    assert.deepEqual(uncertAll, [{kind: "bank_deposit", id: 517, amount: 7, uncert: true}]);
    frame(ui, m, ix, iy, 2);
    const all = frame(ui, m, ix + 5, iy + 15 + 5 * 14 + 7, 1).sent;
    assert.deepEqual(all, [{kind: "bank_deposit", id: 517, amount: 7, uncert: false}]);
});

void test("a wieldable item's menu starts with Wield, which wields it from the bank", () => {
    const ui = newUi();
    const m = model(BANK);
    const [bx, by] = bankSlot(2);
    frame(ui, m, bx, by, 2);
    assert.deepEqual(frame(ui, m, bx + 5, by + 20 + 7, 1).sent, [{kind: "bank_wield", index: 2}]);
    frame(ui, m, bx, by, 2);
    const withdraw1 = frame(ui, m, bx + 5, by + 20 + 14 + 7, 1).sent;
    assert.deepEqual(withdraw1, [{kind: "bank_withdraw", id: 81, amount: 1, noted: false}]);
});

void test("Deposit All empties the inventory, or in equipment mode the equipment", () => {
    const ui = newUi();
    const m = model(BANK);
    assert.deepEqual(frame(ui, m, X + 40, Y + 213, 1).sent, [{kind: "bank_deposit_all", from: "inventory"}]);
    frame(ui, m, X + 136, Y + 210, 1);
    assert.deepEqual(frame(ui, m, X + 40, Y + 213, 1).sent, [{kind: "bank_deposit_all", from: "equipment"}]);
});

void test("equipment mode: a click wields a bank item, and a worn item's click or menu unequips it to the bank", () => {
    const ui = newUi();
    const m = model(BANK);
    m.equipment = new Map([[4, {id: 81, amount: 1}]]);
    frame(ui, m, X + 136, Y + 210, 1);
    assert.deepEqual(frame(ui, m, ...bankSlot(2), 1).sent, [{kind: "bank_wield", index: 2}]);
    // Slot 4 is fifth in the view order: the second row's first box.
    const [ex, ey] = [X + 20 + 10, Y + 206 + 20 + 35 + 10];
    assert.deepEqual(frame(ui, m, ex, ey, 1).sent, [{kind: "bank_unequip", slot: 4}]);
    assert.deepEqual(frame(ui, m, ex, ey, 2).sent, []);
    assert.deepEqual(frame(ui, m, ex + 5, ey + 28, 1).sent, [{kind: "bank_unequip", slot: 4}]);
    assert.deepEqual(frame(ui, m, ...bankSlot(1), 1).sent, [], "not wieldable");
});

void test("a click on a preset button loads it", () => {
    const ui = newUi();
    const m = model(BANK);
    const [px, py] = [X + 380 - 2 * 17 + 17 + 8, Y + 10];
    assert.deepEqual(frame(ui, m, px, py).sent, []);
    assert.deepEqual(frame(ui, m, px, py, 1).sent, [{kind: "bank_preset_load", preset: 1}]);
    assert.deepEqual(frame(ui, model(BANK, true), px, py, 1).sent, [], "the bank memory has no presets");
});

void test("Close Window and a click outside the frame close the bank; the strip under it does not", () => {
    const m = model(BANK);
    assert.deepEqual(frame(newUi(), m, X + 440, Y + 10, 1).sent, [{kind: "bank_close"}]);
    assert.deepEqual(frame(newUi(), m, 5, 5, 1).sent, [{kind: "bank_close"}]);
    assert.deepEqual(frame(newUi(), m, X + 200, Y + 331 + 8, 1).sent, []);
    assert.deepEqual(frame(newUi(), model(BANK, true), X + 440, Y + 10, 1).sent, [{kind: "bank_close"}]);
});

void test("the bank memory sends no withdrawal or deposit", () => {
    const ui = newUi();
    const m = model(BANK, true);
    assert.deepEqual(frame(ui, m, ...bankSlot(0), 1).sent, []);
    assert.deepEqual(frame(ui, m, ...bankSlot(0), 2).sent, []);
    assert.deepEqual(frame(ui, m, ...bankSlot(0), 1).sent, []);
    assert.deepEqual(frame(ui, m, ...invSlot(0), 1).sent, []);
});

void test("the tabs page by 40 items, and a click on the search field focuses it", () => {
    const items = Array.from({length: 50}, (_, i) => ({id: i === 40 ? 81 : 20, amount: 1}));
    const ui = newUi();
    const m = model(items);
    frame(ui, m, X + 6 + 2 * 51 + 20, Y + 40, 1);
    assert.equal(ui.bankPage, 2);
    assert.deepEqual(frame(ui, m, ...bankSlot(0), 1).sent, [{kind: "bank_withdraw", id: 81, amount: 1, noted: false}]);
    frame(ui, m, X + 400, Y + 44, 1);
    assert.equal(ui.bankSearchFocused, true);
});

void test("the search dims the items it leaves out, in place", () => {
    const m = model(BANK);
    const ui = newUi();
    const [bx, by] = bankSlot(1);
    const at = (s: Surface): number => s.pixels[(by - 15) * W + bx - 22];
    const plain = at(frame(ui, m, 5, H - 5).s);
    ui.bankSearch = "coins";
    const dimmed = frame(ui, m, 5, H - 5).s;
    assert.notEqual(at(dimmed), plain);
    assert.equal(ui.bankPage, 0);
});

/** The rearrange modes' buttons (:493-505): Swap, then Insert, then None, 55 px each with the equipment tab. */
const SWAP: [number, number] = [X + 162 + 20, Y + 213];
const INSERT: [number, number] = [X + 162 + 55 + 20, Y + 213];
const NONE: [number, number] = [X + 162 + 110 + 20, Y + 213];

/** A press at `from`, the pointer moved to `to` with the button held, and let go there: what each frame sent. */
function drag(ui: BankUi, m: GuiModel, from: [number, number], to: [number, number]): Command[][] {
    return [frame(ui, m, ...from, 1, 1).sent, frame(ui, m, ...to, 0, 1).sent, frame(ui, m, ...to, 0, 0).sent];
}

/** How many pixels of the `w` by `h` box at `x`, `y` differ between two frames. */
function differing(p: Surface, q: Surface, x: number, y: number, w: number, h: number): number {
    let n = 0;
    for (let j = y; j < y + h; j++) {
        for (let i = x; i < x + w; i++) if (p.pixels[j * W + i] !== q.pixels[j * W + i]) n++;
    }
    return n;
}

void test("in Swap and Insert modes a bank item dragged onto another is rearranged, and a click withdraws nothing", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, ...SWAP, 1);
    assert.deepEqual(drag(ui, m, bankSlot(0), bankSlot(2)), [
        [],
        [],
        [{kind: "bank_rearrange", from: 0, to: 2, insert: false}],
    ]);
    frame(ui, m, ...INSERT, 1);
    assert.deepEqual(drag(ui, m, bankSlot(2), bankSlot(0)).flat(), [
        {kind: "bank_rearrange", from: 2, to: 0, insert: true},
    ]);
    assert.deepEqual(drag(ui, m, bankSlot(1), bankSlot(1)).flat(), [
        {kind: "bank_rearrange", from: 1, to: 1, insert: true},
    ]);
    assert.deepEqual(drag(ui, m, bankSlot(5), bankSlot(1)).flat(), [], "an empty slot starts no drag");
    frame(ui, m, ...NONE, 1);
    const withdraw = [{kind: "bank_withdraw", id: 20, amount: 1, noted: false}];
    assert.deepEqual(drag(ui, m, bankSlot(1), bankSlot(1))[0], withdraw);
});

void test("a drag let go off the items stays held, and drops on the next item the pointer crosses with the button up", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, ...SWAP, 1);
    assert.deepEqual(drag(ui, m, bankSlot(0), [X + 300, Y + 180]).flat(), []);
    assert.deepEqual(frame(ui, m, ...bankSlot(5)).sent, [], "an empty slot");
    assert.deepEqual(frame(ui, m, ...bankSlot(1)).sent, [{kind: "bank_rearrange", from: 0, to: 1, insert: false}]);
    assert.deepEqual(frame(ui, m, ...bankSlot(2)).sent, [], "dropped once");
});

void test("a drag starts only on the frame the button goes down, and not while searching or in the bank memory", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, ...SWAP, 1);
    assert.deepEqual(drag(ui, m, [X + 300, Y + 180], bankSlot(0)).flat(), [], "pressed off the items, then moved on");
    assert.deepEqual(frame(ui, m, ...bankSlot(1)).sent, []);
    ui.bankSearch = "bones";
    const withdraw = [{kind: "bank_withdraw", id: 20, amount: 1, noted: false}];
    assert.deepEqual(drag(ui, m, bankSlot(1), bankSlot(2))[0], withdraw, "searching, a click withdraws");
    ui.bankSearch = "";
    assert.deepEqual(drag(ui, model(BANK, true), bankSlot(0), bankSlot(2)).flat(), []);
    assert.deepEqual(frame(ui, m, ...bankSlot(2)).sent, [], "the memory left nothing held");
});

void test("the dragged item leaves its slot and follows the pointer", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, ...SWAP, 1);
    const [px, py] = [X + 300, Y + 170];
    const still = frame(ui, m, px, py).s;
    frame(ui, m, ...bankSlot(0), 1, 1);
    const held = frame(ui, m, px, py, 0, 1).s;
    assert.ok(differing(held, still, X + 7, Y + 58, 47, 32) > 0, "the coins' slot is empty");
    assert.ok(differing(held, still, px, py - 10, 48, 32) > 0, "the coins and their amount at the pointer");
});

void test("in Swap and Insert modes an inventory item dragged onto another sends the inventory's rearrangement", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, ...SWAP, 1);
    assert.deepEqual(drag(ui, m, invSlot(0), invSlot(2)).flat(), [
        {kind: "bank_inventory_rearrange", from: 0, to: 2, insert: false},
    ]);
    frame(ui, m, ...INSERT, 1);
    assert.deepEqual(drag(ui, m, invSlot(2), invSlot(0)).flat(), [
        {kind: "bank_inventory_rearrange", from: 2, to: 0, insert: true},
    ]);
    assert.deepEqual(drag(ui, m, invSlot(0), invSlot(5)).flat(), [], "let go on an empty slot");
    assert.deepEqual(frame(ui, m, ...invSlot(1)).sent, [], "which ends the drag");
});

void test("the gear opens the preset editor, whose slots pick a preset and whose lower part saves to it", () => {
    const ui = newUi();
    const m = model(BANK);
    assert.deepEqual(frame(ui, m, X + 395, Y + 10, 1).sent, []);
    assert.deepEqual(frame(ui, m, ...bankSlot(0), 1).sent, [], "the editor is drawn in the bank's place");
    assert.deepEqual(frame(ui, m, X + 100, Y + 300, 1).sent, [{kind: "bank_preset_save", preset: 0}]);
    assert.deepEqual(frame(ui, m, X + 300, Y + 240, 1).sent, []);
    assert.deepEqual(frame(ui, m, X + 100, Y + 262, 2).sent, [{kind: "bank_preset_save", preset: 1}], "either button");
    assert.deepEqual(frame(ui, m, X + 508, Y + 240, 1).sent, [], "past the last slot");
    assert.deepEqual(frame(ui, m, X + 100, Y + 300, 1).sent, [{kind: "bank_preset_save", preset: 1}]);
    assert.deepEqual(frame(ui, m, X + 430, Y + 8, 1).sent, [], "Close Window closes the editor, not the bank");
    assert.deepEqual(frame(ui, m, ...bankSlot(1), 1).sent, [{kind: "bank_withdraw", id: 20, amount: 1, noted: false}]);
    frame(ui, m, X + 395, Y + 10, 1);
    assert.deepEqual(frame(ui, m, 5, 5, 1).sent, [], "a click outside closes the editor, not the bank");
    assert.deepEqual(frame(ui, m, ...invSlot(0), 1).sent, [{kind: "bank_deposit", id: 10, amount: 1, uncert: false}]);
    assert.deepEqual(frame(ui, model(BANK, true), X + 395, Y + 10, 1).sent, []);
    assert.deepEqual(frame(ui, model(BANK, true), ...bankSlot(0), 1).sent, [], "the bank memory has no gear");
});

void test("the preset editor draws the selected preset's inventory and equipment", () => {
    const ui = newUi();
    const m = model(BANK);
    frame(ui, m, X + 395, Y + 10, 1);
    const away: [number, number] = [5, H - 5];
    const empty = frame(ui, m, ...away).s;
    m.bankPresets = [
        {inventory: [{id: 10, amount: 1063, noted: false}], equipment: [null, null, null, null, {id: 81, amount: 1}]},
        {inventory: [], equipment: []},
    ];
    const filled = frame(ui, m, ...away).s;
    // The editor's first inventory cell, and the weapon's place in the paper doll (slot 4: 43, 85).
    const cell = (s: Surface): number => differing(s, empty, X + 263, Y + 22, 48, 33);
    const doll = (s: Surface): number => differing(s, empty, X + 43, Y + 21 + 85, 48, 32);
    assert.ok(cell(filled) > 0);
    assert.ok(doll(filled) > 0);
    frame(ui, m, X + 300, Y + 240, 1);
    const other = frame(ui, m, ...away).s;
    assert.equal(cell(other) + doll(other), 0, "the second preset is empty");
});
