import assert from "node:assert/strict";
import {test} from "node:test";
import {CombatStyleMenu, MessageBox, OptionMenu} from "./dialogs.ts";
import {AUTHENTIC_FLAGS, emptyModel, type Command, type GuiModel} from "./model.ts";
import type {Frame} from "./screen.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 512;
const H = 346;
const OPTIONS = ["Yes please", "No thanks", "Can you tell me about the quest?"];

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {...emptyModel(() => null), ...over};
}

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

function menuFrame(x: number, y: number, click: number, touch = false): {sent: Command[]; click: number} {
    const sent: Command[] = [];
    const f = frameOf(model({menu: OPTIONS}), x, y, click, sent);
    new OptionMenu().draw(f, touch);
    return {sent, click: f.click};
}

void test("a click on a line answers it; a click anywhere else answers -1", () => {
    assert.deepEqual(menuFrame(10, 8, 1), {sent: [{kind: "answer", option: 0}], click: 0});
    assert.deepEqual(menuFrame(10, 20, 2).sent, [{kind: "answer", option: 1}]);
    assert.deepEqual(menuFrame(10, 32, 1).sent, [{kind: "answer", option: 2}]);
    assert.deepEqual(menuFrame(10, 50, 1).sent, [{kind: "answer", option: -1}]);
    assert.deepEqual(menuFrame(300, 8, 1).sent, [{kind: "answer", option: -1}], "past the line's width");
    assert.deepEqual(menuFrame(10, 8, 0), {sent: [], click: 0});
});

void test("the touch layout's lines are 20 px apart from y 25", () => {
    assert.deepEqual(menuFrame(20, 20, 1, true).sent, [{kind: "answer", option: 0}]);
    assert.deepEqual(menuFrame(20, 40, 1, true).sent, [{kind: "answer", option: 1}]);
    assert.deepEqual(menuFrame(20, 60, 1, true).sent, [{kind: "answer", option: 2}]);
    assert.deepEqual(menuFrame(3, 20, 1, true).sent, [{kind: "answer", option: -1}]);
    assert.deepEqual(menuFrame(20, 8, 1, true).sent, [{kind: "answer", option: -1}]);
});

void test("with the realm's keyboard shortcuts the keys 1 to 9 answer the options there are", () => {
    const menu = new OptionMenu();
    const sent: Command[] = [];
    const flags = {...AUTHENTIC_FLAGS, keyboardShortcuts: 1};
    const f = frameOf(model({menu: OPTIONS, flags}), 0, 0, 0, sent);
    assert.equal(menu.key("2", f), true);
    assert.equal(menu.key("4", f), false);
    assert.equal(menu.key("0", f), false);
    assert.equal(menu.key("a", f), false);
    assert.deepEqual(sent, [{kind: "answer", option: 1}]);
    assert.equal(menu.key("1", frameOf(model({flags}), 0, 0, 0, sent)), false, "no menu open");
    assert.equal(menu.key("1", frameOf(model({menu: OPTIONS}), 0, 0, 0, sent)), false, "no shortcuts");
});

void test("with keyboard shortcuts above 1 each line is numbered and its hit box 24 px past its text", () => {
    const flags = {...AUTHENTIC_FLAGS, keyboardShortcuts: 2};
    const at = (x: number, shortcuts: typeof flags): Command[] => {
        const sent: Command[] = [];
        new OptionMenu().draw(frameOf(model({menu: OPTIONS, flags: shortcuts}), x, 8, 1, sent), false);
        return sent;
    };
    const s = new Surface(W, H, stockAssets().fonts);
    const past = s.stringWidth(1, OPTIONS[0]) + 15;
    assert.deepEqual(at(past, flags), [{kind: "answer", option: 0}]);
    assert.deepEqual(at(past, AUTHENTIC_FLAGS), [{kind: "answer", option: -1}]);
    const drawn = (shortcuts: typeof flags): Surface => {
        const f = frameOf(model({menu: OPTIONS, flags: shortcuts}), -1, -1, 0, []);
        new OptionMenu().draw(f, false);
        return f.s;
    };
    const lit = (sf: Surface): number => {
        let right = 0;
        for (let x = 0; x < W; x++) if (sf.cover[2 * W + x] !== 0 || sf.cover[8 * W + x] !== 0) right = x;
        return right;
    };
    assert.ok(lit(drawn(flags)) > lit(drawn(AUTHENTIC_FLAGS)), "the prefix widens the line");
});

void test("the combat style menu sends the row clicked and shows it chosen", () => {
    const menu = new CombatStyleMenu();
    const click = (y: number, style: number | null): Command[] => {
        const sent: Command[] = [];
        const f = frameOf(model({combat: true, combatStyle: style}), 50, y, 1, sent);
        menu.draw(f, false);
        return sent;
    };
    assert.deepEqual(click(25, 0), [], "the title row");
    assert.deepEqual(click(60, 0), [{kind: "combat_style", style: 1}]);
    assert.deepEqual(click(110, 0), [{kind: "combat_style", style: 3}]);
    assert.deepEqual(click(200, 0), [], "below the menu");
});

void test("the message box closes on its line and takes every click", () => {
    const box = new MessageBox();
    const at = (big: boolean, x: number, y: number, click: number): {sent: Command[]; click: number} => {
        const sent: Command[] = [];
        const text =
            "Welcome to RuneScape!% %A long line that wraps past the box's width, once or twice, so it breaks.";
        const f = frameOf(model({box: {text, big}}), x, y, click, sent);
        box.draw(f);
        return {sent, click: f.click};
    };
    // The small box is 100 high from y 123; its line ends at y (346 + 100 − 23) / 2 = 211.
    assert.deepEqual(at(false, 256, 205, 1), {sent: [{kind: "box_close"}], click: 0});
    assert.deepEqual(at(false, 256, 180, 1), {sent: [], click: 0});
    assert.deepEqual(at(false, 256, 205, 2), {sent: [], click: 0});
    // The big box is 300 high; its line ends at y 311.
    assert.deepEqual(at(true, 256, 305, 1).sent, [{kind: "box_close"}]);
    assert.deepEqual(at(true, 256, 205, 1).sent, []);
});
