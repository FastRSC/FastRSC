import assert from "node:assert/strict";
import {test} from "node:test";
import {emptyModel, type Command, type GuiModel} from "./model.ts";
import type {Frame} from "./screen.ts";
import {friendColour, friendHoverLine, friendStatus, FriendsTab, OptionsTab, sortFriends} from "./social.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {...emptyModel(() => null), ...over};
}

/** One frame of `tab` with the pointer at `x`, `y` and `click`: the commands it sent, and the click left. */
function frame(
    tab: {draw(f: Frame): void},
    m: GuiModel,
    x: number,
    y: number,
    click = 0,
): {sent: Command[]; click: number; s: Surface} {
    const sent: Command[] = [];
    const s = new Surface(W, H, stockAssets().fonts);
    const f: Frame = {
        s,
        a: stockAssets(),
        model: m,
        host: {command: (c) => sent.push(c), num: String},
        pointer: {x, y, down: 0},
        click,
        menu: () => undefined,
    };
    tab.draw(f);
    return {sent, click: f.click, s};
}

/** The middle of the social list's line `i`, at `x`: font 1's 14-pixel lines from y 76 (Panel.renderScrollingList). */
const line = (i: number): number => 76 + Math.trunc((14 * 5) / 6) - 5 + i * 14;

const friends = [
    {name: "Offline", online: false, world: null},
    {name: "Here", online: true, world: "Kimchi"},
    {name: "Elsewhere", online: true, world: 7},
    {name: "Home", online: true, world: 99},
];

void test("a friend is green on this world, yellow on another and red offline", () => {
    assert.equal(friendColour(friendStatus(friends[0])), "@red@");
    assert.equal(friendColour(friendStatus(friends[1])), "@gre@");
    assert.equal(friendColour(friendStatus(friends[2])), "@yel@");
    assert.equal(friendColour(friendStatus(friends[3])), "@gre@");
    assert.equal(friendColour(friendStatus({name: "a", online: true, world: 255})), "@gre@");
    const status69 = [2];
    assert.equal(friendColour(friendStatus({name: "a", online: true, world: 2}, status69)), "@gre@");
    assert.equal(friendColour(friendStatus({name: "a", online: true, world: 1}, status69)), "@yel@");
});

void test("friends on this world come first, then those online, each in their order", () => {
    assert.deepEqual(
        sortFriends(friends).map((f) => f.name),
        ["Here", "Home", "Elsewhere", "Offline"],
    );
});

void test("the hover line names what a click on the friend does", () => {
    assert.equal(friendHoverLine(friends[0], 0, false), "Offline is offline");
    assert.equal(friendHoverLine(friends[1], 6, false), "Click to message Here on Kimchi");
    assert.equal(friendHoverLine(friends[2], 4, false), "Click to message Elsewhere");
    assert.equal(friendHoverLine(friends[0], 0, true), "Click to remove Offline");
});

void test("a click on a friend messages them, on Remove removes them, and below the list adds one", () => {
    const m = model({friends});
    const tab = new FriendsTab();
    // Sorted: Here, Home, Elsewhere, Offline.
    assert.deepEqual(frame(tab, m, W - 190, line(0), 1).sent, [{kind: "message", name: "Here"}]);
    assert.deepEqual(frame(tab, m, W - 190, line(2), 1).sent, [{kind: "message", name: "Elsewhere"}]);
    assert.deepEqual(frame(tab, m, W - 190, line(3), 1).sent, [], "offline: no message");
    assert.deepEqual(frame(tab, m, W - 60, line(3), 1).sent, [{kind: "friend_remove", name: "Offline"}]);
    assert.deepEqual(frame(tab, m, W - 10, line(3), 1).sent, [], "right of the Remove column");
    const add = frame(tab, m, W - 100, 210, 1);
    assert.deepEqual(add.sent, [{kind: "friend_add"}]);
    assert.equal(add.click, 0, "the panel takes the click");
    assert.equal(frame(tab, m, W - 300, 210, 1).click, 1, "off the panel the click is left");
});

void test("the Ignore tab removes a name from its Remove column and adds one below the list", () => {
    const m = model({ignores: ["Pest", "Spammer"]});
    const tab = new FriendsTab();
    assert.deepEqual(frame(tab, m, W - 50, 48, 1).sent, []);
    assert.equal(tab.socialTab, 2);
    assert.deepEqual(frame(tab, m, W - 190, line(1), 1).sent, [], "the name itself does nothing");
    assert.deepEqual(frame(tab, m, W - 60, line(1), 1).sent, [{kind: "ignore_remove", name: "Spammer"}]);
    assert.deepEqual(frame(tab, m, W - 100, 210, 1).sent, [{kind: "ignore_add"}]);
    frame(tab, m, W - 150, 48, 1);
    assert.equal(tab.socialTab, 0);
});

void test("the options toggle each setting from what is shown, the client's defaults before it is sent", () => {
    const tab = new OptionsTab();
    const m = model();
    const at = (y: number): Command[] => frame(tab, m, W - 100, y - 4, 1).sent;
    assert.deepEqual(at(66), [{kind: "setting", setting: "camera", value: 0}]);
    assert.deepEqual(at(81), [{kind: "setting", setting: "mouse", value: 1}]);
    assert.deepEqual(at(96), [{kind: "setting", setting: "sound", value: 0}]);
    assert.deepEqual(at(211), [{kind: "privacy", setting: "chat", value: 1}]);
    assert.deepEqual(at(256), [{kind: "privacy", setting: "duel", value: 1}]);
    assert.deepEqual(at(291), [{kind: "logout"}]);
    assert.deepEqual(at(131), [], "the security rows are not shown");
    const sent = model({
        settings: {camera: 0, mouse: 1, sound: 0},
        privacy: {chat: 2, private: 1, trade: 0, duel: null},
    });
    assert.deepEqual(frame(tab, sent, W - 100, 62, 1).sent, [{kind: "setting", setting: "camera", value: 1}]);
    assert.deepEqual(frame(tab, sent, W - 100, 207, 1).sent, [{kind: "privacy", setting: "chat", value: 0}]);
    assert.deepEqual(frame(tab, sent, W - 100, 222, 1).sent, [{kind: "privacy", setting: "private", value: 2}]);
    assert.deepEqual(frame(tab, sent, W - 5, 287, 1).sent, [], "the rows' hit boxes end 184 pixels in");
});

void test("both panels draw with nothing sent and with everything sent", () => {
    const tabs = [new FriendsTab(), new OptionsTab()];
    const many = Array.from({length: 30}, (_, i) => ({name: `Friend number ${i}`, online: i % 3 === 0, world: 99}));
    for (const tab of tabs) {
        frame(tab, model(), W - 100, 100);
        frame(tab, model({friends: many, settings: {camera: 1, mouse: 0, sound: null}}), W - 100, line(2));
    }
    const {s} = frame(new FriendsTab(), model({friends}), W - 190, line(0));
    const rgba = new Uint8ClampedArray(W * H * 4);
    s.toRgba(rgba);
    let drawn = 0;
    for (let i = 3; i < rgba.length; i += 4) if (rgba[i] !== 0) drawn++;
    assert.ok(drawn > 0);
});
