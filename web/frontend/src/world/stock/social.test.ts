import assert from "node:assert/strict";
import {test} from "node:test";
import type {OptionsUi} from "./customSettings.ts";
import {emptyModel, type Command, type GuiModel} from "./model.ts";
import type {Frame} from "./screen.ts";
import {
    friendColour,
    friendHoverLine,
    friendStatus,
    FriendsTab,
    ignoreHoverLine,
    OptionsTab,
    sortFriends,
} from "./social.ts";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";

const W = 765;
const H = 503;

function model(over: Partial<GuiModel> = {}): GuiModel {
    return {...emptyModel(() => null), ...over};
}

/** The options panel's link to the rest of the client, on a desktop or on touch, counting the tab's closes. */
function optionsUi(android = false): OptionsUi & {closed: number} {
    const u = {
        overlay: false,
        setOverlay: () => undefined,
        lastButton: 1,
        report: () => undefined,
        android,
        closed: 0,
        closeTab: () => {
            u.closed++;
        },
    };
    return u;
}

/** One frame of `tab` with the pointer at `x`, `y` and `click`: the commands it sent, and the click left. */
function frame(
    tab: {draw(f: Frame, mustDrawMenu: boolean, ui: OptionsUi): void},
    m: GuiModel,
    x: number,
    y: number,
    click = 0,
    ui: OptionsUi = optionsUi(),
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
    tab.draw(f, true, ui);
    return {sent, click: f.click, s};
}

/** Whether anything was drawn at `x`, `y`. */
function drawnAt(s: Surface, x: number, y: number): boolean {
    const rgba = new Uint8ClampedArray(W * H * 4);
    s.toRgba(rgba);
    return rgba[(y * W + x) * 4 + 3] !== 0;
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

void test("a renamed friend's or ignored name's hover line gives the name it had", () => {
    const renamed = {name: "New", online: true, world: "Kimchi", formerName: "Old"};
    assert.equal(friendHoverLine(renamed, 6, false), "Click to message New (formerly Old) on Kimchi");
    assert.equal(friendHoverLine({...renamed, online: false}, 0, false), "New (formerly Old) is offline");
    assert.equal(friendHoverLine(renamed, 6, true), "Click to remove New (formerly Old)");
    assert.equal(friendHoverLine({...renamed, formerName: ""}, 6, true), "Click to remove New", "none");
    assert.equal(ignoreHoverLine({name: "Spammer", formerName: "Spam"}, false), "Ignoring Spammer (formerly Spam)");
    assert.equal(
        ignoreHoverLine({name: "Spammer", formerName: "Spam"}, true),
        "Click to remove Spammer (formerly Spam)",
    );
    assert.equal(ignoreHoverLine({name: "Pest"}, false), "Ignoring Pest");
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
    const m = model({ignores: [{name: "Pest"}, {name: "Spammer", formerName: "Spam"}]});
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
        settings: {camera: 0, mouse: 1, sound: 0, natureRuneProtection: null},
        privacy: {chat: 2, private: 1, trade: 0, duel: null},
    });
    assert.deepEqual(frame(tab, sent, W - 100, 62, 1).sent, [{kind: "setting", setting: "camera", value: 1}]);
    assert.deepEqual(frame(tab, sent, W - 100, 207, 1).sent, [{kind: "privacy", setting: "chat", value: 0}]);
    assert.deepEqual(frame(tab, sent, W - 100, 222, 1).sent, [{kind: "privacy", setting: "private", value: 2}]);
    assert.deepEqual(frame(tab, sent, W - 5, 287, 1).sent, [], "the rows' hit boxes end 184 pixels in");
});

void test("inside the tutorial or the black hole the authentic options offer to leave it, asking first", () => {
    const tab = new OptionsTab();
    for (const [where, kind] of [
        ["tutorial", "skip_tutorial"],
        ["blackHole", "exit_black_hole"],
    ] as const) {
        const m = model({[where]: true});
        const u = optionsUi();
        // drawAuthenticSettingsOptions (:10871-10903): the row 20 below the duel's, the logout 20 lower.
        assert.deepEqual(frame(tab, m, W - 100, 272, 1, u).sent, [{kind, confirmed: false}], where);
        assert.equal(u.closed, 1, "the tab closes as the prompt opens");
        assert.deepEqual(frame(tab, m, W - 100, 291 - 4, 1).sent, [], "Always logout, a header");
        assert.deepEqual(frame(tab, m, W - 100, 311 - 4, 1).sent, [{kind: "logout"}]);
        // The last box reaches 55 down from 261.
        assert.ok(drawnAt(frame(tab, m, 0, 0).s, W - 100, 310));
        assert.ok(!drawnAt(frame(tab, model(), 0, 0).s, W - 100, 310));
    }
    // The tutorial's row before the black hole's.
    assert.deepEqual(frame(tab, model({tutorial: true, blackHole: true}), W - 100, 272, 1).sent, [
        {kind: "skip_tutorial", confirmed: false},
    ]);
});

void test("on touch the options are the Android client's panel on an authentic realm too", () => {
    const tab = new OptionsTab();
    const m = model();
    assert.ok(m.flags.authenticSettings);
    // The Android tab's row, right of x 131 in the tabs' row (:9384-9395).
    frame(tab, m, W - 199 + 150, 50, 1, optionsUi(true));
    assert.equal(tab.custom.tab, 2);
    assert.deepEqual(frame(tab, m, W - 100, 288, 1, optionsUi(true)).sent, [{kind: "logout"}]);
    assert.deepEqual(frame(tab, m, W - 100, 62, 1).sent, [{kind: "setting", setting: "camera", value: 0}], "a mouse");
});

void test("both panels draw with nothing sent and with everything sent", () => {
    const tabs = [new FriendsTab(), new OptionsTab()];
    const many = Array.from({length: 30}, (_, i) => ({name: `Friend number ${i}`, online: i % 3 === 0, world: 99}));
    for (const tab of tabs) {
        frame(tab, model(), W - 100, 100);
        frame(
            tab,
            model({friends: many, settings: {camera: 1, mouse: 0, sound: null, natureRuneProtection: null}}),
            W - 100,
            line(2),
        );
    }
    const {s} = frame(new FriendsTab(), model({friends}), W - 190, line(0));
    const rgba = new Uint8ClampedArray(W * H * 4);
    s.toRgba(rgba);
    let drawn = 0;
    for (let i = 3; i < rgba.length; i += 4) if (rgba[i] !== 0) drawn++;
    assert.ok(drawn > 0);
});
