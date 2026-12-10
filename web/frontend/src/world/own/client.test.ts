import {test} from "node:test";
import assert from "node:assert/strict";
import {Bytes} from "./bytes.ts";
import {applyClient, emptyClient, hashToUsername, type ItemLookup, readUbi, readUsi} from "./client.ts";

/** The edges of the client state's readers, each against the server's writer of it (`Outbox`, the generators). */

const ITEMS: Record<number, {stackable: boolean; wearable: boolean}> = {
    0: {stackable: false, wearable: true},
    10: {stackable: true, wearable: false},
    11: {stackable: true, wearable: false},
    14: {stackable: false, wearable: false},
};
const items: ItemLookup = (id) => ITEMS[id];

const read = (family: number, op: number, bytes: number[], notes = false) => {
    const c = emptyClient();
    const r = new Bytes(new Uint8Array(bytes));
    assert.ok(applyClient(c, {family, notes, items}, op, r));
    return c;
};

void test("writeUnsignedByteInt: a byte below 128, else an int with the top bit set", () => {
    assert.equal(readUbi(new Bytes(new Uint8Array([127]))), 127);
    assert.equal(readUbi(new Bytes(new Uint8Array([0x80, 0, 0, 128]))), 128);
    assert.equal(readUbi(new Bytes(new Uint8Array([0xff, 0xff, 0xff, 0xff]))), 0x7fffffff);
});

void test("writeUnsignedShortInt: a short up to 32767, else an int with the top bit set", () => {
    assert.equal(readUsi(new Bytes(new Uint8Array([0x7f, 0xff]))), 32767);
    assert.equal(readUsi(new Bytes(new Uint8Array([0x80, 0, 0x80, 0]))), 32768);
});

void test("an inventory's amounts are read only for an item that stacks", () => {
    // 177: coins 200 (an int), logs (none), coins 5 (a byte), an iron mace worn.
    const c = read(5, 53, [4, 0, 10, 0x80, 0, 0, 200, 0, 14, 0, 10, 5, 0x80, 0]);
    assert.deepEqual(
        c.inventory.map((i) => [i.id, i.amount, i.wielded]),
        [
            [10, 200, false],
            [14, 1, false],
            [10, 5, false],
            [0, 1, true],
        ],
    );
    // 235: coins 40000 (an int), then 300 (a short).
    const d = read(12, 53, [2, 0, 10, 0x80, 0, 0x9c, 0x40, 0, 10, 1, 44]);
    assert.deepEqual(
        d.inventory.map((i) => i.amount),
        [40000, 300],
    );
});

void test("69's inventory is bits: a 10-bit id, the worn bit for a worn item, 16 bits of amount for a stack", () => {
    // Coins 3 (10 + 16 bits), an iron mace worn (10 + 1), logs (10): 47 bits in 6 bytes.
    const bits = "0000001010" + "0000000000000011" + "0000000000" + "1" + "0000001110";
    const padded = bits.padEnd(Math.ceil(bits.length / 8) * 8, "0");
    const bytes = Array.from({length: padded.length / 8}, (_, i) => parseInt(padded.slice(i * 8, i * 8 + 8), 2));
    const c = read(2, 53, bytes);
    assert.deepEqual(
        c.inventory.map((i) => [i.id, i.amount, i.wielded]),
        [
            [10, 3, false],
            [0, 1, true],
            [14, 1, false],
        ],
    );
});

void test("38's nineteen stats, current then base, and no experience nor quest points", () => {
    const current = Array.from({length: 19}, (_, i) => i + 1);
    const base = Array.from({length: 19}, (_, i) => i + 30);
    const c = read(1, 156, [...current, ...base]);
    assert.deepEqual(c.stats, {current, base, xp: null});
    assert.equal(c.questPoints, null);
});

void test("an unworn iron mace's slot goes as ids and amounts of 0, which the client reads as the mace", () => {
    // 203: slot 1 set to the mace, the empty-slot form.
    const c = read(11, 90, [1, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert.deepEqual(c.inventory, [{id: 0, amount: 1, wielded: false, noted: false}]);
    // The custom client: slot 0 a worn mace, its own form.
    const d = read(0, 90, [0, 0x80, 0, 0]);
    assert.deepEqual(d.inventory, [{id: 0, amount: 1, wielded: true, noted: false}]);
    // The custom client's empty-slot form: the id, the noted byte, the rest left.
    const e = read(0, 90, [0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert.deepEqual(e.inventory, [{id: 0, amount: 1, wielded: false, noted: false}]);
});

void test("a name hash reads as the server's hashToUsername", () => {
    // "Pal": p=16, a=1, l=12.
    assert.equal(hashToUsername(BigInt(16 * 37 * 37 + 1 * 37 + 12)), "Pal");
    // "Gone Away".
    const hash = Array.from("gone away", (ch) => (ch === " " ? 0 : ch.charCodeAt(0) - 96)).reduce(
        (h, c) => h * 37n + BigInt(c),
        0n,
    );
    assert.equal(hashToUsername(hash), "Gone Away");
});
