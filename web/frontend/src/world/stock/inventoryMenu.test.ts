// The inventory's menu with a spell chosen: nature rune protection (orsc/mudclient.java:8221-8235 at 273e630b6).
import assert from "node:assert/strict";
import {test} from "node:test";
import {inventoryMenu} from "./equipment.ts";
import {AUTHENTIC_FLAGS, type ClientFlags, emptyModel, type GuiModel, type ItemInfo, type Targeting} from "./model.ts";

const ITEMS: Record<number, ItemInfo> = {
    40: {name: "Nature-Rune", stackable: true, command: null, wearable: false, wield: false, basePrice: 7},
    10: {name: "Coins", stackable: true, command: null, wearable: false, wield: false, basePrice: 1},
};

const HIGH_ALCHEMY: Targeting = {kind: "spell", spell: 28, name: "High level alchemy", type: 3};
const LOW_ALCHEMY: Targeting = {kind: "spell", spell: 10, name: "Low level alchemy", type: 3};
const SUPERHEAT: Targeting = {kind: "spell", spell: 21, name: "Superheat item", type: 3};

function model(targeting: Targeting, flags: Partial<ClientFlags>, protection: boolean | null | undefined): GuiModel {
    const m = emptyModel((id) => (id in ITEMS ? ITEMS[id] : null), {...AUTHENTIC_FLAGS, ...flags});
    return {
        ...m,
        targeting,
        inventory: [
            {id: 40, amount: 100, noted: false, wielded: false},
            {id: 10, amount: 5, noted: false, wielded: false},
        ],
        settings: protection === undefined ? null : {camera: 1, mouse: 0, sound: 0, natureRuneProtection: protection},
    };
}

function lines(m: GuiModel, index: number, android = false): string[] {
    const out: string[] = [];
    inventoryMenu(m, index, (label, actor) => out.push(`${label} ${actor}`), android);
    return out;
}

const CUSTOM = {authenticSettings: false};

void test("with protection on, neither alchemy is offered on a nature rune; other items and spells are", () => {
    for (const alch of [HIGH_ALCHEMY, LOW_ALCHEMY]) {
        assert.deepEqual(lines(model(alch, CUSTOM, true), 0), []);
        assert.deepEqual(lines(model(alch, CUSTOM, true), 1), [`Cast ${alch.name} on @lre@Coins`]);
    }
    assert.deepEqual(lines(model(SUPERHEAT, CUSTOM, true), 0), ["Cast Superheat item on @lre@Nature-Rune"]);
});

void test("protection is on until the options say otherwise, and off once they do", () => {
    assert.deepEqual(lines(model(HIGH_ALCHEMY, CUSTOM, undefined), 0), []);
    assert.deepEqual(lines(model(HIGH_ALCHEMY, CUSTOM, null), 0), []);
    assert.deepEqual(lines(model(HIGH_ALCHEMY, CUSTOM, false), 0), ["Cast High level alchemy on @lre@Nature-Rune"]);
});

void test("the authentic settings have no protection, but the Android client is never authentic", () => {
    const authentic = {authenticSettings: true};
    assert.deepEqual(lines(model(HIGH_ALCHEMY, authentic, true), 0), ["Cast High level alchemy on @lre@Nature-Rune"]);
    assert.deepEqual(lines(model(HIGH_ALCHEMY, authentic, true), 0, true), []);
});
