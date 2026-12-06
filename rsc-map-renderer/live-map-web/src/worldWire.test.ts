import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {deflateRawSync} from "node:zlib";
import {test} from "node:test";
import {decodeRow, emptyPoolMaps, type PoolKey, type WorldPoolMaps} from "./worldPools.ts";
import {applyWorldFrame, DEFLATED, FORMAT, HELLO, inflateFrame, TICK, UnknownFormat, WorldSocket} from "./worldWire.ts";

interface GoldenFrame {
    hex: string;
    rows: Record<"players" | "npcs" | "ground", unknown[][]> & Partial<Record<"objects" | "walls", unknown[][]>>;
    chat?: unknown[];
}

const golden = JSON.parse(readFileSync(new URL("./worldWire.golden.json", import.meta.url), "utf8")) as {
    frames: GoldenFrame[];
};
/** fastrsc's feed's golden frames, as its map's reader holds them after each (written by its GoldenFramesTest). */
const feedGolden = JSON.parse(readFileSync(new URL("./feedWire.golden.json", import.meta.url), "utf8")) as {
    frames: {
        hex: string;
        rows?: GoldenFrame["rows"];
        chat?: unknown[];
        bubbles?: unknown[];
        projectiles?: {fromNpc: boolean; from: number; toNpc: boolean; to: number; type: number}[];
        ticks?: {tick: number; micros: number; lateMicros: number; allocatedKib: number; players: number}[];
        memory?: {
            tick: number;
            usedKib: number;
            committedKib: number;
            collections: number;
            pausedMs: number;
            lastPauseMs: number;
        }[];
    }[];
};

function bytes(hex: string): Uint8Array {
    const out = new Uint8Array(hex.length / 2);
    for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    return out;
}

function rows(maps: WorldPoolMaps, cls: PoolKey): unknown[][] {
    return [...maps[cls].rows.entries()]
        .sort((a, b) => a[0] - b[0])
        .map(([, r]) => {
            let last = r.length - 1;
            while (last > 0 && r[last] == null) last--;
            return r.slice(0, last + 1);
        });
}

void test("the golden frames leave the rows the encoder's reader holds", () => {
    const maps = emptyPoolMaps();
    let ticks = 0;
    for (const f of golden.frames) {
        const b = bytes(f.hex);
        if (b[0] !== TICK) continue;
        const t = applyWorldFrame(maps, b);
        ticks++;
        assert.deepEqual(rows(maps, "players"), f.rows.players);
        assert.deepEqual(rows(maps, "npcs"), f.rows.npcs);
        assert.deepEqual(rows(maps, "groundItems"), f.rows.ground);
        assert.deepEqual(t.chat, f.chat ?? []);
    }
    assert.equal(ticks, 5);
    assert.equal(maps.players.entities.get(0), undefined, "Alpha's id renewed");
    const alpha = maps.players.entities.get(20);
    assert.ok(alpha);
    assert.equal(alpha.x, 400);
    assert.equal(alpha.dmgTick, 102);
    assert.equal(alpha.skulled, true);
    assert.equal(alpha.inCombat, true);
    assert.equal(alpha.msg, 'hello "all"', "the line over its head, which the chat carried");
    assert.deepEqual(maps.players.keys, [5, 14, 20]);
});

