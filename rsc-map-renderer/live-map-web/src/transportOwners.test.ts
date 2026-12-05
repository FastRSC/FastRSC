import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {gunzipSync} from "node:zlib";
import type {NpcSpawnInfo} from "../../viewer/src/api.ts";
import type {PickedEntity} from "../../viewer/src/picked.ts";
import {npcFocus, selectionOf, spawnsByIndex} from "../../viewer/src/npcFocus.ts";
import {boundaryCentre, footCentre, footprint} from "../../viewer/src/footprint.ts";
import {
    dotsToDraw,
    npcOwnerTiles,
    ownerKeyOf,
    ownerPick,
    ownerTiles,
    routesOf,
    transportOwners,
    type TransportOwners,
} from "../../viewer/src/transportOwners.ts";
import type {TransportPlace} from "../../viewer/src/transportPlaces.ts";
import {decodeTransports, type TransportsWire} from "../../viewer/src/transportWire.ts";

const place = (key: string, over: Partial<TransportPlace>): TransportPlace => ({
    key,
    kind: "stairs",
    title: key,
    x: 0,
    z: 0,
    floor: 0,
    object: null,
    npc: null,
    routes: [{action: "Climb up", x: 1, z: 945, fare: null, needs: null, from: {x: 0, z: 0}}],
    ...over,
});
const LADDER = place("ladder", {x: 704, z: 341, object: {id: 5, dir: 2}});
const SHIP = place("ship", {
    kind: "boat",
    title: "Captain Tobias",
    x: 324,
    z: 713,
    npc: 166,
    routes: [{action: "Talk to Captain Tobias", x: 324, z: 3, fare: "30 Coins", needs: null, from: {x: 0, z: 0}}],
});
const GATE = place("gate", {
    kind: "door",
    x: 92,
    z: 649,
    routes: [
        {action: "Open, heading east", x: 91, z: 649, fare: null, needs: null, from: {x: 92, z: 649}},
        {
            action: "Open, heading west",
            x: 93,
            z: 649,
            fare: null,
            needs: "Prince Ali Rescue stage 3+",
            from: {x: 92, z: 649},
        },
    ],
});
const CRATE = place("crate", {kind: "boat", title: "Stow away", x: 339, z: 706, routes: []});
const PLACES = [LADDER, SHIP, GATE, CRATE];
const SPAWNS: NpcSpawnInfo[] = [
    {serverIndex: 77, id: 166, name: "Captain Tobias", x: 325, z: 714, minX: 322, minZ: 711, maxX: 328, maxZ: 717},
];
const OWNERS = transportOwners(PLACES, SPAWNS, [{id: 57, x: 92, z: 649, dir: 1}]);
const NAMES = (kind: "object" | "boundary", id: number) => `${kind} ${id}`;
const FOOT = (_id: number, x: number, z: number) => ({x0: x, z0: z, x1: x, z1: z});
// The pick a click on the thing makes in a view, and the one a click on its dot makes, as selections.
const viaDot = (p: TransportPlace) => {
    const owner = OWNERS.ownerOf.get(p.key);
    assert.ok(owner, p.key);
    return selectionOf(ownerPick(owner, NAMES, FOOT), spawnsByIndex(SPAWNS));
};
const thing = (t: PickedEntity) => selectionOf(t, spawnsByIndex(SPAWNS));
const routeKeys = (sel: ReturnType<typeof thing>) => routesOf(OWNERS, sel).map((r) => `${r.place.key}#${r.index}`);

void test("an object's routes are in its own inspector, picked on the map or by its dot", () => {
    const clicked = thing({
        kind: "object",
        name: "Ladder",
        npcId: 5,
        inCombat: false,
        dir: 2,
        at: {x: 704, z: 341},
        foot: {x0: 704, z0: 341, x1: 704, z1: 341},
    });
    assert.deepEqual(routeKeys(clicked), ["ladder#0"]);
    assert.deepEqual(routeKeys(viaDot(LADDER)), ["ladder#0"]);
    assert.equal(ownerKeyOf(clicked), ownerKeyOf(viaDot(LADDER)));
});

void test("an NPC's routes are its own, through its focus, live or by its dot", () => {
    assert.deepEqual(routeKeys({npc: npcFocus(77)}), ["ship#0"]);
    const dot = viaDot(SHIP);
    assert.deepEqual(dot, {npc: npcFocus(77)});
    assert.deepEqual(
        routeKeys(thing({kind: "npc", name: "Captain Tobias", npcId: 166, serverIndex: 77, inCombat: false})),
        ["ship#0"],
    );
});

