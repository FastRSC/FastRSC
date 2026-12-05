import assert from "node:assert/strict";
import {test} from "node:test";
import type {MapEntity, NpcSpawnInfo} from "../../viewer/src/api.ts";
import {
    focusKey,
    focusOfKey,
    npcFocus,
    readFocus,
    resolveNpc,
    selectionOf,
    spawnAt,
    spawnsByIndex,
    writeFocus,
} from "../../viewer/src/npcFocus.ts";

const SPAWN: NpcSpawnInfo = {
    serverIndex: 166,
    id: 3,
    name: "Man",
    x: 120,
    z: 640,
    minX: 116,
    minZ: 636,
    maxX: 124,
    maxZ: 644,
};
const SPAWNS = spawnsByIndex([SPAWN]);

function npc(serverIndex: number, id: number, x: number, z: number): MapEntity {
    return {serverIndex, id, x, z, name: "Man", inCombat: false};
}

function must<T>(v: T | null | undefined): T {
    assert.ok(v != null);
    return v;
}

void test("one focus follows its NPC live, dead as a ghost at its spawn, and live again once it respawns", () => {
    const f = npcFocus(166);
    const key = focusKey(f);

    const live = must(resolveNpc(f, [npc(166, 3, 121, 641)], SPAWNS));
    assert.equal(must(live.live).x, 121);
    assert.deepEqual([live.x, live.z], [121, 641]);

    // Dead: no NPC at the index. The same focus is its ghost, at the spawn.
    const ghost = must(resolveNpc(f, [], SPAWNS));
    assert.equal(ghost.live, null);
    assert.deepEqual([ghost.x, ghost.z, ghost.id], [120, 640, 3]);

    // Respawned elsewhere in its zone: live again, where it is now.
    const back = must(resolveNpc(f, [npc(166, 3, 118, 637)], SPAWNS));
    assert.deepEqual([must(back.live).x, back.x, back.z], [118, 118, 637]);

    // The focus, and the key both views draw it under, never changed.
    assert.equal(focusKey(f), key);
    assert.deepEqual(focusOfKey(key), f);
});

void test("another kind of NPC at the index is not this one: the focus is its ghost", () => {
    const r = must(resolveNpc(npcFocus(166), [npc(166, 99, 200, 200)], SPAWNS));
    assert.equal(r.live, null);
    assert.deepEqual([r.x, r.z], [120, 640]);
});

void test("an index neither the spawn table nor the world has resolves to nothing, until one does", () => {
    assert.equal(resolveNpc(npcFocus(7), [], SPAWNS), null);
    assert.equal(must(must(resolveNpc(npcFocus(7), [npc(7, 1, 5, 5)], SPAWNS)).live).x, 5);
});

void test("a search result on a dead NPC selects that NPC, its ghost, not a separate spawn", () => {
    const sel = selectionOf({kind: "npc", name: "Man", npcId: 3, serverIndex: 166, inCombat: false}, SPAWNS);
    assert.deepEqual(sel, {npc: npcFocus(166)});
    const now = must(resolveNpc(must(must(sel).npc), [], SPAWNS));
    assert.equal(now.live, null);
    assert.deepEqual([now.x, now.z], [SPAWN.x, SPAWN.z]);
    // A map click on the live NPC is the same selection.
    assert.deepEqual(selectionOf({kind: "npc", name: "Man", npcId: 3, serverIndex: 166, inCombat: true}, SPAWNS), sel);
    // A click on another kind of NPC that holds the index is not this NPC, and names none.
    assert.equal(
        selectionOf({kind: "npc", name: "Goblin", npcId: 99, serverIndex: 166, inCombat: false}, SPAWNS),
        null,
    );
    // An NPC pick with no index names no NPC; anything else is held as it came.
    assert.equal(selectionOf({kind: "npc", name: "Man", npcId: 3, inCombat: false}, SPAWNS), null);
    assert.equal(selectionOf({kind: "player", name: "x", npcId: null, inCombat: false}, SPAWNS)?.thing?.kind, "player");
});

void test("the focus round-trips through the URL, and nothing else reads as one", () => {
    const p = new URLSearchParams("world=1001&floor=ground");
    writeFocus(p, npcFocus(166));
    assert.equal(p.get("npc"), "166");
    assert.deepEqual(readFocus(new URLSearchParams(p.toString())), npcFocus(166));
    writeFocus(p, null);
    assert.equal(p.has("npc"), false);
    for (const bad of ["", "x", "-1", "1.5", "12a"]) assert.equal(readFocus(new URLSearchParams({npc: bad})), null);
    assert.equal(focusOfKey("pl:166"), null);
});

void test("a spawn is found by its server index wherever the table holds it, as with spawns added and left out", () => {
    const at = (serverIndex: number, id: number, x: number): NpcSpawnInfo => ({
        serverIndex,
        id,
        name: null,
        x,
        z: 640,
        minX: x,
        minZ: 640,
        maxX: x,
        maxZ: 640,
    });
    // Index 1 never spawns and is left out; an added spawn follows every other, its index past the upstream table's.
    const table = [at(0, 3, 100), at(2, 11, 102), at(3609, 62, 290)];
    assert.equal(spawnAt(table, 2)?.id, 11, "not the row at position 2");
    assert.equal(spawnAt(table, 3609)?.id, 62, "the added spawn, past the table's length");
    assert.equal(spawnAt(table, 1), undefined, "the one that never spawns");
    assert.equal(spawnAt(table, null), undefined);
    const live = npc(3609, 62, 291, 640);
    const resolved = must(resolveNpc(npcFocus(3609), [live], spawnsByIndex(table)));
    assert.equal(resolved.spawn?.x, 290, "a live NPC of an added spawn resolves to its own spawn");
});
