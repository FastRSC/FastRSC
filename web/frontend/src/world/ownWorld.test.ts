import {test} from "node:test";
import assert from "node:assert/strict";
import type {MapEntity, WorldPools} from "@livemap";
import {drawnWorld, interestSlots} from "./ownWorld.ts";
import {OwnView} from "./own/view.ts";

void test("an INTEREST keeps each name in its slot, frees a slot for one gone and fills the first free", () => {
    assert.deepEqual(interestSlots([], ["Alpha", "Bravo"]), ["Alpha", "Bravo"]);
    assert.deepEqual(interestSlots(["Alpha", "Bravo"], ["bravo"]), ["", "Bravo"]);
    assert.deepEqual(interestSlots(["", "Bravo"], ["Bravo", "Charlie"]), ["Charlie", "Bravo"]);
    assert.deepEqual(interestSlots(["Alpha", "Bravo"], ["Alpha"]), ["Alpha"]);
    assert.deepEqual(interestSlots([], ["a", "b", "c"], 2), ["a", "b"]);
});

const row = (serverIndex: number, x: number, z: number, more: Partial<MapEntity> = {}): MapEntity => ({
    serverIndex,
    id: 0,
    name: null,
    x,
    z,
    inCombat: false,
    ...more,
});

function view(): OwnView {
    const layout = {
        framing: 0,
        view: 0,
        opcodes: [],
        ownXBits: 11,
        npcIndexBits: 12,
        npcIdBits: 10,
        playerChat: 0,
        npcChat: 0,
    };
    const v = new OwnView(10010, 0, 2, false, layout, {index: 1, x: 120, y: 648, sprite: 0});
    v.look(1, {name: "Owner", combat: 3, skulled: false, sprites: [1, 2, 3], colours: [0, 1, 2, 3]});
    v.players.push({index: 2, x: 122, y: 648, sprite: 2});
    v.look(2, {name: "Pal", combat: 5, skulled: true, sprites: [], colours: [0, 0, 0, 0]});
    v.chat(false, 2, "Hello");
    return v;
}

void test("within a character's view the page draws its view, the public's rows elsewhere", () => {
    const world: WorldPools = {
        players: [row(7, 120, 648), row(8, 122, 648), row(9, 300, 300)],
        npcs: [row(4, 125, 648, {id: 11})],
        objects: [],
        wallObjects: [],
        groundItems: [row(5, 121, 648, {id: 10, amount: 3}), row(6, 400, 400, {id: 10})],
        tick: 50,
    };
    const v = view();
    v.itemAdded(121, 648, 10, false);
    const w = drawnWorld(world, [{view: v, tickOffset: 40}]);
    const players = new Map(w.players.map((p) => [p.serverIndex, p]));
    assert.equal(players.get(7)?.name, "Owner", "the public row's key kept for the one on its tile");
    assert.equal(players.get(7)?.sees, true);
    assert.equal(players.get(8)?.name, "Pal");
    assert.equal(players.get(8)?.msg, "Hello");
    assert.equal(players.get(8)?.msgTick, 40, "an overhead counted in the public's ticks");
    assert.equal(players.get(9)?.name, null, "a player out of every view is the public's");
    assert.deepEqual(w.npcs, [], "an NPC within the view the client does not hold is not drawn");
    assert.deepEqual(
        w.groundItems.map((g) => [g.serverIndex, g.amount ?? null]),
        [
            [6, null],
            [5, 3],
        ],
    );
});