void test("a wall's routes are its own; a place with nothing to hold it is picked alone", () => {
    const wall = thing({kind: "boundary", name: "Gate", npcId: 57, inCombat: false, dir: 1, at: {x: 92, z: 649}});
    assert.deepEqual(routeKeys(wall), ["gate#0", "gate#1"]);
    assert.deepEqual(routeKeys(viaDot(GATE)), ["gate#0", "gate#1"]);
    assert.equal(viaDot(CRATE)?.thing?.kind, "place");
    assert.equal(ownerKeyOf(viaDot(CRATE)), OWNERS.ownerOf.get("crate")?.key);
});

void test("a click gives the same routes with the layer on or off: they are the thing's, not the layer's", () => {
    // Nothing in the owners or the routes reads the layer: the drawn set is the only thing it changes.
    const sel = {npc: npcFocus(77)};
    const on = dotsToDraw(OWNERS, true, [null, null, ownerKeyOf(sel)]);
    const off = dotsToDraw(OWNERS, false, [null, null, ownerKeyOf(sel)]);
    assert.equal(on.flatMap((d) => d.places).length, PLACES.length);
    assert.deepEqual(
        off.flatMap((d) => d.places.map((p) => p.key)),
        ["ship"],
    );
    assert.deepEqual(routeKeys(sel), ["ship#0"]);
});

void test("with the layer off, what is hovered shows its dot and lines, and what is selected keeps them", () => {
    const ladder = ownerKeyOf(viaDot(LADDER));
    const gate = ownerKeyOf(viaDot(GATE));
    assert.deepEqual(
        dotsToDraw(OWNERS, false, [ladder, null, null]).flatMap((d) => d.places.map((p) => p.key)),
        ["ladder"],
    );
    assert.deepEqual(
        dotsToDraw(OWNERS, false, [ladder, null, gate]).flatMap((d) => d.places.map((p) => p.key)),
        ["ladder", "gate"],
    );
    assert.deepEqual(
        dotsToDraw(OWNERS, false, [null, null, gate]).flatMap((d) => d.places.map((p) => p.key)),
        ["gate"],
    );
    assert.deepEqual(dotsToDraw(OWNERS, false, [null, null, null]), []);
});

void test("an owner is one dot holding every route it has, coloured by its kind or neutral when they mix", () => {
    const owners = transportOwners(
        [
            place("ladder-up", {x: 50, z: 50, object: {id: 9, dir: 0}}),
            place("ladder-down", {x: 50, z: 50, kind: "teleport", object: {id: 9, dir: 0}}),
            place("guard", {x: 50, z: 50, kind: "door", npc: 166}),
            place("crate", {x: 70, z: 70, kind: "boat", title: "Stow away"}),
            place("crate-again", {x: 70, z: 70, kind: "boat", title: "Hide in the crate"}),
        ],
        [{serverIndex: 1, id: 166, name: "Guard", x: 50, z: 50, minX: 48, minZ: 48, maxX: 52, maxZ: 52}],
        [],
    );
    const at = (d: {x: number; z: number}) => `${d.x.toFixed(2)},${d.z.toFixed(2)}`;
    assert.equal(owners.dots.length, 3, "the ladder, its guard and the crate");
    const dot = (prefix: string) => {
        const d = owners.dots.filter((x) => x.key.startsWith(prefix));
        assert.equal(d.length, 1, prefix);
        return d[0];
    };
    const ladder = dot("obj:");
    assert.deepEqual(
        ladder.places.map((p) => p.key),
        ["ladder-up", "ladder-down"],
    );
    assert.equal(ladder.kind, null, "a ladder of two kinds is neutral");
    const crate = dot("place:");
    assert.equal(crate.places.length, 2, "the bare places of one tile are one dot");
    assert.equal(crate.kind, "boat");
    const guard = dot("npc:");
    assert.notEqual(at(ladder), at(guard), "the guard on the ladder's tile is drawn beside it, not over it");
});