void test("fastrsc's feed frames leave the page what they leave its map's reader", () => {
    const maps = emptyPoolMaps();
    let ticks = 0;
    let bubbles = 0;
    let shots = 0;
    let timed = 0;
    for (const f of feedGolden.frames) {
        const b = bytes(f.hex);
        if (b[0] === HELLO) assert.equal(b[1], FORMAT);
        if (b[0] !== TICK) continue;
        const t = applyWorldFrame(maps, b);
        ticks++;
        assert.ok(f.rows);
        assert.deepEqual(rows(maps, "players"), f.rows.players, `tick ${t.tick}`);
        assert.deepEqual(rows(maps, "npcs"), f.rows.npcs, `tick ${t.tick}`);
        assert.deepEqual(rows(maps, "groundItems"), f.rows.ground, `tick ${t.tick}`);
        assert.deepEqual(rows(maps, "objects"), f.rows.objects ?? [], `tick ${t.tick}`);
        assert.deepEqual(rows(maps, "wallObjects"), f.rows.walls ?? [], `tick ${t.tick}`);
        assert.deepEqual(t.chat, f.chat ?? []);
        assert.deepEqual(t.bubbles, f.bubbles ?? [], `tick ${t.tick}`);
        assert.deepEqual(
            t.projectiles,
            (f.projectiles ?? []).map((p) => ({
                fromPool: p.fromNpc ? "npcs" : "players",
                from: p.from,
                toPool: p.toNpc ? "npcs" : "players",
                to: p.to,
                type: p.type,
            })),
            `tick ${t.tick}`,
        );
        // The service's reader writes an unknown as -1; the page holds it as null.
        const unknown = (v: number) => (v < 0 ? null : v);
        assert.deepEqual(
            t.ticks,
            (f.ticks ?? []).map((r) => ({...r, allocatedKib: unknown(r.allocatedKib), players: unknown(r.players)})),
            `tick ${t.tick}`,
        );
        assert.deepEqual(
            t.memory,
            (f.memory ?? []).map((m) => ({...m, lastPauseMs: unknown(m.lastPauseMs)})),
            `tick ${t.tick}`,
        );
        bubbles += t.bubbles.length;
        shots += t.projectiles.length;
        timed += t.ticks.length;
    }
    assert.ok(ticks >= 10, `${ticks} tick frames`);
    assert.equal(bubbles, 2, "the teleport's bubble and the telegrab's");
    assert.equal(shots, 2, "the arrow at the NPC and its spell back");
    assert.equal(timed, 4, "the four live ticks timed");
});

void test("a frame's bubbles, projectiles, ticks timed and memory read follow its chat, and the scenery's sections them", () => {
    const frames = feedGolden.frames.map((f) => bytes(f.hex)).filter((b) => b[0] === TICK);
    const full = frames[0];
    assert.deepEqual(
        [...full.subarray(full.length - 12)],
        new Array<number>(12).fill(0),
        "no bubble, no projectile, no tick timed, no memory read, and the scenery's two sections empty, four counts each",
    );
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), full.subarray(0, full.length - 8)), /ends early/);
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), Uint8Array.from([...full, 0])), /bytes after the frame/);
});

void test("a socket's hello names the game tick, or says it does not", async () => {
    const hello = bytes(feedGolden.frames[0].hex);
    assert.equal(hello[1], FORMAT);
    const wire = new WorldSocket();
    assert.equal(await wire.frame(hello), null);
    assert.equal(wire.tickMs, 640);
    // The tick's 640 ms are the hello's last two bytes.
    const unknown = Uint8Array.from([...hello.subarray(0, hello.length - 2), 0]);
    const none = new WorldSocket();
    assert.equal(await none.frame(unknown), null);
    assert.equal(none.tickMs, null);
});

void test("a step ranked past the rows held, or a row twice in a section, is refused", () => {
    const maps = emptyPoolMaps();
    const frames = golden.frames.map((f) => bytes(f.hex)).filter((b) => b[0] === TICK);
    applyWorldFrame(maps, frames[0]);
    const past = new Uint8Array([TICK, 0, 5, 0, 0, 2, 4, ...new Array<number>(21).fill(0)]);
    assert.throws(() => applyWorldFrame(maps, past), /rank 4 of 4 rows/);
    applyWorldFrame(maps, frames[0]);
    const twice = new Uint8Array([TICK, 0, 5, 1, 0, 0, 2, ...new Array<number>(21).fill(0)]);
    assert.throws(() => applyWorldFrame(maps, twice), /twice/);
    const nowhere = new Uint8Array([TICK, 0, 5, 0, 1, 7, ...new Array<number>(22).fill(0)]);
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), nowhere), /without a place/);
});

