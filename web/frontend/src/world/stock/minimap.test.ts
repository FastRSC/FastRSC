import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {dotAt, MinimapTab, regionAt} from "./minimap.ts";
import {emptyModel, type Command, type GuiModel, type MinimapView} from "./model.ts";
import type {Frame} from "./screen.ts";
import {coloursOf, type FloorRead, layoutOf, type MinimapJson, minimapTerrain, regionSprite} from "./minimapTerrain.ts";
import {Surface} from "./surface.ts";
import {readPng, STOCK_DIR, stockAssets} from "./testAssets.ts";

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
    width = W,
    height = H,
): {s: Surface; sent: Command[]; click: number} {
    const sent: Command[] = [];
    const s = new Surface(width, height, stockAssets().fonts);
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

    const terrain = () => new Int32Array(285 * 285).fill(0x204020);
    const v = view();
    for (const m of [model({minimap: v}), model({minimap: v, terrain}), model({minimap: v, terrain: () => null})]) {
        const {s} = frame(new MinimapTab(), m);
        const npc = dotAt(W, v.rotation, 3 * 128, 2 * 128);
        assert.equal(s.pixels[npc.y * W + npc.x], 0xffff00, "an NPC yellow");
        const friend = dotAt(W, v.rotation, 128, -3 * 128);
        assert.equal(s.pixels[friend.y * W + friend.x], 0x00ff00, "a friend green");
        const object = dotAt(W, v.rotation, -5 * 128, 0);
        assert.equal(s.pixels[object.y * W + object.x], 0x00ffff, "an object cyan");
        // drawCircle at 255 of 256 over the character's own white dot.
        assert.equal(s.pixels[(36 + 76) * W + W - 159 + 78], 0xffffff, "the character");
    }
    const {s} = frame(new MinimapTab(), model({minimap: v, terrain}));
    assert.equal(s.pixels[(36 + 140) * W + W - 159 + 10], 0x204020, "the terrain");
});

void test("an online party member is blue, over its friend's green, its circle under the cross", () => {
    const v = view({players: [{x: 121, z: 645, friend: true, party: true}]});
    const {s} = frame(new MinimapTab(), model({minimap: v}));
    const at = dotAt(W, v.rotation, 128, -3 * 128);
    assert.equal(s.pixels[at.y * W + at.x], 0x0b5394);
    assert.equal(s.pixels[at.y * W + at.x + 1], 0x0b5394);
    assert.notEqual(s.pixels[(at.y + 1) * W + at.x + 1], 0, "the circle, where the cross is not");
    const plain = frame(new MinimapTab(), model({minimap: view({players: [{x: 121, z: 645, friend: false}]})})).s;
    assert.equal(plain.pixels[(at.y + 1) * W + at.x + 1], 0, "no circle for another player");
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

const minimapJson = (): MinimapJson =>
    JSON.parse(readFileSync(new URL("minimap.json", STOCK_DIR), "utf8")) as MinimapJson;

const floors = new Map<string, FloorRead>();

/** A baked floor image, read as the page reads it. */
function floorOf(landscape: string, plane: number): FloorRead {
    const key = `${landscape}-${plane}`;
    const hit = floors.get(key);
    if (hit) return hit;
    const png = readPng(new URL(`minimap-${key}.png`, STOCK_DIR));
    const read: FloorRead = (x, y, w, h) => {
        const out = new Uint8ClampedArray(w * h * 4);
        for (let r = 0; r < h; r++) {
            const o = ((y + r) * png.width + x) * 4;
            out.set(png.rgba.subarray(o, o + w * 4), r * w * 4);
        }
        return coloursOf(out);
    };
    floors.set(key, read);
    return read;
}

/** The pixels of `got` (the client's colours) that are not the PNG's, the first few. */
function differences(got: Int32Array, file: string, width: number): string[] {
    const want = coloursOf(readPng(new URL(file, STOCK_DIR)).rgba);
    assert.equal(want.length, got.length, file);
    const wrong: string[] = [];
    for (let i = 0; i < want.length && wrong.length < 10; i++) {
        if (got[i] !== want[i]) {
            const hex = (n: number) => n.toString(16).padStart(6, "0");
            wrong.push(`${file} (${i % width}, ${Math.trunc(i / width)}): ${hex(got[i])}, the client ${hex(want[i])}`);
        }
    }
    return wrong;
}

void test("a region's sprite cut from its floor's image is the client's, its x-0 and z-0 tiles included", () => {
    const json = minimapJson();
    assert.ok(json.regions.length > 0);
    for (const r of json.regions) {
        const layout = layoutOf(json, r.landscape);
        const got = regionSprite(layout, floorOf(r.landscape, r.plane), r.plane, r.baseX, r.baseZ);
        assert.ok(got);
        assert.deepEqual(differences(got, r.file, 285), []);
    }
    const layout = layoutOf(json, "custom");
    const read = floorOf("custom", 0);
    assert.equal(regionSprite(layout, read, 0, layout.baseX - 48, layout.baseZ), null, "before the first");
    assert.equal(regionSprite(layout, read, 0, layout.baseX + layout.nx * 48, layout.baseZ), null, "past the last");
    assert.equal(regionSprite(layout, read, 0, layout.baseX + 1, layout.baseZ), null, "not a region's base");
    assert.ok(regionSprite(layout, read, 1, layout.baseX, layout.baseZ + 944), "upstairs, z with its floor's 944");
});

void test("the terrain is cut once its floor is in, and the last sprites are kept", () => {
    const layout = layoutOf(minimapJson(), "authentic");
    let loaded = false;
    const terrain = minimapTerrain(layout, (plane) => (loaded ? floorOf("authentic", plane) : null));
    assert.equal(terrain(0, 96, 576), null, "not loaded");
    loaded = true;
    const sprite = terrain(0, 96, 576);
    assert.ok(sprite);
    assert.equal(terrain(0, 96, 576), sprite, "kept");
    assert.notEqual(terrain(0, 144, 576), sprite);
});

void test("the tab is the client's own drawUiTabMinimap, pixel for pixel: terrain, walls, dots, circle and compass", () => {
    const json = minimapJson();
    assert.ok(json.tabs.length > 0);
    const at = ([x, z]: [number, number]) => ({x, z});
    for (const t of json.tabs) {
        const terrain = minimapTerrain(layoutOf(json, t.landscape), (plane) => floorOf(t.landscape, plane));
        const v: MinimapView = {
            self: at(t.self),
            rotation: t.rotation,
            npcs: t.npcs.map(at),
            players: t.players.map(([x, z, friend]) => ({x, z, friend: friend === 1})),
            items: t.items.map(at),
            objects: t.objects.map(at),
        };
        const tab = new MinimapTab();
        // The region loaded where the client loaded it, then kept while the character is in its bounds.
        frame(tab, model({minimap: {...v, self: at(t.loadAt)}, terrain}), -1, -1, 0, 512, 346);
        const {s} = frame(tab, model({minimap: v, terrain}), -1, -1, 0, 512, 346);
        assert.deepEqual(differences(s.pixels, t.file, 512), []);
    }
});