// Each world's baked transports with the spawns and doors that own them.
function baked(world: string): TransportOwners {
    const dir = new URL(`./testdata/transports/${world}/`, import.meta.url);
    const read = (f: string): unknown => JSON.parse(gunzipSync(readFileSync(new URL(f, dir))).toString("utf8"));
    const places = decodeTransports(read("transports.json.gz") as TransportsWire);
    const spawns = read("npc-spawns.json.gz") as NpcSpawnInfo[];
    const doors = (read("doorlib.json.gz") as {doors: {id: number; cmd1?: string}[]}).doors;
    const workable = new Set(doors.filter((d) => d.cmd1 != null).map((d) => d.id));
    const walls = (
        read("boundaries.json.gz") as {boundaries: {id: number; x: number; z: number; floor: number; dir: number}[]}
    ).boundaries
        .filter((b) => workable.has(b.id))
        .map((b) => ({id: b.id, x: b.x, z: b.z + b.floor * 944, dir: b.dir}));
    return transportOwners(places, spawns, walls);
}

for (const world of ["authentic", "coleslaw"]) {
    void test(`no two transport dots of ${world} sit at one point of a floor`, () => {
        const owners = baked(world);
        assert.ok(owners.dots.length > 1000, `${owners.dots.length} dots`);
        const seen = new Map<string, string>();
        for (const d of owners.dots) {
            const at = `${d.floor}:${d.x.toFixed(3)},${d.z.toFixed(3)}`;
            assert.equal(seen.get(at), undefined, `${d.id} sits on ${seen.get(at)} at ${at}`);
            seen.set(at, d.id);
        }
        // Every route is drawn by one dot of its owner's.
        const drawn = new Map<string, number>();
        for (const d of owners.dots) {
            for (const r of d.routes) {
                const k = `${r.place.key}#${r.index}`;
                drawn.set(k, (drawn.get(k) ?? 0) + 1);
                assert.equal(owners.ownerOf.get(r.place.key)?.key, d.key, `${k} under another owner`);
            }
        }
        const routes = [...owners.placesOf.values()].flat().reduce((n, p) => n + p.routes.length, 0);
        assert.equal(drawn.size, routes, "every route has a dot");
        assert.ok(
            [...drawn.values()].every((n) => n === 1),
            "and only one",
        );
        // The doors and gates crossed both ways have a dot on each side.
        const sided = [...owners.dotsOf.values()].filter((ds) => ds.length > 1).length;
        assert.ok(sided > 100, `${sided} two-sided crossings`);
    });
}

// Objects of every size the map holds, by their definition's w × h.
const SIZES: [number, number][] = [
    [1, 1],
    [2, 1],
    [1, 2],
    [2, 2],
    [3, 3],
];

void test("an object's dot, follow and hover are at its turned footprint's middle, and every tile it covers is its", () => {
    for (const [w, h] of SIZES) {
        for (let dir = 0; dir < 8; dir++) {
            const turned = dir !== 0 && dir !== 4;
            const fw = turned ? h : w;
            const fh = turned ? w : h;
            const p = place("o", {x: 100, z: 200, object: {id: 7, dir}});
            const owners = transportOwners([p], [], [], (_id, x, z, d) => footprint(x, z, d, w, h));
            const owner = `obj:100,200,7`;
            const what = `${w}×${h} at ${dir}`;
            const middle = {x: 100 + (fw - 1) / 2, z: 200 + (fh - 1) / 2};
            assert.deepEqual(footCentre(footprint(100, 200, dir, w, h)), middle, what);
            const dot = owners.dotOf.get(owner);
            assert.deepEqual(dot && {x: dot.x, z: dot.z}, middle, `${what}: the dot`);
            const tiles = ownerTiles(owners, (_id, x, z, d) => footprint(x, z, d, w, h));
            assert.equal(tiles.size, fw * fh, what);
            for (let x = 100; x < 100 + fw; x++) {
                for (let z = 200; z < 200 + fh; z++) {
                    assert.equal(tiles.get(`${x},${z}`)?.key, "o", `${what}: ${x},${z}`);
                }
            }
        }
    }
    // A 2×2 at its shared corner, a 1×2 gate at its long side's middle.
    assert.deepEqual(footCentre(footprint(10, 10, 0, 2, 2)), {x: 10.5, z: 10.5});
    assert.deepEqual(footCentre(footprint(10, 10, 2, 2, 1)), {x: 10, z: 10.5});
});

const way = (from: {x: number; z: number}, x: number, z: number, action: string) => ({
    action,
    x,
    z,
    fare: null,
    needs: null,
    from,
});

