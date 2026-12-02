import assert from "node:assert/strict";
import {test} from "node:test";
import {currentHoldings, holdingsSource, putHoldings, resetHoldings, wantHoldings} from "./holdings.ts";
import type {Holdings} from "./worldApi.ts";

const held = (world: number, key: number, coins: number): Holdings => ({world, key, inv: [[10, coins, 0]]});

void test("what a peeked-at player holds is kept, and is there when the click inspects it", () => {
    resetHoldings();
    assert.equal(wantHoldings(1001, "peeked", 7), true);
    putHoldings(held(1001, 7, 5));
    assert.equal(wantHoldings(1001, "inspected", 7), true);
    assert.equal(wantHoldings(1001, "peeked", null), true);
    assert.deepEqual(currentHoldings(1001, 7)?.inv, [[10, 5, 0]]);
});

void test("a player neither inspected nor peeked at is forgotten, and what still comes of it is not kept", () => {
    resetHoldings();
    wantHoldings(1001, "peeked", 7);
    putHoldings(held(1001, 7, 5));
    wantHoldings(1001, "peeked", 8);
    assert.equal(currentHoldings(1001, 7), null);
    putHoldings(held(1001, 7, 6));
    assert.equal(currentHoldings(1001, 7), null, "a record in flight when it was let go");
});

void test("asking for the player already asked for says there is nothing to tell the service", () => {
    resetHoldings();
    assert.equal(wantHoldings(1001, "inspected", 3), true);
    assert.equal(wantHoldings(1001, "inspected", 3), false);
    resetHoldings();
    assert.equal(wantHoldings(1001, "inspected", 3), true, "the connection started over");
});

void test("another world's players are not kept, and a switch of world forgets the last one's", () => {
    resetHoldings();
    wantHoldings(1001, "inspected", 3);
    putHoldings(held(1002, 3, 1));
    assert.equal(currentHoldings(1002, 3), null);
    putHoldings(held(1001, 3, 1));
    wantHoldings(1002, "inspected", 3);
    assert.equal(currentHoldings(1001, 3), null);
});

void test("a card's source is one per player, tells of its holdings coming, and is made anew once let go of", () => {
    resetHoldings();
    wantHoldings(1001, "inspected", 7);
    const of = {world: 1001, key: 7, expect: true};
    const source = holdingsSource(of);
    assert.equal(holdingsSource({...of}), source);
    let told = 0;
    const stop = source?.subscribe(() => told++);
    putHoldings(held(1001, 7, 5));
    assert.equal(told, 1);
    assert.deepEqual(source?.get()?.inv, [[10, 5, 0]]);
    stop?.();
    wantHoldings(1001, "inspected", 8);
    assert.notEqual(holdingsSource(of), source);
});
