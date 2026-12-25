import {test} from "node:test";
import assert from "node:assert/strict";
import type {MapEntity, WorldPools} from "@rsc-map-renderer/livemap";
import {
    BakedPlaces,
    chatBoxLines,
    distinctBubbles,
    drawnBubbles,
    drawnShots,
    drawnWorld,
    interestSlots,
    interestWanted,
    ownCandidatesOf,
} from "./ownWorld.ts";
import {tileDirection} from "./own/landscape.ts";
import {OwnView, VIEW_AUTHENTIC} from "./own/view.ts";

void test("an INTEREST keeps each name in its slot, frees a slot for one gone and fills the first free", () => {
    assert.deepEqual(interestSlots([], ["Alpha", "Bravo"]), ["Alpha", "Bravo"]);
    assert.deepEqual(interestSlots(["Alpha", "Bravo"], ["bravo"]), ["", "Bravo"]);
    assert.deepEqual(interestSlots(["", "Bravo"], ["Bravo", "Charlie"]), ["Charlie", "Bravo"]);
    assert.deepEqual(interestSlots(["Alpha", "Bravo"], ["Alpha"]), ["Alpha"]);
    assert.deepEqual(interestSlots([], ["a", "b", "c"], 2), ["a", "b"]);
});

void test("the INTEREST asks for the address's own character wherever the camera is, then those near it", () => {
    const cam = {x: 120, z: 648};
    const own = [
        {name: "Near", x: 130, z: 650},
        {name: "Bot", x: 277, z: 649},
        {name: "Far", x: 400, z: 100},
    ];
    assert.deepEqual(interestWanted([null, null, "Bot"], own, cam, 72, 944, new Set()), ["Bot", "Near"]);
    assert.deepEqual(interestWanted([null, null, null], own, cam, 72, 944, new Set()), ["Near"], "else only the near");
    assert.deepEqual(interestWanted(["Near", null, "near"], own, null, 72, 944, new Set()), ["Near"], "each once");
    assert.deepEqual(
        interestWanted([null, null, "Bot"], own, cam, 72, 944, new Set(["bot"])),
        ["Near"],
        "one broken waits",
    );
    assert.deepEqual(
        interestWanted([], [{name: "Upstairs", x: 125, z: 944 + 650}], cam, 72, 944, new Set()),
        ["Upstairs"],
        "a floor's rows are its tiles",
    );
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

function view(encoding = 0): OwnView {
    const layout = {
        framing: 0,
        view: encoding,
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

// A deliberate deviation (design §2, D-map-link).
void test("an authentic client's scenery is drawn turned by its tile, every one it holds, and a baked one it does not hold gone", () => {
    const v = view(VIEW_AUTHENTIC);
    let turned: [number, number] | null = null;
    for (let x = 104; x < 136 && !turned; x++) {
        for (let y = 632; y < 664 && !turned; y++) {
            if (tileDirection(x, y) !== 0 && !(x === 123 && y === 651)) turned = [x, y];
        }
    }
    assert.ok(turned, "a tile of the landscape near Lumbridge turns its scenery");
    const [tx, ty] = turned;
    v.sceneryAt(tx, ty, 1, null);
    v.boundaryAt(121, 650, 2, 1);
    const baked = new BakedPlaces(
        [
            {id: 1, x: tx, z: ty, dir: tileDirection(tx, ty)},
            {id: 3, x: 123, z: 651, dir: 0},
            {id: 3, x: 400, z: 400, dir: 0},
        ],
        [
            {id: 2, x: 121, z: 650, dir: 1},
            {id: 4, x: 124, z: 652, dir: 0},
        ],
    );
    const world: WorldPools = {
        players: [],
        npcs: [],
        objects: [row(30, 400, 400, {id: 3})],
        wallObjects: [],
        groundItems: [],
    };
    const w = drawnWorld(world, [{view: v, tickOffset: 0}], baked);
    const at = (rows: MapEntity[]) => rows.map((o) => [o.id, o.x, o.z, o.dir ?? null]);
    assert.deepEqual(at(w.objects), [
        [1, tx, ty, tileDirection(tx, ty)],
        [-1, 123, 651, 0],
        [3, 400, 400, null],
    ]);
    assert.deepEqual(at(w.wallObjects), [
        [2, 121, 650, 1],
        [-1, 124, 652, 0],
    ]);
});

// A deliberate deviation (design §2, D-map-link).
void test("a character's projectiles fly between the keys their ends are drawn by, none the public flies itself", () => {
    const world: WorldPools = {
        players: [row(7, 120, 648), row(8, 122, 648)],
        npcs: [],
        objects: [],
        wallObjects: [],
        groundItems: [],
    };
    const v = view();
    v.npcs.push({index: 5, id: 11, x: 125, y: 648, sprite: 0});
    v.shot(false, 2, true, 5, 1);
    v.shot(true, 5, false, 1, 2);
    v.shot(false, 2, false, 1, 3);
    v.shot(false, 2, false, 99, 4);
    const npcKey = drawnWorld(world, [{view: v, tickOffset: 0}]).npcs[0].serverIndex;
    assert.deepEqual(drawnShots(world, v), [
        {fromNpc: false, from: 8, toNpc: true, to: npcKey, type: 1},
        {fromNpc: true, from: npcKey, toNpc: false, to: 7, type: 2},
    ]);
});

// A deliberate deviation (design §2, D-map-link).
void test("a character's teleport bubbles are drawn once, whoever else was sent them", () => {
    const v = view();
    v.teleports.push({x: 121, y: 650, grab: false}, {x: 119, y: 647, grab: true});
    const fresh = drawnBubbles(v);
    assert.deepEqual(fresh, [
        {x: 121, z: 650, kind: 0},
        {x: 119, z: 647, kind: 1},
    ]);
    assert.deepEqual(distinctBubbles([{x: 121, z: 650, kind: 0, start: 1000}], fresh, 1600), [
        {x: 119, z: 647, kind: 1},
    ]);
    assert.deepEqual(distinctBubbles([{x: 121, z: 650, kind: 0, start: 1000}], fresh, 5000), fresh);
    assert.deepEqual(distinctBubbles([], [...fresh, ...fresh], 0), fresh);
});

// A deliberate deviation (design §2, D-map-link).
void test("a character's chat box holds what its client shows: public lines, its side of a dialogue, an NPC's lines to it", () => {
    const v = view();
    v.npcs.push({index: 5, id: 11, x: 125, y: 648, sprite: 0}, {index: 6, id: 12, x: 126, y: 648, sprite: 0});
    v.chat(false, 1, "Lets go", "quest");
    v.chat(false, 2, "Not mine", "quest");
    v.chat(true, 5, "Hi friend", "public", 1);
    v.chat(true, 6, "Not to you", "public", 2);
    v.chat(true, 6, "To nobody", "public", -1);
    const names = new Map([
        [11, "Man"],
        [12, "Guard"],
    ]);
    assert.deepEqual(
        chatBoxLines(v, (id) => names.get(id) ?? null),
        [
            {kind: "public", from: "Pal", text: "Hello"},
            {kind: "quest", from: "Owner", text: "Lets go"},
            {kind: "quest", from: "Man", text: "Hi friend"},
        ],
    );
});

// A deliberate deviation (design §2, D-map-link).
void test("a staff member's page asks streams of its own characters among the world's rows, with no own event", () => {
    const players = [row(7, 120, 648, {name: "Alpha"}), row(8, 122, 648, {name: "Bravo"})];
    assert.deepEqual(ownCandidatesOf([], players, new Set(["alpha"])), [{name: "Alpha", x: 120, z: 648}]);
    assert.deepEqual(
        ownCandidatesOf([{name: "Charlie", x: 1, z: 2}], players, new Set(["alpha", "charlie"])),
        [
            {name: "Charlie", x: 1, z: 2},
            {name: "Alpha", x: 120, z: 648},
        ],
        "an owner's own event and its rows",
    );
});
