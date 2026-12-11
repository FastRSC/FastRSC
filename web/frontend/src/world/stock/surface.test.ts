import assert from "node:assert/strict";
import {test} from "node:test";
import {Surface, type Sprite} from "./surface.ts";
import {readPng, STOCK_DIR, stockAssets} from "./testAssets.ts";

// The scene of tools/stock-ui's Capture.java, which the bake has the client's own GraphicsController draw into
// capture.png: the two must stay the same scene.
const WIDTH = 512;
const HEIGHT = 346;
const ITEMS = [10, 1277, 373, 546, 33, 197, 0, 1, 81, 117, 1289, 207];
const TERRAIN = 285;

function scene(interlace = false): Surface {
    const a = stockAssets();
    const s = new Surface(WIDTH, HEIGHT, a.fonts);
    s.interlace = interlace;
    s.drawBox(0, 0, WIDTH, HEIGHT, 0x203040);
    s.drawBoxAlpha(4, 4, 120, 40, 0xb5b5b5, 128);
    s.drawBoxAlpha(60, 24, 120, 40, 0xff0000, 160);
    s.drawBoxBorder(8, 50, 8, 35, 0);
    s.drawVerticalGradient(200, 4, 11, 60, 0x0e0e3e, 0x7272b0);
    s.drawSprite(a.gui("GUI:21"), 220, 4);
    s.drawSprite(a.gui("GUI:1"), 264, 4);
    s.drawSpriteAlpha(a.gui("GUI:0"), 264, 40, 128);
    s.drawSprite(a.gui("GUIutil:0"), 470, 80);
    for (let f = 0; f < 8; f++) {
        s.drawString("Bank @red@Close ~150~window @gre@1,063 £ x", 4, 92 + f * 22, f === 3 ? 0 : 0xffff00, f);
    }
    ITEMS.forEach((id, i) => {
        const art = a.item(id);
        if (!art) throw new Error(`no art for item ${id}`);
        s.drawSpriteClipping(art.sprite, 4 + i * 42, 270, 48, 32, art.mask, art.blueMask);
        s.drawSpriteClipping(art.sprite, 4 + i * 42, 306, 33, 23, art.mask, art.blueMask);
    });
    s.drawMinimapSprite(a.gui("GUI:21"), -6, 8, 128, 37);
    s.drawMinimapSprite(a.gui("GUI:21"), 340, 300, 128, 200);
    s.drawMinimapSprite(a.gui("GUI:2"), 40, 380, 200, 250);
    s.drawMinimapSprite(a.gui("GUI:22"), 120, 480, 256, 90);
    s.drawMinimapSprite(a.gui("GUI:24"), 300, 240, 384, 20);
    s.setBounds(340, 100, 496, 252);
    s.drawBox(340, 100, 156, 152, 0);
    s.drawMinimapSprite(pattern(), 183, 413, 192, 37);
    s.setPixel(400, 150, 0xffff00);
    s.setPixel(399, 150, 0xffff00);
    s.setPixel(340, 120, 0x00ffff);
    s.setPixel(339, 120, 0x00ffff);
    s.setPixel(496, 130, 0xff0000);
    s.setPixel(495, 251, 0xff0000);
    s.setPixel(495, 252, 0xff0000);
    s.drawCircle(418, 176, 2, 0xffffff, 255);
    s.drawCircle(494, 200, 5, 0xff00ff, 255);
    s.drawMinimapSprite(a.gui("GUI:21"), 119, 359, 128, 200);
    s.setBounds(0, 0, WIDTH, HEIGHT);
    s.drawCircle(30, 250, 9, 0xff8000, 128);
    s.drawCircle(508, 342, 6, 0x00ff00, 255);
    s.drawCircle(1, 1, 4, 0x0000ff, 128);
    s.drawMinimapSprite(pattern(), 60, 150, 64, 100);
    return s;
}

