// The versions the lab tells the watch of what its client holds (inputs.ts): digests, and reads noted.
import assert from "node:assert/strict";
import {test} from "node:test";
import {LastHeard} from "./client.ts";
import {counted, digest, tracked} from "./inputs.ts";

const same = (a: unknown, b: unknown) => digest(a).join() === digest(b).join();

void test("a digest tells apart what a script could: every number by its bits, and a value's kind and shape", () => {
    const apart: unknown[] = [
        NaN,
        Infinity,
        -Infinity,
        0,
        -0,
        1,
        "1",
        true,
        false,
        null,
        undefined,
        "",
        [],
        [0],
        [[0]],
        [0, 0],
        {},
        {x: 0},
        {y: 0},
        {x: 0, y: 0},
        new Map(),
        new Map([[0, 0]]),
        new Set([0]),
        new Int32Array(1),
        new Int32Array([1]),
        ["a", "b"],
        ["ab"],
        ["", "ab"],
    ];
    for (let i = 0; i < apart.length; i++) {
        for (let j = 0; j < apart.length; j++) {
            assert.equal(same(apart[i], apart[j]), i === j, `${String(i)} and ${String(j)}`);
        }
    }
    assert.ok(same([{x: 1, s: "a"}, new Map([[1, {y: NaN}]])], [{x: 1, s: "a"}, new Map([[1, {y: NaN}]])]));
    assert.ok(!same([{x: 1, s: "a"}, new Map([[1, {y: NaN}]])], [{x: 1, s: "a"}, new Map([[1, {y: Infinity}]])]));
});

void test("no two of many near values digest alike", () => {
    const seen = new Set<string>();
    for (let x = 0; x < 300; x++) for (let y = 0; y < 300; y++) seen.add(digest({x, y, sprite: 0}).join());
    assert.equal(seen.size, 90000);
    assert.notDeepEqual(counted(1), counted(2 ** 32 + 1));
});

void test("what is read through a tracked object is noted by its name, a method as a property, and only while on", () => {
    class Thing {
        x = 1;
        list = [1, 2];
        get twice() {
            return this.x * 2;
        }
        more(n: number) {
            return this.x + n;
        }
    }
    const raw = new Thing();
    const noted: string[] = [];
    let on = true;
    const t = tracked(
        raw,
        "t",
        () => on,
        (name) => noted.push(name),
    );
    assert.equal(t.x, 1);
    assert.equal(t.list, raw.list);
    assert.equal(t.twice, 2);
    assert.equal(t.more(2), 3);
    raw.x = 5;
    assert.equal(t.x, 5, "the object as it is now");
    assert.deepEqual(noted, ["t.x", "t.list", "t.twice", "t.more", "t.x"]);
    on = false;
    assert.equal(t.x, 5);
    assert.equal(noted.length, 5);
});

void test("the latest line with a text, kept as lines come, is what a look through all the lines kept finds", () => {
    const words = ["You swing", "you get some LOGS", "tired", "Welcome", "the tree", "nothing"];
    const asked = ["you", "logs", "tired", "zzz", "", "the tree", "o"];
    let seed = 7;
    const random = (n: number) => {
        seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
        return (seed >>> 8) % n;
    };
    const heard: {text: string; tick: number}[] = [];
    const last = new LastHeard();
    const plain = (want: string) => {
        for (let i = heard.length - 1; i >= 0; i--)
            if (heard[i].text.toLowerCase().includes(want)) return heard[i].tick;
        return NaN;
    };
    for (let tick = 0; tick < 3000; tick++) {
        // Mostly a line or none; now and then more than the list keeps, and a text among them or not.
        const n = random(40) === 0 ? 150 + random(200) : random(3);
        for (let i = 0; i < n; i++)
            heard.push({text: words[(random(random(5) === 0 ? 6 : 2) + (n > 3 ? 3 : 0)) % 6], tick});
        last.added(n);
        if (heard.length > 200) heard.splice(0, heard.length - 200);
        // Each text asked on some ticks, so that lines come and go between two asks of it.
        for (const want of asked)
            if (random(4) !== 0) assert.equal(last.at(heard, want), plain(want), `tick ${String(tick)}: ${want}`);
        // More texts than are kept: all forgotten, and found again.
        if (tick % 500 === 499) for (let k = 0; k < 300; k++) assert.equal(last.at(heard, `x${String(k)}`), NaN);
    }
});