void test("a door is a dot on each side it is taken from, each drawing the way taken there; both tiles are its", () => {
    for (const [dir, other] of [
        [0, {x: 50, z: 59}],
        [1, {x: 49, z: 60}],
    ] as const) {
        const here = {x: 50, z: 60};
        const door = place("d", {
            kind: "door",
            x: 50,
            z: 60,
            routes: [way(here, other.x, other.z, "Open"), way(other, here.x, here.z, "Open")],
        });
        const owners = transportOwners([door], [], [{x: 50, z: 60, id: 2, dir}]);
        const dots = owners.dotsOf.get("wall:50,60") ?? [];
        assert.deepEqual(
            dots.map((d) => ({x: d.x, z: d.z, routes: d.routes.map((r) => r.index)})),
            [
                {...here, routes: [0]},
                {...other, routes: [1]},
            ],
            `dir ${dir}`,
        );
        assert.ok(
            dots.every((d) => d.key === "wall:50,60" && d.places[0] === door),
            "one door, its every route",
        );
        assert.notEqual(dots[0].id, dots[1].id);
        // One side hovered draws that side's dot and way alone; the door named, both.
        assert.deepEqual(
            dotsToDraw(owners, false, [dots[1].id, null]).map((d) => d.id),
            [dots[1].id],
        );
        assert.deepEqual(dotsToDraw(owners, false, [dots[0].id, "wall:50,60"]).length, 2);
        const tiles = ownerTiles(owners, (_id, x, z) => footprint(x, z, 0, 1, 1));
        assert.deepEqual([...tiles.keys()].sort(), ["50,60", `${other.x},${other.z}`].sort(), `dir ${dir}`);
        // Its middle, between the two, is where its card is anchored.
        const c = boundaryCentre(50, 60, dir);
        assert.deepEqual({x: (dots[0].x + dots[1].x) / 2, z: (dots[0].z + dots[1].z) / 2}, c);
    }
});

void test("a gate whose ways share a side is one dot there; a ladder is one dot at its middle", () => {
    // The Al Kharid toll gate: paid and free once the quest is done, each way, from the two sides.
    const lumbridge = {x: 92, z: 649};
    const alKharid = {x: 91, z: 649};
    const gate = place("g", {
        kind: "door",
        x: 92,
        z: 649,
        object: {id: 180, dir: 0},
        routes: [
            way(lumbridge, 91, 649, "Pay toll, heading east"),
            way(alKharid, 92, 649, "Pay toll, heading west"),
            way(lumbridge, 90, 649, "Walk through, heading east"),
            way(alKharid, 93, 649, "Walk through, heading west"),
        ],
    });
    const ladder = place("l", {x: 139, z: 648, object: {id: 5, dir: 0}});
    const owners = transportOwners([gate, ladder], [], [], (_id, x, z) => footprint(x, z, 0, 1, 2));
    const sides = owners.dotsOf.get("obj:92,649,180") ?? [];
    assert.deepEqual(
        sides.map((d) => [d.x, d.z, d.routes.map((r) => r.index)]),
        [
            [92, 649, [0, 2]],
            [91, 649, [1, 3]],
        ],
    );
    const tiles = ownerTiles(owners, (_id, x, z) => footprint(x, z, 0, 1, 2));
    assert.equal(tiles.get("92,649")?.key, "g");
    assert.equal(tiles.get("91,649")?.key, "g", "the side the gate's object does not stand on is its too");
    const rungs = owners.dotsOf.get("obj:139,648,5") ?? [];
    assert.deepEqual(
        rungs.map((d) => [d.x, d.z, d.id]),
        [[139, 648.5, "obj:139,648,5"]],
    );
    assert.equal(new Set(owners.dots.map((d) => `${d.x},${d.z}`)).size, owners.dots.length, "no two on one point");
});

void test("an NPC's tile is where it stands", () => {
    const ferry = place("f", {kind: "boat", x: 30, z: 40, npc: 9});
    const spawn = {serverIndex: 4, id: 9, x: 30, z: 40, minX: 28, maxX: 32, minZ: 38, maxZ: 42} as NpcSpawnInfo;
    const owners = transportOwners([ferry], [spawn], []);
    const at = npcOwnerTiles(owners, [
        {serverIndex: 4, x: 31, z: 41},
        {serverIndex: 5, x: 30, z: 40},
    ]);
    assert.deepEqual([...at], [["31,41", "npc:4"]], "where it stands now, and no NPC without ways on");
});
