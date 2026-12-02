import assert from "node:assert/strict";
import {test} from "node:test";
import type {MapEntity} from "../../viewer/src/api.ts";
import {followTarget, sameSelected, stillTile} from "../../viewer/src/follow.ts";
import {npcFocus, resolveNpc, spawnsByIndex} from "../../viewer/src/npcFocus.ts";

const SPAWNS = spawnsByIndex([
    {serverIndex: 166, id: 3, name: "Man", x: 120, z: 640, minX: 116, minZ: 636, maxX: 124, maxZ: 644},
]);
const entity = (serverIndex: number, id: number, x: number, z: number, name: string | null = null): MapEntity => ({
    serverIndex,
    id,
    x,
    z,
    name,
    inCombat: false,
});

void test("an NPC is followed live, held at its ghost while dead, and followed again once it respawns", () => {
    const f = npcFocus(166);
    const at = (npcs: MapEntity[]) =>
        followTarget({focus: f, npc: resolveNpc(f, npcs, SPAWNS), player: null, lastSeen: null, byName: false});
    assert.deepEqual(at([entity(166, 3, 121, 641)]), {key: "npc:166", held: null});
    assert.deepEqual(at([]), {key: null, held: {x: 120, z: 640}});
    assert.deepEqual(at([entity(166, 3, 118, 637)]), {key: "npc:166", held: null});
});

void test("a hidden player is held where last seen, and followed again under the same id when back", () => {
    const live = followTarget({
        focus: null,
        npc: null,
        player: entity(42, 0, 300, 500),
        lastSeen: {x: 300, z: 500},
        byName: false,
    });
    assert.deepEqual(live, {key: "pl:42", held: null});
    // Gone into the wilderness, or opted out: nothing in the world, the camera holds.
    const hidden = followTarget({focus: null, npc: null, player: null, lastSeen: {x: 301, z: 498}, byName: false});
    assert.deepEqual(hidden, {key: null, held: {x: 301, z: 498}});
    const back = followTarget({
        focus: null,
        npc: null,
        player: entity(42, 0, 290, 410),
        lastSeen: {x: 301, z: 498},
        byName: false,
    });
    assert.deepEqual(back, {key: "pl:42", held: null});
});

void test("staff follow a player by name, the public by its id alone", () => {
    const p = entity(42, 0, 300, 500, "Zezima");
    assert.equal(followTarget({focus: null, npc: null, player: p, lastSeen: null, byName: true}).key, "Zezima");
    assert.equal(followTarget({focus: null, npc: null, player: p, lastSeen: null, byName: false}).key, "pl:42");
});

void test("a still thing is followed by holding on where it stands: an object's middle, a wall's or a pile's tile", () => {
    assert.deepEqual(stillTile({kind: "object", at: {x: 92, z: 649}, foot: {x0: 92, z0: 649, x1: 93, z1: 651}}), {
        x: 92.5,
        z: 650,
    });
    assert.deepEqual(stillTile({kind: "boundary", at: {x: 179, z: 488}}), {x: 179, z: 488});
    assert.deepEqual(stillTile({kind: "boundary", at: {x: 179, z: 488}, dir: 1}), {x: 178.5, z: 488}, "its edge's");
    assert.deepEqual(stillTile({kind: "item", at: {x: 120, z: 3470}}), {x: 120, z: 3470}, "underground, its floor's");
    assert.deepEqual(stillTile({kind: "place", at: {x: 339, z: 706}}), {x: 339, z: 706});
    assert.equal(stillTile({kind: "npc", at: {x: 1, z: 1}}), null, "an NPC moves");
    assert.equal(stillTile({kind: "player"}), null);
});

void test("a still thing picked again, or with one of its ways on chosen, is the one selected: its follow is taken up", () => {
    const ladder = () => ({
        thing: {kind: "object", name: "Ladder", npcId: 5, inCombat: false, dir: 0, at: {x: 118, z: 655}},
    });
    const climbed = {...ladder(), route: {place: "118,655,0,536", route: 0}};
    assert.ok(sameSelected(ladder(), ladder()), "picked again");
    assert.ok(sameSelected(ladder(), climbed), "its way up chosen");
    const door = (x: number) => ({
        thing: {kind: "boundary", name: "Door", npcId: 2, inCombat: false, dir: 1, at: {x, z: 488}},
    });
    assert.ok(sameSelected(door(179), door(179)));
    assert.ok(!sameSelected(door(179), door(180)), "another door");
    const pile = {thing: {kind: "item", name: "Bones", npcId: 20, inCombat: false, at: {x: 121, z: 646}}};
    assert.ok(sameSelected(pile, {thing: {...pile.thing, npcId: null}}), "a pile is its tile, whatever lies on top");
    assert.ok(!sameSelected(ladder(), {thing: {...ladder().thing, npcId: 6}}), "another object on its tile");
    assert.ok(!sameSelected(ladder(), {thing: {...ladder().thing, kind: "place"}}), "a bare place on its tile");
    const gate = {thing: {kind: "object", name: "Gate", npcId: 60, inCombat: false, dir: 0, at: {x: 92, z: 649}}};
    const clicked = {thing: {...gate.thing, foot: {x0: 92, z0: 649, x1: 93, z1: 650}}};
    assert.ok(sameSelected(gate, clicked), "from its link, and clicked with its footprint");
    assert.ok(sameSelected({npc: npcFocus(166)}, {npc: npcFocus(166)}));
    assert.ok(!sameSelected({npc: npcFocus(166)}, {npc: npcFocus(167)}));
    const player = (serverIndex: number | null) => ({
        thing: {kind: "player", name: null, npcId: null, inCombat: false, serverIndex},
    });
    assert.ok(sameSelected(player(4), player(4)));
    assert.ok(!sameSelected(player(4), player(5)));
    assert.ok(!sameSelected(player(null), player(null)), "a player of no id is no one in particular");
});
