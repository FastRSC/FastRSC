import {test} from "node:test";
import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import type {MapEntity, WorldPools} from "@rsc-map-renderer/livemap";
import {chatBoxLines, drawnBubbles, drawnShots, drawnWorld} from "../ownWorld.ts";
import {decoderOf} from "./streams.ts";
import {readSeed} from "./seed.ts";
import type {OwnView} from "./view.ts";

/**
 * The owner layer's content through the streams that replace it (the server's `OwnStreamParityTest` writes the files):
 * per view encoding, two characters' streams decoded and drawn as the page draws them over an empty public world show
 * each tick what the layer showed: the players each one's client holds, by name and combat level, and no other; the
 * NPCs, ground items, scenery and boundaries it holds, and none beyond; the lines over heads and in the chat box; the
 * bubbles, hits, projectiles and teleport bubbles. A deliberate deviation (design §2, D-map-link).
 */

const PARITY = new URL("./parity/", import.meta.url);

interface Expect {
    players: {name: string; x: number; y: number; combat: number}[];
    npcs: number[][];
    items: number[][];
    scenery: number[][];
    boundaries: number[][];
    said: {name: string; text: string}[];
    npcSaid: {x: number; y: number; text: string}[];
    box: {kind: string; from: string; text: string}[];
    bubbles: {name: string; id: number}[];
    hits: {name: string; dmg: number; hp: number; max: number}[];
    shots: {from: string; to: string; sprite: number}[];
    teleports: {x: number; z: number; kind: number}[];
}

interface Parity {
    version: number;
    family: string;
    npcNames: Record<string, string>;
    absent: {npcs: number[][]; items: number[][]; scenery: number[][]};
    seeds: string[];
    seedExpect: Expect;
    ticks: {bytes: string[]; expect: Expect}[];
}

const EMPTY: WorldPools = {players: [], npcs: [], objects: [], wallObjects: [], groundItems: []};

const fold = (n: string) =>
    n
        .toLowerCase()
        .replace(/[^a-z0-9]/g, " ")
        .trim();

const bytes = (b64: string) => new Uint8Array(Buffer.from(b64, "base64"));

const has = (rows: readonly MapEntity[], x: number, z: number, id: number, dir?: number) =>
    rows.some((r) => r.x === x && r.z === z && r.id === id && (dir === undefined || r.dir === dir));

const byKey = <T>(rows: T[], key: (t: T) => string) => rows.map(key).sort();

function check(views: OwnView[], p: Parity, want: Expect, where: string): void {
    const drawn = drawnWorld(
        EMPTY,
        views.map((view) => ({view, tickOffset: 0})),
    );
    const named = new Map<string, MapEntity>();
    for (const r of drawn.players) if (r.name != null) named.set(fold(r.name), r);
    assert.deepEqual(
        [...named.keys()].sort(),
        want.players.map((pl) => fold(pl.name)).sort(),
        `${where}: the players shown by name`,
    );
    for (const pl of want.players) {
        const r = named.get(fold(pl.name));
        assert.deepEqual([r?.x, r?.z, r?.combatLvl], [pl.x, pl.y, pl.combat], `${where}: ${pl.name}`);
    }
    for (const [x, y, id] of want.npcs) assert.ok(has(drawn.npcs, x, y, id), `${where}: the NPC at ${x},${y}`);
    for (const [x, y] of p.absent.npcs)
        assert.ok(!drawn.npcs.some((n) => n.x === x && n.z === y), `${where}: no NPC at ${x},${y}`);
    for (const [x, y, id] of want.items) assert.ok(has(drawn.groundItems, x, y, id), `${where}: the item at ${x},${y}`);
    for (const [x, y, id] of p.absent.items)
        assert.ok(!has(drawn.groundItems, x, y, id), `${where}: no item at ${x},${y}`);
    for (const [x, y, id] of want.scenery)
        assert.ok(has(drawn.objects, x, y, id), `${where}: the scenery at ${x},${y}`);
    for (const [x, y, id] of p.absent.scenery)
        assert.ok(!has(drawn.objects, x, y, id), `${where}: no scenery at ${x},${y}`);
    for (const [x, y, id, dir] of want.boundaries) {
        assert.ok(has(drawn.wallObjects, x, y, id, dir), `${where}: the boundary at ${x},${y}`);
    }

    for (const s of want.said) assert.equal(named.get(fold(s.name))?.msg, s.text, `${where}: ${s.name}'s line`);
    for (const s of want.npcSaid) {
        assert.ok(
            drawn.npcs.some((n) => n.x === s.x && n.z === s.y && n.msg === s.text),
            `${where}: the NPC's line`,
        );
    }
    for (const b of want.bubbles) assert.equal(named.get(fold(b.name))?.bubble, b.id, `${where}: ${b.name}'s bubble`);
    for (const h of want.hits) {
        const r = named.get(fold(h.name));
        assert.deepEqual([r?.dmg, r?.hp, r?.maxHp], [h.dmg, h.hp, h.max], `${where}: ${h.name}'s hits`);
    }

    const npcName = (id: number) => p.npcNames[String(id)] ?? null;
    assert.deepEqual(
        byKey(
            views.flatMap((v) => chatBoxLines(v, npcName)),
            (l) => `${l.kind} ${fold(l.from)}: ${l.text}`,
        ),
        byKey(want.box, (l) => `${l.kind} ${fold(l.from)}: ${l.text}`),
        `${where}: the chat box`,
    );

    const label = (npc: boolean, key: number) => {
        if (npc) {
            const n = drawn.npcs.find((r) => r.serverIndex === key);
            return n ? `npc:${n.x},${n.z}` : `npc?${key}`;
        }
        const r = drawn.players.find((q) => q.serverIndex === key);
        return r?.name != null ? fold(r.name) : `player?${key}`;
    };
    const shots = views.flatMap((v) => drawnShots(EMPTY, v));
    assert.deepEqual(
        byKey(shots, (s) => `${label(s.fromNpc, s.from)} ${label(s.toNpc, s.to)} ${s.type}`),
        byKey(
            want.shots,
            (s) =>
                `${s.from.startsWith("npc:") ? s.from : fold(s.from)} ${s.to.startsWith("npc:") ? s.to : fold(s.to)} ${s.sprite}`,
        ),
        `${where}: the projectiles`,
    );
    assert.deepEqual(
        views.flatMap((v) => drawnBubbles(v)),
        want.teleports,
        `${where}: the teleport bubbles`,
    );
}

const files = readdirSync(PARITY).filter((f) => f.endsWith(".json"));

void test("there is a parity scenario for each view encoding", () => {
    assert.ok(files.length >= 5, `${files.length} parity files`);
});

for (const f of files) {
    void test(`the owner layer's content through ${f}'s streams`, () => {
        const p = JSON.parse(readFileSync(new URL(f, PARITY), "utf8")) as Parity;
        const views = p.seeds.map((s) => readSeed(bytes(s)));
        check(views, p, p.seedExpect, "the seeds");
        p.ticks.forEach((t, i) => {
            views.forEach((v, c) => v.apply(bytes(t.bytes[c]), decoderOf(v.layout.view)));
            check(views, p, t.expect, `tick ${i + 1}`);
        });
    });
}