/** Capture.pattern: a sprite of TERRAIN square without shifts, a column in seven of it 0. */
function pattern(): Sprite {
    const pixels = new Int32Array(TERRAIN * TERRAIN);
    for (let y = 0; y < TERRAIN; y++) {
        for (let x = 0; x < TERRAIN; x++) {
            pixels[y * TERRAIN + x] =
                x % 7 === 3 ? 0 : (((x * 13) & 255) << 16) | (((y * 11) & 255) << 8) | (((x + y) * 3) & 255);
        }
    }
    return {
        width: TERRAIN,
        height: TERRAIN,
        requiresShift: false,
        xShift: 0,
        yShift: 0,
        boxWidth: TERRAIN,
        boxHeight: TERRAIN,
        pixels,
    };
}

/** The scene against the client's capture of it, the pixels that differ (at most 10). */
function differences(file: string, interlace: boolean): string[] {
    const want = readPng(new URL(file, STOCK_DIR));
    assert.equal(want.width, WIDTH);
    assert.equal(want.height, HEIGHT);
    const got = new Uint8ClampedArray(WIDTH * HEIGHT * 4);
    scene(interlace).toRgba(got);
    const wrong: string[] = [];
    for (let i = 0; i < WIDTH * HEIGHT; i++) {
        const o = i * 4;
        if (got[o] !== want.rgba[o] || got[o + 1] !== want.rgba[o + 1] || got[o + 2] !== want.rgba[o + 2]) {
            if (wrong.length < 10) {
                const hex = (r: Uint8ClampedArray) =>
                    ((r[o] << 16) | (r[o + 1] << 8) | r[o + 2]).toString(16).padStart(6, "0");
                wrong.push(`(${i % WIDTH}, ${Math.trunc(i / WIDTH)}): ${hex(got)}, the client ${hex(want.rgba)}`);
            }
        }
    }
    return wrong;
}

void test("the port draws the client's primitives as the client's own surface does, pixel for pixel", () => {
    assert.deepEqual(differences("capture.png", false), []);
});

void test("interlaced, as F1 leaves it, the port draws them as the client's own surface does", () => {
    assert.deepEqual(differences("capture-interlace.png", true), []);
});

void test("over nothing, a translucent box keeps its coverage for the map under it", () => {
    const s = new Surface(4, 1, stockAssets().fonts);
    s.drawBoxAlpha(0, 0, 2, 1, 0xff0000, 128);
    s.drawBoxAlpha(1, 0, 2, 1, 0x0000ff, 128);
    const out = new Uint8ClampedArray(16);
    s.toRgba(out);
    assert.deepEqual([...out.subarray(0, 4)], [255, 0, 0, 128]);
    assert.equal(out[7], 192);
    assert.ok(out[4] > 0 && out[6] > out[4], "the second box over the first");
    assert.equal(out[11], 128);
    assert.equal(out[15], 0);
});

void test("interlaced, a scaled sprite keeps the even rows, with the call's dummy 0 every other from its first", () => {
    const solid: Sprite = {
        width: 2,
        height: 2,
        requiresShift: false,
        xShift: 0,
        yShift: 0,
        boxWidth: 2,
        boxHeight: 2,
        pixels: new Int32Array([0x808080, 0x808080, 0x808080, 0x808080]),
    };
    const rows = (dummy: number): number[] => {
        const s = new Surface(8, 8, stockAssets().fonts);
        s.interlace = true;
        s.drawSpriteClipping(solid, 0, 1, 4, 5, 0, 0, dummy);
        return Array.from({length: 8}, (_, y) => s.cover[y * 8]);
    };
    assert.deepEqual(rows(1), [0, 0, 256, 0, 256, 0, 0, 0], "rows 2 and 4 of 1 to 5");
    assert.deepEqual(rows(0), [0, 256, 0, 256, 0, 256, 0, 0], "rows 1, 3 and 5");
});
