import assert from "node:assert/strict";
import {test} from "node:test";
import {dotAt, MinimapTab, regionAt} from "./minimap.ts";
import {emptyModel, type Command, type GuiModel, type MinimapView} from "./model.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {minimapTerrain, tileColours} from "./terrain.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

function view(over: Partial<MinimapView> = {}): MinimapView {
    return {
        self: {x: 120, z: 648},
        rotation: 128,
        npcs: [{x: 123, z: 650}],
        players: [
            {x: 118, z: 646, friend: false},
            {x: 121, z: 645, friend: true},
        ],
        items: [{x: 120, z: 652}],
        objects: [{x: 115, z: 648}],
        ...over,
    };
}

/** One frame of the tab with the pointer at `x`, `y` and `click`; the surface and the commands sent. */
function frame(
    tab: MinimapTab,
    model: GuiModel,
    x = -1,
    y = -1,
    click = 0,
): {s: Surface; sent: Command[]; click: number} {
    const sent: Command[] = [];
    const s = new Surface(W, H, stockAssets().fonts);
    const f: Frame = {
        s,
        a: stockAssets(),
        model,
        host: {num: String, command: (c) => sent.push(c)},
        pointer: {x, y, down: 0},
        click,
        menu: () => undefined,
    };
    tab.draw(f);
    return {s, sent, click: f.click};
}

const model = (over: Partial<GuiModel> = {}): GuiModel => ({...emptyModel(() => null), ...over});

void test("a click on a tile's dot walks to that tile, the camera turned any way", () => {
    for (const rotation of [0, 37, 64, 128, 200, 255]) {
        const v = view({rotation});
        for (const [dx, dz] of [
            [0, 0],
            [1, 0],
            [0, -1],
            [-7, 5],
            [12, 11],
            [-14, -9],
        ]) {
            const p = dotAt(W, rotation, dx * 128, dz * 128);
            const {sent} = frame(new MinimapTab(), model({minimap: v}), p.x, p.y, 1);
            assert.deepEqual(
                sent,
                [{kind: "walk_minimap", x: v.self.x + dx, z: v.self.z + dz}],
                `rotation ${rotation}, ${dx}, ${dz}`,
            );
        }
    }
});

void test("north is up at the client's camera rotation of 128: a tile west, x up, is left; south, z up, is down", () => {
    const here = dotAt(W, 128, 0, 0);
    const west = dotAt(W, 128, 5 * 128, 0);
    const south = dotAt(W, 128, 0, 5 * 128);
    assert.ok(west.x < here.x && west.y === here.y);
    assert.ok(south.y > here.y && south.x === here.x);
});

void test("the tab draws its dots, the character's circle and the compass, with and without a view or terrain", () => {
    const empty = frame(new MinimapTab(), model());
    assert.equal(empty.s.cover[(36 + 76) * W + W - 159 + 78], 256, "the black box");
    assert.equal(empty.s.pixels[(36 + 76) * W + W - 159 + 78], 0);

    const black = new Int32Array(1008 * 944);
    const terrain = minimapTerrain(() => black.fill(0x204020), 1008, 944);
    const v = view();
    for (const m of [model({minimap: v}), model({minimap: v, terrain}), model({minimap: v, terrain: () => null})]) {
        const {s} = frame(new MinimapTab(), m);
        const npc = dotAt(W, v.rotation, 3 * 128, 2 * 128);
        assert.equal(s.pixels[npc.y * W + npc.x], 0xffff00, "an NPC yellow");
        const friend = dotAt(W, v.rotation, 128, -3 * 128);
        assert.equal(s.pixels[friend.y * W + friend.x], 0x00ff00, "a friend green");
        const object = dotAt(W, v.rotation, -5 * 128, 0);
        assert.equal(s.pixels[object.y * W + object.x], 0x00ffff, "an object cyan");
        // drawCircle at 255 of 256 over the opaque terrain or box.
        assert.equal(s.pixels[(36 + 76) * W + W - 159 + 78], 0xfefefe, "the character");
    }
    const {s} = frame(new MinimapTab(), model({minimap: v, terrain}));
    assert.equal(s.pixels[(36 + 140) * W + W - 159 + 10], 0x204020, "the terrain");
});

void test("a click outside the box is left for the map; one inside is the tab's, with or without a view", () => {
    const outside = frame(new MinimapTab(), model({minimap: view()}), W - 170, 100, 1);
    assert.deepEqual(outside.sent, []);
    assert.equal(outside.click, 1);
    const inside = frame(new MinimapTab(), model(), W - 100, 100, 1);
    assert.deepEqual(inside.sent, []);
    assert.equal(inside.click, 0);
});

void test("the region is the client's: kept until the character leaves its bounds, by floor", () => {
    const r = regionAt(120, 648, null);
    assert.deepEqual([r.baseX, r.baseZ], [96, 624]);
    assert.equal(regionAt(135, 660, r), r, "inside the bounds");
    assert.equal(regionAt(175, 660, r), r, "the client's bound, 2480 offset, is exclusive");
    const next = regionAt(176, 660, r);
    assert.notEqual(next, r);
    assert.equal(next.baseX, 96 + 48);
    const upstairs = regionAt(120, 648 + 944, r);
    assert.equal(upstairs.plane, 1);
    assert.equal(upstairs.baseZ, 624 + 944);
});

void test("the terrain: the client's colours, x mirrored in the floor image, laid out as the client's minimap sprite", () => {
    const worldWidth = 4;
    const floorHeight = 3;
    const rgba = new Uint8ClampedArray(worldWidth * 3 * floorHeight * 3 * 4);
    const put = (x: number, z: number, rgb: number, alpha = 255) => {
        for (let dy = 0; dy < 3; dy++) {
            for (let dx = 0; dx < 3; dx++) {
                const o = ((z * 3 + dy) * worldWidth * 3 + (worldWidth - 1 - x) * 3 + dx) * 4;
                rgba.set([(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255, alpha], o);
            }
        }
    };
    put(0, 0, 0xffffff);
    put(1, 0, 0x2a4b79);
    put(2, 1, 0x009000);
    put(3, 2, 0x5091ff, 0);
    const img = {width: worldWidth * 3, height: floorHeight * 3, rgba};
    const ground = tileColours(img, 0, worldWidth, floorHeight);
    assert.equal(ground[0], 0x7c7c7c, "white ground, 5 bits a channel, halved");
    assert.equal(ground[1], 0x14243c);
    assert.equal(ground[1 * worldWidth + 2], 0x004800);
    assert.equal(ground[2 * worldWidth + 3], 0, "nothing drawn");
    const upstairs = tileColours(img, 1, worldWidth, floorHeight);
    assert.equal(upstairs[0], 0, "ground transparent on floor 1");
    assert.equal(upstairs[1], 0x14243c, "an overlay kept");

    const terrain = minimapTerrain((f) => (f === 0 ? ground : null), worldWidth, floorHeight);
    const sprite = terrain(1, 0, 9, 9);
    assert.ok(sprite);
    // The tile 1, 0 in rows and columns 3 to 5; the rows go along x, a row along z.
    assert.equal(sprite[4 * 9 + 4], 0x14243c);
    assert.equal(sprite[1 * 9 + 4], 0x7c7c7c, "x 0 above");
    assert.equal(sprite[7 * 9 + 7], 0x004800, "x 2, z 1 below right");
    assert.equal(sprite[4 * 9 + 1], 0, "z -1, off the floor");
    assert.equal(terrain(1, 0, 9, 9), sprite, "kept");
    assert.equal(terrain(1, 3, 9, 9), null, "floor 1 not loaded");
});
