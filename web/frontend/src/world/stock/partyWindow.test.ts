import assert from "node:assert/strict";
import {test} from "node:test";
import type {PartyMember} from "../own/client.ts";
import type {StockAssets} from "./assets.ts";
import {emptyModel, type GuiModel} from "./model.ts";
import {PartyWindow, partyWindowAt} from "./partyWindow.ts";
import {type Sprite, Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 512;
const H = 346;

/** A crown of one colour, which the window draws 14 × 14. */
const CROWN: Sprite = {
    width: 7,
    height: 7,
    requiresShift: false,
    xShift: 0,
    yShift: 0,
    boxWidth: 7,
    boxHeight: 7,
    pixels: new Int32Array(49).fill(0xffd700),
};

function assets(): StockAssets {
    const a = stockAssets();
    return {...a, gui: (location) => (location === "crowns:1" ? CROWN : a.gui(location))};
}

function member(over: Partial<PartyMember> = {}): PartyMember {
    return {
        name: "Owner",
        rank: 0,
        online: 1,
        curHp: 10,
        maxHp: 10,
        level: 3,
        skull: 0,
        damaged: 0,
        total: 2,
        inCombat: 0,
        shareLoot: 0,
        shareExp: 0,
        expShared: "0",
        ...over,
    };
}

function model(members: PartyMember[], party = true): GuiModel {
    return {...emptyModel(() => null), party, partyMembers: members, partyCount: members.length};
}

function draw(window: PartyWindow, m: GuiModel, now = 0, pointer = {x: -1, y: -1}): Surface {
    const s = new Surface(W, H, stockAssets().fonts);
    window.draw(s, assets(), m, {...pointer, down: 0}, now);
    return s;
}

/** The members' origin: partyGuiItself's place in the window (PartyGUI.java:465). */
const at = partyWindowAt(W, H);
const ix = at.x + 25;
const iy = at.y + 20;

void test("the window sits where the client opens it: (width - 175) / 20 across, 310 above the game's foot", () => {
    assert.deepEqual(at, {x: 16, y: 24});
});

void test("out of a party nothing is drawn; in one, the Party button and each member's hits bar", () => {
    const none = draw(new PartyWindow(), model([member()], false));
    assert.equal(
        none.cover.some((c) => c !== 0),
        false,
    );
    const s = draw(new PartyWindow(), model([member(), member({name: "Wren", curHp: 5})]));
    assert.notEqual(s.cover[(at.y + 1) * W + at.x + 20 + 1], 0, "the button's box");
    assert.equal(s.pixels[(iy + 8) * W + ix - 20], 0x00ff00, "the first member at full hits: all green");
    assert.equal(s.pixels[(iy + 8) * W + ix - 20 + 99], 0x00ff00);
    const second = iy + 28;
    assert.equal(s.pixels[second * W + ix - 20 + 49], 0x00ff00, "half its hits: half green");
    assert.equal(s.pixels[second * W + ix - 20 + 50], 0xff0000, "the rest red");
    assert.equal(s.pixels[second * W + ix - 20 + 100], 0, "a bar of 100");
});

void test("a member damaged shows its bubble and a red bar for 500 frames", () => {
    const w = new PartyWindow();
    const hit = model([member({damaged: 1, curHp: 3})]);
    const s = draw(w, hit, 1_000);
    assert.equal(s.pixels[(iy + 8) * W + ix - 20], 0xff0000, "no green while the bubble shows");
    let bubble = false;
    for (let y = iy - 6; y < iy + 8; y++) for (let x = ix + 84; x < ix + 98; x++) bubble ||= s.cover[y * W + x] !== 0;
    assert.ok(bubble, "the damage bubble at 84, -6");
    assert.equal(w.animating(1_000 + 9_999), true);
    const after = draw(w, model([member({damaged: 0, curHp: 3})]), 1_000 + 10_000);
    assert.equal(after.pixels[(iy + 8) * W + ix - 20], 0x00ff00, "500 frames on, the bar again");
    assert.equal(w.animating(1_000 + 10_000), false);
});

void test("the leader's crown at 71 across, a skull 19 lower each row, the sword 20", () => {
    const s = draw(new PartyWindow(), model([member({rank: 1}), member({name: "Wren", skull: 1, inCombat: 1})]));
    assert.equal(s.pixels[(iy - 6) * W + ix + 71], 0xffd700, "the crown, scaled to 14");
    assert.equal(s.pixels[(iy - 6 + 13) * W + ix + 71 + 13], 0xffd700);
    const drawn = (x0: number, y0: number, width = 14, height = 14) => {
        for (let y = y0; y < y0 + height; y++) {
            for (let x = x0; x < x0 + width; x++) if (s.cover[y * W + x] !== 0) return true;
        }
        return false;
    };
    assert.ok(drawn(ix + 58, iy + 13), "the second member's skull");
    assert.ok(drawn(ix + 45, iy + 14), "the second member's sword");
    // From -5: the button's bottom edge is the row -6.
    assert.equal(drawn(ix + 58, iy - 5, 13, 13), false, "no skull for the first, the crown from 71");
});

void test("a left click on the button opens the setup and is taken; anywhere else it is not", () => {
    const w = new PartyWindow();
    let opened = 0;
    const open = () => opened++;
    const m = model([member()]);
    const on = {x: at.x + 20 + 75, y: at.y + 15, down: 1};
    assert.equal(w.input(W, H, m, on, 1, open), true, "its far edges are in");
    assert.equal(opened, 1);
    assert.equal(w.input(W, H, m, {...on, down: 0}, 2, open), false, "the right button's click is not");
    assert.equal(w.input(W, H, m, {...on, x: at.x + 20 - 1}, 1, open), false, "the header beside it takes no click");
    assert.equal(w.input(W, H, model([member()], false), on, 1, open), false, "out of a party");
    assert.equal(opened, 1);
});

void test("the right button held on the header puts the window's middle under the pointer, kept on the game", () => {
    const w = new PartyWindow();
    const m = model([member(), member({name: "Wren"})]);
    const open = () => assert.fail("not a left click");
    draw(w, m);
    assert.equal(
        w.input(W, H, m, {x: at.x + 141, y: at.y + 2, down: 2}, 2, open),
        true,
        "on the header, past the button",
    );
    assert.deepEqual(w.at(W, H), {x: at.x + 141 - 71, y: at.y + 2 - 5});
    const moved = w.at(W, H);
    assert.equal(w.input(W, H, m, {x: moved.x + 50, y: moved.y + 20, down: 2}, 0, open), false, "below the header");
    assert.equal(w.input(W, H, m, {x: moved.x + 50, y: moved.y + 10, down: 1}, 0, open), false, "the left button");
    // Dragged to the bottom right: 130 wide, and two members' 57 high, inside the game's 512 × 334.
    for (let i = 0; i < 40 && w.at(W, H).x + 70 < W; i++) {
        const now = w.at(W, H);
        w.input(W, H, m, {x: now.x + 71 + 10, y: now.y + 5 + 10, down: 2}, 0, open);
    }
    assert.deepEqual(w.at(W, H), {x: W - 130, y: H - 12 - 57});
    const corner = w.at(W, H);
    w.input(W, H, m, {x: corner.x + 1, y: corner.y + 1, down: 2}, 0, open);
    for (let i = 0; i < 40 && w.at(W, H).x > 0; i++) {
        const now = w.at(W, H);
        w.input(W, H, m, {x: now.x + 1, y: now.y + 5, down: 2}, 0, open);
    }
    assert.equal(w.at(W, H).x, 0, "never past the left edge");
    for (let i = 0; i < 80 && w.at(W, H).y >= 0; i++) {
        const now = w.at(W, H);
        w.input(W, H, m, {x: now.x + 71, y: now.y, down: 2}, 0, open);
    }
    assert.ok(w.at(W, H).y < 0, "the top is not kept: the client keeps the left twice (PartyGUI.java:491-494)");
});
