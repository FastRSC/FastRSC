import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {gunzipSync} from "node:zlib";
import {OwnView, VIEW_CUSTOM} from "../own/view.ts";
import type {Command} from "../stock/model.ts";
import {type Collision, type CollisionJson, layoutOf, SIDE} from "./collision.ts";
import type {WalkTarget} from "./types.ts";
import {ClientWorld, minimapWalk, walkCommand} from "./walk.ts";

const STOCK = new URL("../../../target/stock/", import.meta.url);

interface Packet {
    opcode: number;
    x: number;
    z: number;
    steps: [number, number][];
    bytes: number[];
}

type Step =
    {packet: number[]} | {frames: number} | {panelClosed: true} | {walk: (string | number)[]; packet: Packet | null};

/** walks.json: the client's own scenes, played into its own code (tools/stock-ui's Walks.java). */
interface WalksJson {
    scenes: {
        name: string;
        landscape: string;
        self: [number, number];
        steps: Step[];
        base: [number, number];
        collision: string;
        closed: boolean;
    }[];
}

const json = (name: string): unknown => JSON.parse(readFileSync(new URL(name, STOCK), "utf8"));

const defs = json("collision.json") as CollisionJson;

/** The landscape's collision as collisionLoad.ts gives it, every floor loaded; `held` floors none. */
function collisionOf(landscape: string, held: number[] = []): Collision {
    const floors = new Map<number, Uint8Array>();
    return {
        layout: layoutOf(defs, landscape),
        defs,
        floor(plane) {
            if (held.includes(plane)) return null;
            let f = floors.get(plane);
            if (f === undefined) {
                f = new Uint8Array(gunzipSync(readFileSync(new URL(`collision-${landscape}-${plane}.bin`, STOCK))));
                floors.set(plane, f);
            }
            return f;
        },
    };
}

function targetOf(world: ClientWorld, t: (string | number)[]): WalkTarget {
    const [kind, x, z, id, dir] = t as [string, number, number, number, number];
    switch (kind) {
        case "tile":
        case "minimap":
            return {kind: "tile", x, z};
        case "mob":
            return {kind: "mob", npc: t[1] === "npc", index: t[2] as number};
        case "item":
            return {kind, x, z};
        case "object": {
            const [, w, h] = world.objectDef(id) ?? [0, 1, 1];
            return {
                kind: "object",
                x,
                z,
                w: dir === 0 || dir === 4 ? w : h,
                h: dir === 0 || dir === 4 ? h : w,
                dir,
                id,
            };
        }
        case "boundary":
            return {kind: "boundary", x, z, dir, id};
    }
    throw new Error(`target ${t.join(" ")}`);
}

/** The packet `walk` is, as the client's stream frames it: its length, opcode, first tile and steps. */
function bytesOf(c: Command & {kind: "walk"}): number[] {
    const payload = [c.entity ? 16 : 187, c.x >> 8, c.x & 255, c.z >> 8, c.z & 255];
    for (const s of c.steps) payload.push(s.dx & 255, s.dz & 255);
    return [payload.length >> 8, payload.length & 255, ...payload];
}

function assertWalk(world: ClientWorld, target: (string | number)[], want: Packet | null): void {
    const t = targetOf(world, target);
    const got = target[0] === "minimap" && t.kind === "tile" ? minimapWalk(world, t) : walkCommand(world, t);
    const what = `walk ${target.join(" ")}`;
    if (want === null) {
        assert.equal(got, null, what);
        return;
    }
    assert.ok(got !== null && got.kind === "walk", what);
    assert.deepEqual(
        got,
        {
            kind: "walk",
            entity: want.opcode === 16,
            x: want.x,
            z: want.z,
            steps: want.steps.map(([dx, dz]) => ({dx, dz})),
        },
        what,
    );
    assert.deepEqual(bytesOf(got), want.bytes, what);
}

function assertFlags(world: ClientWorld, base: [number, number], collision: string): void {
    const want = Buffer.from(collision, "base64");
    for (let i = 0; i < SIDE * SIDE; i++) {
        const x = Math.floor(i / SIDE);
        const z = i % SIDE;
        assert.equal(world.flags[i], want[i], `the flags at ${x}, ${z} (${base[0] + x}, ${base[1] + z})`);
    }
}

const golden = json("walks.json") as WalksJson;

for (const scene of golden.scenes) {
    void test(`the client's walks: ${scene.name}`, () => {
        const world = new ClientWorld(collisionOf(scene.landscape));
        for (const [n, step] of scene.steps.entries()) {
            if ("walk" in step) {
                assertWalk(world, step.walk, step.packet);
            } else if ("frames" in step) {
                for (let k = 0; k < step.frames; k++) assert.ok(world.update());
            } else if ("panelClosed" in step) {
                world.screenClosed("appearance");
            } else {
                const [opcode, ...payload] = step.packet;
                world.receive(opcode, Uint8Array.from(payload));
                assert.ok(world.update(), `step ${n}`);
            }
        }
        assert.deepEqual([world.midRegionBaseX, world.midRegionBaseZ], scene.base, "the region's base");
        assert.equal(world.closed, scene.closed, "closed");
        assertFlags(world, scene.base, scene.collision);
    });
}

