import assert from "node:assert/strict";
import {test} from "node:test";
import {WorldProjectiles} from "../../viewer/src/worldProjectiles.ts";

const shot = (from: number, to: number, type = 1) => ({fromNpc: false, from, toNpc: true, to, type});

void test("a caster's new projectile replaces the one it has in flight, as the client holds one a caster", () => {
    const s = new WorldProjectiles();
    s.add([shot(1, 5), shot(2, 5)], 0);
    s.add([shot(1, 6, 3)], 100);
    const live = s.live(150, 800);
    assert.deepEqual(
        live.map((f) => [f.fromKey, f.toKey, f.sprite, f.start]),
        [
            ["pl:2", "npc:5", 1, 0],
            ["pl:1", "npc:6", 3, 100],
        ],
    );
});

void test("a projectile is flown for its flight and then dropped", () => {
    const s = new WorldProjectiles();
    s.add([shot(1, 5)], 0);
    assert.equal(s.live(799, 800).length, 1);
    assert.equal(s.live(800, 800).length, 0);
});

void test("clear drops every projectile and tells the listeners", () => {
    const s = new WorldProjectiles();
    let heard = 0;
    s.subscribe(() => heard++);
    s.add([shot(1, 5)], 0);
    s.clear();
    assert.equal(heard, 2);
    assert.equal(s.live(1, 800).length, 0);
});
