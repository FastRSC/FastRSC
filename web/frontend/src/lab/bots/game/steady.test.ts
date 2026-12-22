// A snapshot as the page keeps it: the parts that hold what the last one's held are the last one's objects.
import assert from "node:assert/strict";
import {test} from "node:test";
import type {LabCharacter, Snapshot} from "./protocol.ts";
import {same, steadied} from "./steady.ts";

const character = (coins: number): LabCharacter =>
    ({
        inventory: [{item: 10, amount: coins, noted: false, worn: false}],
        bank: [{item: 20, amount: 5, noted: false, worn: false}],
        equipment: [],
        skills: [{current: 1, max: 1, experience: 0}],
        quests: [],
        cache: [],
    }) as unknown as LabCharacter;

const snapshot = (tick: number, coins: number, log: number[]): Snapshot =>
    ({
        k: "tick",
        realm: "radium",
        tick,
        seed: "s",
        respawns: [],
        held: {},
        screens: null,
        character: character(coins),
        answers: [],
        log: log.map((n) => ({n, tick: n, text: `line ${String(n)}`})),
        evals: [],
        slots: [],
        uses: [{tick, interpreter: 1}],
        run: null,
        runSource: null,
        state: {x: "1"},
    }) as unknown as Snapshot;

void test("same compares plain data by value", () => {
    assert.ok(same({a: [1, {b: "c"}]}, {a: [1, {b: "c"}]}));
    assert.ok(!same({a: [1]}, {a: [1, 2]}));
    assert.ok(!same({a: 1}, {b: 1}));
    assert.ok(!same([], {}));
    assert.ok(!same(null, {}));
});

void test("the parts that did not change are the last snapshot's own", () => {
    const last = steadied(null, snapshot(1, 100, [1, 2]));
    const next = steadied(last, snapshot(2, 100, [1, 2, 3]));
    assert.equal(next.character, last.character);
    assert.equal(next.state, last.state);
    assert.equal(next.answers, last.answers);
    assert.notEqual(next.log, last.log);
    assert.equal(next.log[0], last.log[0]);
    assert.equal(next.log[1], last.log[1]);
    assert.equal(next.tick, 2);
});

void test("a changed part is new, the rest of the character kept", () => {
    const last = steadied(null, snapshot(1, 100, []));
    const next = steadied(last, snapshot(2, 101, []));
    assert.notEqual(next.character, last.character);
    assert.notEqual(next.character?.inventory, last.character?.inventory);
    assert.equal(next.character?.bank, last.character?.bank);
    assert.equal(next.character?.skills, last.character?.skills);
    assert.deepEqual(next.character?.inventory[0], {item: 10, amount: 101, noted: false, worn: false});
});

void test("another run's snapshot keeps nothing of the last", () => {
    const last = steadied(null, snapshot(1, 100, [1]));
    const other = snapshot(1, 100, [1]);
    const next = steadied(last, {...other, seed: "t"});
    assert.notEqual(next.character, last.character);
    assert.notEqual(next.log, last.log);
});