/** The packets that put up the stock client's own screens: death, appearance, recovery, contact. */
const SCREENS = [83, 59, 224, 232];

for (const name of ["death", "appearance"]) {
    void test(`a client without the stock screens takes clicks all through the ${name} scene`, () => {
        const scene = golden.scenes.find((s) => s.name === name);
        assert.ok(scene, name);
        const world = new ClientWorld(collisionOf(scene.landscape), 4, false);
        let screens = 0;
        for (const [n, step] of scene.steps.entries()) {
            if ("frames" in step) {
                for (let k = 0; k < step.frames; k++) assert.ok(world.update());
            } else if ("packet" in step && !("walk" in step)) {
                const [opcode, ...payload] = step.packet;
                world.receive(opcode, Uint8Array.from(payload));
                assert.ok(world.update(), `step ${n}`);
                if (SCREENS.includes(opcode)) {
                    screens++;
                    assert.ok(world.worldDrawn(), `step ${n}: drawn after packet ${opcode}`);
                }
            }
        }
        assert.ok(screens > 0, "the scene puts up a screen");
        assert.ok(world.worldDrawn(), "drawn at the end");
        assert.deepEqual([world.midRegionBaseX, world.midRegionBaseZ], scene.base, "the region's base");
    });
}

const walks = golden.scenes.flatMap((s) => s.steps.filter((t) => "walk" in t));

void test("the golden walks cover what the client does", () => {
    const kinds = new Set(walks.map((w) => w.walk[0]));
    for (const k of ["tile", "mob", "item", "object", "boundary", "minimap"]) assert.ok(kinds.has(k), k);
    assert.ok(
        walks.some((w) => w.packet === null),
        "a point the client cannot reach",
    );
    assert.ok(
        walks.some((w) => w.packet?.steps.length === 25),
        "a path of more turns than the packet carries",
    );
    assert.ok(
        walks.some((w) => w.packet?.opcode === 16 && w.packet.steps.length === 1 && w.packet.x % 5 === 0),
        "an entity on the character's tile, x a multiple of 5",
    );
    assert.ok(
        golden.scenes.some((s) => s.closed),
        "a packet the client throws on, which closes it",
    );
    const npcStep = golden.scenes.find((s) => s.name === "npc-step");
    const tiles = new Set(
        npcStep?.steps.flatMap((t) => ("walk" in t && t.packet !== null ? [`${t.packet.x},${t.packet.z}`] : [])),
    );
    assert.ok(tiles.size >= 4, "an NPC walked to at several tiles as it moves");
});

/** The custom client's view of a character at `x`, `y`, as a seed gives it (own/seed.ts). */
function seededView(x: number, y: number): OwnView {
    const opcodes = [191, 79, 234, 104, 48, 91, 99, 211, 255, 255, 255, 255];
    return new OwnView(
        10009,
        0,
        2,
        true,
        {
            framing: 0,
            view: VIEW_CUSTOM,
            opcodes,
            ownXBits: 11,
            npcIndexBits: 12,
            npcIdBits: 10,
            playerChat: 0,
            npcChat: 0,
        },
        {index: 1, x, y, sprite: 0},
    );
}

void test("a seed is taken up as the packets would lay it, then the view's packets are followed", () => {
    const scene = golden.scenes.find((s) => s.name === "lumbridge");
    assert.ok(scene);
    const view = seededView(...scene.self);
    for (const step of scene.steps) {
        if (!("packet" in step) || "walk" in step) continue;
        const [opcode, ...p] = step.packet;
        if (opcode !== 48 && opcode !== 91) continue;
        for (let i = 0; i + 4 < p.length; i += 5) {
            const id = (p[i] << 8) | p[i + 1];
            const tx = view.self.x + ((p[i + 2] << 24) >> 24);
            const ty = view.self.y + ((p[i + 3] << 24) >> 24);
            if (opcode === 48) view.sceneryAt(tx, ty, id, p[i + 4]);
            else view.boundaryAt(tx, ty, id, p[i + 4]);
        }
    }
    const world = new ClientWorld(collisionOf("custom"));
    world.follow(view);
    assert.ok(view.onPacket);
    assert.ok(world.update());
    assertFlags(world, scene.base, scene.collision);
    for (const step of scene.steps) {
        if ("walk" in step && step.walk[0] !== "mob") assertWalk(world, step.walk, step.packet);
    }
    assert.equal(walkCommand(world, {kind: "tile", x: 123, z: 657})?.kind, "walk");
    view.onPacket(48, Uint8Array.from([0, 1, 1, 0, 0]));
    assert.ok(world.update());
    assert.equal(walkCommand(world, {kind: "tile", x: 123, z: 657}), null, "a tree the view's packet laid");
});

void test("nothing is walked until the character's floor is in", () => {
    const held = [0];
    const world = new ClientWorld(collisionOf("custom", held));
    world.follow(seededView(122, 657));
    assert.equal(world.update(), false);
    assert.equal(walkCommand(world, {kind: "tile", x: 119, z: 657}), null);
    held.length = 0;
    assert.equal(world.update(), true);
    assert.equal(walkCommand(world, {kind: "tile", x: 119, z: 657})?.kind, "walk");
});
