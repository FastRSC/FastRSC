import assert from "node:assert/strict";
import {test} from "node:test";
import {AMOUNT_X, emptyModel, type Command, type GuiModel, type ItemInfo, type Shop} from "./model.ts";
import type {Frame} from "./screen.ts";
import {ShopScreen, shopOrigin, shopPrice, shopSlots} from "./shop.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

const ITEMS: Record<number, ItemInfo> = {
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
    1: {name: "Bronze Pickaxe", stackable: false, command: null, wearable: true, wield: true, basePrice: 1},
    156: {name: "Bronze Pickaxe", stackable: false, command: null, wearable: true, wield: true, basePrice: 1},
    20: {name: "Bones", stackable: false, command: "Bury", wearable: false, wield: false, basePrice: 1},
    135: {name: "Pot", stackable: false, command: null, wearable: false, wield: false, basePrice: 100},
};

function shop(over: Partial<Shop> = {}): Shop {
    return {
        general: true,
        sellModifier: 40,
        buyModifier: 130,
        sensitivity: 3,
        items: [
            {id: 135, amount: 12, base: 10},
            {id: 156, amount: 3, base: 5},
        ],
        ...over,
    };
}

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {
        ...emptyModel((id) => ITEMS[id] ?? null),
        inventory: [
            {id: 10, amount: 1063, noted: false, wielded: false},
            {id: 20, amount: 1, noted: false, wielded: false},
            {id: 135, amount: 1, noted: false, wielded: false},
            {id: 135, amount: 1, noted: false, wielded: false},
        ],
        shop: shop(),
        ...over,
    };
}

/** One frame with the pointer at `x`, `y` and `click`: the commands it sent and the click left. */
function frame(screen: ShopScreen, m: GuiModel, x: number, y: number, click = 0): {sent: Command[]; click: number} {
    const sent: Command[] = [];
    const f: Frame = {
        s: new Surface(W, H, stockAssets().fonts),
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: (n) => n.toLocaleString("en-GB")},
        pointer: {x, y, down: 0},
        click,
        menu: () => undefined,
    };
    screen.draw(f);
    return {sent, click: f.click};
}

const origin = shopOrigin(new Surface(W, H, stockAssets().fonts));
/** The middle of shop slot `i`. */
const slot = (i: number): [number, number] => [
    origin.x + 7 + (i % 8) * 49 + 24,
    origin.y + 28 + Math.trunc(i / 8) * 34 + 17,
];
const at = (x: number, y: number): [number, number] => [origin.x + x, origin.y + y];

void test("the price is computeItemCost's: the stock's offset scaled and clamped, the modifier at least 10", () => {
    // 100 × (130 + 3 × (10 − 12)) / 100.
    assert.equal(shopPrice(100, 10, 130, true, 1, 12, 3), 124);
    assert.equal(shopPrice(100, 10, 40, false, 1, 12, 3), 34);
    assert.equal(shopPrice(100, 10, 130, true, 1, 100, 3), 30, "the offset stops at -100");
    assert.equal(shopPrice(100, 10, 130, true, 1, 0, 50), 230, "and at 100");
    assert.equal(shopPrice(100, 10, 40, false, 1, 100, 3), 10, "the modifier at least 10");
    assert.equal(shopPrice(7, 0, 130, true, 1, 0, 1), 9, "rounded down");
});

void test("several units cost the units' prices as the stock moves by one with each", () => {
    let sum = 0;
    for (let k = 0; k < 5; k++) sum += shopPrice(100, 10, 130, true, 1, 12 - k, 3);
    assert.equal(shopPrice(100, 10, 130, true, 5, 12, 3), sum);
    assert.equal(sum, 124 + 127 + 130 + 133 + 136);
    let sold = 0;
    for (let k = 0; k < 5; k++) sold += shopPrice(100, 10, 40, false, 1, 12 + k, 3);
    assert.equal(shopPrice(100, 10, 40, false, 5, 12, 3), sold);
});

void test("a general store lists the inventory's other items from its last slot back, coins left out", () => {
    const slots = shopSlots(model(), shop());
    assert.equal(slots.length, 40);
    assert.deepEqual(
        slots.slice(0, 3).map((s) => s.id),
        [135, 156, -1],
    );
    assert.deepEqual(slots[39], {id: 20, amount: 0, base: 0, noted: false});
    assert.equal(slots[38].id, -1);
    assert.equal(shopSlots(model(), shop({general: false}))[39].id, -1, "a specialty store lists only its own");
});

void test("a click on a slot selects it; the rows' buttons buy and sell the selected item", () => {
    const screen = new ShopScreen();
    const m = model();
    assert.deepEqual(frame(screen, m, ...slot(0), 1), {sent: [], click: 0});
    assert.equal(screen.selected, 0);
    assert.deepEqual(frame(screen, m, ...at(324, 210), 1).sent, [{kind: "shop_buy", id: 135, amount: 1}]);
    assert.deepEqual(frame(screen, m, ...at(355, 210), 1).sent, [{kind: "shop_buy", id: 135, amount: 10}]);
    assert.deepEqual(frame(screen, m, ...at(339, 235), 1).sent, [{kind: "shop_sell", id: 135, amount: 5}]);
    assert.deepEqual(frame(screen, m, ...at(394, 210), 1).sent, [{kind: "shop_buy", id: 135, amount: AMOUNT_X}]);
    assert.deepEqual(frame(screen, m, ...at(394, 235), 1).sent, [{kind: "shop_sell", id: 135, amount: AMOUNT_X}]);
    frame(screen, m, ...slot(39), 1);
    assert.equal(screen.selected, 39);
    assert.deepEqual(frame(screen, m, ...at(324, 210), 1).sent, [], "nothing in stock to buy");
    assert.deepEqual(frame(screen, m, ...at(324, 235), 1).sent, [{kind: "shop_sell", id: 20, amount: 1}]);
});

void test("a click outside the frame or on its title bar closes the shop, but not on the additions' strip", () => {
    const screen = new ShopScreen();
    const m = model();
    assert.deepEqual(frame(screen, m, 5, 5, 1).sent, [{kind: "shop_close"}]);
    assert.deepEqual(frame(screen, m, ...at(380, 6), 2).sent, [{kind: "shop_close"}]);
    assert.deepEqual(frame(screen, m, ...at(200, 252), 1).sent, []);
    assert.deepEqual(frame(screen, m, ...at(200, 263), 1).sent, [{kind: "shop_close"}]);
});

void test("a new list of items keeps the selection while its slot holds the same item", () => {
    const screen = new ShopScreen();
    frame(screen, model(), ...slot(1), 1);
    assert.equal(screen.selected, 1);
    frame(screen, model({shop: shop()}), 0, 0);
    assert.equal(screen.selected, 1);
    frame(screen, model({shop: shop({items: [{id: 156, amount: 3, base: 5}]})}), 0, 0);
    assert.equal(screen.selected, -1);
});

void test("the shop draws with nothing selected, a slot selected and hovered, and closed", () => {
    const screen = new ShopScreen();
    const m = model();
    frame(screen, m, 0, 0);
    frame(screen, m, ...slot(0), 1);
    frame(screen, m, ...slot(1));
    frame(screen, m, ...slot(39));
    frame(screen, model({shop: shop({sensitivity: null}), flags: {...m.flags, bankNotes: true}}), ...slot(0));
    assert.deepEqual(frame(screen, model({shop: null}), ...slot(0), 1), {sent: [], click: 1});
});
