import assert from "node:assert/strict";
import {test} from "node:test";
import {
    applyEdit,
    drafted,
    experienceAt,
    levelFor,
    refusalText,
    refusedDraft,
    type Rules,
    type Shown,
} from "./draft.ts";

const COINS = 10;
const SWORD = 70;
const SHIELD = 124;
const TWO_HANDED = 81;
const HELMET = 104;
const WEAPON = 3;
const SHIELD_SLOT = 5;
const HEAD = 0;

const ITEMS: Record<number, {stackable: boolean; slot: number | null; blocks: number[]}> = {
    [COINS]: {stackable: true, slot: null, blocks: []},
    [SWORD]: {stackable: false, slot: WEAPON, blocks: []},
    [SHIELD]: {stackable: false, slot: SHIELD_SLOT, blocks: []},
    [TWO_HANDED]: {stackable: false, slot: WEAPON, blocks: [SHIELD_SLOT]},
    [HELMET]: {stackable: false, slot: HEAD, blocks: []},
};

const rules = (equipmentTab: boolean): Rules => ({
    item: (id) => ITEMS[id] ?? {stackable: false, slot: null, blocks: []},
    equipmentTab,
    levelLimit: 99,
});

const held = (item: number, amount = 1, worn = false, noted = false) => ({item, amount, noted, worn});

function character(over: Partial<Shown> = {}): Shown {
    return {
        x: 120,
        y: 648,
        fatigue: 0,
        inventory: [],
        bank: [],
        equipment: [],
        skills: [
            {current: 10, max: 10, experience: 1154},
            {current: 1, max: 1, experience: 0},
        ],
        quests: [],
        cache: [],
        ...over,
    };
}

const at = (slot: number, item: number, amount: number, noted = false) => ({slot, item, noted, expected: amount});

void test("the levels' curve: each level's first experience, and the level of an amount", () => {
    assert.equal(experienceAt(1, 99), 0);
    assert.equal(experienceAt(2, 99), 83);
    assert.equal(experienceAt(10, 99), 1154);
    assert.equal(experienceAt(99, 99), 13_034_431);
    assert.equal(levelFor(83 * 4, 99), 2);
    assert.equal(levelFor(83 * 4 - 1, 99), 1);
    assert.equal(levelFor(4470 * 4, 99), 20, "the server's steps are whole points");
    assert.equal(levelFor(13_034_431 * 4, 99), 99);
    assert.equal(levelFor(2 ** 33, 99), 99, "past the table, the limit");
});

void test("a second edit builds on the first: a stack moved to the bank, then dropped from its new slot", () => {
    const start = character({inventory: [held(SWORD), held(COINS, 500)], bank: [held(COINS, 20)]});
    const moved = applyEdit(
        start,
        {kind: "move", from: "inventory", ...at(1, COINS, 500), amount: 200, to: "bank"},
        rules(true),
    );
    assert.deepEqual(moved.inventory, [held(SWORD), held(COINS, 300)]);
    assert.deepEqual(moved.bank, [held(COINS, 220)]);
    const back = applyEdit(
        moved,
        {kind: "move", from: "bank", ...at(0, COINS, 220), amount: 220, to: "inventory"},
        rules(true),
    );
    assert.deepEqual(back.bank, [], "the whole stack leaves its slot");
    assert.deepEqual(back.inventory, [held(SWORD), held(COINS, 520)], "onto the inventory's stack");
    const dropped = applyEdit(back, {kind: "drop", ...at(0, SWORD, 1), amount: 1}, rules(true));
    assert.deepEqual(dropped.inventory, [held(COINS, 520)], "the slots after it move up");
    assert.deepEqual(start.inventory, [held(SWORD), held(COINS, 500)], "the shown state is left as it was");
});

void test("an edit of a slot that no longer holds what it names changes nothing", () => {
    const start = character({inventory: [held(COINS, 500)]});
    const stale = applyEdit(start, {kind: "remove", from: "inventory", ...at(0, COINS, 400), amount: 1}, rules(true));
    assert.deepEqual(stale, start);
});

void test("a spawn stacks what stacks and gives what does not a slot each; a note stays a note in the inventory", () => {
    const start = character({inventory: [held(COINS, 5)]});
    const s = drafted(
        start,
        [
            {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 10},
            {kind: "spawn", to: "inventory", item: SWORD, noted: false, amount: 2},
            {kind: "spawn", to: "inventory", item: SWORD, noted: true, amount: 3},
            {kind: "spawn", to: "bank", item: SWORD, noted: false, amount: 4},
        ],
        rules(true),
    );
    assert.deepEqual(s.inventory, [held(COINS, 15), held(SWORD), held(SWORD), held(SWORD, 3, false, true)]);
    assert.deepEqual(s.bank, [held(SWORD, 4)]);
});

void test("a stack past the top of an int goes on a new one", () => {
    const s = applyEdit(
        character({bank: [held(COINS, 2 ** 31 - 10)]}),
        {kind: "spawn", to: "bank", item: COINS, noted: false, amount: 15},
        rules(true),
    );
    assert.deepEqual(s.bank, [held(COINS, 2 ** 31 - 1), held(COINS, 6)]);
});

