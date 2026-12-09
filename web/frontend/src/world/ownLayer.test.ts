import assert from "node:assert/strict";
import {test} from "node:test";
import type {LiveFeedHandler, MapEntity, WireChat, WireTick, WorldPoolMaps, WorldPools} from "@livemap";
import {type LayerCodec, NO_LAYER, OWN, type OwnLayerSink, ownLayerTransport, withOwnLayer} from "./ownLayer.ts";

function player(key: number, name: string | null, x = 0): MapEntity {
    return {serverIndex: key, id: 0, name, x, z: 0, inCombat: false};
}

function emptyMaps(): WorldPoolMaps {
    const pool = () => ({entities: new Map<number, MapEntity>(), rows: new Map<number, unknown[]>()});
    return {npcs: pool(), players: pool(), objects: pool(), wallObjects: pool(), groundItems: pool()};
}

const HI: WireChat = {
    kind: "public",
    from: "p7",
    index: 7,
    to: null,
    text: "hi",
    seq: 1,
    at: 0,
    distant: false,
    heard: [],
};

/** A frame of the fake codec: `[2, key, said]`, the player at `key` named `p<key>`, saying a line when `said` is 1. */
const codec: LayerCodec = {
    empty: emptyMaps,
    inflate: (frame) => Promise.resolve(frame),
    apply(maps, frame): WireTick {
        if (frame[0] !== 2) throw new Error("not a tick frame");
        const key = frame[1];
        maps.players.entities.set(key, player(key, `p${key}`));
        const chat = frame[2] === 1 ? [HI] : [];
        return {tick: 1, full: false, changed: ["players"], chat, bubbles: [], projectiles: [], ticks: [], memory: []};
    },
};

function harness() {
    const publicFrames: string[] = [];
    const worlds: WorldPools[] = [];
    const lines: string[] = [];
    let restarts = 0;
    let handler: LiveFeedHandler | null = null;
    const sink: OwnLayerSink = {
        world: (p) => worlds.push(p),
        chat: (_t, l) => lines.push(...l.map((c) => c.text)),
        bubbles: () => undefined,
        projectiles: () => undefined,
    };
    const transport = ownLayerTransport(
        (_args, h) => {
            handler = h;
            return {send: () => undefined, restart: () => restarts++, close: () => undefined};
        },
        codec,
        () => sink,
    );
    transport(() => ({}), {
        opened: () => undefined,
        event: () => undefined,
        binary: (f) => publicFrames.push([...new Uint8Array(f)].join(",")),
        closed: () => undefined,
    });
    const feed = (): LiveFeedHandler => {
        if (handler === null) throw new Error("the transport was not opened");
        return handler;
    };
    return {
        publicFrames,
        worlds,
        lines,
        restarts: () => restarts,
        send: (...bytes: number[]) => feed().binary(new Uint8Array(bytes).buffer),
        settled: () => new Promise((r) => setTimeout(r, 0)),
        opened: () => feed().opened(),
        keys: () => (worlds.at(-1)?.players ?? []).map((p) => p.serverIndex),
    };
}

void test("a layer's frames go to its own pools and lines, the public's on to the map", async () => {
    const h = harness();
    h.send(1, 9);
    h.send(2, 5);
    h.send(OWN, 2, 7, 1);
    await h.settled();
    assert.deepEqual(h.publicFrames, ["1,9", "2,5"]);
    assert.deepEqual(h.keys(), [7]);
    assert.deepEqual(h.lines, ["hi"]);
});

void test("a hello clears the layer: the next world's seed brings its own", async () => {
    const h = harness();
    h.send(OWN, 2, 7, 0);
    await h.settled();
    h.send(1, 9);
    assert.equal(h.worlds.at(-1), NO_LAYER, "cleared as the hello comes, before any frame of the new world");
    h.send(OWN, 2, 8, 0);
    await h.settled();
    assert.deepEqual(h.keys(), [8], "nothing of the world before");
});

void test("a layer's frame that does not read restarts the feed; nothing lands until it opens again", async () => {
    const h = harness();
    h.send(OWN, 9, 9);
    await h.settled();
    h.send(OWN, 2, 7, 0);
    await h.settled();
    assert.equal(h.restarts(), 1);
    assert.equal(h.worlds.length, 0);
    h.opened();
    h.send(OWN, 2, 7, 0);
    await h.settled();
    assert.deepEqual(h.keys(), [7]);
});

void test("a layer's rows go over the public map's by key, its own after", () => {
    const shown: WorldPools = {...NO_LAYER, players: [player(1, null, 10), player(2, null, 20)]};
    const own: WorldPools = {...NO_LAYER, players: [player(2, "Bob", 21), player(3, "Ann", 30)]};
    const rows = withOwnLayer(shown, own).players.map((p) => `${p.serverIndex} ${p.name} ${p.x}`);
    assert.deepEqual(rows, ["1 null 10", "2 Bob 21", "3 Ann 30"]);
    assert.equal(withOwnLayer(shown, NO_LAYER), shown, "no layer: the public map as it is");
});