void test("a chat line's head holds six bits; one past them does not read", () => {
    const frame = new Uint8Array([TICK, 0, 5, ...new Array<number>(12).fill(0), 1, 0, 0x40]);
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), frame), /no such chat head: 64/);
});

void test("a step moves the row and turns it, and the frame says what it changed", () => {
    const maps = emptyPoolMaps();
    const frames = golden.frames.map((f) => bytes(f.hex)).filter((b) => b[0] === TICK);
    assert.deepEqual(applyWorldFrame(maps, frames[0]).full, true);
    const t = applyWorldFrame(maps, frames[1]);
    assert.deepEqual(t.changed.sort(), ["npcs", "players"]);
    assert.equal(maps.players.entities.get(0)?.x, 121);
    assert.equal(maps.players.entities.get(0)?.dir, 2);
    assert.equal(maps.npcs.entities.get(6)?.z, 601, "a step of a bitmap");
});

void test("a frame cut short or of another kind is refused", () => {
    const full = bytes(golden.frames[1].hex);
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), full.subarray(0, full.length - 1)));
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), bytes(golden.frames[0].hex)));
    assert.throws(() => applyWorldFrame(emptyPoolMaps(), bytes(golden.frames[2].hex)), /steps of 0 rows/);
});

void test("a deflated frame inflates to the frame", async () => {
    const full = bytes(golden.frames[1].hex);
    const deflated = new Uint8Array([DEFLATED, ...deflateRawSync(full)]);
    assert.deepEqual(await inflateFrame(deflated.buffer), full);
    assert.equal(await inflateFrame(full), full, "any other frame as it is");
    const maps = emptyPoolMaps();
    applyWorldFrame(maps, await inflateFrame(deflated));
    assert.deepEqual(rows(maps, "players"), golden.frames[1].rows.players);
    await assert.rejects(inflateFrame(deflated.subarray(0, deflated.length - 3)));
});

void test("a socket's hello of this page's format lets its ticks through", async () => {
    const hello = bytes(golden.frames[0].hex);
    assert.deepEqual([hello[0], hello[1]], [HELLO, FORMAT]);
    const tick = golden.frames.map((f) => bytes(f.hex)).find((b) => b[0] === TICK);
    assert.ok(tick);
    const wire = new WorldSocket();
    assert.equal(await wire.frame(hello), null);
    assert.equal(wire.world, 1);
    assert.deepEqual(await wire.frame(tick), tick);
});

void test("a socket of another format, or with no hello first, is refused before a frame is read", async () => {
    const hello = bytes(golden.frames[0].hex);
    for (const format of [FORMAT - 1, FORMAT + 1]) {
        const other = hello.slice();
        other[1] = format;
        await assert.rejects(
            new WorldSocket().frame(other),
            (e: unknown) => e instanceof UnknownFormat && e.format === format,
        );
    }
    const wide = new Uint8Array([HELLO, 0x80, 0x01, 0xff, 0xff]);
    await assert.rejects(new WorldSocket().frame(wide), (e: unknown) => e instanceof UnknownFormat && e.format === 128);
    const tick = golden.frames.map((f) => bytes(f.hex)).find((b) => b[0] === TICK);
    assert.ok(tick);
    await assert.rejects(
        new WorldSocket().frame(tick),
        (e: unknown) => e instanceof UnknownFormat && e.format === null,
    );
    const deflated = new Uint8Array([DEFLATED, ...deflateRawSync(tick)]);
    await assert.rejects(
        new WorldSocket().frame(deflated),
        (e: unknown) => e instanceof UnknownFormat && e.format === null,
    );
});

void test("a ground item staff are sent with the service's private mark (64) decodes as private, and no other", () => {
    const row = (flags: number | null) => [
        7,
        10,
        130,
        650,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        flags,
        5,
    ];
    assert.equal(decodeRow(row(64)).privateItem, true);
    assert.equal(decodeRow(row(64 | 1)).privateItem, true, "in the wilderness too");
    assert.equal(decodeRow(row(32)).privateItem, undefined, "a public one");
    assert.equal(decodeRow(row(null)).privateItem, undefined, "the public's rows, and the bot runner's");
});
