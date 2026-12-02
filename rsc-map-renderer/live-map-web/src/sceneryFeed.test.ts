import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {applyWorldDelta, emptyPoolMaps, type PoolKey, type WorldDeltaWire, type WorldPoolMaps} from "./worldPools.ts";
import {applyWorldFrame, FORMAT, WorldSocket} from "./worldWire.ts";

/**
 * fastrsc's world feed's golden walk with live scenery (its WorldFeedGoldenTest): each frame binary, of format 7, a
 * line of hex after its length, and the same frame as the feed's JSON, a line of ndjson.
 */
const hex = readFileSync(new URL("./sceneryFeed.golden.hex", import.meta.url), "utf8")
    .split("\n")
    .filter(Boolean);
const json = readFileSync(new URL("./sceneryFeed.golden.ndjson", import.meta.url), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((l) => JSON.parse(l) as {e: string; d: WorldDeltaWire & {tick?: number}});

const POOLS: PoolKey[] = ["players", "npcs", "groundItems", "objects", "wallObjects"];

/** A line's frame, after its length. */
function frame(line: string): Uint8Array {
    const b = new Uint8Array(line.length / 2);
    for (let i = 0; i < b.length; i++) b[i] = parseInt(line.slice(i * 2, i * 2 + 2), 16);
    let at = 0;
    while (b[at] & 0x80) at++;
    return b.subarray(at + 1);
}

function entities(maps: WorldPoolMaps, pool: PoolKey): unknown[] {
    return [...maps[pool].entities.values()].sort(
        (a, b) => (a as {serverIndex: number}).serverIndex - (b as {serverIndex: number}).serverIndex,
    );
}

void test("a format 7 feed's frames leave the page's pools as its JSON frames do, the scenery's among them", async () => {
    assert.equal(hex.length, json.length);
    const socket = new WorldSocket();
    const binary = emptyPoolMaps();
    const text = emptyPoolMaps();
    let scenery = 0;
    for (let i = 0; i < hex.length; i++) {
        const f = await socket.frame(frame(hex[i]));
        if (f === null) {
            assert.equal(socket.format, FORMAT);
            continue;
        }
        const t = applyWorldFrame(binary, f, socket.format);
        assert.equal(t.tick, json[i].d.tick);
        applyWorldDelta(text, json[i].d);
        for (const pool of POOLS)
            assert.deepStrictEqual(entities(binary, pool), entities(text, pool), `${pool} at ${i}`);
        scenery += binary.objects.entities.size + binary.wallObjects.entities.size;
    }
    assert.ok(scenery > 0, "the walk shows live scenery");
});

/** A tick frame of format 7 with no mob, chat, bubble, tick or memory record, and `walls` as its walls' section. */
function frame7(tick: number, full: boolean, walls: number[]): Uint8Array {
    const empty = [0, 0, 0, 0];
    return Uint8Array.from([2, full ? 1 : 0, tick, ...empty, ...empty, ...empty, 0, 0, 0, 0, ...empty, ...walls]);
}

void test("a wall's id patched to -1 reads as the map's own gone, and a full frame without scenery clears it", async () => {
    const socket = new WorldSocket();
    const maps = emptyPoolMaps();
    for (const line of hex) {
        const f = await socket.frame(frame(line));
        if (f !== null) applyWorldFrame(maps, f, socket.format);
    }
    const [door] = [...maps.wallObjects.entities.values()];
    assert.ok(door);
    // The walls' one row by rank 0: a head of nothing but the mask's columns, then the id's column, nint(-1) = 2.
    const t = applyWorldFrame(maps, frame7(120, false, [0, 0, 0, 1, 0, 0x80, 1, 2]), socket.format);
    assert.deepEqual(t.changed, ["wallObjects"]);
    assert.equal([...maps.wallObjects.entities.values()][0].id, -1);
    applyWorldFrame(maps, frame7(121, true, [0, 0, 0, 0]), socket.format);
    assert.equal(maps.wallObjects.entities.size + maps.objects.entities.size, 0);
});
