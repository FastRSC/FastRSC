import {test} from "node:test";
import assert from "node:assert/strict";
import {Bytes} from "./bytes.ts";
import {applyClient, emptyClient, hashToUsername, type ItemLookup, readUbi, readUsi} from "./client.ts";

/** The edges of the client state's readers, each against the server's writer of it (`Outbox`, the generators). */

const ITEMS: Record<number, {stackable: boolean; wearable: boolean}> = {
    0: {stackable: false, wearable: true},
    4: {stackable: false, wearable: true},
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

void test("a bank preset's empty slots are a byte of 255, and its equipment folds into the client's eleven slots", () => {
    const inventory = [
        [0, 10, 0, 0, 0, 3, 0xe8], // coins 1000: id, noted byte, amount
        [0, 14, 0],
        [0, 14, 1, 0, 0, 0, 4], // noted logs 4
        ...Array.from({length: 27}, () => [0xff]),
    ].flat();
    const equipment = [
        [0, 0], // server slot 0: the mace
        ...Array.from({length: 5}, () => [0xff]),
        [0, 4], // server slot 6, onto the client's 1
        [0xff],
        [0, 11, 0, 0, 0, 150], // server slot 8, onto the client's 5: arrows 150
        ...Array.from({length: 5}, () => [0xff]),
    ].flat();
    const c = read(0, 150, [0, 1, ...inventory, ...equipment]);
    assert.equal(c.presets?.length, 2);
    assert.deepEqual(c.presets[0], {inventory: [], equipment: []});
    const p = c.presets[1];
    assert.deepEqual(p.inventory.slice(0, 4), [
        {id: 10, amount: 1000, noted: false},
        {id: 14, amount: 1, noted: false},
        {id: 14, amount: 4, noted: true},
        null,
    ]);
    assert.equal(p.inventory.length, 30);
    assert.deepEqual(p.equipment, [
        {id: 0, amount: 1},
        {id: 4, amount: 1},
        null,
        null,
        null,
        {id: 11, amount: 150},
        null,
        null,
        null,
        null,
        null,
    ]);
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

/** The custom client's strings, each ended by a newline. */
const lines = (...s: string[]): number[] => Array.from(new TextEncoder().encode(s.map((x) => x + "\n").join("")));

void test("the custom lists keep friends' and ignored names' former names, and 237 renames an ignored name", () => {
    // sendConnectionMessage: the name, the former name, the status (4 online, 2 this world), the world.
    const f = read(0, 149, [...lines("New", "Old"), 6, ...lines("Kimchi")]);
    assert.deepEqual(f.friends, [{name: "New", online: true, world: "Kimchi", formerName: "Old"}]);
    // updateIgnoreList: each name as the server writes it, twice, then its former name twice.
    const c = read(0, 109, [2, ...lines("Pest", "Pest", "", ""), ...lines("Spammer", "Spammer", "Spam", "Spam")]);
    assert.deepEqual(c.ignores, [
        {name: "Pest", formerName: ""},
        {name: "Spammer", formerName: "Spam"},
    ]);
    const apply = (bytes: number[]) => {
        assert.ok(applyClient(c, {family: 0, notes: false, items}, 237, new Bytes(new Uint8Array(bytes))));
    };
    apply([...lines("Pester", "Pester", "Pest", "Pest"), 1]);
    apply([...lines("Spammer", "Spammer", "", ""), 0]);
    apply([...lines("Troll", "", "", ""), 0]);
    assert.deepEqual(c.ignores, [
        {name: "Pester", formerName: "Pest"},
        {name: "Spammer", formerName: "Spam"},
        {name: "Troll", formerName: ""},
    ]);
});

void test("111 and 115 say whether in the tutorial and the black hole; 116 whether in a party, by its action", () => {
    assert.equal(read(0, 111, [1]).tutorial, true);
    assert.equal(read(0, 111, [0]).tutorial, false);
    assert.equal(read(12, 111, [1]).tutorial, true, "235's is the same byte");
    assert.equal(read(0, 115, [1]).blackHole, true);
    // PartyInfo as the custom generator writes it: action 0, the leader, whether this player leads, then each member's
    // name, eleven bytes and the experience shared.
    const member = [...lines("Owner"), 1, 1, 10, 10, 3, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const c = read(0, 116, [0, ...lines("Owner"), 1, 1, ...member]);
    assert.equal(c.party, true);
    const apply = (bytes: number[]) => {
        assert.ok(applyClient(c, {family: 0, notes: false, items}, 116, new Bytes(new Uint8Array(bytes))));
    };
    assert.equal(c.partyLeader, true);
    apply([2, ...lines("Wren", "Pals")]);
    assert.equal(c.party, true, "an invitation leaves it");
    assert.deepEqual(c.partyInvitation, {by: "Wren", party: "Pals", count: 1});
    apply([2, ...lines("Wren", "")]);
    assert.deepEqual(c.partyInvitation, {by: "Wren", party: "", count: 2}, "each invitation counted");
    apply([3, 0, 2, 1, 1, 0]);
    assert.deepEqual(c.partySettings, [0, 2, 1]);
    assert.deepEqual(c.partyAllowed, [true, false]);
    // Two parties found: a u16 count, then each one's u16 id, its size, its search setting, i32 points and u16 rank.
    apply([4, 0, 2, 0, 7, 3, 1, 0, 0, 1, 44, 0, 1, 0, 9, 1, 0, 255, 255, 255, 255, 0, 2]);
    assert.deepEqual(c.partiesFound, [
        {id: 7, members: 3, canJoin: 1, points: 300, rank: 1},
        {id: 9, members: 1, canJoin: 0, points: -1, rank: 2},
    ]);
    apply([1]);
    assert.equal(c.party, false);
    assert.equal(c.partyLeader, false, "Party.update: no longer its leader");
    assert.equal(c.partyMembers[0]?.name, "Owner", "leaving keeps the members, as the client's arrays keep them");
});

void test("116's members are read into the client's arrays, the first partyCount written over", () => {
    const member = (name: string, rank: number, online: number, hp: number, damaged: number, total: number) => [
        ...lines(name),
        rank,
        online,
        hp,
        200,
        64,
        1,
        damaged,
        0,
        total,
        1,
        0,
        ...[0, 0, 0, 0, 0, 0, 0, 0],
    ];
    const c = read(0, 116, [
        0,
        ...lines("Owner"),
        1,
        2,
        ...member("Owner", 1, 1, 10, 0, 2),
        ...member("Wren", 0, 1, 7, 1, 2),
    ]);
    assert.equal(c.partyCount, 2);
    assert.deepEqual(c.partyMembers[1], {
        name: "Wren",
        rank: 0,
        online: 1,
        curHp: 7,
        maxHp: -56,
        level: 64,
        skull: 1,
        damaged: 1,
        total: 2,
        inCombat: 1,
        shareLoot: 0,
        shareExp: 0,
        expShared: "0",
    });
    assert.ok(
        applyClient(
            c,
            {family: 0, notes: false, items},
            116,
            new Bytes(new Uint8Array([0, ...lines("Owner"), 1, 1, ...member("Owner", 1, 1, 9, 0, 1)])),
        ),
    );
    assert.equal(c.partyCount, 1);
    assert.equal(c.partyMembers[0]?.curHp, 9);
    assert.equal(c.partyMembers[1]?.name, "Wren", "a smaller party leaves the later members as they were");
});
