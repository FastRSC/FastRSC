import assert from "node:assert/strict";
import {test} from "node:test";
import {emptyModel, type Command, type GuiModel, type SleepScreen} from "./model.ts";
import type {Frame} from "./screen.ts";
import {fade2black, SleepScreenUi, spriteOfImage} from "./sleep.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 512;
const H = 346;

function frameOf(m: GuiModel, x: number, y: number, click: number, sent: Command[]): Frame {
    return {
        s: new Surface(W, H, stockAssets().fonts),
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: String},
        pointer: {x, y, down: 0},
        click,
        menu: () => undefined,
    };
}

const never = (): number => 0.5;

void test("fade2black takes a colour to about 15/16 of itself", () => {
    assert.equal(fade2black(0), 0);
    assert.equal(fade2black(0xffffff), 0xececec);
    assert.equal(fade2black(0x808080), 0x787878);
});

void test("Enter sends the word typed and waits; a new image clears the wait", () => {
    const ui = new SleepScreenUi();
    const sent: string[] = [];
    const first: SleepScreen = {fatigue: 97, wrong: false, image: new Uint8Array([1])};
    const m = emptyModel(() => null);
    ui.draw(frameOf(m, -1, -1, 0, []), first, null, false, never);
    ui.key("Enter", (w) => sent.push(w));
    assert.equal(sent.length, 0, "nothing typed");
    for (const k of "fish") ui.key(k, (w) => sent.push(w));
    ui.key("Backspace", (w) => sent.push(w));
    ui.key("h", (w) => sent.push(w));
    ui.key("Enter", (w) => sent.push(w));
    assert.deepEqual(sent, ["fish"]);
    assert.equal(ui.word, "");
    // The status line is drawn in place of the image: red at y 260.
    const red = (sleep: SleepScreen): boolean => {
        const f = frameOf(m, -1, -1, 0, []);
        ui.draw(f, sleep, null, false, never);
        for (let x = 0; x < W; x++) for (let y = 250; y < 262; y++) if (f.s.pixels[y * W + x] === 0xff0000) return true;
        return false;
    };
    assert.equal(red(first), true, "Please wait...");
    assert.equal(red({...first, image: new Uint8Array([2])}), false, "a new word");
    assert.equal(red({...first, image: new Uint8Array([2]), wrong: true}), true, "Incorrect");
});

void test('a left click on "click here" asks for another word', () => {
    const ui = new SleepScreenUi();
    const sleep: SleepScreen = {fatigue: 0, wrong: false, image: null};
    const m = emptyModel(() => null);
    const sent: Command[] = [];
    ui.draw(frameOf(m, W / 2, 300, 1, sent), sleep, null, false, never);
    ui.draw(frameOf(m, W / 2, 300, 2, sent), sleep, null, false, never);
    ui.draw(frameOf(m, W / 2, 200, 1, sent), sleep, null, false, never);
    assert.deepEqual(sent, [{kind: "sleep_word", word: "-null-"}]);
});

void test("the screen darkens what is under it frame by frame", () => {
    const ui = new SleepScreenUi();
    const sleep: SleepScreen = {fatigue: 0, wrong: false, image: null};
    const m = emptyModel(() => null);
    const covered = (): number => {
        const f = frameOf(m, -1, -1, 0, []);
        ui.draw(f, sleep, null, false, never);
        return f.s.cover[0];
    };
    const first = covered();
    let last = first;
    for (let i = 0; i < 200; i++) last = covered();
    assert.ok(first > 0 && first < 256);
    assert.equal(last, 256);
});

void test("the word's image: each pixel's colour, a clear one left out", () => {
    const sprite = spriteOfImage(2, 1, new Uint8ClampedArray([255, 0, 0, 255, 0, 0, 0, 0]));
    assert.equal(sprite.pixels[0] >>> 0, 0xffff0000);
    assert.equal(sprite.pixels[1], 0);
});