void test("with the equipment tab, an equip moves the item to its slot and what it clashes with to the inventory", () => {
    const start = character({
        inventory: [held(TWO_HANDED), held(COINS, 3)],
        equipment: [
            {slot: WEAPON, item: SWORD, amount: 1, noted: false},
            {slot: SHIELD_SLOT, item: SHIELD, amount: 1, noted: false},
            {slot: HEAD, item: HELMET, amount: 1, noted: false},
        ],
    });
    const s = applyEdit(start, {kind: "equip", ...at(0, TWO_HANDED, 1), force: false}, rules(true));
    assert.deepEqual(s.equipment, [
        {slot: HEAD, item: HELMET, amount: 1, noted: false},
        {slot: WEAPON, item: TWO_HANDED, amount: 1, noted: false},
    ]);
    assert.deepEqual(s.inventory, [held(COINS, 3), held(SWORD), held(SHIELD)]);
    const off = applyEdit(s, {kind: "unequip", from: "equipment", ...at(HEAD, HELMET, 1)}, rules(true));
    assert.deepEqual(off.equipment, [{slot: WEAPON, item: TWO_HANDED, amount: 1, noted: false}]);
    assert.deepEqual(off.inventory.at(-1), held(HELMET));
});

void test("without the tab, an equip wields in place and unwields what it clashes with", () => {
    const start = character({
        inventory: [held(SWORD, 1, true), held(SHIELD, 1, true), held(TWO_HANDED), held(HELMET, 1, true)],
    });
    const s = applyEdit(start, {kind: "equip", ...at(2, TWO_HANDED, 1), force: false}, rules(false));
    assert.deepEqual(s.inventory, [held(SWORD), held(SHIELD), held(TWO_HANDED, 1, true), held(HELMET, 1, true)]);
    const off = applyEdit(s, {kind: "unequip", from: "inventory", ...at(3, HELMET, 1)}, rules(false));
    assert.equal(off.inventory[3].worn, false);
});

void test("a level set sets the experience to its first; the current level as given", () => {
    const s = applyEdit(character(), {kind: "stat", skill: 0, current: 30, max: 20}, rules(true));
    assert.deepEqual(s.skills[0], {current: 30, max: 20, experience: 4470});
    const boosted = applyEdit(character(), {kind: "stat", skill: 0, current: 12, max: 10}, rules(true));
    assert.deepEqual(boosted.skills[0], {current: 12, max: 10, experience: 1154}, "the same max keeps the experience");
    const capped = applyEdit(character(), {kind: "stat", skill: 1, current: 99, max: 150}, rules(true));
    assert.deepEqual(capped.skills[1], {current: 99, max: 99, experience: 13_034_431});
});

void test("an experience set moves the max to its level and the current by as much", () => {
    const drained = character({skills: [{current: 7, max: 10, experience: 1154}]});
    const s = applyEdit(drained, {kind: "xp", skill: 0, xp: 4470}, rules(true));
    assert.deepEqual(s.skills[0], {current: 17, max: 20, experience: 4470});
    const within = applyEdit(drained, {kind: "xp", skill: 0, xp: 1200}, rules(true));
    assert.deepEqual(within.skills[0], {current: 7, max: 10, experience: 1200});
    const after = drafted(
        drained,
        [
            {kind: "stat", skill: 0, current: 50, max: 60},
            {kind: "xp", skill: 0, xp: 13_363},
        ],
        rules(true),
    );
    assert.deepEqual(after.skills[0], {current: 20, max: 30, experience: 13_363}, "on the levels the first edit left");
});

void test("a refused batch names its edit from 1; the draft is counted from 0", () => {
    assert.equal(refusedDraft("edit 2: the inventory slot no longer holds what the page showed"), 1);
    assert.equal(refusedDraft("Mod's group (2) may not edit_items"), null);
    assert.equal(refusedDraft(null), null);
    assert.equal(refusalText("edit 12: no such skill on this realm"), "no such skill on this realm");
});

void test("the tile, fatigue, quests and cache", () => {
    const s = drafted(
        character({quests: [{id: 3, stage: 2}], cache: [{key: "a", type: "int", value: "1"}]}),
        [
            {kind: "location", x: 220, y: 944 + 440},
            {kind: "fatigue", percent: 40},
            {kind: "quest", quest: 3, stage: -1},
            {kind: "quest", quest: 7, stage: 1},
            {kind: "cache", key: "a", type: null, value: null},
            {kind: "cache", key: "b", type: "boolean", value: "true"},
        ],
        rules(true),
    );
    assert.equal(s.x, 220);
    assert.equal(s.y, 944 + 440);
    assert.equal(s.fatigue, 60_000);
    assert.deepEqual(s.quests, [
        {id: 3, stage: -1},
        {id: 7, stage: 1},
    ]);
    assert.deepEqual(s.cache, [{key: "b", type: "boolean", value: "true"}]);
});
