import assert from "node:assert/strict";
import {test} from "node:test";
import {MessageBox, OptionMenu} from "./dialogs.ts";
import {emptyModel, type Command, type GuiModel} from "./model.ts";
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

void test("the keys 1 to 9 answer the options there are", () => {
    const menu = new OptionMenu();
    const sent: Command[] = [];
    const f = frameOf(model({menu: OPTIONS}), 0, 0, 0, sent);
    assert.equal(menu.key("2", f), true);
    assert.equal(menu.key("4", f), false);
    assert.equal(menu.key("0", f), false);
    assert.equal(menu.key("a", f), false);
    assert.deepEqual(sent, [{kind: "answer", option: 1}]);
    assert.equal(menu.key("1", frameOf(model(), 0, 0, 0, sent)), false, "no menu open");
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
