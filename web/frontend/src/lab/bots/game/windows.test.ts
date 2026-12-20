import assert from "node:assert/strict";
import {test} from "node:test";
import {emptyClient} from "../../../world/own/client.ts";
import type {Look} from "../../../world/own/view.ts";
import {openWindows} from "./windows.ts";

const NO_LOOKS = new Map<number, Look>();

void test("a client with nothing open shows no window", () => {
    assert.equal(openWindows(emptyClient(), NO_LOOKS), null);
});

void test("the open bank shows its stacks in their slots, the pack beside it", () => {
    const c = emptyClient();
    c.bank = {
        open: true,
        max: 192,
        items: [
            {id: 10, amount: 500},
            {id: 1, amount: 1},
        ],
    };
    c.inventory = [
        {id: 4, amount: 1, wielded: true, noted: false},
        {id: 10, amount: 3, wielded: false, noted: true},
    ];
    const s = openWindows(c, NO_LOOKS);
    assert.ok(s?.windows.bank);
    assert.deepEqual(s.bank, [
        {slot: 0, id: 10, amount: 500},
        {slot: 1, id: 1, amount: 1},
    ]);
    assert.equal(s.bankCapacity, 192);
    assert.deepEqual(s.pack, [
        {slot: 0, id: 4, amount: 1, equipped: true, noted: false},
        {slot: 1, id: 10, amount: 3, equipped: false, noted: true},
    ]);
});

void test("the open shop keeps its stock's order, a family without sensitivity scaled by 1", () => {
    const c = emptyClient();
    c.shop = {
        open: true,
        general: true,
        sellModifier: 40,
        buyModifier: 130,
        sensitivity: null,
        items: [
            {id: 135, amount: 2, base: 3},
            {id: 1, amount: 0, base: 1},
        ],
    };
    const shop = openWindows(c, NO_LOOKS)?.windows.shop;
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
    const c = emptyClient();
    c.menu = ["Yes please", "No thanks"];
    assert.deepEqual(openWindows(c, NO_LOOKS)?.windows, {menu: ["Yes please", "No thanks"]});
    c.menu = [];
    assert.equal(openWindows(c, NO_LOOKS), null);
});

void test("a duel names its opponent from the view's looks until the confirm screen names it, its rules in order", () => {
    const c = emptyClient();
    c.duel = {
        stage: "offer",
        with: 7,
        withName: null,
        theirs: [{id: 10, amount: 5, noted: false}],
        mine: null,
        rules: [true, false, true, false],
        accepted: false,
        otherAccepted: true,
    };
    const looks = new Map<number, Look>([
        [7, {name: "Rival", combat: 3, skulled: false, sprites: [], colours: [0, 0, 0, 0]}],
    ]);
    assert.deepEqual(openWindows(c, looks)?.windows.duel, {
        opponent: "Rival",
        mine: [],
        theirs: [{id: 10, amount: 5, noted: false}],
        accepted: false,
        theyAccepted: true,
        confirm: false,
        noRetreat: true,
        noMagic: false,
        noPrayer: true,
        noWeapons: false,
    });
});
